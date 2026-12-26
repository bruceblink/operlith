use super::*;

#[test]
fn first_sample_warms_cpu_and_later_sample_returns_percent_and_memory_bytes() {
    let mut sampler = WindowsSummarySampler::default();
    let first = sampler.finish(
        Ok(CpuCounters {
            idle: 100,
            kernel: 200,
            user: 300,
        }),
        physical_memory(16_000, 6_000),
    );
    assert_eq!(first.cpu_percent.availability, Availability::WarmingUp);
    assert_eq!(first.cpu_percent.value, None);
    assert_eq!(
        first.memory_bytes.value,
        Some(MemoryBytes {
            used: 10_000,
            total: 16_000,
        })
    );

    let second = sampler.finish(
        Ok(CpuCounters {
            idle: 120,
            kernel: 240,
            user: 380,
        }),
        physical_memory(16_000, 6_000),
    );
    assert_eq!(second.cpu_percent.availability, Availability::Available);
    assert!(
        second
            .cpu_percent
            .value
            .is_some_and(|value| { (value - (100.0 * 100.0 / 120.0)).abs() < 0.0001 })
    );
    assert_eq!(second.memory_bytes.availability, Availability::Available);
}

#[test]
fn unsupported_processor_group_count_does_not_read_group_zero_as_the_whole_host() {
    assert_eq!(read_cpu(0), Err(Availability::Unavailable));
    assert_eq!(read_cpu(2), Err(Availability::Unavailable));
}

#[test]
fn failed_or_unsupported_cpu_read_discards_the_previous_baseline() {
    let mut sampler = WindowsSummarySampler::default();
    let first = CpuCounters {
        idle: 100,
        kernel: 200,
        user: 300,
    };
    let second = CpuCounters {
        idle: 120,
        kernel: 240,
        user: 380,
    };
    sampler.finish(Ok(first), Err(Availability::Unavailable));
    let unavailable = sampler.finish(Err(Availability::Unavailable), Err(Availability::Failed));
    assert_eq!(
        unavailable.cpu_percent.availability,
        Availability::Unavailable
    );
    assert_eq!(
        sampler
            .finish(Ok(second), Err(Availability::Failed))
            .cpu_percent
            .availability,
        Availability::WarmingUp
    );
}

#[test]
fn counter_decrease_and_invalid_kernel_idle_relationship_warm_up() {
    let previous = CpuCounters {
        idle: 100,
        kernel: 200,
        user: 300,
    };
    assert_eq!(
        cpu_percent(
            previous,
            CpuCounters {
                idle: 90,
                kernel: 240,
                user: 380,
            }
        ),
        Err(Availability::WarmingUp)
    );
    assert_eq!(
        cpu_percent(
            CpuCounters {
                idle: 0,
                kernel: 100,
                user: 100,
            },
            CpuCounters {
                idle: 80,
                kernel: 120,
                user: 110,
            }
        ),
        Err(Availability::WarmingUp)
    );
}

#[test]
fn physical_memory_rejects_zero_total_and_available_above_total() {
    assert_eq!(physical_memory(0, 0), Err(Availability::Failed));
    assert_eq!(physical_memory(100, 101), Err(Availability::Failed));
}
