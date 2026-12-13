use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Receiver;
use gpui::{
    App, Context, Entity, IntoElement, MouseButton, ParentElement, Render, Rgba, Styled, Task,
    Window, WindowControlArea, div, prelude::*, px, size,
};
use xn_model::{AidaSensor, DisplayConfig, SystemSnapshot};

use crate::format::{
    format_fan, format_frequency_mhz, format_mhz, format_percent, format_power, format_speed_short,
    format_temperature, format_voltage, format_vram, vram_usage_percent,
};
use crate::theme;

pub type OpenConfig = Arc<dyn Fn(&mut App) + Send + Sync>;

const POLL_INTERVAL: Duration = Duration::from_millis(120);
const BAR_HEIGHT: f32 = 44.0;
const GROUP_GAP: f32 = 12.0;
const CHROME_WIDTH: f32 = 24.0;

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
        let width = bar_width(&config, &sensors);
        if (self.last_width - width).abs() > 0.5 {
            self.last_width = width;
            window.resize(size(px(width), px(BAR_HEIGHT)));
        }

        let mut metrics = div().h_full().flex().flex_1().items_center().gap_3();

        if let Some(snapshot) = self.snapshot.as_ref() {
            if config.show_download || config.show_upload {
                let mut net = div()
                    .w(px(net_width(&config)))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2();
                if config.show_download {
                    net = net.child(metric_value(
                        format!("↓ {}", format_speed_short(snapshot.net.download_bps)),
                        theme::download(),
                    ));
                }
                if config.show_upload {
                    net = net.child(metric_value(
                        format!("↑ {}", format_speed_short(snapshot.net.upload_bps)),
                        theme::upload(),
                    ));
                }
                metrics = metrics.child(net);
            }

            if config.show_cpu
                || config.show_cpu_temp
                || config.show_cpu_frequency
                || config.show_cpu_p_frequency
                || config.show_cpu_e_frequency
                || config.show_cpu_power
                || config.show_cpu_fan
                || config.show_cpu_core_voltage
                || has_selected_aida(&config, &snapshot.hardware.aida_sensors, "CPU")
            {
                let mut cpu = div().flex().items_center().gap_2();
                if config.show_cpu {
                    cpu = cpu.child(metric_value(
                        format_percent(snapshot.cpu.usage_percent),
                        load_color(snapshot.cpu.usage_percent, theme::cpu()),
                    ));
                }
                if config.show_cpu_temp {
                    cpu = cpu.child(metric_value(
                        format_temperature(snapshot.hardware.cpu_temperature),
                        temp_color(snapshot.hardware.cpu_temperature, theme::cpu()),
                    ));
                }
                if config.show_cpu_frequency {
                    cpu = cpu.child(metric_value(
                        format_frequency_mhz(snapshot.cpu.frequency_ghz),
                        option_color(snapshot.cpu.frequency_ghz, theme::cpu()),
                    ));
                }
                if config.show_cpu_p_frequency {
                    let value = snapshot.cpu.performance_frequency_mhz;
                    cpu = cpu.child(metric_value(
                        value
                            .map(|mhz| format!("P{mhz:.0}MHz"))
                            .unwrap_or_else(|| "--".into()),
                        option_color(value, theme::cpu()),
                    ));
                }
                if config.show_cpu_e_frequency {
                    let value = snapshot.cpu.efficiency_frequency_mhz;
                    cpu = cpu.child(metric_value(
                        value
                            .map(|mhz| format!("E{mhz:.0}MHz"))
                            .unwrap_or_else(|| "--".into()),
                        option_color(value, theme::cpu()),
                    ));
                }
                if config.show_cpu_power {
                    cpu = cpu.child(metric_value(
                        format_power(snapshot.hardware.cpu_power_watts),
                        option_color(snapshot.hardware.cpu_power_watts, theme::cpu()),
                    ));
                }
                if config.show_cpu_fan {
                    cpu = cpu.child(metric_value(
                        format_fan(snapshot.hardware.cpu_fan_rpm),
                        option_color(snapshot.hardware.cpu_fan_rpm, theme::cpu()),
                    ));
                }
                if config.show_cpu_core_voltage {
                    cpu = cpu.child(metric_value(
                        format_voltage(snapshot.hardware.cpu_core_voltage_volts),
                        option_color(snapshot.hardware.cpu_core_voltage_volts, theme::text()),
                    ));
                }
                for sensor in selected_aida(&config, &snapshot.hardware.aida_sensors, "CPU") {
                    cpu = cpu.child(metric_value(aida_value(sensor), theme::cpu()));
                }
                let aida_width = aida_width(&config, &snapshot.hardware.aida_sensors, "CPU");
                metrics = metrics.child(metric_group("CPU", cpu, cpu_width(&config) + aida_width));
            }

            if config.show_memory
                || config.show_memory_temp
                || has_selected_aida(&config, &snapshot.hardware.aida_sensors, "内存")
            {
                let mut memory = div().flex().items_center().gap_2();
                if config.show_memory {
                    memory = memory.child(metric_value(
                        format_percent(snapshot.memory.usage_percent),
                        load_color(snapshot.memory.usage_percent, theme::memory()),
                    ));
                }
                if config.show_memory_temp {
                    memory = memory.child(metric_value(
                        format_temperature(snapshot.memory.temperature),
                        temp_color(snapshot.memory.temperature, theme::memory()),
                    ));
                }
                for sensor in selected_aida(&config, &snapshot.hardware.aida_sensors, "内存") {
                    memory = memory.child(metric_value(aida_value(sensor), theme::memory()));
                }
                let aida_width = aida_width(&config, &snapshot.hardware.aida_sensors, "内存");
                metrics = metrics.child(metric_group(
                    "内存",
                    memory,
                    memory_width(&config) + aida_width,
                ));
            }

            if config.show_gpu_temp
                || config.show_gpu_hotspot_temp
                || config.show_gpu_frequency
                || config.show_gpu_power
                || config.show_gpu_fan
                || config.show_gpu_vram_usage
                || config.show_gpu_vram_used
                || config.show_gpu_vram_temp
                || config.show_gpu_vram_frequency
                || has_selected_aida(&config, &snapshot.hardware.aida_sensors, "GPU")
            {
                let mut gpu = div().flex().items_center().gap_2();
                if config.show_gpu_temp {
                    gpu = gpu.child(metric_value(
                        format_temperature(snapshot.gpu.temperature),
                        temp_color(snapshot.gpu.temperature, theme::gpu()),
                    ));
                }
                if config.show_gpu_hotspot_temp {
                    gpu = gpu.child(metric_value(
                        labeled_temperature("热点", snapshot.gpu.hotspot_temperature),
                        temp_color(snapshot.gpu.hotspot_temperature, theme::gpu()),
                    ));
                }
                if config.show_gpu_frequency {
                    gpu = gpu.child(metric_value(
                        format_mhz(snapshot.gpu.core_frequency_mhz),
                        option_color(snapshot.gpu.core_frequency_mhz, theme::gpu()),
                    ));
                }
                if config.show_gpu_power {
                    gpu = gpu.child(metric_value(
                        format_power(snapshot.gpu.power_watts),
                        option_color(snapshot.gpu.power_watts, theme::gpu()),
                    ));
                }
                if config.show_gpu_fan {
                    gpu = gpu.child(metric_value(
                        format_fan(snapshot.gpu.fan_rpm),
                        option_color(snapshot.gpu.fan_rpm, theme::gpu()),
                    ));
                }
                if config.show_gpu_vram_usage {
                    let usage = vram_usage_percent(
                        snapshot.gpu.vram_used_bytes,
                        snapshot.gpu.vram_total_bytes,
                    );
                    gpu = gpu.child(metric_value(
                        usage
                            .map(|usage| format!("{usage:.0}%"))
                            .unwrap_or_else(|| "--".into()),
                        usage
                            .map(|usage| load_color(usage, theme::gpu()))
                            .unwrap_or(theme::dim()),
                    ));
                }
                if config.show_gpu_vram_used {
                    gpu = gpu.child(metric_value(
                        format_vram(snapshot.gpu.vram_used_bytes, snapshot.gpu.vram_total_bytes),
                        theme::gpu(),
                    ));
                }
                if config.show_gpu_vram_temp {
                    gpu = gpu.child(metric_value(
                        format_temperature(snapshot.gpu.vram_temperature),
                        temp_color(snapshot.gpu.vram_temperature, theme::gpu()),
                    ));
                }
                if config.show_gpu_vram_frequency {
                    gpu = gpu.child(metric_value(
                        format_mhz(snapshot.gpu.memory_frequency_mhz),
                        option_color(snapshot.gpu.memory_frequency_mhz, theme::gpu()),
                    ));
                }
                for sensor in selected_aida(&config, &snapshot.hardware.aida_sensors, "GPU") {
                    gpu = gpu.child(metric_value(aida_value(sensor), theme::gpu()));
                }
                let aida_width = aida_width(&config, &snapshot.hardware.aida_sensors, "GPU");
                metrics = metrics.child(metric_group("GPU", gpu, gpu_width(&config) + aida_width));
            }

            if config.show_board_temp
                || has_selected_aida(&config, &snapshot.hardware.aida_sensors, "主板")
            {
                let mut board = div().flex().items_center().gap_2();
                if config.show_board_temp {
                    board = board.child(metric_value(
                        format_temperature(snapshot.hardware.motherboard_temperature),
                        temp_color(snapshot.hardware.motherboard_temperature, theme::text()),
                    ));
                }
                for sensor in selected_aida(&config, &snapshot.hardware.aida_sensors, "主板") {
                    board = board.child(metric_value(aida_value(sensor), theme::text()));
                }
                metrics = metrics.child(metric_group(
                    "主板",
                    board,
                    (if config.show_board_temp { 76.0 } else { 34.0 })
                        + aida_width(&config, &snapshot.hardware.aida_sensors, "主板"),
                ));
            }

            if !has_visible_metric(&config, &sensors) {
                metrics = metrics.child(
                    div()
                        .text_xs()
                        .text_color(theme::dim())
                        .child("未选择显示项"),
                );
            }
        } else {
            metrics = metrics.child(div().text_xs().text_color(theme::dim()).child("正在采集…"));
        }

        div()
            .id("monitor-bar")
            .size_full()
            .flex()
            .items_center()
            .px_2()
            .bg(theme::window().alpha(0.9))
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

