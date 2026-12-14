use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Receiver;
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, MouseButton, ParentElement, Pixels, Render,
    Styled, Task, Window, div, prelude::*, px, rgb, size,
};
use raw_window_handle::HasWindowHandle as _;
use aida_model::{AidaSensor, DisplayConfig, PanelId, PanelTarget, SystemSnapshot, colors};

use crate::bar_spec::build_spec;
use crate::theme;

pub type OpenConfig = Arc<dyn Fn(&mut App) + Send + Sync>;

const POLL_INTERVAL: Duration = Duration::from_millis(120);
const BAR_HEIGHT: f32 = 44.0;
/// 悬浮窗初始停靠位置距屏幕顶部（可用区）的间距，仿灵动岛
const BAR_TOP_MARGIN: f32 = 8.0;
/// 判定用户是否手动拖动过悬浮窗的位置误差
const ANCHOR_TOLERANCE: f32 = 2.0;
const BAR_BORDER: f32 = 1.0;
const BAR_PADDING_X: f32 = 8.0;
const GROUP_GAP: f32 = 12.0;
const ITEM_GAP: f32 = 8.0;
/// 可点击指标左右各留出的命中区域
const HIT_PADDING_X: f32 = 4.0;
const PANEL_GAP: f32 = 8.0;
const PANEL_TOP: f32 = BAR_HEIGHT + PANEL_GAP;
const PANEL_PADDING: f32 = 8.0;
const PANEL_BORDER: f32 = 1.0;
const PANEL_HEADER_HEIGHT: f32 = 18.0;
const PANEL_ROW_HEIGHT: f32 = 20.0;
const PANEL_BLOCK_GAP: f32 = 4.0;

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

/// 展开面板中的一组数据（性能核 / 能效核）
struct PanelBlock {
    header: &'static str,
    rows: Vec<(String, u32)>,
}

/// 一个展开面板的尺寸与内容
struct PanelLayout {
    left: f32,
    width: f32,
    height: f32,
    blocks: Vec<PanelBlock>,
    empty: bool,
}

pub struct MonitorView {
    rx: Receiver<SystemSnapshot>,
    snapshot: Option<SystemSnapshot>,
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    open_config: OpenConfig,
    open_panels: HashSet<PanelTarget>,
    last_width: f32,
    last_height: f32,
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
            open_panels: HashSet::new(),
            last_width: 0.0,
            last_height: BAR_HEIGHT,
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
        let Some(current) = aida_platform::client_origin(raw) else {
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

        if aida_platform::move_window_by(raw, target.0 - current.0, target.1 - current.1) {
            self.anchor = BarAnchor::Anchored { origin: target };
        }
    }

    fn toggle_panel(&mut self, target: PanelTarget, cx: &mut Context<Self>) {
        if self.open_panels.remove(&target) {
            cx.notify();
            return;
        }
        // 下拉数据只认 AIDA64，取不到数据时点击不响应
        if !self.panel_has_data(target) {
            return;
        }
        self.open_panels.insert(target);
        cx.notify();
    }

    /// 下拉面板是否有可展示的 AIDA64 数据
    fn panel_has_data(&self, target: PanelTarget) -> bool {
        let Some(cpu) = self.snapshot.as_ref().map(|snapshot| &snapshot.cpu) else {
            return false;
        };
        match target {
            PanelTarget::CpuTemperatures => {
                !cpu.performance_temperatures.is_empty() || !cpu.efficiency_temperatures.is_empty()
            }
            PanelTarget::PerformanceFrequencies => !cpu.performance_frequencies_mhz.is_empty(),
            PanelTarget::EfficiencyFrequencies => !cpu.efficiency_frequencies_mhz.is_empty(),
        }
    }

