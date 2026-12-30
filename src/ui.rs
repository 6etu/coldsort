//! Thème minimal monochrome : fond sombre, texte seul, aucune couleur, coins nets.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Response,
    RichText, Sense, Shadow, Stroke, StrokeKind, TextEdit, TextStyle, Ui,
};
use std::collections::BTreeMap;

// --- Palette : noir, gris, blanc (aucune teinte) ---
pub const BG: Color32 = Color32::from_rgb(10, 10, 10);
pub const PANEL: Color32 = Color32::from_rgb(14, 14, 14);
pub const CARD: Color32 = Color32::from_rgb(13, 13, 13);
pub const INPUT_BG: Color32 = Color32::from_rgb(7, 7, 7);
pub const ROW_HOVER: Color32 = Color32::from_rgb(21, 21, 21);
pub const BORDER: Color32 = Color32::from_rgb(42, 42, 42);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(28, 28, 28);
pub const ACCENT: Color32 = Color32::from_rgb(235, 235, 235);
pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(255, 255, 255);
/// Accent unique ambre signal : uniquement dans la whitelist de la spec §1.5
/// (piste du toggle activé, soulignement de l'onglet actif, remplissage de la
/// barre du job en cours, carré « à vérifier »/erreurs > 0 doublé de son texte).
pub const SIGNAL: Color32 = Color32::from_rgb(232, 163, 61);
pub const TEXT: Color32 = Color32::from_rgb(232, 232, 232);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(176, 176, 176);
pub const MUTED: Color32 = Color32::from_rgb(122, 122, 122);
pub const MUTED_2: Color32 = Color32::from_rgb(84, 84, 84);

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

    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size = vec2(32.0, 24.0);
    style.spacing.scroll.bar_width = 4.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    // Barre de défilement visible au repos sur tous les écrans (journal, règles, réglages, plan).
    style.spacing.scroll.dormant_handle_opacity = 0.55;

    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(70, 70, 70));
    v.window_corner_radius = CornerRadius::same(0);
    v.menu_corner_radius = CornerRadius::same(0);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.extreme_bg_color = INPUT_BG;
    v.faint_bg_color = PANEL;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(44, 44, 44);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT_BRIGHT);
    v.hyperlink_color = TEXT;
    v.warn_fg_color = TEXT_SOFT;
    v.error_fg_color = ACCENT_BRIGHT;

    v.widgets.noninteractive.bg_fill = BG;
    v.widgets.noninteractive.weak_bg_fill = BG;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SOFT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(0);

    v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(16, 16, 16);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SOFT);
    v.widgets.inactive.corner_radius = CornerRadius::same(2);

    v.widgets.hovered.bg_fill = ROW_HOVER;
    v.widgets.hovered.weak_bg_fill = ROW_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEXT_SOFT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.corner_radius = CornerRadius::same(2);

    v.widgets.active.bg_fill = Color32::from_rgb(30, 30, 30);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(30, 30, 30);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, SIGNAL);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, ACCENT_BRIGHT);
    v.widgets.active.corner_radius = CornerRadius::same(2);

    v.widgets.open.bg_fill = Color32::from_rgb(16, 16, 16);
    v.widgets.open.weak_bg_fill = Color32::from_rgb(16, 16, 16);
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, TEXT_SOFT);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.open.corner_radius = CornerRadius::same(2);

    style.visuals = v;
    ctx.set_style(style);
}

/// Fond uni : un simple aplat sombre, sans dégradé ni halo.
pub fn paint_background(ui: &Ui) {
    ui.painter().rect_filled(ui.max_rect(), 0.0, BG);
}

pub fn card_frame() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(0.0)
        .inner_margin(Margin::same(16))
}

pub fn modal_frame() -> Frame {
    Frame::new()
        .fill(Color32::from_rgb(14, 14, 14))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(70, 70, 70)))
        .corner_radius(0.0)
        .inner_margin(Margin::same(22))
}

pub fn mono(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text.into())
        .font(FontId::monospace(size))
        .color(color)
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
        label(ui, "#", 11.0, MUTED_2);
        label(ui, title, 11.0, TEXT_SOFT);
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

