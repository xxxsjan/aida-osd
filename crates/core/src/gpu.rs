use std::collections::HashMap;

use crate::error::Result;
use crate::pdh::PdhQuery;

pub struct GpuCollector {
    query: Option<PdhQuery>,
}

impl Default for GpuCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuCollector {
    pub fn new() -> Self {
        Self {
            query: PdhQuery::new(r"\GPU Engine(*)\Utilization Percentage").ok(),
        }
    }

    pub fn collect(&mut self) -> Result<Option<f32>> {
        let Some(query) = self.query.as_mut() else {
            return Ok(None);
        };

        let Ok(values) = query.values() else {
            return Ok(None);
        };

        // 按实例名中 '_' 后的 GPU 名聚合，再取各 GPU 中的最大值
        let mut per_gpu: HashMap<String, f64> = HashMap::new();
        for item in values {
            let gpu_name = item
                .name
                .rsplit_once('_')
                .map(|(_, name)| name)
                .unwrap_or(&item.name)
                .to_string();
            *per_gpu.entry(gpu_name).or_insert(0.0) += item.value;
        }

        let max = per_gpu.values().copied().fold(0.0f64, f64::max);
        Ok(Some((max.round() as f32).clamp(0.0, 100.0)))
    }
}
