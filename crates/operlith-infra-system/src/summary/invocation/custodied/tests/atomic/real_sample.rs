//! Explicit opt-in fixture executing the fixed, locally built sample probe.
use super::super::residual_scope::HeldChild;
use super::*;

mod post_exec_fds;
mod sealed_eof;
mod sealed_output;
mod sealed_residual;
mod sealed_stream;
use crate::summary::worker_image::{
    MAX_WORKER_IMAGE_BYTES, WorkerImageError, prepare_worker_image,
};
use rustix::fs::{FileType, fstat};
use rustix::io::{FdFlags, fcntl_getfd};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    os::fd::AsRawFd,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

fn sample_profile(current: &Path) -> TestResult<&Path> {
    let parent = current.parent().ok_or("test binary has no parent")?;
    if parent.file_name().and_then(|name| name.to_str()) == Some("deps") {
        return parent
            .parent()
            .ok_or_else(|| "test profile directory missing".into());
    }
    // Some Cargo build runners place the executable under build/<crate>/<hash>/out.
    // Accept only that fixed crate layout, never a request-selected probe path.
    let name = |path: &Path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
    };
    let hash = parent.parent().ok_or("test hash directory missing")?;
    let package = hash.parent().ok_or("test package directory missing")?;
    let build = package.parent().ok_or("test build directory missing")?;
    if name(parent).as_deref() != Some("out")
        || name(package).as_deref() != Some("operlith-infra-system")
        || name(build).as_deref() != Some("build")
        || !name(hash).is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("unexpected unit-test directory".into());
    }
    build
        .parent()
        .ok_or_else(|| "test profile directory missing".into())
}

#[test]
fn sample_probe_profile_accepts_only_known_test_layouts() -> TestResult {
    for path in [
        "/target/debug/deps/operlith_infra_system-0123456789abcdef",
        "/target/debug/build/operlith-infra-system/0123456789abcdef/out/operlith_infra_system-0123456789abcdef",
    ] {
        assert_eq!(sample_profile(Path::new(path))?, Path::new("/target/debug"));
    }
    for path in [
        "/target/debug/build/other/0123456789abcdef/out/test",
        "/target/debug/build/operlith-infra-system/invalid/out/test",
        "/tmp/test",
    ] {
        assert!(sample_profile(Path::new(path)).is_err());
    }
    Ok(())
}

fn probe_path() -> TestResult<PathBuf> {
    Ok(sample_profile(&std::env::current_exe()?)?.join("examples/system_summary_process_probe"))
}

fn pinned_probe() -> TestResult<OwnedFd> {
    let fd = fs::open(
        probe_path()?,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let stat = fstat(&fd)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_ino == 0
        || stat.st_mode & 0o111 == 0
        || fd.as_raw_fd() <= 2
        || !fcntl_getfd(&fd)?.contains(FdFlags::CLOEXEC)
    {
        return Err("fixed sample probe identity rejected".into());
    }
    Ok(fd)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2, clone3 and built process probe"]
fn atomic_real_summary_obeys_authorization_and_publication() -> TestResult {
    let executable = pinned_probe()?;
    run_sample_cases(executable.as_fd())
}

// The sealed fixture is built only from the fixed Cargo example and a
// private test installation. Its digest is not a release trust anchor.
struct Installation(PathBuf);

impl Installation {
    fn new() -> TestResult<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "operlith-sealed-probe-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        stdfs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Installation {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir_all(&self.0);
    }
}

fn read_probe_bytes() -> TestResult<Vec<u8>> {
    let probe = fs::open(
        probe_path()?,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )?;
    let stat = fstat(&probe)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_mode & 0o111 == 0 {
        return Err("fixed sample probe identity rejected".into());
    }
    let mut bytes = Vec::new();
    File::from(probe)
        .take(MAX_WORKER_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_WORKER_IMAGE_BYTES {
        return Err("fixed sample probe exceeds worker image bounds".into());
    }
    Ok(bytes)
}

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_summary_obeys_authorization_and_publication() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("operlith-system-summary-worker");
    let bytes = read_probe_bytes()?;
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    stdfs::write(&source, &bytes)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let uid = rustix::process::geteuid().as_raw();
    let image = ok(prepare_worker_image(dir.as_fd(), uid, digest))?;
    assert_eq!(image.digest(), digest);
    assert_eq!(image.byte_len(), bytes.len() as u64);
    // Remove the original inode and install a different image before clone.
    // Only the retained sealed descriptor may reach the fixed execveat path.
    stdfs::remove_file(&source)?;
    stdfs::write(&source, b"replacement image")?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    assert_eq!(
        prepare_worker_image(dir.as_fd(), uid, digest).err(),
        Some(WorkerImageError::DigestMismatch)
    );
    run_sample_cases(image.descriptor())
}

#[test]
#[ignore = "requires Linux 6.3+ executable memfd seals and built fixed probe"]
fn sealed_probe_exec_reports_exact_self_image_digest() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("operlith-system-summary-worker");
    let bytes = read_probe_bytes()?;
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let uid = rustix::process::geteuid().as_raw();

    // The expected value is derived from the fixed Cargo example fixture,
    // not from the unit-test harness or a production release trust source.
    let mut altered = bytes.clone();
    altered[0] ^= 1;
    stdfs::write(&source, altered)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    assert_eq!(
        prepare_worker_image(dir.as_fd(), uid, digest).err(),
        Some(WorkerImageError::DigestMismatch)
    );

    stdfs::write(&source, &bytes)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let mut wrong_digest = digest;
    wrong_digest[0] ^= 1;
    assert_eq!(
        prepare_worker_image(dir.as_fd(), uid, wrong_digest).err(),
        Some(WorkerImageError::DigestMismatch)
    );

    let image = ok(prepare_worker_image(dir.as_fd(), uid, digest))?;
    assert_eq!(image.digest(), digest);
    let executable = format!("/proc/self/fd/{}", image.descriptor().as_raw_fd());
    let output = Command::new(executable)
        .arg("--fixed-self-image-sha256")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()?;
    assert!(
        output.status.success(),
        "sealed probe failed to execute: {}",
        output.status
    );
    let actual = String::from_utf8(output.stdout)?;
    let expected = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(actual, format!("{expected}\n"));
    Ok(())
}

