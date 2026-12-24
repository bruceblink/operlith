//! Bounded Linux and Windows CPU/memory summary sampling for the J1-A prototype.
//! This is a synchronous source primitive, not an authorized capability,
//! Worker endpoint, background sampler, or proof of cancellable execution.
//! It never constructs HostCollector or consumes SamplingService snapshots.

use crate::Availability;
#[cfg(target_os = "linux")]
use crate::counters::cpu_usage_from_deltas;
#[cfg(target_os = "linux")]
use rustix::fs::{FileType, Mode, OFlags, PROC_SUPER_MAGIC, fstat, fstatfs, open};
use serde::Serialize;
#[cfg(target_os = "linux")]
use std::{
    fs::File,
    io::{self, Read},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "linux")]
pub mod invocation;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
pub mod scope_recovery;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
pub mod worker_image;
#[cfg(target_os = "macos")]
pub use macos::MacOsSummarySampler;
#[cfg(target_os = "windows")]
pub use windows::WindowsSummarySampler;

#[cfg(target_os = "linux")]
const MAX_CPU_LINE: usize = 512;
#[cfg(target_os = "linux")]
const MAX_MEMORY_LINE: usize = 256;
#[cfg(target_os = "linux")]
const MAX_MEMORY_PREFIX: usize = 4096;

#[derive(Debug, Serialize)]
pub struct SummaryMetric<T> {
    pub availability: Availability,
    pub value: Option<T>,
}

impl<T> SummaryMetric<T> {
    fn available(value: T) -> Self {
        Self {
            availability: Availability::Available,
            value: Some(value),
        }
    }

