use super::launch::*;
use super::*;

impl ColdSortApp {
    // ------------------------------------------------------------------ configuration

    pub(super) fn render_configuration_content(&mut self, ui: &mut Ui) {
        let dirty = self.config_dirty;
        let mut export_config_clicked = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, "configuration", 26.0, ui::TEXT);
                ui.add_space(1.0);
                ui::label(
                    ui,
                    "règles de tri, dossiers cibles et intelligence locale",
                    11.5,
                    ui::MUTED,
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (text, color) = if dirty {
                    ("sauvegarde auto · en cours…", ui::TEXT_SOFT)
                } else {
                    ("sauvegarde auto · enregistré", ui::MUTED)
                };
                ui::label(ui, text, 10.5, color);
                ui.add_space(8.0);
                if ui::button_small(ui, "exporter config", BtnKind::Ghost).clicked() {
                    export_config_clicked = true;
                }
                ui.add_space(4.0);
                if ui::button_small(ui, "importer config", BtnKind::Ghost).clicked() {
                    self.config_import_open = true;
                }
            });
        });
        if export_config_clicked {
            self.export_config();
        }
        ui.add_space(14.0);

        let gap = 16.0;
        let left_w = 492.0;
        let right_w = (ui.available_width() - left_w - gap).max(420.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                self.render_config_left(ui, left_w);
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                self.render_config_targets(ui, right_w);
            });
        });
    }

    pub(super) fn render_config_left(&mut self, ui: &mut Ui, col_w: f32) {
        let inner_w = col_w - 32.0;
        // --- Dossier surveillé ---
        let mut watched_changed = false;
        let mut browse_watched = false;
        let watched_exists = self.settings.watched_folder.is_dir();
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui::section_title(ui, "dossier surveillé");
            ui.add_space(8.0);
            let avail = inner_w;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let resp = ui::text_input(
                    ui,
                    &mut self.watched_text,
                    "C:/Users/.../Downloads",
                    avail - 96.0,
                );
                if resp.changed() {
                    watched_changed = true;
                }
                if ui::button(ui, "parcourir", BtnKind::Secondary, 32.0).clicked() {
                    browse_watched = true;
                }
            });
            ui.add_space(6.0);
            if watched_exists {
                ui::label(
                    ui,
                    "dossier détecté · seuls les fichiers à sa racine sont triés",
                    10.5,
                    ui::MUTED,
                );
            } else {
                ui::label(
                    ui,
                    "dossier introuvable pour le moment · vérifiez le chemin",
                    10.5,
                    ui::TEXT_SOFT,
                );
            }
        });
        if watched_changed {
            let old = self.settings.clone();
            self.settings.watched_folder = PathBuf::from(self.watched_text.trim());
            self.on_settings_edited(old);
        }
        if browse_watched {
            let start = self.settings.watched_folder.clone();
            self.open_picker(PickerTarget::Watched, &start);
        }
        ui.add_space(12.0);

        // --- Options de tri ---
        let old = self.settings.clone();
        let mut options_changed = false;
        let mut browse_unsorted = false;
        let mut fallback_local = self.settings.fallback_mode;
        let mut unsorted_changed = false;
        let mut unsorted_text_local = self.unsorted_text.clone();
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui::section_title(ui, "options de tri");
            ui.add_space(8.0);
            let col_w = (inner_w - 14.0) / 2.0;
            let mut row =
                |ui: &mut Ui, left: (&mut bool, &str, &str), right: (&mut bool, &str, &str)| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.allocate_ui_with_layout(
                            vec2(col_w, 22.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if toggle_option(ui, left.0, left.1, left.2) {
                                    options_changed = true;
                                }
                            },
                        );
                        ui.allocate_ui_with_layout(
                            vec2(col_w, 22.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if toggle_option(ui, right.0, right.1, right.2) {
                                    options_changed = true;
                                }
                            },
                        );
                    });
                };
            row(
                ui,
                (
                    &mut self.settings.simulation_default,
                    "simulation par défaut",
                    "aucun fichier n'est déplacé tant que la simulation est active",
                ),
                (
                    &mut self.settings.confirm_before_move,
                    "confirmer avant déplacement",
                    "demande une confirmation avant chaque tri réel",
                ),
            );
            ui.add_space(5.0);
            row(
                ui,
                (
                    &mut self.settings.continuous_watch,
                    "surveillance continue",
                    "trie automatiquement les nouveaux fichiers stables",
                ),
                (
                    &mut self.settings.rename_conflicts,
                    "renommer les conflits",
                    "ajoute « (1) », « (2) »… au lieu d'écraser",
                ),
            );
            ui.add_space(5.0);
            row(
                ui,
                (
                    &mut self.settings.detect_duplicates,
                    "détecter les doublons",
                    "compare les empreintes SHA-256 et ignore les copies",
                ),
                (
                    &mut self.settings.create_missing_targets,
                    "créer les dossiers manquants",
                    "crée les dossiers cibles et sous-dossiers à la demande",
                ),
            );
            ui.add_space(8.0);
            ui::hsep(ui, ui.available_width());
            ui.add_space(8.0);
            ui::label(ui, "si aucune catégorie ne correspond", 10.5, ui::MUTED);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui::filter_chip(ui, "dossier Divers", fallback_local == FallbackMode::Divers)
                    .clicked()
                {
                    fallback_local = FallbackMode::Divers;
                }
                if ui::filter_chip(
                    ui,
                    "dossier non trié",
                    fallback_local == FallbackMode::Unsorted,
                )
                .clicked()
                {
                    fallback_local = FallbackMode::Unsorted;
                }
            });
            if fallback_local == FallbackMode::Unsorted {
                ui.add_space(6.0);
                let avail = inner_w;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let resp = ui::text_input(
                        ui,
                        &mut unsorted_text_local,
                        "C:/Users/.../ColdSort/Non trié",
                        avail - 96.0,
                    );
                    if resp.changed() {
                        unsorted_changed = true;
                    }
                    if ui::button(ui, "parcourir", BtnKind::Secondary, 32.0).clicked() {
                        browse_unsorted = true;
                    }
                });
            } else {
                ui.add_space(4.0);
                ui::label(
                    ui,
                    "repli dans le dossier « Divers » des dossiers cibles",
                    10.0,
                    ui::MUTED_2,
                );
            }
        });
        if fallback_local != self.settings.fallback_mode {
            self.settings.fallback_mode = fallback_local;
            options_changed = true;
        }
        if unsorted_changed {
            self.unsorted_text = unsorted_text_local;
            self.settings.unsorted_folder = PathBuf::from(self.unsorted_text.trim());
            options_changed = true;
        }
        if options_changed {
            self.on_settings_edited(old);
        }
        if browse_unsorted {
            let start = self.settings.unsorted_folder.clone();
            self.open_picker(PickerTarget::Unsorted, &start);
        }
        ui.add_space(12.0);

        // --- Démarrage automatique ---
        let old = self.settings.clone();
        let mut autostart_on = self.settings.launch_at_startup;
        let mut autostart_changed = false;
        let mut autostart_update = false;
        let exe_path = std::env::current_exe().ok();
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui::section_title(ui, "démarrage automatique");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::toggle_switch(ui, &mut autostart_on, !self.demo) {
                        autostart_changed = true;
                    }
                    ui::label(
                        ui,
                        if autostart_on {
                            "activé"
                        } else {
                            "désactivé"
                        },
                        10.5,
                        if autostart_on { ui::TEXT } else { ui::MUTED },
                    );
                });
            });
            ui.add_space(8.0);
            if autostart_on {
                ui::label(
                    ui,
                    "ColdSort démarre à chaque ouverture de session.",
                    10.5,
                    ui::TEXT_SOFT,
                );
                if let Some(path) = &exe_path {
                    ui.add_space(2.0);
                    ui::label(
                        ui,
                        truncate_chars(&format!("binaire : {}", path.display()), 10),
                        10.0,
                        ui::MUTED_2,
                    )
                    .on_hover_text(path.display().to_string());
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if !self.demo
                        && ui::button_small(ui, "mettre à jour le chemin", BtnKind::Ghost).clicked()
                    {
                        autostart_update = true;
                    }
                    ui::label(
                        ui,
                        "si le binaire a été déplacé ou remplacé",
                        10.0,
                        ui::MUTED_2,
                    );
                });
            } else {
                ui::label(
                    ui,
                    "ColdSort ne sera pas lancé automatiquement.",
                    10.5,
                    ui::MUTED,
                );
                ui.add_space(3.0);
                ui::label(
                    ui,
                    "activez cette option pour qu'il redémarre avec votre session.",
                    10.0,
                    ui::MUTED_2,
                );
            }
        });
        if autostart_changed {
            let result = if autostart_on {
                crate::autostart::enable()
            } else {
                crate::autostart::disable()
            };
            match result {
                Ok(()) => {
                    self.settings.launch_at_startup = autostart_on;
                    self.on_settings_edited(old);
                    self.toast(
                        if autostart_on {
                            "démarrage automatique activé"
                        } else {
                            "démarrage automatique désactivé"
                        },
                        ToastKind::Success,
                    );
                }
                Err(e) => self.toast(format!("démarrage automatique : {e}"), ToastKind::Error),
            }
        }
        if autostart_update {
            match crate::autostart::update() {
                Ok(()) => self.toast("chemin du binaire mis à jour", ToastKind::Success),
                Err(e) => self.toast(format!("mise à jour impossible : {e}"), ToastKind::Error),
            }
        }
        ui.add_space(12.0);

        // --- IA locale Ollama ---
        let old = self.settings.clone();
        let mut ai_changed = false;
        let mut endpoint_changed = false;
        let mut model_selected: Option<String> = None;
        let mut test_clicked = false;
        let mut enabled_local = self.settings.ai.enabled;
        let mut toggle_changed = false;
        let ai_models = self.ai_models.clone();
        let ai_testing = self.ai_testing;
        let current_model = self.settings.ai.model.clone();
        let probe_message = self.ai_probe_message.clone();
        let probe_ok = self.ai_probe_ok;

        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui::section_title(ui, "ia locale · ollama");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::toggle_switch(ui, &mut enabled_local, true) {
                        toggle_changed = true;
                    }
                    ui::label(
                        ui,
                        if enabled_local {
                            "activée"
                        } else {
                            "désactivée"
                        },
                        10.5,
                        if enabled_local { ui::TEXT } else { ui::MUTED },
                    );
                });
            });
            ui.add_space(8.0);
            let enabled = enabled_local;
            ui.add_enabled_ui(enabled, |ui| {
                let avail = inner_w;
                let model_w = 208.0;
                let endpoint_w = (avail - model_w - 10.0).max(160.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.vertical(|ui| {
                        ui.set_width(endpoint_w);
                        field_label(ui, "adresse locale");
                        let resp = ui::text_input(
                            ui,
                            &mut self.settings.ai.endpoint,
                            "http://localhost:11434",
                            endpoint_w,
                        );
                        if resp.changed() {
                            endpoint_changed = true;
                        }
                    });
                    ui.vertical(|ui| {
                        ui.set_width(model_w);
                        field_label(ui, "modèle");
                        let mut models: Vec<String> = Vec::new();
                        if !current_model.is_empty() {
                            models.push(current_model.clone());
                        }
                        for m in SUGGESTED_MODELS {
                            if !models.iter().any(|x| x == m) {
                                models.push((*m).to_string());
                            }
                        }
                        for m in &ai_models {
                            if !models.iter().any(|x| x == m) {
                                models.push(m.clone());
                            }
                        }
                        ComboBox::from_id_salt("ai_model")
                            .width(model_w)
                            .selected_text(ui::mono(
                                if current_model.is_empty() {
                                    "choisir un modèle"
                                } else {
                                    &current_model
                                },
                                11.5,
                                ui::TEXT,
                            ))
                            .show_ui(ui, |ui| {
                                for m in &models {
                                    if ui
                                        .selectable_label(
                                            current_model == *m,
                                            ui::mono(m, 11.5, ui::TEXT),
                                        )
                                        .clicked()
                                    {
                                        model_selected = Some(m.clone());
                                    }
                                }
                            });
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!ai_testing, |ui| {
                        let label = if ai_testing {
                            "connexion…"
                        } else {
                            "tester la connexion"
                        };
                        if ui::button(ui, label, BtnKind::Secondary, 30.0).clicked() {
                            test_clicked = true;
                        }
                    });
                    ui.add_space(4.0);
                    let hint = format!("ollama pull {}", current_model);
                    ui::label(ui, truncate_chars(&hint, 34), 10.5, ui::MUTED);
                });
            });
            ui.add_space(6.0);
            if let Some(msg) = &probe_message {
                let color = if probe_ok == Some(true) {
                    ui::TEXT_SOFT
                } else {
                    ui::ACCENT_BRIGHT
                };
                ui::label(ui, truncate_chars(msg, 88), 10.5, color);
            } else if ai_testing {
                ui::label(ui, "connexion à ollama…", 10.5, ui::TEXT_SOFT);
            } else {
                ui::label(
                    ui,
                    "désactivée par défaut · aucun envoi cloud · adresse locale uniquement",
                    10.5,
                    ui::MUTED,
                );
            }
        });

        if toggle_changed {
            self.settings.ai.enabled = enabled_local;
            ai_changed = true;
        }
        if let Some(m) = model_selected {
            self.settings.ai.model = m;
            ai_changed = true;
        }
        if endpoint_changed {
            ai_changed = true;
        }
        if ai_changed {
            self.ai_probe_message = None;
            self.ai_probe_ok = None;
            self.on_settings_edited(old);
        }
        if test_clicked {
            self.start_ai_probe();
        }
    }

    pub(super) fn export_config(&mut self) {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let path = self.data_dir.join(format!("config_{stamp}.toml"));
        match self.settings.save(&path) {
            Ok(()) => self.toast(
                format!("configuration exportée → {}", path.display()),
                ToastKind::Success,
            ),
            Err(e) => self.toast(
                format!("export de configuration impossible : {e}"),
                ToastKind::Error,
            ),
        }
    }

    pub(super) fn render_config_targets(&mut self, ui: &mut Ui, col_w: f32) {
        let inner_w = col_w - 32.0;
        let mut add_clicked = false;
        let mut action: Option<TargetAction> = None;
        let total = self.settings.targets.len();
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui::section_title(ui, "dossiers cibles");
                ui.add_space(2.0);
                ui::chip(ui, &total.to_string(), ui::MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button_small(ui, "+ ajouter", BtnKind::Secondary).clicked() {
                        add_clicked = true;
                    }
                });
            });
            ui.add_space(8.0);
            for (idx, target) in self.settings.targets.iter().enumerate() {
                if let Some(a) = render_target_row(ui, idx, target, total) {
                    action = Some(a);
                }
            }
            if total == 0 {
                ui::label(ui, "aucun dossier cible · ajoutez-en un pour commencer", 11.5, ui::MUTED);
            }
            ui.add_space(8.0);
            ui::label(
                ui,
                "les règles avec mots-clés, mime ou taille passent avant les extensions · réordonnez avec ^ v",
                10.0,
                ui::MUTED_2,
            );
        });

        if add_clicked {
            self.open_target_editor(None);
        } else if let Some(act) = action {
            match act {
                TargetAction::Edit(i) => self.open_target_editor(Some(i)),
                TargetAction::MoveUp(i) => {
                    if i > 0 && i < self.settings.targets.len() {
                        self.settings.targets.swap(i - 1, i);
                        self.mark_dirty();
                        self.sync_runtime();
                    }
                }
                TargetAction::MoveDown(i) => {
                    if i + 1 < self.settings.targets.len() {
                        self.settings.targets.swap(i, i + 1);
                        self.mark_dirty();
                        self.sync_runtime();
                    }
                }
            }
        }
    }
}
