use super::*;

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn atomic_gate_post_release_custody_loss_disables_session() -> TestResult {
    for case in [
        StartCase::LoseCustodyAfterRelease,
        StartCase::RevokeAndLoseCustodyAfterRelease,
    ] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut peer = Some(peer);
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let mut permit =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        ok(permit.checkpoint())?;
        let fixture = AtomicFixture::spawn(&group, permit.fence)?;
        let (result, observer) = finish(permit, fixture, case, &mut peer)?;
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
        // Physical emptiness is cleanup evidence, not restored custody.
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
