use std::time::Instant;

use crate::cpu::CpuCollector;
use crate::error::Result;
use crate::memory::MemoryCollector;
use crate::net::{AdapterSelection, NetCollector};
use crate::temp::{HardwareSource, LibreHardwareMonitorSource, NullHardwareSource};
use xn_model::SystemSnapshot;

pub struct Collector {
    pub net: NetCollector,
    pub cpu: CpuCollector,
    pub memory: MemoryCollector,
    pub hardware: Box<dyn HardwareSource>,
}

impl Collector {
    pub fn new(selection: AdapterSelection) -> Self {
        Self {
            net: NetCollector::new(selection),
            cpu: CpuCollector::new(),
            memory: MemoryCollector::new(),
            hardware: Box::new(LibreHardwareMonitorSource::new()),
        }
    }

    /// 创建不带硬件传感器的 Collector（用于桥接 DLL 不可用时）。
    pub fn without_hardware(selection: AdapterSelection) -> Self {
        Self {
            hardware: Box::new(NullHardwareSource),
            ..Self::new(selection)
        }
    }

    pub fn with_hardware_source(mut self, source: Box<dyn HardwareSource>) -> Self {
        self.hardware = source;
        self
    }

    pub fn collect(&mut self) -> Result<SystemSnapshot> {
        let net = self.net.collect()?;
        let hardware = self.hardware.collect().unwrap_or_default();
        let mut cpu = self.cpu.collect()?;
        let (performance_mhz, efficiency_mhz) =
            crate::cpu::split_core_frequencies(&hardware.cpu_core_clocks_mhz);
        cpu.performance_frequency_mhz = performance_mhz;
        cpu.efficiency_frequency_mhz = efficiency_mhz;
        let (performance_frequencies, efficiency_frequencies) =
            crate::cpu::split_core_lists(&hardware.cpu_core_clocks_mhz);
        cpu.performance_frequencies_mhz = performance_frequencies;
        cpu.efficiency_frequencies_mhz = efficiency_frequencies;
        // 逐核温度优先取 AIDA64（LibreHardwareMonitor 在部分平台拿不到核心温度）
        let aida_core_temperatures = crate::temp::aida_core_temperatures(&hardware.aida_sensors);
        let core_temperatures = if aida_core_temperatures.is_empty() {
            hardware.cpu_core_temperatures.as_slice()
        } else {
            aida_core_temperatures.as_slice()
        };
        let (performance_temperatures, efficiency_temperatures) =
            crate::cpu::split_core_lists(core_temperatures);
        cpu.performance_temperatures = performance_temperatures;
        cpu.efficiency_temperatures = efficiency_temperatures;
        let mut memory = self.memory.collect()?;
        memory.temperature = hardware.memory_temperature;
        let mut gpu = xn_model::GpuSnapshot::default();
        gpu.name = hardware.gpu_name.clone();
        gpu.temperature = hardware.gpu_temperature;
        gpu.hotspot_temperature = hardware.gpu_hotspot_temperature;
        gpu.core_frequency_mhz = hardware.gpu_core_frequency_mhz;
        gpu.memory_frequency_mhz = hardware.gpu_memory_frequency_mhz;
        gpu.power_watts = hardware.gpu_power_watts;
        gpu.fan_rpm = hardware.gpu_fan_rpm;
        gpu.vram_used_bytes = hardware.gpu_vram_used_bytes;
        gpu.vram_total_bytes = hardware.gpu_vram_total_bytes;
        gpu.vram_temperature = hardware.gpu_vram_temperature;

        Ok(SystemSnapshot {
            timestamp: Instant::now(),
            net,
            cpu,
            memory,
            gpu,
            hardware,
        })
    }
}
