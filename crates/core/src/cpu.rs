use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{
    CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation,
};
use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::error::{CollectorError, Result};
use crate::pdh::PdhQuery;
use xn_model::CpuSnapshot;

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
