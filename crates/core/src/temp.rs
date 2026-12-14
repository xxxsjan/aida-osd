use crate::error::{CollectorError, Result};
use aida_model::{AidaSensor, HardwareSnapshot};
use std::ffi::CStr;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
};
use windows::core::w;

fn aida64_sensor_values() -> Vec<AidaSensor> {
    unsafe {
        let Some(mapping) =
            OpenFileMappingW(FILE_MAP_READ.0, false, w!("AIDA64_SensorValues")).ok()
        else {
            return Vec::new();
        };
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        let _ = CloseHandle(mapping);
        if view.Value.is_null() {
            return Vec::new();
        }
        let data = CStr::from_ptr(view.Value.cast())
            .to_string_lossy()
            .into_owned();
        let _ = UnmapViewOfFile(view);
        parse_aida64_sensors(&data)
    }
}

fn parse_aida64_sensors(data: &str) -> Vec<AidaSensor> {
    let mut sensors = Vec::new();
    for kind in ["temp", "fan", "duty", "volt", "curr", "pwr"] {
        let open = format!("<{kind}>");
        let close = format!("</{kind}>");
        for entry in data.split(&open).skip(1) {
            let Some((entry, _)) = entry.split_once(&close) else {
                continue;
            };
            let Some(id) = xml_field(entry, "id") else {
                continue;
            };
            let Some(label) = xml_field(entry, "label") else {
                continue;
            };
            let Some(value) = xml_field(entry, "value").and_then(|value| value.parse::<f32>().ok())
            else {
                continue;
            };
            if !value.is_finite() || id.is_empty() || label.is_empty() {
                continue;
            }
            let group = aida_sensor_group(&label);
            sensors.push(AidaSensor {
                id: format!("{kind}:{id}"),
                label,
                kind: kind.to_string(),
                group,
                value,
            });
        }
    }
    sensors
}

fn xml_field(entry: &str, name: &str) -> Option<String> {
    entry
        .split_once(&format!("<{name}>"))
        .and_then(|(_, value)| value.split_once(&format!("</{name}>")))
        .map(|(value, _)| value.trim().to_string())
}

fn aida_sensor_group(label: &str) -> String {
    let label = label.to_ascii_lowercase();
    if ["gpu", "graphics", "pcie", "8-pin"]
        .iter()
        .any(|token| label.contains(token))
    {
        "GPU".into()
    } else if ["cpu", "core", "package", "ia cores", "gt cores"]
        .iter()
        .any(|token| label.contains(token))
    {
        "CPU".into()
    } else if ["dimm", "memory", "dram"]
        .iter()
        .any(|token| label.contains(token))
    {
        "内存".into()
    } else {
        "主板".into()
    }
}

fn parse_aida64_cpu_core_voltage(sensors: &[AidaSensor]) -> Option<f32> {
    sensors
        .iter()
        .find(|sensor| sensor.kind == "volt" && sensor.label == "CPU Core")
        .map(|sensor| sensor.value)
}

/// 从 AIDA64 传感器中取出逐核温度，按核心编号（CPU Core #n）升序排列。
pub fn aida_core_temperatures(sensors: &[AidaSensor]) -> Vec<f32> {
    let mut cores: Vec<(u32, f32)> = sensors
        .iter()
        .filter(|sensor| sensor.kind == "temp")
        .filter_map(|sensor| aida_core_number(&sensor.label).map(|index| (index, sensor.value)))
        .collect();
    cores.sort_by_key(|(index, _)| *index);
    cores.into_iter().map(|(_, value)| value).collect()
}

