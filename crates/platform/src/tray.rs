use crossbeam_channel::{Receiver, Sender, unbounded};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use std::sync::OnceLock;
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy)]
pub enum TrayAction {
    OpenConfig,
    Quit,
}

static TRAY_SIGNAL: OnceLock<(Sender<TrayAction>, Receiver<TrayAction>)> = OnceLock::new();

pub fn init() {
    let (tx, rx) = unbounded::<TrayAction>();
    TRAY_SIGNAL.set((tx, rx)).ok();

    TrayIconEvent::set_event_handler(Some(|event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            emit(TrayAction::OpenConfig);
        }
    }));

    let open_item = MenuItem::new("设置", true, None);
    let quit_item = MenuItem::new("退出", true, None);
    let menu = Menu::new();
    let _ = menu.append(&open_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let open_id = open_item.id().clone();
    let quit_id = quit_item.id().clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: muda::MenuEvent| {
        if event.id == open_id {
            emit(TrayAction::OpenConfig);
        } else if event.id == quit_id {
            emit(TrayAction::Quit);
        }
    })));

    let icon = TrayIconBuilder::new()
        .with_icon(make_icon())
        .with_tooltip("xn-monitor - 点击打开设置")
        .with_menu(Box::new(menu))
        .build()
        .ok();

    if let Some(icon) = icon {
        Box::leak(Box::new(icon));
    } else {
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
        MenuEvent::set_event_handler(None);
    }
}

pub fn take_action() -> Option<TrayAction> {
    TRAY_SIGNAL.get().and_then(|(_, rx)| rx.try_recv().ok())
}

fn emit(action: TrayAction) {
    if let Some((tx, _)) = TRAY_SIGNAL.get() {
        let _ = tx.send(action);
    }
}

fn make_icon() -> tray_icon::Icon {
    let size = 32u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let center = size / 2;
    for y in 0..size {
        for x in 0..size {
            let dx = x as i32 - center as i32;
            let dy = y as i32 - center as i32;
            if dx * dx + dy * dy <= 13 * 13 {
                rgba.extend_from_slice(&[64, 158, 255, 255]);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    tray_icon::Icon::from_rgba(rgba, size, size).expect("valid tray icon")
}
