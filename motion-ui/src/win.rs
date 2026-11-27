//! Window helpers for normal (framed) Motion app windows: a title bar in the
//! theme's colours, an optional Mica backdrop, and the single-instance check.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, MessageBoxW, SetForegroundWindow, SetWindowPos, ShowWindow, MB_ICONWARNING, MB_OK,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, SW_SHOW,
};

/// Windows only repaints the title bar's light/dark look when the frame changes.
unsafe fn refresh_frame(h: HWND) {
    let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
}

unsafe fn set_dwm_u32(h: HWND, attr: DWMWINDOWATTRIBUTE, value: u32) {
    let _ = DwmSetWindowAttribute(h, attr, &value as *const u32 as *const _, std::mem::size_of::<u32>() as u32);
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

/// Colours a normal window's title bar to match the theme (Windows 11; ignored on 10).
pub fn style_title_bar(hwnd_raw: isize, dark: bool, caption: [u8; 3], text: [u8; 3]) {
    let h = hwnd(hwnd_raw);
    let colorref = |c: [u8; 3]| c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16;
    unsafe {
        set_dwm_u32(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
        set_dwm_u32(h, DWMWA_CAPTION_COLOR, colorref(caption));
        set_dwm_u32(h, DWMWA_TEXT_COLOR, colorref(text));
        refresh_frame(h);
    }
}

/// Mica: Windows 11's soft, wallpaper-tinted backdrop for main windows.
/// With it on, anything the app leaves transparent shows the Mica through,
/// title bar included (don't colour the caption: that turns Mica off). Returns false where Windows can't do it (Windows 10,
/// Windows 11 before 22H2), in which case the app should draw solid.
pub fn set_mica(hwnd_raw: isize, on: bool, dark: bool) -> bool {
    const DWMSBT_NONE: u32 = 1;
    const DWMSBT_MAINWINDOW: u32 = 2; // Mica
    let supported = crate::winprefs::windows_build() >= 22621;
    let h = hwnd(hwnd_raw);
    let on = on && supported;
    unsafe {
        set_dwm_u32(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
        if on {
            // A custom caption colour switches Mica off, so hand it back to Windows.
            const COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
            set_dwm_u32(h, DWMWA_CAPTION_COLOR, COLOR_DEFAULT);
            set_dwm_u32(h, DWMWA_TEXT_COLOR, COLOR_DEFAULT);
        }
        // The backdrop is drawn in the frame, so the frame covers the whole window.
        let m = if on { -1 } else { 0 };
        let margins = MARGINS {
            cxLeftWidth: m,
            cxRightWidth: m,
            cyTopHeight: m,
            cyBottomHeight: m,
        };
        let _ = DwmExtendFrameIntoClientArea(h, &margins);
        set_dwm_u32(h, DWMWA_SYSTEMBACKDROP_TYPE, if on { DWMSBT_MAINWINDOW } else { DWMSBT_NONE });
        refresh_frame(h);
    }
    on
}

/// Returns false if this app is already running (after bringing that copy
/// to the front). `name` is a unique mutex name like "MotionHub.SingleInstance";
/// `title` is the window title to look for.
pub fn claim_single_instance(name: &str, title: &str) -> bool {
    unsafe {
        // The handle is deliberately never closed: the mutex lives as long as the process.
        let mutex_name = wide(&format!("Local\\{name}"));
        let _mutex = CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let title = wide(title);
            if let Ok(existing) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                if !existing.is_invalid() {
                    let _ = ShowWindow(existing, if IsIconic(existing).as_bool() { SW_RESTORE } else { SW_SHOW });
                    let _ = SetForegroundWindow(existing);
                }
            }
            return false;
        }
    }
    true
}

/// A plain Windows warning box (for problems before any window exists).
pub fn warn(title: &str, message: &str) {
    let t = wide(title);
    let m = wide(message);
    unsafe {
        MessageBoxW(None, PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONWARNING);
    }
}

/// A NUL-terminated UTF-16 string for Win32 calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
