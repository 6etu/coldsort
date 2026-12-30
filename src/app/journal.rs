use super::widgets::*;
use super::*;
use crate::model::FileKind;
use chrono::{Datelike, Timelike};

const MOIS_FR: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];

const MOIS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Format court lisible : « 18 déc. 18:31 » (FR) ou « Dec 18, 18:31 » (EN),
/// avec l'année seulement si elle diffère de l'année courante.
fn format_date_courte(ts: &str) -> String {
    format_date_courte_lang(ts, crate::i18n::Lang::Fr)
}

fn format_date_courte_lang(ts: &str, lang: crate::i18n::Lang) -> String {
    let trimmed = ts.trim();
    let parsed = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M"));
    match parsed {
        Ok(dt) => {
            let current_year = chrono::Local::now().year();
            let idx = (dt.month().saturating_sub(1)) as usize;
            match lang {
                crate::i18n::Lang::Fr => {
                    let month = MOIS_FR.get(idx).copied().unwrap_or("");
                    if dt.year() == current_year {
                        format!("{} {} {:02}:{:02}", dt.day(), month, dt.hour(), dt.minute())
                    } else {
                        format!(
                            "{} {} {} {:02}:{:02}",
                            dt.day(),
                            month,
                            dt.year(),
                            dt.hour(),
                            dt.minute()
                        )
                    }
                }
                crate::i18n::Lang::En => {
                    let month = MOIS_EN.get(idx).copied().unwrap_or("");
                    if dt.year() == current_year {
                        format!("{} {} {:02}:{:02}", month, dt.day(), dt.hour(), dt.minute())
                    } else {
                        format!(
                            "{} {}, {} {:02}:{:02}",
                            month,
                            dt.day(),
                            dt.year(),
                            dt.hour(),
                            dt.minute()
                        )
                    }
                }
            }
        }
        Err(_) => trimmed.to_string(),
    }
}

/// Raison explicite d'annulation possible ou impossible, pour le détail d'une ligne.
/// Pour un déplacement annulable, on ne promet pas que la destination existe
/// encore : l'annulation la revérifie et échoue proprement si le fichier a disparu.
fn undo_reason(e: &HistoryEntry) -> String {
    undo_reason_lang(e, crate::i18n::Lang::Fr)
}

fn undo_reason_lang(e: &HistoryEntry, lang: crate::i18n::Lang) -> String {
    use crate::i18n::Lang;
    match lang {
        Lang::Fr => {
            if e.is_undoable() {
                "annulation possible : le fichier sera remis à son emplacement d'origine (aucun écrasement) — si sa destination a été déplacée ou supprimée hors ColdSort (fichier absent), l'annulation échouera proprement".to_string()
            } else if e.undone || e.status == Status::Undone {
                "annulation impossible : déjà annulé — le fichier a déjà été remis à son emplacement d'origine".to_string()
            } else {
                match e.status {
                    Status::Simulated => {
                        "annulation impossible : jamais déplacé — décision de simulation sans déplacement réel".to_string()
                    }
                    Status::Duplicate => {
                        "annulation impossible : doublon laissé en place, jamais déplacé".to_string()
                    }
                    Status::Ignored => {
                        "annulation impossible : fichier ignoré laissé en place, jamais déplacé".to_string()
                    }
                    Status::Error => {
                        "annulation impossible : le déplacement a échoué, le fichier est resté en place".to_string()
                    }
                    Status::Moved => "annulation impossible : déjà annulé".to_string(),
                    Status::Undone => "annulation impossible : déjà annulé".to_string(),
                }
            }
        }
        Lang::En => {
            if e.is_undoable() {
                "undo possible: the file will be restored to its original location (no overwriting); if its destination was moved or deleted outside ColdSort (file missing), the undo will fail cleanly".to_string()
            } else if e.undone || e.status == Status::Undone {
                "undo impossible: already undone; the file was already restored to its original location".to_string()
            } else {
                match e.status {
                    Status::Simulated => {
                        "undo impossible: never moved; simulation decision with no real move"
                            .to_string()
                    }
                    Status::Duplicate => {
                        "undo impossible: duplicate left in place, never moved".to_string()
                    }
                    Status::Ignored => {
                        "undo impossible: ignored file left in place, never moved".to_string()
                    }
                    Status::Error => {
                        "undo impossible: the move failed, the file stayed in place".to_string()
                    }
                    Status::Moved => "undo impossible: already undone".to_string(),
                    Status::Undone => "undo impossible: already undone".to_string(),
                }
            }
        }
    }
}

fn copy_path_for(e: &HistoryEntry) -> String {
    if !e.dest_path.is_empty() {
        e.dest_path.clone()
    } else {
        e.source_path.clone()
    }
}

fn normalize_path_str(s: &str) -> String {
    s.replace('\\', "/").trim_end_matches('/').to_string()
}

fn source_cell_text(e: &HistoryEntry, watched_folder: &str) -> String {
    source_cell_text_lang(e, watched_folder, crate::i18n::Lang::Fr)
}