    fn missing(availability: Availability) -> Self {
        Self {
            availability,
            value: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct MemoryBytes {
    pub used: u64,
    pub total: u64,
}

#[derive(Debug, Serialize)]
pub struct SystemSummary {
    pub captured_unix_ms: Option<u64>,
    pub cpu_percent: SummaryMetric<f64>,
    pub memory_bytes: SummaryMetric<MemoryBytes>,
}

/// A single caller-owned CPU baseline. Failed reads invalidate continuity.
/// No snapshot cache, external resource handles, or background tasks.
#[derive(Default)]
#[cfg(target_os = "linux")]
pub struct LinuxSummarySampler {
    previous_cpu: Option<[u64; 8]>,
}

#[cfg(target_os = "linux")]
impl LinuxSummarySampler {
    /// Read only fixed procfs sources, then return scalar summary fields.
    /// The caller must establish authorization and execution budgets before
    /// exposing this primitive through a capability.
    pub fn sample(&mut self) -> SystemSummary {
        let cpu = open_proc("/proc/stat").and_then(read_cpu);
        let memory = open_proc("/proc/meminfo").and_then(read_memory);
        self.finish(cpu, memory)
    }

    fn finish(
        &mut self,
        cpu: Result<[u64; 8], Availability>,
        memory: Result<MemoryBytes, Availability>,
    ) -> SystemSummary {
        let cpu_percent = match cpu {
            Err(state) => {
                self.previous_cpu = None;
                SummaryMetric::missing(state)
            }
            Ok(current) => match self.previous_cpu.replace(current) {
                None => SummaryMetric::missing(Availability::WarmingUp),
                Some(previous) => {
                    let mut deltas = [0; 8];
                    let valid = deltas
                        .iter_mut()
                        .zip(current.into_iter().zip(previous))
                        .all(|(delta, (current, previous))| {
                            if let Some(value) = current.checked_sub(previous) {
                                *delta = value;
                                true
                            } else {
                                false
                            }
                        });
                    if valid {
                        match cpu_usage_from_deltas(&deltas) {
                            Ok(percent) => SummaryMetric::available(percent),
                            Err(_) => SummaryMetric::missing(Availability::WarmingUp),
                        }
                    } else {
                        SummaryMetric::missing(Availability::WarmingUp)
                    }
                }
            },
        };
        let memory_bytes = match memory {
            Ok(value) => SummaryMetric::available(value),
            Err(state) => SummaryMetric::missing(state),
        };
        let captured_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok());
        SystemSummary {
            captured_unix_ms,
            cpu_percent,
            memory_bytes,
        }
    }
}

#[cfg(target_os = "linux")]
fn open_proc(path: &'static str) -> Result<File, Availability> {
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|error| match io::Error::from(error).kind() {
        io::ErrorKind::NotFound | io::ErrorKind::Unsupported => Availability::Unavailable,
        _ => Availability::Failed,
    })?;
    if fstatfs(&fd).map_err(|_| Availability::Failed)?.f_type != PROC_SUPER_MAGIC
        || FileType::from_raw_mode(fstat(&fd).map_err(|_| Availability::Failed)?.st_mode)
            != FileType::RegularFile
    {
        return Err(Availability::Failed);
    }
    Ok(File::from(fd))
}

// Avoid a buffered read-ahead into per-core CPU or other memory records.
// The shared byte budget also bounds traversal of a malformed source.
#[cfg(target_os = "linux")]
fn line(
    reader: &mut impl Read,
    buffer: &mut [u8],
    remaining: &mut usize,
) -> Result<Option<usize>, Availability> {
    let mut len = 0;
    loop {
        if *remaining == 0 {
            return Err(Availability::Failed);
        }
        let mut byte = [0];
        match reader.read(&mut byte).map_err(|_| Availability::Failed)? {
            0 if len == 0 => return Ok(None),
            0 => return Err(Availability::Failed),
            _ => *remaining -= 1,
        }
        if byte[0] == b'\n' {
            return Ok(Some(len));
        }
        let slot = buffer.get_mut(len).ok_or(Availability::Failed)?;
        *slot = byte[0];
        len += 1;
    }
}

#[cfg(target_os = "linux")]
fn read_cpu(mut reader: impl Read) -> Result<[u64; 8], Availability> {
    let mut buffer = [0; MAX_CPU_LINE];
    let mut remaining = MAX_CPU_LINE + 1;
    let len = line(&mut reader, &mut buffer, &mut remaining)?.ok_or(Availability::Unavailable)?;
    let mut fields = std::str::from_utf8(&buffer[..len])
        .map_err(|_| Availability::Failed)?
        .split_ascii_whitespace();
    if fields.next() != Some("cpu") {
        return Err(Availability::Failed);
    }
    let mut values = [0; 8];
    let mut count = 0;
    for (slot, field) in values.iter_mut().zip(fields) {
        if !field.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(Availability::Failed);
        }
        *slot = field.parse().map_err(|_| Availability::Failed)?;
        count += 1;
    }
    if count < 4 {
        return Err(Availability::Failed);
    }
    // Linux guest/guest_nice are already included in user/nice. Ignore them.
    Ok(values)
}

#[cfg(target_os = "linux")]
fn read_memory(mut reader: impl Read) -> Result<MemoryBytes, Availability> {
    let mut buffer = [0; MAX_MEMORY_LINE];
    let mut remaining = MAX_MEMORY_PREFIX;
    let mut total = None;
    let mut available = None;
    while let Some(len) = line(&mut reader, &mut buffer, &mut remaining)? {
        let record = &buffer[..len];
        let (slot, value) = if let Some(value) = record.strip_prefix(b"MemTotal:") {
            (&mut total, value)
        } else if let Some(value) = record.strip_prefix(b"MemAvailable:") {
            (&mut available, value)
        } else {
            continue;
        };
        if slot.is_some() {
            return Err(Availability::Failed);
        }
        let mut fields = std::str::from_utf8(value)
            .map_err(|_| Availability::Failed)?
            .split_ascii_whitespace();
        let kb = fields
            .next()
            .ok_or(Availability::Failed)?
            .parse::<u64>()
            .map_err(|_| Availability::Failed)?;
        if fields.next() != Some("kB") || fields.next().is_some() {
            return Err(Availability::Failed);
        }
        *slot = Some(kb.checked_mul(1024).ok_or(Availability::Failed)?);
        if let (Some(total), Some(available)) = (total, available) {
            if total == 0 {
                return Err(Availability::Failed);
            }
            return Ok(MemoryBytes {
                used: total.checked_sub(available).ok_or(Availability::Failed)?,
                total,
            });
        }
    }
    Err(Availability::Unavailable)
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
