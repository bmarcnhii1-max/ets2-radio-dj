// Иконка в системном трее: статус сервера, открыть/перезапуск/выход.
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayCmd {
    Show,
    OpenPanel,
    Restart,
    ToggleAutostart,
    Quit,
}

pub struct TrayHandle {
    pub icon: TrayIcon,
    pub autostart_item: CheckMenuItem,
    pub status_item: MenuItem,
}

/// Иконка рисуется кодом: тёмный квадрат + круг цвета статуса.
/// Зелёный — играет, жёлтый — поднимается, серый — выключено, красный — упало.
pub fn status_icon(color: [u8; 4]) -> Icon {
    const S: u32 = 32;
    let mut rgba = vec![0u8; (S * S * 4) as usize];
    for y in 0..S {
        for x in 0..S {
            let i = ((y * S + x) * 4) as usize;
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let d = (dx * dx + dy * dy).sqrt();
            let (r, g, b, a) = if d <= 12.0 {
                (color[0], color[1], color[2], 255)
            } else if d <= 14.0 {
                (0x14, 0x16, 0x19, 255)
            } else {
                (0, 0, 0, 0)
            };
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = a;
        }
    }
    // «Нота»: вертикальная стойка и флаг — читается в 16px
    for y in 11..22 {
        for x in 14..17 {
            let i = ((y * S + x) * 4) as usize;
            rgba[i] = 0x0E;
            rgba[i + 1] = 0x0F;
            rgba[i + 2] = 0x11;
        }
    }
    for y in 11..14 {
        for x in 15..21 {
            let i = ((y * S + x) * 4) as usize;
            rgba[i] = 0x0E;
            rgba[i + 1] = 0x0F;
            rgba[i + 2] = 0x11;
        }
    }
    Icon::from_rgba(rgba, S, S).expect("icon")
}

pub fn build(_app_dir: PathBuf, autostart: bool) -> Result<TrayHandle, String> {
    let menu = Menu::new();
    let status = MenuItem::new("Проверяю радио…", false, None);
    let open = MenuItem::new("Открыть панель", true, None);
    let restart = MenuItem::new("Перезапустить сервер", true, None);
    let auto = CheckMenuItem::new("Запускать с Windows", autostart, true, None);
    let quit = MenuItem::new("Выход", true, None);
    menu.append_items(&[
        &status,
        &PredefinedMenuItem::separator(),
        &open,
        &restart,
        &auto,
        &PredefinedMenuItem::separator(),
        &quit,
    ])
    .map_err(|e| format!("menu: {e}"))?;

    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("ETS2 Radio DJ")
        .with_icon(status_icon([0x9A, 0xA0, 0xA8, 255]))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| format!("tray: {e}"))?;

    let ids = (open.id().clone(), restart.id().clone(), auto.id().clone(), quit.id().clone());
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: tray_icon::MouseButton::Left, .. } = e {
            push_command(TrayCmd::Show);
        }
    }));
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == ids.0 {
            push_command(TrayCmd::OpenPanel);
        } else if e.id == ids.1 {
            push_command(TrayCmd::Restart);
        } else if e.id == ids.2 {
            push_command(TrayCmd::ToggleAutostart);
        } else if e.id == ids.3 {
            push_command(TrayCmd::Quit);
        }
    }));

    Ok(TrayHandle { icon, autostart_item: auto, status_item: status })
}

// Канал создаётся до трея: обработчики используют глобальную ссылку.
static APP_TX: std::sync::OnceLock<Sender<TrayCmd>> = std::sync::OnceLock::new();
static CMD_QUEUE: std::sync::OnceLock<Mutex<VecDeque<TrayCmd>>> = std::sync::OnceLock::new();

pub fn init_channel(tx: Sender<TrayCmd>) {
    let _ = APP_TX.set(tx);
}

/// Команда из меню/клика трея, ожидающая обработки (потокобезопасно).
pub fn take_command() -> Option<TrayCmd> {
    let q = CMD_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()));
    q.lock().ok().and_then(|mut q| q.pop_front())
}

pub fn push_command(cmd: TrayCmd) {
    let q = CMD_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut q) = q.lock() {
        q.push_back(cmd);
    }
}
