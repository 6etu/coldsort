//! Thème visuel « froid / hacker minimal » et petits widgets dessinés à la main.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Response, RichText,
    Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui,
};
use std::collections::BTreeMap;

// --- Palette : nuit bleutée, ardoise, glace ---
pub const BG: Color32 = Color32::from_rgb(5, 9, 14);
pub const BG_TOP: Color32 = Color32::from_rgb(8, 15, 23);
pub const PANEL: Color32 = Color32::from_rgb(11, 19, 28);
pub const CARD: Color32 = Color32::from_rgb(12, 21, 30);
pub const CARD_SOFT: Color32 = Color32::from_rgb(9, 17, 25);
pub const INPUT_BG: Color32 = Color32::from_rgb(6, 12, 19);
pub const ROW_HOVER: Color32 = Color32::from_rgb(15, 28, 39);
pub const BORDER: Color32 = Color32::from_rgb(25, 41, 55);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(19, 32, 44);
pub const ACCENT: Color32 = Color32::from_rgb(127, 231, 255);
pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(176, 242, 255);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(74, 158, 180);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(15, 42, 53);
pub const TEXT: Color32 = Color32::from_rgb(220, 235, 242);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(159, 180, 193);
pub const MUTED: Color32 = Color32::from_rgb(104, 126, 142);
pub const MUTED_2: Color32 = Color32::from_rgb(63, 83, 97);
pub const GREEN: Color32 = Color32::from_rgb(116, 227, 181);
pub const YELLOW: Color32 = Color32::from_rgb(242, 204, 123);
pub const RED: Color32 = Color32::from_rgb(255, 130, 145);
pub const VIOLET: Color32 = Color32::from_rgb(179, 164, 255);

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.text_styles = [
        (TextStyle::Small, FontId::monospace(10.5)),
        (TextStyle::Body, FontId::monospace(12.5)),
        (TextStyle::Button, FontId::monospace(12.0)),
        (TextStyle::Heading, FontId::monospace(24.0)),
        (TextStyle::Monospace, FontId::monospace(12.5)),
    ]
    .into_iter()
    .collect::<BTreeMap<_, _>>();

    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size = vec2(32.0, 26.0);
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;

    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = INPUT_BG;
    v.faint_bg_color = PANEL;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(22, 58, 72);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = YELLOW;
    v.error_fg_color = RED;

    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.weak_bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SOFT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = Color32::from_rgb(13, 24, 34);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(13, 24, 34);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SOFT);
    v.widgets.inactive.corner_radius = CornerRadius::same(5);

    v.widgets.hovered.bg_fill = Color32::from_rgb(20, 38, 50);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(20, 38, 50);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_DIM);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.corner_radius = CornerRadius::same(5);

    v.widgets.active.bg_fill = Color32::from_rgb(24, 48, 62);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(24, 48, 62);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.active.corner_radius = CornerRadius::same(5);

    v.widgets.open.bg_fill = Color32::from_rgb(13, 24, 34);
    v.widgets.open.weak_bg_fill = Color32::from_rgb(13, 24, 34);
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_DIM);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.open.corner_radius = CornerRadius::same(5);

    style.visuals = v;
    ctx.set_style(style);
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Peint le fond quasi noir avec un dégradé vertical discret et un halo glacé en haut à droite.
pub fn paint_background(ui: &Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    let bands = 32;
    for i in 0..bands {
        let t0 = i as f32 / bands as f32;
        let t1 = (i + 1) as f32 / bands as f32;
        let col = lerp_color(BG_TOP, BG, (t0 * 1.6).min(1.0));
        let y0 = rect.top() + rect.height() * t0;
        let y1 = rect.top() + rect.height() * t1 + 0.5;
        painter.rect_filled(
            egui::Rect::from_min_max(pos2(rect.left(), y0), pos2(rect.right(), y1)),
            0.0,
            col,
        );
    }
    let glow_center = pos2(rect.right() - 160.0, rect.top() + 30.0);
    painter.circle_filled(glow_center, 420.0, Color32::from_rgba_unmultiplied(127, 231, 255, 4));
    painter.circle_filled(glow_center, 290.0, Color32::from_rgba_unmultiplied(127, 231, 255, 5));
    painter.circle_filled(glow_center, 170.0, Color32::from_rgba_unmultiplied(127, 231, 255, 5));
    let cool_center = pos2(rect.left() + 80.0, rect.bottom() - 60.0);
    painter.circle_filled(cool_center, 300.0, Color32::from_rgba_unmultiplied(70, 130, 190, 4));
}

