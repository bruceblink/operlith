pub mod counters;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub mod summary;
mod types;
pub use types::*;
mod host;
pub use host::HostCollector;
#[cfg(target_os = "linux")]
mod intel;
mod nvidia;
pub mod process_control;
mod process_memory;
pub use process_memory::current_process_memory;
mod service;
#[cfg(any(test, target_os = "windows"))]
mod windows_energy;
#[cfg(any(test, target_os = "windows"))]
mod windows_gpu;
pub mod windows_thermal;
pub use service::{DEFAULT_INTERVAL, SUPPORTED_INTERVALS, SamplingService};

#[cfg(any(test, all(target_os = "macos", target_arch = "aarch64")))]
mod apple;
