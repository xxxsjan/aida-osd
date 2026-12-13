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
use xn_model::CpuSnapshot;

struct EfficiencyCore {
    processor_number: u32,
    usage_query: Option<PdhQuery>,
}

pub struct CpuCollector {
    usage_query: Option<PdhQuery>,
    freq_query: Option<PdhQuery>,
    max_freq_ghz: f32,
    efficiency_cores: Vec<EfficiencyCore>,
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
        let efficiency_cores = Self::query_efficiency_cores();

        Self {
            usage_query,
            freq_query,
            max_freq_ghz,
            efficiency_cores,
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

        let e_core_usage_percent = self.efficiency_usage();
        let e_core_frequency_ghz = self.efficiency_frequency();

        Ok(CpuSnapshot {
            usage_percent,
            frequency_ghz,
            e_core_usage_percent,
            e_core_frequency_ghz,
        })
    }

    fn efficiency_usage(&mut self) -> Option<f32> {
        if self.efficiency_cores.is_empty() {
            return None;
        }

        let mut total = 0.0;
        let mut count = 0;
        for core in &mut self.efficiency_cores {
            if let Some(query) = core.usage_query.as_mut()
                && let Ok(value) = query.value()
            {
                total += value.clamp(0.0, 100.0) as f32;
                count += 1;
            }
        }

        (count > 0).then_some(total / count as f32)
    }

    fn efficiency_frequency(&self) -> Option<f32> {
        if self.efficiency_cores.is_empty() {
            return None;
        }

        let processors = processor_power_information().ok()?;
        let mut total = 0.0;
        let mut count = 0;
        for info in processors {
            if info.CurrentMhz == 0 {
                continue;
            }
            if self
                .efficiency_cores
                .iter()
                .any(|core| core.processor_number == info.Number)
            {
                total += info.CurrentMhz as f32;
                count += 1;
            }
        }

        (count > 0).then_some(total / count as f32 / 1000.0)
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

    fn query_efficiency_cores() -> Vec<EfficiencyCore> {
        let cores = processor_core_efficiency();
        let Some(min_class) = cores.iter().map(|(class, _, _)| *class).min() else {
            return Vec::new();
        };
        let max_class = cores
            .iter()
            .map(|(class, _, _)| *class)
            .max()
            .unwrap_or(min_class);
        if min_class == max_class {
            return Vec::new();
        }

        cores
            .into_iter()
            .filter(|(class, _, _)| *class == min_class)
            .map(|(_, group, index)| {
                let usage_query = PdhQuery::new(&format!(
                    r"\Processor Information({group},{index})\% Processor Utility"
                ))
                .or_else(|_| {
                    PdhQuery::new(&format!(
                        r"\Processor Information({group},{index})\% Processor Time"
                    ))
                })
                .ok();
                EfficiencyCore {
                    processor_number: group as u32 * 64 + index,
                    usage_query,
                }
            })
            .collect()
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

fn processor_core_efficiency() -> Vec<(u8, u16, u32)> {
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
                let efficiency_class = processor.EfficiencyClass;
                let group_count = (processor.GroupCount as usize).min(64);
                let masks = std::slice::from_raw_parts(processor.GroupMask.as_ptr(), group_count);
                for affinity in masks {
                    for bit in 0..64u32 {
                        if affinity.Mask & (1usize << bit) != 0 {
                            cores.push((efficiency_class, affinity.Group, bit));
                        }
                    }
                }
            }

            offset += size;
        }

        cores
    }
}

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}
