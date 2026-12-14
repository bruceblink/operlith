use super::*;
use crate::summary::invocation::{Cancellation, LocalSummarySession};
use std::{
    num::NonZeroU64,
    process::{Command, Stdio},
};

#[test]
fn reaped_child_with_other_pipe_writer_disables_session() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::summary::invocation::RetainedChildReap;
    use rustix::fs::{Mode, open};
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = session
        .issue_local_grant(Duration::from_secs(10))
        .map_err(|e| format!("grant: {e:?}"))?;
    let cancel = Cancellation::default();
    let request = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
    let mut permit = session
        .admit_isolated_fixture(&grant, request, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    let child = Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", "import time; time.sleep(1)"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut owner = Owner::new(child);
    // Simulate a write end held outside the direct child, using a
    // fixed trusted fixture and a parent-owned handle. No descendants
    // are launched and no orphan is left behind.
    let extra = open(
        format!("/proc/{}/fd/1", owner.pid),
        OFlags::WRONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    );
    if extra.is_err() {
        // Preserve ownership and clean up if fixture setup failed.
        let _ = owner.stop(StopReason::Io);
    }
    let extra = extra?;
    // Prove natural direct-child reap before exercising the still-open
    // writer. Reaping alone must not permit successful publication.
    let end = Instant::now() + Duration::from_secs(3);
    while !owner.poll_retained_reap() {
        if Instant::now() >= end {
            let _ = owner.stop(StopReason::Io);
            return Err("fixture did not exit naturally".into());
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    assert_eq!(owner.successful_exit, Some(true));
    permit.deadline = Instant::now() + Duration::from_millis(50);
    let outcome = permit.run_owned_child(owner);
    assert_eq!(outcome, Err(InvocationError::ChildScopeUnconfirmed));
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(RetainedChildReap::Reaped)
    );
    // Even release of the simulated extra writer cannot reopen admission.
    drop(extra);
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(RetainedChildReap::NoRetainedOwner)
    );
    assert!(matches!(
        session.issue_local_grant(Duration::from_secs(1)),
        Err(InvocationError::StateUnavailable)
    ));
    Ok(())
}

