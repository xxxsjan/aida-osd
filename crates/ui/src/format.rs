pub fn format_speed_short(bytes_per_sec: u64) -> String {
    let megabytes = bytes_per_sec as f64 / 1024.0 / 1024.0;
    if bytes_per_sec >= 1024 * 1024 {
        if megabytes >= 100.0 {
            format!("{megabytes:.0}M")
        } else {
            format!("{megabytes:.1}M")
        }
    } else if bytes_per_sec >= 1024 {
        let kilobytes = bytes_per_sec as f64 / 1024.0;
        if kilobytes >= 100.0 {
            format!("{kilobytes:.0}K")
        } else {
            format!("{kilobytes:.1}K")
        }
    } else {
        format!("{bytes_per_sec}B")
    }
}

pub fn format_temperature(value: Option<f32>) -> String {
    value
        .map(|temperature| format!("{temperature:.0}°C"))
        .unwrap_or_else(|| "--".into())
}

pub fn format_percent(value: f32) -> String {
    format!("{value:.0}%")
}

pub fn format_frequency_short(value: Option<f32>) -> String {
    value
        .map(|frequency| format!("{frequency:.1}G"))
        .unwrap_or_else(|| "--".into())
}

pub fn format_power(value: Option<f32>) -> String {
    value
        .map(|watts| format!("{watts:.0}W"))
        .unwrap_or_else(|| "--".into())
}

pub fn format_fan(value: Option<f32>) -> String {
    value
        .map(|rpm| format!("{rpm:.0}RPM"))
        .unwrap_or_else(|| "--".into())
}

pub fn format_voltage(value: Option<f32>) -> String {
    value
        .map(|volts| format!("{volts:.2}V"))
        .unwrap_or_else(|| "--".into())
}

pub fn format_efficiency(usage: Option<f32>, frequency: Option<f32>) -> String {
    match (usage, frequency) {
        (Some(usage), Some(frequency)) => format!("E {usage:.0}% {frequency:.1}G"),
        (Some(usage), None) => format!("E {usage:.0}%"),
        (None, Some(frequency)) => format!("E {frequency:.1}G"),
        (None, None) => "--".into(),
    }
}

pub fn format_clock_short(value: Option<f32>) -> String {
    value
        .map(|mhz| {
            if mhz >= 1000.0 {
                format!("{:.1}G", mhz / 1000.0)
            } else {
                format!("{mhz:.0}M")
            }
        })
        .unwrap_or_else(|| "--".into())
}

pub fn format_vram(used: Option<u64>, total: Option<u64>) -> String {
    match (used, total) {
        (Some(used), Some(total)) if total > 0 => {
            let gib = 1024.0 * 1024.0 * 1024.0;
            format!("{:.1}/{:.0}G", used as f64 / gib, total as f64 / gib)
        }
        _ => "--".into(),
    }
}

pub fn vram_usage_percent(used: Option<u64>, total: Option<u64>) -> Option<f32> {
    let (used, total) = (used?, total?);
    (total > 0).then_some((used as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as f32)
}
