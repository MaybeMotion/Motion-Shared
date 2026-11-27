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