pub fn card_frame() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(8.0)
        .inner_margin(Margin::same(16))
}

pub fn soft_card_frame() -> Frame {
    Frame::new()
        .fill(CARD_SOFT)
        .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(12, 8))
}

pub fn modal_frame() -> Frame {
    Frame::new()
        .fill(Color32::from_rgb(11, 21, 30))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 73, 90)))
        .corner_radius(10.0)
        .inner_margin(Margin::same(22))
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn mono(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text.into()).font(FontId::monospace(size)).color(color)
}

pub fn label(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.label(mono(text, size, color))
}

pub fn hsep(ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER_SOFT);
}

pub fn vsep(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER_SOFT);
}

pub fn section_title(ui: &mut Ui, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(3.0, 11.0), Sense::hover());
        ui.painter().rect_filled(rect, 1.0, ACCENT_DIM);
        label(ui, title, 11.0, MUTED);
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn button(ui: &mut Ui, text: &str, kind: BtnKind, height: f32) -> Response {
    button_impl(ui, text, kind, height, 12.0, 14.0)
}

pub fn button_small(ui: &mut Ui, text: &str, kind: BtnKind) -> Response {
    button_impl(ui, text, kind, 23.0, 10.5, 8.0)
}

fn button_impl(ui: &mut Ui, text: &str, kind: BtnKind, height: f32, font_size: f32, pad_x: f32) -> Response {
    let font = FontId::monospace(font_size);
    let text_w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x;
    let min_w = match kind {
        BtnKind::Primary | BtnKind::Secondary => 74.0,
        _ => height,
    };
    let width = (text_w + pad_x * 2.0).max(min_w);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let enabled = ui.is_enabled();
    let hovered = enabled && resp.hovered();
    let (bg, stroke, fg) = match kind {
        BtnKind::Primary => (
            if hovered { ACCENT_BRIGHT } else { ACCENT },
            Color32::TRANSPARENT,
            Color32::from_rgb(5, 14, 20),
        ),
        BtnKind::Secondary => (
            if hovered { Color32::from_rgb(21, 48, 62) } else { Color32::from_rgb(14, 32, 43) },
            if hovered { Color32::from_rgb(73, 145, 166) } else { Color32::from_rgb(42, 84, 101) },
            if hovered { ACCENT_BRIGHT } else { Color32::from_rgb(196, 238, 248) },
        ),
        BtnKind::Ghost => (
            if hovered { Color32::from_rgb(16, 29, 40) } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
            if hovered { TEXT } else { TEXT_SOFT },
        ),
        BtnKind::Danger => (
            if hovered { Color32::from_rgb(43, 19, 26) } else { Color32::TRANSPARENT },
            if hovered { Color32::from_rgb(106, 44, 56) } else { Color32::from_rgb(70, 34, 43) },
            if hovered { Color32::from_rgb(255, 158, 169) } else { Color32::from_rgb(230, 136, 149) },
        ),
    };
    let (bg, stroke_c, fg) = if enabled {
        (bg, stroke, fg)
    } else {
        (Color32::from_rgb(11, 19, 27), Color32::from_rgb(22, 34, 45), MUTED_2)
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 5.0, bg);
    }
    if stroke_c != Color32::TRANSPARENT {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, stroke_c), StrokeKind::Inside);
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Petit badge texte avec fond et bordure.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, border: Color32) -> Response {
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(4.0)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).font(FontId::monospace(10.0)).color(fg)).selectable(false));
        })
        .response
}

pub fn chip_tone(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 92);
    chip(ui, text, color, bg, border)
}