fn button_impl(
    ui: &mut Ui,
    text: &str,
    kind: BtnKind,
    height: f32,
    font_size: f32,
    pad_x: f32,
) -> Response {
    let font = FontId::monospace(font_size);
    let text_w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), TEXT)
        .size()
        .x;
    let min_w = match kind {
        BtnKind::Primary | BtnKind::Secondary => 74.0,
        _ => height,
    };
    let width = (text_w + pad_x * 2.0).max(min_w);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let enabled = ui.is_enabled();
    let hovered = enabled && resp.hovered();
    let (bg, stroke, fg) = match kind {
        // action principale : bloc clair, texte sombre (inversion vidéo, comme un terminal)
        BtnKind::Primary => (
            if hovered { ACCENT_BRIGHT } else { ACCENT },
            Color32::TRANSPARENT,
            BG,
        ),
        BtnKind::Secondary => (
            if hovered {
                ROW_HOVER
            } else {
                Color32::TRANSPARENT
            },
            if hovered { TEXT_SOFT } else { BORDER },
            if hovered { TEXT } else { TEXT_SOFT },
        ),
        BtnKind::Ghost => (
            if hovered {
                ROW_HOVER
            } else {
                Color32::TRANSPARENT
            },
            Color32::TRANSPARENT,
            if hovered { TEXT } else { MUTED },
        ),
        BtnKind::Danger => (
            if hovered {
                Color32::from_rgb(38, 38, 38)
            } else {
                Color32::TRANSPARENT
            },
            if hovered {
                ACCENT_BRIGHT
            } else {
                Color32::from_rgb(88, 88, 88)
            },
            if hovered { ACCENT_BRIGHT } else { TEXT },
        ),
    };
    let (bg, stroke_c, fg) = if enabled {
        (bg, stroke, fg)
    } else {
        (Color32::TRANSPARENT, BORDER_SOFT, MUTED_2)
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 2.0, bg);
    }
    if stroke_c != Color32::TRANSPARENT {
        painter.rect_stroke(
            rect,
            2.0,
            Stroke::new(1.0_f32, stroke_c),
            StrokeKind::Inside,
        );
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Étiquette de catégorie : texte encadré, sans remplissage ni couleur.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32) -> Response {
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(2.0)
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).font(FontId::monospace(10.0)).color(fg))
                    .selectable(false),
            );
        })
        .response
}

/// Petit carré plein (marqueur de statut), sans arrondi.
pub fn dot(ui: &mut Ui, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let s = (size * 0.62).max(3.0);
    ui.painter().rect_filled(
        egui::Rect::from_center_size(rect.center(), vec2(s, s)),
        0.0,
        color,
    );
}

/// Interrupteur à bascule ; retourne vrai si l'utilisateur vient de le changer.
pub fn toggle_switch(ui: &mut Ui, value: &mut bool, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::click());
    let interactive = enabled && ui.is_enabled();
    let hovered = interactive && resp.hovered();
    let mut changed = false;
    if interactive && resp.clicked() {
        *value = !*value;
        changed = true;
    }
    let on = *value;
    let painter = ui.painter();
    let (track, border, knob) = if !interactive {
        (Color32::TRANSPARENT, BORDER_SOFT, MUTED_2)
    } else if on {
        (SIGNAL, SIGNAL, BG)
    } else {
        (
            Color32::TRANSPARENT,
            if hovered {
                TEXT_SOFT
            } else {
                Color32::from_rgb(74, 74, 74)
            },
            if hovered { TEXT_SOFT } else { MUTED },
        )
    };
    if track != Color32::TRANSPARENT {
        painter.rect_filled(rect, 2.0, track);
    }
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let knob_x = if on {
        rect.right() - 9.0
    } else {
        rect.left() + 9.0
    };
    let knob_rect = egui::Rect::from_center_size(pos2(knob_x, rect.center().y), vec2(8.0, 8.0));
    painter.rect_filled(knob_rect, 0.0, knob);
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
    let (rect, resp) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::click());
    let interactive = enabled && ui.is_enabled();
    let hovered = interactive && resp.hovered();
    let clicked = interactive && resp.clicked();
    let (fill, border) = match state {
        CheckState::Checked => {
            let c = if interactive { TEXT } else { MUTED };
            (c, c)
        }
        CheckState::Partial => (
            Color32::TRANSPARENT,
            if interactive { TEXT_SOFT } else { MUTED_2 },
        ),
        CheckState::Unchecked => (
            Color32::TRANSPARENT,
            if !interactive {
                BORDER_SOFT
            } else if hovered {
                TEXT
            } else {
                Color32::from_rgb(86, 86, 86)
            },
        ),
    };
    let painter = ui.painter();
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, 2.0, fill);
    }
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    match state {
        CheckState::Checked => {
            painter.line_segment(
                [
                    pos2(rect.left() + 3.4, rect.center().y),
                    pos2(rect.left() + 6.4, rect.bottom() - 3.6),
                ],
                Stroke::new(1.6_f32, BG),
            );
            painter.line_segment(
                [
                    pos2(rect.left() + 6.4, rect.bottom() - 3.6),
                    pos2(rect.right() - 3.2, rect.top() + 4.0),
                ],
                Stroke::new(1.6_f32, BG),
            );
        }
        CheckState::Partial => {
            painter.line_segment(
                [
                    pos2(rect.left() + 4.0, rect.center().y),
                    pos2(rect.right() - 4.0, rect.center().y),
                ],
                Stroke::new(1.6_f32, TEXT_SOFT),
            );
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
        let cs = if *value {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        };
        if check_box(ui, cs, enabled) {
            *value = !*value;
            changed = true;
        }
        let interactive = enabled && ui.is_enabled();
        let color = if !interactive { MUTED_2 } else { TEXT_SOFT };
        let resp = ui.add(egui::Label::new(mono(text, 11.5, color)).sense(Sense::click()));
        if interactive && resp.clicked() {
            *value = !*value;
            changed = true;
        }
        if interactive && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    });
    changed
}

