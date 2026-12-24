use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ptr::null_mut,
    rc::{Rc, Weak},
    sync::LazyLock,
    time::{Duration, Instant},
};
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::*,
    System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

#[cfg(not(test))]
const CLASS: &str = "Motion.SuiteTray.v1";
#[cfg(test)]
const CLASS: &str = "Motion.SuiteTray.Test.v1";
const MAGIC: usize = 0x4d545231;
const MAX_BYTES: usize = 256 * 1024;
const INTERVAL: u32 = 1000;
const EXPIRY: Duration = Duration::from_secs(5);
static COMMAND: LazyLock<u32> = LazyLock::new(|| unsafe {
    RegisterWindowMessageW(wide("Motion.SuiteTray.Command.v1").as_ptr())
});
static STATUS: LazyLock<u32> = LazyLock::new(|| unsafe {
    RegisterWindowMessageW(wide("Motion.SuiteTray.Status.v1").as_ptr())
});

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    id: u32,
    text: String,
    enabled: bool,
    checked: bool,
    separator: bool,
    submenu: bool,
    children: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Snapshot {
    name: String,
    revision: u32,
    entries: Vec<Entry>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

// Read only menus owned by this process, on their creating thread. Never pass
// native pointers over IPC: the wire representation is bounded, plain JSON.
fn snapshot(menu: isize, depth: usize, remaining: &mut usize) -> Option<Vec<Entry>> {
    if depth > 8 || menu == 0 {
        return None;
    }
    unsafe {
        let count = GetMenuItemCount(menu as HMENU);
        if count < 0 || count as usize > *remaining {
            return None;
        }
        *remaining -= count as usize;
        let mut entries = Vec::new();
        for index in 0..count {
            let mut text = [0u16; 2048];
            let mut info = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_ID | MIIM_STRING | MIIM_STATE | MIIM_FTYPE | MIIM_SUBMENU,
                dwTypeData: text.as_mut_ptr(),
                cch: text.len() as u32,
                ..std::mem::zeroed()
            };
            if GetMenuItemInfoW(menu as HMENU, index as u32, 1, &mut info) == 0 {
                return None;
            }
            let children = if info.hSubMenu.is_null() {
                Vec::new()
            } else {
                snapshot(info.hSubMenu as isize, depth + 1, remaining)?
            };
            entries.push(Entry {
                id: info.wID,
                text: String::from_utf16_lossy(&text[..(info.cch as usize).min(text.len() - 1)]),
                enabled: info.fState & (MFS_DISABLED | MFS_GRAYED) == 0,
                checked: info.fState & MFS_CHECKED != 0,
                separator: info.fType & MFT_SEPARATOR != 0,
                submenu: !info.hSubMenu.is_null(),
                children,
            });
        }
        Some(entries)
    }
}

thread_local! {
    static CLIENTS: RefCell<HashMap<usize, Weak<Client>>> = RefCell::default();
    static HOSTS: RefCell<HashMap<isize, Weak<HostState>>> = RefCell::default();
}

pub(crate) struct Client {
    name: String,
    icon: tray_icon::TrayIcon,
    pub menu: Cell<isize>,
    timer: Cell<usize>,
    hidden: Cell<bool>,
    busy: Cell<bool>,
    revision: Cell<u32>,
    published: RefCell<Option<Vec<Entry>>>,
}

impl Client {
    pub fn start(name: String, icon: tray_icon::TrayIcon, menu: Cell<isize>) -> Rc<Self> {
        let client = Rc::new(Self {
            name,
            icon,
            menu,
            timer: Cell::new(0),
            hidden: Cell::new(false),
            busy: Cell::new(false),
            revision: Cell::new(0),
            published: RefCell::default(),
        });
        if *COMMAND == 0
            || unsafe {
                SetWindowSubclass(client.icon.window_handle(), Some(client_proc), MAGIC, 0)
            } == 0
        {
            return client;
        }
        // A thread timer runs even when the application window is hidden.
        let timer = unsafe { SetTimer(null_mut(), 0, INTERVAL, Some(client_timer)) };
        client.timer.set(timer);
        if timer != 0 {
            CLIENTS.with(|c| c.borrow_mut().insert(timer, Rc::downgrade(&client)));
        }
        client
    }

