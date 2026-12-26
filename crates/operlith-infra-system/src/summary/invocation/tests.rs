use super::*;
use crate::{
    Availability,
    summary::{MemoryBytes, SummaryMetric},
};
use std::cell::Cell;

const VALID: &[u8] = br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":{}}"#;

fn session() -> LocalSummarySession {
    // The fixture is fixed and nonzero; no caller-supplied authority.
    LocalSummarySession::new(NonZeroU64::new(7).unwrap_or(NonZeroU64::MIN))
}

fn granted() -> Result<(LocalSummarySession, LocalGrant), InvocationError> {
    let mut session = session();
    let grant = session.issue_local_grant(Duration::from_secs(30))?;
    Ok((session, grant))
}

fn summary() -> SystemSummary {
    SystemSummary {
        captured_unix_ms: Some(1),
        cpu_percent: SummaryMetric {
            availability: Availability::WarmingUp,
            value: None,
        },
        memory_bytes: SummaryMetric {
            availability: Availability::Available,
            value: Some(MemoryBytes { used: 1, total: 2 }),
        },
    }
}

#[test]
fn strict_request_and_exact_input_boundary() {
    assert_eq!(
        parse_request(VALID, NonZeroU64::new(7).unwrap_or(NonZeroU64::MIN)),
        Ok(())
    );
    let generation = NonZeroU64::new(7).unwrap_or(NonZeroU64::MIN);
    let mut padded = VALID.to_vec();
    padded.resize(MAX_REQUEST_BYTES, b' ');
    assert_eq!(parse_request(&padded, generation), Ok(()));
    padded.push(b' ');
    assert_eq!(
        parse_request(&padded, generation),
        Err(InvocationError::InputLimit)
    );
    for (request, expected) in [
        (br#"{"capability":"system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":{}}"#.as_slice(), InvocationError::Denied),
        (br#"{"capability":"operlith.system.get_metrics","version":2,"resource":"local:system-summary","resource_generation":7,"params":{}}"#, InvocationError::Denied),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"/proc/stat","resource_generation":7,"params":{}}"#, InvocationError::Denied),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":6,"params":{}}"#, InvocationError::Denied),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"version":1,"resource":"local:system-summary","resource_generation":7,"params":{}}"#, InvocationError::InvalidRequest),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":{"path":"/proc/self/environ"}}"#, InvocationError::InvalidRequest),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":{},"grant":true}"#, InvocationError::InvalidRequest),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7}"#, InvocationError::InvalidRequest),
        (br#"["operlith.system.get_metrics",1,"local:system-summary",7,{}]"#, InvocationError::InvalidRequest),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":[]}"#, InvocationError::InvalidRequest),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":null}"#, InvocationError::InvalidRequest),
    ] {
        assert_eq!(parse_request(request, generation), Err(expected));
    }
}

#[test]
fn default_denial_wrong_owner_replacement_and_revocation_do_not_read() -> Result<(), InvocationError>
{
    let (mut owner, original) = granted()?;
    let other = session();
    let cancel = Cancellation::default();
    let reads = Cell::new(0);
    let read = |_: &mut LinuxSummarySampler| {
        reads.set(reads.get() + 1);
        summary()
    };
    assert_eq!(
        other.invoke_with(&original, VALID, &cancel, Instant::now, read),
        Err(InvocationError::Denied)
    );
    assert!(matches!(
        owner.issue_local_grant(Duration::ZERO),
        Err(InvocationError::InvalidGrantLifetime)
    ));
    assert!(matches!(
        owner.issue_local_grant(MAX_GRANT_TIME + Duration::from_secs(1)),
        Err(InvocationError::InvalidGrantLifetime)
    ));
    let replacement = owner.issue_local_grant(Duration::from_secs(30))?;
    assert_eq!(
        owner.invoke_with(&original, VALID, &cancel, Instant::now, read),
        Err(InvocationError::Denied)
    );
    owner.revoke()?;
    assert_eq!(
        owner.invoke_with(&replacement, VALID, &cancel, Instant::now, read),
        Err(InvocationError::Denied)
    );
    assert_eq!(reads.get(), 0);
    Ok(())
}

#[test]
fn invalid_request_expired_grant_and_pre_cancel_never_read() -> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    let reads = Cell::new(0);
    let read = |_: &mut LinuxSummarySampler| {
        reads.set(reads.get() + 1);
        summary()
    };
    assert_eq!(
        session.invoke_with(&grant, b"{}", &cancel, Instant::now, read),
        Err(InvocationError::InvalidRequest)
    );
    let future = Instant::now() + MAX_GRANT_TIME + Duration::from_secs(1);
    assert_eq!(
        session.invoke_with(&grant, VALID, &cancel, || future, read),
        Err(InvocationError::GrantExpired)
    );
    cancel.cancel();
    assert_eq!(
        session.invoke_with(&grant, VALID, &cancel, Instant::now, read),
        Err(InvocationError::CancelledBeforeStart)
    );
    assert_eq!(reads.get(), 0);
    Ok(())
}

#[test]
fn simultaneous_policy_rejection_uses_stable_precedence() -> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let expires = lock_available(&session.lease)?
        .as_ref()
        .ok_or(InvocationError::Denied)?
        .expires;
    let deadline = expires - Duration::from_secs(1);
    let active = Cancellation::default();
    let cancelled = Cancellation::default();
    cancelled.cancel();

    let phases = [
        (
            Checkpoint::Before,
            InvocationError::DeadlineBeforeStart,
            InvocationError::CancelledBeforeStart,
        ),
        (
            Checkpoint::InFlight,
            InvocationError::DeadlineInFlight,
            InvocationError::CancelledInFlight,
        ),
        (
            Checkpoint::After,
            InvocationError::DeadlineAfterReturn,
            InvocationError::CancelledAfterReturn,
        ),
    ];
    for (phase, deadline_error, cancel_error) in phases {
        // The injected clock makes the boundaries exact; no scheduler delay
        // can turn a deadline-only case into grant expiry.
        assert_eq!(
            session.check(
                &grant,
                &active,
                deadline,
                &|| deadline - Duration::from_nanos(1),
                phase
            ),
            Ok(())
        );
        assert_eq!(
            session.check(&grant, &active, deadline, &|| deadline, phase),
            Err(deadline_error)
        );
        assert_eq!(
            session.check(&grant, &cancelled, deadline, &|| deadline, phase),
            Err(cancel_error)
        );
        assert_eq!(
            session.check(&grant, &active, expires, &|| expires, phase),
            Err(InvocationError::GrantExpired)
        );
        assert_eq!(
            session.check(&grant, &cancelled, expires, &|| expires, phase),
            Err(InvocationError::GrantExpired)
        );
    }
    session.revoke()?;
    for phase in [Checkpoint::Before, Checkpoint::InFlight, Checkpoint::After] {
        assert_eq!(
            session.check(&grant, &cancelled, expires, &|| expires, phase),
            Err(InvocationError::Denied)
        );
    }
    Ok(())
}

#[test]
fn active_call_rejects_second_call_and_success_releases_slot() -> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    let reads = Cell::new(0);
    let result = session.invoke_with(&grant, VALID, &cancel, Instant::now, |_| {
        let nested = session.invoke_with(&grant, VALID, &cancel, Instant::now, |_| {
            reads.set(reads.get() + 1);
            summary()
        });
        assert_eq!(nested, Err(InvocationError::Busy));
        summary()
    })?;
    assert_eq!(reads.get(), 0);
    assert!(result.len() <= MAX_RESULT_BYTES);
    assert!(
        session
            .invoke_with(&grant, VALID, &cancel, Instant::now, |_| summary())
            .is_ok()
    );
    Ok(())
}

