use super::*;

impl eframe::App for ColdSortApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame_count += 1;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);

        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ev);
        }
        if self.history_dirty {
            self.history_dirty = false;
            self.refresh_history();
        }
        if self.config_dirty {
            if let Some(since) = self.config_dirty_since {
                if since.elapsed() >= Duration::from_millis(650) {
                    self.save_config_now();
                }
            }
        }
        self.handle_screenshot_events(ctx);
        if let Some(t) = &self.toast {
            if t.at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
            }
        }

        let stats = self.stats;
        let animating = self.anim.animate(&stats, dt);
        let elapsed = self.screen_since.elapsed().as_secs_f32();
        let screen = self.screen;

        CentralPanel::default()
            .frame(Frame::NONE.fill(ui::BG))
            .show(ctx, |ui| {
                ui::paint_background(ui);
                self.render_header(ui);
                let content_h = (ui.available_height() - FOOTER_H).max(120.0);
                ui.allocate_ui_with_layout(vec2(ui.available_width(), content_h), Layout::top_down(Align::Min), |ui| {
                    match screen {
                        Screen::Dashboard => self.render_page_scroll(ui, Screen::Dashboard, elapsed, |app, ui| {
                            app.render_dashboard_content(ui);
                        }),
                        Screen::Configuration => self.render_page_scroll(ui, Screen::Configuration, elapsed, |app, ui| {
                            app.render_configuration_content(ui);
                        }),
                        Screen::History => self.render_history_fixed(ui, elapsed),
                    }
                });
                self.render_footer(ui);
            });

        self.render_modals(ctx);
        self.render_toast(ctx);
        self.handle_screenshot_request(ctx);

        let pulse = self.status_pulse_active();
        if self.screenshot.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if animating
            || self.active_job.is_some()
            || self.toast.is_some()
            || self.ai_testing
            || self.config_dirty
            || pulse
            || elapsed < 0.5
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.config_dirty && !self.demo {
            let _ = self.settings.save(&self.config_path);
        }
    }
}

// ---------------------------------------------------------------------- helpers UI

pub(super) fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(width, 22.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(width);
        add(ui);
    });
}

pub(super) fn field_label(ui: &mut Ui, text: &str) {
    ui::label(ui, text, 10.5, ui::MUTED);
    ui.add_space(3.0);
}

pub(super) fn toggle_option(ui: &mut Ui, value: &mut bool, label: &str, hint: &str) -> bool {
    let mut changed = false;
    ui.spacing_mut().item_spacing.x = 8.0;
    if ui::toggle_switch(ui, value, true) {
        changed = true;
    }
    let resp = ui.add(egui::Label::new(ui::mono(label, 11.5, ui::TEXT_SOFT)).sense(Sense::click()));
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(hint);
    changed
}

pub(super) fn method_chip(ui: &mut Ui, method: Method) {
    let (fg, bg, border) = match method {
        Method::Rule => (ui::TEXT_SOFT, Color32::from_rgb(17, 29, 39), Color32::from_rgb(42, 62, 78)),
        Method::Analysis => (ui::ACCENT, Color32::from_rgb(14, 39, 49), Color32::from_rgb(34, 82, 98)),
        Method::Ai => (ui::VIOLET, Color32::from_rgb(25, 25, 49), Color32::from_rgb(62, 58, 112)),
    };
    ui::chip(ui, method.label_fr(), fg, bg, border);
}

pub(super) fn status_color(status: Status) -> Color32 {
    match status {
        Status::Moved => ui::GREEN,
        Status::Simulated => ui::ACCENT,
        Status::Duplicate => ui::YELLOW,
        Status::Ignored => ui::MUTED,
        Status::Error => ui::RED,
        Status::Undone => ui::MUTED_2,
    }
}

pub(super) fn toast_color(kind: ToastKind) -> Color32 {
    match kind {
        ToastKind::Info => ui::ACCENT,
        ToastKind::Success => ui::GREEN,
        ToastKind::Warn => ui::YELLOW,
        ToastKind::Error => ui::RED,
    }
}

pub(super) fn kind_color(kind: FolderKind) -> Color32 {
    match kind {
        FolderKind::Documents => ui::ACCENT,
        FolderKind::Images => Color32::from_rgb(117, 224, 197),
        FolderKind::Videos => Color32::from_rgb(134, 184, 255),
        FolderKind::Audio => Color32::from_rgb(230, 179, 122),
        FolderKind::Archives => Color32::from_rgb(199, 166, 255),
        FolderKind::Programs => Color32::from_rgb(255, 158, 170),
        FolderKind::Divers => ui::TEXT_SOFT,
        FolderKind::Any => ui::TEXT_SOFT,
    }
}