    /// 按当前快照组装一个展开面板：宽度贴合数值，高度贴合行数。
    fn panel_for(&self, target: PanelTarget, left: f32, window: &Window) -> PanelLayout {
        let header_size = px(12.0);
        let value_size = px(14.0);
        let mut blocks: Vec<PanelBlock> = Vec::new();

        if let Some(cpu) = self.snapshot.as_ref().map(|snapshot| &snapshot.cpu) {
            match target {
                PanelTarget::CpuTemperatures => {
                    let performance = Self::temperature_rows(&cpu.performance_temperatures);
                    let efficiency = Self::temperature_rows(&cpu.efficiency_temperatures);
                    if !performance.is_empty() {
                        blocks.push(PanelBlock {
                            header: "P",
                            rows: performance,
                        });
                    }
                    if !efficiency.is_empty() {
                        blocks.push(PanelBlock {
                            header: "E",
                            rows: efficiency,
                        });
                    }
                }
                PanelTarget::PerformanceFrequencies => {
                    let rows = Self::frequency_rows(&cpu.performance_frequencies_mhz);
                    if !rows.is_empty() {
                        blocks.push(PanelBlock { header: "P", rows });
                    }
                }
                PanelTarget::EfficiencyFrequencies => {
                    let rows = Self::frequency_rows(&cpu.efficiency_frequencies_mhz);
                    if !rows.is_empty() {
                        blocks.push(PanelBlock { header: "E", rows });
                    }
                }
            }
        }

        let empty = blocks.is_empty();
        let mut max_width = if empty {
            measure_line(window, "--", header_size)
        } else {
            0.0
        };
        for block in &blocks {
            max_width = max_width.max(measure_line(window, block.header, header_size));
            for (text, _) in &block.rows {
                max_width = max_width.max(measure_line(window, text, value_size));
            }
        }
        let width = max_width + PANEL_PADDING * 2.0 + PANEL_BORDER * 2.0;

        let mut height = PANEL_PADDING * 2.0 + PANEL_BORDER * 2.0;
        if empty {
            height += PANEL_ROW_HEIGHT;
        } else {
            for (index, block) in blocks.iter().enumerate() {
                if index > 0 {
                    height += PANEL_BLOCK_GAP;
                }
                height += PANEL_HEADER_HEIGHT
                    + PANEL_BLOCK_GAP
                    + block.rows.len() as f32 * PANEL_ROW_HEIGHT;
            }
        }

        PanelLayout {
            left,
            width,
            height,
            blocks,
            empty,
        }
    }

    fn panel_element(layout: &PanelLayout) -> AnyElement {
        let mut body = div().flex().flex_col();
        if layout.empty {
            body = body.child(
                div().h(px(PANEL_ROW_HEIGHT)).flex().items_center().child(
                    div()
                        .text_xs()
                        .text_color(theme::dim())
                        .child("--"),
                ),
            );
        } else {
            for (index, block) in layout.blocks.iter().enumerate() {
                body = body.child(
                    div()
                        .h(px(PANEL_HEADER_HEIGHT))
                        .flex()
                        .items_center()
                        .mb(px(PANEL_BLOCK_GAP))
                        .when(index > 0, |style| style.mt(px(PANEL_BLOCK_GAP)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(colors::LABEL))
                                .child(block.header),
                        ),
                );
                for (text, color) in &block.rows {
                    body = body.child(
                        div().h(px(PANEL_ROW_HEIGHT)).flex().items_center().child(
                            div()
                                .text_sm()
                                .text_color(rgb(*color))
                                .whitespace_nowrap()
                                .child(text.clone()),
                        ),
                    );
                }
            }
        }

        div()
            .absolute()
            .left(px(layout.left))
            .top(px(PANEL_TOP))
            .w(px(layout.width))
            .h(px(layout.height))
            .p(px(PANEL_PADDING))
            .flex()
            .flex_col()
            .rounded_xl()
            .bg(rgb(colors::OVERLAY).alpha(0.94))
            .border_1()
            .border_color(rgb(0xffffff).alpha(0.18))
            .overflow_hidden()
            .child(body)
            .into_any_element()
    }

    fn temperature_rows(values: &[f32]) -> Vec<(String, u32)> {
        values
            .iter()
            .map(|value| {
                if *value > 0.0 {
                    (format!("{value:.0}"), aida_hot::temp_color(Some(*value), colors::TEMP))
                } else {
                    ("--".to_string(), colors::DIM)
                }
            })
            .collect()
    }

    fn frequency_rows(values: &[f32]) -> Vec<(String, u32)> {
        values
            .iter()
            .map(|value| {
                if *value > 0.0 {
                    (format!("{value:.0}"), colors::FREQUENCY)
                } else {
                    ("--".to_string(), colors::DIM)
                }
            })
            .collect()
    }
}

