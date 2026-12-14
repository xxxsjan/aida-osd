use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 五个固定板块的 ID（板块间顺序硬编码，不开放排序）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelId {
    Network,
    Cpu,
    Memory,
    Gpu,
    Board,
}

impl PanelId {
    pub fn label(self) -> &'static str {
        match self {
            PanelId::Network => "网络",
            PanelId::Cpu => "CPU",
            PanelId::Memory => "内存",
            PanelId::Gpu => "GPU",
            PanelId::Board => "主板",
        }
    }

    pub fn aida_group(self) -> Option<&'static str> {
        match self {
            PanelId::Cpu => Some("CPU"),
            PanelId::Gpu => Some("GPU"),
            PanelId::Memory => Some("内存"),
            PanelId::Board => Some("主板"),
            PanelId::Network => None,
        }
    }

    pub fn render_order() -> [PanelId; 5] {
        [
            PanelId::Network,
            PanelId::Cpu,
            PanelId::Memory,
            PanelId::Gpu,
            PanelId::Board,
        ]
    }
}

/// 统一的"标签条目" — 内置指标或 AIDA 传感器
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MetricEntry {
    Builtin { key: String },
    Aida { sensor_id: String },
}

/// 单个板块的标签配置（有序）
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PanelConfig {
    pub entries: Vec<MetricEntry>,
}

/// 展示配置 — 五个板块各一个 PanelConfig
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DisplayConfig {
    pub network: PanelConfig,
    pub cpu: PanelConfig,
    pub memory: PanelConfig,
    pub gpu: PanelConfig,
    pub board: PanelConfig,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            network: PanelConfig {
                entries: vec![
                    MetricEntry::Builtin { key: "download".into() },
                    MetricEntry::Builtin { key: "upload".into() },
                ],
            },
            cpu: PanelConfig {
                entries: vec![
                    MetricEntry::Builtin { key: "cpu".into() },
                    MetricEntry::Builtin { key: "cpu_temp".into() },
                    MetricEntry::Builtin { key: "cpu_core_voltage".into() },
                ],
            },
            memory: PanelConfig { entries: vec![] },
            gpu: PanelConfig { entries: vec![] },
            board: PanelConfig { entries: vec![] },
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
        migrate_legacy_config();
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

    pub fn panel(&self, id: PanelId) -> &PanelConfig {
        match id {
            PanelId::Network => &self.network,
            PanelId::Cpu => &self.cpu,
            PanelId::Memory => &self.memory,
            PanelId::Gpu => &self.gpu,
            PanelId::Board => &self.board,
        }
    }

    pub fn panel_mut(&mut self, id: PanelId) -> &mut PanelConfig {
        match id {
            PanelId::Network => &mut self.network,
            PanelId::Cpu => &mut self.cpu,
            PanelId::Memory => &mut self.memory,
            PanelId::Gpu => &mut self.gpu,
            PanelId::Board => &mut self.board,
        }
    }
}

// ── 自定义 Deserialize：同时兼容新旧格式 ──────────────────────────────

#[derive(Debug, Deserialize)]
struct DisplayConfigLegacy {
    show_download: Option<bool>,
    show_upload: Option<bool>,
    show_cpu: Option<bool>,
    show_memory: Option<bool>,
    show_cpu_temp: Option<bool>,
    show_gpu_temp: Option<bool>,
    show_board_temp: Option<bool>,
    show_cpu_frequency: Option<bool>,
    show_cpu_power: Option<bool>,
    show_cpu_fan: Option<bool>,
    show_cpu_core_voltage: Option<bool>,
    show_cpu_p_frequency: Option<bool>,
    show_cpu_e_frequency: Option<bool>,
    show_gpu_hotspot_temp: Option<bool>,
    show_gpu_frequency: Option<bool>,
    show_gpu_power: Option<bool>,
    show_gpu_fan: Option<bool>,
    show_gpu_vram_usage: Option<bool>,
    show_gpu_vram_used: Option<bool>,
    show_gpu_vram_temp: Option<bool>,
    show_gpu_vram_frequency: Option<bool>,
    show_memory_temp: Option<bool>,
    aida_sensor_ids: Option<Vec<String>>,
}

fn b(key: &'static str) -> MetricEntry {
    MetricEntry::Builtin { key: key.into() }
}

fn add_if(list: &mut Vec<MetricEntry>, enabled: Option<bool>, entry: MetricEntry) {
    if enabled.unwrap_or(false) {
        list.push(entry);
    }
}

