//! Actual sealed sample publication requires both output EOFs.
use super::super::dual_eof::retained_writer;
use super::*;

#[derive(Clone, Copy, Debug)]
enum LatePolicy {
    Unchanged,
    Cancel,
    Revoke,
    LoseCustody,
}

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_summary_requires_both_output_eofs() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("operlith-system-summary-worker");
    let bytes = read_probe_bytes()?;
    stdfs::write(&source, &bytes)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let image = ok(prepare_worker_image(
        dir.as_fd(),
        rustix::process::geteuid().as_raw(),
        Sha256::digest(&bytes).into(),
    ))?;

    for (hold_stdout, hold_stderr, policy) in [
        (false, false, LatePolicy::Unchanged),
        (true, false, LatePolicy::Unchanged),
        (false, true, LatePolicy::Unchanged),
        (true, true, LatePolicy::Unchanged),
        (true, false, LatePolicy::Cancel),
        (false, true, LatePolicy::Revoke),
        (true, true, LatePolicy::LoseCustody),
    ] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut peer = Some(peer);
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancel = Cancellation::default();
        let mut admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
        ok(admitted.checkpoint())?;
        let fixture =
            AtomicFixture::spawn_with(&group, admitted.fence, false, Some(image.descriptor()))?;
        let (result, writers) = collect(
            admitted,
            fixture,
            hold_stdout,
            hold_stderr,
            policy,
            &mut peer,
        )
        .map_err(|e| {
            format!("sealed EOF stdout={hold_stdout}, stderr={hold_stderr}, policy={policy:?}: {e}")
        })?;

        if matches!(policy, LatePolicy::LoseCustody) {
            assert!(peer.is_none());
            assert!(fence.is_blocked());
            assert!(fence.observe().is_err());
        } else {
            assert!(peer.is_some());
            assert!(!fence.is_blocked());
            assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        }
        // Physical emptiness alone is not proof that every writer is gone.
        assert!(
            stdfs::read_to_string(group.0.join("cgroup.procs"))?
                .trim()
                .is_empty()
        );
        if hold_stdout || hold_stderr {
            assert_eq!(
                result,
                Err(InvocationError::ChildScopeUnconfirmed),
                "{policy:?}"
            );
            assert_eq!(
                ok(session.poll_retained_child_reap())?,
                RetainedChildReap::Reaped
            );
            assert_disabled(&mut session, &grant);
            drop(writers);
            assert_disabled(&mut session, &grant);
        } else {
            assert_summary(&ok(result)?)?;
        }
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

type Collection = (Result<Vec<u8>, InvocationError>, [Option<OwnedFd>; 2]);

fn collect(
    admitted: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
    hold_stdout: bool,
    hold_stderr: bool,
    policy: LatePolicy,
    peer: &mut Option<UnixStream>,
) -> TestResult<Collection> {
    // The parent owns both independent fixture writers before gate release.
    // Keep only the selected handle(s) during collection.
    let stdout = retained_writer(fixture.stdout.as_ref().ok_or("stdout unavailable")?)?;
    let stderr = retained_writer(fixture.stderr.as_ref().ok_or("stderr unavailable")?)?;
    let (owner, observer) = fixture.adopt()?;
    let CustodiedFixturePermit {
        mut permit,
        fence: bound,
    } = admitted;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;

    // Require an actual successful waitable exit, without consuming it.
    // The collector owns the original wait and the two read streams.
    let started = Instant::now();
    let deadline = started + Duration::from_secs(2);
    loop {
        if let Some(status) = waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )? {
            assert_eq!(status.exit_status(), Some(0));
            break;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "sealed sample did not exit, elapsed={:?}",
                started.elapsed()
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut marker = Vec::new();
    Read::by_ref(&mut fixture.ready)
        .take(2)
        .read_to_end(&mut marker)?;
    assert_eq!(marker.as_slice(), b"S");
    assert_eq!(ok(bound.observe())?.occupancy, Occupancy::EmptyObserved);
    let writers = [hold_stdout.then_some(stdout), hold_stderr.then_some(stderr)];

    match policy {
        LatePolicy::Unchanged => {}
        LatePolicy::Cancel => permit.cancellation.cancel(),
        LatePolicy::Revoke => ok(permit.session.revoke())?,
        LatePolicy::LoseCustody => drop(peer.take()),
    }
    // Same 150 ms fixture-only collection bound as the synthetic EOF test.
    // The positive control retains the ordinary invocation deadline.
    if hold_stdout || hold_stderr {
        permit.deadline = permit
            .deadline
            .min(Instant::now() + Duration::from_millis(150));
    }
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    verify_reaped(&observer);
    Ok((result, writers))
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
