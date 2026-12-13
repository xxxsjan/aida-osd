use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
    PdhAddCounterW, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::core::PCWSTR;

use crate::error::{CollectorError, Result};

const ERROR_SUCCESS: u32 = 0;

#[derive(Debug, Clone)]
pub struct CounterValue {
    pub name: String,
    pub value: f64,
}

pub struct PdhQuery {
    query: isize,
    counter: isize,
}

impl PdhQuery {
    pub fn new(counter_path: &str) -> Result<Self> {
        unsafe {
            let mut query: isize = 0;
            let status = PdhOpenQueryW(None, 0, &mut query);
            if status != ERROR_SUCCESS {
                return Err(CollectorError::Pdh(format!(
                    "PdhOpenQueryW failed with code {status}"
                )));
            }

            let wide: Vec<u16> = counter_path
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let path = PCWSTR(wide.as_ptr());
            let mut counter: isize = 0;
            let mut status = PdhAddCounterW(query, path, 0, &mut counter);
            if status != ERROR_SUCCESS {
                status = PdhAddEnglishCounterW(query, path, 0, &mut counter);
            }
            if status != ERROR_SUCCESS {
                PdhCloseQuery(query);
                return Err(CollectorError::Pdh(format!(
                    "cannot add counter '{counter_path}', code {status}"
                )));
            }

            // 预热：首次采样丢弃，PDH 需要两次采样才有有效值
            PdhCollectQueryData(query);

            Ok(Self { query, counter })
        }
    }

    pub fn collect(&mut self) -> Result<()> {
        unsafe {
            let status = PdhCollectQueryData(self.query);
            if status != ERROR_SUCCESS {
                return Err(CollectorError::Pdh(format!(
                    "PdhCollectQueryData failed with code {status}"
                )));
            }
            Ok(())
        }
    }

    pub fn value(&mut self) -> Result<f64> {
        self.collect()?;
        unsafe {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            let status =
                PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &mut value);
            if status != ERROR_SUCCESS {
                return Err(CollectorError::Pdh(format!(
                    "PdhGetFormattedCounterValue failed with code {status}"
                )));
            }
            Ok(value.Anonymous.doubleValue)
        }
    }

    pub fn values(&mut self) -> Result<Vec<CounterValue>> {
        self.collect()?;
        unsafe {
            let mut buffer_size: u32 = 0;
            let mut item_count: u32 = 0;
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            );
            if status != PDH_MORE_DATA {
                return Err(CollectorError::Pdh(format!(
                    "PdhGetFormattedCounterArrayW size query failed with code {status}"
                )));
            }

            // 按字节分配原始缓冲区，避免 PDH 写入超出 Vec 元素边界导致崩溃
            let mut raw_buffer = vec![0u8; buffer_size as usize];
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(raw_buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
            );
            if status != ERROR_SUCCESS {
                return Err(CollectorError::Pdh(format!(
                    "PdhGetFormattedCounterArrayW failed with code {status}"
                )));
            }

            let items = std::slice::from_raw_parts(
                raw_buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                item_count as usize,
            );
            let mut result = Vec::with_capacity(item_count as usize);
            for item in items.iter() {
                let name = if item.szName.0.is_null() {
                    String::new()
                } else {
                    let mut len = 0;
                    while *item.szName.0.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(item.szName.0, len);
                    String::from_utf16_lossy(slice)
                };
                result.push(CounterValue {
                    name,
                    value: item.FmtValue.Anonymous.doubleValue,
                });
            }
            Ok(result)
        }
    }
}

impl Drop for PdhQuery {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
