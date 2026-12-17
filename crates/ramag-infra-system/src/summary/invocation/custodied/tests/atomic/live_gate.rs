//! Fixed live-child negative regression after authorized gate release.
use super::super::residual_scope::HeldChild;
use super::*;
use std::io::Read;

#[derive(Clone, Copy)]
enum LiveRejection {
    LoseCustody,
    RevokeAndLoseCustody,
    Cancel,
    Revoke,
    ExpireGrant,
    ExpireDeadline,
    CancelAndDeadline,
    ExpireGrantAndDeadline,
    ExpireGrantCancelAndDeadline,
    RevokeCancelAndDeadline,
}

impl LiveRejection {
    fn error(self) -> InvocationError {
        match self {
            Self::LoseCustody | Self::RevokeAndLoseCustody => InvocationError::CustodyUnavailable,
            Self::Cancel | Self::CancelAndDeadline => InvocationError::CancelledInFlight,
            Self::Revoke | Self::RevokeCancelAndDeadline => InvocationError::Denied,
            Self::ExpireGrant
            | Self::ExpireGrantAndDeadline
            | Self::ExpireGrantCancelAndDeadline => InvocationError::GrantExpired,
            Self::ExpireDeadline => InvocationError::DeadlineInFlight,
        }
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn live_payload_custody_loss_reaps_original_child() -> TestResult {
    for case in [
        LiveRejection::LoseCustody,
        LiveRejection::RevokeAndLoseCustody,
    ] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut peer = Some(peer);
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        let (result, observer) = run_live(admitted, &group, &mut peer, case, None)?;
        assert_eq!(result, Err(case.error()));
        assert!(peer.is_none());
        verify_reaped(&observer);
        assert!(fence.is_blocked());
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert_eq!(
            session.invoke(&grant, REQUEST, &cancellation),
            Err(InvocationError::StateUnavailable)
        );
        assert_eq!(
            session.issue_local_grant(Duration::from_secs(1)).err(),
            Some(InvocationError::StateUnavailable)
        );
        assert!(
            stdfs::read_to_string(group.0.join("cgroup.procs"))?
                .trim()
                .is_empty()
        );
        assert!(fence.observe().is_err());
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

fn run_live(
    admitted: CustodiedFixturePermit<'_>,
    group: &Group,
    peer: &mut Option<UnixStream>,
    case: LiveRejection,
    residual: Option<&mut Option<HeldChild>>,
) -> TestResult<(Result<Vec<u8>, InvocationError>, OwnedFd)> {
    let mut fixture = AtomicFixture::spawn_fixed(group, admitted.fence, true)?;
    let CustodiedFixturePermit {
        mut permit,
        fence: bound,
    } = admitted;
    let (owner, observer) = fixture.adopt()?;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;
    // Read a real start marker before changing policy. The fixed payload
    // deliberately remains alive, rather than returning a result.
    let mut poll = [rustix::event::PollFd::new(
        &fixture.ready,
        rustix::event::PollFlags::IN,
    )];
    let timeout = rustix::event::Timespec {
        tv_sec: 2,
        tv_nsec: 0,
    };
    if rustix::event::poll(&mut poll, Some(&timeout))? != 1 {
        return Err("live fixture start timeout".into());
    }
    let mut marker = [0u8; 1];
    fixture.ready.read_exact(&mut marker)?;
    assert_eq!(marker, *b"S");
    assert_eq!(owner.live_pid()?, Some(fixture.pid));
    assert!(
        waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        )?
        .is_none()
    );
    // The additional owner joins only after the original child has
    // crossed the gate. Its handle remains with the outer test.
    if let Some(slot) = residual {
        *slot = Some(HeldChild::join(group)?);
        assert_eq!(owner.live_pid()?, Some(fixture.pid));
    }
    match case {
        LiveRejection::LoseCustody => drop(peer.take()),
        LiveRejection::RevokeAndLoseCustody => {
            ok(permit.session.revoke())?;
            drop(peer.take());
        }
        LiveRejection::Cancel => permit.cancellation.cancel(),
        LiveRejection::Revoke => ok(permit.session.revoke())?,
        LiveRejection::ExpireGrant => {
            let mut lease = ok(lock_available(&permit.session.lease))?;
            lease.as_mut().ok_or("fixture lease missing")?.expires = Instant::now();
        }
        LiveRejection::ExpireDeadline => permit.deadline = Instant::now(),
        LiveRejection::CancelAndDeadline => {
            permit.deadline = Instant::now();
            permit.cancellation.cancel();
        }
        LiveRejection::ExpireGrantAndDeadline | LiveRejection::ExpireGrantCancelAndDeadline => {
            let now = Instant::now();
            permit.deadline = now;
            let mut lease = ok(lock_available(&permit.session.lease))?;
            lease.as_mut().ok_or("fixture lease missing")?.expires = now;
            if matches!(case, LiveRejection::ExpireGrantCancelAndDeadline) {
                permit.cancellation.cancel();
            }
        }
        LiveRejection::RevokeCancelAndDeadline => {
            permit.deadline = Instant::now();
            permit.cancellation.cancel();
            ok(permit.session.revoke())?;
        }
    }
    assert_eq!(owner.live_pid()?, Some(fixture.pid));
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    Ok((result, observer))
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn live_policy_rejection_requires_reap_before_fresh_authorization() -> TestResult {
    for case in [
        LiveRejection::Cancel,
        LiveRejection::Revoke,
        LiveRejection::ExpireGrant,
        LiveRejection::ExpireDeadline,
        LiveRejection::CancelAndDeadline,
        LiveRejection::ExpireGrantAndDeadline,
        LiveRejection::ExpireGrantCancelAndDeadline,
        LiveRejection::RevokeCancelAndDeadline,
    ] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut peer = Some(peer);
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        let (result, observer) = run_live(admitted, &group, &mut peer, case, None)?;
        assert_eq!(result, Err(case.error()));
        verify_reaped(&observer);
        assert!(peer.is_some());
        assert!(!fence.is_blocked());
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );

        // Normal policy rejection with confirmed cleanup must not turn into
        // permanent custody failure. Require an explicit replacement grant
        // and a new isolated scope; never treat the prior result as success.
        let fresh = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let fresh_cancel = Cancellation::default();
        assert_eq!(
            session.invoke(&grant, REQUEST, &fresh_cancel),
            Err(InvocationError::Denied)
        );
        let next_group = Group::new()?;
        let (mut next_fence, next_peer) = next_group.fence()?;
        let mut next_peer = Some(next_peer);
        assert_ne!(fence.identity(), next_fence.identity());
        let next =
            ok(session.admit_custodied_fixture(&fresh, REQUEST, &fresh_cancel, &mut next_fence))?;
        let fixture = AtomicFixture::spawn(&next_group, next.fence)?;
        let (result, observer) = finish(next, fixture, StartCase::Success, &mut next_peer)?;
        verify_reaped(&observer);
        let actual: serde_json::Value = serde_json::from_slice(&ok(result)?)?;
        assert_eq!(actual, serde_json::from_slice::<serde_json::Value>(DATA)?);
        assert_eq!(
            ok(next_fence.observe())?.occupancy,
            Occupancy::EmptyObserved
        );
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        stdfs::remove_dir(&next_group.0)?;
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn live_policy_rejection_with_residual_member_disables_session() -> TestResult {
    for case in [
        LiveRejection::Cancel,
        LiveRejection::Revoke,
        LiveRejection::ExpireGrant,
        LiveRejection::ExpireDeadline,
    ] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut peer = Some(peer);
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        let mut residual = None;
        let (result, observer) = run_live(admitted, &group, &mut peer, case, Some(&mut residual))?;
        // The original owner has reaped its child, but the final scope
        // check must not confuse that with full resource reclamation.
        assert_eq!(result, Err(InvocationError::ChildScopeUnconfirmed));
        verify_reaped(&observer);
        assert!(peer.is_some());
        assert!(!fence.is_blocked());
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        let mut residual = residual.ok_or("independent owner missing")?;
        residual.assert_live()?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
        let fresh_cancel = Cancellation::default();
        assert_eq!(
            session.invoke(&grant, REQUEST, &fresh_cancel),
            Err(InvocationError::StateUnavailable)
        );
        assert_eq!(
            session.issue_local_grant(Duration::from_secs(1)).err(),
            Some(InvocationError::StateUnavailable)
        );

        // Only the independent test owner may clean up its own child.
        // Empty scope afterwards is not authority to reactivate the session.
        residual.cleanup()?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        assert_eq!(
            session.invoke(&grant, REQUEST, &fresh_cancel),
            Err(InvocationError::StateUnavailable)
        );
        assert_eq!(
            session.issue_local_grant(Duration::from_secs(1)).err(),
            Some(InvocationError::StateUnavailable)
        );
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}
