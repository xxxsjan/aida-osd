pub fn format_speed_short(bytes_per_sec: u64) -> String {
    let kilobytes = bytes_per_sec as f64 / 1024.0;
    if kilobytes >= 1024.0 * 1024.0 {
        format!("{:.1}G", (kilobytes / 1024.0 / 1024.0 * 10.0).floor() / 10.0)
    } else if kilobytes >= 1024.0 {
        let megabytes = kilobytes / 1024.0;
        if megabytes >= 100.0 {
            format!("{}M", megabytes.floor() as u64)
        } else {
            format!("{:.1}M", (megabytes * 10.0).floor() / 10.0)
        }
    } else if kilobytes >= 100.0 {
        format!("{}K", kilobytes.floor() as u64)
    } else {
        format!("{:.1}K", (kilobytes * 10.0).floor() / 10.0)
    }
}

#[cfg(test)]
mod tests {
    use super::format_speed_short;

    #[test]
    fn keeps_short_units_and_one_decimal() {
        assert_eq!(format_speed_short(0), "0.0K");
        assert_eq!(format_speed_short(512), "0.5K");
        assert_eq!(format_speed_short(1024 * 25 + 512), "25.5K");
        assert_eq!(format_speed_short(1024 * 100), "100K");
        assert_eq!(format_speed_short(1024 * 1023), "1023K");
        assert_eq!(format_speed_short(1024 * 1024), "1.0M");
        assert_eq!(format_speed_short(1024 * 1024 * 12 + 512 * 1024), "12.5M");
        assert_eq!(format_speed_short(1024 * 1024 * 1024), "1.0G");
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

pub fn format_frequency_mhz(value_ghz: Option<f32>) -> String {
    value_ghz
        .map(|ghz| format!("{:.0}MHz", ghz * 1000.0))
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
        .map(|volts| format!("{volts:.3}V"))
        .unwrap_or_else(|| "--".into())
}

pub fn format_mhz(value: Option<f32>) -> String {
    value
        .map(|mhz| format!("{mhz:.0}MHz"))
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