fn source_cell_text_lang(
    e: &HistoryEntry,
    watched_folder: &str,
    lang: crate::i18n::Lang,
) -> String {
    if e.source_dir.is_empty() {
        return "—".to_string();
    }
    let src = normalize_path_str(&e.source_dir);
    let watched = normalize_path_str(watched_folder);
    if !watched.is_empty() && src.eq_ignore_ascii_case(&watched) {
        lang.tr("dossier surveillé", "watched folder").to_string()
    } else {
        tail_components(&e.source_dir, 2)
    }
}

struct DetailSignals {
    open: bool,
    copy: bool,
}

fn render_history_detail(ui: &mut Ui, e: &HistoryEntry, lang: crate::i18n::Lang) -> DetailSignals {
    let mut sig = DetailSignals {
        open: false,
        copy: false,
    };
    let source = if e.source_path.is_empty() {
        e.source_dir.as_str()
    } else {
        e.source_path.as_str()
    };
    let dest = if e.dest_path.is_empty() {
        e.dest_dir.as_str()
    } else {
        e.dest_path.as_str()
    };
    Frame::new()
        .fill(Color32::from_rgb(16, 16, 16))
        .stroke(Stroke::new(1.0_f32, ui::BORDER_SOFT))
        .corner_radius(0.0)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui::label(
                ui,
                lang.tr("pourquoi ce fichier est là ?", "why is this file here?"),
                10.0,
                ui::MUTED,
            );
            ui.add(egui::Label::new(ui::mono(&e.explanation, 11.0, ui::TEXT_SOFT)).wrap());
            ui.add_space(6.0);
            ui::label(
                ui,
                &match lang {
                    crate::i18n::Lang::Fr => format!("source : {source}"),
                    crate::i18n::Lang::En => format!("source: {source}"),
                },
                10.5,
                ui::TEXT_SOFT,
            );
            ui::label(
                ui,
                &match lang {
                    crate::i18n::Lang::Fr => format!("destination : {dest}"),
                    crate::i18n::Lang::En => format!("destination: {dest}"),
                },
                10.5,
                ui::TEXT_SOFT,
            );
            ui.add_space(4.0);
            let status_label = if e.status == Status::Undone {
                lang.tr("déjà annulé", "already undone")
            } else {
                e.status.label(lang)
            };
            let mut meta = match lang {
                crate::i18n::Lang::Fr => format!(
                    "méthode : {} · statut : {}",
                    e.method.label(lang),
                    status_label
                ),
                crate::i18n::Lang::En => format!(
                    "method: {} · status: {}",
                    e.method.label(lang),
                    status_label
                ),
            };
            if !e.real_kind.is_empty() {
                meta.push_str(&match lang {
                    crate::i18n::Lang::Fr => format!(
                        " · type réel : {}",
                        FileKind::from_db(&e.real_kind).label(lang)
                    ),
                    crate::i18n::Lang::En => format!(
                        " · real type: {}",
                        FileKind::from_db(&e.real_kind).label(lang)
                    ),
                });
            }
            if e.file_size > 0 {
                meta.push_str(&match lang {
                    crate::i18n::Lang::Fr => format!(
                        " · taille : {}",
                        crate::i18n::format_bytes_lang(lang, e.file_size as f64)
                    ),
                    crate::i18n::Lang::En => format!(
                        " · size: {}",
                        crate::i18n::format_bytes_lang(lang, e.file_size as f64)
                    ),
                });
            }
            ui::label(ui, &meta, 10.5, ui::MUTED);
            ui.add_space(4.0);
            ui::label(
                ui,
                &undo_reason_lang(e, lang),
                10.5,
                if e.is_undoable() {
                    ui::TEXT_SOFT
                } else {
                    ui::MUTED
                },
            );
            ui.add_space(8.0);
            let has_dest = !e.dest_path.is_empty();
            let copy_label = if has_dest {
                lang.tr("copier le chemin", "copy path")
            } else {
                lang.tr("copier le chemin source", "copy source path")
            };
            let copy_hint = if has_dest {
                lang.tr(
                    "le chemin copié est celui de destination",
                    "the copied path is the destination",
                )
            } else {
                lang.tr(
                    "le chemin copié est celui de la source (aucune destination enregistrée)",
                    "the copied path is the source (no destination recorded)",
                )
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui::button_small(
                    ui,
                    lang.tr("ouvrir la destination", "open destination"),
                    BtnKind::Ghost,
                )
                .clicked()
                {
                    sig.open = true;
                }
                if ui::button_small(ui, copy_label, BtnKind::Ghost).clicked() {
                    sig.copy = true;
                }
                ui::label(ui, copy_hint, 10.0, ui::MUTED);
            });
        });
    sig
}

impl ColdSortApp {
    // ------------------------------------------------------------------ journal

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
        let mut reset_filters_clicked = false;
        let mut select_all_clicked = false;
        let mut close_feedback = false;
        let mut toggle_select: Option<i64> = None;
        let mut toggle_expand: Option<i64> = None;
        let mut undo_id: Option<i64> = None;
        let mut open_id: Option<i64> = None;
        let mut copied_path_toast = false;
        let mut load_more_clicked = false;
        let total_count = self.entries.len();

