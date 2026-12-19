//! Windows-only synchronous CPU and physical-memory summary source.
//! This module does not use HostCollector or consume SamplingService snapshots.

use super::{MemoryBytes, SummaryMetric, SystemSummary};
use crate::{Availability, counters::cpu_usage_from_deltas};
use ::windows::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{GetActiveProcessorGroupCount, GetSystemTimes},
    },
};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CpuCounters {
    idle: u64,
    kernel: u64,
    user: u64,
}

/// A caller-owned CPU baseline with no cached summary or background worker.
#[derive(Default)]
pub struct WindowsSummarySampler {
    previous_cpu: Option<CpuCounters>,
}

impl WindowsSummarySampler {
    /// Read only aggregate CPU times and physical-memory totals.
    pub fn sample(&mut self) -> SystemSummary {
        let group_count = unsafe { GetActiveProcessorGroupCount() };
        let cpu = read_cpu(group_count);
        let memory = read_memory();
        self.finish(cpu, memory)
    }

    fn finish(
        &mut self,
        cpu: Result<CpuCounters, Availability>,
        memory: Result<MemoryBytes, Availability>,
    ) -> SystemSummary {
        let cpu_percent = match cpu {
            Err(state) => {
                self.previous_cpu = None;
                SummaryMetric::missing(state)
            }
            Ok(current) => match self.previous_cpu.replace(current) {
                None => SummaryMetric::missing(Availability::WarmingUp),
                Some(previous) => match cpu_percent(previous, current) {
                    Ok(value) => SummaryMetric::available(value),
                    Err(state) => SummaryMetric::missing(state),
                },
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

fn read_cpu(group_count: u16) -> Result<CpuCounters, Availability> {
    // GetSystemTimes cannot select or combine processor groups on the caller's behalf.
    if group_count != 1 {
        return Err(Availability::Unavailable);
    }

    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    unsafe {
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user))
            .map_err(|_| Availability::Failed)?;
    }
    Ok(CpuCounters {
        idle: filetime_ticks(idle),
        kernel: filetime_ticks(kernel),
        user: filetime_ticks(user),
    })
}

fn filetime_ticks(value: FILETIME) -> u64 {
    (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)
}

fn cpu_percent(previous: CpuCounters, current: CpuCounters) -> Result<f64, Availability> {
    let idle = current
        .idle
        .checked_sub(previous.idle)
        .ok_or(Availability::WarmingUp)?;
    let kernel = current
        .kernel
        .checked_sub(previous.kernel)
        .ok_or(Availability::WarmingUp)?;
    let user = current
        .user
        .checked_sub(previous.user)
        .ok_or(Availability::WarmingUp)?;
    // GetSystemTimes includes idle time in kernel time. Split it out so the
    // shared CPU formula counts user + kernel only once and subtracts idle.
    let non_idle_kernel = kernel.checked_sub(idle).ok_or(Availability::WarmingUp)?;
    cpu_usage_from_deltas(&[user, 0, 0, idle, 0, non_idle_kernel, 0, 0])
        .map_err(|_| Availability::WarmingUp)
}

fn read_memory() -> Result<MemoryBytes, Availability> {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status).map_err(|_| Availability::Failed)? };
    physical_memory(status.ullTotalPhys, status.ullAvailPhys)
}

fn physical_memory(total: u64, available: u64) -> Result<MemoryBytes, Availability> {
    if total == 0 {
        return Err(Availability::Failed);
    }
    let used = total.checked_sub(available).ok_or(Availability::Failed)?;
    Ok(MemoryBytes { used, total })
}

#[cfg(test)]
mod tests;
