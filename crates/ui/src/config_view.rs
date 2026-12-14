use gpui::{
    App, ClickEvent, Context, Entity, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};
use aida_hot::{builtin_keys_for_group, builtin_label};
use aida_model::{AidaSensor, DisplayConfig, MetricEntry, PanelId};

use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigTab {
    Network,
    Cpu,
    Memory,
    Gpu,
    Board,
}

impl ConfigTab {
    fn panel_id(self) -> PanelId {
        match self {
            ConfigTab::Network => PanelId::Network,
            ConfigTab::Cpu => PanelId::Cpu,
            ConfigTab::Memory => PanelId::Memory,
            ConfigTab::Gpu => PanelId::Gpu,
            ConfigTab::Board => PanelId::Board,
        }
    }
    fn label(self) -> &'static str { self.panel_id().label() }
    fn all() -> [ConfigTab; 5] {
        [ConfigTab::Network, ConfigTab::Cpu, ConfigTab::Memory, ConfigTab::Gpu, ConfigTab::Board]
    }
}

pub struct ConfigView {
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    draft: DisplayConfig,
    synced: DisplayConfig,
    tab: ConfigTab,
}

fn entry_from_sort_key(sort_key: &str) -> Option<MetricEntry> {
    if let Some(key) = sort_key.strip_prefix("builtin:") {
        Some(MetricEntry::Builtin { key: key.to_string() })
    } else if let Some(id) = sort_key.strip_prefix("aida:") {
        Some(MetricEntry::Aida { sensor_id: id.to_string() })
    } else {
        None
    }
}

fn aida_kind_label(kind: &str) -> &'static str {
    match kind {
        "temp" => "温度",
        "fan" => "风扇",
        "duty" => "占空比",
        "volt" => "电压",
        "curr" => "电流",
        "pwr" => "功耗",
        _ => "数值",
    }
}

/// AIDA 传感器可能重名（如 CPU 温度与 CPU 风扇都叫 CPU），追加类别以便区分
fn aida_display_label(sensor: &AidaSensor) -> String {
    format!("{}（{}）", sensor.label, aida_kind_label(&sensor.kind))
}

impl ConfigView {
    pub fn new(
        config: Entity<DisplayConfig>,
        sensors: Entity<Vec<AidaSensor>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let draft = config.read(cx).clone();
        cx.observe(&sensors, |_, _, cx| cx.notify()).detach();
        cx.observe(&config, |this, config, cx| {
            let current = config.read(cx).clone();
            if this.draft == this.synced { this.draft = current.clone(); }
            this.synced = current;
            cx.notify();
        })
        .detach();
        Self {
            config,
            sensors,
            synced: draft.clone(),
            draft,
            tab: ConfigTab::Cpu,
        }
    }

    fn entry_label(entry: &MetricEntry, sensors: &[AidaSensor]) -> String {
        match entry {
            MetricEntry::Builtin { key } => builtin_label(key).unwrap_or(key.as_str()).to_string(),
            MetricEntry::Aida { sensor_id } => sensors
                .iter().find(|s| &s.id == sensor_id)
                .map(aida_display_label)
                .unwrap_or_else(|| sensor_id.clone()),
        }
    }

    fn entry_sort_key(entry: &MetricEntry) -> String {
        match entry {
            MetricEntry::Builtin { key } => format!("builtin:{key}"),
            MetricEntry::Aida { sensor_id } => format!("aida:{sensor_id}"),
        }
    }

