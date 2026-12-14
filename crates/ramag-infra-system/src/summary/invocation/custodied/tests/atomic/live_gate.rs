//! Fixed live-child negative regression after authorized gate release.
use super::*;
use std::io::Read;

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn live_payload_custody_loss_reaps_original_child() -> TestResult {
    for revoke in [false, true] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        let (result, observer) = run_live(admitted, &group, peer, revoke)?;
        assert_eq!(result, Err(InvocationError::CustodyUnavailable));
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
    peer: UnixStream,
    revoke: bool,
) -> TestResult<(Result<Vec<u8>, InvocationError>, OwnedFd)> {
    let mut fixture = AtomicFixture::spawn_fixed(group, admitted.fence, true)?;
    let CustodiedFixturePermit {
        permit,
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
    if revoke {
        ok(permit.session.revoke())?;
    }
    drop(peer);
    assert_eq!(owner.live_pid()?, Some(fixture.pid));
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    Ok((result, observer))
}