#[test]
fn missing_output_pipe_cannot_be_treated_as_observed_eof() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::summary::invocation::RetainedChildReap;
    // Exercise each missing pipe independently. Child::stdout/stderr
    // being None at transfer is not evidence that EOF was observed.
    for missing_stdout in [true, false] {
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = session
            .issue_local_grant(Duration::from_secs(10))
            .map_err(|e| format!("grant: {e:?}"))?;
        let cancel = Cancellation::default();
        let request = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
        let permit = session
            .admit_isolated_fixture(&grant, request, &cancel)
            .map_err(|e| format!("admission: {e:?}"))?;
        let child = Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "pass"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(if missing_stdout {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .stderr(if missing_stdout {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .spawn()?;
        assert_eq!(
            permit.run_child(child),
            Err(InvocationError::ChildScopeUnconfirmed)
        );
        assert_eq!(
            session.poll_retained_child_reap(),
            Ok(RetainedChildReap::Reaped)
        );
        assert_eq!(
            session.poll_retained_child_reap(),
            Ok(RetainedChildReap::NoRetainedOwner)
        );
        assert!(matches!(
            session.issue_local_grant(Duration::from_secs(1)),
            Err(InvocationError::StateUnavailable)
        ));
    }
    Ok(())
}

#[test]
fn expired_cleanup_budget_is_not_renewed_or_resignalled() -> Result<(), Box<dyn std::error::Error>>
{
    let child = Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", "import time; time.sleep(3)"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut owner = Owner::new(child);
    let fd = owner
        .pidfd
        .as_ref()
        .ok_or_else(|| io::Error::other("fixture has no pidfd"))?;
    let observer = rustix::io::dup(fd)?;
    let deadline = Instant::now();
    owner.stop_deadline = Some(deadline);
    let first = owner.stop(StopReason::Io);
    let second = owner.stop(StopReason::Io);
    let unchanged = owner.stop_deadline == Some(deadline) && !owner.stop_sent;
    // Fixed test-only cleanup via retained descriptor, never PID fallback.
    pidfd_send_signal(&observer, Signal::KILL)?;
    let end = Instant::now() + REAP_WAIT;
    while !owner.poll_retained_reap() {
        if Instant::now() >= end {
            return Err("test child not reclaimed".into());
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    assert!(matches!(first, Outcome::Unreclaimed(StopReason::Io)));
    assert!(matches!(second, Outcome::Unreclaimed(StopReason::Io)));
    assert!(unchanged);
    Ok(())
}

#[test]
fn missing_pidfd_retains_owner_and_disables_session() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = session
        .issue_local_grant(Duration::from_secs(10))
        .map_err(|e| format!("grant: {e:?}"))?;
    let cancel = Cancellation::default();
    let request = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
    let permit = session
        .admit_isolated_fixture(&grant, request, &cancel)
        .map_err(|e| format!("admission: {e:?}"))?;
    let child = Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", "import time; time.sleep(3)"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut owner = Owner::new(child);
    // Inject loss of the verified handle without relying on a real
    // uninterruptible task. The saved test-only handle permits cleanup.
    let saved = owner
        .pidfd
        .take()
        .ok_or_else(|| io::Error::other("fixture has no pidfd"))?;
    let observed = permit.run_owned_child(owner);
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(crate::summary::invocation::RetainedChildReap::Pending)
    );
    let retained = session
        .unreclaimed
        .get_mut()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(owner) = retained.as_mut() {
        // Restore a duplicated handle ONLY for test cleanup, never
        // re-enable the disabled session or claim failure recovered.
        owner.pidfd = Some(rustix::io::dup(&saved)?);
    } else {
        // Defensive test cleanup if the retention invariant regresses.
        let _ = pidfd_send_signal(&saved, Signal::KILL);
        let end = Instant::now() + REAP_WAIT;
        loop {
            match waitid(
                WaitId::PidFd(saved.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG,
            ) {
                Ok(Some(_)) | Err(Errno::CHILD) => break,
                Ok(None) | Err(Errno::INTR) if Instant::now() < end => {
                    std::thread::sleep(POLL_INTERVAL)
                }
                _ => break,
            }
        }
        return Err("unreclaimed fixture owner was lost".into());
    }
    assert_eq!(observed, Err(InvocationError::ChildUnreclaimed));
    assert!(matches!(
        session.admit_isolated_fixture(&grant, request, &cancel),
        Err(InvocationError::StateUnavailable)
    ));
    assert!(matches!(
        session.issue_local_grant(Duration::from_secs(1)),
        Err(InvocationError::StateUnavailable)
    ));
    // Explicit late cleanup uses only the saved handle (test-only
    // injection) and a fresh nonblocking observation, not a new owner.
    pidfd_send_signal(&saved, Signal::KILL)?;
    let end = Instant::now() + REAP_WAIT;
    loop {
        match session.poll_retained_child_reap() {
            Ok(crate::summary::invocation::RetainedChildReap::Reaped) => break,
            Ok(crate::summary::invocation::RetainedChildReap::Pending) if Instant::now() < end => {
                std::thread::sleep(POLL_INTERVAL);
            }
            other => return Err(format!("unexpected late reap observation: {other:?}").into()),
        }
    }
    assert_eq!(
        session.poll_retained_child_reap(),
        Ok(crate::summary::invocation::RetainedChildReap::NoRetainedOwner)
    );
    assert!(matches!(
        session.issue_local_grant(Duration::from_secs(1)),
        Err(InvocationError::StateUnavailable)
    ));
    drop(session);
    assert!(matches!(
        waitid(
            WaitId::PidFd(saved.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Err(Errno::CHILD)
    ));
    Ok(())
}