    // ── 左侧板块导航 ───────────────────────────────────────────────────
    fn nav_item(cx: &mut Context<Self>, idx: usize, tab: ConfigTab, active: bool) -> impl IntoElement + use<> {
        let id_str = format!("nav-{idx}");
        div()
            .id(id_str)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.tab = tab;
                cx.notify();
            }))
            .h(px(30.0)).px_2().rounded_md().flex().items_center()
            .cursor_pointer()
            .when(active, |s| s.bg(theme::card()).border_1().border_color(theme::accent()))
            .hover(|s| s.bg(theme::card()))
            .child(
                div()
                    .text_sm()
                    .text_color(if active { theme::accent() } else { theme::muted() })
                    .child(tab.label()),
            )
    }

    // ── 显示顺序行 ────────────────────────────────────────────────────
    fn order_row(
        cx: &mut Context<Self>, index: usize, total: usize, label: String, panel_id: PanelId,
    ) -> impl IntoElement + use<> {
        div()
            .h(px(30.0)).flex().items_center().gap_2().px_2()
            .rounded_md().bg(theme::card())
            .child(div().flex_1().text_sm().text_color(theme::text()).child(label))
            .child(Self::up_btn(cx, index, panel_id))
            .child(Self::down_btn(cx, index, total, panel_id))
            .child(Self::remove_btn(cx, index, panel_id))
    }

    fn up_btn(cx: &mut Context<Self>, index: usize, panel_id: PanelId) -> impl IntoElement + use<> {
        let id_str = format!("up-{}-{index:?}", panel_id as u8);
        div()
            .id(id_str)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if index > 0 {
                    let p = this.draft.panel_mut(panel_id);
                    p.entries.swap(index, index - 1);
                    cx.notify();
                }
            }))
            .text_xs()
            .text_color(if index > 0 { theme::muted() } else { theme::dim() })
            .cursor_pointer()
            .hover(|s| s.text_color(theme::accent()))
            .when(index == 0, |s| s.opacity(0.3))
            .child("上移")
    }

    fn down_btn(cx: &mut Context<Self>, index: usize, total: usize, panel_id: PanelId) -> impl IntoElement + use<> {
        let id_str = format!("dn-{}-{index:?}", panel_id as u8);
        div()
            .id(id_str)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if index < total - 1 {
                    let p = this.draft.panel_mut(panel_id);
                    p.entries.swap(index, index + 1);
                    cx.notify();
                }
            }))
            .text_xs()
            .text_color(if index < total - 1 { theme::muted() } else { theme::dim() })
            .cursor_pointer()
            .hover(|s| s.text_color(theme::accent()))
            .when(index == total - 1, |s| s.opacity(0.3))
            .child("下移")
    }

    fn remove_btn(cx: &mut Context<Self>, index: usize, panel_id: PanelId) -> impl IntoElement + use<> {
        let id_str = format!("rm-{}-{index:?}", panel_id as u8);
        div()
            .id(id_str)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let p = this.draft.panel_mut(panel_id);
                if index < p.entries.len() { p.entries.remove(index); }
                cx.notify();
            }))
            .text_sm()
            .text_color(theme::muted())
            .cursor_pointer()
            .hover(|s| s.text_color(theme::accent()))
            .child("×")
    }

    // ── 可选指标行：点 + 直接加入 ─────────────────────────────────────
    fn add_row(cx: &mut Context<Self>, sort_key: String, label: String, panel_id: PanelId) -> impl IntoElement + use<> {
        let id_str = format!("add-{}-{}", panel_id as u8, sort_key);
        div()
            .id(id_str)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(entry) = entry_from_sort_key(&sort_key) {
                    this.draft.panel_mut(panel_id).entries.push(entry);
                }
                cx.notify();
            }))
            .h(px(30.0)).flex().items_center().gap_2().px_2().rounded_md()
            .hover(|s| s.bg(theme::card()))
            .cursor_pointer()
            .child(div().flex_1().text_sm().text_color(theme::text()).child(label))
            .child(div().text_sm().text_color(theme::accent()).child("+"))
    }

    fn section_title(text: &'static str) -> impl IntoElement + use<> {
        div().text_xs().text_color(theme::dim()).pt_1().child(text)
    }

    fn pane_title(title: &'static str, meta: String) -> impl IntoElement + use<> {
        div()
            .flex().items_center().justify_between()
            .child(div().text_sm().text_color(theme::text()).child(title))
            .child(div().text_xs().text_color(theme::dim()).child(meta))
    }

    fn button<F: Fn(&mut Self, &mut Window, &mut App) + 'static>(
        cx: &mut Context<Self>, id: &'static str, label: &'static str, primary: bool, on_click: F,
    ) -> impl IntoElement + use<F> {
        div()
            .id(id).px_3().py_1().rounded_md().border_1()
            .border_color(if primary { theme::accent() } else { theme::border() })
            .bg(if primary { theme::accent() } else { theme::window() })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| { on_click(this, window, cx); }))
            .child(div().text_sm()
                .text_color(if primary { theme::text() } else { theme::muted() })
                .child(label))
    }
}

