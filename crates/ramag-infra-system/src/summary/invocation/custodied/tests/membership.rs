//! Real fixed children in private test scopes, no external PID or group signals.
use super::*;

fn assert_disabled(session: &mut LocalSummarySession, grant: &LocalGrant) {
    assert_eq!(
        session.invoke(grant, REQUEST, &Cancellation::default()),
        Err(InvocationError::StateUnavailable)
    );
    assert_eq!(
        session.issue_local_grant(Duration::from_secs(1)).err(),
        Some(InvocationError::StateUnavailable)
    );
}

fn observe_child(child: &mut Child) -> TestResult<std::os::fd::OwnedFd> {
    let result = Pid::from_raw(i32::try_from(child.id())?)
        .ok_or("invalid fixture PID")
        .and_then(|pid| pidfd_open(pid, PidfdFlags::empty()).map_err(|_| "pidfd unavailable"));
    match result {
        Ok(fd) => Ok(fd),
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error.into())
        }
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn live_child_in_another_scope_cannot_publish() -> TestResult {
    let target = Group::new()?;
    let other = Group::new()?;
    let (mut fence, _peer) = target.fence()?;
    let (mut other_fence, _other_peer) = other.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(permit.checkpoint())?;
    let mut child = other.spawn(true)?;
    let observer = observe_child(&mut child)?;
    // The tested owner must clean up only this direct child using its
    // retained pidfd. The other group is never a source of authority.
    assert_eq!(
        permit.run_child(child),
        Err(InvocationError::ChildMembershipUnconfirmed)
    );
    verify_reaped(&observer);
    assert_disabled(&mut session, &grant);
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    assert_eq!(
        ok(other_fence.observe())?.occupancy,
        Occupancy::EmptyObserved
    );
    stdfs::remove_dir(&target.0)?;
    stdfs::remove_dir(&other.0)?;
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn already_exited_member_cannot_publish_even_valid_output() -> TestResult {
    let group = Group::new()?;
    let (mut fence, _peer) = group.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(permit.checkpoint())?;
    let mut child = group.spawn(false)?;
    let observer = observe_child(&mut child)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let status = loop {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("fixture did not exit".into());
        }
        match waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        ) {
            Ok(Some(status)) => break status.exit_status(),
            Ok(None) | Err(Errno::INTR) => std::thread::sleep(Duration::from_millis(2)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.into());
            }
        }
    };
    let result = permit.run_child(child);
    assert_eq!(status, Some(0));
    verify_reaped(&observer);
    assert_eq!(result, Err(InvocationError::ChildMembershipUnconfirmed));
    assert_disabled(&mut session, &grant);
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}