#[test]
fn revocation_during_read_suppresses_output_and_releases_slot() -> Result<(), InvocationError> {
    let (mut session, grant) = granted()?;
    let cancel = Cancellation::default();
    let revoked = Cell::new(false);
    let result = session.invoke_with(&grant, VALID, &cancel, Instant::now, |_| {
        revoked.set(session.revoke().is_ok());
        summary()
    });
    assert!(revoked.get());
    assert_eq!(result, Err(InvocationError::Denied));
    let replacement = session.issue_local_grant(Duration::from_secs(30))?;
    assert!(
        session
            .invoke_with(&replacement, VALID, &cancel, Instant::now, |_| summary())
            .is_ok()
    );
    Ok(())
}

#[test]
fn cancellation_and_exact_deadline_after_return_suppress_results() -> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    assert_eq!(
        session.invoke_with(&grant, VALID, &cancel, Instant::now, |_| {
            cancel.cancel();
            summary()
        }),
        Err(InvocationError::CancelledAfterReturn)
    );
    let next = Cancellation::default();
    let start = Instant::now();
    let now = Cell::new(start);
    assert_eq!(
        session.invoke_with(
            &grant,
            VALID,
            &next,
            || now.get(),
            |_| {
                now.set(start + MAX_INVOCATION_TIME);
                summary()
            }
        ),
        Err(InvocationError::DeadlineAfterReturn)
    );
    let checks = Cell::new(0);
    let read_count = Cell::new(0);
    let error = session.invoke_with(
        &grant,
        VALID,
        &next,
        || {
            let i = checks.get();
            checks.set(i + 1);
            if i == 0 {
                start
            } else {
                start + MAX_INVOCATION_TIME
            }
        },
        |_| {
            read_count.set(read_count.get() + 1);
            summary()
        },
    );
    assert_eq!(error, Err(InvocationError::DeadlineBeforeStart));
    assert_eq!(read_count.get(), 0);
    assert!(
        session
            .invoke_with(&grant, VALID, &next, Instant::now, |_| summary())
            .is_ok()
    );
    Ok(())
}

