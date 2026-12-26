#![cfg(target_os = "linux")]
// Fixed test-only child programs; the internal owner must actually consume
// the child exit. The test uses non-consuming observers before and after return.
use operlith_infra_system::summary::invocation::{
    Cancellation, InvocationError, LocalGrant, LocalSummarySession, MAX_RESULT_BYTES,
    RetainedChildReap,
};
use rustix::io::Errno;
use rustix::process::{Pid, PidfdFlags, WaitId, WaitIdOptions, pidfd_open, waitid};
use std::{
    io,
    num::NonZeroU64,
    os::fd::{AsFd, OwnedFd},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const REQUEST: &[u8] = br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;

#[derive(Clone, Copy)]
enum Fixture {
    Exact,
    Overflow,
    Stderr,
    Failure,
    Stall,
    Invalid,
}

fn spawn(fixture: Fixture) -> io::Result<Child> {
    const SCRIPT: &str = r#"
import sys, time
mode = sys.argv[1]
data = b'{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25},"memory_bytes":{"availability":"Available","value":{"used":1,"total":2}}}'
if mode in ('exact', 'overflow'):
    sys.stdout.buffer.write(data.ljust(65536 + int(mode == 'overflow'), b' '))
elif mode == 'stderr':
    sys.stderr.buffer.write(b'fixed fixture error')
elif mode == 'failure':
    sys.exit(2)
elif mode == 'stall':
    time.sleep(15)
elif mode == 'invalid':
    sys.stdout.buffer.write(b'{"raw":"unexpected"}')
else:
    sys.exit(3)
"#;
    let mode = match fixture {
        Fixture::Exact => "exact",
        Fixture::Overflow => "overflow",
        Fixture::Stderr => "stderr",
        Fixture::Failure => "failure",
        Fixture::Stall => "stall",
        Fixture::Invalid => "invalid",
    };
    Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", SCRIPT, mode])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

fn new_session() -> TestResult<(LocalSummarySession, LocalGrant)> {
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = session
        .issue_local_grant(Duration::from_secs(10))
        .map_err(|e| format!("grant: {e:?}"))?;
    Ok((session, grant))
}

fn observer(child: &Child) -> io::Result<OwnedFd> {
    let pid = i32::try_from(child.id())
        .ok()
        .and_then(Pid::from_raw)
        .ok_or_else(|| io::Error::other("invalid fixture pid"))?;
    Ok(pidfd_open(pid, PidfdFlags::empty())?)
}
fn verify_reap(fd: OwnedFd) {
    assert!(matches!(
        waitid(
            WaitId::PidFd(fd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Err(Errno::CHILD)
    ));
}

#[test]
fn exact_budget_and_rejected_output_reap_direct_child() -> TestResult {
    let (session, grant) = new_session()?;
    let cancel = Cancellation::default();
    let permit = session
        .admit_isolated_fixture(&grant, REQUEST, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    let child = spawn(Fixture::Exact)?;
    let fd = observer(&child);
    let result = permit.run_child(child);
    verify_reap(fd?);
    let bytes = result.map_err(|e| format!("exact result: {e:?}"))?;
    assert!(bytes.len() < MAX_RESULT_BYTES);
    let summary: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(summary["memory_bytes"]["value"]["total"], 2);
    for (fixture, reason) in [
        (Fixture::Overflow, InvocationError::OutputLimit),
        (Fixture::Stderr, InvocationError::WorkerStderr),
        (Fixture::Failure, InvocationError::WorkerFailed),
        (Fixture::Invalid, InvocationError::InvalidWorkerResult),
    ] {
        let permit = session
            .admit_isolated_fixture(&grant, REQUEST, &cancel)
            .map_err(|e| format!("admission: {e:?}"))?;
        let child = spawn(fixture)?;
        let fd = observer(&child);
        assert_eq!(permit.run_child(child), Err(reason));
        verify_reap(fd?);
    }
    Ok(())
}

#[test]
fn deadline_and_cancel_require_observed_reap() -> TestResult {
    let grant_started = Instant::now();
    let (session, grant) = new_session()?;
    let cancel = Cancellation::default();
    let admission_started = Instant::now();
    let permit = session
        .admit_isolated_fixture(&grant, REQUEST, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    let child = spawn(Fixture::Stall)?;
    let fd = observer(&child);
    let collector_started = Instant::now();
    let result = permit.run_child(child);
    let observed = Instant::now();
    // Do not accept GrantExpired as an alternative deadline result.
    // Measure elapsed time from public calls, not internal deadline instants.
    verify_reap(fd?);
    assert_eq!(
        result,
        Err(InvocationError::DeadlineInFlight),
        "grant_elapsed={:?}, admission_elapsed={:?}, collector_elapsed={:?}",
        observed.duration_since(grant_started),
        observed.duration_since(admission_started),
        observed.duration_since(collector_started),
    );

    let (session, grant) = new_session()?;
    let permit = session
        .admit_isolated_fixture(&grant, REQUEST, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    let child = spawn(Fixture::Stall)?;
    let fd = observer(&child);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(60));
            cancel.cancel();
        });
        permit.run_child(child)
    });
    verify_reap(fd?);
    assert_eq!(result, Err(InvocationError::CancelledInFlight));
    Ok(())
}

#[test]
fn authorized_isolated_child_rechecks_revocation_and_confirms_reap() -> TestResult {
    let (session, grant) = new_session()?;
    let cancel = Cancellation::default();
    let permit = session
        .admit_isolated_fixture(&grant, REQUEST, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    permit
        .checkpoint()
        .map_err(|e| format!("before spawn: {e:?}"))?;
    let child = spawn(Fixture::Stall)?;
    let fd = observer(&child);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(60));
            assert!(session.revoke().is_ok());
        });
        permit.run_child(child)
    });
    verify_reap(fd?);
    // The nonblocking policy check may observe the revocation's lease
    // lock while it is held, or the absent grant after it is released.
    // Both outcomes must reject the result and actually reap the child.
    assert!(
        matches!(result, Err(InvocationError::Busy | InvocationError::Denied)),
        "unexpected concurrent revocation result: {result:?}"
    );
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(RetainedChildReap::NoRetainedOwner)
    );
    // The scoped revoker has joined successfully: no lease contention
    // remains and the revoked grant must now be denied, not merely busy.
    assert!(matches!(
        session.admit_isolated_fixture(&grant, REQUEST, &cancel),
        Err(InvocationError::Denied)
    ));
    Ok(())
}

#[test]
fn completed_revocation_rejects_and_reaps_live_admitted_child() -> TestResult {
    let (session, grant) = new_session()?;
    let cancel = Cancellation::default();
    let permit = session
        .admit_isolated_fixture(&grant, REQUEST, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    let child = spawn(Fixture::Stall)?;
    let fd = observer(&child);
    let was_live = fd.as_ref().is_ok_and(|fd| {
        matches!(
            waitid(
                WaitId::PidFd(fd.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
            ),
            Ok(None)
        )
    });
    // No competing revoker or timing-based handoff in this case.
    let revoked = session.revoke();
    let checkpoint = permit.checkpoint();
    let result = permit.run_child(child);
    verify_reap(fd?);
    assert!(was_live);
    assert_eq!(revoked, Ok(()));
    assert_eq!(checkpoint, Err(InvocationError::Denied));
    assert_eq!(result, Err(InvocationError::Denied));
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(RetainedChildReap::NoRetainedOwner)
    );
    assert!(matches!(
        session.admit_isolated_fixture(&grant, REQUEST, &cancel),
        Err(InvocationError::Denied)
    ));
    Ok(())
}
