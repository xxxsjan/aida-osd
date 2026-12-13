use std::time::Instant;

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub timestamp: Instant,
    pub net: NetworkSnapshot,
    pub cpu: CpuSnapshot,
    pub memory: MemorySnapshot,
    pub gpu: Option<f32>,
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
    pub e_core_usage_percent: Option<f32>,
    pub e_core_frequency_ghz: Option<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct MemorySnapshot {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareSnapshot {
    pub cpu_temperature: Option<f32>,
    pub gpu_temperature: Option<f32>,
    pub motherboard_temperature: Option<f32>,
    pub cpu_power_watts: Option<f32>,
    pub cpu_voltage_volts: Option<f32>,
    pub cpu_fan_rpm: Option<f32>,
}
