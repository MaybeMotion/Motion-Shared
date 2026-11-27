//! Themed controls shared by the Motion apps: toggle switch, segmented picker,
//! buttons, keycaps, cards and setting rows. All animations respect reduced motion.

use egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Margin, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui,
};

use crate::style::{mix, regular, semibold, Palette};

/// Background for cards (a step up from the window background).
pub fn card_fill(pal: &Palette) -> Color32 {
    mix(pal.background, pal.surface, 0.45)
}

/// A rounded panel that groups setting rows.
pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(card_fill(pal))
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(18, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Small heading above a card.
pub fn group_label(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.add_space(22.0);
    ui.label(RichText::new(text.to_uppercase()).font(semibold(11.5)).color(pal.faint));
    ui.add_space(8.0);
}

/// Hairline between rows inside a card.
pub fn divider(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, pal.border));
}

/// One setting: title and description on the left, a control on the right.
pub fn row(ui: &mut Ui, pal: &Palette, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    const PAD: f32 = 14.0;
    let width = ui.available_width();
    // The text wraps around however wide the control turned out last frame.
    let width_key = egui::Id::unique(("row-control-width", title));
    let control_w = ui.data(|d| d.get_temp::<f32>(width_key)).unwrap_or(240.0);
    let text_w = (width - control_w - 32.0).max(180.0);

    // Measure the text first so the row is exactly as tall as it needs to be.
    let title_g = ui.fonts_mut(|f| f.layout(title.to_string(), semibold(14.5), pal.text, text_w));
    let desc_g = (!desc.is_empty()).then(|| ui.fonts_mut(|f| f.layout(desc.to_string(), regular(12.5), pal.muted, text_w)));
    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 3.0);
    let height = (text_h + PAD * 2.0).max(60.0);

    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let mut y = rect.center().y - text_h / 2.0;
    ui.painter().galley(pos2(rect.left(), y), title_g.clone(), pal.text);
    y += title_g.size().y + 3.0;
    if let Some(g) = desc_g {
        ui.painter().galley(pos2(rect.left(), y), g, pal.muted);
    }

    // Controls are laid out right-to-left from the right edge, centred vertically.
    let control_rect = Rect::from_min_max(pos2(rect.left() + text_w + 12.0, rect.top()), rect.max);
    let used = ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(pos2(rect.left() + 180.0, rect.top()), control_rect.max))
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            control(ui)
        },
    );
    let new_w = used.response.rect.width();
    let new_w = if new_w.is_finite() && new_w >= 0.0 { new_w } else { 0.0 };
    if (new_w - control_w).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(width_key, new_w));
        ui.ctx().request_repaint();
    }
}

/// A row that's just a title and description (no control), using the full width.
pub fn info_row(ui: &mut Ui, pal: &Palette, title: &str, desc: &str) {
    const PAD: f32 = 14.0;
    let width = ui.available_width();
    let title_g = ui.fonts_mut(|f| f.layout(title.to_string(), semibold(14.5), pal.text, width));
    let desc_g = (!desc.is_empty()).then(|| ui.fonts_mut(|f| f.layout(desc.to_string(), regular(12.5), pal.muted, width)));
    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 3.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, (text_h + PAD * 2.0).max(52.0)), Sense::hover());
    let mut y = rect.center().y - text_h / 2.0;
    ui.painter().galley(pos2(rect.left(), y), title_g.clone(), pal.text);
    y += title_g.size().y + 3.0;
    if let Some(g) = desc_g {
        ui.painter().galley(pos2(rect.left(), y), g, pal.muted);
    }
}

/// An iOS-style switch. Returns a response that is `changed()` when flipped.
pub fn toggle(ui: &mut Ui, pal: &Palette, on: &mut bool, reduced: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, if reduced { 0.0 } else { 0.18 });
    let painter = ui.painter();
    let off_track = mix(pal.surface, pal.text, 0.12);
    painter.rect_filled(rect, CornerRadius::same(13), mix(off_track, pal.accent, t));
    let knob_r = if resp.hovered() { 10.0 } else { 9.0 };
    let x = egui::lerp(rect.left() + 13.0..=rect.right() - 13.0, t);
    painter.circle_filled(pos2(x, rect.center().y + 1.0), knob_r, Color32::from_black_alpha(40));
    painter.circle_filled(pos2(x, rect.center().y), knob_r, Color32::WHITE);
    resp
}

