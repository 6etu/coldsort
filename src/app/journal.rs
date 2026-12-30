use super::widgets::*;
use super::*;

impl ColdSortApp {
    // ------------------------------------------------------------------ historique

    pub(super) fn render_history_fixed(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let cw = (w - PAGE_MARGIN * 2.0).min(MAX_CONTENT_W);
        let left = ((w - cw) * 0.5).max(24.0);
        let h = ui.available_height();
        ui.horizontal(|ui| {
            ui.add_space(left);
            ui.allocate_ui_with_layout(vec2(cw, h), Layout::top_down(Align::Min), |ui| {
                ui.add_space(18.0);
                self.render_history_content(ui);
            });
        });
    }

    pub(super) fn render_history_content(&mut self, ui: &mut Ui) {
        let mut export_clicked = false;
        let mut export_json_clicked = false;
        let mut batch_undo_clicked = false;
        let mut clear_selection_clicked = false;
        let mut clear_history_clicked = false;
        let total_count = self.entries.len();

        // Titre
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, "historique", 26.0, ui::TEXT);
                ui.add_space(1.0);
                ui::label(ui, "journal des décisions · double-clic pour ouvrir · chaque déplacement est réversible", 11.5, ui::MUTED);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let busy = self.active_job.is_some() || self.undo_running;
                        ui.add_enabled_ui(total_count > 0 && !busy, |ui| {
                            if ui::button(ui, "effacer l'historique", BtnKind::Danger, 34.0)
                                .on_hover_text("supprimer définitivement toutes les décisions")
                                .clicked()
                            {
                                clear_history_clicked = true;
                            }
                        });
                        ui.add_space(6.0);
                        if ui::button(ui, "json", BtnKind::Secondary, 34.0).clicked() {
                            export_json_clicked = true;
                        }
                        ui.add_space(6.0);
                        if ui::button(ui, "exporter csv", BtnKind::Secondary, 34.0).clicked() {
                            export_clicked = true;
                        }
                    });
        });
        ui.add_space(12.0);

        // Barre de filtres
        let mut filter_text = self.filter_text.clone();
        let mut filter_method = self.filter_method;
        let mut filter_status = self.filter_status;
        let selected_undoable: Vec<i64> = self
            .entries
            .iter()
            .filter(|e| e.is_undoable() && self.selected.contains(&e.id))
            .map(|e| e.id)
            .collect();
        let filtered_count =
            filter_entries(&self.entries, &filter_text, filter_method, filter_status).len();
        let undo_running = self.undo_running;

        Frame::new()
            .fill(ui::CARD)
            .stroke(Stroke::new(1.0_f32, ui::BORDER))
            .corner_radius(8.0)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::text_input(
                        ui,
                        &mut filter_text,
                        "rechercher un fichier, une destination…",
                        300.0,
                    );
                    ui.add_space(2.0);
                    ui::vsep(ui, 22.0);
                    ui.add_space(2.0);
                    if ui::filter_chip(ui, "toutes", filter_method.is_none()).clicked() {
                        filter_method = None;
                    }
                    for m in [Method::Rule, Method::Analysis, Method::Ai] {
                        if ui::filter_chip(ui, m.label_fr(), filter_method == Some(m)).clicked() {
                            filter_method = Some(m);
                        }
                    }
                    ui.add_space(2.0);
                    ui::vsep(ui, 22.0);
                    ui.add_space(2.0);
                    ComboBox::from_id_salt("status_filter")
                        .width(148.0)
                        .selected_text(ui::mono(
                            filter_status
                                .map(|s| s.label_fr())
                                .unwrap_or("tous les statuts"),
                            11.0,
                            ui::TEXT_SOFT,
                        ))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut filter_status, None, "tous les statuts");
                            for s in [
                                Status::Moved,
                                Status::Simulated,
                                Status::Duplicate,
                                Status::Ignored,
                                Status::Error,
                                Status::Undone,
                            ] {
                                ui.selectable_value(&mut filter_status, Some(s), s.label_fr());
                            }
                        });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !selected_undoable.is_empty() {
                            ui.add_enabled_ui(!undo_running, |ui| {
                                let label =
                                    format!("annuler la sélection ({})", selected_undoable.len());
                                if ui::button(ui, &label, BtnKind::Danger, 28.0).clicked() {
                                    batch_undo_clicked = true;
                                }
                            });
                            if ui::button_small(ui, "désélectionner", BtnKind::Ghost).clicked() {
                                clear_selection_clicked = true;
                            }
                        }
                        ui::label(
                            ui,
                            &format!("{filtered_count} / {total_count} décisions"),
                            10.5,
                            ui::MUTED,
                        );
                    });
                });
            });
        self.filter_text = filter_text;
        self.filter_method = filter_method;
        self.filter_status = filter_status;

        ui.add_space(10.0);

        let filtered: Vec<HistoryEntry> = filter_entries(
            &self.entries,
            &self.filter_text,
            self.filter_method,
            self.filter_status,
        )
        .into_iter()
        .cloned()
        .collect();

        let table_h = (ui.available_height() - 4.0).max(260.0);
        let mut toggle_select: Option<i64> = None;
        let mut undo_id: Option<i64> = None;
        let mut select_all_clicked = false;
        let selected_snapshot = self.selected.clone();
        let undo_running_now = self.undo_running;

        Frame::new()
            .fill(ui::CARD)
            .stroke(Stroke::new(1.0_f32, ui::BORDER))
            .corner_radius(8.0)
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_h - 26.0);
                let inner_w = ui.available_width();
                let cb_w = 22.0;
                let date_w = 122.0;
                let src_w = 128.0;
                let dest_w = 168.0;
                let method_w = 70.0;
                let status_w = 92.0;
                let action_w = 72.0;
                let gap = 10.0;
                let fixed = cb_w + date_w + src_w + dest_w + method_w + status_w + action_w + gap * 7.0;
                let file_w = (inner_w - fixed).max(150.0);

                let undoable_visible: Vec<i64> = filtered.iter().filter(|e| e.is_undoable()).map(|e| e.id).collect();
                let selected_visible = undoable_visible.iter().filter(|id| selected_snapshot.contains(id)).count();
                let all_state = if undoable_visible.is_empty() || selected_visible == 0 {
                    CheckState::Unchecked
                } else if selected_visible == undoable_visible.len() {
                    CheckState::Checked
                } else {
                    CheckState::Partial
                };

                // En-tête du tableau
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    cell(ui, cb_w, |ui| {
                        if ui::check_box(ui, all_state, !undoable_visible.is_empty()) {
                            select_all_clicked = true;
                        }
                    });
                    cell(ui, date_w, |ui| {
                        ui::label(ui, "date", 10.0, ui::MUTED);
                    });
                    cell(ui, file_w, |ui| {
                        ui::label(ui, "fichier", 10.0, ui::MUTED);
                    });
                    cell(ui, src_w, |ui| {
                        ui::label(ui, "dossier source", 10.0, ui::MUTED);
                    });
                    cell(ui, dest_w, |ui| {
                        ui::label(ui, "dossier destination", 10.0, ui::MUTED);
                    });
                    cell(ui, method_w, |ui| {
                        ui::label(ui, "méthode", 10.0, ui::MUTED);
                    });
                    cell(ui, status_w, |ui| {
                        ui::label(ui, "statut", 10.0, ui::MUTED);
                    });
                    cell(ui, action_w, |ui| {
                        ui::label(ui, "action", 10.0, ui::MUTED);
                    });
                });
                ui.add_space(6.0);
                ui::hsep(ui, inner_w);
                ui.add_space(2.0);

                if filtered.is_empty() {
                    let empty_h = (table_h - 110.0).max(160.0);
                    ui.allocate_ui_with_layout(vec2(inner_w, empty_h), Layout::top_down(Align::Center), |ui| {
                        ui.add_space(empty_h * 0.32);
                        ui::label(ui, "aucune décision pour ces filtres", 13.0, ui::TEXT_SOFT);
                        ui.add_space(4.0);
                        ui::label(ui, "modifiez la recherche ou lancez une analyse depuis le tableau de bord", 10.5, ui::MUTED);
                    });
                } else {
                    let scroll_h = (table_h - 26.0 - 42.0).max(140.0);
                    ScrollArea::vertical()
                        .id_salt("history_scroll")
                        .auto_shrink([false, false])
                        .max_height(scroll_h)
                        .show_rows(ui, 44.0, filtered.len(), |ui, range| {
                            for idx in range {
                                let e = &filtered[idx];
                                let row_rect = Rect::from_min_size(ui.cursor().min, vec2(inner_w, 44.0));
                                let hovered = ui
                                    .ctx()
                                    .pointer_hover_pos()
                                    .map(|p| row_rect.contains(p))
                                    .unwrap_or(false);
                                let is_selected = selected_snapshot.contains(&e.id);
                                if is_selected {
                                    ui.painter().rect_filled(row_rect, 0.0, Color32::from_rgb(30, 30, 30));
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(row_rect.min, vec2(2.0, row_rect.height())),
                                        0.0,
                                        ui::TEXT_SOFT,
                                    );
                                } else if hovered {
                                    ui.painter().rect_filled(row_rect, 0.0, ui::ROW_HOVER);
                                }
                                let row_response = ui.allocate_ui_with_layout(vec2(inner_w, 44.0), Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    cell(ui, cb_w, |ui| {
                                        let state = if is_selected { CheckState::Checked } else { CheckState::Unchecked };
                                        let clicked = ui
                                            .add_enabled_ui(e.is_undoable(), |ui| ui::check_box(ui, state, true))
                                            .inner;
                                        if clicked {
                                            toggle_select = Some(e.id);
                                        }
                                    });
                                    cell(ui, date_w, |ui| {
                                        let date = truncate_chars(&e.timestamp, 16);
                                        ui.add(egui::Label::new(ui::mono(date, 10.5, ui::TEXT_SOFT)).truncate()).on_hover_text(e.timestamp.clone());
                                    });
                                    cell(ui, file_w, |ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let name = truncate_chars(&e.file_name, 38);
                                            ui.add(egui::Label::new(ui::mono(name, 12.0, ui::TEXT)).truncate()).on_hover_text(e.explanation.clone());
                                            let expl = truncate_chars(&e.explanation, 52);
                                            ui.add(egui::Label::new(ui::mono(expl, 10.0, ui::MUTED)).truncate()).on_hover_text(e.explanation.clone());
                                        });
                                    });
                                    cell(ui, src_w, |ui| {
                                        let src = if e.source_dir.is_empty() { "—".to_string() } else { truncate_chars(&tail_components(&e.source_dir, 1), 18) };
                                        ui.add(egui::Label::new(ui::mono(src, 11.0, ui::TEXT_SOFT)).truncate()).on_hover_text(e.source_dir.clone());
                                    });
                                    cell(ui, dest_w, |ui| {
                                        let dest = if e.dest_dir.is_empty() { "—".to_string() } else { truncate_chars(&tail_components(&e.dest_dir, 2), 23) };
                                        ui.add(egui::Label::new(ui::mono(dest, 11.0, ui::TEXT_SOFT)).truncate()).on_hover_text(format!("{}\n{}", e.dest_dir, e.dest_path));
                                    });
                                    cell(ui, method_w, |ui| {
                                        method_chip(ui, e.method);
                                    });
                                    cell(ui, status_w, |ui| {
                                        let color = status_color(e.status);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            ui::dot(ui, color, 6.0);
                                            ui::label(ui, e.status.label_fr(), 11.0, color);
                                        });
                                    });
                                    cell(ui, action_w, |ui| {
                                        if e.is_undoable() {
                                            let clicked = ui
                                                .add_enabled_ui(!undo_running_now, |ui| ui::button_small(ui, "annuler", BtnKind::Danger))
                                                .inner
                                                .on_hover_text("remettre ce fichier à son emplacement d'origine")
                                                .clicked();
                                            if clicked {
                                                undo_id = Some(e.id);
                                            }
                                        } else {
                                            ui::label(ui, "—", 11.0, ui::MUTED_2);
                                        }
                                    });
                                });
                                if row_response.response.double_clicked() {
                                    self.open_history_entry(e);
                                }
                                let sep_y = row_rect.bottom() - 0.5;
                                ui.painter().line_segment(
                                    [pos2(row_rect.left(), sep_y), pos2(row_rect.right(), sep_y)],
                                    Stroke::new(1.0_f32, ui::BORDER_SOFT),
                                );
                            }
                        });
                }
            });

        if let Some(id) = toggle_select {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        }
        if select_all_clicked {
            let undoable_visible: Vec<i64> = filtered
                .iter()
                .filter(|e| e.is_undoable())
                .map(|e| e.id)
                .collect();
            let all_selected = !undoable_visible.is_empty()
                && undoable_visible.iter().all(|id| self.selected.contains(id));
            if all_selected {
                for id in undoable_visible {
                    self.selected.remove(&id);
                }
            } else {
                for id in undoable_visible {
                    self.selected.insert(id);
                }
            }
        }
        if clear_selection_clicked {
            self.selected.clear();
        }
        if batch_undo_clicked {
            self.start_undo(selected_undoable);
        }
        if let Some(id) = undo_id {
            self.start_undo(vec![id]);
        }
        if export_clicked {
            self.export_history();
        }
        if export_json_clicked {
            self.export_history_json();
        }
        if clear_history_clicked {
            self.clear_history_confirm = true;
        }
    }
}