fn run_sample_cases(executable: BorrowedFd<'_>) -> TestResult {
    for case in [
        StartCase::Success,
        StartCase::Cancel,
        StartCase::Revoke,
        StartCase::RevokeAfterRelease,
        StartCase::CancelAfterRelease,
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
        let fixture = AtomicFixture::spawn_with(&group, permit.fence, false, Some(executable))?;
        let (result, observer) = finish(permit, fixture, case, &mut peer)
            .map_err(|error| format!("sample case {case:?}: {error}"))?;
        verify_reaped(&observer);
        if let Some(error) = case.collection_rejection() {
            assert_eq!(result, Err(error));
        } else {
            let bytes = ok(result)?;
            assert_summary(&bytes)?;
        }
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

fn assert_summary(bytes: &[u8]) -> TestResult {
    assert!(bytes.len() <= crate::summary::invocation::MAX_RESULT_BYTES);
    let actual: serde_json::Value = serde_json::from_slice(bytes)?;
    assert!(actual["captured_unix_ms"].as_u64().is_some_and(|v| v > 1));
    assert_eq!(actual["cpu_percent"]["availability"], "Available");
    assert!(
        actual["cpu_percent"]["value"]
            .as_f64()
            .is_some_and(|v| (0.0..=100.0).contains(&v))
    );
    assert_eq!(actual["memory_bytes"]["availability"], "Available");
    let mem = &actual["memory_bytes"]["value"];
    let total = mem["total"].as_u64().ok_or("missing memory total")?;
    let used = mem["used"].as_u64().ok_or("missing memory used")?;
    assert!(total > 0 && used <= total);
    Ok(())
}

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_exec_failure_reaps_and_allows_fresh_authorization() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("operlith-system-summary-worker");
    // A correct digest and complete seals do not guarantee ELF validity.
    // Nothing request-selected is ever executed by this fixed fixture.
    let invalid = b"operlith fixture: not an executable image";
    let invalid_digest: [u8; 32] = Sha256::digest(invalid).into();
    stdfs::write(&source, invalid)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let uid = rustix::process::geteuid().as_raw();
    let bad_image = ok(prepare_worker_image(dir.as_fd(), uid, invalid_digest))?;
    assert_eq!(bad_image.digest(), invalid_digest);

    // Supply a valid executable at the installation name after sealing.
    // A pathname fallback would execute it instead of failing with 88.
    stdfs::remove_file(&source)?;
    let bytes = read_probe_bytes()?;
    let valid_digest: [u8; 32] = Sha256::digest(&bytes).into();
    stdfs::write(&source, &bytes)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    assert_eq!(
        prepare_worker_image(dir.as_fd(), uid, invalid_digest).err(),
        Some(WorkerImageError::DigestMismatch)
    );
    let good_image = ok(prepare_worker_image(dir.as_fd(), uid, valid_digest))?;
    assert_eq!(good_image.digest(), valid_digest);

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
        AtomicFixture::spawn_with(&group, admitted.fence, false, Some(bad_image.descriptor()))?;
    collect_failed_exec(
        admitted,
        fixture,
        FailedExecPolicy::Unchanged,
        &mut peer,
        None,
    )?;
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);

    // A failed execution with confirmed cleanup is not a custody loss.
    // A new grant and fresh scope may execute the independently sealed
    // valid probe; the failed descriptor is never silently retried.
    let fresh = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let fresh_cancel = Cancellation::default();
    let next_group = Group::new()?;
    let (mut next_fence, next_peer) = next_group.fence()?;
    let mut next_peer = Some(next_peer);
    assert_ne!(fence.identity(), next_fence.identity());
    let mut next =
        ok(session.admit_custodied_fixture(&fresh, REQUEST, &fresh_cancel, &mut next_fence))?;
    ok(next.checkpoint())?;
    let fixture = AtomicFixture::spawn_with(
        &next_group,
        next.fence,
        false,
        Some(good_image.descriptor()),
    )?;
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
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&next_group.0)?;
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum FailedExecPolicy {
    Unchanged,
    Cancel,
    Revoke,
    LoseCustody,
    RevokeAndLoseCustody,
}

