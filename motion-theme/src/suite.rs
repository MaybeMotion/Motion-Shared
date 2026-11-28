//! Suite-wide look settings, shared by every Motion app:
//! `%APPDATA%\Motion\suite.toml`.
//!
//! MotionHub writes it when "Use this theme in all Motion apps" is on. An app
//! that wants to follow it:
//!
//! ```ignore
//! // At start-up (None = no suite file yet: keep the app's own setting).
//! if let Some(suite) = motion_theme::suite::load() {
//!     if let Some(theme) = &suite.theme { use_theme(theme); }
//! }
//! // Afterwards, live: called on a background thread whenever the file changes.
//! motion_theme::suite::watch(move |suite| { /* send it to the UI, request a repaint */ });
//! ```
//!
//! Every field is optional, so new ones can be added without breaking anything.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suite {
    /// Theme id, e.g. "midnight" (see `crate::find`).
    pub theme: Option<String>,
    /// "auto", "full" or "reduced".
    pub animations: Option<String>,
    /// Which app wrote it last, e.g. "MotionHub".
    pub written_by: Option<String>,
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Motion").join("suite.toml")
}

/// The shared settings, or None if no app has written them yet.
pub fn load() -> Option<Suite> {
    let text = std::fs::read_to_string(path()).ok()?;
    toml::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Writes the shared settings (never leaves a half-written file).
pub fn save(suite: &Suite) -> std::io::Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = toml::to_string_pretty(suite).map_err(std::io::Error::other)?;
    let text = format!("# Look settings shared by the Motion apps (written by {}).\n\n{body}", suite.written_by.as_deref().unwrap_or("a Motion app"));
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &p)
}

/// Calls `on_change` (on a background thread) whenever suite.toml changes.
/// It only looks at the file's modified time every 1.5 s, so it costs nothing.
pub fn watch(on_change: impl Fn(Suite) + Send + 'static) {
    std::thread::spawn(move || {
        let stamp = || std::fs::metadata(path()).and_then(|m| m.modified()).ok();
        let mut last: Option<SystemTime> = stamp();
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            let now = stamp();
            if now != last {
                last = now;
                if let Some(s) = load() {
                    on_change(s);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_partial_and_unknown_fields() {
        let s: Suite = toml::from_str("theme = \"ember\"\nsomething_new = 3").unwrap();
        assert_eq!(s.theme.as_deref(), Some("ember"));
        assert_eq!(s.animations, None);
        let round: Suite = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        assert_eq!(round, s);
    }
}
