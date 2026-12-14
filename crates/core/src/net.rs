use std::time::Instant;

use windows::Win32::NetworkManagement::IpHelper::{GetIfTable, MIB_IFROW, MIB_IFTABLE};

use crate::adapter::{AdapterInfo, enumerate_adapters};
use crate::error::{CollectorError, Result};
use aida_model::NetworkSnapshot;

const ERROR_SUCCESS: u32 = 0;
const IF_OPER_STATUS_OPERATIONAL: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterSelection {
    Auto,
    ByName(String),
    All,
}

pub struct NetCollector {
    selection: AdapterSelection,
    adapters: Vec<AdapterInfo>,
    buffer: Vec<u8>,
    selected_index: Option<usize>,
    prev_in: u64,
    prev_out: u64,
    prev_time: Option<Instant>,
    zero_speed_ticks: u32,
}

impl NetCollector {
    pub fn new(selection: AdapterSelection) -> Self {
        let adapters = enumerate_adapters().unwrap_or_default();
        let mut buffer = vec![0u8; std::mem::size_of::<MIB_IFTABLE>() + 512];
        let _ = Self::fill_if_table(&mut buffer);

        Self {
            selection,
            adapters,
            buffer,
            selected_index: None,
            prev_in: 0,
            prev_out: 0,
            prev_time: None,
            zero_speed_ticks: 0,
        }
    }

    pub fn adapter_names(&self) -> Vec<String> {
        self.adapters
            .iter()
            .map(|a| a.description.clone())
            .collect()
    }

    pub fn collect(&mut self) -> Result<NetworkSnapshot> {
        Self::fill_if_table(&mut self.buffer)?;
        let rows = self.if_rows();

        if self.selection == AdapterSelection::Auto {
            let best = rows
                .iter()
                .filter(|r| r.dwOperStatus.0 == IF_OPER_STATUS_OPERATIONAL)
                .max_by_key(|r| r.dwInOctets as u64 + r.dwOutOctets as u64);
            if let Some(best) = best {
                self.selected_index = self
                    .adapters
                    .iter()
                    .position(|a| a.index == best.dwIndex)
                    .or(Some(best.dwIndex as usize));
            }
        }

        let (in_bytes, out_bytes, name) = match &self.selection {
            AdapterSelection::All => {
                let (mut i, mut o) = (0u64, 0u64);
                for row in &rows {
                    i = i.saturating_add(row.dwInOctets as u64);
                    o = o.saturating_add(row.dwOutOctets as u64);
                }
                (i, o, "全部网卡".to_string())
            }
            AdapterSelection::ByName(name) => {
                let idx = self
                    .adapters
                    .iter()
                    .position(|a| &a.description == name)
                    .ok_or_else(|| CollectorError::AdapterNotFound(name.clone()))?;
                let adapter = &self.adapters[idx];
                let row = rows
                    .iter()
                    .find(|r| r.dwIndex == adapter.index)
                    .ok_or_else(|| CollectorError::AdapterNotFound(name.clone()))?;
                (row.dwInOctets as u64, row.dwOutOctets as u64, name.clone())
            }
            AdapterSelection::Auto => {
                let idx = self.selected_index.unwrap_or(0);
                let adapter = self.adapters.get(idx);
                let name = adapter
                    .map(|a| a.description.clone())
                    .unwrap_or_else(|| "自动选择".to_string());
                let row = adapter.and_then(|a| rows.iter().find(|r| r.dwIndex == a.index));
                (
                    row.map(|r| r.dwInOctets as u64).unwrap_or(0),
                    row.map(|r| r.dwOutOctets as u64).unwrap_or(0),
                    name,
                )
            }
        };

        let now = Instant::now();
        let mut download_bps = 0u64;
        let mut upload_bps = 0u64;
        if let Some(prev_time) = self.prev_time {
            let elapsed = now.duration_since(prev_time).as_millis().max(1) as u64;
            if in_bytes >= self.prev_in && out_bytes >= self.prev_out {
                download_bps = (in_bytes - self.prev_in) * 1000 / elapsed;
                upload_bps = (out_bytes - self.prev_out) * 1000 / elapsed;
            }
        }

        if download_bps == 0 && upload_bps == 0 {
            self.zero_speed_ticks += 1;
        } else {
            self.zero_speed_ticks = 0;
        }

        self.prev_in = in_bytes;
        self.prev_out = out_bytes;
        self.prev_time = Some(now);

        Ok(NetworkSnapshot {
            adapter_name: name,
            download_bps,
            upload_bps,
            total_download_bytes: in_bytes,
            total_upload_bytes: out_bytes,
        })
    }

    fn ensure_if_table_capacity(buffer: &mut Vec<u8>) {
        let mut size: u32 = 0;
        unsafe {
            GetIfTable(None, &mut size, false);
        }
        if size as usize > buffer.len() {
            buffer.resize(size as usize, 0);
        }
    }

    fn fill_if_table(buffer: &mut Vec<u8>) -> Result<()> {
        Self::ensure_if_table_capacity(buffer);
        unsafe {
            let table_ptr = buffer.as_mut_ptr() as *mut MIB_IFTABLE;
            let mut size = buffer.len() as u32;
            let status = GetIfTable(Some(table_ptr), &mut size, false);
            if status != ERROR_SUCCESS {
                return Err(CollectorError::IfTable(format!(
                    "GetIfTable failed with code {status}"
                )));
            }
            Ok(())
        }
    }

    fn if_rows(&self) -> Vec<MIB_IFROW> {
        unsafe {
            let table = &*(self.buffer.as_ptr() as *const MIB_IFTABLE);
            let row_size = std::mem::size_of::<MIB_IFROW>();
            let base = self
                .buffer
                .as_ptr()
                .add(std::mem::offset_of!(MIB_IFTABLE, table));
            (0..table.dwNumEntries as usize)
                .map(|i| std::ptr::read_unaligned(base.add(i * row_size) as *const MIB_IFROW))
                .collect()
        }
    }
}
