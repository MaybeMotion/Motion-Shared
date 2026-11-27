//! Fonts and the bridge from shared `motion-theme` colours to egui.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, Stroke};
use motion_theme::{Rgba, Theme};

/// Theme colours converted for egui, plus a few derived ones.
#[derive(Clone)]
pub struct Palette {
    pub dark: bool,
    pub background: Color32,
    /// Background used over the blur (theme background at `glass_opacity`).
    pub glass: Color32,
    pub surface: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selection: Color32,
    pub selection_text: Color32,
    pub selection_muted: Color32,
    pub border: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub shadow: Color32,
    pub radius: f32,
    /// True when the selected row is filled with a strong colour (e.g. Ember);
    /// apps then skip the little accent bar.
    pub bold_selection: bool,
}

pub fn color(rgba: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(rgba.r, rgba.g, rgba.b, rgba.a)
}

impl Palette {
    pub fn from_theme(theme: &Theme) -> Self {
        let col = &theme.colors;
        let shadow_alpha = if theme.is_dark() { 0.75 } else { 0.32 } * theme.style.shadow.clamp(0.0, 1.0);
        Self {
            dark: theme.is_dark(),
            background: color(col.background.faded(1.0)),
            glass: color(col.background.faded(theme.style.glass_opacity)),
            surface: color(col.surface),
            text: color(col.text),
            muted: color(col.text_muted),
            faint: color(col.text_faint),
            accent: color(col.accent),
            on_accent: color(col.on_accent),
            selection: color(col.selection),
            selection_text: color(col.selection_text),
            selection_muted: color(col.selection_text_muted),
            border: color(col.border),
            danger: color(col.danger),
            success: color(col.success),
            shadow: Color32::from_black_alpha((shadow_alpha * 255.0) as u8),
            radius: theme.style.corner_radius.clamp(0.0, 30.0),
            bold_selection: col.selection.a > 200,
        }
    }

    /// egui's own widget colours (text cursor, text selection, text boxes) to match.
    pub fn apply_to(&self, ctx: &egui::Context) {
        let dark = self.dark;
        let accent = self.accent;
        let field = mix(self.background, self.surface, 0.55);
        let border = self.border;
        let hover_border = mix(self.border, self.muted, 0.5);
        let text = self.text;
        ctx.global_style_mut(|s| {
            s.visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            s.visuals.text_cursor.stroke = Stroke::new(2.0, accent);
            s.visuals.selection.bg_fill = accent.gamma_multiply(0.35);
            s.visuals.selection.stroke = Stroke::new(1.5, accent);
            s.visuals.extreme_bg_color = field;
            s.visuals.text_edit_bg_color = Some(field);
            s.visuals.override_text_color = Some(text);
            for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.noninteractive] {
                w.bg_stroke = Stroke::new(1.0, border);
                w.corner_radius = egui::CornerRadius::same(8);
            }
            s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, hover_border);
            s.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
            s.visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);
            s.interaction.selectable_labels = false;
        });
    }
}

/// Blends two colours (t = 0 gives `a`, 1 gives `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Segoe UI (regular + semibold) straight from Windows, so nothing extra ships with the app.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");

    if let Ok(bytes) = std::fs::read(dir.join("segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".into());
    }

    let mut bold_family = Vec::new();
    if let Ok(bytes) = std::fs::read(dir.join("seguisb.ttf")) {
        fonts.font_data.insert("segoe-semibold".into(), Arc::new(FontData::from_owned(bytes)));
        bold_family.push("segoe-semibold".to_string());
    }
    // Fall back to the regular fonts for any missing glyphs.
    bold_family.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("semibold".into()), bold_family);

    // Code font: Cascadia Mono (Windows 11), else Consolas.
    for file in ["CascadiaMono.ttf", "consola.ttf"] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert("code".into(), Arc::new(FontData::from_owned(bytes)));
            fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "code".into());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn regular(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}