fn aida_core_number(label: &str) -> Option<u32> {
    label.strip_prefix("CPU Core #")?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{aida_core_temperatures, parse_aida64_cpu_core_voltage, parse_aida64_sensors};

    #[test]
    fn collects_aida_core_temperatures_in_core_order() {
        let data = concat!(
            "<temp><id>2</id><label>CPU Core #2</label><value>63.0</value></temp>",
            "<temp><id>1</id><label>CPU Core #1</label><value>61.0</value></temp>",
            "<temp><id>0</id><label>CPU Package</label><value>70.0</value></temp>",
            "<temp><id>3</id><label>GPU Core</label><value>50.0</value></temp>",
        );
        assert_eq!(
            aida_core_temperatures(&parse_aida64_sensors(data)),
            vec![61.0, 63.0]
        );
    }

    #[test]
    fn selects_cpu_core_not_cpu_vid() {
        let data = "<volt><id>vid</id><label>CPU VID</label><value>1.281</value></volt><volt><id>core</id><label>CPU Core</label><value>1.217</value></volt>";
        assert_eq!(
            parse_aida64_cpu_core_voltage(&parse_aida64_sensors(data)),
            Some(1.217)
        );
    }

    #[test]
    fn returns_none_when_cpu_core_is_missing() {
        let data = "<volt><id>vid</id><label>CPU VID</label><value>1.281</value></volt>";
        assert_eq!(
            parse_aida64_cpu_core_voltage(&parse_aida64_sensors(data)),
            None
        );
    }

    #[test]
    fn parses_supported_categories_with_groups() {
        let data = concat!(
            "<temp><id>0</id><label>CPU Package</label><value>61.0</value></temp>",
            "<fan><id>1</id><label>CPU Fan</label><value>980</value></fan>",
            "<volt><id>2</id><label>GPU Core</label><value>1.050</value></volt>",
            "<pwr><id>3</id><label>DIMM Power</label><value>4.5</value></pwr>",
            "<curr><id>4</id><label>12V Rail</label><value>8.5</value></curr>",
        );
        let sensors = parse_aida64_sensors(data);
        assert_eq!(sensors.len(), 5);
        let group_of = |label: &str| {
            sensors
                .iter()
                .find(|sensor| sensor.label == label)
                .map(|sensor| sensor.group.as_str())
        };
        assert_eq!(group_of("CPU Package"), Some("CPU"));
        assert_eq!(group_of("GPU Core"), Some("GPU"));
        assert_eq!(group_of("DIMM Power"), Some("内存"));
        assert_eq!(group_of("12V Rail"), Some("主板"));
        assert!(sensors.iter().any(|sensor| sensor.id == "temp:0"));
        assert!(
            sensors
                .iter()
                .any(|sensor| sensor.kind == "fan" && sensor.value == 980.0)
        );
    }

    #[test]
    fn skips_incomplete_and_non_finite_entries() {
        let data = concat!(
            "<temp><label>CPU Package</label><value>61.0</value></temp>",
            "<temp><id>1</id><value>61.0</value></temp>",
            "<temp><id>2</id><label>CPU Core</label><value>NaN</value></temp>",
        );
        assert!(parse_aida64_sensors(data).is_empty());
    }

    #[test]
    fn keeps_disk_sensors_in_board_group() {
        let data = concat!(
            "<temp><id>0</id><label>NVMe SSD</label><value>41.0</value></temp>",
            "<temp><id>1</id><label>HDD</label><value>33.0</value></temp>",
            "<temp><id>2</id><label>CPU Package</label><value>61.0</value></temp>",
        );
        let sensors = parse_aida64_sensors(data);
        assert_eq!(sensors.len(), 3);
        assert_eq!(sensors[0].group, "主板");
        assert_eq!(sensors[1].group, "主板");
    }
}

#[link(name = "ohm_bridge")]
unsafe extern "C" {
    fn ohm_init() -> i32;
    fn ohm_close();
    fn ohm_is_initialized() -> i32;
    fn ohm_update() -> i32;
    fn ohm_cpu_temperature() -> f32;
    fn ohm_gpu_temperature() -> f32;
    fn ohm_mainboard_temperature() -> f32;
    fn ohm_cpu_power() -> f32;
    fn ohm_cpu_core_clocks(buffer: *mut f32, capacity: i32) -> i32;
    fn ohm_cpu_core_temperatures(buffer: *mut f32, capacity: i32) -> i32;
    fn ohm_cpu_fan_rpm() -> f32;
    fn ohm_gpu_name(buffer: *mut u16, capacity: i32) -> i32;
    fn ohm_gpu_hotspot_temperature() -> f32;
    fn ohm_gpu_core_clock_mhz() -> f32;
    fn ohm_gpu_memory_clock_mhz() -> f32;
    fn ohm_gpu_power() -> f32;
    fn ohm_gpu_fan_rpm() -> f32;
    fn ohm_gpu_vram_used_mb() -> f32;
    fn ohm_gpu_vram_total_mb() -> f32;
    fn ohm_gpu_vram_temperature() -> f32;
    fn ohm_memory_temperature() -> f32;
}

/// 硬件传感器数据源。默认实现返回空值；接入 C++/CLI 桥接后读取 LibreHardwareMonitor。
pub trait HardwareSource: Send {
    fn collect(&mut self) -> Result<HardwareSnapshot>;
}

