use super::widgets::*;
use super::*;

impl ColdSortApp {
    // ------------------------------------------------------------------ règles

    pub(super) fn render_regles_content(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, "règles", 26.0, ui::TEXT);
                ui.add_space(1.0);
                ui::label(
                    ui,
                    "dossiers cibles · l'ordre de la liste est la priorité : la première règle qui correspond gagne",
                    11.5,
                    ui::MUTED,
                );
            });
        });
        ui.add_space(14.0);
        let col_w = ui.available_width().min(940.0);
        self.render_config_targets(ui, col_w);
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
                ui::label(
                    ui,
                    "aucun dossier cible · ajoutez-en un pour commencer",
                    11.5,
                    ui::MUTED,
                );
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
