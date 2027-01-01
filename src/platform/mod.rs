use crate::types::{CpuInfo, DiskInfo, MemoryInfo, NetInfo, ProcessInfo, SystemInfo, TempReading};

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "windows")]
pub use windows::Collector;

#[cfg(not(target_os = "windows"))]
pub use linux::Collector;

/// Common interface for platform-specific system data collectors.
/// The active platform's `Collector` is exposed as `platform::Collector`.
#[allow(dead_code)]
pub trait SystemProvider {
    fn refresh(&mut self);
    fn cpu_info(&self) -> CpuInfo;
    fn memory_info(&self) -> MemoryInfo;
    fn temperatures(&self) -> Vec<TempReading>;
    fn disks(&self) -> Vec<DiskInfo>;
    fn networks(&self) -> Vec<NetInfo>;
    fn processes(&self) -> Vec<ProcessInfo>;
    fn system_info(&self) -> SystemInfo;
}