pub fn dot(ui: &mut Ui, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size * 0.5, color);
}

/// Pastille lumineuse ; le halo pulse doucement quand `active` est vrai.
pub fn pulse_dot(ui: &mut Ui, color: Color32, time: f32, active: bool, size: f32) {
    let box_size = size * 2.2;
    let (rect, _) = ui.allocate_exact_size(vec2(box_size, box_size), Sense::hover());
    let center = rect.center();
    if active {
        let phase = ((time * 2.2).sin() * 0.5 + 0.5) as f32;
        let halo_r = size * 0.75 + phase * size * 0.55;
        let alpha = (58.0 * (1.0 - phase * 0.55)).round().clamp(0.0, 255.0) as u8;
        ui.painter().circle_filled(center, halo_r, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
    }
    ui.painter().circle_filled(center, size * 0.42, color);
}

/// Interrupteur à bascule ; retourne vrai si l'utilisateur vient de le changer.
pub fn toggle_switch(ui: &mut Ui, value: &mut bool, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    let interactive = enabled && ui.is_enabled();
    let hovered = interactive && resp.hovered();
    let mut changed = false;
    if interactive && resp.clicked() {
        *value = !*value;
        changed = true;
    }
    let on = *value;
    let painter = ui.painter();
    let (track, knob) = if !interactive {
        (Color32::from_rgb(16, 25, 34), MUTED_2)
    } else if on {
        (if hovered { ACCENT_BRIGHT } else { ACCENT }, Color32::from_rgb(5, 16, 22))
    } else {
        (
            if hovered { Color32::from_rgb(33, 52, 66) } else { Color32::from_rgb(23, 38, 50) },
            if hovered { TEXT_SOFT } else { MUTED },
        )
    };
    painter.rect_filled(rect, 10.0, track);
    if !on && interactive {
        painter.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, if hovered { ACCENT_DIM } else { Color32::from_rgb(42, 62, 78) }), StrokeKind::Inside);
    }
    let knob_x = if on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    painter.circle_filled(pos2(knob_x, rect.center().y), 6.5, knob);
    if interactive && hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    changed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Partial,
    Checked,
}

/// Case à cocher dessinée ; retourne vrai si cliquée (si activée).
pub fn check_box(ui: &mut Ui, state: CheckState, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
    let interactive = enabled && ui.is_enabled();
    let hovered = interactive && resp.hovered();
    let clicked = interactive && resp.clicked();
    let (fill, border) = match state {
        CheckState::Checked => (ACCENT, ACCENT),
        CheckState::Partial => (Color32::from_rgb(40, 78, 92), ACCENT_DIM),
        CheckState::Unchecked => (
            if hovered { Color32::from_rgb(16, 32, 43) } else { Color32::TRANSPARENT },
            if hovered { ACCENT_DIM } else if interactive { Color32::from_rgb(48, 70, 86) } else { Color32::from_rgb(26, 38, 49) },
        ),
    };
    let fill = if interactive { fill } else { Color32::from_rgb(11, 19, 27) };
    let border = if interactive { border } else { Color32::from_rgb(26, 38, 49) };
    let painter = ui.painter();
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, 3.0, fill);
    }
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let fg = Color32::from_rgb(5, 16, 22);
    match state {
        CheckState::Checked => {
            painter.line_segment([pos2(rect.left() + 3.5, rect.center().y), pos2(rect.left() + 6.8, rect.bottom() - 3.8)], Stroke::new(1.8_f32, fg));
            painter.line_segment([pos2(rect.left() + 6.8, rect.bottom() - 3.8), pos2(rect.right() - 3.2, rect.top() + 4.2)], Stroke::new(1.8_f32, fg));
        }
        CheckState::Partial => {
            painter.line_segment([pos2(rect.left() + 4.0, rect.center().y), pos2(rect.right() - 4.0, rect.center().y)], Stroke::new(1.8_f32, ACCENT_BRIGHT));
        }
        CheckState::Unchecked => {}
    }
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    clicked
}

