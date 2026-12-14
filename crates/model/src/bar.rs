use crate::config::PanelId;

#[derive(Debug, Clone)]
pub struct BarSpec {
    pub width: f32,
    pub background: u32,
    pub groups: Vec<GroupSpec>,
    pub placeholder: Option<PlaceholderSpec>,
}

#[derive(Debug, Clone)]
pub struct GroupSpec {
    pub panel: PanelId,
    pub label: String,
    pub width: f32,
    pub justify_between: bool,
    pub items: Vec<ItemSpec>,
    /// 可点击展开面板的指标：(items 下标, 面板目标)
    pub actions: Vec<(usize, PanelTarget)>,
}

#[derive(Debug, Clone)]
pub struct ItemSpec {
    pub text: String,
    pub color: u32,
}

#[derive(Debug, Clone)]
pub struct PlaceholderSpec {
    pub text: String,
    pub color: u32,
}

/// 点击长条指标后在下方展开的数据面板
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelTarget {
    CpuTemperatures,
    PerformanceFrequencies,
    EfficiencyFrequencies,
}
