use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Receiver;
use gpui::{
    App, Context, Entity, IntoElement, MouseButton, ParentElement, Pixels, Render, Styled, Task,
    Window, WindowControlArea, div, prelude::*, px, rgb, size,
};
use raw_window_handle::HasWindowHandle as _;
use xn_model::{AidaSensor, DisplayConfig, SystemSnapshot};

use crate::bar_spec::build_spec;
use crate::theme;

pub type OpenConfig = Arc<dyn Fn(&mut App) + Send + Sync>;

const POLL_INTERVAL: Duration = Duration::from_millis(120);
const BAR_HEIGHT: f32 = 44.0;
/// 悬浮窗初始停靠位置距屏幕顶部（可用区）的间距，仿灵动岛
const BAR_TOP_MARGIN: f32 = 8.0;
/// 判定用户是否手动拖动过悬浮窗的位置误差
const ANCHOR_TOLERANCE: f32 = 2.0;

/// 悬浮窗的顶部居中锚点状态
enum BarAnchor {
    /// 尚未完成首次定位
    Pending,
    /// 仍停靠在顶部居中位置，内容宽度变化时跟随重新居中
    Anchored {
        /// 最近一次设置的客户区左上角（物理像素）
        origin: (i32, i32),
    },
    /// 用户已手动拖动，不再自动定位
    Detached,
}

pub struct MonitorView {
    rx: Receiver<SystemSnapshot>,
    snapshot: Option<SystemSnapshot>,
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    open_config: OpenConfig,
    last_width: f32,
    anchor: BarAnchor,
    _poll_task: Task<()>,
}

impl MonitorView {
    pub fn new(
        rx: Receiver<SystemSnapshot>,
        config: Entity<DisplayConfig>,
        sensors: Entity<Vec<AidaSensor>>,
        open_config: OpenConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&config, |_, _, cx| cx.notify()).detach();

        let poll_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                let alive = this
                    .update(cx, |this, cx| {
                        let mut changed = false;
                        while let Ok(snapshot) = this.rx.try_recv() {
                            this.sensors.update(cx, |sensors, cx| {
                                *sensors = snapshot.hardware.aida_sensors.clone();
                                cx.notify();
                            });
                            this.snapshot = Some(snapshot);
                            changed = true;
                        }
                        if changed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });

        Self {
            rx,
            snapshot: None,
            config,
            sensors,
            open_config,
            last_width: 0.0,
            anchor: BarAnchor::Pending,
            _poll_task: poll_task,
        }
    }

    /// 让悬浮窗停靠在屏幕顶部的水平中央；用户拖动过之后不再干预。
    fn sync_anchor(&mut self, window: &mut Window, cx: &App, bar_width: f32) {
        if matches!(self.anchor, BarAnchor::Detached) {
            return;
        }
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let raw = handle.as_raw();
        let Some(current) = xn_platform::client_origin(raw) else {
            return;
        };
        let scale = window.scale_factor();

        if let BarAnchor::Anchored { origin } = self.anchor {
            let tolerance = (ANCHOR_TOLERANCE * scale) as i32;
            if (current.0 - origin.0).abs() > tolerance || (current.1 - origin.1).abs() > tolerance
            {
                self.anchor = BarAnchor::Detached;
                return;
            }
        }

        let Some(display) = window.display(cx) else {
            return;
        };
        let area = display.visible_bounds();
        let target_x = f32::from(area.origin.x + (area.size.width - px(bar_width)) / 2.0);
        let target_y = f32::from(area.origin.y + px(BAR_TOP_MARGIN));
        let target = (
            (target_x * scale).round() as i32,
            (target_y * scale).round() as i32,
        );

        if xn_platform::move_window_by(raw, target.0 - current.0, target.1 - current.1) {
            self.anchor = BarAnchor::Anchored { origin: target };
        }
    }
}

impl Render for MonitorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config.read(cx).clone();
        let sensors = self.sensors.read(cx).clone();
        let spec = build_spec(&config, self.snapshot.as_ref(), &sensors);

        let label_size = px(12.0);
        let item_size = px(14.0);

        let mut metrics = div().h_full().flex().items_center().gap_3();
        let mut content_width = 0.0f32;

        if let Some(placeholder) = spec.placeholder.as_ref() {
            content_width += measure_line(window, &placeholder.text, label_size);
            metrics = metrics.child(
                div()
                    .text_xs()
                    .text_color(rgb(placeholder.color))
                    .child(placeholder.text.clone()),
            );
        } else {
            for (gi, group) in spec.groups.iter().enumerate() {
                if gi > 0 {
                    content_width += 12.0;
                }
                let mut content = div().h_full().flex().items_center().gap_2();
                let mut parts = 0usize;
                if !group.label.is_empty() {
                    if parts > 0 {
                        content_width += 8.0;
                    }
                    content_width += measure_line(window, &group.label, label_size);
                    parts += 1;
                    content = content.child(
                        div()
                            .text_xs()
                            .text_color(theme::muted())
                            .child(group.label.clone()),
                    );
                }
                for item in &group.items {
                    if parts > 0 {
                        content_width += 8.0;
                    }
                    content_width += measure_line(window, &item.text, item_size);
                    parts += 1;
                    content = content.child(
                        div()
                            .text_sm()
                            .text_color(rgb(item.color))
                            .whitespace_nowrap()
                            .child(item.text.clone()),
                    );
                }
                metrics = metrics.child(content);
            }
        }

        // 窗口宽度贴合内容：内容宽 + 左右 padding 16 + 边框 2 + 余量
        let bar_width = (content_width + 24.0).max(120.0);
        if (self.last_width - bar_width).abs() > 0.5 {
            self.last_width = bar_width;
            window.resize(size(px(bar_width), px(BAR_HEIGHT)));
            self.sync_anchor(window, cx, bar_width);
        }

        div()
            .id("monitor-bar")
            .size_full()
            .flex()
            .items_center()
            .px_2()
            .bg(rgb(spec.background).alpha(0.9))
            .border_1()
            .border_color(rgb(0xffffff).alpha(0.18))
            .rounded_md()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    window.activate_window();
                    (this.open_config)(cx);
                }),
            )
            .window_control_area(WindowControlArea::Drag)
            .child(metrics)
    }
}

/// 按当前字体测量一行文本的像素宽度，用于让窗口宽度贴合内容
fn measure_line(window: &Window, text: &str, font_size: Pixels) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let style = window.text_style();
    let run = style.to_run(text.len());
    let layout = window
        .text_system()
        .layout_line(text, font_size, &[run], None);
    f32::from(layout.width)
}
