//! Actual sealed producers rejected while alive and streaming against a small pipe.
use super::sealed_output::queued_bytes;
use super::*;
use crate::summary::invocation::MAX_RESULT_BYTES;

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals, pipe sizing and built probe"]
fn atomic_sealed_live_stream_rejects_and_reaps() -> TestResult {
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
    stdfs::remove_file(&source)?;

    for (mode, expected) in [
        (SampleMode::StreamOverflow, InvocationError::OutputLimit),
        (SampleMode::StreamStderr, InvocationError::WorkerStderr),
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
            collect(admitted, fixture).map_err(|e| format!("live stream {mode:?}: {e}"))?;
        assert_eq!(result, Err(expected), "{mode:?}");
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert!(!fence.is_blocked());
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        assert!(
            stdfs::read_to_string(group.0.join("cgroup.procs"))?
                .trim()
                .is_empty()
        );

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
        let (result, observer) = finish(next, fixture, StartCase::Success, &mut next_peer)
            .map_err(|e| format!("fresh summary after {mode:?}: {e}"))?;
        verify_reaped(&observer);
        assert_summary(&result.map_err(|e| format!("fresh summary after {mode:?}: {e:?}"))?)?;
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
    collect_stream_success(image.descriptor())?;
    for rejection in [
        StreamRejection::Cancel,
        StreamRejection::Deadline,
        StreamRejection::Revoke,
        StreamRejection::ExpireGrant,
        StreamRejection::LoseCustody,
        StreamRejection::RevokeAndLoseCustody,
    ] {
        collect_stream_policy_rejection(image.descriptor(), rejection)?;
    }
    for rejection in [
        StreamRejection::Cancel,
        StreamRejection::Deadline,
        StreamRejection::Revoke,
        StreamRejection::ExpireGrant,
    ] {
        collect_stream_residual_rejection(image.descriptor(), rejection)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum StreamRejection {
    Cancel,
    Deadline,
    Revoke,
    ExpireGrant,
    LoseCustody,
    RevokeAndLoseCustody,
}

impl StreamRejection {
    fn loses_custody(self) -> bool {
        matches!(self, Self::LoseCustody | Self::RevokeAndLoseCustody)
    }

    fn error(self) -> InvocationError {
        match self {
            Self::Cancel => InvocationError::CancelledInFlight,
            Self::Deadline => InvocationError::DeadlineInFlight,
            Self::Revoke => InvocationError::Denied,
            Self::ExpireGrant => InvocationError::GrantExpired,
            Self::LoseCustody | Self::RevokeAndLoseCustody => InvocationError::CustodyUnavailable,
        }
    }
}

fn collect_stream_policy_rejection(
    executable: BorrowedFd<'_>,
    rejection: StreamRejection,
) -> TestResult {
    let group = Group::new()?;
    let (mut fence, peer) = group.fence()?;
    let mut peer = Some(peer);
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut admitted = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(admitted.checkpoint())?;
    let fixture = AtomicFixture::spawn_with_mode(
        &group,
        admitted.fence,
        false,
        Some(executable),
        SampleMode::StreamExact,
    )?;
    let result = collect_live_policy_rejection(admitted, fixture, rejection, &mut peer, None)?;
    assert_eq!(result, Err(rejection.error()), "{rejection:?}");
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    assert!(
        stdfs::read_to_string(group.0.join("cgroup.procs"))?
            .trim()
            .is_empty()
    );
    if rejection.loses_custody() {
        assert!(peer.is_none());
        assert!(fence.is_blocked());
        assert!(fence.observe().is_err());
        assert_eq!(
            session.invoke(&grant, REQUEST, &Cancellation::default()),
            Err(InvocationError::StateUnavailable)
        );
        assert_eq!(
            session.issue_local_grant(Duration::from_secs(1)).err(),
            Some(InvocationError::StateUnavailable)
        );
        stdfs::remove_dir(&group.0)?;
        return Ok(());
    }
    assert!(peer.is_some());
    assert!(!fence.is_blocked());
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    let fresh = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let fresh_cancel = Cancellation::default();
    assert_eq!(
        session.invoke(&grant, REQUEST, &fresh_cancel),
        Err(InvocationError::Denied)
    );
    // A replacement grant must actually execute in a different empty scope.
    let next_group = Group::new()?;
    let (mut next_fence, next_peer) = next_group.fence()?;
    let mut next_peer = Some(next_peer);
    assert_ne!(fence.identity(), next_fence.identity());
    let mut next =
        ok(session.admit_custodied_fixture(&fresh, REQUEST, &fresh_cancel, &mut next_fence))?;
    ok(next.checkpoint())?;
    let fixture = AtomicFixture::spawn_with(&next_group, next.fence, false, Some(executable))?;
    let (result, observer) = finish(next, fixture, StartCase::Success, &mut next_peer)
        .map_err(|e| format!("fresh summary after {rejection:?}: {e}"))?;
    verify_reaped(&observer);
    assert_summary(&result.map_err(|e| format!("fresh summary after {rejection:?}: {e:?}"))?)?;
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    assert_eq!(
        ok(next_fence.observe())?.occupancy,
        Occupancy::EmptyObserved
    );
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&next_group.0)?;
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

fn collect_stream_residual_rejection(
    executable: BorrowedFd<'_>,
    rejection: StreamRejection,
) -> TestResult {
    let group = Group::new()?;
    let (mut fence, peer) = group.fence()?;
    let mut peer = Some(peer);
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut admitted = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(admitted.checkpoint())?;
    let fixture = AtomicFixture::spawn_with_mode(
        &group,
        admitted.fence,
        false,
        Some(executable),
        SampleMode::StreamExact,
    )?;
    let mut residual = None;
    let result = collect_live_policy_rejection(
        admitted,
        fixture,
        rejection,
        &mut peer,
        Some((&group, &mut residual)),
    )?;
    assert_eq!(
        result,
        Err(InvocationError::ChildScopeUnconfirmed),
        "{rejection:?}"
    );
    assert!(peer.is_some());
    assert!(!fence.is_blocked());
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    let mut held = residual.ok_or("missing independent residual owner")?;
    held.assert_live()?;
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
    let assert_disabled = |session: &mut LocalSummarySession| {
        assert_eq!(
            session.invoke(&grant, REQUEST, &Cancellation::default()),
            Err(InvocationError::StateUnavailable)
        );
        assert_eq!(
            session.issue_local_grant(Duration::from_secs(1)).err(),
            Some(InvocationError::StateUnavailable)
        );
    };
    assert_disabled(&mut session);
    // Only the independently owning fixture may reap its residual member.
    held.cleanup()?;
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    assert_disabled(&mut session);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

fn collect_live_policy_rejection(
    admitted: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
    rejection: StreamRejection,
    peer: &mut Option<UnixStream>,
    residual: Option<(&Group, &mut Option<HeldChild>)>,
) -> TestResult<Result<Vec<u8>, InvocationError>> {
    let pipe = fixture.stdout.as_ref().ok_or("stdout unavailable")?;
    let fd = pipe.as_raw_fd();
    let capacity = unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, 4096) };
    if capacity <= 0 {
        return Err(io::Error::last_os_error().into());
    }
    let actual = unsafe { libc::fcntl(fd, libc::F_GETPIPE_SZ) };
    if actual != capacity || usize::try_from(actual)? >= MAX_RESULT_BYTES {
        return Err(
            format!("unexpected policy rejection pipe capacity {capacity}/{actual}").into(),
        );
    }
    let capacity = usize::try_from(actual)?;
    let observer_pipe = fcntl_dupfd_cloexec(pipe.as_fd(), 3)?;
    let (owner, observer) = fixture.adopt()?;
    let CustodiedFixturePermit {
        mut permit,
        fence: bound,
    } = admitted;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let count = queued_bytes(&observer_pipe)?;
        if waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )?
        .is_some()
        {
            return Err(format!(
                "policy rejection producer exited before collection, queued={count}"
            )
            .into());
        }
        if count == capacity {
            assert_eq!(ok(bound.observe())?.occupancy, Occupancy::Populated);
            break;
        }
        if Instant::now() >= deadline {
            return Err(
                format!("policy rejection pipe not full, queued={count}/{capacity}").into(),
            );
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(observer_pipe);
    // Introduce an independently owned member only after proving the
    // sealed producer is alive and its private output pipe is full.
    if let Some((group, slot)) = residual {
        let mut held = HeldChild::join(group)?;
        held.assert_live()?;
        assert!(
            waitid(
                WaitId::PidFd(observer.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
            )?
            .is_none()
        );
        *slot = Some(held);
    }
    // Change policy only after proving a live blocked producer. The test-only
    // expiry injections do not change production budgets.
    match rejection {
        StreamRejection::Cancel => permit.cancellation.cancel(),
        StreamRejection::Deadline => permit.deadline = Instant::now(),
        StreamRejection::Revoke => ok(permit.session.revoke())?,
        StreamRejection::LoseCustody => drop(peer.take()),
        StreamRejection::RevokeAndLoseCustody => {
            ok(permit.session.revoke())?;
            drop(peer.take());
        }
        StreamRejection::ExpireGrant => {
            let mut lease = ok(lock_available(&permit.session.lease))?;
            lease.as_mut().ok_or("fixture lease missing")?.expires = Instant::now();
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

fn collect_stream_success(executable: BorrowedFd<'_>) -> TestResult {
    let group = Group::new()?;
    let (mut fence, _peer) = group.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut admitted = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(admitted.checkpoint())?;
    let fixture = AtomicFixture::spawn_with_mode(
        &group,
        admitted.fence,
        false,
        Some(executable),
        SampleMode::StreamExact,
    )?;
    let result = collect_live_success(admitted, fixture)?;
    let actual: serde_json::Value = serde_json::from_slice(&result)?;
    let expected: serde_json::Value = serde_json::from_slice(DATA)?;
    assert_eq!(actual, expected);
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

fn collect_live_success(
    admitted: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
) -> TestResult<Vec<u8>> {
    let pipe = fixture.stdout.as_ref().ok_or("stdout unavailable")?;
    let fd = pipe.as_raw_fd();
    // SAFETY: private fixture pipe; shrink capacity so the fixed producer remains live.
    let capacity = unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, 4096) };
    if capacity <= 0 {
        return Err(io::Error::last_os_error().into());
    }
    let actual = unsafe { libc::fcntl(fd, libc::F_GETPIPE_SZ) };
    if actual != capacity || usize::try_from(actual)? >= MAX_RESULT_BYTES {
        return Err(format!("unexpected streaming pipe capacity {capacity}/{actual}").into());
    }
    let capacity = usize::try_from(actual)?;
    let observer_pipe = fcntl_dupfd_cloexec(pipe.as_fd(), 3)?;
    let (owner, observer) = fixture.adopt()?;
    let CustodiedFixturePermit {
        permit,
        fence: bound,
    } = admitted;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;
    let started = Instant::now();
    let deadline = started + Duration::from_secs(2);
    loop {
        let count = queued_bytes(&observer_pipe)?;
        if waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )?
        .is_some()
        {
            return Err(
                format!("stream exact producer exited before collection, queued={count}").into(),
            );
        }
        if count == capacity {
            assert_eq!(ok(bound.observe())?.occupancy, Occupancy::Populated);
            break;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "stream exact pipe not full, queued={count}/{capacity}, elapsed={:?}",
                started.elapsed()
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(observer_pipe);
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    verify_reaped(&observer);
    let mut marker = Vec::new();
    Read::by_ref(&mut fixture.ready)
        .take(2)
        .read_to_end(&mut marker)?;
    assert_eq!(marker.as_slice(), b"S");
    result.map_err(|e| format!("stream exact publication: {e:?}").into())
}

fn collect(
    admitted: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
) -> TestResult<Result<Vec<u8>, InvocationError>> {
    let pipe = fixture.stdout.as_ref().ok_or("stdout unavailable")?;
    let fd = pipe.as_raw_fd();
    // SAFETY: the fd is a live private fixture pipe; F_SETPIPE_SZ takes an integer.
    let capacity = unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, 4096) };
    if capacity <= 0 {
        return Err(io::Error::last_os_error().into());
    }
    // SAFETY: F_GETPIPE_SZ queries the same live fixture pipe.
    let actual = unsafe { libc::fcntl(fd, libc::F_GETPIPE_SZ) };
    if actual != capacity || usize::try_from(actual)? >= MAX_RESULT_BYTES {
        return Err(format!("unexpected streaming pipe capacity {capacity}/{actual}").into());
    }
    let capacity = usize::try_from(actual)?;
    let observer_pipe = fcntl_dupfd_cloexec(pipe.as_fd(), 3)?;
    let (owner, observer) = fixture.adopt()?;
    let CustodiedFixturePermit {
        permit,
        fence: bound,
    } = admitted;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;

    // No observer reads data or consumes the child's wait. Require actual
    // full pipe and a non-waitable producer before starting collection.
    let started = Instant::now();
    let deadline = started + Duration::from_secs(2);
    loop {
        let count = queued_bytes(&observer_pipe)?;
        if waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )?
        .is_some()
        {
            return Err(format!("stream producer exited before collection, queued={count}").into());
        }
        if count == capacity {
            assert_eq!(ok(bound.observe())?.occupancy, Occupancy::Populated);
            break;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "stream pipe not full, queued={count}/{capacity}, elapsed={:?}",
                started.elapsed()
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(observer_pipe);

    let result = permit.run_owned_child_with(owner, Some(bound), None);
    verify_reaped(&observer);
    let mut marker = Vec::new();
    Read::by_ref(&mut fixture.ready)
        .take(2)
        .read_to_end(&mut marker)?;
    assert_eq!(marker.as_slice(), b"S");
    Ok(result)
}
