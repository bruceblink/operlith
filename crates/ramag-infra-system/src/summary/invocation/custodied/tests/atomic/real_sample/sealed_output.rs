//! Bounded collection and strict decoding through the actual sealed ELF.
use super::*;
use crate::summary::invocation::MAX_RESULT_BYTES;

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_output_boundaries_reap_and_allow_fresh_authorization() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("ramag-system-summary-worker");
    let bytes = read_probe_bytes()?;
    stdfs::write(&source, &bytes)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let image = ok(prepare_worker_image(
        dir.as_fd(),
        rustix::process::geteuid().as_raw(),
        Sha256::digest(&bytes).into(),
    ))?;
    // The installed pathname is no longer needed after sealing.
    stdfs::remove_file(&source)?;

    for (mode, expected) in [
        (SampleMode::Exact, None),
        (SampleMode::Overflow, Some(InvocationError::OutputLimit)),
        (SampleMode::Stderr, Some(InvocationError::WorkerStderr)),
        (
            SampleMode::StderrWithSummary,
            Some(InvocationError::WorkerStderr),
        ),
        (SampleMode::Failure, Some(InvocationError::WorkerFailed)),
        (
            SampleMode::InvalidSchema,
            Some(InvocationError::InvalidWorkerResult),
        ),
        (
            SampleMode::Malformed,
            Some(InvocationError::InvalidWorkerResult),
        ),
    ] {
        let group = Group::new()?;
        let (mut fence, _peer) = group.fence()?;
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancel = Cancellation::default();
        let mut admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
        ok(admitted.checkpoint())?;
        let fixture = AtomicFixture::spawn_with_mode(
            &group,
            admitted.fence,
            false,
            Some(image.descriptor()),
            mode,
        )?;
        let result =
            collect(admitted, fixture, mode).map_err(|e| format!("sealed output {mode:?}: {e}"))?;
        if let Some(reason) = expected {
            assert_eq!(result, Err(reason), "{mode:?}");
        } else {
            let normal = ok(result)?;
            assert!(normal.len() < MAX_RESULT_BYTES);
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&normal)?,
                serde_json::from_slice::<serde_json::Value>(DATA)?,
            );
        }
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert!(!fence.is_blocked());
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);

        // Even a rejected result may release the slot only after actual
        // reap and scope confirmation. Another invocation needs fresh
        // explicit authorization and a distinct isolated scope.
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
        let mut next =
            ok(session.admit_custodied_fixture(&fresh, REQUEST, &fresh_cancel, &mut next_fence))?;
        ok(next.checkpoint())?;
        let fixture =
            AtomicFixture::spawn_with(&next_group, next.fence, false, Some(image.descriptor()))?;
        let (result, observer) = finish(next, fixture, StartCase::Success, &mut next_peer)?;
        verify_reaped(&observer);
        assert_summary(&ok(result)?)?;
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert_eq!(
            ok(next_fence.observe())?.occupancy,
            Occupancy::EmptyObserved
        );
        stdfs::remove_dir(&next_group.0)?;
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

fn collect(
    admitted: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
    mode: SampleMode,
) -> TestResult<Result<Vec<u8>, InvocationError>> {
    let (owner, observer) = fixture.adopt()?;
    let CustodiedFixturePermit {
        permit,
        fence: bound,
    } = admitted;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;
    // Small fixed outputs fit in the pipes and can reach waitable exit
    // before collection. Large modes must drain concurrently; waiting
    // for exit first could deadlock against the kernel pipe capacity.
    if !matches!(mode, SampleMode::Exact | SampleMode::Overflow) {
        let started = Instant::now();
        let deadline = started + Duration::from_secs(2);
        loop {
            if let Some(status) = waitid(
                WaitId::PidFd(observer.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
            )? {
                let expected = if matches!(mode, SampleMode::Failure) {
                    2
                } else {
                    0
                };
                assert_eq!(status.exit_status(), Some(expected), "{mode:?}");
                break;
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "sealed output {mode:?} did not exit, elapsed={:?}",
                    started.elapsed()
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    verify_reaped(&observer);
    let mut marker = Vec::new();
    Read::by_ref(&mut fixture.ready)
        .take(2)
        .read_to_end(&mut marker)?;
    assert_eq!(marker.as_slice(), b"S");
    Ok(result)
}
