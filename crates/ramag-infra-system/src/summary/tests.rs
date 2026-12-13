use super::*;
use std::io::Cursor;

#[test]
fn fixed_prefix_never_consumes_other_records() {
    let cpu = b"cpu 1 2 3 4 5 6 7 8 99 99\ncpu0 9 9 9 9\n";
    let mut reader = Cursor::new(cpu);
    assert_eq!(read_cpu(&mut reader), Ok([1, 2, 3, 4, 5, 6, 7, 8]));
    assert_eq!(
        reader.position() as usize,
        cpu.len() - b"cpu0 9 9 9 9\n".len()
    );
    let mem = b"MemTotal: 100 kB\nMemFree: 20 kB\nMemAvailable: 40 kB\nSwapTotal: 30 kB\n";
    let mut reader = Cursor::new(mem);
    assert_eq!(
        read_memory(&mut reader),
        Ok(MemoryBytes {
            used: 60 * 1024,
            total: 100 * 1024
        })
    );
    assert_eq!(
        reader.position() as usize,
        mem.len() - b"SwapTotal: 30 kB\n".len()
    );
}

#[test]
fn malformed_missing_and_over_budget_sources_fail_closed() {
    for record in [
        b"cpu0 1 2 3 4\n".as_slice(),
        b"cpu 1 2 3\n",
        b"cpu 1 2 -3 4\n",
        b"cpu 1 2 +3 4\n",
        b"cpu 1 2 3 4",
    ] {
        assert_eq!(read_cpu(record), Err(Availability::Failed));
    }
    assert_eq!(
        read_cpu(vec![b'x'; MAX_CPU_LINE + 1].as_slice()),
        Err(Availability::Failed)
    );
    assert_eq!(
        read_memory(b"MemTotal: 100 kB\n".as_slice()),
        Err(Availability::Unavailable)
    );
    for record in [
        b"MemTotal: 100 kB\nMemAvailable: 101 kB\n".as_slice(),
        b"MemTotal: 100 kB\nMemTotal: 99 kB\nMemAvailable: 40 kB\n",
        b"MemTotal: 100 bytes\nMemAvailable: 40 kB\n",
        b"MemTotal: 18446744073709551615 kB\nMemAvailable: 1 kB\n",
        b"MemTotal: 0 kB\nMemAvailable: 0 kB\n",
    ] {
        assert_eq!(read_memory(record), Err(Availability::Failed));
    }
    let oversized = b"Other: 1 kB\n".repeat(MAX_MEMORY_PREFIX / 12 + 2);
    assert_eq!(read_memory(oversized.as_slice()), Err(Availability::Failed));
}

#[test]
fn warmup_delta_failure_and_recovery_do_not_fabricate_zero() {
    let mut sampler = LinuxSummarySampler::default();
    let first = [100, 0, 10, 100, 0, 0, 0, 0];
    let second = [110, 0, 10, 130, 0, 0, 0, 0];
    let a = sampler.finish(Ok(first), Err(Availability::Unavailable));
    assert_eq!(a.cpu_percent.availability, Availability::WarmingUp);
    assert_eq!(a.cpu_percent.value, None);
    let b = sampler.finish(Ok(second), Err(Availability::Unavailable));
    assert_eq!(b.cpu_percent.value, Some(25.0));
    assert_eq!(
        sampler
            .finish(Ok(second), Err(Availability::Unavailable))
            .cpu_percent
            .value,
        None
    );
    let reset = sampler.finish(Ok(first), Err(Availability::Unavailable));
    assert_eq!(reset.cpu_percent.availability, Availability::WarmingUp);
    assert_eq!(
        sampler
            .finish(Err(Availability::Failed), Err(Availability::Unavailable))
            .cpu_percent
            .value,
        None
    );
    assert_eq!(
        sampler
            .finish(Ok(second), Err(Availability::Unavailable))
            .cpu_percent
            .availability,
        Availability::WarmingUp
    );
}

#[test]
fn serialized_summary_has_no_raw_observations() -> Result<(), serde_json::Error> {
    let mut sampler = LinuxSummarySampler::default();
    let s = sampler.finish(Ok([1; 8]), Ok(MemoryBytes { used: 1, total: 2 }));
    let json = serde_json::to_value(s)?;
    assert_eq!(json.as_object().map(|object| object.len()), Some(3));
    assert_eq!(json["cpu_percent"]["availability"], "WarmingUp");
    assert!(json["cpu_percent"]["value"].is_null());
    assert_eq!(json["memory_bytes"]["value"]["total"], 2);
    Ok(())
}
