use gpui::{
    App, ClickEvent, Context, Entity, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};
use xn_model::{AidaSensor, DisplayConfig};

use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigTab {
    General,
    Cpu,
    Gpu,
    Memory,
    Board,
}

pub struct ConfigView {
    config: Entity<DisplayConfig>,
    sensors: Entity<Vec<AidaSensor>>,
    draft: DisplayConfig,
    synced: DisplayConfig,
    tab: ConfigTab,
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
            if this.draft == this.synced {
                this.draft = current.clone();
            }
            this.synced = current;
            cx.notify();
        })
        .detach();
        Self {
            config,
            sensors,
            synced: draft.clone(),
            draft,
            tab: ConfigTab::General,
        }
    }

    fn toggle_row<F: Fn(&mut DisplayConfig) + 'static>(
        cx: &mut Context<Self>,
        id: &'static str,
        label: &'static str,
        checked: bool,
        update: F,
    ) -> impl IntoElement + use<F> {
        div()
            .id(id)
            .h(px(34.0))
            .flex()
            .flex_1()
            .items_center()
            .gap_2()
            .px_1()
            .rounded_md()
            .hover(|style| style.bg(theme::card()))
            .on_click(cx.listener(move |this, _, _, cx| {
                update(&mut this.draft);
                cx.notify();
            }))
            .child(
                div()
                    .w(px(18.0))
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(if checked {
                        theme::accent()
                    } else {
                        theme::border()
                    })
                    .bg(if checked {
                        theme::accent()
                    } else {
                        theme::window()
                    })
                    .rounded_sm()
                    .child(if checked {
                        div().w(px(8.0)).h(px(8.0)).bg(theme::text()).rounded_sm()
                    } else {
                        div()
                    }),
            )
            .child(div().text_sm().text_color(theme::text()).child(label))
    }

    fn tab_button(
        cx: &mut Context<Self>,
        id: &'static str,
        label: &'static str,
        active: bool,
        target: ConfigTab,
    ) -> impl IntoElement + use<> {
        div()
            .id(id)
            .h(px(36.0))
            .px_3()
            .flex()
            .flex_col()
            .justify_end()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.tab = target;
                cx.notify();
            }))
            .child(
                div()
                    .mb_2()
                    .text_sm()
                    .text_color(if active {
                        theme::accent()
                    } else {
                        theme::muted()
                    })
                    .child(label),
            )
            .child(div().h(px(2.0)).w_full().bg(if active {
                theme::accent()
            } else {
                theme::window().alpha(0.0)
            }))
    }

    fn button<F: Fn(&mut Self, &mut Window, &mut App) + 'static>(
        cx: &mut Context<Self>,
        id: &'static str,
        label: &'static str,
        primary: bool,
        on_click: F,
    ) -> impl IntoElement + use<F> {
        div()
            .id(id)
            .px_3()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(if primary {
                theme::accent()
            } else {
                theme::border()
            })
            .bg(if primary {
                theme::accent()
            } else {
                theme::window()
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                on_click(this, window, cx);
            }))
            .child(
                div()
                    .text_sm()
                    .text_color(if primary {
                        theme::text()
                    } else {
                        theme::muted()
                    })
                    .child(label),
            )
    }

    fn sensor_row(
        cx: &mut Context<Self>,
        sensor: AidaSensor,
        checked: bool,
    ) -> impl IntoElement + use<> {
        let id = sensor.id.clone();
        let label = sensor.label;
        let element_id = format!("aida-{id}");
        div()
            .id(element_id)
            .h(px(34.0))
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .rounded_md()
            .hover(|style| style.bg(theme::card()))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(index) = this
                    .draft
                    .aida_sensor_ids
                    .iter()
                    .position(|saved| saved == &id)
                {
                    this.draft.aida_sensor_ids.remove(index);
                } else {
                    this.draft.aida_sensor_ids.push(id.clone());
                }
                cx.notify();
            }))
            .child(
                div()
                    .w(px(18.0))
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(if checked {
                        theme::accent()
                    } else {
                        theme::border()
                    })
                    .bg(if checked {
                        theme::accent()
                    } else {
                        theme::window()
                    })
                    .rounded_sm()
                    .child(if checked {
                        div().w(px(8.0)).h(px(8.0)).bg(theme::text()).rounded_sm()
                    } else {
                        div()
                    }),
            )
            .child(div().text_sm().text_color(theme::text()).child(label))
    }

    fn sensor_rows(
        cx: &mut Context<Self>,
        sensors: &[AidaSensor],
        group: &'static str,
        selected: &[String],
    ) -> impl IntoElement {
        let matching = sensors
            .iter()
            .filter(|sensor| sensor.group == group)
            .cloned()
            .collect::<Vec<_>>();
        let rows = matching.into_iter().map(|sensor| {
            let checked = selected.iter().any(|id| id == &sensor.id);
            Self::sensor_row(cx, sensor, checked)
        });
        div().flex().flex_col().gap_1().w_full().children(rows)
    }

    fn two_columns<L: IntoElement, R: IntoElement>(
        left: L,
        right: R,
    ) -> impl IntoElement + use<L, R> {
        div()
            .flex()
            .items_center()
            .gap_4()
            .w_full()
            .child(left)
            .child(right)
    }
}