/// A row of options with a highlight that slides to the chosen one.
/// Returns true when the choice changed.
pub fn segmented(ui: &mut Ui, pal: &Palette, id: &str, options: &[&str], selected: &mut usize, reduced: bool) -> bool {
    let font = semibold(13.0);
    let seg_w = options
        .iter()
        .map(|o| ui.fonts_mut(|f| f.layout_no_wrap(o.to_string(), font.clone(), Color32::WHITE).size().x))
        .fold(0.0, f32::max)
        + 30.0;
    let size = vec2(seg_w * options.len() as f32 + 6.0, 34.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(9), mix(pal.surface, pal.background, 0.2));

    let mut changed = false;
    for (i, _) in options.iter().enumerate() {
        let seg = Rect::from_min_size(pos2(rect.left() + 3.0 + i as f32 * seg_w, rect.top() + 3.0), vec2(seg_w, 28.0));
        let r = ui.interact(seg, egui::Id::unique(("segment", id, i)), Sense::click());
        if r.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
    }
    let pos = ui.ctx().animate_value_with_time(
        egui::Id::unique(("segmented", id)),
        *selected as f32,
        if reduced { 0.0 } else { 0.2 },
    );
    let hl = Rect::from_min_size(pos2(rect.left() + 3.0 + pos * seg_w, rect.top() + 3.0), vec2(seg_w, 28.0));
    painter.rect_filled(hl, CornerRadius::same(7), pal.accent);

    for (i, label) in options.iter().enumerate() {
        let center = pos2(rect.left() + 3.0 + (i as f32 + 0.5) * seg_w, rect.center().y);
        let near = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0);
        painter.text(center, Align2::CENTER_CENTER, *label, font.clone(), mix(pal.muted, pal.on_accent, near));
    }
    changed
}

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    /// Red: for "Delete?" style confirmations.
    Danger,
}

pub fn button(ui: &mut Ui, pal: &Palette, text: &str, kind: ButtonKind) -> Response {
    let font = semibold(13.0);
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE));
    let size = vec2(galley.size().x + 30.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let (fill, fg) = match kind {
        ButtonKind::Primary => (mix(pal.accent, Color32::WHITE, 0.12 * hover), pal.on_accent),
        ButtonKind::Danger => (mix(pal.danger, Color32::WHITE, 0.12 * hover), Color32::WHITE),
        ButtonKind::Secondary => (mix(mix(pal.surface, pal.background, 0.1), pal.text, 0.06 + 0.06 * hover), pal.text),
    };
    let rect = if resp.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    if kind == ButtonKind::Secondary {
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Keys drawn like keyboard caps, e.g. [Alt] [Space].
pub fn keycaps(ui: &mut Ui, pal: &Palette, keys: &[&str]) {
    // Laid out right-to-left by the caller's row, so draw in reverse.
    for key in keys.iter().rev() {
        let font = semibold(12.5);
        let galley = ui.fonts_mut(|f| f.layout_no_wrap(key.to_string(), font.clone(), Color32::WHITE));
        let size = vec2((galley.size().x + 18.0).max(30.0), 30.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let cap = mix(pal.surface, pal.text, 0.06);
        let painter = ui.painter();
        painter.rect_filled(rect.translate(vec2(0.0, 2.0)), CornerRadius::same(7), mix(cap, Color32::BLACK, 0.35));
        painter.rect_filled(rect, CornerRadius::same(7), cap);
        painter.rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0, pal.border), StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, *key, font, pal.text);
    }
}

/// A short status line under a control, green for good news, red for problems.
pub fn status_line(ui: &mut Ui, pal: &Palette, text: &str, ok: bool) {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(regular(12.5))
                .color(if ok { pal.success } else { pal.danger }),
        )
        .wrap(),
    );
    ui.add_space(12.0);
}