pub fn nav_tab(ui: &mut Ui, text: &str, active: bool, enabled: bool) -> Response {
    let font = FontId::monospace(12.5);
    let text_w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), TEXT)
        .size()
        .x;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(text_w + 26.0, 56.0), sense);
    let hovered = enabled && resp.hovered();
    let color = if !enabled {
        MUTED_2
    } else if active {
        TEXT
    } else if hovered {
        TEXT_SOFT
    } else {
        MUTED
    };
    let painter = ui.painter();
    let bg = if hovered || (active && enabled) {
        Color32::from_rgb(16, 16, 16)
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 2.0, bg);
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    if active && enabled {
        painter.line_segment(
            [
                pos2(rect.left() + 8.0, rect.bottom() - 1.0),
                pos2(rect.right() - 8.0, rect.bottom() - 1.0),
            ],
            Stroke::new(2.0_f32, SIGNAL),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Filtre : texte seul, inversion vidéo quand il est actif.
pub fn filter_chip(ui: &mut Ui, text: &str, active: bool) -> Response {
    let font = FontId::monospace(11.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), TEXT)
        .size()
        .x;
    let (rect, resp) = ui.allocate_exact_size(vec2(text_w + 20.0, 24.0), Sense::click());
    let hovered = resp.hovered();
    let (bg, stroke, fg) = if active {
        (TEXT, TEXT, BG)
    } else if hovered {
        (Color32::TRANSPARENT, TEXT_SOFT, TEXT_SOFT)
    } else {
        (Color32::TRANSPARENT, BORDER, MUTED)
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 2.0, bg);
    }
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Logo minimal : une invite de terminal « > ».
pub fn draw_logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size * 0.7, size), Sense::hover());
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        ">",
        FontId::monospace(size * 0.95),
        MUTED,
    );
}

pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    ui.add(
        TextEdit::singleline(value)
            .desired_width(width)
            .hint_text(
                RichText::new(hint)
                    .font(FontId::monospace(11.5))
                    .color(MUTED_2),
            )
            .font(FontId::monospace(12.0))
            .text_color(TEXT)
            .margin(Margin::symmetric(8, 6)),
    )
}

pub fn text_area(ui: &mut Ui, value: &mut String, hint: &str, rows: usize, width: f32) -> Response {
    ui.add(
        TextEdit::multiline(value)
            .desired_width(width)
            .desired_rows(rows)
            .hint_text(
                RichText::new(hint)
                    .font(FontId::monospace(11.5))
                    .color(MUTED_2),
            )
            .font(FontId::monospace(12.0))
            .text_color(TEXT)
            .margin(Margin::symmetric(8, 7)),
    )
}