fn metric_group(label: &'static str, content: impl IntoElement, width: f32) -> impl IntoElement {
    div()
        .w(px(width))
        .h_full()
        .flex()
        .items_center()
        .gap_2()
        .child(div().text_xs().text_color(theme::muted()).child(label))
        .child(content)
}

fn metric_value(text: String, color: Rgba) -> impl IntoElement {
    div()
        .text_sm()
        .text_color(color)
        .whitespace_nowrap()
        .child(text)
}

fn net_width(config: &DisplayConfig) -> f32 {
    if config.show_download && config.show_upload {
        112.0
    } else {
        56.0
    }
}

fn cpu_width(config: &DisplayConfig) -> f32 {
    let mut width = 34.0;
    let mut items = 0;

    if config.show_cpu {
        width += 36.0;
        items += 1;
    }
    if config.show_cpu_temp {
        width += 42.0;
        items += 1;
    }
    if config.show_cpu_frequency {
        width += 68.0;
        items += 1;
    }
    if config.show_cpu_p_frequency {
        width += 80.0;
        items += 1;
    }
    if config.show_cpu_e_frequency {
        width += 80.0;
        items += 1;
    }
    if config.show_cpu_power {
        width += 34.0;
        items += 1;
    }
    if config.show_cpu_fan {
        width += 70.0;
        items += 1;
    }
    if config.show_cpu_core_voltage {
        width += 52.0;
        items += 1;
    }

    if items > 1 {
        width += 8.0 * (items - 1) as f32;
    }
    width
}