    pub fn invalidate(&self) {
        self.published.borrow_mut().take();
    }

    fn accepts(&self, command: u32, revision: u32) -> bool {
        fn enabled(entries: &[Entry], command: u32) -> bool {
            entries.iter().any(|e| {
                e.enabled
                    && !e.separator
                    && if e.submenu {
                        enabled(&e.children, command)
                    } else {
                        e.id == command
                    }
            })
        }
        let published = self.published.borrow();
        revision == self.revision.get()
            && published.as_ref().is_some_and(|entries| {
                enabled(entries, command)
                    && snapshot(self.menu.get(), 0, &mut 512).as_ref() == Some(entries)
            })
    }

    fn tick(&self) {
        if self.busy.replace(true) {
            return;
        }
        let accepted = self.register();
        if accepted != self.hidden.get() && self.icon.set_visible(!accepted).is_ok() {
            self.hidden.set(accepted);
        }
        self.busy.set(false);
    }

    fn register(&self) -> bool {
        unsafe {
            let host = FindWindowExW(
                HWND_MESSAGE,
                null_mut(),
                wide(CLASS).as_ptr(),
                std::ptr::null(),
            );
            if host.is_null() || !same_integrity(host) {
                return false;
            }
            let Some(entries) = snapshot(self.menu.get(), 0, &mut 512) else {
                return false;
            };
            if entries.is_empty() {
                return false;
            }
            if self.published.borrow().as_ref() != Some(&entries) {
                self.revision.set(self.revision.get().wrapping_add(1));
                *self.published.borrow_mut() = Some(entries.clone());
            }
            let Ok(bytes) = serde_json::to_vec(&Snapshot {
                name: self.name.clone(),
                revision: self.revision.get(),
                entries,
            }) else {
                return false;
            };
            if bytes.len() > MAX_BYTES {
                return false;
            }
            let data = COPYDATASTRUCT {
                dwData: MAGIC,
                cbData: bytes.len() as u32,
                lpData: bytes.as_ptr() as *mut _,
            };
            let mut result = 0;
            SendMessageTimeoutW(
                host,
                WM_COPYDATA,
                self.icon.window_handle() as usize,
                &data as *const _ as isize,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                150,
                &mut result,
            ) != 0
                && result == MAGIC
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.icon.window_handle(), Some(client_proc), MAGIC);
        }
        if self.timer.get() != 0 {
            unsafe {
                KillTimer(null_mut(), self.timer.get());
            }
            CLIENTS.with(|c| c.borrow_mut().remove(&self.timer.get()));
        }
        // Another owner may still hold the inner tray-icon clone.
        if self.hidden.get() {
            let _ = self.icon.set_visible(true);
        }
    }
}

