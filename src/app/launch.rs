use super::*;

impl eframe::App for ColdSortApp {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ev);
        }
        self.handle_shortcuts(ctx);
        self.sync_plan_hold();
        if self.history_dirty {
            self.history_dirty = false;
            self.refresh_history();
        }
        if self.config_dirty {
            if let Some(since) = self.config_dirty_since {
                if since.elapsed() >= Duration::from_millis(650) {
                    self.save_config_now();
                }
            }
        }
        self.handle_screenshot_events(ctx);

        // Enregistrer le HWND de la fenêtre principale pour le thread tray :
        // cachée, elle ne reçoit aucun WM_PAINT, donc aucun update() ne
        // viendrait drainer le canal sans le ShowWindow du thread tray
        // (voir src/tray.rs, cause racine).
        #[cfg(windows)]
        let main_hwnd = {
            use raw_window_handle::HasWindowHandle;
            match frame.window_handle().map(|h| h.as_raw().clone()) {
                Ok(raw_window_handle::RawWindowHandle::Win32(w)) => w.hwnd.get() as usize,
                _ => 0,
            }
        };
        #[cfg(not(windows))]
        let main_hwnd = 0usize;
        if let Some(t) = &self.tray {
            t.set_main_hwnd(main_hwnd);
        }

        // Drainer toutes les actions tray en attente (le thread dédié les
        // pousse dans un canal local et réveille la fenêtre même cachée).
        // Quit a priorité et termine la boucle : on s'arrête dès qu'il est vu.
        while let Some(action) = self.tray.as_mut().and_then(|t| t.poll()) {
            match action {
                crate::tray::TrayAction::Show => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                crate::tray::TrayAction::Quit => {
                    self.quit_requested = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    break;
                }
            }
        }

        let hide_on_close =
            !self.quit_requested && self.screenshot.is_none() && self.tray.is_some();
        if ctx.input(|i| i.viewport().close_requested()) {
            // Persistance immédiate des réglages en attente (fermeture, quitter
            // du tray) : ne pas dépendre du debounce de 650 ms qui peut ne
            // jamais arriver si l'application part à l'instant.
            self.commit_pending_intervals();
            if self.config_dirty {
                self.save_config_now();
            }
            if hide_on_close {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
        }

        if let Some(t) = &self.toast {
            if t.at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
            }
        }

        let screen = self.screen;

        CentralPanel::default()
            .frame(Frame::NONE.fill(ui::BG))
            .show(ctx, |ui| {
                ui::paint_background(ui);
                self.render_header(ui);
                let content_h = (ui.available_height() - FOOTER_H).max(120.0);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), content_h),
                    Layout::top_down(Align::Min),
                    |ui| match screen {
                        Screen::Trier => self.render_page_scroll(ui, Screen::Trier, |app, ui| {
                            app.render_trier_content(ui);
                        }),
                        Screen::Plan => {
                            if self.frozen_plan.is_some() {
                                self.render_plan_fixed(ui);
                            } else {
                                self.set_screen(Screen::Trier);
                            }
                        }
                        Screen::Regles => self.render_page_scroll(ui, Screen::Regles, |app, ui| {
                            app.render_regles_content(ui);
                        }),
                        Screen::Journal => self.render_history_fixed(ui),
                        Screen::Reglages => {
                            self.render_page_scroll(ui, Screen::Reglages, |app, ui| {
                                app.render_reglages_content(ui);
                            })
                        }
                    },
                );
                self.render_footer(ui);
            });

        self.render_modals(ctx);
        self.render_toast(ctx);
        self.handle_screenshot_request(ctx);

        if self.screenshot.is_some() || self.active_job.is_some() || self.config_dirty {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.commit_pending_intervals();
        if self.config_dirty && !self.demo {
            let _ = self.settings.save(&self.config_path);
        }
    }
}