fn memory_width(config: &DisplayConfig) -> f32 {
    let mut width = 34.0;
    let mut items = 0;
    if config.show_memory {
        width += 36.0;
        items += 1;
    }
    if config.show_memory_temp {
        width += 42.0;
        items += 1;
    }
    if items > 1 {
        width += 8.0 * (items - 1) as f32;
    }
    width
}

fn gpu_width(config: &DisplayConfig) -> f32 {
    let mut width = 34.0;
    let mut items = 0;

    if config.show_gpu_temp {
        width += 42.0;
        items += 1;
    }
    if config.show_gpu_hotspot_temp {
        width += 72.0;
        items += 1;
    }
    if config.show_gpu_frequency {
        width += 68.0;
        items += 1;
    }
    if config.show_gpu_power {
        width += 34.0;
        items += 1;
    }
    if config.show_gpu_fan {
        width += 70.0;
        items += 1;
    }
    if config.show_gpu_vram_usage {
        width += 42.0;
        items += 1;
    }
    if config.show_gpu_vram_used {
        width += 70.0;
        items += 1;
    }
    if config.show_gpu_vram_temp {
        width += 44.0;
        items += 1;
    }
    if config.show_gpu_vram_frequency {
        width += 64.0;
        items += 1;
    }

    if items > 1 {
        width += 8.0 * (items - 1) as f32;
    }
    width
}

fn selected_aida<'a>(
    config: &'a DisplayConfig,
    sensors: &'a [AidaSensor],
    group: &str,
) -> impl Iterator<Item = &'a AidaSensor> {
    sensors.iter().filter(move |sensor| {
        sensor.group == group && config.aida_sensor_ids.iter().any(|id| id == &sensor.id)
    })
}

fn has_selected_aida(config: &DisplayConfig, sensors: &[AidaSensor], group: &str) -> bool {
    selected_aida(config, sensors, group).next().is_some()
}

