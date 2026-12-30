//! Icône dans la barre des tâches (tray) avec un menu minimal.
//!
//! Cause racine du bug « boutons tray inactifs quand la fenêtre est cachée » :
//! les événements tray/menu sont lus par `try_recv` dans `TrayManager::poll`,
//! appelé uniquement depuis `update()` egui. Or, fenêtre cachée, eframe met
//! la boucle d'événements en attente (`ControlFlow::Wait`) et ne repeint plus
//! que sur demande différée : `update()` n'arrive plus (ou trop tard), les
//! messages Win32 du tray ne sont jamais pompés/lus, donc ni le clic gauche
//! ni le menu « Ouvrir »/« Quitter » n'ont d'effet.
//!
//! Correctif : un thread dédié bloque sur les canaux d'événements globaux
//! tray-icon/muda (receivers clonés, multi-consumers crossbeam), traduit
//! chaque événement en [`TrayAction`], le pousse dans un canal local lu par
//! le thread UI, puis réveille egui via `Context::request_repaint` — ce qui
//! fait sortir la boucle de `Wait` et déclenche un `update()` immédiat, même
//! fenêtre cachée. Le thread UI ne fait plus que drainer le canal local.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[cfg(any(windows, target_os = "linux"))]
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
#[cfg(any(windows, target_os = "linux"))]
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Quit,
}

/// Traduit un événement d'icône tray en action, si pertinent.
///
/// Testable sans UI : clic gauche **et** double-clic gauche ouvrent la
/// fenêtre (sur Windows, un double-clic peut arriver sans `Click` exploitable
/// selon le focus) ; tout le reste (survol, déplacement, autres boutons)
/// est ignoré.
#[cfg(any(windows, target_os = "linux"))]
fn tray_event_action(ev: &TrayIconEvent) -> Option<TrayAction> {
    match ev {
        TrayIconEvent::Click { button, .. } if *button == MouseButton::Left => {
            Some(TrayAction::Show)
        }
        TrayIconEvent::DoubleClick { button, .. } if *button == MouseButton::Left => {
            Some(TrayAction::Show)
        }
        _ => None,
    }
}

/// Traduit un événement de menu muda en action, si l'id correspond à
/// « Ouvrir » ou « Quitter ». Testable sans UI.
#[cfg(any(windows, target_os = "linux"))]
fn menu_event_action(
    ev_id: &tray_icon::menu::MenuId,
    show_id: &str,
    quit_id: &str,
) -> Option<TrayAction> {
    let id: &str = ev_id.as_ref();
    if id == show_id {
        Some(TrayAction::Show)
    } else if id == quit_id {
        Some(TrayAction::Quit)
    } else {
        None
    }
}

#[cfg(any(windows, target_os = "linux"))]
pub struct TrayManager {
    #[allow(dead_code)]
    tray: TrayIcon,
    // Les MenuItem doivent rester vivants tant que le menu existe : le
    // MenuIcon ne garde que le handle du menu natif. On les conserve donc ici.
    #[allow(dead_code)]
    _menu_items: (MenuItem, MenuItem),
    /// Canal local : threads dédiés → thread UI.
    action_rx: Receiver<TrayAction>,
    /// Thread bloqué en `select` sur les receivers tray + menu.
    forward_thread: Option<JoinHandle<()>>,
    /// Arrêt demandé du thread de forwarding (testé à chaque réveil borné).
    stop: Arc<AtomicBool>,
}

