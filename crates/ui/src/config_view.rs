use gpui::{
    App, ClickEvent, Context, Entity, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};
use xn_hot::{builtin_keys_for_group, builtin_label};
use xn_model::{AidaSensor, DisplayConfig, MetricEntry, PanelId};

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
    fn all() -> [ConfigTab; 5] { [ConfigTab::Network, ConfigTab::Cpu, ConfigTab::Memory, ConfigTab::Gpu, ConfigTab::Board] }
}

pub struct ConfigView {
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    draft: DisplayConfig,
    synced: DisplayConfig,
    tab: ConfigTab,
    picker_open: bool,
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
            picker_open: false,
        }
    }

    fn entry_label(entry: &MetricEntry, sensors: &[AidaSensor]) -> String {
        match entry {
            MetricEntry::Builtin { key } => builtin_label(key).unwrap_or(key.as_str()).to_string(),
            MetricEntry::Aida { sensor_id } => sensors
                .iter().find(|s| &s.id == sensor_id)
                .map(|s| s.label.clone())
                .unwrap_or_else(|| sensor_id.clone()),
        }
    }

    fn entry_sort_key(entry: &MetricEntry) -> String {
        match entry {
            MetricEntry::Builtin { key } => format!("builtin:{key}"),
            MetricEntry::Aida { sensor_id } => format!("aida:{sensor_id}"),
        }
    }

    // ── 可点击元素全部做成 ConfigView 方法，div 作为函数直接返回值 ──────

    fn tab_button(cx: &mut Context<Self>, id: &'static str, tab: ConfigTab) -> impl IntoElement + use<> {
        let active = cx.entity().read(cx).tab == tab;
        let label = tab.label();
        div()
            .id(id)
            .h(px(36.0))
            .px_3().flex().flex_col().justify_end()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.tab = tab;
                this.picker_open = false;
                cx.notify();
            }))
            .child(div().mb_2().text_sm()
                .text_color(if active { theme::accent() } else { theme::muted() })
                .child(label))
            .child(div().h(px(2.0)).w_full()
                .bg(if active { theme::accent() } else { theme::window().alpha(0.0) }))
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

    // ▲ 按钮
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
            .text_color(if index > 0 { theme::text() } else { theme::muted() })
            .cursor_pointer()
            .when(index == 0, |s| s.opacity(0.3))
            .child("▲")
    }

    // ▼ 按钮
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
            .text_color(if index < total - 1 { theme::text() } else { theme::muted() })
            .cursor_pointer()
            .when(index == total - 1, |s| s.opacity(0.3))
            .child("▼")
    }

    // × 按钮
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

    // picker 里单个可选指标
    fn picker_option(cx: &mut Context<Self>, sort_key: String, label: String, panel_id: PanelId) -> impl IntoElement + use<> {
        let id_str = format!("po-{}-{}", panel_id as u8, sort_key);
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
            .child(div().text_sm().text_color(theme::text()).child(label))
    }

    // picker 取消按钮
    fn picker_cancel(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("picker-cancel").px_3().py_1().rounded_md().border_1()
            .border_color(theme::border()).bg(theme::window())
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.picker_open = false;
                cx.notify();
            }))
            .child(div().text_sm().text_color(theme::muted()).child("取消"))
    }

    // picker 全部添加按钮
    fn picker_add_all(cx: &mut Context<Self>, available: Vec<(String, String)>, panel_id: PanelId) -> impl IntoElement + use<> {
        let count = available.len();
        div()
            .id("picker-add-all").px_3().py_1().rounded_md().border_1()
            .border_color(theme::accent()).bg(theme::accent())
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let p = this.draft.panel_mut(panel_id);
                for (sort_key, _) in &available {
                    if let Some(entry) = entry_from_sort_key(sort_key) {
                        p.entries.push(entry);
                    }
                }
                this.picker_open = false;
                cx.notify();
            }))
            .child(div().text_sm().text_color(theme::text()).child(format!("全部添加 ({count})")))
    }

    // "+" 添加指标按钮
    fn add_toggle(cx: &mut Context<Self>, open: bool) -> impl IntoElement + use<> {
        div()
            .id("add-toggle")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.picker_open = !this.picker_open;
                cx.notify();
            }))
            .h(px(32.0)).flex().items_center().justify_center()
            .rounded_md().border_1().border_color(theme::border()).border_dashed()
            .cursor_pointer()
            .hover(|s| s.border_color(theme::accent()))
            .child(div().text_sm().text_color(theme::muted())
                .child(if open { "关闭" } else { "+ 添加指标" }))
    }

    // 单个标签行
    fn tag_row(
        &self, cx: &mut Context<Self>, index: usize, total: usize,
        entry: &MetricEntry, sensors: &[AidaSensor],
    ) -> impl IntoElement {
        let panel_id = self.tab.panel_id();
        let label = Self::entry_label(entry, sensors);

        div()
            .h(px(32.0)).flex().items_center().gap_2().px_2()
            .rounded_md().bg(theme::card())
            .child(div().flex().flex_col().items_center().gap_px().w(px(16.0))
                .child(Self::up_btn(cx, index, panel_id))
                .child(Self::down_btn(cx, index, total, panel_id)))
            .child(div().flex_1().text_sm().text_color(theme::text()).child(label))
            .child(Self::remove_btn(cx, index, panel_id))
    }
}