impl FailedExecPolicy {
    fn error(self) -> InvocationError {
        match self {
            Self::Unchanged => InvocationError::WorkerFailed,
            Self::Cancel => InvocationError::CancelledInFlight,
            Self::Revoke => InvocationError::Denied,
            Self::LoseCustody | Self::RevokeAndLoseCustody => InvocationError::CustodyUnavailable,
        }
    }

    fn loses_custody(self) -> bool {
        matches!(self, Self::LoseCustody | Self::RevokeAndLoseCustody)
    }
}

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_exec_failure_obeys_late_policy_and_custody() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("operlith-system-summary-worker");
    let invalid = b"operlith fixture: not an executable image";
    let uid = rustix::process::geteuid().as_raw();
    stdfs::write(&source, invalid)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let bad_image = ok(prepare_worker_image(
        dir.as_fd(),
        uid,
        Sha256::digest(invalid).into(),
    ))?;
    stdfs::remove_file(&source)?;
    let bytes = read_probe_bytes()?;
    stdfs::write(&source, &bytes)?;
    stdfs::set_permissions(&source, stdfs::Permissions::from_mode(0o700))?;
    let good_image = ok(prepare_worker_image(
        dir.as_fd(),
        uid,
        Sha256::digest(&bytes).into(),
    ))?;

    for case in [
        FailedExecPolicy::Cancel,
        FailedExecPolicy::Revoke,
        FailedExecPolicy::LoseCustody,
        FailedExecPolicy::RevokeAndLoseCustody,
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
            AtomicFixture::spawn_with(&group, admitted.fence, false, Some(bad_image.descriptor()))?;
        collect_failed_exec(admitted, fixture, case, &mut peer, None)
            .map_err(|error| format!("failed exec case {case:?}: {error}"))?;
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert!(
            stdfs::read_to_string(group.0.join("cgroup.procs"))?
                .trim()
                .is_empty()
        );
        if case.loses_custody() {
            // Actual direct-child reap and physical emptiness never restore
            // a lost custodian or reactivate the disabled session.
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
        } else {
            assert!(peer.is_some());
            assert!(!fence.is_blocked());
            assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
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
            let mut next = ok(session.admit_custodied_fixture(
                &fresh,
                REQUEST,
                &fresh_cancel,
                &mut next_fence,
            ))?;
            ok(next.checkpoint())?;
            let fixture = AtomicFixture::spawn_with(
                &next_group,
                next.fence,
                false,
                Some(good_image.descriptor()),
            )?;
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
            assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
            stdfs::remove_dir(&next_group.0)?;
        }
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

// Consume the admitted fixture in a separate scope, so its borrows of
// the grant, session and original fence end before fresh authorization.
fn collect_failed_exec(
    admitted: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
    case: FailedExecPolicy,
    peer: &mut Option<UnixStream>,
    residual: Option<(&Group, &mut Option<HeldChild>)>,
) -> TestResult {
    let CustodiedFixturePermit {
        permit,
        fence: bound,
    } = admitted;
    let (owner, observer) = fixture.adopt()?;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;

    // Observe the exact execveat failure without consuming the wait.
    // The production collector, not the observer, must reap the child.
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )? {
            assert_eq!(status.exit_status(), Some(88));
            break;
        }
        if Instant::now() >= deadline {
            return Err("sealed invalid image child did not exit".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut markers = Vec::new();
    Read::by_ref(&mut fixture.ready)
        .take(2)
        .read_to_end(&mut markers)?;
    assert_eq!(markers.as_slice(), b"S");
    // A separate test-owned member joins only after the original failed
    // child is waitable. Its ownership never transfers to the collector.
    let scope_unconfirmed = residual.is_some();
    if let Some((group, slot)) = residual {
        assert!(!case.loses_custody());
        *slot = Some(HeldChild::join(group)?);
        assert_eq!(ok(bound.observe())?.occupancy, Occupancy::Populated);
    }
    // The failed image has already exited, but no wait was consumed.
    // Observe policy before classifying or publishing the worker result.
    match case {
        FailedExecPolicy::Unchanged => {}
        FailedExecPolicy::Cancel => permit.cancellation.cancel(),
        FailedExecPolicy::Revoke => ok(permit.session.revoke())?,
        FailedExecPolicy::LoseCustody => drop(peer.take()),
        FailedExecPolicy::RevokeAndLoseCustody => {
            ok(permit.session.revoke())?;
            drop(peer.take());
        }
    }
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    verify_reaped(&observer);
    let expected = if scope_unconfirmed {
        InvocationError::ChildScopeUnconfirmed
    } else {
        case.error()
    };
    assert_eq!(result, Err(expected));
    Ok(())
}