impl Render for ConfigView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draft = &self.draft;
        let sensors = self.sensors.read(cx).clone();

        let content = match self.tab {
            ConfigTab::General => div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-download",
                        "下载速度",
                        draft.show_download,
                        |draft| draft.show_download = !draft.show_download,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-upload",
                        "上传速度",
                        draft.show_upload,
                        |draft| draft.show_upload = !draft.show_upload,
                    ),
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-board-temp",
                        "主板温度",
                        draft.show_board_temp,
                        |draft| draft.show_board_temp = !draft.show_board_temp,
                    ),
                    div().flex_1(),
                )),
            ConfigTab::Cpu => div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-temp",
                        "温度（°C）",
                        draft.show_cpu_temp,
                        |draft| draft.show_cpu_temp = !draft.show_cpu_temp,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-cpu",
                        "占用率（%）",
                        draft.show_cpu,
                        |draft| draft.show_cpu = !draft.show_cpu,
                    ),
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-power",
                        "热功耗（W）",
                        draft.show_cpu_power,
                        |draft| draft.show_cpu_power = !draft.show_cpu_power,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-fan",
                        "风扇转速（RPM）",
                        draft.show_cpu_fan,
                        |draft| draft.show_cpu_fan = !draft.show_cpu_fan,
                    ),
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-frequency",
                        "频率（MHz）",
                        draft.show_cpu_frequency,
                        |draft| draft.show_cpu_frequency = !draft.show_cpu_frequency,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-core-voltage",
                        "核心电压（V）",
                        draft.show_cpu_core_voltage,
                        |draft| draft.show_cpu_core_voltage = !draft.show_cpu_core_voltage,
                    ),
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-p-frequency",
                        "性能核频率（MHz）",
                        draft.show_cpu_p_frequency,
                        |draft| draft.show_cpu_p_frequency = !draft.show_cpu_p_frequency,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-cpu-e-frequency",
                        "能效核频率（MHz）",
                        draft.show_cpu_e_frequency,
                        |draft| draft.show_cpu_e_frequency = !draft.show_cpu_e_frequency,
                    ),
                ))
                .child(Self::sensor_rows(
                    cx,
                    &sensors,
                    "CPU",
                    &draft.aida_sensor_ids,
                )),
            ConfigTab::Gpu => div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(div().text_sm().text_color(theme::muted()).child("GPU"))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-temp",
                        "温度（°C）",
                        draft.show_gpu_temp,
                        |draft| draft.show_gpu_temp = !draft.show_gpu_temp,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-hotspot-temp",
                        "核心热点温度（°C）",
                        draft.show_gpu_hotspot_temp,
                        |draft| draft.show_gpu_hotspot_temp = !draft.show_gpu_hotspot_temp,
                    ),
                ))
                .child(Self::toggle_row(
                    cx,
                    "toggle-gpu-frequency",
                    "频率（MHz）",
                    draft.show_gpu_frequency,
                    |draft| draft.show_gpu_frequency = !draft.show_gpu_frequency,
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-power",
                        "热功耗（W）",
                        draft.show_gpu_power,
                        |draft| draft.show_gpu_power = !draft.show_gpu_power,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-fan",
                        "风扇转速（RPM）",
                        draft.show_gpu_fan,
                        |draft| draft.show_gpu_fan = !draft.show_gpu_fan,
                    ),
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-vram-usage",
                        "显存占用（%）",
                        draft.show_gpu_vram_usage,
                        |draft| draft.show_gpu_vram_usage = !draft.show_gpu_vram_usage,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-vram-used",
                        "显存占用量",
                        draft.show_gpu_vram_used,
                        |draft| draft.show_gpu_vram_used = !draft.show_gpu_vram_used,
                    ),
                ))
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-vram-temp",
                        "显存温度（°C）",
                        draft.show_gpu_vram_temp,
                        |draft| draft.show_gpu_vram_temp = !draft.show_gpu_vram_temp,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-gpu-vram-frequency",
                        "显存频率（MHz）",
                        draft.show_gpu_vram_frequency,
                        |draft| draft.show_gpu_vram_frequency = !draft.show_gpu_vram_frequency,
                    ),
                ))
                .child(Self::sensor_rows(
                    cx,
                    &sensors,
                    "GPU",
                    &draft.aida_sensor_ids,
                )),
            ConfigTab::Memory => div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(Self::two_columns(
                    Self::toggle_row(
                        cx,
                        "toggle-memory",
                        "占用率（%）",
                        draft.show_memory,
                        |draft| draft.show_memory = !draft.show_memory,
                    ),
                    Self::toggle_row(
                        cx,
                        "toggle-memory-temp",
                        "温度（°C）",
                        draft.show_memory_temp,
                        |draft| draft.show_memory_temp = !draft.show_memory_temp,
                    ),
                ))
                .child(Self::sensor_rows(
                    cx,
                    &sensors,
                    "内存",
                    &draft.aida_sensor_ids,
                )),
            ConfigTab::Board => div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(Self::sensor_rows(
                    cx,
                    &sensors,
                    "主板",
                    &draft.aida_sensor_ids,
                )),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(theme::window())
            .text_color(theme::text())
            .child(
                div()
                    .text_base()
                    .text_color(theme::accent())
                    .child("监控内容"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(theme::border())
                    .child(Self::tab_button(
                        cx,
                        "tab-general",
                        "基本",
                        self.tab == ConfigTab::General,
                        ConfigTab::General,
                    ))
                    .child(Self::tab_button(
                        cx,
                        "tab-cpu",
                        "CPU",
                        self.tab == ConfigTab::Cpu,
                        ConfigTab::Cpu,
                    ))
                    .child(Self::tab_button(
                        cx,
                        "tab-gpu",
                        "GPU",
                        self.tab == ConfigTab::Gpu,
                        ConfigTab::Gpu,
                    ))
                    .child(Self::tab_button(
                        cx,
                        "tab-memory",
                        "内存",
                        self.tab == ConfigTab::Memory,
                        ConfigTab::Memory,
                    ))
                    .child(Self::tab_button(
                        cx,
                        "tab-board",
                        "主板",
                        self.tab == ConfigTab::Board,
                        ConfigTab::Board,
                    )),
            )
            .child(
                div()
                    .id("config-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .pt_1()
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(Self::button(
                        cx,
                        "apply-config",
                        "应用",
                        true,
                        |this, _, cx| {
                            let next = this.draft.clone();
                            this.config.update(cx, |config, cx| {
                                *config = next.clone();
                                config.save();
                                cx.notify();
                            });
                            this.synced = next;
                        },
                    ))
                    .child(Self::button(
                        cx,
                        "cancel-config",
                        "取消",
                        false,
                        |_, window, _| window.remove_window(),
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::dim())
                    .child("提示：右键悬浮窗可重新打开此窗口"),
            )
    }
}
