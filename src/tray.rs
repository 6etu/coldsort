//! Icône dans la barre des tâches (tray) avec un menu minimal.

#[cfg(any(windows, target_os = "linux"))]
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
#[cfg(any(windows, target_os = "linux"))]
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Quit,
}

#[cfg(any(windows, target_os = "linux"))]
pub struct TrayManager {
    #[allow(dead_code)]
    tray: TrayIcon,
    tray_rx: tray_icon::TrayIconEventReceiver,
    menu_rx: tray_icon::menu::MenuEventReceiver,
    show_id: tray_icon::menu::MenuId,
    quit_id: tray_icon::menu::MenuId,
}

#[cfg(any(windows, target_os = "linux"))]
impl TrayManager {
    pub fn new() -> Option<Self> {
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
        Some(Self {
            tray,
            tray_rx: TrayIconEvent::receiver().clone(),
            menu_rx: MenuEvent::receiver().clone(),
            show_id,
            quit_id,
        })
    }

    pub fn poll(&mut self) -> Option<TrayAction> {
        while let Ok(ev) = self.tray_rx.try_recv() {
            if matches!(
                ev,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    ..
                }
            ) {
                return Some(TrayAction::Show);
            }
        }
        while let Ok(ev) = self.menu_rx.try_recv() {
            if ev.id == self.show_id {
                return Some(TrayAction::Show);
            }
            if ev.id == self.quit_id {
                return Some(TrayAction::Quit);
            }
        }
        None
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub struct TrayManager;

#[cfg(not(any(windows, target_os = "linux")))]
impl TrayManager {
    pub fn new() -> Option<Self> {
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
