#![cfg(target_os = "linux")]
// The probe-only process owner is exercised by the existing workspace CI.
// All child programs and arguments below are fixed synthetic fixtures.
#[path = "../examples/system_summary_process_probe/owner.rs"]
mod owner;

use owner::{Outcome, Owner, StopReason};
use ramag_infra_system::summary::invocation::MAX_RESULT_BYTES;
use std::{
    io,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
enum Fixture {
    Exact,
    Overflow,
    Stderr,
    Failure,
    Stall,
}

fn spawn(fixture: Fixture) -> io::Result<Owner> {
    const SCRIPT: &str = r#"
import os, sys, time
mode = sys.argv[1]
if mode in ('exact', 'overflow'):
    sys.stdout.buffer.write(b'x' * (65536 + int(mode == 'overflow')))
elif mode == 'stderr':
    sys.stderr.buffer.write(b'fixed fixture error')
elif mode == 'failure':
    sys.exit(2)
elif mode == 'stall':
    time.sleep(15)
else:
    sys.exit(3)
"#;
    let mode = match fixture {
        Fixture::Exact => "exact",
        Fixture::Overflow => "overflow",
        Fixture::Stderr => "stderr",
        Fixture::Failure => "failure",
        Fixture::Stall => "stall",
    };
    let child = Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", SCRIPT, mode])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    Ok(Owner::new(child))
}

#[test]
fn exact_budget_and_rejected_output_reap_direct_child() -> Result<(), Box<dyn std::error::Error>> {
    let cancel = AtomicBool::new(false);
    let mut exact = spawn(Fixture::Exact)?;
    match exact.run(Instant::now() + Duration::from_secs(5), &cancel) {
        Outcome::Completed(bytes) => {
            assert_eq!(bytes.len(), MAX_RESULT_BYTES);
            assert!(bytes.iter().all(|b| *b == b'x'));
        }
        Outcome::Unreclaimed(reason) => {
            return Err(format!("exact-budget child unreclaimed: {reason:?}").into());
        }
        Outcome::Stopped(reason) => {
            return Err(format!("exact-budget child stopped: {reason:?}").into());
        }
    }
    assert!(exact.reaped());
    for (fixture, expected) in [
        (Fixture::Overflow, StopReason::OutputLimit),
        (Fixture::Stderr, StopReason::Stderr),
        (Fixture::Failure, StopReason::WorkerFailed),
    ] {
        let mut owner = spawn(fixture)?;
        assert!(matches!(
            owner.run(Instant::now() + Duration::from_secs(5), &cancel),
            Outcome::Stopped(reason) if reason == expected
        ));
        assert!(owner.reaped());
    }
    Ok(())
}

#[test]
fn deadline_and_cancel_require_observed_reap() -> Result<(), Box<dyn std::error::Error>> {
    let cancel = AtomicBool::new(false);
    let mut timed = spawn(Fixture::Stall)?;
    assert!(matches!(
        timed.run(Instant::now() + Duration::from_millis(120), &cancel),
        Outcome::Stopped(StopReason::Deadline)
    ));
    assert!(timed.reaped());

    let mut cancelled = spawn(Fixture::Stall)?;
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(60));
            cancel.store(true, Ordering::Release);
        });
        cancelled.run(Instant::now() + Duration::from_secs(5), &cancel)
    });
    assert!(matches!(result, Outcome::Stopped(StopReason::Cancelled)));
    assert!(cancelled.reaped());
    Ok(())
}

#[test]
fn authorized_isolated_child_rechecks_revocation_and_confirms_reap()
-> Result<(), Box<dyn std::error::Error>> {
    use ramag_infra_system::summary::invocation::{
        Cancellation, InvocationError, LocalSummarySession,
    };
    let mut session = LocalSummarySession::new(std::num::NonZeroU64::MIN);
    let grant = session
        .issue_local_grant(Duration::from_secs(10))
        .map_err(|e| format!("grant: {e:?}"))?;
    let cancellation = Cancellation::default();
    let request = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
    let permit = session
        .admit_isolated_fixture(&grant, request, &cancellation)
        .map_err(|e| format!("admission: {e:?}"))?;
    permit
        .checkpoint()
        .map_err(|e| format!("before spawn: {e:?}"))?;
    let mut owner = spawn(Fixture::Stall)?;
    let outcome = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(60));
            assert!(session.revoke().is_ok());
        });
        owner.run_guarded(|| permit.checkpoint().err().map(|_| StopReason::Authorization))
    });
    assert!(matches!(
        outcome,
        Outcome::Stopped(StopReason::Authorization)
    ));
    assert!(owner.reaped());
    permit.discard_reaped();
    assert!(matches!(
        session.admit_isolated_fixture(&grant, request, &cancellation),
        Err(InvocationError::Denied)
    ));
    Ok(())
}
