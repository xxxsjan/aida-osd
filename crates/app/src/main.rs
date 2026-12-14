#![cfg_attr(feature = "no-console", windows_subsystem = "windows")]

use std::ffi::OsStr;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use aida_core::{AdapterSelection, Collector};
use aida_model::{AidaSensor, DisplayConfig, SystemSnapshot};
use aida_platform::{TrayAction, set_topmost, suppress_frame_paint, tray};
use aida_ui::{ConfigView, MonitorView, OpenConfig};
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, TaskExt, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point, px, size,
};
use gpui_platform::application;
use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, new_debouncer};
use raw_window_handle::HasWindowHandle as _;

#[derive(Default)]
struct WindowRegistry {
    config: Option<AnyWindowHandle>,
}

fn main() {
    application().run(|cx: &mut App| {
        tray::init();

        let config = cx.new(|_| DisplayConfig::load());
        let first_run = !DisplayConfig::path().exists();
        let sensors = cx.new(|_| Vec::<AidaSensor>::new());
        let windows = cx.new(|_| WindowRegistry::default());
        let open_config = make_open_config(config.clone(), sensors.clone(), windows);

        let (reload_tx, reload_rx) = unbounded::<()>();
        spawn_config_watcher(reload_tx);
        spawn_config_reload(config.clone(), reload_rx, cx);

        let (tx, rx) = bounded::<SystemSnapshot>(2);
        thread::spawn(move || sampling_loop(tx));

        let opening = cx.open_window(monitor_options(cx), {
            let config = config.clone();
            let sensors = sensors.clone();
            let open_config = open_config.clone();
            move |_, cx| {
                cx.new(|cx| {
                    MonitorView::new(
                        rx.clone(),
                        config.clone(),
                        sensors.clone(),
                        open_config.clone(),
                        cx,
                    )
                })
            }
        });
        cx.spawn(async move |cx| {
            let handle = opening.await?;
            handle.update(cx, |_, window, _| {
                if let Ok(handle) = window.window_handle() {
                    suppress_frame_paint(handle.as_raw());
                    set_topmost(handle.as_raw());
                }
            })?;
            Ok::<_, anyhow::Error>(())
        })
        .detach_and_log_err(cx);

        let tray_open_config = open_config.clone();
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                cx.update(|cx| match tray::take_action() {
                    Some(TrayAction::OpenConfig) => tray_open_config(cx),
                    Some(TrayAction::Quit) => cx.quit(),
                    None => {}
                });
            }
        })
        .detach();

        if first_run {
            open_config(cx);
        }

        cx.activate(true);
    });
}

fn sampling_loop(tx: crossbeam_channel::Sender<SystemSnapshot>) {
    let mut collector = Collector::new(AdapterSelection::Auto);
    loop {
        if let Ok(snapshot) = collector.collect() {
            let _ = tx.try_send(snapshot);
        }
        thread::sleep(Duration::from_secs(1));
    }
}

fn spawn_config_watcher(tx: Sender<()>) {
    thread::spawn(move || {
        let Some(dir) = DisplayConfig::path()
            .parent()
            .map(|parent| parent.to_path_buf())
        else {
            return;
        };
        let mut debouncer = match new_debouncer(
            Duration::from_millis(300),
            move |result: DebounceEventResult| {
                let touched = match result {
                    Ok(DebouncedEventBatch::Events(events)) => events
                        .iter()
                        .any(|event| event.path.file_name() == Some(OsStr::new("config.json"))),
                    Ok(DebouncedEventBatch::Rescan) => true,
                    Ok(_) => false,
                    Err(_) => false,
                };
                if touched {
                    let _ = tx.try_send(());
                }
            },
        ) {
            Ok(debouncer) => debouncer,
            Err(_) => return,
        };
        if debouncer
            .watcher()
            .watch(&dir, RecursiveMode::NonRecursive)
            .is_err()
        {
            return;
        }
        loop {
            thread::park();
        }
    });
}

fn spawn_config_reload(config: Entity<DisplayConfig>, reload_rx: Receiver<()>, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let mut dirty = false;
            while reload_rx.try_recv().is_ok() {
                dirty = true;
            }
            if !dirty {
                continue;
            }
            cx.update(|cx| {
                let next = DisplayConfig::load();
                config.update(cx, |config, cx| {
                    if *config != next {
                        *config = next;
                        cx.notify();
                    }
                });
            });
        }
    })
    .detach();
}

fn make_open_config(
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    windows: Entity<WindowRegistry>,
) -> OpenConfig {
    Arc::new(move |cx: &mut App| {
        if let Some(handle) = windows.read(cx).config {
            let activated = handle
                .update(cx, |_, window, _| {
                    window.activate_window();
                })
                .is_ok();
            if activated {
                return;
            }
        }

        let view_config = config.clone();
        let view_sensors = sensors.clone();
        let opening = cx.open_window(config_options(cx), move |_, cx| {
            cx.new(|cx| ConfigView::new(view_config.clone(), view_sensors.clone(), cx))
        });
        let registry = windows.clone();
        cx.spawn(async move |cx| {
            let handle = opening.await?;
            registry.update(cx, |windows, _| {
                windows.config = Some(handle.into());
            });
            handle.update(cx, |_, window, _| window.activate_window())?;
            Ok::<_, anyhow::Error>(())
        })
        .detach_and_log_err(cx);
    })
}

fn monitor_options(cx: &App) -> WindowOptions {
    let width = px(640.0);
    let height = px(44.0);
    let margin = px(8.0);
    // 初始停靠在屏幕顶部水平中央，仿灵动岛；实际宽度在首帧渲染后由内容决定
    let bounds = cx
        .primary_display()
        .map(|display| {
            let area = display.visible_bounds();
            Bounds {
                origin: point(
                    area.origin.x + (area.size.width - width) / 2.0,
                    area.origin.y + margin,
                ),
                size: size(width, height),
            }
        })
        .unwrap_or(Bounds {
            origin: point(px(100.0), px(100.0)),
            size: size(width, height),
        });
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("aida-osd".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        focus: false,
        ..Default::default()
    }
}

fn config_options(cx: &App) -> WindowOptions {
    let width = px(720.0);
    let height = px(440.0);
    // 打开时水平居中，上边缘对齐屏幕垂直中线
    let bounds = cx
        .primary_display()
        .map(|display| {
            let area = display.visible_bounds();
            Bounds {
                origin: point(
                    area.origin.x + (area.size.width - width) / 2.0,
                    area.origin.y + area.size.height / 2.0,
                ),
                size: size(width, height),
            }
        })
        .unwrap_or(Bounds {
            origin: point(px(400.0), px(140.0)),
            size: size(width, height),
        });
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("悬浮窗显示设置".into()),
            appears_transparent: false,
            ..Default::default()
        }),
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}
