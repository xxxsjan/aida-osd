use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{
    CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation,
};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetSystemInfo, RelationProcessorCore, SYSTEM_INFO,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::error::{CollectorError, Result};
use crate::pdh::PdhQuery;
use aida_model::CpuSnapshot;

pub struct CpuCollector {
    usage_query: Option<PdhQuery>,
    freq_query: Option<PdhQuery>,
    max_freq_ghz: f32,
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
}

impl Default for CpuCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuCollector {
    pub fn new() -> Self {
        let usage_query = PdhQuery::new(r"\Processor Information(_Total)\% Processor Utility")
            .or_else(|_| PdhQuery::new(r"\Processor Information(_Total)\% Processor Time"))
            .ok();
        let freq_query =
            PdhQuery::new(r"\Processor Information(_Total)\% Processor Performance").ok();
        let max_freq_ghz = Self::query_max_frequency().unwrap_or(0.0);

        Self {
            usage_query,
            freq_query,
            max_freq_ghz,
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
        }
    }

    pub fn collect(&mut self) -> Result<CpuSnapshot> {
        let usage_percent = match self.usage_query.as_mut() {
            Some(query) => query
                .value()
                .ok()
                .map(|v| v.clamp(0.0, 100.0) as f32)
                .unwrap_or_else(|| self.usage_from_system_times()),
            None => self.usage_from_system_times(),
        };

        let frequency_ghz = self.freq_query.as_mut().and_then(|query| {
            query
                .value()
                .ok()
                .map(|v| (v / 100.0 * self.max_freq_ghz as f64) as f32)
        });

        Ok(CpuSnapshot {
            usage_percent,
            frequency_ghz,
            ..CpuSnapshot::default()
        })
    }

    fn usage_from_system_times(&mut self) -> f32 {
        unsafe {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0.0;
            }

            let idle_v = filetime_to_u64(&idle);
            let kernel_v = filetime_to_u64(&kernel);
            let user_v = filetime_to_u64(&user);

            let idle_delta = idle_v.wrapping_sub(self.prev_idle);
            let kernel_delta = kernel_v.wrapping_sub(self.prev_kernel);
            let user_delta = user_v.wrapping_sub(self.prev_user);
            self.prev_idle = idle_v;
            self.prev_kernel = kernel_v;
            self.prev_user = user_v;

            let total = kernel_delta.wrapping_add(user_delta);
            if total == 0 {
                return 0.0;
            }
            let used = total.wrapping_sub(idle_delta);
            ((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
        }
    }

    fn query_max_frequency() -> Result<f32> {
        let processors = processor_power_information()?;
        let max_mhz = processors.iter().map(|info| info.MaxMhz).max().unwrap_or(0);
        Ok(max_mhz as f32 / 1000.0)
    }
}

fn processor_power_information() -> Result<Vec<PROCESSOR_POWER_INFORMATION>> {
    unsafe {
        let mut info = SYSTEM_INFO::default();
        GetSystemInfo(&mut info);
        let count = info.dwNumberOfProcessors as usize;
        if count == 0 {
            return Err(CollectorError::PowerInformation(
                "no processors reported".into(),
            ));
        }

        let mut processors = vec![PROCESSOR_POWER_INFORMATION::default(); count];
        let status = CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(processors.as_mut_ptr() as *mut core::ffi::c_void),
            (std::mem::size_of::<PROCESSOR_POWER_INFORMATION>() * count) as u32,
        );
        if !status.is_ok() {
            return Err(CollectorError::PowerInformation(format!(
                "CallNtPowerInformation failed: {status:?}"
            )));
        }

        Ok(processors)
    }
}

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

pub fn split_core_frequencies(clocks: &[f32]) -> (Option<f32>, Option<f32>) {
    let classes = core_classes();
    if classes.is_empty() || classes.len() != clocks.len() {
        return (None, None);
    }

    let mut performance = (0.0f32, 0usize);
    let mut efficiency = (0.0f32, 0usize);
    for (clock, is_efficiency) in clocks.iter().zip(classes) {
        if *clock <= 0.0 {
            continue;
        }
        let target = if *is_efficiency {
            &mut efficiency
        } else {
            &mut performance
        };
        target.0 += clock;
        target.1 += 1;
    }

    (
        (performance.1 > 0).then_some(performance.0 / performance.1 as f32),
        (efficiency.1 > 0).then_some(efficiency.0 / efficiency.1 as f32),
    )
}

/// 按性能核 / 能效核拆分逐核数据，返回 (性能核, 能效核) 两个列表。
pub fn split_core_lists(values: &[f32]) -> (Vec<f32>, Vec<f32>) {
    if values.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let classes = core_classes();
    if classes.len() != values.len() {
        // 数据源的核心数与系统枚举不一致时无法定位 P/E 边界，整列归入性能核避免丢数据
        return (values.to_vec(), Vec::new());
    }

    let mut performance = Vec::new();
    let mut efficiency = Vec::new();
    for (value, is_efficiency) in values.iter().zip(classes) {
        if *is_efficiency {
            efficiency.push(*value);
        } else {
            performance.push(*value);
        }
    }
    (performance, efficiency)
}

fn core_classes() -> &'static [bool] {
    static CLASSES: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    CLASSES.get_or_init(|| {
        let mut cores = processor_core_efficiency_classes();
        if cores.is_empty() {
            return Vec::new();
        }
        cores.sort_unstable_by_key(|(lp, _)| *lp);
        let min = cores.iter().map(|(_, class)| *class).min().unwrap_or(0);
        let max = cores.iter().map(|(_, class)| *class).max().unwrap_or(0);
        let hybrid = max > min;
        cores
            .into_iter()
            .map(|(_, class)| hybrid && class == min)
            .collect()
    })
}

fn processor_core_efficiency_classes() -> Vec<(u64, u8)> {
    unsafe {
        let mut length = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut length);
        if length == 0 {
            return Vec::new();
        }

        let word_size = std::mem::size_of::<usize>();
        let mut buffer = vec![0usize; (length as usize).div_ceil(word_size)];
        let status = GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            Some(buffer.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX),
            &mut length,
        );
        if status.is_err() {
            return Vec::new();
        }

        let bytes = buffer.as_ptr() as *const u8;
        let mut offset = 0usize;
        let mut cores = Vec::new();
        while offset + 8 <= length as usize {
            let entry = &*(bytes.add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            let size = entry.Size as usize;
            if size == 0 || offset + size > length as usize {
                break;
            }

            if entry.Relationship == RelationProcessorCore {
                let processor = entry.Anonymous.Processor;
                let class = processor.EfficiencyClass;
                let group_count = (processor.GroupCount as usize).min(64);
                let masks = std::slice::from_raw_parts(processor.GroupMask.as_ptr(), group_count);
                let mut first_lp = None;
                for affinity in masks {
                    for bit in 0..64u32 {
                        if affinity.Mask & (1usize << bit) != 0 {
                            let lp = affinity.Group as u64 * 64 + bit as u64;
                            first_lp = Some(first_lp.map_or(lp, |value: u64| value.min(lp)));
                        }
                    }
                }
                if let Some(lp) = first_lp {
                    cores.push((lp, class));
                }
            }

            offset += size;
        }

        cores
    }
}
