mod format;

use format::{
    format_fan, format_frequency_mhz, format_mhz, format_percent, format_power, format_speed_short,
    format_temperature, format_voltage, format_vram, vram_usage_percent,
};
use xn_model::{
    AidaSensor, BarSpec, DisplayConfig, GroupSpec, ItemSpec, MetricEntry, PanelId, PanelTarget,
    PlaceholderSpec, SystemSnapshot, colors,
};

const CHROME_WIDTH: f32 = 24.0;
const GROUP_GAP: f32 = 12.0;
const ITEM_GAP: f32 = 8.0;

struct BuiltinMetric {
    key: &'static str,
    label: &'static str,
    group: PanelId,
    width: f32,
    build: fn(&SystemSnapshot) -> ItemSpec,
}

const BUILTIN_METRICS: &[BuiltinMetric] = &[
    BuiltinMetric {
        key: "download",
        label: "下载速度",
        group: PanelId::Network,
        width: 56.0,
        build: |s| ItemSpec {
            text: format!("↓ {}", format_speed_short(s.net.download_bps)),
            color: colors::DOWNLOAD,
        },
    },
    BuiltinMetric {
        key: "upload",
        label: "上传速度",
        group: PanelId::Network,
        width: 56.0,
        build: |s| ItemSpec {
            text: format!("↑ {}", format_speed_short(s.net.upload_bps)),
            color: colors::UPLOAD,
        },
    },
    BuiltinMetric {
        key: "cpu",
        label: "占用率（%）",
        group: PanelId::Cpu,
        width: 36.0,
        build: |s| ItemSpec {
            text: format_percent(s.cpu.usage_percent),
            color: load_color(s.cpu.usage_percent, colors::CPU),
        },
    },
    BuiltinMetric {
        key: "cpu_temp",
        label: "温度（°C）",
        group: PanelId::Cpu,
        width: 42.0,
        build: |s| ItemSpec {
            text: format_temperature(s.hardware.cpu_temperature),
            color: temp_color(s.hardware.cpu_temperature, colors::CPU),
        },
    },
    BuiltinMetric {
        key: "cpu_frequency",
        label: "频率（MHz）",
        group: PanelId::Cpu,
        width: 68.0,
        build: |s| ItemSpec {
            text: format_frequency_mhz(s.cpu.frequency_ghz),
            color: option_color(s.cpu.frequency_ghz, colors::CPU),
        },
    },
    BuiltinMetric {
        key: "cpu_p_frequency",
        label: "性能核频率（MHz）",
        group: PanelId::Cpu,
        width: 80.0,
        build: |s| {
            let value = s.cpu.performance_frequency_mhz;
            ItemSpec {
                text: value
                    .map(|mhz| format!("{mhz:.0}MHz"))
                    .unwrap_or_else(|| "--".into()),
                color: option_color(value, colors::CPU),
            }
        },
    },
    BuiltinMetric {
        key: "cpu_e_frequency",
        label: "能效核频率（MHz）",
        group: PanelId::Cpu,
        width: 80.0,
        build: |s| {
            let value = s.cpu.efficiency_frequency_mhz;
            ItemSpec {
                text: value
                    .map(|mhz| format!("{mhz:.0}MHz"))
                    .unwrap_or_else(|| "--".into()),
                color: option_color(value, colors::CPU),
            }
        },
    },
    BuiltinMetric {
        key: "cpu_power",
        label: "热功耗（W）",
        group: PanelId::Cpu,
        width: 34.0,
        build: |s| ItemSpec {
            text: format_power(s.hardware.cpu_power_watts),
            color: option_color(s.hardware.cpu_power_watts, colors::CPU),
        },
    },
    BuiltinMetric {
        key: "cpu_fan",
        label: "风扇转速（RPM）",
        group: PanelId::Cpu,
        width: 70.0,
        build: |s| ItemSpec {
            text: format_fan(s.hardware.cpu_fan_rpm),
            color: option_color(s.hardware.cpu_fan_rpm, colors::CPU),
        },
    },
    BuiltinMetric {
        key: "cpu_core_voltage",
        label: "核心电压（V）",
        group: PanelId::Cpu,
        width: 52.0,
        build: |s| ItemSpec {
            text: format_voltage(s.hardware.cpu_core_voltage_volts),
            color: option_color(s.hardware.cpu_core_voltage_volts, colors::TEXT),
        },
    },
    BuiltinMetric {
        key: "memory",
        label: "占用率（%）",
        group: PanelId::Memory,
        width: 36.0,
        build: |s| ItemSpec {
            text: format_percent(s.memory.usage_percent),
            color: load_color(s.memory.usage_percent, colors::MEMORY),
        },
    },
    BuiltinMetric {
        key: "memory_temp",
        label: "温度（°C）",
        group: PanelId::Memory,
        width: 42.0,
        build: |s| ItemSpec {
            text: format_temperature(s.memory.temperature),
            color: temp_color(s.memory.temperature, colors::MEMORY),
        },
    },
    BuiltinMetric {
        key: "gpu_temp",
        label: "温度（°C）",
        group: PanelId::Gpu,
        width: 42.0,
        build: |s| ItemSpec {
            text: format_temperature(s.gpu.temperature),
            color: temp_color(s.gpu.temperature, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "gpu_hotspot_temp",
        label: "核心热点温度（°C）",
        group: PanelId::Gpu,
        width: 72.0,
        build: |s| ItemSpec {
            text: labeled_temperature("热点", s.gpu.hotspot_temperature),
            color: temp_color(s.gpu.hotspot_temperature, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "gpu_frequency",
        label: "频率（MHz）",
        group: PanelId::Gpu,
        width: 68.0,
        build: |s| ItemSpec {
            text: format_mhz(s.gpu.core_frequency_mhz),
            color: option_color(s.gpu.core_frequency_mhz, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "gpu_power",
        label: "热功耗（W）",
        group: PanelId::Gpu,
        width: 34.0,
        build: |s| ItemSpec {
            text: format_power(s.gpu.power_watts),
            color: option_color(s.gpu.power_watts, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "gpu_fan",
        label: "风扇转速（RPM）",
        group: PanelId::Gpu,
        width: 70.0,
        build: |s| ItemSpec {
            text: format_fan(s.gpu.fan_rpm),
            color: option_color(s.gpu.fan_rpm, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "gpu_vram_usage",
        label: "显存占用（%）",
        group: PanelId::Gpu,
        width: 42.0,
        build: |s| {
            let usage = vram_usage_percent(s.gpu.vram_used_bytes, s.gpu.vram_total_bytes);
            ItemSpec {
                text: usage
                    .map(|u| format!("{u:.0}%"))
                    .unwrap_or_else(|| "--".into()),
                color: usage
                    .map(|u| load_color(u, colors::GPU))
                    .unwrap_or(colors::DIM),
            }
        },
    },
    BuiltinMetric {
        key: "gpu_vram_used",
        label: "显存占用量",
        group: PanelId::Gpu,
        width: 70.0,
        build: |s| ItemSpec {
            text: format_vram(s.gpu.vram_used_bytes, s.gpu.vram_total_bytes),
            color: colors::GPU,
        },
    },
    BuiltinMetric {
        key: "gpu_vram_temp",
        label: "显存温度（°C）",
        group: PanelId::Gpu,
        width: 44.0,
        build: |s| ItemSpec {
            text: format_temperature(s.gpu.vram_temperature),
            color: temp_color(s.gpu.vram_temperature, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "gpu_vram_frequency",
        label: "显存频率（MHz）",
        group: PanelId::Gpu,
        width: 64.0,
        build: |s| ItemSpec {
            text: format_mhz(s.gpu.memory_frequency_mhz),
            color: option_color(s.gpu.memory_frequency_mhz, colors::GPU),
        },
    },
    BuiltinMetric {
        key: "board_temp",
        label: "主板温度",
        group: PanelId::Board,
        width: 76.0,
        build: |s| ItemSpec {
            text: format_temperature(s.hardware.motherboard_temperature),
            color: temp_color(s.hardware.motherboard_temperature, colors::TEXT),
        },
    },
];

fn lookup_builtin(key: &str) -> Option<&'static BuiltinMetric> {
    BUILTIN_METRICS.iter().find(|m| m.key == key)
}

pub fn builtin_keys_for_group(group: PanelId) -> Vec<(&'static str, &'static str)> {
    BUILTIN_METRICS
        .iter()
        .filter(|m| m.group == group)
        .map(|m| (m.key, m.label))
        .collect()
}

pub fn builtin_label(key: &str) -> Option<&'static str> {
    lookup_builtin(key).map(|m| m.label)
}

#[unsafe(no_mangle)]
pub fn build_spec(
    config: &DisplayConfig,
    snapshot: Option<&SystemSnapshot>,
    sensors: &[AidaSensor],
) -> BarSpec {
    let mut groups = Vec::new();
    let mut placeholder = None;

    match snapshot {
        None => {
            placeholder = Some(PlaceholderSpec {
                text: "正在采集…".into(),
                color: colors::DIM,
            });
        }
        Some(snapshot) => {
            for panel_id in PanelId::render_order() {
                let panel_cfg = config.panel(panel_id);
                let group = build_group(panel_id, panel_cfg, snapshot, sensors);
                if !group.items.is_empty() {
                    groups.push(group);
                }
            }

            if groups.is_empty() {
                placeholder = Some(PlaceholderSpec {
                    text: "未选择显示项".into(),
                    color: colors::DIM,
                });
            }
        }
    }

    let mut content_width = 0.0;
    if !groups.is_empty() {
        for g in &groups {
            content_width += g.width;
        }
        if groups.len() > 1 {
            content_width += GROUP_GAP * (groups.len() - 1) as f32;
        }
    } else {
        content_width = 156.0;
    }
    let bar_width = (CHROME_WIDTH + content_width).max(180.0);

    BarSpec {
        width: bar_width,
        background: colors::WINDOW,
        groups,
        placeholder,
    }
}

fn build_group(
    panel_id: PanelId,
    panel_cfg: &xn_model::PanelConfig,
    snapshot: &SystemSnapshot,
    sensors: &[AidaSensor],
) -> GroupSpec {
    let mut items: Vec<ItemSpec> = Vec::new();
    let mut actions: Vec<(usize, PanelTarget)> = Vec::new();
    let mut width: f32 = 34.0;
    let aida_group = panel_id.aida_group();

    for entry in &panel_cfg.entries {
        match entry {
            MetricEntry::Builtin { key } => {
                if let Some(metric) = lookup_builtin(key) {
                    if let Some(target) = panel_target(key) {
                        actions.push((items.len(), target));
                    }
                    items.push((metric.build)(snapshot));
                    width += metric.width;
                }
            }
            MetricEntry::Aida { sensor_id } => {
                if let Some(group) = aida_group {
                    if let Some(sensor) = sensors.iter().find(|s| &s.id == sensor_id) {
                        if sensor.group == group {
                            items.push(ItemSpec {
                                text: aida_value(sensor),
                                color: group_color(group),
                            });
                            width += text_width(&aida_value(sensor)) + ITEM_GAP;
                        }
                    }
                }
            }
        }
    }

    if items.len() > 1 {
        width += ITEM_GAP * (items.len() - 1) as f32;
    }

    let label = if panel_id == PanelId::Network {
        String::new()
    } else {
        panel_id.label().into()
    };

    GroupSpec {
        label,
        width,
        justify_between: panel_id == PanelId::Network,
        items,
        actions,
    }
}

fn panel_target(key: &str) -> Option<PanelTarget> {
    match key {
        "cpu_temp" => Some(PanelTarget::CpuTemperatures),
        "cpu_p_frequency" => Some(PanelTarget::PerformanceFrequencies),
        "cpu_e_frequency" => Some(PanelTarget::EfficiencyFrequencies),
        _ => None,
    }
}

fn group_color(group: &str) -> u32 {
    match group {
        "CPU" => colors::CPU,
        "GPU" => colors::GPU,
        "内存" => colors::MEMORY,
        _ => colors::TEXT,
    }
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
    // CPU VID 只显示数值，不在悬浮窗上带名称
    if sensor.label.eq_ignore_ascii_case("cpu vid") {
        return value;
    }
    format!("{} {value}", sensor.label)
}

fn text_width(text: &str) -> f32 {
    text.chars()
        .map(|ch| if (ch as u32) >= 0x2E80 { 12.0 } else { 7.0 })
        .sum()
}

fn labeled_temperature(label: &str, value: Option<f32>) -> String {
    value
        .map(|t| format!("{label}{t:.0}°C"))
        .unwrap_or_else(|| "--".into())
}

fn option_color<T>(value: Option<T>, base: u32) -> u32 {
    if value.is_some() { base } else { colors::DIM }
}

fn load_color(value: f32, base: u32) -> u32 {
    if value >= 90.0 {
        colors::BOARD
    } else if value >= 70.0 {
        colors::UPLOAD
    } else {
        base
    }
}

pub fn temp_color(value: Option<f32>, base: u32) -> u32 {
    match value {
        None => colors::DIM,
        Some(t) if t >= 85.0 => colors::BOARD,
        Some(t) if t >= 72.0 => colors::UPLOAD,
        Some(_) => base,
    }
}
