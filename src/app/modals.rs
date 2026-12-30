use super::widgets::*;
use super::*;
use std::fs;

impl ColdSortApp {
    // ------------------------------------------------------------------ modales

    pub(super) fn any_modal_open(&self) -> bool {
        self.confirm_sort
            || self.target_editor.is_some()
            || self.picker.is_some()
            || self.target_delete_confirm.is_some()
            || self.preview_open
            || self.config_import_open
            || self.clear_history_confirm
    }

    pub(super) fn render_modals(&mut self, ctx: &Context) {
        if !self.any_modal_open() {
            return;
        }
        Area::new(Id::new("coldsort_modal_dim"))
            .order(Order::Middle)
            .fixed_pos(pos2(0.0, 0.0))
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(160));
                ui.allocate_rect(rect, Sense::click());
            });

        self.render_confirm_sort(ctx);
        self.render_preview_modal(ctx);
        self.render_import_config(ctx);
        self.render_target_editor(ctx);
        self.render_picker(ctx);
        self.render_delete_confirm(ctx);
        self.render_clear_history_modal(ctx);
    }

    pub(super) fn render_preview_modal(&mut self, ctx: &Context) {
        if !self.preview_open {
            return;
        }
        let entries = std::mem::take(&mut self.preview_entries);
        let mut selected = std::mem::take(&mut self.preview_selected);
        let mut close = false;
        let mut toggle: Option<i64> = None;
        let mut select_all_toggle = false;
        let mut execute = false;

        Window::new("preview_plan")
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(1120.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui::label(ui, "aperçu du plan de tri", 18.0, ui::TEXT);
                        ui.add_space(2.0);
                        ui::label(
                            ui,
                            format!(
                                "{} fichier(s) simulé(s) · rien n'est déplacé avant validation",
                                entries.len()
                            ),
                            11.0,
                            ui::MUTED,
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, "fermer", BtnKind::Ghost).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(8.0);
                if entries.is_empty() {
                    ui::label(ui, "le plan est vide", 12.0, ui::TEXT_SOFT);
                    ui.add_space(8.0);
                    if ui::button(ui, "fermer", BtnKind::Secondary, 32.0).clicked() {
                        close = true;
                    }
                    return;
                }

                let selected_count = selected.len();
                ui.horizontal(|ui| {
                    ui::label(
                        ui,
                        &format!("{selected_count} sélectionné(s)"),
                        11.0,
                        ui::TEXT_SOFT,
                    );
                    ui.add_space(8.0);
                    if ui::button_small(
                        ui,
                        if selected_count == entries.len() {
                            "tout désélectionner"
                        } else {
                            "tout sélectionner"
                        },
                        BtnKind::Ghost,
                    )
                    .clicked()
                    {
                        select_all_toggle = true;
                    }
                    ui.add_space(8.0);
                    if ui::button(ui, "exécuter la sélection", BtnKind::Primary, 32.0).clicked() {
                        execute = true;
                    }
                });
                ui.add_space(8.0);

                let avail = ui.available_width();
                let cb_w = 22.0;
                let size_w = 82.0;
                let method_w = 74.0;
                let gap = 10.0;
                let file_w = (avail * 0.30).max(180.0);
                let dest_w = (avail * 0.28).max(180.0);
                let reason_w =
                    (avail - file_w - dest_w - size_w - method_w - cb_w - gap * 6.0).max(180.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    cell(ui, cb_w, |ui| {
                        ui::label(ui, "", 10.0, ui::MUTED_2);
                    });
                    cell(ui, file_w, |ui| {
                        ui::label(ui, "fichier", 10.0, ui::MUTED);
                    });
                    cell(ui, dest_w, |ui| {
                        ui::label(ui, "destination", 10.0, ui::MUTED);
                    });
                    cell(ui, reason_w, |ui| {
                        ui::label(ui, "explication", 10.0, ui::MUTED);
                    });
                    cell(ui, size_w, |ui| {
                        ui::label(ui, "taille", 10.0, ui::MUTED);
                    });
                    cell(ui, method_w, |ui| {
                        ui::label(ui, "méthode", 10.0, ui::MUTED);
                    });
                });
                ui.add_space(4.0);
                ui::hsep(ui, avail);
                ui.add_space(2.0);

                let height = ui.available_height().min(520.0).max(180.0);
                ScrollArea::vertical()
                    .id_salt("preview_scroll")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(avail);
                        for e in &entries {
                            let is_selected = selected.contains(&e.id);
                            let row_rect = Rect::from_min_size(ui.cursor().min, vec2(avail, 44.0));
                            let hovered = ui
                                .ctx()
                                .pointer_hover_pos()
                                .map(|p| row_rect.contains(p))
                                .unwrap_or(false);
                            if is_selected {
                                ui.painter().rect_filled(
                                    row_rect,
                                    0.0,
                                    Color32::from_rgb(30, 30, 30),
                                );
                                ui.painter().rect_filled(
                                    Rect::from_min_size(row_rect.min, vec2(2.0, row_rect.height())),
                                    0.0,
                                    ui::TEXT_SOFT,
                                );
                            } else if hovered {
                                ui.painter().rect_filled(row_rect, 0.0, ui::ROW_HOVER);
                            }
                            ui.allocate_ui_with_layout(
                                vec2(avail, 44.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    cell(ui, cb_w, |ui| {
                                        let state = if is_selected {
                                            CheckState::Checked
                                        } else {
                                            CheckState::Unchecked
                                        };
                                        if ui::check_box(ui, state, true) {
                                            toggle = Some(e.id);
                                        }
                                    });
                                    cell(ui, file_w, |ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let name = truncate_chars(&e.file_name, 42);
                                            ui.add(
                                                egui::Label::new(ui::mono(name, 12.0, ui::TEXT))
                                                    .truncate(),
                                            )
                                            .on_hover_text(e.explanation.clone());
                                            let dest_name = Path::new(&e.dest_path)
                                                .file_name()
                                                .map(|n| n.to_string_lossy().to_string())
                                                .unwrap_or_default();
                                            if dest_name != e.file_name {
                                                let rename = truncate_chars(&dest_name, 42);
                                                ui.add(
                                                    egui::Label::new(ui::mono(
                                                        &rename,
                                                        10.0,
                                                        ui::TEXT_SOFT,
                                                    ))
                                                    .truncate(),
                                                )
                                                .on_hover_text(format!("→ {rename}"));
                                            }
                                        });
                                    });
                                    cell(ui, dest_w, |ui| {
                                        let dest_name = Path::new(&e.dest_path)
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_default();
                                        let text = format!(
                                            "{}/{}",
                                            tail_components(&e.dest_dir, 2),
                                            dest_name
                                        );
                                        ui.add(
                                            egui::Label::new(ui::mono(
                                                truncate_chars(&text, 40),
                                                11.0,
                                                ui::TEXT_SOFT,
                                            ))
                                            .truncate(),
                                        )
                                        .on_hover_text(format!("{} → {}", e.dest_dir, e.dest_path));
                                    });
                                    cell(ui, reason_w, |ui| {
                                        ui.add(
                                            egui::Label::new(ui::mono(
                                                truncate_chars(&e.explanation, 90),
                                                10.0,
                                                ui::MUTED,
                                            ))
                                            .truncate(),
                                        )
                                        .on_hover_text(e.explanation.clone());
                                    });
                                    cell(ui, size_w, |ui| {
                                        ui::label(
                                            ui,
                                            format_bytes_fr(e.file_size as f64),
                                            10.5,
                                            ui::TEXT_SOFT,
                                        );
                                    });
                                    cell(ui, method_w, |ui| {
                                        method_chip(ui, e.method);
                                    });
                                },
                            );
                            let sep_y = row_rect.bottom() - 0.5;
                            ui.painter().line_segment(
                                [pos2(row_rect.left(), sep_y), pos2(row_rect.right(), sep_y)],
                                Stroke::new(1.0_f32, ui::BORDER_SOFT),
                            );
                        }
                    });
            });

        if let Some(id) = toggle {
            if !selected.remove(&id) {
                selected.insert(id);
            }
        }
        if select_all_toggle {
            if selected.len() == entries.len() {
                selected.clear();
            } else {
                selected = entries.iter().map(|e| e.id).collect();
            }
        }
        if close {
            self.preview_open = false;
        }
        if execute {
            let paths: Vec<PathBuf> = entries
                .iter()
                .filter(|e| selected.contains(&e.id))
                .map(|e| PathBuf::from(&e.source_path))
                .collect();
            if paths.is_empty() {
                self.toast("sélection vide", ToastKind::Warn);
            } else {
                self.start_plan(paths);
            }
        }
        self.preview_entries = entries;
        self.preview_selected = selected;
    }

    pub(super) fn render_import_config(&mut self, ctx: &Context) {
        if !self.config_import_open {
            return;
        }
        let mut path_text = self.config_import_path.clone();
        let mut close = false;
        let mut import = false;

        Window::new("import_config")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(640.0);
                ui.horizontal(|ui| {
                    ui::label(ui, "importer une configuration", 18.0, ui::TEXT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, "x", BtnKind::Ghost).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui::label(
                    ui,
                    "Le fichier TOML remplace la configuration courante (dossiers, règles, démarrage automatique).",
                    11.5,
                    ui::TEXT_SOFT,
                );
                ui.add_space(10.0);
                field_label(ui, "chemin du fichier .toml");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::text_input(ui, &mut path_text, "C:/Users/.../config.toml", ui.available_width() - 110.0);
                    if ui::button(ui, "importer", BtnKind::Primary, 32.0).clicked() {
                        import = true;
                    }
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, "annuler", BtnKind::Ghost, 32.0).clicked() {
                            close = true;
                        }
                    });
                });
            });

        if import {
            match fs::read_to_string(&path_text) {
                Ok(text) => match toml::from_str::<Settings>(&text) {
                    Ok(mut imported) => {
                        imported.normalize();
                        // État de départ de l'entrée de démarrage automatique :
                        // si l'import la fait changer, on met le registre à jour.
                        let prev_start = self.settings.launch_at_startup;
                        self.settings = imported;
                        self.save_config_now();
                        if self.last_saved == self.settings {
                            self.refresh_history();
                            self.refresh_pending_async();
                            let mut import_msg = "configuration importée".to_string();
                            let mut start_kind = ToastKind::Success;
                            if !self.demo && self.settings.launch_at_startup != prev_start {
                                let wanted = self.settings.launch_at_startup;
                                let startup = if wanted {
                                    crate::autostart::enable()
                                } else {
                                    crate::autostart::disable()
                                };
                                import_msg = match startup {
                                    Ok(()) => {
                                        if wanted {
                                            "configuration importée · entrée de démarrage Windows ajoutée"
                                                .to_string()
                                        } else {
                                            "configuration importée · entrée de démarrage Windows retirée"
                                                .to_string()
                                        }
                                    }
                                    Err(e) => {
                                        start_kind = ToastKind::Warn;
                                        format!(
                                            "configuration importée · démarrage automatique non mis à jour : {e}"
                                        )
                                    }
                                };
                            }
                            self.toast(import_msg, start_kind);
                        } else {
                            self.toast(
                                "la configuration n'a pas pu être enregistrée",
                                ToastKind::Error,
                            );
                        }
                        close = true;
                    }
                    Err(e) => self.toast(
                        format!("configuration TOML invalide : {e}"),
                        ToastKind::Error,
                    ),
                },
                Err(e) => self.toast(
                    format!("lecture de la configuration impossible : {e}"),
                    ToastKind::Error,
                ),
            }
        }
        if close {
            self.config_import_open = false;
        }
        self.config_import_path = path_text;
    }

    pub(super) fn render_confirm_sort(&mut self, ctx: &Context) {
        if !self.confirm_sort {
            return;
        }
        let sim = self.settings.simulation_default;
        let watched = self.settings.watched_folder.display().to_string();
        let mut close = false;
        let mut confirm = false;
        Window::new("confirm_sort")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(500.0);
                ui.horizontal(|ui| {
                    ui::label(ui, "trier maintenant", 18.0, ui::TEXT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, "x", BtnKind::Ghost).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(10.0);
                ui::label(
                    ui,
                    "Les fichiers placés à la racine du dossier surveillé vont être déplacés vers leurs dossiers cibles.",
                    12.0,
                    ui::TEXT_SOFT,
                );
                ui.add_space(6.0);
                ui::label(ui, &format!("dossier surveillé : {watched}"), 11.0, ui::MUTED);
                ui.add_space(10.0);
                ui::label(ui, "· aucun fichier n'est supprimé", 11.5, ui::TEXT_SOFT);
                ui::label(ui, "· aucun fichier existant n'est écrasé (renommage avec suffixe)", 11.5, ui::TEXT_SOFT);
                ui::label(ui, "· chaque décision est journalisée et annulable", 11.5, ui::TEXT_SOFT);
                if sim {
                    ui.add_space(10.0);
                    ui::chip(ui, "mode simulation actif → il sera désactivé pour ce tri réel", ui::TEXT_SOFT);
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, "déplacer les fichiers", BtnKind::Primary, 34.0).clicked() {
                            confirm = true;
                        }
                        if ui::button(ui, "annuler", BtnKind::Ghost, 34.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if confirm {
            self.confirm_sort = false;
            self.start_real_sort();
        } else if close {
            self.confirm_sort = false;
        }
    }

    pub(super) fn render_target_editor(&mut self, ctx: &Context) {
        if self.target_editor.is_none() {
            return;
        }
        let mut ed = self.target_editor.take().expect("éditeur présent");
        let mut action = 0u8; // 0 = rien, 1 = annuler, 2 = enregistrer, 3 = supprimer, 4 = parcourir
        Window::new("target_editor")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(600.0);
                ui.horizontal(|ui| {
                    ui::label(
                        ui,
                        if ed.index.is_some() { "modifier le dossier cible" } else { "nouveau dossier cible" },
                        18.0,
                        ui::TEXT,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, "x", BtnKind::Ghost).clicked() {
                            action = 1;
                        }
                    });
                });
                ui.add_space(12.0);

                let avail = ui.available_width();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.vertical(|ui| {
                        ui.set_width(avail - 232.0);
                        field_label(ui, "nom");
                        ui::text_input(ui, &mut ed.name, "Factures EDF", avail - 232.0);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        field_label(ui, "type de contenu accepté");
                        ComboBox::from_id_salt("target_kind")
                            .width(220.0)
                            .selected_text(ui::mono(ed.kind.label_fr(), 11.5, ui::TEXT))
                            .show_ui(ui, |ui| {
                                for k in FolderKind::all() {
                                    ui.selectable_value(&mut ed.kind, k, k.label_fr());
                                }
                            });
                    });
                });
                ui.add_space(8.0);
                field_label(ui, "chemin du dossier cible");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::text_input(ui, &mut ed.path_text, "C:/Users/.../ColdSort/Documents", avail - 98.0);
                    if ui::button(ui, "parcourir", BtnKind::Secondary, 32.0).clicked() {
                        action = 4;
                    }
                });
                ui.add_space(8.0);
                field_label(ui, "extensions (séparées par des virgules)");
                ui::text_area(ui, &mut ed.extensions_text, "pdf, docx, odt…", 2, avail);
                ui.add_space(8.0);
                field_label(ui, "mots-clés (nom du fichier + texte extrait)");
                ui::text_area(ui, &mut ed.keywords_text, "facture, edf, électricité…", 2, avail);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let mime_w = avail - 2.0 * 112.0 - 20.0;
                    ui.vertical(|ui| {
                        ui.set_width(mime_w);
                        field_label(ui, "types mime");
                        ui::text_input(ui, &mut ed.mime_text, "application/pdf, image/*…", mime_w);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(112.0);
                        field_label(ui, "taille min (mo)");
                        ui::text_input(ui, &mut ed.min_size_text, "0", 112.0);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(112.0);
                        field_label(ui, "taille max (mo)");
                        ui::text_input(ui, &mut ed.max_size_text, "0", 112.0);
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    ui::checkbox_row(ui, &mut ed.subfolders, "sous-dossiers par thème (documents)", true);
                    ui::checkbox_row(ui, &mut ed.enabled, "dossier actif", true);
                });
                ui.add_space(4.0);
                ui::label(ui, "0 mo = pas de limite · les critères renseignés se cumulent (ET), les valeurs d'une liste sont alternatives (OU) · motifs * et ? acceptés", 10.0, ui::MUTED_2);
                if let Some(err) = &ed.error {
                    ui.add_space(6.0);
                    ui::label(ui, err, 11.0, ui::ACCENT_BRIGHT);
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ed.index.is_some() {
                        if ui::button(ui, "supprimer", BtnKind::Danger, 32.0).clicked() {
                            action = 3;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, "enregistrer", BtnKind::Primary, 32.0).clicked() {
                            action = 2;
                        }
                        if ui::button(ui, "annuler", BtnKind::Ghost, 32.0).clicked() {
                            action = 1;
                        }
                    });
                });
            });

        match action {
            1 => {}
            2 => match ed.build() {
                Ok(target) => {
                    if let Some(i) = ed.index {
                        if i < self.settings.targets.len() {
                            self.settings.targets[i] = target;
                        } else {
                            self.settings.targets.push(target);
                        }
                    } else {
                        self.settings.targets.push(target);
                    }
                    self.mark_dirty();
                    self.sync_runtime();
                }
                Err(msg) => {
                    ed.error = Some(msg);
                    self.target_editor = Some(ed);
                }
            },
            3 => {
                if let Some(i) = ed.index {
                    self.target_delete_confirm = Some(i);
                }
            }
            4 => {
                let start = PathBuf::from(ed.path_text.trim());
                self.target_editor = Some(ed);
                self.open_picker(PickerTarget::TargetEditorPath, &start);
            }
            _ => {
                self.target_editor = Some(ed);
            }
        }
    }

    pub(super) fn render_picker(&mut self, ctx: &Context) {
        if self.picker.is_none() {
            return;
        }
        let mut picker = self.picker.take().expect("sélecteur présent");
        let mut action = 0u8; // 0 rien, 1 annuler, 2 choisir
        let mut navigate_to: Option<PathBuf> = None;
        Window::new("folder_picker")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(580.0);
                ui.horizontal(|ui| {
                    ui::label(ui, "choisir un dossier", 18.0, ui::TEXT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, "x", BtnKind::Ghost).clicked() {
                            action = 1;
                        }
                    });
                });
                ui.add_space(10.0);
                let avail = ui.available_width();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let resp = ui::text_input(
                        ui,
                        &mut picker.path_text,
                        "chemin du dossier",
                        avail - 76.0,
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui::button(ui, "aller", BtnKind::Secondary, 32.0).clicked() || enter {
                        navigate_to = Some(PathBuf::from(picker.path_text.trim()));
                    }
                });
                ui.add_space(6.0);
                ui::label(
                    ui,
                    &format!("dossier courant : {}", picker.current.display()),
                    10.5,
                    ui::MUTED,
                );
                if let Some(err) = &picker.error {
                    ui::label(ui, err, 10.5, ui::ACCENT_BRIGHT);
                }
                ui.add_space(8.0);
                Frame::new()
                    .fill(ui::INPUT_BG)
                    .stroke(Stroke::new(1.0_f32, ui::BORDER))
                    .corner_radius(6.0)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("picker_scroll")
                            .max_height(260.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(parent) = picker.current.parent() {
                                    if folder_row(ui, "..", "dossier parent", true) {
                                        navigate_to = Some(parent.to_path_buf());
                                    }
                                }
                                if picker.entries.is_empty() {
                                    ui.add_space(8.0);
                                    ui::label(ui, "aucun sous-dossier", 11.0, ui::MUTED);
                                    ui.add_space(8.0);
                                } else {
                                    for path in &picker.entries {
                                        let name = path
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_default();
                                        if folder_row(ui, "▸", &name, false) {
                                            navigate_to = Some(path.clone());
                                        }
                                    }
                                }
                            });
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, "choisir ce dossier", BtnKind::Primary, 32.0).clicked() {
                            action = 2;
                        }
                        if ui::button(ui, "annuler", BtnKind::Ghost, 32.0).clicked() {
                            action = 1;
                        }
                    });
                });
            });

        if let Some(path) = navigate_to {
            picker.navigate(path);
            self.picker = Some(picker);
            return;
        }
        match action {
            1 => {}
            2 => {
                let chosen = picker.current.clone();
                match picker.target {
                    PickerTarget::Watched => {
                        let old = self.settings.clone();
                        self.watched_text = chosen.display().to_string();
                        self.settings.watched_folder = chosen;
                        self.on_settings_edited(old);
                    }
                    PickerTarget::Unsorted => {
                        let old = self.settings.clone();
                        self.unsorted_text = chosen.display().to_string();
                        self.settings.unsorted_folder = chosen;
                        self.on_settings_edited(old);
                    }
                    PickerTarget::TargetEditorPath => {
                        if let Some(ed) = &mut self.target_editor {
                            ed.path_text = chosen.display().to_string();
                        }
                    }
                }
            }
            _ => self.picker = Some(picker),
        }
    }

    pub(super) fn render_delete_confirm(&mut self, ctx: &Context) {
        let Some(idx) = self.target_delete_confirm else {
            return;
        };
        let name = self
            .settings
            .targets
            .get(idx)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "ce dossier".to_string());
        let mut close = false;
        let mut confirm = false;
        Window::new("delete_target_confirm")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui::label(ui, "supprimer le dossier cible ?", 17.0, ui::TEXT);
                ui.add_space(8.0);
                ui::label(
                    ui,
                    &format!("« {name} » sera retiré de la liste des dossiers cibles. Aucun fichier n'est supprimé du disque."),
                    11.5,
                    ui::TEXT_SOFT,
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, "supprimer", BtnKind::Danger, 32.0).clicked() {
                            confirm = true;
                        }
                        if ui::button(ui, "annuler", BtnKind::Ghost, 32.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if confirm {
            if idx < self.settings.targets.len() {
                self.settings.targets.remove(idx);
                self.mark_dirty();
                self.sync_runtime();
            }
            self.target_delete_confirm = None;
        } else if close {
            self.target_delete_confirm = None;
        }
    }

    pub(super) fn render_clear_history_modal(&mut self, ctx: &Context) {
        if !self.clear_history_confirm {
            return;
        }
        let count = self.entries.len();
        let mut close = false;
        let mut confirm = false;
        Window::new("clear_history_confirm")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(480.0);
                ui::label(ui, "effacer l'historique", 17.0, ui::TEXT);
                ui.add_space(8.0);
                ui::label(
                    ui,
                    &format!("{count} décisions seront définitivement supprimées."),
                    12.5,
                    ui::TEXT_SOFT,
                );
                ui.add_space(4.0);
                ui::label(
                    ui,
                    "Les fichiers déjà déplacés ne seront pas replacés. Cette action est irréversible.",
                    11.0,
                    ui::MUTED,
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, "effacer", BtnKind::Danger, 32.0).clicked() {
                            confirm = true;
                        }
                        if ui::button(ui, "annuler", BtnKind::Ghost, 32.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if confirm {
            match self.history.clear() {
                Ok(n) => {
                    let noun = if n == 1 { "décision" } else { "décisions" };
                    self.entries.clear();
                    self.selected.clear();
                    self.refresh_history();
                    self.toast(format!("{n} {noun} supprimées"), ToastKind::Success);
                }
                Err(e) => self.toast(format!("effacement impossible : {e}"), ToastKind::Error),
            }
            self.clear_history_confirm = false;
        } else if close {
            self.clear_history_confirm = false;
        }
    }

    pub(super) fn render_toast(&mut self, ctx: &Context) {
        let Some(t) = &self.toast else { return };
        let elapsed = t.at.elapsed().as_secs_f32();
        if elapsed > 5.0 {
            self.toast = None;
            return;
        }
        let text = t.text.clone();
        let tag = toast_tag(t.kind);
        Area::new(Id::new("coldsort_toast"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-28.0, -42.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(ui::PANEL)
                    .stroke(Stroke::new(1.0_f32, ui::BORDER))
                    .corner_radius(0.0)
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui::label(ui, format!("[{tag}]"), 10.5, ui::MUTED);
                            ui::label(ui, truncate_chars(&text, 110), 11.5, ui::TEXT);
                        });
                    });
            });
    }
}
