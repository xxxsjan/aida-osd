use windows::Win32::NetworkManagement::IpHelper::{GetAdaptersInfo, IP_ADAPTER_INFO};

use crate::error::{CollectorError, Result};

#[derive(Debug, Clone)]
pub struct AdapterInfo {
    pub description: String,
    pub index: u32,
}

pub fn enumerate_adapters() -> Result<Vec<AdapterInfo>> {
    unsafe {
        let mut size: u32 = 0;
        let status = GetAdaptersInfo(None, &mut size);
        if status != 0 && status != 111 {
            return Err(CollectorError::IfTable(format!(
                "GetAdaptersInfo size query failed with code {status}"
            )));
        }

        let mut buffer = vec![0u8; size as usize];
        let status = GetAdaptersInfo(Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_INFO), &mut size);
        if status != 0 {
            return Err(CollectorError::IfTable(format!(
                "GetAdaptersInfo failed with code {status}"
            )));
        }

        let mut result = Vec::new();
        let mut ptr = buffer.as_ptr() as *const IP_ADAPTER_INFO;
        while !ptr.is_null() {
            let adapter = &*ptr;
            let description = cstr_to_string(adapter.Description.as_ptr());
            if !description.is_empty() {
                result.push(AdapterInfo {
                    description,
                    index: adapter.Index,
                });
            }
            ptr = adapter.Next;
        }

        Ok(result)
    }
}

unsafe fn cstr_to_string(ptr: *const i8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0;
        while *ptr.add(len) != 0 && len < 256 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr as *const u8, len);
        String::from_utf8_lossy(slice).into_owned()
    }
}
