# MotionShared

Crates shared by every Motion app, so they all look and move the same.

* **motion-theme**: the themes. Nine built in (Midnight, Daylight, Ember,
  Ocean, Aurora, Sunset, Forest, Sakura, Graphite); any `*.toml` in
  `%APPDATA%\Motion\themes` is loaded too. No UI dependency.
* **motion-ui**: egui look and feel: `style::Palette` (theme → egui colours),
  Segoe UI fonts, `anim` easings + `Follow`, `widgets` (toggle, segmented
  picker, buttons, cards, setting rows, keycaps), `winprefs` (Windows
  transparency / animation settings), `win` (themed title bar, Mica, single instance).

Use from an app next to this folder on the Desktop:

```toml
motion-theme = { path = "../../MotionShared/motion-theme" }
motion-ui = { path = "../../MotionShared/motion-ui" }
```

Used by MotionLaunch and MotionHub. egui version: 0.37.

## Shared Windows tray

`motion-tray` lets MotionHub present each running Motion app as a submenu in
one tray icon. Each app keeps its original commands, nested menus, disabled
items and checkmarks. Updates appear within about a second. Closing the Hub
does not quit the apps: their individual icons return automatically. Apps
started without the Hub keep their own icons and join when it starts.

The client wraps `tray-icon` 0.27 and runs on its existing Windows message
loop. A bounded `WM_COPYDATA` snapshot is acknowledged only after the Hub
attaches the menu; commands are posted to the original app and validated
against its current menu revision before invoking its native handler. A
one-second heartbeat detects a closed or unresponsive Hub. The Hub removes
stale clients after five seconds. Apps and Hub must run at the same Windows
integrity level; elevated apps otherwise keep a standalone icon.

Keep the wrapper alive for as long as the original icon and use its
`set_menu` when replacing a menu. MotionHub retains `Host` beside its icon
and calls `Host::dispatch` before handling its own menu commands. The
Windows-only Motion Music adapter retains its dedicated tray thread; other
platforms continue using fastframe-tray.

Rebuild and restart MotionHub and the tray apps to enable this behavior. Old
binaries keep their existing tray icons. No settings migration is needed.

Run `cargo test -p motion-tray` for native cross-process command routing,
menu snapshots, host shutdown/reconnect, and stale-client cleanup tests.

`cargo run -p motion-tray --example status` reports whether the running Hub
answers and lists the process IDs whose menus it currently hosts. This is a
read-only check of the installed processes, useful after rebuilding or updating.