#[test]
fn bounded_output_exact_limit_and_one_byte_overflow() -> io::Result<()> {
    let mut output = BoundedOutput::new(MAX_RESULT_BYTES);
    output.write_all(&vec![b'x'; MAX_RESULT_BYTES])?;
    assert_eq!(output.bytes.len(), MAX_RESULT_BYTES);
    assert!(output.write_all(b"x").is_err());
    assert!(output.exceeded);
    assert_eq!(output.bytes.len(), MAX_RESULT_BYTES);
    Ok(())
}

#[test]
fn discarded_observation_does_not_seed_next_cpu_result() -> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    assert_eq!(
        session.invoke_with(&grant, VALID, &cancel, Instant::now, |sampler| {
            let result = sampler.finish(Ok([10; 8]), Err(Availability::Unavailable));
            cancel.cancel();
            result
        }),
        Err(InvocationError::CancelledAfterReturn)
    );
    let next = Cancellation::default();
    let bytes = session.invoke_with(&grant, VALID, &next, Instant::now, |sampler| {
        sampler.finish(Ok([20; 8]), Err(Availability::Unavailable))
    })?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| InvocationError::SerializationFailed)?;
    assert_eq!(value["cpu_percent"]["availability"], "WarmingUp");
    assert!(value["cpu_percent"]["value"].is_null());
    Ok(())
}

#[test]
fn concurrent_inflight_grant_revocation_is_fail_closed() -> Result<(), InvocationError> {
    use std::sync::mpsc::sync_channel;
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    let (started_tx, started_rx) = sync_channel(1);
    let (release_tx, release_rx) = sync_channel(1);
    std::thread::scope(|scope| -> Result<(), InvocationError> {
        let owner = &session;
        let token = &grant;
        let cancellation = &cancel;
        let worker = scope.spawn(move || {
            owner.invoke_with(token, VALID, cancellation, Instant::now, |_| {
                assert!(started_tx.send(()).is_ok());
                assert!(release_rx.recv_timeout(Duration::from_secs(2)).is_ok());
                summary()
            })
        });
        assert!(started_rx.recv_timeout(Duration::from_secs(2)).is_ok());
        let second_read = Cell::new(false);
        assert_eq!(
            session.invoke_with(&grant, VALID, &cancel, Instant::now, |_| {
                second_read.set(true);
                summary()
            }),
            Err(InvocationError::Busy)
        );
        assert!(!second_read.get());
        session.revoke()?;
        assert!(release_tx.send(()).is_ok());
        assert_eq!(
            worker
                .join()
                .map_err(|_| InvocationError::StateUnavailable)?,
            Err(InvocationError::Denied)
        );
        Ok(())
    })
}

