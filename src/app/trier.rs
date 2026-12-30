use super::widgets::*;
use super::*;

impl ColdSortApp {
    // ------------------------------------------------------------------ header / footer

    pub(super) fn render_header(&mut self, ui: &mut Ui) {
        let current = self.screen;
        let mut go: Option<Screen> = None;
        let resp = ui.allocate_ui_with_layout(
            vec2(ui.available_width(), HEADER_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.add_space(PAGE_MARGIN);
                ui::draw_logo(ui, 17.0);
                ui.add_space(2.0);
                ui::label(ui, "coldsort", 19.0, ui::TEXT);
                ui.add_space(4.0);
                ui::label(
                    ui,
                    self.tr(
                        "/ tri local des téléchargements",
                        "/ local downloads sorting",
                    ),
                    11.0,
                    ui::MUTED,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(PAGE_MARGIN);
                    if ui::nav_tab(
                        ui,
                        self.tr("réglages", "settings"),
                        current == Screen::Reglages,
                        true,
                    )
                    .clicked()
                    {
                        go = Some(Screen::Reglages);
                    }
                    if ui::nav_tab(
                        ui,
                        self.tr("journal", "history"),
                        current == Screen::Journal,
                        true,
                    )
                    .clicked()
                    {
                        go = Some(Screen::Journal);
                    }
                    if ui::nav_tab(
                        ui,
                        self.tr("règles", "rules"),
                        current == Screen::Regles,
                        true,
                    )
                    .clicked()
                    {
                        go = Some(Screen::Regles);
                    }
                    let has_plan = self.frozen_plan.is_some();
                    let plan_tab = ui::nav_tab(ui, "plan", current == Screen::Plan, has_plan);
                    if has_plan && plan_tab.clicked() {
                        go = Some(Screen::Plan);
                    }
                    plan_tab.on_hover_text(if has_plan {
                        self.tr(
                            "revoir le plan de tri préparé par la dernière analyse",
                            "review the sorting plan prepared by the last analysis",
                        )
                    } else {
                        self.tr(
                            "lancez une analyse pour préparer un plan",
                            "run an analysis to prepare a plan",
                        )
                    });
                    if ui::nav_tab(ui, self.tr("trier", "sort"), current == Screen::Trier, true)
                        .clicked()
                    {
                        go = Some(Screen::Trier);
                    }
                });
            },
        );
        let r = resp.response.rect;
        ui.painter().line_segment(
            [
                pos2(r.left(), r.bottom() - 0.5),
                pos2(r.right(), r.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, ui::BORDER),
        );
        if let Some(s) = go {
            self.set_screen(s);
        }
    }