fn aida_value(sensor: &AidaSensor) -> String {
    let value = match sensor.kind.as_str() {
        "temp" => format!("{:.0}°C", sensor.value),
        "fan" => format!("{:.0}RPM", sensor.value),
        "duty" => format!("{:.0}%", sensor.value),
        "volt" => format!("{:.3}V", sensor.value),
        "curr" => format!("{:.2}A", sensor.value),
        "pwr" => format!("{:.0}W", sensor.value),
        _ => format!("{:.1}", sensor.value),
    };
    format!("{} {value}", sensor.label)
}

fn aida_width(config: &DisplayConfig, sensors: &[AidaSensor], group: &str) -> f32 {
    selected_aida(config, sensors, group)
        .map(|sensor| text_width(&aida_value(sensor)) + 8.0)
        .sum()
}

fn text_width(text: &str) -> f32 {
    text.chars()
        .map(|ch| if (ch as u32) >= 0x2E80 { 12.0 } else { 7.0 })
        .sum()
}

fn has_visible_metric(config: &DisplayConfig, sensors: &[AidaSensor]) -> bool {
    config.show_download
        || config.show_upload
        || config.show_cpu
        || config.show_cpu_temp
        || config.show_cpu_frequency
        || config.show_cpu_p_frequency
        || config.show_cpu_e_frequency
        || config.show_cpu_power
        || config.show_cpu_fan
        || config.show_cpu_core_voltage
        || config.show_memory
        || config.show_memory_temp
        || config.show_gpu_temp
        || config.show_gpu_hotspot_temp
        || config.show_gpu_frequency
        || config.show_gpu_power
        || config.show_gpu_fan
        || config.show_gpu_vram_usage
        || config.show_gpu_vram_used
        || config.show_gpu_vram_temp
        || config.show_gpu_vram_frequency
        || config.show_board_temp
        || ["CPU", "GPU", "内存", "主板"]
            .iter()
            .any(|group| has_selected_aida(config, sensors, group))
}

fn labeled_temperature(label: &str, value: Option<f32>) -> String {
    value
        .map(|temperature| format!("{label}{temperature:.0}°C"))
        .unwrap_or_else(|| "--".into())
}

fn bar_width(config: &DisplayConfig, sensors: &[AidaSensor]) -> f32 {
    let cpu_aida = aida_width(config, sensors, "CPU");
    let memory_aida = aida_width(config, sensors, "内存");
    let gpu_aida = aida_width(config, sensors, "GPU");
    let board_aida = aida_width(config, sensors, "主板");
    let mut content = 0.0;
    let mut groups = 0;

    if config.show_download || config.show_upload {
        content += net_width(config);
        groups += 1;
    }
    if config.show_cpu
        || config.show_cpu_temp
        || config.show_cpu_frequency
        || config.show_cpu_p_frequency
        || config.show_cpu_e_frequency
        || config.show_cpu_power
        || config.show_cpu_fan
        || config.show_cpu_core_voltage
        || cpu_aida > 0.0
    {
        content += cpu_width(config) + cpu_aida;
        groups += 1;
    }
    if config.show_memory || config.show_memory_temp || memory_aida > 0.0 {
        content += memory_width(config) + memory_aida;
        groups += 1;
    }
    if config.show_gpu_temp
        || config.show_gpu_hotspot_temp
        || config.show_gpu_frequency
        || config.show_gpu_power
        || config.show_gpu_fan
        || config.show_gpu_vram_usage
        || config.show_gpu_vram_used
        || config.show_gpu_vram_temp
        || config.show_gpu_vram_frequency
        || gpu_aida > 0.0
    {
        content += gpu_width(config) + gpu_aida;
        groups += 1;
    }
    if config.show_board_temp || board_aida > 0.0 {
        content += (if config.show_board_temp { 76.0 } else { 34.0 }) + board_aida;
        groups += 1;
    }

    if groups == 0 {
        content = 84.0;
    } else if groups > 1 {
        content += GROUP_GAP * (groups - 1) as f32;
    }

    (CHROME_WIDTH + content).max(180.0)
}

fn option_color(value: Option<f32>, base: Rgba) -> Rgba {
    if value.is_some() { base } else { theme::dim() }
}

fn load_color(value: f32, base: Rgba) -> Rgba {
    if value >= 90.0 {
        theme::board()
    } else if value >= 70.0 {
        theme::upload()
    } else {
        base
    }
}

fn temp_color(value: Option<f32>, base: Rgba) -> Rgba {
    match value {
        None => theme::dim(),
        Some(temperature) if temperature >= 85.0 => theme::board(),
        Some(temperature) if temperature >= 72.0 => theme::upload(),
        Some(_) => base,
    }
}
