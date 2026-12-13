use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Receiver;
use gpui::{
    App, Context, Entity, IntoElement, MouseButton, ParentElement, Render, Styled, Task, Window,
    WindowControlArea, div, prelude::*, px, rgb, size,
};
use xn_model::{AidaSensor, DisplayConfig, SystemSnapshot};

use crate::bar_spec::build_spec;
use crate::theme;

pub type OpenConfig = Arc<dyn Fn(&mut App) + Send + Sync>;

const POLL_INTERVAL: Duration = Duration::from_millis(120);
const BAR_HEIGHT: f32 = 44.0;

pub struct MonitorView {
    rx: Receiver<SystemSnapshot>,
    snapshot: Option<SystemSnapshot>,
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    open_config: OpenConfig,
    last_width: f32,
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
            _poll_task: poll_task,
        }
    }
}

impl Render for MonitorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config.read(cx).clone();
        let sensors = self.sensors.read(cx).clone();
        let spec = build_spec(&config, self.snapshot.as_ref(), &sensors);
        if (self.last_width - spec.width).abs() > 0.5 {
            self.last_width = spec.width;
            window.resize(size(px(spec.width), px(BAR_HEIGHT)));
        }

        let mut metrics = div().h_full().flex().flex_1().items_center().gap_3();
        if let Some(placeholder) = spec.placeholder.as_ref() {
            metrics = metrics.child(
                div()
                    .text_xs()
                    .text_color(rgb(placeholder.color))
                    .child(placeholder.text.clone()),
            );
        }
        for group in &spec.groups {
            let mut content = div()
                .w(px(group.width))
                .h_full()
                .flex()
                .items_center()
                .gap_2();
            if group.justify_between {
                content = content.justify_between();
            }
            if !group.label.is_empty() {
                content = content.child(
                    div()
                        .text_xs()
                        .text_color(theme::muted())
                        .child(group.label.clone()),
                );
            }
            for item in &group.items {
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

        div()
            .id("monitor-bar")
            .size_full()
            .flex()
            .items_center()
            .px_2()
            .bg(rgb(spec.background).alpha(0.9))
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