impl Render for ConfigView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draft = &self.draft;
        let sensors = self.sensors.read(cx).clone();
        let panel_id = self.tab.panel_id();
        let panel_cfg = draft.panel(panel_id).clone();
        let is_picker_open = self.picker_open;
        let total = panel_cfg.entries.len();

        // 标签列表
        let mut tag_list = div().flex().flex_col().gap_1().w_full();
        for (i, entry) in panel_cfg.entries.iter().enumerate() {
            tag_list = tag_list.child(self.tag_row(cx, i, total, entry, &sensors));
        }

        // picker 数据
        let selected_keys: std::collections::HashSet<String> = panel_cfg.entries.iter().map(Self::entry_sort_key).collect();
        let mut options: Vec<(String, String)> = Vec::new();
        for (key, label) in builtin_keys_for_group(panel_id) {
            options.push((format!("builtin:{key}"), label.to_string()));
        }
        if let Some(group) = panel_id.aida_group() {
            for sensor in sensors.iter().filter(|s| s.group == group) {
                options.push((format!("aida:{}", sensor.id), format!("{} ({})", sensor.label, sensor.kind)));
            }
        }
        let available: Vec<(String, String)> = options.into_iter().filter(|(k, _)| !selected_keys.contains(k)).collect();

        // picker 选项列表
        let mut picker_list = div().flex().flex_col().gap_1().mt_2();
        for (sort_key, label) in &available {
            picker_list = picker_list.child(Self::picker_option(cx, sort_key.clone(), label.clone(), panel_id));
        }

        // 组装 content
        let mut content = div().flex().flex_col().gap_3().w_full();
        if total == 0 {
            content = content.child(div().text_sm().text_color(theme::muted()).text_center().py_4().child("暂无标签，点击下方 + 添加"));
        } else {
            content = content.child(tag_list);
        }
        content = content.child(Self::add_toggle(cx, is_picker_open));

        if is_picker_open {
            let mut picker_body = div()
                .flex().flex_col().gap_1().w_full().border_1().border_color(theme::border()).rounded_md().p_2()
                .child(div().flex().items_center().justify_between()
                    .child(div().text_sm().text_color(theme::accent()).child("选择要添加的指标"))
                    .child(div().flex().gap_2()
                        .child(Self::picker_cancel(cx))
                        .child(Self::picker_add_all(cx, available.clone(), panel_id))));

            if available.is_empty() {
                picker_body = picker_body.child(
                    div().text_sm().text_color(theme::muted()).py_2().text_center()
                        .child("当前板块的所有指标都已添加"),
                );
            } else {
                picker_body = picker_body.child(picker_list);
            }
            content = content.child(picker_body);
        }

        // tabs row
        let mut tabs_row = div().flex().items_center().border_b_1().border_color(theme::border());
        for (i, tab) in ConfigTab::all().into_iter().enumerate() {
            let id = match i { 0 => "tab-network", 1 => "tab-cpu", 2 => "tab-memory", 3 => "tab-gpu", _ => "tab-board" };
            tabs_row = tabs_row.child(Self::tab_button(cx, id, tab));
        }

        div()
            .size_full().flex().flex_col().gap_3().p_3().bg(theme::window()).text_color(theme::text())
            .child(div().text_base().text_color(theme::accent()).child("监控内容"))
            .child(tabs_row)
            .child(div().id("config-scroll").flex_1().min_h(px(0.0)).pt_1().overflow_y_scroll().child(content))
            .child(div().flex().justify_end().gap_2()
                .child(Self::button(cx, "apply-config", "应用", true, |this, _, cx| {
                    let next = this.draft.clone();
                    this.config.update(cx, |config, cx| {
                        *config = next.clone();
                        config.save();
                        cx.notify();
                    });
                    this.synced = next;
                }))
                .child(Self::button(cx, "cancel-config", "取消", false, |_, window, _| window.remove_window())))
            .child(div().text_xs().text_color(theme::dim()).child("提示：右键悬浮窗可重新打开此窗口"))
    }
}