unsafe extern "system" fn client_proc(
    hwnd: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == *COMMAND {
        let client = CLIENTS.with(|clients| {
            clients
                .borrow()
                .values()
                .filter_map(Weak::upgrade)
                .find(|client| client.icon.window_handle() == hwnd)
        });
        if client.is_some_and(|client| client.accepts(wp as u32, lp as u32)) {
            // Dispatch synchronously on the owning thread after validation, so
            // another menu rebuild cannot reuse this native command id first.
            SendMessageW(hwnd, WM_COMMAND, wp, 0);
        }
        return 0;
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

unsafe extern "system" fn client_timer(_: HWND, _: u32, timer: usize, _: u32) {
    let client = CLIENTS.with(|c| c.borrow().get(&timer).and_then(Weak::upgrade));
    if let Some(client) = client {
        client.tick();
    }
}

struct App {
    pid: u32,
    snapshot: Snapshot,
    seen: Instant,
    submenu: Submenu,
    routes: HashMap<MenuId, u32>,
}

struct HostState {
    menu: Menu,
    apps: RefCell<HashMap<isize, App>>,
}

/// Keep this next to MotionHub's tray icon. Dropping it stops acknowledgements;
/// clients restore their own icons within one heartbeat, including after a crash.
pub struct Host {
    hwnd: HWND,
    state: Rc<HostState>,
}

impl Host {
    /// Read-only local diagnostics: process IDs whose menus the running Hub
    /// currently hosts. None means no responsive suite tray is available.
    pub fn hosted_processes() -> Option<Vec<u32>> {
        unsafe {
            let hwnd = FindWindowExW(
                HWND_MESSAGE,
                null_mut(),
                wide(CLASS).as_ptr(),
                std::ptr::null(),
            );
            if hwnd.is_null() || *STATUS == 0 {
                return None;
            }
            let query = |index| {
                let mut result = 0;
                (SendMessageTimeoutW(
                    hwnd,
                    *STATUS,
                    index,
                    MAGIC as isize,
                    SMTO_ABORTIFHUNG | SMTO_BLOCK,
                    200,
                    &mut result,
                ) != 0)
                    .then_some(result)
            };
            let count = query(0)?.checked_sub(1)?;
            if count > 32 {
                return None;
            }
            (1..=count)
                .map(|index| query(index).and_then(|pid| u32::try_from(pid).ok()))
                .collect()
        }
    }

    pub fn new(menu: Menu) -> Option<Self> {
        unsafe {
            let class = wide(CLASS);
            if !FindWindowExW(HWND_MESSAGE, null_mut(), class.as_ptr(), std::ptr::null()).is_null()
            {
                return None;
            }
            let instance = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(host_proc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return None;
            }
            let state = Rc::new(HostState {
                menu,
                apps: RefCell::default(),
            });
            HOSTS.with(|h| h.borrow_mut().insert(hwnd as isize, Rc::downgrade(&state)));
            if SetTimer(hwnd, 1, INTERVAL, None) == 0 {
                HOSTS.with(|h| h.borrow_mut().remove(&(hwnd as isize)));
                DestroyWindow(hwnd);
                return None;
            }
            Some(Self { hwnd, state })
        }
    }

    /// Call before the Hub handles its own menu events. Routes stay local to the
    /// tray thread; app commands run through the app's original native handler.
    pub fn dispatch(event: &MenuEvent) -> bool {
        let hosts: Vec<_> = HOSTS.with(|h| h.borrow().values().filter_map(Weak::upgrade).collect());
        for host in hosts {
            for (&hwnd, app) in host.apps.borrow().iter() {
                if let Some(&command) = app.routes.get(&event.id) {
                    if alive(hwnd, app.pid) && app.seen.elapsed() < EXPIRY {
                        unsafe {
                            // Let an Open/Settings action bring its window forward.
                            AllowSetForegroundWindow(app.pid);
                            PostMessageW(
                                hwnd as HWND,
                                *COMMAND,
                                command as usize,
                                app.snapshot.revision as isize,
                            );
                        }
                    }
                    return true;
                }
            }
        }
        false
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        HOSTS.with(|h| h.borrow_mut().remove(&(self.hwnd as isize)));
        unsafe {
            KillTimer(self.hwnd, 1);
            DestroyWindow(self.hwnd);
        }
        for app in self.state.apps.borrow().values() {
            let _ = self.state.menu.remove(&app.submenu);
        }
    }
}

fn alive(hwnd: isize, pid: u32) -> bool {
    let mut current = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd as HWND, &mut current);
    }
    current != 0 && current == pid
}

// Windows blocks commands from a normal Hub to an elevated app. Keep that
// app's icon visible instead of acknowledging an unusable shared menu.
fn same_integrity(hwnd: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 {
            return false;
        }
        if pid == GetCurrentProcessId() {
            return true;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let remote = integrity(process);
        CloseHandle(process);
        remote.is_some() && remote == integrity(GetCurrentProcess())
    }
}

unsafe fn integrity(process: HANDLE) -> Option<u32> {
    let mut token = null_mut();
    if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
        return None;
    }
    // usize gives the TOKEN_MANDATORY_LABEL and SID their required alignment.
    let mut buffer = [0usize; 128];
    let mut length = 0;
    let ok = GetTokenInformation(
        token,
        TokenIntegrityLevel,
        buffer.as_mut_ptr().cast(),
        std::mem::size_of_val(&buffer) as u32,
        &mut length,
    );
    CloseHandle(token);
    if ok == 0 {
        return None;
    }
    let label = &*(buffer.as_ptr() as *const TOKEN_MANDATORY_LABEL);
    let count = *GetSidSubAuthorityCount(label.Label.Sid);
    if count == 0 {
        return None;
    }
    Some(*GetSidSubAuthority(label.Label.Sid, u32::from(count - 1)))
}