pub(super) fn conditions_summary(t: &TargetFolder) -> String {
    if t.kind == FolderKind::Divers {
        return "repli · tout type de fichier".to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    if !t.extensions.is_empty() {
        let shown: Vec<String> = t.extensions.iter().take(6).cloned().collect();
        let mut s = format!("ext {}", shown.join(" · "));
        if t.extensions.len() > 6 {
            s.push_str(&format!(" · +{}", t.extensions.len() - 6));
        }
        parts.push(s);
    }
    if !t.keywords.is_empty() {
        let shown: Vec<String> = t.keywords.iter().take(3).cloned().collect();
        let mut s = format!("mots-clés {}", shown.join(", "));
        if t.keywords.len() > 3 {
            s.push_str(&format!(" +{}", t.keywords.len() - 3));
        }
        parts.push(s);
    }
    if !t.mime_types.is_empty() {
        let shown: Vec<String> = t.mime_types.iter().take(2).cloned().collect();
        parts.push(format!("mime {}", shown.join(", ")));
    }
    if t.min_size_mb > 0.0 || t.max_size_mb > 0.0 {
        let min = if t.min_size_mb > 0.0 { fmt_mb(t.min_size_mb) } else { "0".into() };
        let max = if t.max_size_mb > 0.0 { fmt_mb(t.max_size_mb) } else { "∞".into() };
        parts.push(format!("taille {min}–{max} Mo"));
    }
    if parts.is_empty() {
        "tout contenu accepté".to_string()
    } else {
        parts.join("  ·  ")
    }
}

pub(super) fn render_target_row(ui: &mut Ui, idx: usize, target: &TargetFolder, total: usize) -> Option<TargetAction> {
    let mut action: Option<TargetAction> = None;
    let accent = kind_color(target.kind);
    let enabled = target.enabled;
    let fill = if enabled { ui::CARD_SOFT } else { Color32::from_rgb(8, 14, 20) };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, ui::BORDER_SOFT))
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui::chip_tone(ui, target.kind.label_fr(), accent);
                ui::label(ui, truncate_chars(&target.name, 26), 13.0, if enabled { ui::TEXT } else { ui::MUTED });
                if target.has_explicit_criteria() {
                    ui::chip(
                        ui,
                        "règle explicite",
                        ui::YELLOW,
                        Color32::from_rgba_unmultiplied(ui::YELLOW.r(), ui::YELLOW.g(), ui::YELLOW.b(), 18),
                        Color32::from_rgba_unmultiplied(ui::YELLOW.r(), ui::YELLOW.g(), ui::YELLOW.b(), 70),
                    );
                }
                if !enabled {
                    ui::chip(ui, "inactif", ui::MUTED, Color32::from_rgb(14, 22, 30), ui::BORDER);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if ui::button_small(ui, "modifier", BtnKind::Ghost).clicked() {
                        action = Some(TargetAction::Edit(idx));
                    }
                    ui.add_enabled_ui(idx + 1 < total, |ui| {
                        if ui::button_small(ui, "v", BtnKind::Ghost).clicked() {
                            action = Some(TargetAction::MoveDown(idx));
                        }
                    });
                    ui.add_enabled_ui(idx > 0, |ui| {
                        if ui::button_small(ui, "^", BtnKind::Ghost).clicked() {
                            action = Some(TargetAction::MoveUp(idx));
                        }
                    });
                });
            });
            ui.add_space(2.0);
            let path_s = truncate_chars(&target.path.display().to_string(), 84);
            ui.add(egui::Label::new(ui::mono(path_s, 10.5, ui::MUTED)).truncate()).on_hover_text(target.path.display().to_string());
            ui.add_space(2.0);
            let cond = conditions_summary(target);
            ui.add(egui::Label::new(ui::mono(format!("conditions  {}", truncate_chars(&cond, 96)), 10.5, ui::TEXT_SOFT)).truncate())
                .on_hover_text(cond);
        });
    action
}

pub(super) fn folder_row(ui: &mut Ui, prefix: &str, name: &str, is_parent: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 4.0, ui::ROW_HOVER);
    }
    let color = if is_parent { ui::MUTED } else if hovered { ui::TEXT } else { ui::TEXT_SOFT };
    ui.painter().text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        format!("{prefix}  {}", truncate_chars(name, 64)),
        FontId::monospace(12.0),
        color,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

pub(super) fn progress_bar(ui: &mut Ui, fraction: f32, height: f32, track: Color32, fill: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let radius = height * 0.5;
    ui.painter().rect_filled(rect, radius, track);
    let frac = fraction.clamp(0.0, 1.0);
    if frac > 0.0 {
        let fill_rect = Rect::from_min_size(rect.min, vec2((width * frac).max(height), height));
        ui.painter().rect_filled(fill_rect, radius, fill);
    }
}

pub(super) fn info_row(ui: &mut Ui, label: &str, value: &str, value_color: Color32) {
    ui.horizontal(|ui| {
        ui::label(ui, label, 10.5, ui::MUTED);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui::label(ui, truncate_chars(value, 30), 10.5, value_color);
        });
    });
    ui.add_space(3.0);
}

pub(super) fn path_starts_with(dest_dir: &str, target: &Path) -> bool {
    let d = dest_dir.replace('\\', "/").trim_end_matches('/').to_string();
    let t = target.display().to_string().replace('\\', "/").trim_end_matches('/').to_string();
    if t.is_empty() {
        return false;
    }
    #[cfg(windows)]
    {
        let d = d.to_lowercase();
        let t = t.to_lowercase();
        d == t || d.starts_with(&format!("{t}/"))
    }
    #[cfg(not(windows))]
    {
        d == t || d.starts_with(&format!("{t}/"))
    }
}

pub(super) fn filter_entries<'a>(
    entries: &'a [HistoryEntry],
    query: &str,
    method: Option<Method>,
    status: Option<Status>,
) -> Vec<&'a HistoryEntry> {
    let q = normalize_text(query);
    entries
        .iter()
        .filter(|e| {
            if let Some(m) = method {
                if e.method != m {
                    return false;
                }
            }
            if let Some(s) = status {
                if e.status != s {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            let hay = normalize_text(&format!(
                "{} {} {} {} {} {}",
                e.file_name,
                e.source_dir,
                e.dest_dir,
                e.dest_path,
                e.explanation,
                e.method.label_fr()
            ));
            hay.contains(&q)
        })
        .collect()
}

pub(super) fn save_color_image(image: &egui::ColorImage, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("création du dossier de capture : {e}"))?;
        }
    }
    let [w, h] = image.size;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for p in &image.pixels {
        let [r, g, b, a] = p.to_array();
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    image::save_buffer_with_format(
        path,
        &rgba,
        w as u32,
        h as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("écriture PNG : {e}"))
}