#[derive(Debug, Default)]
pub struct NullHardwareSource;

impl HardwareSource for NullHardwareSource {
    fn collect(&mut self) -> Result<HardwareSnapshot> {
        Ok(HardwareSnapshot::default())
    }
}

/// 通过 C++/CLI 桥接调用 LibreHardwareMonitor 读取温度、功耗、电压和风扇。
pub struct LibreHardwareMonitorSource;

impl Default for LibreHardwareMonitorSource {
    fn default() -> Self {
        Self::new()
    }
}

impl LibreHardwareMonitorSource {
    pub fn new() -> Self {
        unsafe {
            ohm_init();
        }
        Self
    }

    fn valid(value: f32) -> Option<f32> {
        if value > 0.0 { Some(value) } else { None }
    }

    fn megabytes_to_bytes(value: Option<f32>) -> Option<u64> {
        value.map(|megabytes| (megabytes as f64 * 1024.0 * 1024.0) as u64)
    }

    fn core_clocks() -> Vec<f32> {
        let mut buffer = vec![0.0f32; 64];
        let count = unsafe { ohm_cpu_core_clocks(buffer.as_mut_ptr(), buffer.len() as i32) };
        if count <= 0 {
            return Vec::new();
        }
        buffer.truncate(count as usize);
        buffer
    }

    fn core_temperatures() -> Vec<f32> {
        let mut buffer = vec![0.0f32; 64];
        let count = unsafe { ohm_cpu_core_temperatures(buffer.as_mut_ptr(), buffer.len() as i32) };
        if count <= 0 {
            return Vec::new();
        }
        buffer.truncate(count as usize);
        buffer
    }

    fn gpu_name() -> Option<String> {
        let mut buffer = vec![0u16; 128];
        let length = unsafe { ohm_gpu_name(buffer.as_mut_ptr(), buffer.len() as i32) };
        if length <= 0 {
            return None;
        }
        let name = String::from_utf16_lossy(&buffer[..length as usize]);
        (!name.is_empty()).then_some(name)
    }
}

impl Drop for LibreHardwareMonitorSource {
    fn drop(&mut self) {
        unsafe { ohm_close() }
    }
}

impl HardwareSource for LibreHardwareMonitorSource {
    fn collect(&mut self) -> Result<HardwareSnapshot> {
        unsafe {
            if ohm_is_initialized() != 1 {
                return Err(CollectorError::Temperature(
                    "LibreHardwareMonitor bridge not initialized".into(),
                ));
            }
            if ohm_update() != 0 {
                return Err(CollectorError::Temperature(
                    "LibreHardwareMonitor update failed".into(),
                ));
            }
            let mut aida_sensors = aida64_sensor_values();
            let cpu_core_voltage = parse_aida64_cpu_core_voltage(&aida_sensors);
            aida_sensors.retain(|sensor| !(sensor.kind == "volt" && sensor.label == "CPU Core"));
            Ok(HardwareSnapshot {
                aida_sensors,
                cpu_temperature: Self::valid(ohm_cpu_temperature()),
                gpu_temperature: Self::valid(ohm_gpu_temperature()),
                motherboard_temperature: Self::valid(ohm_mainboard_temperature()),
                cpu_power_watts: Self::valid(ohm_cpu_power()),
                cpu_core_voltage_volts: cpu_core_voltage,
                cpu_core_clocks_mhz: Self::core_clocks(),
                cpu_core_temperatures: Self::core_temperatures(),
                cpu_fan_rpm: Self::valid(ohm_cpu_fan_rpm()),
                gpu_name: Self::gpu_name(),
                gpu_hotspot_temperature: Self::valid(ohm_gpu_hotspot_temperature()),
                gpu_core_frequency_mhz: Self::valid(ohm_gpu_core_clock_mhz()),
                gpu_memory_frequency_mhz: Self::valid(ohm_gpu_memory_clock_mhz()),
                gpu_power_watts: Self::valid(ohm_gpu_power()),
                gpu_fan_rpm: Self::valid(ohm_gpu_fan_rpm()),
                gpu_vram_used_bytes: Self::megabytes_to_bytes(Self::valid(ohm_gpu_vram_used_mb())),
                gpu_vram_total_bytes: Self::megabytes_to_bytes(
                    Self::valid(ohm_gpu_vram_total_mb()),
                ),
                gpu_vram_temperature: Self::valid(ohm_gpu_vram_temperature()),
                memory_temperature: Self::valid(ohm_memory_temperature()),
            })
        }
    }
}