/// Ligne case à cocher + libellé cliquable.
pub fn checkbox_row(ui: &mut Ui, value: &mut bool, text: &str, enabled: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let cs = if *value { CheckState::Checked } else { CheckState::Unchecked };
        if check_box(ui, cs, enabled) {
            *value = !*value;
            changed = true;
        }
        let color = if !enabled || !ui.is_enabled() { MUTED_2 } else { TEXT_SOFT };
        let resp = ui.add(egui::Label::new(mono(text, 11.5, color)).sense(Sense::click()));
        if enabled && ui.is_enabled() && resp.clicked() {
            *value = !*value;
            changed = true;
        }
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    });
    changed
}

pub fn nav_tab(ui: &mut Ui, text: &str, active: bool) -> Response {
    let font = FontId::monospace(12.5);
    let text_w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(text_w + 30.0, 66.0), Sense::click());
    let hovered = resp.hovered();
    let color = if active { ACCENT } else if hovered { TEXT } else { TEXT_SOFT };
    let painter = ui.painter();
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    if active {
        painter.line_segment(
            [pos2(rect.left() + 10.0, rect.bottom() - 1.5), pos2(rect.right() - 10.0, rect.bottom() - 1.5)],
            Stroke::new(2.0_f32, ACCENT),
        );
    } else if hovered {
        painter.line_segment(
            [pos2(rect.left() + 14.0, rect.bottom() - 1.5), pos2(rect.right() - 14.0, rect.bottom() - 1.5)],
            Stroke::new(1.0_f32, ACCENT_DIM),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Puce de filtre (méthode, statut…) avec état actif.
pub fn filter_chip(ui: &mut Ui, text: &str, active: bool) -> Response {
    let font = FontId::monospace(11.0);
    let text_w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(text_w + 22.0, 26.0), Sense::click());
    let hovered = resp.hovered();
    let (bg, stroke, fg) = if active {
        (Color32::from_rgb(16, 45, 56), ACCENT_DIM, ACCENT)
    } else if hovered {
        (Color32::from_rgb(16, 29, 40), Color32::from_rgb(40, 62, 78), TEXT)
    } else {
        (Color32::TRANSPARENT, BORDER, MUTED)
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 13.0, bg);
    }
    painter.rect_stroke(rect, 13.0, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Logo discret : flocon à six branches.
pub fn draw_logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let c = rect.center();
    let painter = ui.painter();
    let r = size * 0.36;
    for i in 0..6 {
        let angle = std::f32::consts::PI * 2.0 * (i as f32) / 6.0 + std::f32::consts::FRAC_PI_6;
        let dir = vec2(angle.cos(), angle.sin());
        let end = c + dir * r;
        painter.line_segment([c, end], Stroke::new(1.4_f32, ACCENT));
        // petite branche à l'extrémité
        let branch_base = c + dir * (r * 0.62);
        for sign in [-1.0f32, 1.0] {
            let a2 = angle + sign * 0.95;
            let b = branch_base + vec2(a2.cos(), a2.sin()) * (r * 0.32);
            painter.line_segment([branch_base, b], Stroke::new(1.0_f32, ACCENT_DIM));
        }
    }
    painter.circle_filled(c, 2.0, ACCENT_BRIGHT);
}

pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    ui.add(
        TextEdit::singleline(value)
            .desired_width(width)
            .hint_text(RichText::new(hint).font(FontId::monospace(11.5)).color(MUTED_2))
            .font(FontId::monospace(12.0))
            .text_color(TEXT)
            .margin(Margin::symmetric(10, 7)),
    )
}

pub fn text_area(ui: &mut Ui, value: &mut String, hint: &str, rows: usize, width: f32) -> Response {
    ui.add(
        TextEdit::multiline(value)
            .desired_width(width)
            .desired_rows(rows)
            .hint_text(RichText::new(hint).font(FontId::monospace(11.5)).color(MUTED_2))
            .font(FontId::monospace(12.0))
            .text_color(TEXT)
            .margin(Margin::symmetric(10, 8)),
    )
}
