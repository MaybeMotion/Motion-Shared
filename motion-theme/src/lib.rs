//! Shared themes for every Motion app.
//!
//! A theme is a small TOML file (see `themes/midnight.toml`). Three themes are
//! built in; any `*.toml` file in `%APPDATA%\Motion\themes` is loaded too, so
//! one folder of themes works across MotionLaunch, MotionMusic and MotionStream.
//! A user theme with the same file name as a built-in one replaces it.
//!
//! This crate has no UI dependency: colours are plain RGBA. Each app converts
//! them to its own toolkit's colour type.

pub mod suite;

use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The id of the theme used when nothing else is chosen.
pub const DEFAULT_THEME: &str = "midnight";

const BUILTIN: [(&str, &str); 9] = [
    ("midnight", include_str!("../themes/midnight.toml")),
    ("daylight", include_str!("../themes/daylight.toml")),
    ("ember", include_str!("../themes/ember.toml")),
    ("ocean", include_str!("../themes/ocean.toml")),
    ("aurora", include_str!("../themes/aurora.toml")),
    ("sunset", include_str!("../themes/sunset.toml")),
    ("forest", include_str!("../themes/forest.toml")),
    ("sakura", include_str!("../themes/sakura.toml")),
    ("graphite", include_str!("../themes/graphite.toml")),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Theme {
    /// File name without `.toml`; filled in when loading.
    #[serde(skip)]
    pub id: String,
    /// Shown in menus, e.g. "Midnight".
    pub name: String,
    pub mode: Mode,
    pub colors: Colors,
    #[serde(default)]
    pub style: Style,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Colors {
    /// Main window/panel background.
    pub background: Rgba,
    /// Raised elements on the background: key hints, placeholders.
    pub surface: Rgba,
    pub text: Rgba,
    /// Secondary text (subtitles).
    pub text_muted: Rgba,
    /// Hints and labels.
    pub text_faint: Rgba,
    pub accent: Rgba,
    /// Text drawn on top of the accent colour.
    pub on_accent: Rgba,
    /// Highlight behind the selected row.
    pub selection: Rgba,
    pub selection_text: Rgba,
    pub selection_text_muted: Rgba,
    /// Dividers and outlines.
    pub border: Rgba,
    pub danger: Rgba,
    pub success: Rgba,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// Corner radius of windows/panels, in points.
    pub corner_radius: f32,
    /// How opaque the background is over a blurred backdrop (0 = clear, 1 = solid, no blur).
    pub glass_opacity: f32,
    /// Strength of drop shadows, 0..1.
    pub shadow: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            corner_radius: 12.0,
            glass_opacity: 0.75,
            shadow: 0.5,
        }
    }
}

/// An sRGB colour with straight (not premultiplied) alpha.
/// Written in theme files as `"#RRGGBB"` or `"#RRGGBBAA"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Same colour with its alpha multiplied by `factor` (0..1).
    pub fn faded(self, factor: f32) -> Self {
        Self {
            a: (self.a as f32 * factor.clamp(0.0, 1.0)).round() as u8,
            ..self
        }
    }
}

impl FromStr for Rgba {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let hex = s.trim().trim_start_matches('#');
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("bad colour \"{s}\""));
        match hex.len() {
            6 => Ok(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Ok(Self { r: byte(0)?, g: byte(2)?, b: byte(4)?, a: byte(6)? }),
            _ => Err(format!("colour \"{s}\" should look like #RRGGBB or #RRGGBBAA")),
        }
    }
}

impl std::fmt::Display for Rgba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }
}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl Theme {
    pub fn parse(id: &str, toml_text: &str) -> Result<Self, String> {
        let mut theme: Theme = toml::from_str(toml_text).map_err(|e| format!("{id}.toml: {e}"))?;
        theme.id = id.to_string();
        Ok(theme)
    }

    pub fn is_dark(&self) -> bool {
        self.mode == Mode::Dark
    }
}

/// The three themes that ship inside every Motion app.
pub fn builtin_themes() -> Vec<Theme> {
    BUILTIN
        .iter()
        .map(|(id, text)| Theme::parse(id, text).expect("built-in theme is valid"))
        .collect()
}

/// Folder shared by all Motion apps: `%APPDATA%\Motion` on Windows,
/// `~/Library/Application Support/Motion` on macOS, `$XDG_CONFIG_HOME/Motion`
/// (or `~/.config/Motion`) elsewhere.
pub fn motion_dir() -> PathBuf {
    let env = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("Motion")
}

/// `<motion_dir>/themes` (see [`motion_dir`]) — shared by all Motion apps.
pub fn themes_dir() -> PathBuf {
    motion_dir().join("themes")
}

/// Built-in themes plus any valid user themes. Returns the themes and a list
/// of problems with user theme files (bad files are skipped, never fatal).
pub fn load_themes() -> (Vec<Theme>, Vec<String>) {
    let mut themes = builtin_themes();
    let mut problems = Vec::new();
    if let Ok(entries) = std::fs::read_dir(themes_dir()) {
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            let id = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            let parsed = std::fs::read_to_string(&path)
                .map_err(|e| format!("{id}.toml: {e}"))
                .and_then(|text| Theme::parse(&id, &text));
            match parsed {
                Ok(theme) => match themes.iter_mut().find(|t| t.id == id) {
                    Some(existing) => *existing = theme,
                    None => themes.push(theme),
                },
                Err(e) => problems.push(e),
            }
        }
    }
    (themes, problems)
}

/// Finds a theme by id, falling back to the default.
pub fn find<'a>(themes: &'a [Theme], id: &str) -> &'a Theme {
    themes
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(id))
        .or_else(|| themes.iter().find(|t| t.id == DEFAULT_THEME))
        .unwrap_or(&themes[0])
}

/// Creates the shared themes folder with a commented example to copy from.
pub fn ensure_themes_dir() -> PathBuf {
    let dir = themes_dir();
    let _ = std::fs::create_dir_all(&dir);
    let example = dir.join("example.toml.txt");
    if !example.exists() {
        let text = format!(
            "# Copy this file, rename it to something like  my-theme.toml , and edit the colours.\n\
             # Every Motion app loads all *.toml files in this folder (restart the app to see new ones).\n\
             # Colours are #RRGGBB or #RRGGBBAA (the last two digits are opacity).\n\n{}",
            BUILTIN[0].1
        );
        let _ = std::fs::write(example, text);
    }
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_parse() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 9);
        // Every theme must be readable: text clearly differs from the background.
        for t in &themes {
            let lum = |c: Rgba| 0.2126 * c.r as f32 + 0.7152 * c.g as f32 + 0.0722 * c.b as f32;
            let gap = (lum(t.colors.text) - lum(t.colors.background)).abs();
            assert!(gap > 150.0, "{} text contrast too low ({gap})", t.id);
        }
        assert_eq!(find(&themes, "EMBER").name, "Ember");
        assert_eq!(find(&themes, "nope").id, DEFAULT_THEME);
    }

    #[test]
    fn colours_round_trip() {
        let c: Rgba = "#7C5CFF".parse().unwrap();
        assert_eq!(c, Rgba::rgb(0x7C, 0x5C, 0xFF));
        let c: Rgba = "#FFFFFF14".parse().unwrap();
        assert_eq!(c.a, 0x14);
        assert_eq!(c.to_string(), "#FFFFFF14");
        assert!("#12345".parse::<Rgba>().is_err());
    }
}
