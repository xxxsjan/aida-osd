use std::time::Instant;

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub timestamp: Instant,
    pub net: NetworkSnapshot,
    pub cpu: CpuSnapshot,
    pub memory: MemorySnapshot,
    pub gpu: GpuSnapshot,
    pub hardware: HardwareSnapshot,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkSnapshot {
    pub adapter_name: String,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub total_download_bytes: u64,
    pub total_upload_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CpuSnapshot {
    pub usage_percent: f32,
    pub frequency_ghz: Option<f32>,
    pub performance_frequency_mhz: Option<f32>,
    pub efficiency_frequency_mhz: Option<f32>,
    /// 各性能核频率（MHz），按核心顺序排列
    pub performance_frequencies_mhz: Vec<f32>,
    /// 各能效核频率（MHz），按核心顺序排列
    pub efficiency_frequencies_mhz: Vec<f32>,
    /// 各性能核温度（°C），按核心顺序排列
    pub performance_temperatures: Vec<f32>,
    /// 各能效核温度（°C），按核心顺序排列
    pub efficiency_temperatures: Vec<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct MemorySnapshot {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: f32,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct GpuSnapshot {
    pub name: Option<String>,
    pub temperature: Option<f32>,
    pub hotspot_temperature: Option<f32>,
    pub core_frequency_mhz: Option<f32>,
    pub memory_frequency_mhz: Option<f32>,
    pub power_watts: Option<f32>,
    pub fan_rpm: Option<f32>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub vram_temperature: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AidaSensor {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub group: String,
    pub value: f32,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareSnapshot {
    pub aida_sensors: Vec<AidaSensor>,
    pub cpu_temperature: Option<f32>,
    pub gpu_temperature: Option<f32>,
    pub motherboard_temperature: Option<f32>,
    pub cpu_power_watts: Option<f32>,
    pub cpu_core_voltage_volts: Option<f32>,
    pub cpu_fan_rpm: Option<f32>,
    pub gpu_name: Option<String>,
    pub gpu_hotspot_temperature: Option<f32>,
    pub gpu_core_frequency_mhz: Option<f32>,
    pub gpu_memory_frequency_mhz: Option<f32>,
    pub gpu_power_watts: Option<f32>,
    pub gpu_fan_rpm: Option<f32>,
    pub gpu_vram_used_bytes: Option<u64>,
    pub gpu_vram_total_bytes: Option<u64>,
    pub gpu_vram_temperature: Option<f32>,
    pub memory_temperature: Option<f32>,
    pub cpu_core_clocks_mhz: Vec<f32>,
    pub cpu_core_temperatures: Vec<f32>,
}
