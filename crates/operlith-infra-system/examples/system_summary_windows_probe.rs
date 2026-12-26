//! Explicit local Windows CPU and physical-memory summary probe.
//! This is not a Worker, capability entry point, or isolation claim.
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use operlith_infra_system::{Availability, summary::WindowsSummarySampler};
    let mut sampler = WindowsSummarySampler::default();
    let first = sampler.sample();
    std::thread::sleep(std::time::Duration::from_millis(250));
    let second = sampler.sample();

    for summary in [&first, &second] {
        if summary.captured_unix_ms.is_none()
            || summary.memory_bytes.availability != Availability::Available
            || !summary
                .memory_bytes
                .value
                .as_ref()
                .is_some_and(|value| value.total > 0 && value.used <= value.total)
        {
            return Err("Windows physical-memory summary is unavailable or invalid".into());
        }
    }

    match (
        &first.cpu_percent.availability,
        &second.cpu_percent.availability,
    ) {
        (Availability::WarmingUp, Availability::Available)
            if second
                .cpu_percent
                .value
                .is_some_and(|value| (0.0..=100.0).contains(&value)) => {}
        (Availability::Unavailable, Availability::Unavailable) => {}
        _ => return Err("Windows CPU summary did not warm up or reject a multi-group host".into()),
    }

    let encoded = serde_json::to_vec(&[first, second])?;
    if encoded.len() > 64 * 1024 {
        return Err("summary exceeds candidate output budget".into());
    }
    println!("{}", std::str::from_utf8(&encoded)?);
    Ok(())
}

#[cfg(not(windows))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("Windows-only summary source probe; no other platform enabled".into())
}