#[cfg(any(windows, target_os = "linux"))]
impl TrayManager {
    /// Crée l'icône, son menu et démarre le thread de forwarding.
    ///
    /// `ctx` est cloné dans le thread dédié pour réveiller egui
    /// (`request_repaint`) à chaque action tray : c'est ce réveil qui sort
    /// la boucle eframe de `ControlFlow::Wait` même fenêtre cachée.
    /// `ctx` peut être `None` (ex. tests sans UI) : le thread émet alors
    /// simplement dans le canal local sans réveil egui.
    pub fn new(ctx: Option<eframe::egui::Context>) -> Option<Self> {
        let menu = Menu::new();
        let show = MenuItem::new("Ouvrir ColdSort", true, None);
        let quit = MenuItem::new("Quitter", true, None);
        if menu.append(&show).is_err()
            || menu.append(&PredefinedMenuItem::separator()).is_err()
            || menu.append(&quit).is_err()
        {
            return None;
        }
        let show_id = show.id().clone();
        let quit_id = quit.id().clone();
        let icon = app_icon().ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .with_tooltip("coldsort — tri local")
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let (action_tx, action_rx) = mpsc::channel::<TrayAction>();
        let stop = Arc::new(AtomicBool::new(false));

        // Receivers globaux tray-icon/muda : clones multi-consumers crossbeam.
        // Un seul thread de forwarding bloque en `select` sur les deux
        // canaux : aucun polling, il dort jusqu'au prochain événement tray
        // ou menu. Le canal statique ne se ferme jamais ; l'arrêt se fait
        // via le drapeau `stop` testé à chaque réveil (timeout borné).
        let tray_rx = TrayIconEvent::receiver().clone();
        let menu_rx = MenuEvent::receiver().clone();
        let stop_fwd = Arc::clone(&stop);
        let show_id_str = show_id.0.clone();
        let quit_id_str = quit_id.0.clone();
        let action_tx_fwd = action_tx.clone();
        let forward_thread = thread::Builder::new()
            .name("coldsort-tray-forward".to_string())
            .spawn(move || {
                use crossbeam_channel::{select, tick};
                let tick = tick(Duration::from_millis(200));
                loop {
                    if stop_fwd.load(Ordering::Relaxed) {
                        break;
                    }
                    select! {
                        recv(tray_rx) -> msg => {
                            if let Ok(ev) = msg {
                                if let Some(action) = tray_event_action(&ev) {
                                    if action_tx_fwd.send(action).is_err() {
                                        break;
                                    }
                                    // Réveil egui depuis ce thread : déclenche
                                    // un `update()` immédiat même si la boucle
                                    // dormait en `ControlFlow::Wait` (fenêtre
                                    // cachée).
                                    if let Some(ctx) = &ctx {
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                        recv(menu_rx) -> msg => {
                            if let Ok(ev) = msg {
                                if let Some(action) =
                                    menu_event_action(&ev.id, &show_id_str, &quit_id_str)
                                {
                                    if action_tx_fwd.send(action).is_err() {
                                        break;
                                    }
                                    if let Some(ctx) = &ctx {
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                        recv(tick) -> _ => {
                            // Réveil périodique borné : re-teste `stop`
                            // (les canaux globaux ne se ferment jamais).
                        }
                    }
                }
            })
            .ok();
        drop(action_tx);

        if forward_thread.is_none() {
            return None;
        }

        Some(Self {
            tray,
            _menu_items: (show, quit),
            action_rx,
            forward_thread,
            stop,
        })
    }

    /// Draine le canal local des actions déjà traduites par le thread dédié.
    /// Appelé depuis `update()` : ne bloque jamais.
    pub fn poll(&mut self) -> Option<TrayAction> {
        self.action_rx.try_recv().ok()
    }
}

#[cfg(any(windows, target_os = "linux"))]
impl Drop for TrayManager {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.forward_thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub struct TrayManager;

#[cfg(not(any(windows, target_os = "linux")))]
impl TrayManager {
    pub fn new(_ctx: Option<eframe::egui::Context>) -> Option<Self> {
        None
    }

    pub fn poll(&mut self) -> Option<TrayAction> {
        None
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn app_icon() -> Result<Icon, tray_icon::BadIcon> {
    const SIZE: u32 = 64;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    fn rounded(px: f32, py: f32, min: f32, max: f32, radius: f32) -> bool {
        if px < min || px > max || py < min || py > max {
            return false;
        }
        let cx = px.clamp(min + radius, max - radius);
        let cy = py.clamp(min + radius, max - radius);
        let dx = px - cx;
        let dy = py - cy;
        dx * dx + dy * dy <= radius * radius
    }

    fn arrow(px: f32, py: f32) -> bool {
        if (0.455..=0.545).contains(&px) && (0.24..0.58).contains(&py) {
            return true;
        }
        if (0.555..0.78).contains(&py) {
            let t = (py - 0.555) / (0.78 - 0.555);
            let half = 0.085 + t * 0.235;
            return (px - 0.5).abs() <= half;
        }
        false
    }

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut square = 0u32;
            let mut arrow_px = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = (x as f32 + (sx as f32 + 0.5) / 4.0) / SIZE as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / 4.0) / SIZE as f32;
                    if rounded(px, py, 0.06, 0.94, 0.21) {
                        square += 1;
                    }
                    if arrow(px, py) {
                        arrow_px += 1;
                    }
                }
            }
            if square == 0 {
                continue;
            }
            let coverage = square as f32 / 16.0;
            let blend = (arrow_px as f32 / square as f32).min(1.0);
            let i = ((y * SIZE + x) * 4) as usize;
            let v = (238.0 * (1.0 - blend) + 16.0 * blend) as u8;
            rgba[i] = v;
            rgba[i + 1] = v;
            rgba[i + 2] = v;
            rgba[i + 3] = (255.0 * coverage) as u8;
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE)
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;
    use tray_icon::menu::MenuId;
    use tray_icon::{dpi::PhysicalPosition, MouseButtonState, Rect};

    fn tray_id() -> tray_icon::TrayIconId {
        tray_icon::TrayIconId::new("coldsort-test")
    }

    #[test]
    fn clic_gauche_ouvre() {
        let ev = TrayIconEvent::Click {
            id: tray_id(),
            position: PhysicalPosition::new(10.0, 20.0),
            rect: Rect::default(),
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
        };
        assert_eq!(tray_event_action(&ev), Some(TrayAction::Show));
    }

    #[test]
    fn double_clic_gauche_ouvre() {
        let ev = TrayIconEvent::DoubleClick {
            id: tray_id(),
            position: PhysicalPosition::new(10.0, 20.0),
            rect: Rect::default(),
            button: MouseButton::Left,
        };
        assert_eq!(tray_event_action(&ev), Some(TrayAction::Show));
    }

    #[test]
    fn clic_droit_et_survol_ignores() {
        let droit = TrayIconEvent::Click {
            id: tray_id(),
            position: PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
            button: MouseButton::Right,
            button_state: MouseButtonState::Up,
        };
        assert_eq!(tray_event_action(&droit), None);

        let milieu = TrayIconEvent::Click {
            id: tray_id(),
            position: PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
            button: MouseButton::Middle,
            button_state: MouseButtonState::Up,
        };
        assert_eq!(tray_event_action(&milieu), None);

        let survol = TrayIconEvent::Enter {
            id: tray_id(),
            position: PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
        };
        assert_eq!(tray_event_action(&survol), None);

        let deplacement = TrayIconEvent::Move {
            id: tray_id(),
            position: PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
        };
        assert_eq!(tray_event_action(&deplacement), None);
    }

    #[test]
    fn menu_ouvrir_et_quitter() {
        let show = MenuId::new("show-id-xyz");
        let quit = MenuId::new("quit-id-xyz");
        let autre = MenuId::new("autre-id");

        assert_eq!(
            menu_event_action(&show, "show-id-xyz", "quit-id-xyz"),
            Some(TrayAction::Show)
        );
        assert_eq!(
            menu_event_action(&quit, "show-id-xyz", "quit-id-xyz"),
            Some(TrayAction::Quit)
        );
        assert_eq!(
            menu_event_action(&autre, "show-id-xyz", "quit-id-xyz"),
            None
        );
    }

    #[test]
    fn canal_local_transmet_les_actions() {
        // Le thread dédié pousse dans le canal local ; le thread UI draine
        // sans bloquer. On vérifie l'aller-retour complet du mécanisme.
        let (tx, rx) = mpsc::channel::<TrayAction>();
        let handle = thread::spawn(move || {
            let _ = tx.send(TrayAction::Show);
            let _ = tx.send(TrayAction::Quit);
            let _ = tx.send(TrayAction::Show);
        });
        handle.join().unwrap();
        assert_eq!(rx.try_recv().ok(), Some(TrayAction::Show));
        assert_eq!(rx.try_recv().ok(), Some(TrayAction::Quit));
        assert_eq!(rx.try_recv().ok(), Some(TrayAction::Show));
        assert_eq!(rx.try_recv().ok(), None);
    }

    #[test]
    fn l_icone_se_genere() {
        // app_icon ne doit pas paniquer et renvoyer une icône 64×64 valide.
        assert!(app_icon().is_ok());
    }
}

/// Point d'entrée de création côté application : construit le `TrayManager`
/// (icône + menu + thread de forwarding) et lui donne le `Context` egui pour
/// réveiller la boucle quand la fenêtre est cachée. Centralisé ici pour
/// garder `src/app.rs` inchangé quand le tray est désactivé (stub).
#[cfg(any(windows, target_os = "linux"))]
pub fn create_tray(ctx: eframe::egui::Context) -> Option<TrayManager> {
    TrayManager::new(Some(ctx))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn create_tray(_ctx: eframe::egui::Context) -> Option<TrayManager> {
    None
}
