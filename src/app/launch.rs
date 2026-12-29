use super::*;

impl eframe::App for ColdSortApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ev);
        }
        self.handle_shortcuts(ctx);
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

        if let Some(action) = self.tray.as_mut().and_then(|t| t.poll()) {
            match action {
                crate::tray::TrayAction::Show => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                crate::tray::TrayAction::Quit => {
                    self.quit_requested = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        let hide_on_close =
            !self.quit_requested && self.screenshot.is_none() && self.tray.is_some();
        if ctx.input(|i| i.viewport().close_requested()) {
            // Persistance immédiate des réglages en attente (fermeture, quitter
            // du tray) : ne pas dépendre du debounce de 650 ms qui peut ne
            // jamais arriver si l'application part à l'instant.
            if self.config_dirty {
                self.save_config_now();
            }
            if hide_on_close {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
        }

        if let Some(t) = &self.toast {
            if t.at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
            }
        }

        let screen = self.screen;

        CentralPanel::default()
            .frame(Frame::NONE.fill(ui::BG))
            .show(ctx, |ui| {
                ui::paint_background(ui);
                self.render_header(ui);
                let content_h = (ui.available_height() - FOOTER_H).max(120.0);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), content_h),
                    Layout::top_down(Align::Min),
                    |ui| match screen {
                        Screen::Dashboard => {
                            self.render_page_scroll(ui, Screen::Dashboard, |app, ui| {
                                app.render_dashboard_content(ui);
                            })
                        }
                        Screen::Configuration => {
                            self.render_page_scroll(ui, Screen::Configuration, |app, ui| {
                                app.render_configuration_content(ui);
                            })
                        }
                        Screen::History => self.render_history_fixed(ui),
                    },
                );
                self.render_footer(ui);
            });

        self.render_modals(ctx);
        self.render_toast(ctx);
        self.handle_screenshot_request(ctx);

        if self.screenshot.is_some() || self.active_job.is_some() || self.config_dirty {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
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
    ui.allocate_ui_with_layout(
        vec2(width, 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            add(ui);
        },
    );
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
    let fg = match method {
        Method::Rule => ui::MUTED,
        Method::Analysis => ui::TEXT_SOFT,
        Method::Ai => ui::TEXT,
    };
    ui::chip(ui, method.label_fr(), fg);
}

pub(super) fn status_color(status: Status) -> Color32 {
    match status {
        Status::Moved => ui::TEXT,
        Status::Simulated => ui::TEXT_SOFT,
        Status::Duplicate => ui::TEXT_SOFT,
        Status::Ignored => ui::MUTED,
        Status::Error => ui::ACCENT_BRIGHT,
        Status::Undone => ui::MUTED_2,
    }
}

pub(super) fn toast_tag(kind: ToastKind) -> &'static str {
    match kind {
        ToastKind::Info => "info",
        ToastKind::Success => "ok",
        ToastKind::Warn => "attention",
        ToastKind::Error => "erreur",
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
        let min = if t.min_size_mb > 0.0 {
            fmt_mb(t.min_size_mb)
        } else {
            "0".into()
        };
        let max = if t.max_size_mb > 0.0 {
            fmt_mb(t.max_size_mb)
        } else {
            "∞".into()
        };
        parts.push(format!("taille {min}–{max} Mo"));
    }
    if parts.is_empty() {
        "tout contenu accepté".to_string()
    } else {
        parts.join("  ·  ")
    }
}

pub(super) fn render_target_row(
    ui: &mut Ui,
    idx: usize,
    target: &TargetFolder,
    total: usize,
) -> Option<TargetAction> {
    let mut action: Option<TargetAction> = None;
    let enabled = target.enabled;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui::chip(ui, target.kind.label_fr(), ui::TEXT_SOFT);
        ui::label(
            ui,
            truncate_chars(&target.name, 26),
            12.5,
            if enabled { ui::TEXT } else { ui::MUTED },
        );
        if target.has_explicit_criteria() {
            ui::chip(ui, "règle explicite", ui::TEXT_SOFT);
        }
        if !enabled {
            ui::chip(ui, "inactif", ui::MUTED);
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
    let path_s = truncate_chars(&target.path.display().to_string(), 84);
    ui.add(egui::Label::new(ui::mono(path_s, 10.5, ui::MUTED)).truncate())
        .on_hover_text(target.path.display().to_string());
    let cond = conditions_summary(target);
    ui.add(
        egui::Label::new(ui::mono(
            format!("conditions  {}", truncate_chars(&cond, 96)),
            10.5,
            ui::TEXT_SOFT,
        ))
        .truncate(),
    )
    .on_hover_text(cond);
    if idx + 1 < total {
        ui.add_space(7.0);
        ui::hsep(ui, ui.available_width());
        ui.add_space(7.0);
    }
    action
}

pub(super) fn folder_row(ui: &mut Ui, prefix: &str, name: &str, is_parent: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 4.0, ui::ROW_HOVER);
    }
    let color = if is_parent {
        ui::MUTED
    } else if hovered {
        ui::TEXT
    } else {
        ui::TEXT_SOFT
    };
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
    ui.painter().rect_filled(rect, 0.0, track);
    let frac = fraction.clamp(0.0, 1.0);
    if frac > 0.0 {
        let fill_rect = Rect::from_min_size(rect.min, vec2((width * frac).max(2.0), height));
        ui.painter().rect_filled(fill_rect, 0.0, fill);
    }
}

pub(super) fn info_row(ui: &mut Ui, label: &str, value: &str, value_color: Color32) {
    ui.horizontal(|ui| {
        ui::label(ui, label, 10.5, ui::MUTED);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui::label(ui, truncate_chars(value, 30), 10.5, value_color);
        });
    });
    ui.add_space(1.0);
}

/// Ouvre un fichier ou un dossier dans l'explorateur système.
pub(super) fn open_path(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let target = path.display().to_string();
        std::process::Command::new("explorer")
            .arg(format!("/select,\"{target}\""))
            .spawn()
            .map_err(|e| format!("ouverture de l'explorateur : {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("ouverture du navigateur de fichiers : {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("ouverture du Finder : {e}"))?;
        Ok(())
    }
}

pub(super) fn path_starts_with(dest_dir: &str, target: &Path) -> bool {
    let d = dest_dir
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_string();
    let t = target
        .display()
        .to_string()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_string();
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
            fs::create_dir_all(parent)
                .map_err(|e| format!("création du dossier de capture : {e}"))?;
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
