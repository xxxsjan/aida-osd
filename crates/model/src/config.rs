use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayConfig {
    pub show_download: bool,
    pub show_upload: bool,
    pub show_cpu: bool,
    pub show_memory: bool,
    pub show_cpu_temp: bool,
    pub show_gpu_temp: bool,
    pub show_board_temp: bool,
    #[serde(default)]
    pub show_cpu_frequency: bool,
    #[serde(default)]
    pub show_cpu_power: bool,
    #[serde(default)]
    pub show_cpu_fan: bool,
    #[serde(default = "default_true")]
    pub show_cpu_core_voltage: bool,
    #[serde(default)]
    pub show_cpu_p_frequency: bool,
    #[serde(default)]
    pub show_cpu_e_frequency: bool,
    #[serde(default)]
    pub show_gpu_hotspot_temp: bool,
    #[serde(default)]
    pub show_gpu_frequency: bool,
    #[serde(default)]
    pub show_gpu_power: bool,
    #[serde(default)]
    pub show_gpu_fan: bool,
    #[serde(default)]
    pub show_gpu_vram_usage: bool,
    #[serde(default)]
    pub show_gpu_vram_used: bool,
    #[serde(default)]
    pub show_gpu_vram_temp: bool,
    #[serde(default)]
    pub show_gpu_vram_frequency: bool,
    #[serde(default)]
    pub show_memory_temp: bool,
    #[serde(default)]
    pub aida_sensor_ids: Vec<String>,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            show_download: true,
            show_upload: true,
            show_cpu: true,
            show_memory: true,
            show_cpu_temp: true,
            show_gpu_temp: true,
            show_board_temp: false,
            show_cpu_frequency: false,
            show_cpu_power: false,
            show_cpu_fan: false,
            show_cpu_core_voltage: true,
            show_cpu_p_frequency: false,
            show_cpu_e_frequency: false,
            show_gpu_hotspot_temp: false,
            show_gpu_frequency: false,
            show_gpu_power: false,
            show_gpu_fan: false,
            show_gpu_vram_usage: false,
            show_gpu_vram_used: false,
            show_gpu_vram_temp: false,
            show_gpu_vram_frequency: false,
            show_memory_temp: false,
            aida_sensor_ids: Vec::new(),
        }
    }
}

impl DisplayConfig {
    pub fn path() -> PathBuf {
        let dir = dirs_config_dir();
        let _ = std::fs::create_dir_all(&dir);
        dir.join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn default_true() -> bool {
    true
}

fn dirs_config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("xn-monitor")
    } else {
        PathBuf::from(".")
    }
}