    pub(super) fn render_footer(&mut self, ui: &mut Ui) {
        let resp = ui.allocate_ui_with_layout(
            vec2(ui.available_width(), FOOTER_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.add_space(PAGE_MARGIN);
                ui::label(
                    ui,
                    self.tr(
                        "local · 100 % rust · aucune donnée envoyée sur internet",
                        "local · 100% Rust · no data sent over the internet",
                    ),
                    10.5,
                    ui::MUTED_2,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(PAGE_MARGIN);
                    ui::label(
                        ui,
                        concat!("coldsort v", env!("CARGO_PKG_VERSION")),
                        10.5,
                        ui::MUTED_2,
                    );
                });
            },
        );
        let r = resp.response.rect;
        ui.painter().line_segment(
            [
                pos2(r.left(), r.top() + 0.5),
                pos2(r.right(), r.top() + 0.5),
            ],
            Stroke::new(1.0_f32, ui::BORDER),
        );
    }

    pub(super) fn render_page_scroll(
        &mut self,
        ui: &mut Ui,
        screen: Screen,
        add: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let idx = screen.index();
        ScrollArea::vertical()
            .id_salt(("coldsort-page", idx))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width();
                let cw = (w - PAGE_MARGIN * 2.0).min(MAX_CONTENT_W);
                let left = ((w - cw) * 0.5).max(24.0);
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(left);
                    ui.vertical(|ui| {
                        ui.set_width(cw);
                        add(self, ui);
                    });
                });
                ui.add_space(24.0);
            });
    }

    // ------------------------------------------------------------------ dashboard

    pub(super) fn render_trier_content(&mut self, ui: &mut Ui) {
        let mut action: Option<DashAction> = None;
        let busy = self.active_job.is_some() || self.plan_in_progress;
        let has_plan = self.frozen_plan.is_some();
        let selected_n = self.plan_selected_count();
        let mut counter_analyze = false;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, self.tr("trier", "sort"), 26.0, ui::TEXT);
                ui.add_space(1.0);
                let sub = match self.lang() {
                    crate::i18n::Lang::Fr => format!(
                        "vue d'ensemble du tri · dossier surveillé : {}",
                        self.settings.watched_folder.display()
                    ),
                    crate::i18n::Lang::En => format!(
                        "sorting overview · watched folder: {}",
                        self.settings.watched_folder.display()
                    ),
                };
                ui::label(ui, truncate_chars(&sub, 100), 11.5, ui::MUTED);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Un seul bouton primaire visible, compté quand un plan existe.
                ui.add_enabled_ui(!busy, |ui| {
                    if has_plan {
                        let label = match self.lang() {
                            crate::i18n::Lang::Fr => format!("revoir le plan ({})", selected_n),
                            crate::i18n::Lang::En => format!("review plan ({})", selected_n),
                        };
                        if ui::button(ui, &label, BtnKind::Primary, 36.0).clicked() {
                            action = Some(DashAction::OpenPlan);
                        }
                        ui.add_space(8.0);
                        if ui::button(
                            ui,
                            self.tr("ré-analyser", "re-analyze"),
                            BtnKind::Secondary,
                            36.0,
                        )
                        .clicked()
                        {
                            action = Some(DashAction::Analyze);
                        }
                    } else if ui::button(
                        ui,
                        self.tr("Analyser maintenant", "Analyze now"),
                        BtnKind::Primary,
                        36.0,
                    )
                    .clicked()
                    {
                        action = Some(DashAction::Analyze);
                    }
                });
            });
        });
        ui.add_space(14.0);

        // --- Bandeau d'état + conséquences permanentes des toggles ---
        let status = self.current_status();
        let paused = self.paused;
        let continuous = self.settings.continuous_watch;
        let sim_default = self.settings.simulation_default;
        let plan_hold = self.plan_hold;
        let active_mode = self.active_job.as_ref().map(|j| j.mode);
        let lang = self.lang();
        let desc = match (status, lang) {
            (RuntimeStatus::Active, crate::i18n::Lang::Fr) => {
                if active_mode == Some(JobMode::Sort) {
                    "tri réel en cours · les fichiers sont déplacés sans écrasement".to_string()
                } else {
                    format!(
                        "surveillance active · nouveaux fichiers stables triés automatiquement (toutes les {} s)",
                        self.settings.watch_interval_secs
                    )
                }
            }
            (RuntimeStatus::Active, crate::i18n::Lang::En) => {
                if active_mode == Some(JobMode::Sort) {
                    "real sorting in progress · files are moved without overwriting".to_string()
                } else {
                    format!(
                        "watching active · new stable files are sorted automatically (every {} s)",
                        self.settings.watch_interval_secs
                    )
                }
            }
            (RuntimeStatus::Simulation, crate::i18n::Lang::Fr) => {
                if active_mode == Some(JobMode::Simulate) {
                    "analyse en cours · aucune modification sur le disque".to_string()
                } else {
                    "mode simulation · aucun fichier n'est déplacé, chaque décision est journalisée à blanc".to_string()
                }
            }
            (RuntimeStatus::Simulation, crate::i18n::Lang::En) => {
                if active_mode == Some(JobMode::Simulate) {
                    "analysis in progress · no changes to disk".to_string()
                } else {
                    "simulation mode · no file is moved, every decision is only logged".to_string()
                }
            }
            (RuntimeStatus::Paused, crate::i18n::Lang::Fr) => {
                if !continuous {
                    "tri à la demande · lancez une analyse pour préparer un plan".to_string()
                } else {
                    "surveillance en pause · les nouveaux fichiers attendent leur tour".to_string()
                }
            }
            (RuntimeStatus::Paused, crate::i18n::Lang::En) => {
                if !continuous {
                    "on-demand sorting · run an analysis to prepare a plan".to_string()
                } else {
                    "watching paused · new files are waiting their turn".to_string()
                }
            }
        };
        let mut sim_local = sim_default;
        let mut auto_local = continuous;
        let mut sim_changed = false;
        let mut auto_changed = false;
        let mut pause_clicked = false;
        let job_info = self
            .active_job
            .as_ref()
            .map(|j| (j.mode, j.done, j.total, j.current.clone()));

        ui::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let narrow = ui.available_width() < 1240.0;
            if narrow {
                // À 1120 px de large, les interrupteurs passent sous le titre
                // pour ne jamais chevaucher le sous-titre.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui::label(ui, format!("[{}]", status.label_lang(lang)), 18.0, ui::TEXT);
                    ui.label(ui::mono(truncate_chars(&desc, 110), 11.0, ui::MUTED));
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    auto_changed = ui::toggle_switch(ui, &mut auto_local, true);
                    ui::label(ui, self.tr("surveillance auto", "auto watch"), 11.0, ui::TEXT_SOFT);
                    ui.add_space(12.0);
                    sim_changed = ui::toggle_switch(ui, &mut sim_local, true);
                    ui::label(ui, self.tr("simulation", "simulation"), 11.0, ui::TEXT_SOFT);
                    ui.add_space(12.0);
                    let pause_label = if paused {
                        self.tr("reprendre", "resume")
                    } else {
                        self.tr("mettre en pause", "pause")
                    };
                    ui.add_enabled_ui(continuous, |ui| {
                        if ui::button(ui, pause_label, BtnKind::Ghost, 30.0).clicked() {
                            pause_clicked = true;
                        }
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui::label(ui, format!("[{}]", status.label_lang(lang)), 18.0, ui::TEXT);
                        ui::label(ui, truncate_chars(&desc, 86), 11.0, ui::MUTED);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pause_label = if paused {
                            self.tr("reprendre", "resume")
                        } else {
                            self.tr("mettre en pause", "pause")
                        };
                        ui.add_enabled_ui(continuous, |ui| {
                            if ui::button(ui, pause_label, BtnKind::Ghost, 30.0).clicked() {
                                pause_clicked = true;
                            }
                        });
                        ui.add_space(8.0);
                        sim_changed = ui::toggle_switch(ui, &mut sim_local, true);
                        ui::label(ui, self.tr("simulation", "simulation"), 11.0, ui::TEXT_SOFT);
                        ui.add_space(12.0);
                        auto_changed = ui::toggle_switch(ui, &mut auto_local, true);
                        ui::label(ui, self.tr("surveillance auto", "auto watch"), 11.0, ui::TEXT_SOFT);
                    });
                });
            }
            ui.add_space(8.0);
            ui::hsep(ui, ui.available_width());
            ui.add_space(6.0);
            ui::label(
                ui,
                if sim_default {
                    self.tr(
                        "simulation durable activée : la surveillance et le tri automatique ne déplacent rien ; le plan peut toujours être exécuté en réel ponctuellement.",
                        "durable simulation on: watching and automatic sorting move nothing; the plan can still be run for real once.",
                    )
                } else {
                    self.tr(
                        "réel durable : la surveillance et le tri déplacent réellement les fichiers",
                        "durable real mode: watching and sorting really move files",
                    )
                },
                10.5,
                ui::TEXT_SOFT,
            );
            ui::label(
                ui,
                if continuous {
                    if sim_default {
                        self.tr(
                            "surveillance auto activée : les nouveaux fichiers stables sont analysés à blanc (aucun déplacement)",
                            "auto watch on: new stable files are analyzed in simulation (nothing moved)",
                        )
                    } else {
                        self.tr(
                            "surveillance auto activée : les nouveaux fichiers stables sont triés automatiquement",
                            "auto watch on: new stable files are sorted automatically",
                        )
                    }
                } else {
                    self.tr(
                        "surveillance auto désactivée : tri à la demande uniquement",
                        "auto watch off: on-demand sorting only",
                    )
                },
                10.5,
                if continuous {
                    ui::TEXT_SOFT
                } else {
                    ui::MUTED
                },
            );
            if plan_hold {
                ui::label(
                    ui,
                    self.tr(
                        "surveillance suspendue pendant la revue du plan — reprise à la fermeture ou à la fin de l'exécution",
                        "watching suspended while you review the plan: resumes on close or when execution ends",
                    ),
                    10.5,
                    ui::TEXT_SOFT,
                );
            }
            if let Some((mode, done, total, current)) = &job_info {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui::label(ui, self.tr("opération en cours", "operation in progress"), 10.5, ui::MUTED);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui::label(
                            ui,
                            format!("{} · {}/{} · {}", mode.label(lang), done, total, truncate_chars(current, 42)),
                            10.5,
                            ui::TEXT_SOFT,
                        );
                    });
                });
                ui.add_space(4.0);
                let frac = if *total == 0 {
                    0.0
                } else {
                    (*done as f32 / *total as f32).clamp(0.0, 1.0)
                };
                progress_bar(ui, frac, 5.0, ui::BORDER_SOFT, ui::SIGNAL);
            }
        });

        if pause_clicked {
            self.paused = !self.paused;
            self.paused_flag
                .store(self.paused || self.plan_hold, Ordering::Relaxed);
            if self.paused {
                self.toast(
                    self.tr("surveillance en pause", "watching paused"),
                    ToastKind::Info,
                );
            } else {
                self.toast(
                    self.tr("surveillance reprise", "watching resumed"),
                    ToastKind::Info,
                );
            }
        }
        if auto_changed {
            self.settings.continuous_watch = auto_local;
            if auto_local {
                self.paused = false;
                self.toast(
                    self.tr("surveillance auto activée", "auto watch on"),
                    ToastKind::Info,
                );
            } else {
                self.toast(
                    self.tr(
                        "surveillance auto désactivée · tri à la demande",
                        "auto watch off · on-demand sorting",
                    ),
                    ToastKind::Info,
                );
            }
            self.mark_dirty();
            self.sync_runtime();
        }
        if sim_changed {
            self.settings.simulation_default = sim_local;
            self.simulation_flag.store(sim_local, Ordering::Relaxed);
            if sim_local {
                self.toast(
                    self.tr(
                        "simulation activée · aucun fichier ne sera déplacé",
                        "simulation on · no file will be moved",
                    ),
                    ToastKind::Info,
                );
            } else if self.settings.continuous_watch {
                self.toast(
                    self.tr(
                        "simulation désactivée · la surveillance auto trie désormais réellement",
                        "simulation off · auto watch now sorts for real",
                    ),
                    ToastKind::Warn,
                );
            } else {
                self.toast(
                    self.tr(
                        "simulation désactivée · « revoir le plan » déplacera réellement la sélection",
                        "simulation off · \"review plan\" will really move the selection",
                    ),
                    ToastKind::Warn,
                );
            }
            self.mark_dirty();
            self.sync_runtime();
        }

        if counter_analyze {
            action = Some(DashAction::Analyze);
        }
        if let Some(act) = action {
            match act {
                DashAction::Analyze => {
                    self.open_plan_on_ready = true;
                    self.start_job(JobMode::Simulate);
                }
                DashAction::OpenPlan => self.set_screen(Screen::Plan),
            }
        }

        ui.add_space(12.0);

        // --- Compteurs hiérarchisés ---
        let stats = self.stats;
        let cards: [(&str, String, &str); 5] = [
            (
                self.tr("fichiers analysés", "files analyzed"),
                self.fmt_count(stats.analyzed as f64),
                self.tr("décisions journalisées", "logged decisions"),
            ),
            (
                self.tr("déplacés", "moved"),
                self.fmt_count(stats.moved as f64),
                self.tr("fichiers réellement triés", "files really sorted"),
            ),
            (
                self.tr("en attente", "pending"),
                self.fmt_count(stats.pending as f64),
                self.tr("dans le dossier surveillé", "in the watched folder"),
            ),
            (
                self.tr("erreurs", "errors"),
                self.fmt_count(stats.errors as f64),
                self.tr("à vérifier dans le journal", "to check in History"),
            ),
            (
                self.tr("espace dégagé", "space freed"),
                self.fmt_bytes(stats.freed_bytes as f64),
                self.tr("du dossier surveillé", "from the watched folder"),
            ),
        ];
        let gap = 18.0;
        let card_w = (ui.available_width() - gap * 4.0) / 5.0;
        let pending_n = stats.pending;
        let errors_n = stats.errors;
        ui::hsep(ui, ui.available_width());
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, (label, value, sub)) in cards.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(card_w);
                    ui::label(ui, *label, 10.5, ui::MUTED);
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui::label(ui, value.clone(), 26.0, ui::TEXT);
                        if i == 3 && errors_n > 0 {
                            ui::dot(ui, ui::SIGNAL, 8.0);
                        }
                    });
                    ui.add_space(2.0);
                    ui::label(ui, *sub, 10.0, ui::MUTED_2);
                    if i == 2 && pending_n > 0 && !busy {
                        if ui::button_small(
                            ui,
                            self.tr("préparer le plan →", "prepare plan →"),
                            BtnKind::Ghost,
                        )
                        .clicked()
                        {
                            counter_analyze = true;
                        }
                    }
                });
            }
        });
        ui.add_space(10.0);
        ui::hsep(ui, ui.available_width());

        // --- Bloc résultat du dernier tri + annulation directe ---
        if let Some(res) = self.last_result.clone() {
            let mut undo_batch = false;
            let mut dismiss = false;
            ui.add_space(10.0);
            ui::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui::label(
                            ui,
                            if res.stopped {
                                self.tr(
                                    "dernier tri · arrêté en cours de route",
                                    "last sort · stopped midway",
                                )
                            } else {
                                self.tr("dernier tri", "last sort")
                            },
                            13.0,
                            ui::TEXT,
                        );
                        let mut counts = match self.lang() {
                            crate::i18n::Lang::Fr => format!(
                                "{} déplacé(s) · {} ignoré(s) · {} erreur(s) · {} non traité(s)",
                                res.moved_ids.len(),
                                res.ignored.len(),
                                res.errors.len(),
                                res.not_processed.len()
                            ),
                            crate::i18n::Lang::En => format!(
                                "{} moved · {} ignored · {} error(s) · {} not processed",
                                res.moved_ids.len(),
                                res.ignored.len(),
                                res.errors.len(),
                                res.not_processed.len()
                            ),
                        };
                        if res.bytes_freed > 0 {
                            counts.push_str(&format!(
                                " · {} {}",
                                self.fmt_bytes(res.bytes_freed as f64),
                                self.tr("dégagé(s)", "freed")
                            ));
                        }
                        ui::label(ui, counts, 11.0, ui::TEXT_SOFT);
                        if let Some(fatal) = &res.fatal {
                            ui::label(ui, format!("[erreur] {fatal}"), 11.0, ui::ACCENT_BRIGHT);
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(!self.undo_running, |ui| {
                            if !res.moved_ids.is_empty() {
                                let label = match self.lang() {
                                    crate::i18n::Lang::Fr => {
                                        format!("annuler ce tri ({})", res.moved_ids.len())
                                    }
                                    crate::i18n::Lang::En => {
                                        format!("undo this sort ({})", res.moved_ids.len())
                                    }
                                };
                                if ui::button(ui, &label, BtnKind::Danger, 30.0).clicked() {
                                    undo_batch = true;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        if ui::button_small(ui, self.tr("masquer", "hide"), BtnKind::Ghost)
                            .clicked()
                        {
                            dismiss = true;
                        }
                    });
                });
                for (tag, list) in [
                    (self.tr("ignoré", "ignored"), &res.ignored),
                    (self.tr("erreur", "error"), &res.errors),
                ] {
                    for (name, reason) in list.iter().take(4) {
                        ui.add(
                            egui::Label::new(ui::mono(
                                format!(
                                    "[{tag}] « {} » : {}",
                                    truncate_chars(name, 32),
                                    truncate_chars(reason, 110)
                                ),
                                10.5,
                                ui::MUTED,
                            ))
                            .truncate(),
                        )
                        .on_hover_text(reason.clone());
                    }
                }
                if !res.not_processed.is_empty() {
                    let names: Vec<String> = res.not_processed.iter().take(6).cloned().collect();
                    ui::label(
                        ui,
                        truncate_chars(
                            &match self.lang() {
                                crate::i18n::Lang::Fr => {
                                    format!("non traités — arrêt demandé : {}", names.join(", "))
                                }
                                crate::i18n::Lang::En => {
                                    format!("not processed — stop requested: {}", names.join(", "))
                                }
                            },
                            130,
                        ),
                        10.5,
                        ui::MUTED,
                    );
                }
            });
            if dismiss {
                self.last_result = None;
            }
            if undo_batch {
                self.start_undo(res.moved_ids.clone());
            }
            ui.add_space(10.0);
        }

        if let Some(plan) = self.frozen_plan.clone() {
            if self.active_job.is_none() && !self.plan_in_progress {
                let selected = self.plan_selected_count();
                let stale = self.plan_is_stale();
                ui::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui::label(
                                ui,
                                if stale {
                                    self.tr(
                                        "plan de tri · les règles ont changé — ré-analyser",
                                        "sorting plan · rules changed, re-analyze",
                                    )
                                } else {
                                    self.tr("plan de tri prêt", "sorting plan ready")
                                },
                                13.0,
                                ui::TEXT,
                            );
                            ui::label(
                                ui,
                                match self.lang() {
                                    crate::i18n::Lang::Fr => format!(
                                        "{} fichier(s) à déplacer dans le plan · {} coché(s) · rien n'est déplacé sans votre validation",
                                        plan.moves.len(),
                                        selected
                                    ),
                                    crate::i18n::Lang::En => format!(
                                        "{} file(s) to move in the plan · {} selected · nothing moves without your approval",
                                        plan.moves.len(),
                                        selected
                                    ),
                                },
                                10.5,
                                ui::MUTED,
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui::button(
                                ui,
                                self.tr("ouvrir le plan", "open plan"),
                                BtnKind::Secondary,
                                30.0,
                            )
                            .clicked()
                            {
                                self.set_screen(Screen::Plan);
                            }
                        });
                    });
                });
                ui.add_space(10.0);
            }
        }

        ui.add_space(14.0);

        // --- Derniers fichiers + répartition / activité ---
        let avail = ui.available_width();
        let right_w = 356.0;
        let gap = 14.0;
        let left_w = avail - right_w - gap;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                self.render_recent_card(ui, left_w);
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                self.render_activity_card(ui, right_w);
            });
        });
    }

    pub(super) fn render_recent_card(&mut self, ui: &mut Ui, col_w: f32) {
        let inner_w = col_w - 32.0;
        let entries: Vec<HistoryEntry> = self.entries.iter().take(7).cloned().collect();
        let mut go_history = false;
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui::section_title(
                    ui,
                    self.tr("derniers fichiers traités", "latest processed files"),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button_small(ui, self.tr("tout voir →", "see all →"), BtnKind::Ghost)
                        .clicked()
                    {
                        go_history = true;
                    }
                });
            });
            ui.add_space(8.0);
            let dest_w = 186.0;
            let method_w = 66.0;
            let status_w = 92.0;
            let gap = 8.0;
            let file_w = (inner_w - dest_w - method_w - status_w - gap * 3.0).max(160.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                cell(ui, file_w, |ui| {
                    ui::label(ui, self.tr("fichier", "file"), 10.0, ui::MUTED_2);
                });
                cell(ui, dest_w, |ui| {
                    ui::label(ui, self.tr("destination", "destination"), 10.0, ui::MUTED_2);
                });
                cell(ui, method_w, |ui| {
                    ui::label(ui, self.tr("méthode", "method"), 10.0, ui::MUTED_2);
                });
                cell(ui, status_w, |ui| {
                    ui::label(ui, self.tr("statut", "status"), 10.0, ui::MUTED_2);
                });
            });
            ui.add_space(4.0);
            ui::hsep(ui, inner_w);
            if entries.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui::label(
                        ui,
                        self.tr(
                            "aucun fichier traité pour le moment",
                            "no file processed yet",
                        ),
                        12.0,
                        ui::TEXT_SOFT,
                    );
                    ui.add_space(4.0);
                    ui::label(
                        ui,
                        self.tr(
                            "lancez « Analyser maintenant » pour découvrir ce que ferait ColdSort",
                            "run \"Analyze now\" to see what ColdSort would do",
                        ),
                        10.5,
                        ui::MUTED,
                    );
                });
                ui.add_space(24.0);
            } else {
                for (i, e) in entries.iter().enumerate() {
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        cell(ui, file_w, |ui| {
                            let name = truncate_chars(&e.file_name, 34);
                            ui.add(egui::Label::new(ui::mono(name, 12.0, ui::TEXT)).truncate())
                                .on_hover_text(e.explanation.clone());
                        });
                        cell(ui, dest_w, |ui| {
                            let dest = if e.dest_dir.is_empty() {
                                "—".to_string()
                            } else {
                                truncate_chars(&tail_components(&e.dest_dir, 2), 25)
                            };
                            ui.add(
                                egui::Label::new(ui::mono(dest, 11.0, ui::TEXT_SOFT)).truncate(),
                            )
                            .on_hover_text(format!("{} → {}", e.dest_dir, e.dest_path));
                        });
                        cell(ui, method_w, |ui| {
                            method_chip(ui, e.method, self.lang());
                        });
                        cell(ui, status_w, |ui| {
                            let color = status_color(e.status);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui::dot(ui, color, 6.0);
                                ui::label(ui, e.status.label(self.lang()), 11.0, color);
                            });
                        });
                    });
                    if i + 1 < entries.len() {
                        ui.add_space(5.0);
                        ui::hsep(ui, inner_w);
                    }
                }
            }
        });
        if go_history {
            self.set_screen(Screen::Journal);
        }
    }

    pub(super) fn render_activity_card(&mut self, ui: &mut Ui, col_w: f32) {
        let inner_w = col_w - 32.0;
        // Répartition par dossier cible.
        let mut counts: Vec<(String, u64)> = self
            .settings
            .targets
            .iter()
            .map(|t| (t.name.clone(), 0u64))
            .collect();
        for e in &self.entries {
            if matches!(e.status, Status::Moved | Status::Simulated) {
                if let Some(pos) = self
                    .settings
                    .targets
                    .iter()
                    .position(|t| path_starts_with(&e.dest_dir, &t.path))
                {
                    counts[pos].1 += 1;
                }
            }
        }
        counts.retain(|(_, c)| *c > 0);
        counts.sort_by(|a, b| b.1.cmp(&a.1));
        counts.truncate(7);
        let max_count = counts.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);

        let job_info = self
            .active_job
            .as_ref()
            .map(|j| (j.mode, j.done, j.total, j.current.clone()));
        let continuous = self.settings.continuous_watch;
        let paused = self.paused;
        let sim = self.settings.simulation_default;
        let interval = self.settings.watch_interval_secs;

        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui::section_title(ui, self.tr("répartition", "breakdown"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui::label(
                        ui,
                        self.tr("par dossier cible", "by target folder"),
                        10.0,
                        ui::MUTED_2,
                    );
                });
            });
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            if counts.is_empty() {
                ui::label(
                    ui,
                    self.tr("aucune donnée pour le moment", "no data yet"),
                    11.0,
                    ui::MUTED,
                );
                ui.add_space(6.0);
            } else {
                for (name, count) in &counts {
                    ui.horizontal(|ui| {
                        ui::label(ui, truncate_chars(name, 22), 11.5, ui::TEXT_SOFT);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui::label(ui, self.fmt_int(*count), 11.5, ui::TEXT);
                        });
                    });
                    progress_bar(
                        ui,
                        *count as f32 / max_count as f32,
                        3.0,
                        ui::BORDER_SOFT,
                        ui::TEXT_SOFT,
                    );
                    ui.add_space(4.0);
                }
            }
            ui.add_space(6.0);
            ui::label(
                ui,
                self.tr("activité · 7 derniers jours", "activity · last 7 days"),
                10.5,
                ui::MUTED,
            );
            ui.add_space(4.0);
            let max = self
                .daily_counts
                .iter()
                .map(|(_, c)| *c)
                .max()
                .unwrap_or(0)
                .max(1);
            let slot = (inner_w - 12.0) / 7.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (date, count) in &self.daily_counts {
                    ui.vertical(|ui| {
                        ui.set_width(slot);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui::label(
                                    ui,
                                    self.fmt_int(*count),
                                    9.0,
                                    if *count > 0 {
                                        ui::TEXT_SOFT
                                    } else {
                                        ui::MUTED_2
                                    },
                                );
                            });
                        });
                        progress_bar(
                            ui,
                            *count as f32 / max as f32,
                            8.0,
                            ui::BORDER_SOFT,
                            if *count > 0 {
                                ui::TEXT_SOFT
                            } else {
                                ui::BORDER_SOFT
                            },
                        );
                        ui::label(ui, date.get(5..).unwrap_or(date), 8.5, ui::MUTED_2);
                    });
                }
            });
            ui.add_space(6.0);
            ui::hsep(ui, inner_w);
            ui.add_space(8.0);

            if let Some((mode, done, total, current)) = job_info {
                ui.horizontal(|ui| {
                    ui::label(
                        ui,
                        self.tr("activité en cours", "activity in progress"),
                        10.5,
                        ui::MUTED,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui::label(
                            ui,
                            mode.label(lang),
                            10.5,
                            if mode == JobMode::Sort {
                                ui::TEXT
                            } else {
                                ui::TEXT_SOFT
                            },
                        );
                    });
                });
                ui.add_space(6.0);
                let frac = if total == 0 {
                    0.0
                } else {
                    (done as f32 / total as f32).clamp(0.0, 1.0)
                };
                progress_bar(
                    ui,
                    frac,
                    5.0,
                    ui::BORDER_SOFT,
                    if mode == JobMode::Sort {
                        ui::TEXT
                    } else {
                        ui::TEXT_SOFT
                    },
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui::label(ui, truncate_chars(&current, 30), 10.5, ui::TEXT_SOFT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui::label(ui, format!("{done}/{total}"), 10.5, ui::MUTED);
                    });
                });
            } else {
                let surveillance = if !continuous {
                    self.tr("à la demande", "on demand").to_string()
                } else if paused {
                    self.tr("en pause", "paused").to_string()
                } else if sim {
                    match lang {
                        crate::i18n::Lang::Fr => format!("simulation · toutes les {interval} s"),
                        crate::i18n::Lang::En => format!("simulation · every {interval} s"),
                    }
                } else {
                    match lang {
                        crate::i18n::Lang::Fr => format!("active · toutes les {interval} s"),
                        crate::i18n::Lang::En => format!("active · every {interval} s"),
                    }
                };
                info_row(
                    ui,
                    self.tr("moteur", "engine"),
                    "rust · egui · local",
                    ui::TEXT_SOFT,
                );
                info_row(
                    ui,
                    self.tr("surveillance", "watching"),
                    &surveillance,
                    if continuous && !paused {
                        ui::TEXT
                    } else {
                        ui::TEXT_SOFT
                    },
                );
            }
        });
    }
}
