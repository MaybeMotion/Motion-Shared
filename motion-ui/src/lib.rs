//! The shared look and feel of the Motion apps, for egui.
//!
//! * [`style`]   — theme colours converted for egui ([`style::Palette`]), Segoe UI fonts.
//! * [`anim`]    — easing curves and a smoothly-following value.
//! * [`widgets`] — toggle, segmented picker, buttons, cards, setting rows, keycaps.
//! * [`winprefs`] — the Windows settings every Motion app follows (transparency, animations).
//! * [`win`]     — window helpers: themed title bar, Mica backdrop, single instance.
//!
//! Colours come from `motion-theme`, so every app draws with the same themes.

pub mod anim;
pub mod style;
pub mod widgets;
pub mod win;
pub mod winprefs;

pub use motion_theme;