        // Filtrage mémoïsé (cache invalidé sur révision des entrées ou filtre modifié),
        // sans cloner les entrées : des références vers l'historique.
        let indices = self.journal_filter_indices();
        let filtered: Vec<&HistoryEntry> = indices
            .iter()
            .filter_map(|&i| self.entries.get(i))
            .collect();
        let filtered_count = filtered.len();
        let page_limit = self.journal_limit.clamp(JOURNAL_PAGE, JOURNAL_PAGE_CAP);
        let shown_count = filtered_count.min(page_limit);
        let remaining = filtered_count - shown_count;
        let filter_active = !self.filter_text.trim().is_empty()
            || self.filter_method.is_some()
            || self.filter_status.is_some();
        // La sélection est bornée aux lignes réellement affichées (page courante)
        // et purgée des identifiants qui ne sont plus visibles.
        let undoable_visible: Vec<i64> = filtered
            .iter()
            .take(shown_count)
            .filter(|e| e.is_undoable())
            .map(|e| e.id)
            .collect();
        let undoable_set: HashSet<i64> = undoable_visible.iter().copied().collect();
        self.selected.retain(|id| undoable_set.contains(id));
        let selected_undoable: Vec<i64> = undoable_visible
            .iter()
            .copied()
            .filter(|id| self.selected.contains(id))
            .collect();
        let export_csv_label = match (filter_active, self.lang()) {
            (true, crate::i18n::Lang::Fr) => {
                format!("csv · résultats filtrés ({filtered_count})")
            }
            (false, crate::i18n::Lang::Fr) => {
                format!("csv · tout l'historique ({total_count})")
            }
            (true, crate::i18n::Lang::En) => {
                format!("csv · filtered results ({filtered_count})")
            }
            (false, crate::i18n::Lang::En) => {
                format!("csv · full history ({total_count})")
            }
        };
        let export_json_label = match (filter_active, self.lang()) {
            (true, crate::i18n::Lang::Fr) => {
                format!("json · résultats filtrés ({filtered_count})")
            }
            (false, crate::i18n::Lang::Fr) => {
                format!("json · tout l'historique ({total_count})")
            }
            (true, crate::i18n::Lang::En) => {
                format!("json · filtered results ({filtered_count})")
            }
            (false, crate::i18n::Lang::En) => {
                format!("json · full history ({total_count})")
            }
        };
        let export_hint = if filter_active {
            self.tr(
                "exporte les résultats filtrés tels qu'affichés (filtres appliqués)",
                "exports the filtered results as shown (filters applied)",
            )
        } else {
            self.tr(
                "exporte tout l'historique tel qu'affiché",
                "exports the full history as shown",
            )
        };

