pub fn format_speed_short(bytes_per_sec: u64) -> String {
    if bytes_per_sec >= 1024 * 1024 {
        format!("{:.1}M", bytes_per_sec as f64 / 1024.0 / 1024.0)
    } else if bytes_per_sec >= 1024 {
        format!("{:.0}K", bytes_per_sec as f64 / 1024.0)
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
