use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::error::{CollectorError, Result};
use aida_model::MemorySnapshot;

pub struct MemoryCollector;

impl Default for MemoryCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&self) -> Result<MemorySnapshot> {
        unsafe {
            let mut status = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            GlobalMemoryStatusEx(&mut status).map_err(|e| {
                CollectorError::MemoryStatus(format!("GlobalMemoryStatusEx failed: {e}"))
            })?;

            let total = status.ullTotalPhys;
            let avail = status.ullAvailPhys;
            let used = total.saturating_sub(avail);

            Ok(MemorySnapshot {
                total_bytes: total,
                used_bytes: used,
                usage_percent: status.dwMemoryLoad as f32,
                temperature: None,
            })
        }
    }
}