impl Render for ConfigView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel_id = self.tab.panel_id();
        let panel_cfg = self.draft.panel(panel_id).clone();
        let sensors = self.sensors.read(cx).clone();
        let total = panel_cfg.entries.len();

        // 左导航
        let mut nav_col = div().flex().flex_col().gap_1().w(px(84.0)).flex_none();
        for (i, tab) in ConfigTab::all().into_iter().enumerate() {
            nav_col = nav_col.child(Self::nav_item(cx, i, tab, tab == self.tab));
        }

        // 右栏 1：显示顺序
        let mut order_list = div().flex().flex_col().gap_1().w_full();
        if total == 0 {
            order_list = order_list.child(
                div().text_xs().text_color(theme::muted()).py_4()
                    .child("暂无标签，从右侧点击 + 添加"),
            );
        } else {
            for (i, entry) in panel_cfg.entries.iter().enumerate() {
                let label = Self::entry_label(entry, &sensors);
                order_list = order_list.child(Self::order_row(cx, i, total, label, panel_id));
            }
        }
        let order_pane = div().flex().flex_col().gap_2().flex_1().min_w(px(0.0))
            .child(Self::pane_title("显示顺序", format!("{total} 项")))
            .child(
                div().id("order-scroll").flex_1().min_h(px(0.0)).overflow_y_scroll()
                    .child(order_list),
            );

        // 右栏 2：可选指标
        let selected: std::collections::HashSet<String> =
            panel_cfg.entries.iter().map(Self::entry_sort_key).collect();

        let mut avail_body = div().flex().flex_col().gap_1().w_full();
        let mut avail_count = 0usize;

        let builtins: Vec<(&'static str, &'static str)> = builtin_keys_for_group(panel_id)
            .into_iter()
            .filter(|(k, _)| !selected.contains(&format!("builtin:{k}")))
            .collect();
        if !builtins.is_empty() {
            avail_body = avail_body.child(Self::section_title("内置指标"));
            for (k, l) in builtins {
                avail_count += 1;
                avail_body = avail_body.child(Self::add_row(cx, format!("builtin:{k}"), l.to_string(), panel_id));
            }
        }

        let aida_rows: Vec<(String, String)> = panel_id
            .aida_group()
            .map(|group| {
                sensors.iter()
                    .filter(|s| s.group == group)
                    .filter(|s| !selected.contains(&format!("aida:{}", s.id)))
                    .map(|s| (s.id.clone(), aida_display_label(s)))
                    .collect()
            })
            .unwrap_or_default();
        if !aida_rows.is_empty() {
            avail_body = avail_body.child(Self::section_title("AIDA 传感器"));
            for (id, label) in aida_rows {
                avail_count += 1;
                avail_body = avail_body.child(Self::add_row(cx, format!("aida:{id}"), label, panel_id));
            }
        }

        if avail_count == 0 {
            avail_body = avail_body.child(
                div().text_xs().text_color(theme::muted()).py_4()
                    .child("当前板块指标已全部添加"),
            );
        }

        let avail_pane = div().flex().flex_col().gap_2().flex_1().min_w(px(0.0))
            .child(Self::pane_title("可选指标", format!("{avail_count} 项")))
            .child(
                div().id("avail-scroll").flex_1().min_h(px(0.0)).overflow_y_scroll()
                    .child(avail_body),
            );

        div()
            .size_full().flex().flex_col().gap_3().p_3()
            .bg(theme::window()).text_color(theme::text())
            .child(div().text_base().text_color(theme::accent()).child("监控内容"))
            .child(
                div().flex().flex_1().min_h(px(0.0)).gap_4()
                    .child(nav_col)
                    .child(order_pane)
                    .child(avail_pane),
            )
            .child(
                div().flex().items_center().justify_between()
                    .child(div().text_xs().text_color(theme::dim()).child("提示：右键悬浮窗可重新打开此窗口"))
                    .child(div().flex().gap_2()
                        .child(Self::button(cx, "apply-config", "应用", true, |this, _, cx| {
                            let next = this.draft.clone();
                            this.config.update(cx, |config, cx| {
                                *config = next.clone();
                                config.save();
                                cx.notify();
                            });
                            this.synced = next;
                        }))
                        .child(Self::button(cx, "cancel-config", "取消", false, |_, window, _| window.remove_window()))
                        .child(Self::button(cx, "quit-config", "退出应用", false, |_, _, cx| cx.quit()))),
            )
    }
}
