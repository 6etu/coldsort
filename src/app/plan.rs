use super::*;

impl ColdSortApp {
    pub(super) fn render_plan_fixed(&mut self, ui: &mut Ui) {
        self.render_page_scroll(ui, Screen::Plan, |app, ui| app.render_plan_placeholder(ui));
    }

    fn render_plan_placeholder(&mut self, ui: &mut Ui) {
        ui::label(ui, "plan de tri", 26.0, ui::TEXT);
        ui.add_space(6.0);
        ui::label(
            ui,
            "le plan gelé s'affiche ici en pleine page (revue et exécution)",
            11.5,
            ui::MUTED,
        );
    }
}