        // Titre
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, self.tr("journal", "history"), 26.0, ui::TEXT);
                ui.add_space(1.0);
                ui::label(
                    ui,
                    self.tr(
                        "journal des décisions · ▸ détail · double-clic pour ouvrir dans l'Explorateur · chaque déplacement est réversible",
                        "decision history · ▸ details · double-click to open in Explorer · every move is reversible",
                    ),
                    11.5,
                    ui::MUTED,
                );
            });
        });
        ui.add_space(6.0);
        // Barre d'actions sur sa propre ligne : le sous-titre et les trois
        // boutons ne se chevauchent plus à 1120 px.
        ui.horizontal(|ui| {
            let busy = self.active_job.is_some() || self.undo_running;
            ui.add_enabled_ui(total_count > 0 && !busy, |ui| {
                if ui::button(
                    ui,
                    self.tr("effacer l'historique", "clear history"),
                    BtnKind::Danger,
                    34.0,
                )
                .on_hover_text(self.tr(
                    "supprimer définitivement toutes les décisions",
                    "permanently delete all decisions",
                ))
                .clicked()
                {
                    clear_history_clicked = true;
                }
            });
            ui.add_space(6.0);
            if ui::button(ui, &export_json_label, BtnKind::Secondary, 34.0)
                .on_hover_text(match self.lang() {
                    crate::i18n::Lang::Fr => format!("{export_hint} au format JSON"),
                    crate::i18n::Lang::En => format!("{export_hint} in JSON format"),
                })
                .clicked()
            {
                export_json_clicked = true;
            }
            ui.add_space(6.0);
            if ui::button(ui, &export_csv_label, BtnKind::Secondary, 34.0)
                .on_hover_text(match self.lang() {
                    crate::i18n::Lang::Fr => format!("{export_hint} au format CSV"),
                    crate::i18n::Lang::En => format!("{export_hint} in CSV format"),
                })
                .clicked()
            {
                export_clicked = true;
            }
        });
        ui.add_space(10.0);

        // Barre de filtres
        let mut filter_text = self.filter_text.clone();
        let mut filter_method = self.filter_method;
        let mut filter_status = self.filter_status;
        let undo_running = self.undo_running;
        let selected_visible_count = undoable_visible
            .iter()
            .filter(|id| self.selected.contains(id))
            .count();
        let all_check_state = if undoable_visible.is_empty() || selected_visible_count == 0 {
            CheckState::Unchecked
        } else if selected_visible_count == undoable_visible.len() {
            CheckState::Checked
        } else {
            CheckState::Partial
        };

        Frame::new()
            .fill(ui::CARD)
            .stroke(Stroke::new(1.0_f32, ui::BORDER))
            .corner_radius(2.0)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui::text_input(
                        ui,
                        &mut filter_text,
                        self.tr(
                            "rechercher un fichier, une destination…",
                            "search a file, a destination…",
                        ),
                        300.0,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(filter_active, |ui| {
                                ui::button_small(
                                    ui,
                                    self.tr("réinitialiser les filtres", "reset filters"),
                                    BtnKind::Ghost,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            reset_filters_clicked = true;
                        }
                        ui.add_space(6.0);
                        ui::label(
                            ui,
                            &match self.lang() {
                                crate::i18n::Lang::Fr => {
                                    format!("{filtered_count} / {total_count} décisions")
                                }
                                crate::i18n::Lang::En => {
                                    format!("{filtered_count} / {total_count} decisions")
                                }
                            },
                            10.5,
                            ui::MUTED,
                        );
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui::filter_chip(ui, self.tr("toutes", "all"), filter_method.is_none())
                        .clicked()
                    {
                        filter_method = None;
                    }
                    for m in [Method::Rule, Method::Analysis, Method::Ai] {
                        if ui::filter_chip(ui, m.label(self.lang()), filter_method == Some(m))
                            .clicked()
                        {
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
                                .map(|s| s.label(self.lang()))
                                .unwrap_or(self.tr("tous les statuts", "all statuses")),
                            11.0,
                            ui::TEXT_SOFT,
                        ))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut filter_status,
                                None,
                                self.tr("tous les statuts", "all statuses"),
                            );
                            for s in [
                                Status::Moved,
                                Status::Simulated,
                                Status::Duplicate,
                                Status::Ignored,
                                Status::Error,
                                Status::Undone,
                            ] {
                                ui.selectable_value(
                                    &mut filter_status,
                                    Some(s),
                                    s.label(self.lang()),
                                );
                            }
                        });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !selected_undoable.is_empty() {
                            ui.add_enabled_ui(!undo_running, |ui| {
                                let label = match self.lang() {
                                    crate::i18n::Lang::Fr => {
                                        format!(
                                            "remettre à l'origine ({})",
                                            selected_undoable.len()
                                        )
                                    }
                                    crate::i18n::Lang::En => {
                                        format!("restore to original ({})", selected_undoable.len())
                                    }
                                };
                                if ui::button(ui, &label, BtnKind::Danger, 28.0).clicked() {
                                    batch_undo_clicked = true;
                                }
                            });
                            if ui::button_small(
                                ui,
                                self.tr("désélectionner", "deselect"),
                                BtnKind::Ghost,
                            )
                            .clicked()
                            {
                                clear_selection_clicked = true;
                            }
                        }
                        let selectable = !undoable_visible.is_empty();
                        let label_color = if selectable {
                            ui::TEXT_SOFT
                        } else {
                            ui::MUTED_2
                        };
                        let lbl = ui.add(
                            egui::Label::new(ui::mono(
                                self.tr(
                                    "tout sélectionner (annulables affichés)",
                                    "select all (undoable shown)",
                                ),
                                11.0,
                                label_color,
                            ))
                            .sense(Sense::click()),
                        );
                        if selectable && lbl.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let box_clicked = ui::check_box(ui, all_check_state, selectable);
                        if box_clicked || (selectable && lbl.clicked()) {
                            select_all_clicked = true;
                        }
                    });
                });
            });
        if reset_filters_clicked {
            filter_text.clear();
            filter_method = None;
            filter_status = None;
        }
        let filters_changed = filter_text != self.filter_text
            || filter_method != self.filter_method
            || filter_status != self.filter_status;
        self.filter_text = filter_text;
        self.filter_method = filter_method;
        self.filter_status = filter_status;
        if filters_changed {
            self.journal_limit = JOURNAL_PAGE;
        }

        ui.add_space(6.0);
        ui.add(
            egui::Label::new(ui::mono(
                self.tr(
                    "méthodes : règle = règle explicite (mots-clés, type MIME, taille) · analyse = nature réelle, extension ou thème du contenu · ia = anciennes entrées uniquement — statuts : déplacé = déplacement réel réversible · simulé = à blanc · doublon / ignoré = laissé en place · erreur = échec, fichier conservé · déjà annulé = remis à l'origine",
                    "methods: rule = explicit rule (keywords, MIME type, size) · analysis = real nature, extension or content theme · ia = legacy entries only; statuses: moved = reversible real move · simulated = dry run · duplicate / ignored = left in place · error = failed, file kept · already undone = restored to original",
                ),
                10.5,
                ui::TEXT_SOFT,
            ))
            .wrap(),
        );

        // Retour par fichier de la dernière annulation
        if let Some(fb) = self.undo_feedback.clone() {
            ui.add_space(10.0);
            ui::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui::section_title(ui, self.tr("dernière annulation", "last undo"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button_small(ui, self.tr("fermer", "close"), BtnKind::Ghost)
                            .clicked()
                        {
                            close_feedback = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui::label(ui, &fb.message, 11.5, ui::TEXT_SOFT);
                ui.add_space(4.0);
                for (_, name) in fb.successes.iter().take(6) {
                    ui::label(
                        ui,
                        match self.lang() {
                            crate::i18n::Lang::Fr => {
                                format!("[ok] {name} — remis à son emplacement d'origine")
                            }
                            crate::i18n::Lang::En => {
                                format!("[ok] {name}: restored to its original location")
                            }
                        },
                        10.5,
                        ui::MUTED,
                    );
                }
                if fb.successes.len() > 6 {
                    let extra = fb.successes.len() - 6;
                    ui::label(
                        ui,
                        match self.lang() {
                            crate::i18n::Lang::Fr => format!(
                                "[ok] +{} autre{} fichier{} remis à leur emplacement d'origine",
                                extra,
                                accord_s(extra),
                                accord_s(extra)
                            ),
                            crate::i18n::Lang::En => format!(
                                "[ok] +{} more file{} restored to their original location",
                                extra,
                                accord_s(extra)
                            ),
                        },
                        10.5,
                        ui::MUTED,
                    );
                }
                for (name, reason) in fb.failures.iter().take(6) {
                    ui.add(
                        egui::Label::new(ui::mono(
                            match self.lang() {
                                crate::i18n::Lang::Fr => format!("[erreur] {name} — {reason}"),
                                crate::i18n::Lang::En => format!("[error] {name}: {reason}"),
                            },
                            10.5,
                            ui::TEXT_SOFT,
                        ))
                        .wrap(),
                    );
                }
                if fb.failures.len() > 6 {
                    let extra = fb.failures.len() - 6;
                    ui::label(
                        ui,
                        match self.lang() {
                            crate::i18n::Lang::Fr => format!(
                                "[erreur] +{} autre{} échec{}",
                                extra,
                                accord_s(extra),
                                accord_s(extra)
                            ),
                            crate::i18n::Lang::En => {
                                format!("[error] +{} more failure{}", extra, accord_s(extra))
                            }
                        },
                        10.5,
                        ui::TEXT_SOFT,
                    );
                }
                if fb.successes.is_empty() && fb.failures.is_empty() && fb.failed > 0 {
                    ui::label(
                        ui,
                        match self.lang() {
                            crate::i18n::Lang::Fr => format!(
                                "[erreur] {} échec{} — détail indisponible",
                                fb.failed,
                                accord_s(fb.failed)
                            ),
                            crate::i18n::Lang::En => format!(
                                "[error] {} failure{}: details unavailable",
                                fb.failed,
                                accord_s(fb.failed)
                            ),
                        },
                        10.5,
                        ui::TEXT_SOFT,
                    );
                }
                if fb.restored == 0 && fb.failed == 0 && !fb.message.is_empty() {
                    ui::label(
                        ui,
                        self.tr("aucune modification effectuée", "no change made"),
                        10.5,
                        ui::MUTED,
                    );
                }
            });
        }
        if close_feedback {
            self.undo_feedback = None;
        }
        ui.add_space(10.0);

        let table_h = (ui.available_height() - 4.0).max(260.0);
        let selected_snapshot = self.selected.clone();
        let expanded_id = self.history_expanded;
        let undo_running_now = self.undo_running;
        let watched_folder_s = self.settings.watched_folder.display().to_string();

        Frame::new()
            .fill(ui::CARD)
            .stroke(Stroke::new(1.0_f32, ui::BORDER))
            .corner_radius(2.0)
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_h - 26.0);
                let inner_w = ui.available_width();
                let cb_w = 22.0;
                let det_w = 36.0;
                let date_w = 128.0;
                let src_w = 112.0;
                let dest_w = 150.0;
                let method_w = 66.0;
                let status_w = 84.0;
                let action_w = 96.0;
                let gap = 10.0;
                let fixed = cb_w
                    + det_w
                    + date_w
                    + src_w
                    + dest_w
                    + method_w
                    + status_w
                    + action_w
                    + gap * 8.0;
                let file_w = (inner_w - fixed).max(150.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    cell(ui, cb_w, |_ui| {});
                    cell(ui, det_w, |ui| {
                        ui::label(ui, self.tr("détail", "details"), 10.0, ui::MUTED);
                    });
                    cell(ui, date_w, |ui| {
                        ui::label(ui, self.tr("date", "date"), 10.0, ui::MUTED);
                    });
                    cell(ui, file_w, |ui| {
                        ui::label(ui, self.tr("fichier", "file"), 10.0, ui::MUTED);
                    });
                    cell(ui, src_w, |ui| {
                        ui::label(ui, self.tr("dossier source", "source folder"), 10.0, ui::MUTED);
                    });
                    cell(ui, dest_w, |ui| {
                        ui::label(ui, self.tr("dossier destination", "destination"), 10.0, ui::MUTED);
                    });
                    cell(ui, method_w, |ui| {
                        ui::label(ui, self.tr("méthode", "method"), 10.0, ui::MUTED);
                    });
                    cell(ui, status_w, |ui| {
                        ui::label(ui, self.tr("statut", "status"), 10.0, ui::MUTED);
                    });
                    cell(ui, action_w, |ui| {
                        ui::label(ui, self.tr("action", "action"), 10.0, ui::MUTED);
                    });
                });
                ui.add_space(6.0);
                ui::hsep(ui, inner_w);
                ui.add_space(2.0);

                if total_count == 0 {
                    let empty_h = (table_h - 110.0).max(160.0);
                    ui.allocate_ui_with_layout(
                        vec2(inner_w, empty_h),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(empty_h * 0.32);
                            ui::label(ui, self.tr("historique vide", "empty history"), 13.0, ui::TEXT_SOFT);
                            ui.add_space(4.0);
                            ui::label(
                                ui,
                                self.tr(
                                    "aucune décision enregistrée · lancez une analyse depuis l'écran trier",
                                    "no decision recorded · run an analysis from the Sort screen",
                                ),
                                10.5,
                                ui::MUTED,
                            );
                        },
                    );
                } else if filtered_count == 0 {
                    let empty_h = (table_h - 110.0).max(160.0);
                    ui.allocate_ui_with_layout(
                        vec2(inner_w, empty_h),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(empty_h * 0.32);
                            ui::label(
                                ui,
                                self.tr("aucun résultat pour ces filtres", "no results for these filters"),
                                13.0,
                                ui::TEXT_SOFT,
                            );
                            ui.add_space(4.0);
                            ui::label(
                                ui,
                                self.tr(
                                    "modifiez la recherche ou réinitialisez les filtres",
                                    "change the search or reset the filters",
                                ),
                                10.5,
                                ui::MUTED,
                            );
                        },
                    );
                } else {
                    let scroll_h = (table_h - 26.0 - 42.0).max(140.0);
                    ScrollArea::vertical()
                        .id_salt("history_scroll")
                        .auto_shrink([false, false])
                        .max_height(scroll_h)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for e in filtered.iter().take(shown_count) {
                                let expanded = expanded_id == Some(e.id);
                                let row_rect =
                                    Rect::from_min_size(ui.cursor().min, vec2(inner_w, 44.0));
                                let hovered = ui
                                    .ctx()
                                    .pointer_hover_pos()
                                    .map(|p| row_rect.contains(p))
                                    .unwrap_or(false);
                                let is_selected = selected_snapshot.contains(&e.id);
                                if is_selected {
                                    ui.painter().rect_filled(
                                        row_rect,
                                        0.0,
                                        Color32::from_rgb(30, 30, 30),
                                    );
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(
                                            row_rect.min,
                                            vec2(2.0, row_rect.height()),
                                        ),
                                        0.0,
                                        ui::TEXT_SOFT,
                                    );
                                } else if hovered {
                                    ui.painter().rect_filled(row_rect, 0.0, ui::ROW_HOVER);
                                }
                                // Interagit avant les widgets enfants pour que case,
                                // boutons et détail gardent la priorité du clic.
                                let row_click = ui.interact(
                                    row_rect,
                                    ui.id().with(("hist_row", e.id)),
                                    Sense::click(),
                                );
                                let _ = ui.allocate_ui_with_layout(
                                    vec2(inner_w, 44.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        cell(ui, cb_w, |ui| {
                                            let state = if is_selected {
                                                CheckState::Checked
                                            } else {
                                                CheckState::Unchecked
                                            };
                                            let clicked = ui
                                                .add_enabled_ui(e.is_undoable(), |ui| {
                                                    ui::check_box(ui, state, true)
                                                })
                                                .inner;
                                            if clicked {
                                                toggle_select = Some(e.id);
                                            }
                                        });
                                        cell(ui, det_w, |ui| {
                                            let glyph = if expanded { "▾" } else { "▸" };
                                            let resp = ui.add(
                                                egui::Label::new(ui::mono(
                                                    glyph,
                                                    12.0,
                                                    if expanded { ui::TEXT } else { ui::MUTED },
                                                ))
                                                .sense(Sense::click()),
                                            );
                                            if resp.hovered() {
                                                ui.ctx()
                                                    .set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            let resp = resp.on_hover_ui(|ui| {
                                                let txt = if expanded {
                                                    self.tr("replier le détail", "collapse details")
                                                } else {
                                                    self.tr(
                                                        "afficher le détail de cette décision",
                                                        "show the details of this decision",
                                                    )
                                                };
                                                ui.label(ui::mono(txt, 10.5, ui::TEXT_SOFT));
                                            });
                                            if resp.clicked() {
                                                toggle_expand = Some(e.id);
                                            }
                                        });
                                        cell(ui, date_w, |ui| {
                                            let date = format_date_courte_lang(&e.timestamp, self.lang());
                                            ui.add(egui::Label::new(ui::mono(
                                                date,
                                                10.5,
                                                ui::TEXT_SOFT,
                                            )))
                                            .on_hover_ui(|ui| {
                                                ui.label(ui::mono(
                                                    &e.timestamp,
                                                    10.5,
                                                    ui::TEXT_SOFT,
                                                ));
                                            });
                                        });
                                        cell(ui, file_w, |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                let name = truncate_chars(&e.file_name, 34);
                                                ui.add(
                                                    egui::Label::new(ui::mono(
                                                        name,
                                                        12.0,
                                                        ui::TEXT,
                                                    ))
                                                    .truncate(),
                                                )
                                                .on_hover_ui(|ui| {
                                                    ui.label(ui::mono(
                                                        &e.file_name,
                                                        10.5,
                                                        ui::TEXT_SOFT,
                                                    ));
                                                });
                                                let expl = truncate_chars(&e.explanation, 54);
                                                ui.add(
                                                    egui::Label::new(ui::mono(
                                                        expl,
                                                        10.0,
                                                        ui::MUTED,
                                                    ))
                                                    .truncate(),
                                                )
                                                .on_hover_ui(|ui| {
                                                    ui.add(
                                                        egui::Label::new(ui::mono(
                                                            &e.explanation,
                                                            10.0,
                                                            ui::TEXT_SOFT,
                                                        ))
                                                        .wrap(),
                                                    );
                                                });
                                            });
                                        });
                                        cell(ui, src_w, |ui| {
                                            let src = source_cell_text_lang(e, &watched_folder_s, self.lang());
                                            ui.add(
                                                egui::Label::new(ui::mono(src, 10.5, ui::TEXT_SOFT))
                                                    .truncate(),
                                            )
                                            .on_hover_ui(|ui| {
                                                ui.label(ui::mono(
                                                    &e.source_dir,
                                                    10.5,
                                                    ui::TEXT_SOFT,
                                                ));
                                            });
                                        });
                                        cell(ui, dest_w, |ui| {
                                            let dest = if e.dest_dir.is_empty() {
                                                "—".to_string()
                                            } else {
                                                truncate_chars(
                                                    &tail_components(&e.dest_dir, 2),
                                                    22,
                                                )
                                            };
                                            ui.add(
                                                egui::Label::new(ui::mono(dest, 10.5, ui::TEXT_SOFT))
                                                    .truncate(),
                                            )
                                            .on_hover_ui(|ui| {
                                                ui.label(ui::mono(
                                                    &e.dest_dir,
                                                    10.5,
                                                    ui::TEXT_SOFT,
                                                ));
                                                ui.label(ui::mono(
                                                    &e.dest_path,
                                                    10.5,
                                                    ui::TEXT_SOFT,
                                                ));
                                            });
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
                                        cell(ui, action_w, |ui| {
                                            if e.is_undoable() {
                                                let clicked = ui
                                                    .add_enabled_ui(!undo_running_now, |ui| {
                                                        ui::button_small(
                                                            ui,
                                                            self.tr("annuler", "undo"),
                                                            BtnKind::Ghost,
                                                        )
                                                    })
                                                    .inner
                                                    .on_hover_ui(|ui| {
                                                        ui.label(ui::mono(
                                                            self.tr(
                                                                "remettre ce fichier à son emplacement d'origine",
                                                                "restore this file to its original location",
                                                            ),
                                                            10.5,
                                                            ui::TEXT_SOFT,
                                                        ));
                                                    })
                                                    .clicked();
                                                if clicked {
                                                    undo_id = Some(e.id);
                                                }
                                            } else {
                                                ui::label(
                                                    ui,
                                                    self.tr("non annulable", "not undoable"),
                                                    10.5,
                                                    ui::MUTED,
                                                )
                                                .on_hover_ui(|ui| {
                                                    ui.label(ui::mono(
                                                        undo_reason_lang(e, self.lang()),
                                                        10.5,
                                                        ui::TEXT_SOFT,
                                                    ));
                                                });
                                            }
                                        });
                                    },
                                );
                                if row_click.double_clicked() {
                                    open_id = Some(e.id);
                                }
                                if expanded {
                                    let sig = render_history_detail(ui, e, self.lang());
                                    if sig.open {
                                        open_id = Some(e.id);
                                    }
                                    if sig.copy {
                                        ui.ctx().copy_text(copy_path_for(e));
                                        copied_path_toast = true;
                                    }
                                }
                                let sep_y = ui.cursor().min.y - 0.5;
                                ui.painter().line_segment(
                                    [
                                        pos2(row_rect.left(), sep_y),
                                        pos2(row_rect.right(), sep_y),
                                    ],
                                    Stroke::new(1.0_f32, ui::BORDER_SOFT),
                                );
                            }
                            if remaining > 0 {
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui::label(
                                        ui,
                                        &match self.lang() {
                                            crate::i18n::Lang::Fr => format!(
                                                "affichage de {shown_count} sur {filtered_count} décisions"
                                            ),
                                            crate::i18n::Lang::En => format!(
                                                "showing {shown_count} of {filtered_count} decisions"
                                            ),
                                        },
                                        10.5,
                                        ui::MUTED,
                                    );
                                    if page_limit < JOURNAL_PAGE_CAP {
                                        let more_label = match self.lang() {
                                            crate::i18n::Lang::Fr => format!(
                                                "afficher plus · {} restant{}",
                                                remaining,
                                                accord_s(remaining)
                                            ),
                                            crate::i18n::Lang::En => format!(
                                                "show more · {} remaining",
                                                remaining
                                            ),
                                        };
                                        if ui::button_small(ui, &more_label, BtnKind::Ghost)
                                            .clicked()
                                        {
                                            load_more_clicked = true;
                                        }
                                    } else {
                                        ui::label(
                                            ui,
                                            &match self.lang() {
                                                crate::i18n::Lang::Fr => format!(
                                                    "affichage limité à {JOURNAL_PAGE_CAP} lignes — {} de plus : affinez ou réinitialisez les filtres",
                                                    remaining
                                                ),
                                                crate::i18n::Lang::En => format!(
                                                    "display capped at {JOURNAL_PAGE_CAP} rows: {} more, refine or reset the filters",
                                                    remaining
                                                ),
                                            },
                                            10.5,
                                            ui::MUTED,
                                        );
                                    }
                                });
                            }
                        });
                }
            });

        // Libère les références vers l'historique avant de muter l'état.
        drop(filtered);

        if let Some(id) = toggle_select {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        }
        if let Some(id) = toggle_expand {
            self.history_expanded = if self.history_expanded == Some(id) {
                None
            } else {
                Some(id)
            };
        }
        if select_all_clicked {
            let all_selected = !undoable_visible.is_empty()
                && undoable_visible.iter().all(|id| self.selected.contains(id));
            if all_selected {
                for id in &undoable_visible {
                    self.selected.remove(id);
                }
            } else {
                for id in &undoable_visible {
                    self.selected.insert(*id);
                }
            }
        }
        if clear_selection_clicked {
            self.selected.clear();
        }
        if batch_undo_clicked {
            self.undo_confirm = Some(selected_undoable);
        }
        if load_more_clicked {
            self.journal_limit = (page_limit + JOURNAL_PAGE).min(JOURNAL_PAGE_CAP);
        }
        if let Some(id) = undo_id {
            self.start_undo(vec![id]);
        }
        if let Some(id) = open_id {
            self.open_history_entry_by_id(id);
        }
        if copied_path_toast {
            self.toast(
                self.tr(
                    "chemin copié dans le presse-papiers",
                    "path copied to clipboard",
                ),
                ToastKind::Success,
            );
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

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(status: Status, undone: bool) -> HistoryEntry {
        HistoryEntry {
            id: 1,
            timestamp: "2026-12-18 18:31:05".into(),
            file_name: "facture.pdf".into(),
            source_dir: "C:/Users/Teo/Downloads".into(),
            dest_dir: "C:/Users/Teo/Downloads/ColdSort/Documents".into(),
            source_path: "C:/Users/Teo/Downloads/facture.pdf".into(),
            dest_path: "C:/chemin_inexistant_coldsort/facture.pdf".into(),
            method: Method::Analysis,
            status,
            explanation: "type réel document (PDF)".into(),
            real_kind: "document".into(),
            file_size: 1000,
            content_hash: None,
            undone,
        }
    }

    #[test]
    fn date_courte_francaise() {
        let current_year = chrono::Local::now().year();
        assert_eq!(
            format_date_courte(&format!("{current_year}-12-18 18:31:05")),
            "18 déc. 18:31"
        );
        let old_year = current_year - 1;
        assert_eq!(
            format_date_courte(&format!("{old_year}-01-08 09:05:00")),
            format!("8 janv. {old_year} 09:05")
        );
        assert_eq!(format_date_courte("illisible"), "illisible");
        // Horodatage non ASCII / invalide : aucun panic, retour tel quel.
        assert_eq!(format_date_courte("2026-éà-18 99:99"), "2026-éà-18 99:99");
    }

    #[test]
    fn raison_annulation_explicite() {
        assert!(undo_reason(&entry(Status::Simulated, false)).contains("jamais déplacé"));
        assert!(undo_reason(&entry(Status::Duplicate, false)).contains("doublon"));
        assert!(undo_reason(&entry(Status::Undone, true)).contains("déjà annulé"));
        assert!(undo_reason(&entry(Status::Error, false)).contains("échoué"));
        let possible = undo_reason(&entry(Status::Moved, false));
        assert!(possible.contains("annulation possible"));
        assert!(possible.contains("fichier absent"));
    }
}
