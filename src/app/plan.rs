use super::widgets::*;
use super::*;
use crate::engine::{FrozenPlan, LeftCategory, PlannedMove};

struct PlanCounts {
    moves: usize,
    duplicates: usize,
    skipped: usize,
    errors: usize,
    a_verifier: usize,
}

impl ColdSortApp {
    fn plan_counts(&self, plan: &FrozenPlan) -> PlanCounts {
        let mut counts = PlanCounts {
            moves: plan.moves.len(),
            duplicates: 0,
            skipped: 0,
            errors: 0,
            a_verifier: 0,
        };
        for left in &plan.left_in_place {
            match left.category {
                LeftCategory::Duplicate => counts.duplicates += 1,
                LeftCategory::Skipped => counts.skipped += 1,
                LeftCategory::Error => counts.errors += 1,
            }
        }
        counts.a_verifier = plan
            .moves
            .iter()
            .filter(|m| !self.move_is_prudent(m))
            .count();
        counts
    }

    // ------------------------------------------------------------------ écran plan

    pub(super) fn render_plan_fixed(&mut self, ui: &mut Ui) {
        let Some(plan) = self.frozen_plan.clone() else {
            return;
        };
        let w = ui.available_width();
        let cw = (w - PAGE_MARGIN * 2.0).min(MAX_CONTENT_W);
        let left = ((w - cw) * 0.5).max(24.0);
        let h = ui.available_height();
        ui.horizontal(|ui| {
            ui.add_space(left);
            ui.allocate_ui_with_layout(vec2(cw, h), Layout::top_down(Align::Min), |ui| {
                ui.add_space(14.0);
                self.render_plan_header(ui, &plan, cw);
                ui.add_space(8.0);
                let avail_h = ui.available_height();
                let footer_h = 146.0;
                let scroll_h = (avail_h - footer_h).max(140.0);
                ScrollArea::vertical()
                    .id_salt("plan_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(cw);
                        self.render_plan_body(ui, &plan);
                    });
                ui.add_space(6.0);
                ui::hsep(ui, cw);
                ui.add_space(6.0);
                self.render_plan_footer(ui, &plan);
            });
        });
    }

    fn render_plan_header(&mut self, ui: &mut Ui, plan: &FrozenPlan, cw: f32) {
        let counts = self.plan_counts(plan);
        let stale = self.plan_is_stale();
        let busy = self.active_job.is_some() || self.plan_in_progress;
        let mut close = false;
        let mut select_all = false;
        let mut select_none = false;
        let mut analyze = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, "plan de tri", 26.0, ui::TEXT);
                ui.add_space(1.0);
                let sub = format!(
                    "préparé le {} · dossier surveillé : {} · rien n'est déplacé sans votre validation",
                    plan.created_at,
                    plan.watched_folder.display()
                );
                ui::label(ui, truncate_chars(&sub, 130), 11.5, ui::MUTED);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::button_small(ui, "fermer", BtnKind::Ghost).clicked() {
                    close = true;
                }
                ui.add_space(6.0);
                if ui
                    .add_enabled_ui(!busy, |ui| {
                        ui::button_small(ui, "ne rien cocher", BtnKind::Ghost)
                    })
                    .inner
                    .clicked()
                {
                    select_none = true;
                }
                ui.add_space(6.0);
                if ui
                    .add_enabled_ui(!busy && !stale, |ui| {
                        ui::button_small(ui, "tout cocher", BtnKind::Ghost)
                    })
                    .inner
                    .clicked()
                {
                    select_all = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui::label(ui, &format!("{} à déplacer", counts.moves), 13.0, ui::TEXT);
            ui::label(ui, "·", 13.0, ui::MUTED_2);
            ui::label(
                ui,
                &format!(
                    "{} doublon{}",
                    counts.duplicates,
                    accord_s(counts.duplicates)
                ),
                12.0,
                ui::TEXT_SOFT,
            );
            ui::label(ui, "·", 13.0, ui::MUTED_2);
            ui::label(
                ui,
                &format!("{} ignoré{}", counts.skipped, accord_s(counts.skipped)),
                12.0,
                ui::TEXT_SOFT,
            );
            ui::label(ui, "·", 13.0, ui::MUTED_2);
            ui::label(
                ui,
                &format!("{} erreur{}", counts.errors, accord_s(counts.errors)),
                12.0,
                ui::TEXT_SOFT,
            );
            if counts.a_verifier > 0 {
                ui::label(ui, "·", 13.0, ui::MUTED_2);
                ui::dot(ui, ui::SIGNAL, 7.0);
                ui::label(
                    ui,
                    &format!("{} à vérifier", counts.a_verifier),
                    12.0,
                    ui::TEXT_SOFT,
                );
            }
        });
        if counts.a_verifier > 0 {
            ui.add_space(2.0);
            ui::label(
                ui,
                "les lignes « à vérifier » et les replis (Divers / non trié) sont décochés par prudence : relisez-les avant de les cocher",
                10.5,
                ui::MUTED,
            );
        }
        if stale {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui::label(
                    ui,
                    "[attention] les règles ont changé — ré-analyser",
                    11.5,
                    ui::TEXT,
                );
                ui.add_space(6.0);
                if ui
                    .add_enabled_ui(!busy, |ui| {
                        ui::button_small(ui, "relancer l'analyse", BtnKind::Secondary)
                    })
                    .inner
                    .clicked()
                {
                    analyze = true;
                }
            });
        }
        ui.add_space(4.0);
        ui::hsep(ui, cw);

        if close {
            self.set_screen(Screen::Trier);
        }
        if select_all {
            self.plan_selected = plan.moves.iter().map(|m| m.source.clone()).collect();
        }
        if select_none {
            self.plan_selected.clear();
        }
        if analyze {
            self.open_plan_on_ready = true;
            self.start_job(JobMode::Simulate);
        }
    }

    fn render_plan_body(&mut self, ui: &mut Ui, plan: &FrozenPlan) {
        let busy = self.active_job.is_some() || self.plan_in_progress;
        let stale = self.plan_is_stale();
        let editable = !busy && !stale;
        let selected_snapshot = self.plan_selected.clone();
        let expanded_snapshot = self.plan_expanded.clone();
        let mut toggle: Option<PathBuf> = None;
        let mut group_action: Option<(Vec<PathBuf>, bool)> = None;
        let mut toggle_preuves: Option<PathBuf> = None;

        // --- À déplacer, groupés par destination ---
        let mut groups: Vec<(String, Vec<&PlannedMove>)> = Vec::new();
        for mv in &plan.moves {
            let key = mv
                .destination
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            if let Some(group) = groups.iter_mut().find(|(k, _)| *k == key) {
                group.1.push(mv);
            } else {
                groups.push((key, vec![mv]));
            }
        }
        groups.sort_by(|a, b| a.0.cmp(&b.0));

        ui::section_title(ui, "à déplacer");
        ui.add_space(4.0);
        if groups.is_empty() {
            ui::label(
                ui,
                "aucun fichier à déplacer dans ce plan",
                12.0,
                ui::TEXT_SOFT,
            );
            ui.add_space(8.0);
        }
        for (dest, moves) in &groups {
            let total = moves.len();
            let sel = moves
                .iter()
                .filter(|m| selected_snapshot.contains(&m.source))
                .count();
            let state = if sel == 0 {
                CheckState::Unchecked
            } else if sel == total {
                CheckState::Checked
            } else {
                CheckState::Partial
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui::check_box(ui, state, editable) {
                    let sources: Vec<PathBuf> = moves.iter().map(|m| m.source.clone()).collect();
                    group_action = Some((sources, sel != total));
                }
                ui::label(
                    ui,
                    truncate_chars(&tail_components(dest, 3), 64),
                    12.0,
                    ui::TEXT,
                );
                ui::label(
                    ui,
                    &format!(
                        "· {} fichier{} · {} coché{}",
                        total,
                        accord_s(total),
                        sel,
                        accord_s(sel)
                    ),
                    10.5,
                    ui::MUTED,
                );
            });
            ui.add_space(2.0);
            for mv in moves {
                let is_selected = selected_snapshot.contains(&mv.source);
                let expanded = expanded_snapshot.contains(&mv.source);
                let name = mv
                    .source
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let dest_name = mv
                    .destination
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let dest_dir = mv
                    .destination
                    .parent()
                    .map(|p| tail_components(&p.display().to_string(), 2))
                    .unwrap_or_default();
                let prudent = self.move_is_prudent(mv);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let state = if is_selected {
                        CheckState::Checked
                    } else {
                        CheckState::Unchecked
                    };
                    if ui::check_box(ui, state, editable) {
                        toggle = Some(mv.source.clone());
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add(egui::Label::new(ui::mono(
                                truncate_chars(&name, 44),
                                12.0,
                                ui::TEXT,
                            )))
                            .on_hover_text(mv.source.display().to_string());
                            ui::label(
                                ui,
                                &format!(
                                    "→ {}/{}",
                                    truncate_chars(&dest_dir, 4),
                                    truncate_chars(&dest_name, 34)
                                ),
                                11.0,
                                ui::TEXT_SOFT,
                            )
                            .on_hover_text(format!(
                                "{} → {}",
                                mv.source.display(),
                                mv.destination.display()
                            ));
                            ui::label(ui, format_bytes_fr(mv.size_bytes as f64), 10.0, ui::MUTED);
                            method_chip(ui, mv.method);
                            if !prudent {
                                ui::dot(ui, ui::SIGNAL, 6.0);
                                ui::label(ui, "à vérifier", 10.0, ui::TEXT_SOFT);
                            }
                        });
                        ui.add(
                            egui::Label::new(ui::mono(&mv.raison_fr, 11.0, ui::TEXT_SOFT)).wrap(),
                        );
                        if !mv.preuves.is_empty() {
                            let detail_label = if expanded {
                                "▾ replier"
                            } else {
                                "▸ preuves"
                            };
                            let resp = ui.add(
                                egui::Label::new(ui::mono(detail_label, 9.5, ui::MUTED))
                                    .sense(Sense::click()),
                            );
                            if resp.clicked() {
                                toggle_preuves = Some(mv.source.clone());
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if expanded {
                                for preuve in &mv.preuves {
                                    ui.add(egui::Label::new(ui::mono(
                                        format!("· {preuve}"),
                                        10.0,
                                        ui::MUTED,
                                    )));
                                }
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui::hsep(ui, ui.available_width());
                ui.add_space(6.0);
            }
            ui.add_space(4.0);
        }

        // --- Sections non cochables, toujours visibles ---
        let left_section = |ui: &mut Ui, title: &str, category: LeftCategory| {
            let items: Vec<(String, String)> = plan
                .left_in_place
                .iter()
                .filter(|l| l.category == category)
                .map(|l| {
                    let name = l
                        .source
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| l.source.display().to_string());
                    (name, l.raison_fr.clone())
                })
                .collect();
            if items.is_empty() {
                return;
            }
            ui.add_space(6.0);
            ui::section_title(ui, title);
            ui.add_space(4.0);
            for (name, reason) in items {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::check_box(ui, CheckState::Unchecked, false);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui::label(ui, truncate_chars(&name, 56), 11.5, ui::TEXT_SOFT);
                        ui.add(egui::Label::new(ui::mono(
                            truncate_chars(&reason, 140),
                            10.5,
                            ui::MUTED,
                        )))
                        .on_hover_text(reason);
                    });
                });
                ui.add_space(4.0);
            }
        };
        left_section(
            ui,
            "doublons — laissés en place, jamais déplacés",
            LeftCategory::Duplicate,
        );
        left_section(ui, "ignorés — laissés en place", LeftCategory::Skipped);
        left_section(ui, "erreurs — laissés en place", LeftCategory::Error);

        if let Some(source) = toggle {
            if !self.plan_selected.remove(&source) {
                self.plan_selected.insert(source);
            }
        }
        if let Some((sources, select)) = group_action {
            for source in sources {
                if select {
                    self.plan_selected.insert(source);
                } else {
                    self.plan_selected.remove(&source);
                }
            }
        }
        if let Some(source) = toggle_preuves {
            if !self.plan_expanded.remove(&source) {
                self.plan_expanded.insert(source);
            }
        }
    }

    fn render_plan_footer(&mut self, ui: &mut Ui, plan: &FrozenPlan) {
        let stale = self.plan_is_stale();
        let busy = self.active_job.is_some() || self.plan_in_progress;
        let selected_count = plan
            .moves
            .iter()
            .filter(|m| self.plan_selected.contains(&m.source))
            .count();
        let mut stop_clicked = false;
        let mut execute_real = false;
        let mut execute_sim = false;

        if self.plan_in_progress {
            let job_info = self
                .active_job
                .as_ref()
                .map(|j| (j.done, j.total, j.current.clone()));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui::label(ui, "exécution du plan en cours", 13.0, ui::TEXT);
                    let detail = match &job_info {
                        Some((done, total, current)) => {
                            format!("{} / {} · {}", done, total, truncate_chars(current, 60))
                        }
                        None => "préparation…".to_string(),
                    };
                    ui::label(ui, truncate_chars(&detail, 110), 10.5, ui::MUTED);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button(ui, "arrêter", BtnKind::Danger, 32.0).clicked() {
                        stop_clicked = true;
                    }
                });
            });
            ui.add_space(6.0);
            let frac = match job_info {
                Some((done, total, _)) if total > 0 => done as f32 / total as f32,
                _ => 0.0,
            };
            progress_bar(ui, frac, 5.0, ui::BORDER_SOFT, ui::SIGNAL);
            ui.add_space(4.0);
            ui::label(
                ui,
                "l'arrêt prend effet entre deux fichiers · les fichiers restants ne sont ni déplacés ni journalisés",
                10.5,
                ui::MUTED,
            );
        } else {
            let durable_sim = self.settings.simulation_default;
            let mut real = self.plan_run_real.unwrap_or(!durable_sim);
            let before = real;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.radio_value(
                    &mut real,
                    false,
                    ui::mono("simulation · aucun déplacement", 11.0, ui::TEXT_SOFT),
                );
                ui.radio_value(
                    &mut real,
                    true,
                    ui::mono("réel · ce tri seulement", 11.0, ui::TEXT_SOFT),
                );
            });
            if real != before {
                self.plan_run_real = Some(real);
            }
            let real = self.plan_run_real.unwrap_or(!durable_sim);
            let consequence = if real {
                format!(
                    "conséquence : {} fichier{} coché{} déplacé{} vers les destinations gelées ci-dessus · aucun écrasement · annulable depuis le bloc résultat · le réglage durable « simulation par défaut » n'est pas modifié",
                    selected_count,
                    accord_s(selected_count),
                    accord_s(selected_count),
                    accord_s(selected_count)
                )
            } else {
                format!(
                    "conséquence : l'analyse est rejouée à blanc · aucun fichier n'est déplacé · réglage durable « simulation par défaut » : {}",
                    if durable_sim { "activé" } else { "désactivé" }
                )
            };
            ui.add(
                egui::Label::new(ui::mono(
                    &consequence,
                    10.5,
                    if real { ui::TEXT_SOFT } else { ui::MUTED },
                ))
                .wrap(),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let can_run = !stale && !busy;
                if real {
                    let label = format!(
                        "déplacer {} fichier{}",
                        selected_count,
                        accord_s(selected_count)
                    );
                    if ui
                        .add_enabled_ui(can_run && selected_count > 0, |ui| {
                            ui::button(ui, &label, BtnKind::Primary, 34.0)
                        })
                        .inner
                        .clicked()
                    {
                        execute_real = true;
                    }
                    ui.add_space(8.0);
                    let hint = if stale {
                        "règle modifiée : ré-analyser d'abord"
                    } else if selected_count == 0 {
                        "aucun fichier coché"
                    } else {
                        "revue du plan = confirmation · aucune modale en plus"
                    };
                    ui::label(ui, hint, 10.5, ui::MUTED);
                } else {
                    if ui
                        .add_enabled_ui(can_run, |ui| {
                            ui::button(ui, "relancer l'analyse", BtnKind::Primary, 34.0)
                        })
                        .inner
                        .clicked()
                    {
                        execute_sim = true;
                    }
                    ui.add_space(8.0);
                    ui::label(
                        ui,
                        "le plan actuel reste affiché jusqu'à la nouvelle analyse",
                        10.5,
                        ui::MUTED,
                    );
                }
            });
        }

        if stop_clicked {
            if let Some(stop) = &self.exec_plan_stop {
                stop.store(true, Ordering::Relaxed);
                self.toast(
                    "arrêt demandé — les fichiers restants ne seront pas traités",
                    ToastKind::Info,
                );
            }
        }
        if execute_real {
            let paths: Vec<PathBuf> = plan
                .moves
                .iter()
                .filter(|m| self.plan_selected.contains(&m.source))
                .map(|m| m.source.clone())
                .collect();
            self.start_plan(paths);
        }
        if execute_sim {
            self.open_plan_on_ready = true;
            self.start_job(JobMode::Simulate);
        }
    }
}

fn accord_s(n: usize) -> &'static str {
    if n < 2 {
        ""
    } else {
        "s"
    }
}
