//! Explicit trusted local fixture for the J1-A admission prototype.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use operlith_infra_system::summary::invocation::{Cancellation, LocalSummarySession};
    use std::{num::NonZeroU64, time::Duration};
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = session
        .issue_local_grant(Duration::from_secs(10))
        .map_err(|e| format!("grant: {e:?}"))?;
    let cancellation = Cancellation::default();
    let request = br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
    let first = session
        .invoke(&grant, request, &cancellation)
        .map_err(|e| format!("first: {e:?}"))?;
    std::thread::sleep(Duration::from_millis(250));
    let second = session
        .invoke(&grant, request, &cancellation)
        .map_err(|e| format!("second: {e:?}"))?;
    let first: serde_json::Value = serde_json::from_slice(&first)?;
    let second: serde_json::Value = serde_json::from_slice(&second)?;
    if first["cpu_percent"]["availability"] != "WarmingUp"
        || second["cpu_percent"]["availability"] != "Available"
        || second["memory_bytes"]["availability"] != "Available"
        || !second["cpu_percent"]["value"]
            .as_f64()
            .is_some_and(|v| (0.0..=100.0).contains(&v))
        || !second["memory_bytes"]["value"]["used"]
            .as_u64()
            .zip(second["memory_bytes"]["value"]["total"].as_u64())
            .is_some_and(|(used, total)| total > 0 && used <= total)
    {
        return Err("invalid summary availability or values".into());
    }
    session.revoke().map_err(|e| format!("revoke: {e:?}"))?;
    if !matches!(
        session.invoke(&grant, request, &cancellation),
        Err(operlith_infra_system::summary::invocation::InvocationError::Denied)
    ) {
        return Err("revoked grant was not denied".into());
    }
    // Only print the allowed summaries after explicit local fixture validation.
    println!("{}", serde_json::to_string(&[first, second])?);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("Linux-only admission prototype; no other platform enabled".into())
}
