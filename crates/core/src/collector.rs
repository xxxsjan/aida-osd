use std::time::Instant;

use crate::cpu::CpuCollector;
use crate::error::Result;
use crate::gpu::GpuCollector;
use crate::memory::MemoryCollector;
use crate::net::{AdapterSelection, NetCollector};
use crate::temp::{HardwareSource, LibreHardwareMonitorSource, NullHardwareSource};
use xn_model::SystemSnapshot;

pub struct Collector {
    pub net: NetCollector,
    pub cpu: CpuCollector,
    pub memory: MemoryCollector,
    pub gpu: GpuCollector,
    pub hardware: Box<dyn HardwareSource>,
}

impl Collector {
    pub fn new(selection: AdapterSelection) -> Self {
        Self {
            net: NetCollector::new(selection),
            cpu: CpuCollector::new(),
            memory: MemoryCollector::new(),
            gpu: GpuCollector::new(),
            hardware: Box::new(LibreHardwareMonitorSource::new()),
        }
    }

    /// 创建不带硬件传感器的 Collector（用于桥接 DLL 不可用时）。
    pub fn without_hardware(selection: AdapterSelection) -> Self {
        Self {
            hardware: Box::new(NullHardwareSource),
            ..Self::new(selection)
        }
    }

    pub fn with_hardware_source(mut self, source: Box<dyn HardwareSource>) -> Self {
        self.hardware = source;
        self
    }

    pub fn collect(&mut self) -> Result<SystemSnapshot> {
        let net = self.net.collect()?;
        let cpu = self.cpu.collect()?;
        let memory = self.memory.collect()?;
        let gpu = self.gpu.collect().ok().flatten();
        let hardware = self.hardware.collect().unwrap_or_default();

        Ok(SystemSnapshot {
            timestamp: Instant::now(),
            net,
            cpu,
            memory,
            gpu,
            hardware,
        })
    }
}
