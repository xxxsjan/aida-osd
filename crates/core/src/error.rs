use thiserror::Error;

#[derive(Debug, Error)]
pub enum CollectorError {
    #[error("network interface table unavailable: {0}")]
    IfTable(String),

    #[error("no usable network adapter found")]
    NoAdapter,

    #[error("network adapter not found: {0}")]
    AdapterNotFound(String),

    #[error("PDH query failed: {0}")]
    Pdh(String),

    #[error("system times query failed: {0}")]
    SystemTimes(String),

    #[error("power information query failed: {0}")]
    PowerInformation(String),

    #[error("memory status query failed: {0}")]
    MemoryStatus(String),

    #[error("temperature source unavailable: {0}")]
    Temperature(String),

    #[error("Windows API call failed: {0}")]
    Win32(String),
}

pub type Result<T> = std::result::Result<T, CollectorError>;
