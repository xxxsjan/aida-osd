use crate::error::{CollectorError, Result};
use xn_model::HardwareSnapshot;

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
    fn ohm_cpu_core_voltage() -> f32;
    fn ohm_cpu_core_clocks(buffer: *mut f32, capacity: i32) -> i32;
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
            Ok(HardwareSnapshot {
                cpu_temperature: Self::valid(ohm_cpu_temperature()),
                gpu_temperature: Self::valid(ohm_gpu_temperature()),
                motherboard_temperature: Self::valid(ohm_mainboard_temperature()),
                cpu_power_watts: Self::valid(ohm_cpu_power()),
                cpu_vid_voltage_volts: Self::valid(ohm_cpu_core_voltage()),
                cpu_core_clocks_mhz: Self::core_clocks(),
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
