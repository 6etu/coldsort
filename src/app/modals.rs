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
                    ui::label(ui, self.tr("importer une configuration", "import a configuration"), 18.0, ui::TEXT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, "x", BtnKind::Ghost).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui::label(
                    ui,
                    self.tr(
                        "Le fichier TOML remplace la configuration courante (dossiers, règles, démarrage automatique).",
                        "The TOML file replaces the current configuration (folders, rules, launch at startup).",
                    ),
                    11.5,
                    ui::TEXT_SOFT,
                );
                ui.add_space(10.0);
                field_label(ui, self.tr("chemin du fichier .toml", "path to the .toml file"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::text_input(ui, &mut path_text, "C:/Users/.../config.toml", ui.available_width() - 110.0);
                    if ui::button(ui, self.tr("importer", "import"), BtnKind::Primary, 32.0).clicked() {
                        import = true;
                    }
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, self.tr("annuler", "cancel"), BtnKind::Ghost, 32.0).clicked() {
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
                            let mut import_msg = self
                                .tr("configuration importée", "configuration imported")
                                .to_string();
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
                                            self.tr(
                                                "configuration importée · entrée de démarrage Windows ajoutée",
                                                "configuration imported · Windows startup entry added",
                                            )
                                            .to_string()
                                        } else {
                                            self.tr(
                                                "configuration importée · entrée de démarrage Windows retirée",
                                                "configuration imported · Windows startup entry removed",
                                            )
                                            .to_string()
                                        }
                                    }
                                    Err(e) => {
                                        start_kind = ToastKind::Warn;
                                        match self.lang() {
                                            crate::i18n::Lang::Fr => format!(
                                                "configuration importée · démarrage automatique non mis à jour : {e}"
                                            ),
                                            crate::i18n::Lang::En => format!(
                                                "configuration imported · launch at startup not updated: {e}"
                                            ),
                                        }
                                    }
                                };
                            }
                            self.toast(import_msg, start_kind);
                        } else {
                            self.toast(
                                self.tr(
                                    "la configuration n'a pas pu être enregistrée",
                                    "the configuration could not be saved",
                                ),
                                ToastKind::Error,
                            );
                        }
                        close = true;
                    }
                    Err(e) => self.toast(
                        match self.lang() {
                            crate::i18n::Lang::Fr => {
                                format!("configuration TOML invalide : {e}")
                            }
                            crate::i18n::Lang::En => {
                                format!("invalid TOML configuration: {e}")
                            }
                        },
                        ToastKind::Error,
                    ),
                },
                Err(e) => self.toast(
                    match self.lang() {
                        crate::i18n::Lang::Fr => {
                            format!("lecture de la configuration impossible : {e}")
                        }
                        crate::i18n::Lang::En => {
                            format!("could not read configuration: {e}")
                        }
                    },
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
                        if ed.index.is_some() {
                            self.tr("modifier le dossier cible", "edit target folder")
                        } else {
                            self.tr("nouveau dossier cible", "new target folder")
                        },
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
                        field_label(ui, self.tr("nom", "name"));
                        ui::text_input(ui, &mut ed.name, "Factures EDF", avail - 232.0);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        field_label(ui, self.tr("type de contenu accepté", "accepted content type"));
                        ComboBox::from_id_salt("target_kind")
                            .width(220.0)
                            .selected_text(ui::mono(ed.kind.label(self.lang()), 11.5, ui::TEXT))
                            .show_ui(ui, |ui| {
                                for k in FolderKind::all() {
                                    ui.selectable_value(&mut ed.kind, k, k.label(self.lang()));
                                }
                            });
                    });
                });
                ui.add_space(4.0);
                ui::label(
                    ui,
                    self.tr(
                        "type de contenu : verrouille la nature réelle du fichier (un pdf ne peut aller que dans documents, une image que dans images ; « tout contenu » accepte tout) — l'extension seule ne suffit pas à changer ce type",
                        "content type: locks the real nature of the file (a pdf can only go to documents, an image only to images; \"any content\" accepts everything); the extension alone cannot change this type",
                    ),
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(8.0);
                field_label(ui, self.tr("chemin du dossier cible", "target folder path"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::text_input(ui, &mut ed.path_text, "C:/Users/.../ColdSort/Documents", avail - 98.0);
                    if ui::button(ui, self.tr("parcourir", "browse"), BtnKind::Secondary, 32.0).clicked()
                    {
                        action = 4;
                    }
                });
                ui.add_space(8.0);
                field_label(
                    ui,
                    self.tr(
                        "extensions (séparées par des virgules)",
                        "extensions (comma-separated)",
                    ),
                );
                ui::text_area(ui, &mut ed.extensions_text, "pdf, docx, odt…", 2, avail);
                ui.add_space(3.0);
                ui::label(
                    ui,
                    self.tr(
                        "extensions : le fichier doit finir par l'une d'elles — * remplace n'importe quelle suite de caractères, ? un seul caractère",
                        "extensions: the file must end with one of them; * matches any run of characters, ? a single character",
                    ),
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(8.0);
                field_label(
                    ui,
                    self.tr(
                        "mots-clés (nom du fichier + texte extrait)",
                        "keywords (file name + extracted text)",
                    ),
                );
                ui::text_area(ui, &mut ed.keywords_text, "facture, edf, électricité…", 2, avail);
                ui.add_space(3.0);
                ui::label(
                    ui,
                    self.tr(
                        "mots-clés : cherchés dans le nom du fichier et dans le texte extrait — un seul mot-clé suffit",
                        "keywords: searched in the file name and extracted text; one keyword is enough",
                    ),
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(6.0);
                ui::label(
                    ui,
                    self.tr(
                        "tous les critères renseignés doivent correspondre (ET) ; dans un critère, une seule valeur suffit (OU)",
                        "all provided criteria must match (AND); within one criterion, a single value is enough (OR)",
                    ),
                    10.0,
                    ui::MUTED,
                );
                ui.add_space(10.0);

                // Section « avancé » repliable : type MIME, taille, priorité. Le résumé
                // reste visible replié pour ne rien cacher silencieusement.
                let mut summary_parts: Vec<String> = Vec::new();
                if !ed.mime_text.trim().is_empty() {
                    summary_parts.push(match self.lang() {
                        crate::i18n::Lang::Fr => format!("type MIME {}", ed.mime_text.trim()),
                        crate::i18n::Lang::En => format!("MIME type {}", ed.mime_text.trim()),
                    });
                }
                if !ed.min_size_text.trim().is_empty() {
                    summary_parts.push(match self.lang() {
                        crate::i18n::Lang::Fr => {
                            format!("taille min {} Mo", ed.min_size_text.trim())
                        }
                        crate::i18n::Lang::En => {
                            format!("min size {} MB", ed.min_size_text.trim())
                        }
                    });
                }
                if !ed.max_size_text.trim().is_empty() {
                    summary_parts.push(match self.lang() {
                        crate::i18n::Lang::Fr => {
                            format!("taille max {} Mo", ed.max_size_text.trim())
                        }
                        crate::i18n::Lang::En => {
                            format!("max size {} MB", ed.max_size_text.trim())
                        }
                    });
                }
                let adv_summary = if summary_parts.is_empty() {
                    self.tr("non renseigné", "not set").to_string()
                } else {
                    summary_parts.join(" · ")
                };
                let adv_label = match self.lang() {
                    crate::i18n::Lang::Fr => format!(
                        "{} avancé (type MIME, taille, priorité) — {}",
                        if ed.advanced_open { "▾" } else { "▸" },
                        adv_summary
                    ),
                    crate::i18n::Lang::En => format!(
                        "{} advanced (MIME type, size, priority) — {}",
                        if ed.advanced_open { "▾" } else { "▸" },
                        adv_summary
                    ),
                };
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
                            field_label(ui, self.tr("types MIME", "MIME types"));
                            ui::text_input(ui, &mut ed.mime_text, "application/pdf, image/*…", mime_w);
                        });
                        ui.vertical(|ui| {
                            ui.set_width(112.0);
                            field_label(ui, self.tr("taille min (mo)", "min size (MB)"));
                            ui::text_input(ui, &mut ed.min_size_text, "0", 112.0);
                        });
                        ui.vertical(|ui| {
                            ui.set_width(112.0);
                            field_label(ui, self.tr("taille max (mo)", "max size (MB)"));
                            ui::text_input(ui, &mut ed.max_size_text, "0", 112.0);
                        });
                    });
                    ui.add_space(3.0);
                    ui::label(
                        ui,
                        self.tr(
                            "types MIME (type technique du fichier, ex. application/pdf, image/*) — * remplace n'importe quelle suite de caractères · taille : 0 = pas de limite, bornes en Mo",
                            "MIME types (technical file type, e.g. application/pdf, image/*); * matches any run of characters · size: 0 = no limit, bounds in MB",
                        ),
                        10.0,
                        ui::MUTED,
                    );
                    let prio = match (ed.index, self.lang()) {
                        (Some(i), crate::i18n::Lang::Fr) => format!(
                            "priorité actuelle : n°{} — l'ordre se règle dans la liste avec monter / descendre (la première règle qui correspond gagne)",
                            i + 1
                        ),
                        (None, crate::i18n::Lang::Fr) => format!(
                            "ce dossier sera ajouté en fin de liste (priorité n°{}) — l'ordre se règle ensuite avec monter / descendre",
                            self.settings.targets.len() + 1
                        ),
                        (Some(i), crate::i18n::Lang::En) => format!(
                            "current priority: #{} — order is set in the list with up / down (the first matching rule wins)",
                            i + 1
                        ),
                        (None, crate::i18n::Lang::En) => format!(
                            "this folder will be added at the end of the list (priority #{}) — reorder afterwards with up / down",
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
                        self.tr(
                            "sous-dossiers par thème (documents seulement)",
                            "themed subfolders (documents only)",
                        ),
                        doc_kind,
                    ) {
                        ed.subfolders = sub;
                    }
                    ui::checkbox_row(ui, &mut ed.enabled, self.tr("dossier actif", "active folder"), true);
                });
                if ed.kind != FolderKind::Documents {
                    ui.add_space(2.0);
                    ui::label(
                        ui,
                        &match self.lang() {
                            crate::i18n::Lang::Fr => format!(
                                "sous-dossiers par thème : disponibles uniquement pour le type documents (type actuel : {})",
                                ed.kind.label(self.lang())
                            ),
                            crate::i18n::Lang::En => format!(
                                "themed subfolders: available only for the documents type (current type: {})",
                                ed.kind.label(self.lang())
                            ),
                        },
                        10.0,
                        ui::MUTED,
                    );
                }
                // Avertissements visibles même section « avancé » repliée.
                if let Ok(preview) = ed.build_lang(self.lang()) {
                    for w in super::regles::local_target_warnings_lang(&preview, self.lang()) {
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
                        if ui::button(ui, self.tr("supprimer", "delete"), BtnKind::Danger, 32.0).clicked()
                        {
                            action = 3;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, self.tr("enregistrer", "save"), BtnKind::Primary, 32.0).clicked()
                        {
                            action = 2;
                        }
                        if ui::button(ui, self.tr("annuler", "cancel"), BtnKind::Ghost, 32.0).clicked() {
                            action = 1;
                        }
                    });
                });
                    });
            });

        match action {
            1 => {}
            2 => match ed.build_lang(self.lang()) {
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
                    ui::label(
                        ui,
                        self.tr("choisir un dossier", "choose a folder"),
                        18.0,
                        ui::TEXT,
                    );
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
                        self.tr("chemin du dossier", "folder path"),
                        avail - 76.0,
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui::button(ui, self.tr("aller", "go"), BtnKind::Secondary, 32.0).clicked()
                        || enter
                    {
                        navigate_to = Some(PathBuf::from(picker.path_text.trim()));
                    }
                });
                ui.add_space(6.0);
                ui::label(
                    ui,
                    &match self.lang() {
                        crate::i18n::Lang::Fr => {
                            format!("dossier courant : {}", picker.current.display())
                        }
                        crate::i18n::Lang::En => {
                            format!("current folder: {}", picker.current.display())
                        }
                    },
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
                    .corner_radius(2.0)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("picker_scroll")
                            .max_height(260.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(parent) = picker.current.parent() {
                                    if folder_row(
                                        ui,
                                        "..",
                                        self.tr("dossier parent", "parent folder"),
                                        true,
                                    ) {
                                        navigate_to = Some(parent.to_path_buf());
                                    }
                                }
                                if picker.entries.is_empty() {
                                    ui.add_space(8.0);
                                    ui::label(
                                        ui,
                                        self.tr("aucun sous-dossier", "no subfolder"),
                                        11.0,
                                        ui::MUTED,
                                    );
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
                        if ui::button(
                            ui,
                            self.tr("choisir ce dossier", "choose this folder"),
                            BtnKind::Primary,
                            32.0,
                        )
                        .clicked()
                        {
                            action = 2;
                        }
                        if ui::button(ui, self.tr("annuler", "cancel"), BtnKind::Ghost, 32.0)
                            .clicked()
                        {
                            action = 1;
                        }
                    });
                });
            });

        if let Some(path) = navigate_to {
            picker.navigate(path, self.lang());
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
            .unwrap_or_else(|| self.tr("ce dossier", "this folder").to_string());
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
                ui::label(
                    ui,
                    self.tr("supprimer le dossier cible ?", "delete this target folder?"),
                    17.0,
                    ui::TEXT,
                );
                ui.add_space(8.0);
                ui::label(
                    ui,
                    &match self.lang() {
                        crate::i18n::Lang::Fr => format!("« {name} » sera retiré de la liste des dossiers cibles. Aucun fichier n'est supprimé du disque."),
                        crate::i18n::Lang::En => format!("\"{name}\" will be removed from the target folders. No file is deleted from disk."),
                    },
                    11.5,
                    ui::TEXT_SOFT,
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, self.tr("supprimer", "delete"), BtnKind::Danger, 32.0).clicked()
                        {
                            confirm = true;
                        }
                        if ui::button(ui, self.tr("annuler", "cancel"), BtnKind::Ghost, 32.0).clicked() {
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
                ui::label(ui, self.tr("effacer l'historique", "clear history"), 17.0, ui::TEXT);
                ui.add_space(8.0);
                ui::label(
                    ui,
                    &match self.lang() {
                        crate::i18n::Lang::Fr => {
                            format!("{count} décisions seront définitivement supprimées.")
                        }
                        crate::i18n::Lang::En => {
                            format!("{count} decisions will be permanently deleted.")
                        }
                    },
                    12.5,
                    ui::TEXT_SOFT,
                );
                ui.add_space(4.0);
                ui::label(
                    ui,
                    self.tr(
                        "Les fichiers déjà déplacés ne seront pas replacés. Cette action est irréversible.",
                        "Files already moved will not be restored. This action is irreversible.",
                    ),
                    11.0,
                    ui::MUTED,
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, self.tr("effacer", "clear"), BtnKind::Danger, 32.0).clicked() {
                            confirm = true;
                        }
                        if ui::button(ui, self.tr("annuler", "cancel"), BtnKind::Ghost, 32.0).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if confirm {
            match self.history.clear() {
                Ok(n) => {
                    let noun = match (n, self.lang()) {
                        (1, crate::i18n::Lang::Fr) => "décision",
                        (_, crate::i18n::Lang::Fr) => "décisions",
                        (1, crate::i18n::Lang::En) => "decision",
                        (_, crate::i18n::Lang::En) => "decisions",
                    };
                    self.entries.clear();
                    self.selected.clear();
                    self.history_expanded = None;
                    self.undo_feedback = None;
                    self.undo_confirm = None;
                    self.refresh_history();
                    self.toast(
                        match (n, self.lang()) {
                            (_, crate::i18n::Lang::Fr) => format!("{n} {noun} supprimées"),
                            (_, crate::i18n::Lang::En) => format!("{n} {noun} deleted"),
                        },
                        ToastKind::Success,
                    );
                }
                Err(e) => self.toast(
                    match self.lang() {
                        crate::i18n::Lang::Fr => format!("effacement impossible : {e}"),
                        crate::i18n::Lang::En => format!("clear failed: {e}"),
                    },
                    ToastKind::Error,
                ),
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
        let undo_running = self.undo_running;
        let verb = match (n < 2, self.lang()) {
            (true, crate::i18n::Lang::Fr) => "retourne",
            (false, crate::i18n::Lang::Fr) => "retournent",
            _ => "go",
        };
        Window::new("undo_batch_confirm")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .order(Order::Foreground)
            .frame(ui::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui::label(
                    ui,
                    self.tr("remettre à l'origine ?", "restore to original?"),
                    17.0,
                    ui::TEXT,
                );
                ui.add_space(8.0);
                ui::label(
                    ui,
                    &match self.lang() {
                        crate::i18n::Lang::Fr => format!(
                            "{} fichier{} {} à l'emplacement d'origine (aucun écrasement). Les déplacements réussis seront marqués « déjà annulé ».",
                            n,
                            accord_s(n),
                            verb
                        ),
                        crate::i18n::Lang::En => format!(
                            "{} file{} will {} back to the original location (no overwriting). Successful undos will be marked \"already undone\".",
                            n,
                            accord_s(n),
                            verb
                        ),
                    },
                    12.0,
                    ui::TEXT_SOFT,
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(!undo_running, |ui| {
                                ui::button(
                                    ui,
                                    self.tr("remettre à l'origine", "restore"),
                                    BtnKind::Danger,
                                    32.0,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            confirm = true;
                        }
                        if ui::button(ui, self.tr("annuler", "cancel"), BtnKind::Ghost, 32.0).clicked() {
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
        let tag = toast_tag_lang(t.kind, self.lang());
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
