use super::widgets::*;
use super::*;

impl ColdSortApp {
    // ------------------------------------------------------------------ réglages

    pub(super) fn render_reglages_content(&mut self, ui: &mut Ui) {
        let dirty = self.config_dirty;
        let mut export_config_clicked = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, "réglages", 26.0, ui::TEXT);
                ui.add_space(1.0);
                ui::label(
                    ui,
                    "dossier surveillé, options de tri, démarrage automatique et configuration",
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
        let col_w = ui.available_width().min(760.0);
        self.render_config_left(ui, col_w);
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
        let toggle_block = |ui: &mut Ui,
                            value: &mut bool,
                            label: &str,
                            hint: &str,
                            on_text: &str,
                            off_text: &str|
         -> bool {
            let changed = toggle_option(ui, value, label, hint);
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(ui::mono(
                    if *value { on_text } else { off_text },
                    10.0,
                    ui::MUTED,
                ))
                .wrap(),
            );
            ui.add_space(8.0);
            changed
        };
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui::section_title(ui, "options de tri");
            ui.add_space(8.0);
            if toggle_block(
                ui,
                &mut self.settings.simulation_default,
                "simulation par défaut",
                "aucun fichier n'est déplacé tant que la simulation est active",
                "activé : simulation durable — aucun fichier n'est déplacé, ni par la surveillance ni par le tri automatique ; le plan peut toujours être exécuté en réel ponctuellement.",
                "désactivé : réel durable — la surveillance et le tri automatique déplacent réellement les fichiers ; chaque déplacement reste annulable depuis le journal.",
            ) {
                options_changed = true;
            }
            if toggle_block(
                ui,
                &mut self.settings.continuous_watch,
                "surveillance continue",
                "trie automatiquement les nouveaux fichiers stables",
                "activé : les nouveaux fichiers stables du dossier surveillé sont triés automatiquement à l'intervalle choisi ci-dessous.",
                "désactivé : tri à la demande uniquement — lancez une analyse pour préparer un plan.",
            ) {
                options_changed = true;
            }
            if toggle_block(
                ui,
                &mut self.settings.rename_conflicts,
                "renommer en cas de conflit",
                "ajoute « (1) », « (2) »… au lieu d'écraser",
                "activé : en cas de conflit de nom, le fichier est renommé « (1) », « (2) »… — aucun fichier n'est écrasé.",
                "désactivé : en cas de conflit de nom, le fichier est ignoré et reste en place (aucun écrasement).",
            ) {
                options_changed = true;
            }
            if toggle_block(
                ui,
                &mut self.settings.detect_duplicates,
                "détecter les doublons",
                "compare l'empreinte SHA-256 (signature du contenu) et ignore les copies",
                "activé : les copies identiques (même empreinte SHA-256, signature du contenu ; images visuellement proches par empreinte perceptuelle) sont signalées comme doublons et laissées en place.",
                "désactivé : aucune empreinte n'est comparée — les doublons ne sont pas signalés et sont triés comme les autres fichiers.",
            ) {
                options_changed = true;
            }
            if toggle_block(
                ui,
                &mut self.settings.create_missing_targets,
                "créer les dossiers manquants",
                "crée les dossiers cibles et sous-dossiers à la demande",
                "activé : les dossiers cibles et sous-dossiers absents sont créés automatiquement lors d'un déplacement réel (jamais en simulation).",
                "désactivé : si le dossier cible manque, le fichier n'est pas déplacé et la décision est marquée en erreur.",
            ) {
                options_changed = true;
            }
            ui::label(
                ui,
                "Le tri manuel passe toujours par la revue du plan ; la surveillance automatique, quand elle est active en réel durable, trie sans revue. Le réglage historique « confirmer avant déplacement » n'est plus utilisé.",
                10.0,
                ui::MUTED,
            );
            ui.add_space(8.0);
            ui::hsep(ui, ui.available_width());
            ui.add_space(8.0);
            ui::label(ui, "si aucune catégorie ne correspond", 10.5, ui::MUTED);
            ui.add_space(2.0);
            ui::label(
                ui,
                "les fichiers qu'aucune règle ni dossier cible n'accepte suivent ce repli — ils sont marqués « à vérifier » dans le plan.",
                10.0,
                ui::MUTED,
            );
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
            if fallback_local == FallbackMode::Divers {
                ui.add_space(6.0);
                if let Some(t) = self.settings.divers_target() {
                    ui::label(
                        ui,
                        &format!(
                            "repli actif : « {} » ({}) — les fichiers sans règle y sont déposés avec la mention « à vérifier ».",
                            t.name,
                            t.path.display()
                        ),
                        10.5,
                        ui::TEXT_SOFT,
                    );
                } else {
                    ui::label(
                        ui,
                        "[attention] repli « dossier Divers » sélectionné mais aucun dossier cible Divers actif — les fichiers sans règle iront dans le dossier non trié.",
                        10.5,
                        ui::TEXT_SOFT,
                    );
                    ui.add_space(3.0);
                    ui::label(
                        ui,
                        &format!(
                            "dossier non trié utilisé par défaut : {}",
                            self.settings.unsorted_folder.display()
                        ),
                        10.0,
                        ui::MUTED,
                    );
                }
            } else {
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
                ui.add_space(4.0);
                ui::label(
                    ui,
                    "les fichiers sans règle vont dans ce dossier non trié, distinct des dossiers cibles.",
                    10.0,
                    ui::MUTED,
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

        // --- Surveillance et intervalles ---
        let old = self.settings.clone();
        let mut intervals_changed = false;
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui::section_title(ui, "surveillance et intervalles");
            ui.add_space(8.0);
            let mut watch_text = self.watch_interval_text.clone();
            let mut settle_text = self.settle_text.clone();
            let half = (inner_w - 14.0) / 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.vertical(|ui| {
                    ui.set_width(half);
                    field_label(ui, "intervalle de vérification (secondes)");
                    let resp = ui::text_input(ui, &mut watch_text, "3", half);
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if resp.lost_focus() || (resp.has_focus() && enter) {
                        if let Ok(v) = watch_text.trim().parse::<u64>() {
                            if (1..=3600).contains(&v)
                                && v != self.settings.watch_interval_secs
                            {
                                self.settings.watch_interval_secs = v;
                                intervals_changed = true;
                            }
                        }
                    }
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(ui::mono(
                            "la surveillance vérifie le dossier à cet intervalle (1 à 3600 s).",
                            10.0,
                            ui::MUTED,
                        ))
                        .wrap(),
                    );
                });
                ui.vertical(|ui| {
                    ui.set_width(half);
                    field_label(ui, "stabilité requise (secondes)");
                    let resp = ui::text_input(ui, &mut settle_text, "2", half);
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if resp.lost_focus() || (resp.has_focus() && enter) {
                        if let Ok(v) = settle_text.trim().parse::<u64>() {
                            if v <= 120 && v != self.settings.settle_secs {
                                self.settings.settle_secs = v;
                                intervals_changed = true;
                            }
                        }
                    }
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(ui::mono(
                            "un fichier n'est trié qu'après être resté inchangé pendant ce délai (0 à 120 s, 0 = immédiat).",
                            10.0,
                            ui::MUTED,
                        ))
                        .wrap(),
                    );
                });
            });
            self.watch_interval_text = watch_text;
            self.settle_text = settle_text;
            let w_valid = self
                .watch_interval_text
                .trim()
                .parse::<u64>()
                .map(|v| (1..=3600).contains(&v))
                .unwrap_or(false);
            let s_valid = self
                .settle_text
                .trim()
                .parse::<u64>()
                .map(|v| v <= 120)
                .unwrap_or(false);
            if !w_valid || !s_valid {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(ui::mono(
                        "[attention] intervalles invalides : valeurs précédentes conservées (intervalle 1–3600 s, stabilité 0–120 s)",
                        10.5,
                        ui::TEXT_SOFT,
                    ))
                    .wrap(),
                );
            }
            ui.add_space(4.0);
            let consequence = format!(
                "conséquence : vérification toutes les {} s · fichier trié après {} s sans modification — utilisés quand la surveillance continue est active.",
                self.settings.watch_interval_secs, self.settings.settle_secs
            );
            ui.add(
                egui::Label::new(ui::mono(consequence, 10.0, ui::MUTED)).wrap(),
            );
        });
        if intervals_changed {
            self.on_settings_edited(old);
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
                    let bin = format!("ColdSort est lancé depuis : {}", path.display());
                    ui::label(ui, truncate_chars(&bin, 48), 10.0, ui::MUTED).on_hover_ui(|ui| {
                        ui.label(ui::mono(path.display().to_string(), 10.5, ui::TEXT_SOFT));
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if !self.demo
                        && ui::button_small(ui, "mettre à jour le chemin", BtnKind::Ghost).clicked()
                    {
                        autostart_update = true;
                    }
                    ui::label(ui, "si ColdSort a été déplacé ou remplacé", 10.0, ui::MUTED);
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
                    ui::MUTED,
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
                Ok(()) => self.toast("chemin de ColdSort mis à jour", ToastKind::Success),
                Err(e) => self.toast(format!("mise à jour impossible : {e}"), ToastKind::Error),
            }
        }
        ui.add_space(12.0);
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
}
