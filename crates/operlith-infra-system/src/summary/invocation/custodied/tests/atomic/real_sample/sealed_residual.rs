//! Real failed sealed execution with an independently owned residual member.
use super::*;

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3 and executable memfd seals"]
fn atomic_sealed_exec_failure_with_residual_member_disables_session() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("operlith-system-summary-worker");
    let invalid = b"operlith fixture: not an executable image";
    stdfs::write(&source, invalid)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let uid = rustix::process::geteuid().as_raw();
    let image = ok(prepare_worker_image(
        dir.as_fd(),
        uid,
        Sha256::digest(invalid).into(),
    ))?;

    for case in [
        FailedExecPolicy::Unchanged,
        FailedExecPolicy::Cancel,
        FailedExecPolicy::Revoke,
    ] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut peer = Some(peer);
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let mut admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        ok(admitted.checkpoint())?;
        let fixture =
            AtomicFixture::spawn_with(&group, admitted.fence, false, Some(image.descriptor()))?;
        let mut residual = None;
        collect_failed_exec(
            admitted,
            fixture,
            case,
            &mut peer,
            Some((&group, &mut residual)),
        )
        .map_err(|error| format!("failed exec residual case {case:?}: {error}"))?;

        // The direct child was reaped; the independent owner's live member
        // is still present. Physical scope occupancy is not custody loss.
        assert!(peer.is_some());
        assert!(!fence.is_blocked());
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        let mut held = residual.ok_or("missing independent residual owner")?;
        held.assert_live()?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
        assert_disabled(&mut session, &grant);

        // Cleanup is performed exclusively by the independent test owner.
        // Later physical emptiness cannot reactivate the failed session.
        held.cleanup()?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        assert_disabled(&mut session, &grant);
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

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
