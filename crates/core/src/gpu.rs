use std::collections::HashMap;

use crate::error::Result;
use crate::pdh::PdhQuery;
use aida_model::GpuSnapshot;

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

    pub fn collect(&mut self) -> Result<GpuSnapshot> {
        let mut snapshot = GpuSnapshot::default();
        let Some(query) = self.query.as_mut() else {
            return Ok(snapshot);
        };

        let Ok(values) = query.values() else {
            return Ok(snapshot);
        };

        // 每个实例是某个进程、某个 GPU、某种引擎；先按 GPU 聚合，再区分 3D 与全部引擎
        let mut per_gpu: HashMap<String, (f64, f64)> = HashMap::new();
        for item in values {
            let Some((prefix, engine)) = item.name.split_once("_engtype_") else {
                continue;
            };
            let gpu_key = prefix
                .rsplit_once("_eng_")
                .map(|(gpu, _)| gpu)
                .unwrap_or(prefix)
                .to_string();
            let entry = per_gpu.entry(gpu_key).or_insert((0.0, 0.0));
            entry.0 += item.value;
            if engine.eq_ignore_ascii_case("3d") {
                entry.1 += item.value;
            }
        }

        let total = per_gpu
            .values()
            .map(|(total, _)| *total)
            .fold(0.0f64, f64::max);
        let d3d = per_gpu.values().map(|(_, d3d)| *d3d).fold(0.0f64, f64::max);
        snapshot.usage_percent = Some((total.round() as f32).clamp(0.0, 100.0));
        snapshot.d3d_usage_percent = Some((d3d.round() as f32).clamp(0.0, 100.0));
        Ok(snapshot)
    }
}