impl DisplayConfigLegacy {
    fn into_display_config(self) -> DisplayConfig {
        let mut network_entries = Vec::new();
        add_if(&mut network_entries, self.show_download, b("download"));
        add_if(&mut network_entries, self.show_upload, b("upload"));

        let mut cpu_entries = Vec::new();
        add_if(&mut cpu_entries, self.show_cpu, b("cpu"));
        add_if(&mut cpu_entries, self.show_cpu_temp, b("cpu_temp"));
        add_if(&mut cpu_entries, self.show_cpu_frequency, b("cpu_frequency"));
        add_if(&mut cpu_entries, self.show_cpu_p_frequency, b("cpu_p_frequency"));
        add_if(&mut cpu_entries, self.show_cpu_e_frequency, b("cpu_e_frequency"));
        add_if(&mut cpu_entries, self.show_cpu_power, b("cpu_power"));
        add_if(&mut cpu_entries, self.show_cpu_fan, b("cpu_fan"));
        add_if(&mut cpu_entries, Some(self.show_cpu_core_voltage.unwrap_or(true)), b("cpu_core_voltage"));

        let mut memory_entries = Vec::new();
        add_if(&mut memory_entries, self.show_memory, b("memory"));
        add_if(&mut memory_entries, self.show_memory_temp, b("memory_temp"));

        let mut gpu_entries = Vec::new();
        add_if(&mut gpu_entries, self.show_gpu_temp, b("gpu_temp"));
        add_if(&mut gpu_entries, self.show_gpu_hotspot_temp, b("gpu_hotspot_temp"));
        add_if(&mut gpu_entries, self.show_gpu_frequency, b("gpu_frequency"));
        add_if(&mut gpu_entries, self.show_gpu_power, b("gpu_power"));
        add_if(&mut gpu_entries, self.show_gpu_fan, b("gpu_fan"));
        add_if(&mut gpu_entries, self.show_gpu_vram_usage, b("gpu_vram_usage"));
        add_if(&mut gpu_entries, self.show_gpu_vram_used, b("gpu_vram_used"));
        add_if(&mut gpu_entries, self.show_gpu_vram_temp, b("gpu_vram_temp"));
        add_if(&mut gpu_entries, self.show_gpu_vram_frequency, b("gpu_vram_frequency"));

        let mut board_entries = Vec::new();
        add_if(&mut board_entries, self.show_board_temp, b("board_temp"));

        if let Some(ids) = self.aida_sensor_ids {
            for id in ids {
                let e = MetricEntry::Aida { sensor_id: id };
                cpu_entries.push(e.clone());
                gpu_entries.push(e.clone());
                memory_entries.push(e.clone());
                board_entries.push(e);
            }
        }

        DisplayConfig {
            network: PanelConfig { entries: network_entries },
            cpu: PanelConfig { entries: cpu_entries },
            memory: PanelConfig { entries: memory_entries },
            gpu: PanelConfig { entries: gpu_entries },
            board: PanelConfig { entries: board_entries },
        }
    }
}

impl<'de> Deserialize<'de> for DisplayConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error;
        use serde_json::Value;

        let value = Value::deserialize(deserializer)?;

        let is_new_format = value
            .get("network")
            .or_else(|| value.get("cpu"))
            .is_some();

        if is_new_format {
            let network: PanelConfig = serde_json::from_value(
                value.get("network").cloned().unwrap_or(Value::Null),
            ).map_err(Error::custom)?;
            let cpu: PanelConfig = serde_json::from_value(
                value.get("cpu").cloned().unwrap_or(Value::Null),
            ).map_err(Error::custom)?;
            let memory: PanelConfig = serde_json::from_value(
                value.get("memory").cloned().unwrap_or(Value::Null),
            ).map_err(Error::custom)?;
            let gpu: PanelConfig = serde_json::from_value(
                value.get("gpu").cloned().unwrap_or(Value::Null),
            ).map_err(Error::custom)?;
            let board: PanelConfig = serde_json::from_value(
                value.get("board").cloned().unwrap_or(Value::Null),
            ).map_err(Error::custom)?;

            Ok(DisplayConfig { network, cpu, memory, gpu, board })
        } else {
            let legacy: DisplayConfigLegacy =
                serde_json::from_value(value).map_err(Error::custom)?;
            Ok(legacy.into_display_config())
        }
    }
}

fn dirs_config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("aida-osd")
    } else {
        PathBuf::from(".")
    }
}

fn legacy_config_dir() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(appdata).join("xn-monitor"))
}

/// 把旧目录的配置复制到新目录一次，保留用户已勾选的指标。
fn migrate_legacy_config() {
    let Some(legacy) = legacy_config_dir() else {
        return;
    };
    let legacy_file = legacy.join("config.json");
    let target = dirs_config_dir().join("config.json");
    if !legacy_file.exists() || target.exists() {
        return;
    }
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = std::fs::read_to_string(&legacy_file) {
        let _ = std::fs::write(&target, text);
    }
}