impl Render for MonitorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config.read(cx).clone();
        let sensors = self.sensors.read(cx).clone();
        let spec = build_spec(&config, self.snapshot.as_ref(), &sensors);

        let label_size = px(12.0);
        let item_size = px(14.0);
        // 网速（箭头 + 数值 + 单位）按 formatter 能产出的最长形态预留固定槽位，
        // 这样数值位数变化只会影响槽内文字，不会改变窗口宽度
        let speed_slot = ["↓", "↑"]
            .into_iter()
            .flat_map(|arrow| ["1023K", "1023M", "1023G"].map(|value| format!("{arrow} {value}")))
            .map(|text| measure_line(window, &text, item_size))
            .fold(0.0f32, f32::max);

        let mut metrics = div().h_full().flex().items_center().gap_3();
        let mut cursor = BAR_BORDER + BAR_PADDING_X;
        let mut triggers: Vec<(PanelTarget, f32)> = Vec::new();

        if let Some(placeholder) = spec.placeholder.as_ref() {
            cursor += measure_line(window, &placeholder.text, label_size);
            metrics = metrics.child(
                div()
                    .text_xs()
                    .text_color(rgb(placeholder.color))
                    .child(placeholder.text.clone()),
            );
        } else {
            for (gi, group) in spec.groups.iter().enumerate() {
                if gi > 0 {
                    cursor += GROUP_GAP;
                }
                let mut content = div().h_full().flex().items_center();
                let item_gap = if group.panel == PanelId::Network {
                    4.0
                } else {
                    ITEM_GAP
                };
                content = if group.panel == PanelId::Network {
                    content.gap_1()
                } else {
                    content.gap_2()
                };
                let mut parts = 0usize;
                if !group.label.is_empty() {
                    if parts > 0 {
                        cursor += item_gap;
                    }
                    cursor += measure_line(window, &group.label, label_size);
                    parts += 1;
                    content = content.child(
                        div()
                            .text_xs()
                            .text_color(rgb(colors::LABEL))
                            .child(group.label.clone()),
                    );
                }
                for (ii, item) in group.items.iter().enumerate() {
                    if parts > 0 {
                        cursor += item_gap;
                    }
                    let measured = measure_line(window, &item.text, item_size);
                    let target = group
                        .actions
                        .iter()
                        .find(|(index, _)| *index == ii)
                        .map(|(_, target)| *target);
                    match target {
                        Some(target) => {
                            triggers.push((target, cursor));
                            let open = self.open_panels.contains(&target);
                            content = content.child(
                                div()
                                    .id(format!("bar-hit-{gi}-{ii}"))
                                    .h(px(26.0))
                                    .flex()
                                    .items_center()
                                    .px(px(HIT_PADDING_X))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .when(open, |style| style.bg(rgb(0xffffff).alpha(0.12)))
                                    .hover(|style| style.bg(rgb(0xffffff).alpha(0.07)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_panel(target, cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(item.color))
                                            .whitespace_nowrap()
                                            .child(item.text.clone()),
                                    ),
                            );
                            cursor += measured + HIT_PADDING_X * 2.0;
                        }
                        None if group.panel == PanelId::Network => {
                            // 箭头固定在槽位左侧，数值+单位作为一体靠右，中间留空：
                            // 数字位数变化只会占用中间空白，不改变整体宽度
                            let (icon, value) = item
                                .text
                                .split_once(' ')
                                .unwrap_or((item.text.as_str(), ""));
                            content = content.child(
                                div()
                                    .w(px(speed_slot))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(item.color))
                                            .whitespace_nowrap()
                                            .child(icon.to_string()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(item.color))
                                            .whitespace_nowrap()
                                            .child(value.to_string()),
                                    ),
                            );
                            cursor += speed_slot;
                        }
                        None => {
                            content = content.child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(item.color))
                                    .whitespace_nowrap()
                                    .child(item.text.clone()),
                            );
                            cursor += measured;
                        }
                    }
                    parts += 1;
                }
                metrics = metrics.child(content);
            }
        }

        // 窗口宽度贴合长条内容：内容宽 + 左右 padding 16 + 边框 2 + 余量；
        // 取整到 1px，避免亚像素宽度在跟随居中时产生细微抖动
        let content_width = cursor - (BAR_BORDER + BAR_PADDING_X);
        let bar_width = (content_width + 24.0).max(120.0).ceil();

        let mut panel_elements: Vec<AnyElement> = Vec::new();
        let mut panel_bottom = 0.0f32;
        for (target, left) in triggers {
            if !self.open_panels.contains(&target) || !self.panel_has_data(target) {
                continue;
            }
            let layout = self.panel_for(target, left, window);
            panel_bottom = panel_bottom.max(PANEL_TOP + layout.height);
            panel_elements.push(Self::panel_element(&layout));
        }

        let window_height = panel_bottom.max(BAR_HEIGHT);
        if (self.last_width - bar_width).abs() > 0.5
            || (self.last_height - window_height).abs() > 0.5
        {
            self.last_width = bar_width;
            self.last_height = window_height;
            window.resize(size(px(bar_width), px(window_height)));
            self.sync_anchor(window, cx, bar_width);
        }

        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("monitor-bar")
                    .h(px(BAR_HEIGHT))
                    .flex()
                    .items_center()
                    .px_2()
                    .bg(rgb(spec.background).alpha(0.9))
                    .border_1()
                    .border_color(rgb(0xffffff).alpha(0.18))
                    .rounded_md()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, window, _| {
                            if let Ok(handle) = window.window_handle() {
                                aida_platform::begin_window_drag(handle.as_raw());
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, window, cx| {
                            window.activate_window();
                            (this.open_config)(cx);
                        }),
                    )
                    .child(metrics),
            )
            .children(panel_elements)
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