fn populate(
    menu: &Submenu,
    entries: &[Entry],
    routes: &mut HashMap<MenuId, u32>,
) -> tray_icon::menu::Result<()> {
    for e in entries {
        if e.separator {
            menu.append(&PredefinedMenuItem::separator())?;
        } else if e.submenu {
            let child = Submenu::new(&e.text, e.enabled);
            populate(&child, &e.children, routes)?;
            menu.append(&child)?;
        } else if e.checked {
            let item = CheckMenuItem::new(&e.text, e.enabled, true, None);
            if e.enabled {
                routes.insert(item.id().clone(), e.id);
            }
            menu.append(&item)?;
        } else {
            let item = MenuItem::new(&e.text, e.enabled, None);
            if e.enabled {
                routes.insert(item.id().clone(), e.id);
            }
            menu.append(&item)?;
        }
    }
    Ok(())
}

fn valid(snapshot: &Snapshot) -> bool {
    fn entries_valid(entries: &[Entry], depth: usize, remaining: &mut usize) -> bool {
        if depth > 8 || entries.len() > *remaining {
            return false;
        }
        *remaining -= entries.len();
        entries.iter().all(|e| {
            e.text.len() <= 8192
                && (e.id <= u16::MAX as u32 || e.separator || e.submenu)
                && entries_valid(&e.children, depth + 1, remaining)
        })
    }
    matches!(
        snapshot.name.as_str(),
        "MotionBar"
            | "MotionEQ"
            | "MotionHabits"
            | "MotionLaunch"
            | "MotionMix"
            | "MotionMonitor"
            | "Motion Music"
            | "MotionNotch"
            | "MotionPlay"
    ) && !snapshot.entries.is_empty()
        && entries_valid(&snapshot.entries, 0, &mut 512)
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let host = HOSTS.with(|h| h.borrow().get(&(hwnd as isize)).and_then(Weak::upgrade));
    if let Some(host) = host {
        if msg == *STATUS && lp == MAGIC as isize {
            let Ok(apps) = host.apps.try_borrow() else {
                return 0;
            };
            let mut pids: Vec<_> = apps
                .iter()
                .filter(|(hwnd, app)| alive(**hwnd, app.pid) && app.seen.elapsed() < EXPIRY)
                .map(|(_, app)| app.pid)
                .collect();
            pids.sort_unstable();
            return if wp == 0 {
                pids.len() as isize + 1
            } else {
                pids.get(wp - 1).copied().unwrap_or(0) as isize
            };
        }
        if msg == WM_COPYDATA && lp != 0 {
            let data = &*(lp as *const COPYDATASTRUCT);
            if data.dwData != MAGIC || data.cbData as usize > MAX_BYTES || data.lpData.is_null() {
                return 0;
            }
            let bytes = std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize);
            let Ok(snapshot) = serde_json::from_slice::<Snapshot>(bytes) else {
                return 0;
            };
            if !valid(&snapshot) {
                return 0;
            }
            let mut pid = 0;
            if GetWindowThreadProcessId(wp as HWND, &mut pid) == 0 || !same_integrity(wp as HWND) {
                return 0;
            }
            let Ok(mut apps) = host.apps.try_borrow_mut() else {
                return 0;
            };
            if let Some(app) = apps.get_mut(&(wp as isize)) {
                if app.pid == pid && app.snapshot == snapshot {
                    app.seen = Instant::now();
                    return MAGIC as isize;
                }
            }
            if apps.len() >= 32 && !apps.contains_key(&(wp as isize)) {
                return 0;
            }
            let submenu = Submenu::new(&snapshot.name, true);
            let mut routes = HashMap::new();
            if populate(&submenu, &snapshot.entries, &mut routes).is_err() {
                return 0;
            }
            // Alphabetical app menus precede the Hub's own controls. Attach the
            // replacement before acknowledging, so hiding an icon is always safe.
            let position = apps
                .iter()
                .filter(|(key, app)| **key != wp as isize && app.snapshot.name < snapshot.name)
                .count();
            if host.menu.insert(&submenu, position).is_err() {
                return 0;
            }
            if let Some(old) = apps.remove(&(wp as isize)) {
                let _ = host.menu.remove(&old.submenu);
            }
            apps.insert(
                wp as isize,
                App {
                    pid,
                    snapshot,
                    seen: Instant::now(),
                    submenu,
                    routes,
                },
            );
            return MAGIC as isize;
        }
        if msg == WM_TIMER {
            if let Ok(mut apps) = host.apps.try_borrow_mut() {
                apps.retain(|hwnd, app| {
                    let keep = alive(*hwnd, app.pid) && app.seen.elapsed() < EXPIRY;
                    if !keep {
                        let _ = host.menu.remove(&app.submenu);
                    }
                    keep
                });
            }
            return 0;
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tray_icon::menu::ContextMenu;

    fn pump() {
        unsafe {
            let mut msg = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    fn until(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(12);
        while !condition() {
            assert!(
                Instant::now() < deadline,
                "native tray transition timed out"
            );
            pump();
        }
    }

    #[test]
    fn snapshot_preserves_nested_checks_disabled_items_and_empty_submenus() {
        let menu = Menu::new();
        let disabled = MenuItem::new("Status & details", false, None);
        let sub = Submenu::new("Profiles", true);
        let check = CheckMenuItem::new("Selected", true, true, None);
        sub.append(&check).unwrap();
        menu.append_items(&[
            &disabled,
            &PredefinedMenuItem::separator(),
            &sub,
            &Submenu::new("Empty", false),
        ])
        .unwrap();
        let entries = snapshot(menu.hpopupmenu(), 0, &mut 512).unwrap();
        assert!(!entries[0].enabled);
        assert_eq!(entries[0].text, "Status & details");
        assert!(entries[1].separator);
        assert!(entries[2].children[0].checked);
        assert!(entries[3].submenu);
        let wire = Snapshot {
            name: "MotionMix".into(),
            revision: 1,
            entries,
        };
        assert!(valid(&wire));
        let copy: Snapshot = serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
        assert_eq!(copy, wire);
        let recreated = Submenu::new("App", true);
        let mut routes = HashMap::new();
        populate(&recreated, &copy.entries, &mut routes).unwrap();
        assert_eq!(routes.len(), 1, "only the enabled leaf is routed");
        let mirrored = snapshot(recreated.hpopupmenu(), 0, &mut 512).unwrap();
        assert!(mirrored[2].children[0].checked);
        assert!(mirrored[3].submenu);
        assert!(snapshot(menu.hpopupmenu(), 0, &mut 1).is_none());
        let mut rejected = wire.clone();
        rejected.name = "Unrelated app".into();
        assert!(!valid(&rejected));
        rejected = wire;
        rejected.entries[0].id = 0x1_0000;
        assert!(!valid(&rejected));
    }

    // Executed only by the parent below. A separate process exercises Windows'
    // WM_COPYDATA marshalling and WM_COMMAND delivery, not an in-memory mock.
    #[test]
    #[ignore]
    fn client_process() {
        assert!(std::env::var_os("MOTION_TRAY_TEST_CHILD").is_some());
        let menu = Menu::new();
        let action = MenuItem::new("Open fixture", true, None);
        menu.append(&action).unwrap();
        let icon = tray_icon::Icon::from_rgba(vec![255; 16 * 16 * 4], 16, 16).unwrap();
        let tray = crate::TrayIconBuilder::new("MotionMix")
            .with_icon(icon)
            .with_menu(Box::new(menu.clone()))
            .build()
            .unwrap();
        until(|| tray.client.hidden.get());
        until(|| {
            MenuEvent::receiver()
                .try_recv()
                .is_ok_and(|e| e.id == *action.id())
        });
        let command = snapshot(menu.hpopupmenu(), 0, &mut 512).unwrap()[0].id;
        let revision = tray.client.revision.get();
        assert!(tray.client.accepts(command, revision));
        action.set_text("Changed before publication");
        unsafe {
            SendMessageW(
                tray.window_handle(),
                *COMMAND,
                command as usize,
                revision as isize,
            );
        }
        assert!(
            MenuEvent::receiver().try_recv().is_err(),
            "stale menu click was rejected"
        );
        action.set_text("Open fixture");
        tray.set_menu(Some(Box::new(menu.clone())));
        assert!(
            !tray.client.accepts(command, revision),
            "replacing a menu invalidates old commands even if its labels match"
        );
        action.set_text("Command received");
        until(|| !tray.client.hidden.get());
        action.set_text("Timeout fallback");
        until(|| tray.client.hidden.get());
        action.set_text("Recovered");
        until(|| {
            MenuEvent::receiver()
                .try_recv()
                .is_ok_and(|e| e.id == *action.id())
        });
        action.set_text("Restart requested");
        until(|| !tray.client.hidden.get());
        action.set_text("Fallback restored");
        until(|| tray.client.hidden.get());
        action.set_text("Reconnected");
        until(|| {
            MenuEvent::receiver()
                .try_recv()
                .is_ok_and(|e| e.id == *action.id())
        });
    }

    #[test]
    fn cross_process_commands_fallback_reconnect_and_cleanup() {
        let menu = Menu::new();
        let hub = MenuItem::new("Hub control", true, None);
        menu.append(&hub).unwrap();
        let mut host = Some(Host::new(menu.clone()).expect("test host"));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "windows::tests::client_process",
                "--ignored",
                "--nocapture",
            ])
            .env("MOTION_TRAY_TEST_CHILD", "1")
            .spawn()
            .unwrap();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            until(|| !host.as_ref().unwrap().state.apps.borrow().is_empty());
            assert_eq!(Host::hosted_processes(), Some(vec![child.id()]));
            assert_eq!(menu.items().len(), 2);
            let route = host
                .as_ref()
                .unwrap()
                .state
                .apps
                .borrow()
                .values()
                .next()
                .unwrap()
                .routes
                .keys()
                .next()
                .unwrap()
                .clone();
            assert!(Host::dispatch(&MenuEvent { id: route }));
            until(|| {
                host.as_ref()
                    .unwrap()
                    .state
                    .apps
                    .borrow()
                    .values()
                    .any(|a| a.snapshot.entries[0].text == "Command received")
            });
            // Simulate a hung Hub: its window remains alive but its message
            // loop stops answering. Clients must restore icons on timeout.
            std::thread::sleep(Duration::from_millis(2200));
            until(|| {
                host.as_ref()
                    .unwrap()
                    .state
                    .apps
                    .borrow()
                    .values()
                    .any(|a| a.snapshot.entries[0].text == "Recovered")
            });
            let route = host
                .as_ref()
                .unwrap()
                .state
                .apps
                .borrow()
                .values()
                .next()
                .unwrap()
                .routes
                .keys()
                .next()
                .unwrap()
                .clone();
            assert!(Host::dispatch(&MenuEvent { id: route }));
            until(|| {
                host.as_ref()
                    .unwrap()
                    .state
                    .apps
                    .borrow()
                    .values()
                    .any(|a| a.snapshot.entries[0].text == "Restart requested")
            });
            drop(host.take());
            assert_eq!(menu.items().len(), 1, "Hub controls survive removal");
            let deadline = Instant::now() + Duration::from_millis(2200);
            while Instant::now() < deadline {
                pump();
            }
            host = Some(Host::new(menu.clone()).unwrap());
            until(|| {
                host.as_ref()
                    .unwrap()
                    .state
                    .apps
                    .borrow()
                    .values()
                    .any(|a| a.snapshot.entries[0].text == "Reconnected")
            });
            let route = host
                .as_ref()
                .unwrap()
                .state
                .apps
                .borrow()
                .values()
                .next()
                .unwrap()
                .routes
                .keys()
                .next()
                .unwrap()
                .clone();
            assert!(Host::dispatch(&MenuEvent { id: route }));
            until(|| child.try_wait().unwrap().is_some());
            assert!(child.wait().unwrap().success());
            until(|| host.as_ref().unwrap().state.apps.borrow().is_empty());
            assert_eq!(menu.items().len(), 1, "dead app removed");
        }));
        if let Err(error) = run {
            let _ = child.kill();
            let _ = child.wait();
            std::panic::resume_unwind(error);
        }
    }
}
