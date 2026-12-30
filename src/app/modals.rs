use super::widgets::*;
use super::*;
use std::fs;

impl ColdSortApp {
    // ------------------------------------------------------------------ modales

    pub(super) fn any_modal_open(&self) -> bool {
        self.target_editor.is_some()
            || self.picker.is_some()
            || self.target_delete_confirm.is_some()
            || self.config_import_open
            || self.clear_history_confirm
            || self.undo_confirm.is_some()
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

        self.render_import_config(ctx);
        self.render_target_editor(ctx);
        self.render_picker(ctx);
        self.render_delete_confirm(ctx);
        self.render_clear_history_modal(ctx);
        self.render_undo_confirm(ctx);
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
                            self.watched_text = self.settings.watched_folder.display().to_string();
                            self.unsorted_text =
                                self.settings.unsorted_folder.display().to_string();
                            self.watch_interval_text =
                                self.settings.watch_interval_secs.to_string();
                            self.settle_text = self.settings.settle_secs.to_string();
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
                ScrollArea::vertical()
                    .id_salt("target_editor_scroll")
                    .max_height(560.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.set_width(580.0);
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
                ui.add_space(4.0);
                ui::label(
                    ui,
                    "type de contenu : verrouille la nature réelle du fichier (un pdf ne peut aller que dans documents, une image que dans images ; « tout contenu » accepte tout) — l'extension seule ne suffit pas à changer ce type",
                    10.0,
                    ui::MUTED,
                );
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
                ui.add_space(3.0);
                ui::label(
                    ui,
                    "extensions : le fichier doit finir par l'une d'elles — * remplace n'importe quelle suite de caractères, ? un seul caractère",
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(8.0);
                field_label(ui, "mots-clés (nom du fichier + texte extrait)");
                ui::text_area(ui, &mut ed.keywords_text, "facture, edf, électricité…", 2, avail);
                ui.add_space(3.0);
                ui::label(
                    ui,
                    "mots-clés : cherchés dans le nom du fichier et dans le texte extrait — un seul mot-clé suffit",
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(6.0);
                ui::label(
                    ui,
                    "tous les critères renseignés doivent correspondre (ET) ; dans un critère, une seule valeur suffit (OU)",
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(10.0);

                // Section « avancé » repliable : type MIME, taille, priorité. Le résumé
                // reste visible replié pour ne rien cacher silencieusement.
                let mut summary_parts: Vec<String> = Vec::new();
                if !ed.mime_text.trim().is_empty() {
                    summary_parts.push(format!("type MIME {}", ed.mime_text.trim()));
                }
                if !ed.min_size_text.trim().is_empty() {
                    summary_parts.push(format!("taille min {} Mo", ed.min_size_text.trim()));
                }
                if !ed.max_size_text.trim().is_empty() {
                    summary_parts.push(format!("taille max {} Mo", ed.max_size_text.trim()));
                }
                let adv_summary = if summary_parts.is_empty() {
                    "non renseigné".to_string()
                } else {
                    summary_parts.join(" · ")
                };
                let adv_label = format!(
                    "{} avancé (type MIME, taille, priorité) — {}",
                    if ed.advanced_open { "▾" } else { "▸" },
                    adv_summary
                );
                let adv_resp = ui.add(
                    egui::Label::new(ui::mono(&adv_label, 11.0, ui::TEXT_SOFT))
                        .sense(Sense::click()),
                );
                if adv_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if adv_resp.clicked() {
                    ed.advanced_open = !ed.advanced_open;
                }
                if ed.advanced_open {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let mime_w = avail - 2.0 * 112.0 - 20.0;
                        ui.vertical(|ui| {
                            ui.set_width(mime_w);
                            field_label(ui, "types MIME");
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
                    ui.add_space(3.0);
                    ui::label(
                        ui,
                        "types MIME (type technique du fichier, ex. application/pdf, image/*) — * remplace n'importe quelle suite de caractères · taille : 0 = pas de limite, bornes en Mo",
                        10.0,
                        ui::MUTED,
                    );
                    let prio = match ed.index {
                        Some(i) => format!(
                            "priorité actuelle : n°{} — l'ordre se règle dans la liste avec monter / descendre (la première règle qui correspond gagne)",
                            i + 1
                        ),
                        None => format!(
                            "ce dossier sera ajouté en fin de liste (priorité n°{}) — l'ordre se règle ensuite avec monter / descendre",
                            self.settings.targets.len() + 1
                        ),
                    };
                    ui.add_space(3.0);
                    ui::label(ui, &prio, 10.0, ui::MUTED);
                }
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    let doc_kind = ed.kind == FolderKind::Documents;
                    let mut sub = ed.subfolders && doc_kind;
                    if ui::checkbox_row(
                        ui,
                        &mut sub,
                        "sous-dossiers par thème (documents seulement)",
                        doc_kind,
                    ) {
                        ed.subfolders = sub;
                    }
                    ui::checkbox_row(ui, &mut ed.enabled, "dossier actif", true);
                });
                if ed.kind != FolderKind::Documents {
                    ui.add_space(2.0);
                    ui::label(
                        ui,
                        &format!(
                            "sous-dossiers par thème : disponibles uniquement pour le type documents (type actuel : {})",
                            ed.kind.label_fr()
                        ),
                        10.0,
                        ui::MUTED,
                    );
                }
                // Avertissements visibles même section « avancé » repliée.
                if let Ok(preview) = ed.build() {
                    for w in super::regles::local_target_warnings(&preview) {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui::label(ui, "[attention]", 11.0, ui::TEXT);
                            ui.add(egui::Label::new(ui::mono(&w, 11.0, ui::TEXT_SOFT)).wrap());
                        });
                    }
                }
                if let Some(err) = &ed.error {
                    ui.add_space(6.0);
                    ui::label(ui, format!("[erreur] {err}"), 11.0, ui::ACCENT_BRIGHT);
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
                    self.history_expanded = None;
                    self.undo_feedback = None;
                    self.undo_confirm = None;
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

    pub(super) fn render_undo_confirm(&mut self, ctx: &Context) {
        let Some(ids) = self.undo_confirm.clone() else {
            return;
        };
        let n = ids.len();
        let mut close = false;
        let mut confirm = false;
        let verb = if n < 2 { "retourne" } else { "retournent" };
        let undo_running = self.undo_running;
        Window::new("undo_batch_confirm")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui::label(ui, "remettre à l'origine ?", 17.0, ui::TEXT);
                ui.add_space(8.0);
                ui::label(
                    ui,
                    &format!(
                        "{} fichier{} {} à l'emplacement d'origine (aucun écrasement). Les déplacements réussis seront marqués « déjà annulé ».",
                        n,
                        accord_s(n),
                        verb
                    ),
                    12.0,
                    ui::TEXT_SOFT,
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(!undo_running, |ui| {
                                ui::button(ui, "remettre à l'origine", BtnKind::Danger, 32.0)
                            })
                            .inner
                            .clicked()
                        {
                            confirm = true;
                        }
                        if ui::button(ui, "annuler", BtnKind::Ghost, 32.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if confirm {
            self.undo_confirm = None;
            self.start_undo(ids);
        } else if close {
            self.undo_confirm = None;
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
