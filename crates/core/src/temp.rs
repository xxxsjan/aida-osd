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
    fn ohm_cpu_voltage() -> f32;
    fn ohm_cpu_fan_rpm() -> f32;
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
                cpu_voltage_volts: Self::valid(ohm_cpu_voltage()),
                cpu_fan_rpm: Self::valid(ohm_cpu_fan_rpm()),
            })
        }
    }
}
