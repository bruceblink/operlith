//! macOS-only synchronous CPU and physical-memory summary source.
//! This sampler refreshes only sysinfo CPU usage and RAM values. It does not
//! construct HostCollector or consume SamplingService snapshots.

use super::{MemoryBytes, SummaryMetric, SystemSummary};
use crate::Availability;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, System};

/// A caller-owned CPU baseline with no cached summary or background worker.
pub struct MacOsSummarySampler {
    system: System,
    has_cpu_baseline: bool,
}

impl Default for MacOsSummarySampler {
    fn default() -> Self {
        Self {
            system: System::new(),
            has_cpu_baseline: false,
        }
    }
}

impl MacOsSummarySampler {
    /// Read only global CPU usage and physical-memory totals.
    pub fn sample(&mut self) -> SystemSummary {
        self.system
            .refresh_cpu_specifics(CpuRefreshKind::nothing().with_cpu_usage());
        let cpu = cpu_usage(self.system.global_cpu_usage());
        self.system
            .refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let memory = physical_memory(self.system.total_memory(), self.system.available_memory());
        self.finish(cpu, memory)
    }

    fn finish(
        &mut self,
        cpu: Result<f64, Availability>,
        memory: Result<MemoryBytes, Availability>,
    ) -> SystemSummary {
        let cpu_percent = match cpu {
            Err(state) => {
                self.has_cpu_baseline = false;
                SummaryMetric::missing(state)
            }
            Ok(_) if !self.has_cpu_baseline => {
                self.has_cpu_baseline = true;
                SummaryMetric::missing(Availability::WarmingUp)
            }
            Ok(value) => SummaryMetric::available(value),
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

fn cpu_usage(value: f32) -> Result<f64, Availability> {
    let value = f64::from(value);
    if value.is_finite() && (0.0..=100.0).contains(&value) {
        Ok(value)
    } else {
        Err(Availability::Failed)
    }
}

fn physical_memory(total: u64, available: u64) -> Result<MemoryBytes, Availability> {
    if total == 0 {
        return Err(Availability::Failed);
    }
    let used = total.checked_sub(available).ok_or(Availability::Failed)?;
    Ok(MemoryBytes { used, total })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread, time::Duration};

    #[test]
    fn first_sample_warms_cpu_and_later_sample_returns_percent_and_memory_bytes() {
        let mut sampler = MacOsSummarySampler::default();
        let first = sampler.finish(Ok(0.0), physical_memory(16_000, 6_000));
        assert_eq!(first.cpu_percent.availability, Availability::WarmingUp);
        assert_eq!(first.cpu_percent.value, None);
        assert_eq!(
            first.memory_bytes.value,
            Some(MemoryBytes {
                used: 10_000,
                total: 16_000,
            })
        );

        let second = sampler.finish(Ok(42.5), physical_memory(16_000, 6_000));
        assert_eq!(second.cpu_percent.availability, Availability::Available);
        assert_eq!(second.cpu_percent.value, Some(42.5));
        assert_eq!(second.memory_bytes.availability, Availability::Available);
    }

    #[test]
    fn invalid_cpu_or_memory_does_not_fabricate_values() {
        assert_eq!(cpu_usage(0.0), Ok(0.0));
        assert_eq!(cpu_usage(100.0), Ok(100.0));
        for value in [-1.0, 100.1, f32::NAN, f32::INFINITY] {
            assert_eq!(cpu_usage(value), Err(Availability::Failed));
        }
        assert_eq!(physical_memory(0, 0), Err(Availability::Failed));
        assert_eq!(physical_memory(100, 101), Err(Availability::Failed));

        let mut sampler = MacOsSummarySampler::default();
        sampler.finish(Ok(25.0), Ok(MemoryBytes { used: 1, total: 2 }));
        let failed = sampler.finish(Err(Availability::Failed), Err(Availability::Failed));
        assert_eq!(failed.cpu_percent.availability, Availability::Failed);
        assert_eq!(failed.cpu_percent.value, None);
        assert_eq!(failed.memory_bytes.availability, Availability::Failed);
        assert_eq!(failed.memory_bytes.value, None);
        assert_eq!(
            sampler
                .finish(Ok(30.0), Ok(MemoryBytes { used: 1, total: 2 }))
                .cpu_percent
                .availability,
            Availability::WarmingUp
        );
    }

    #[test]
    fn actual_macos_sampling_returns_bounded_cpu_and_physical_memory() {
        let mut sampler = MacOsSummarySampler::default();
        let first = sampler.sample();
        assert_eq!(first.cpu_percent.availability, Availability::WarmingUp);
        assert_eq!(first.cpu_percent.value, None);
        assert_eq!(first.memory_bytes.availability, Availability::Available);
        assert!(
            first
                .memory_bytes
                .value
                .is_some_and(|memory| { memory.total > 0 && memory.used <= memory.total })
        );

        thread::sleep(Duration::from_millis(150));
        let second = sampler.sample();
        assert_eq!(second.cpu_percent.availability, Availability::Available);
        assert!(
            second
                .cpu_percent
                .value
                .is_some_and(|cpu| cpu.is_finite() && (0.0..=100.0).contains(&cpu))
        );
    }
}