#[test]
fn held_lease_rejects_and_reaps_fixed_direct_child() -> Result<(), Box<dyn std::error::Error>> {
    use rustix::{
        io::Errno,
        process::{Pid, PidfdFlags, WaitId, WaitIdOptions, pidfd_open, waitid},
    };
    use std::{
        os::fd::AsFd,
        process::{Command, Stdio},
    };

    let (session, grant) = granted().map_err(|error| format!("grant: {error:?}"))?;
    let cancel = Cancellation::default();
    let permit = session
        .admit_isolated_fixture(&grant, VALID, &cancel)
        .map_err(|error| format!("admission: {error:?}"))?;
    assert_eq!(permit.checkpoint(), Ok(()));
    // Hold the actual policy mutex deterministically. The fixed child is
    // already owned by this test and never receives executable input.
    let lease = session.lease.lock().map_err(|_| "poisoned lease")?;
    let child = Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", "import time; time.sleep(15)"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let fd = i32::try_from(child.id())
        .ok()
        .and_then(Pid::from_raw)
        .ok_or_else(|| io::Error::other("invalid fixture pid"))
        .and_then(|pid| pidfd_open(pid, PidfdFlags::empty()).map_err(io::Error::from));
    let was_live = fd.as_ref().is_ok_and(|fd| {
        matches!(
            waitid(
                WaitId::PidFd(fd.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
            ),
            Ok(None)
        )
    });
    let checkpoint = permit.checkpoint();
    let result = permit.run_child(child);
    drop(lease);
    // The observer never consumes the exit; the internal owner must
    // actually reap even when its policy check cannot acquire the lock.
    let fd = fd?;
    assert!(matches!(
        waitid(
            WaitId::PidFd(fd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Err(Errno::CHILD)
    ));
    assert!(was_live);
    assert_eq!(checkpoint, Err(InvocationError::Busy));
    assert_eq!(result, Err(InvocationError::Busy));
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(RetainedChildReap::NoRetainedOwner)
    );
    assert_eq!(session.revoke(), Ok(()));
    assert!(matches!(
        session.admit_isolated_fixture(&grant, VALID, &cancel),
        Err(InvocationError::Denied)
    ));
    Ok(())
}

#[test]
fn isolated_permit_shares_slot_rechecks_and_validates_before_publication()
-> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    let permit = session.admit_isolated_fixture(&grant, VALID, &cancel)?;
    assert!(matches!(
        session.invoke(&grant, VALID, &cancel),
        Err(InvocationError::Busy)
    ));
    assert!(matches!(
        session.admit_isolated_fixture(&grant, VALID, &cancel),
        Err(InvocationError::Busy)
    ));
    let bad = br#"{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":1000},"memory_bytes":{"availability":"Unavailable","value":null}}"#;
    assert_eq!(
        permit.finish_reaped(bad),
        Err(InvocationError::InvalidWorkerResult)
    );
    let next = session.admit_isolated_fixture(&grant, VALID, &cancel)?;
    let bytes = br#"{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25},"memory_bytes":{"availability":"Unavailable","value":null}}"#;
    assert!(next.finish_reaped(bytes).is_ok());
    let pending = session.admit_isolated_fixture(&grant, VALID, &cancel)?;
    cancel.cancel();
    assert_eq!(
        pending.checkpoint(),
        Err(InvocationError::CancelledInFlight)
    );
    assert_eq!(
        pending.finish_reaped(bytes),
        Err(InvocationError::CancelledAfterReturn)
    );
    Ok(())
}

#[test]
fn abandoned_isolated_permit_disables_session_even_after_grant_replacement()
-> Result<(), InvocationError> {
    let (mut session, grant) = granted()?;
    let cancel = Cancellation::default();
    let permit = session.admit_isolated_fixture(&grant, VALID, &cancel)?;
    drop(permit);
    assert!(matches!(
        session.invoke(&grant, VALID, &cancel),
        Err(InvocationError::StateUnavailable)
    ));
    assert!(matches!(
        session.admit_isolated_fixture(&grant, VALID, &cancel),
        Err(InvocationError::StateUnavailable)
    ));
    assert!(matches!(
        session.issue_local_grant(Duration::from_secs(5)),
        Err(InvocationError::StateUnavailable)
    ));
    Ok(())
}

#[test]
fn pap_synthetic_contract_cannot_enter_the_local_summary_sampler() -> Result<(), InvocationError> {
    let (session, grant) = granted()?;
    let cancel = Cancellation::default();
    let reads = Cell::new(0);
    // PAP S3's canonical arguments are [2,2], not a Operlith request.
    // Even an actual local grant cannot alias synthetic capability IDs.
    let wrong: &[(&[u8], InvocationError)] = &[
        (&[2, 2], InvocationError::InvalidRequest),
        (br#"{"capability":"system.get_metrics","version":1,"resource":"synthetic:system","resource_generation":7,"params":{}}"#, InvocationError::Denied),
        (br#"{"capability":"system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":7,"params":{}}"#, InvocationError::Denied),
        (br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"synthetic:system","resource_generation":7,"params":{}}"#, InvocationError::Denied),
        (br#"{"capability":"operlith.git.status","version":1,"resource":"local:system-summary","resource_generation":7,"params":{}}"#, InvocationError::Denied),
    ];
    for (request, error) in wrong {
        assert_eq!(
            session.invoke_with(&grant, request, &cancel, Instant::now, |_| {
                reads.set(reads.get() + 1);
                summary()
            }),
            Err(*error),
        );
        assert_eq!(
            session
                .admit_isolated_fixture(&grant, request, &cancel)
                .err(),
            Some(*error)
        );
    }
    assert_eq!(reads.get(), 0);
    assert!(
        session
            .invoke_with(&grant, VALID, &cancel, Instant::now, |_| summary())
            .is_ok()
    );
    Ok(())
}
