//! Explicit local Linux J1-A probe. Not a registered Agent capability.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use operlith_infra_system::{Availability, summary::LinuxSummarySampler};
    let mut sampler = LinuxSummarySampler::default();
    let first = sampler.sample();
    if first.cpu_percent.availability != Availability::WarmingUp
        || first.memory_bytes.availability != Availability::Available
    {
        return Err("unexpected initial availability".into());
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    let second = sampler.sample();
    if second.cpu_percent.availability != Availability::Available
        || !second
            .cpu_percent
            .value
            .is_some_and(|value| (0.0..=100.0).contains(&value))
        || !second
            .memory_bytes
            .value
            .as_ref()
            .is_some_and(|value| value.total > 0 && value.used <= value.total)
        || second.captured_unix_ms.is_none()
    {
        return Err("summary source unavailable or invalid".into());
    }
    let encoded = serde_json::to_vec(&[first, second])?;
    if encoded.len() > 64 * 1024 {
        return Err("summary exceeds candidate output budget".into());
    }
    println!("{}", std::str::from_utf8(&encoded)?);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("Linux-only summary source probe; no other platform enabled".into())
}
