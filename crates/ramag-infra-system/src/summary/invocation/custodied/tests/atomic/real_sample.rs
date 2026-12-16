//! Explicit opt-in fixture executing the fixed, locally built sample probe.
use super::*;
use crate::summary::worker_image::{
    MAX_WORKER_IMAGE_BYTES, WorkerImageError, prepare_worker_image,
};
use rustix::fs::{FileType, fstat};
use rustix::io::{FdFlags, fcntl_getfd};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    os::unix::fs::PermissionsExt,
    path::Path,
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
        || name(package).as_deref() != Some("ramag-infra-system")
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
        "/target/debug/deps/ramag_infra_system-0123456789abcdef",
        "/target/debug/build/ramag-infra-system/0123456789abcdef/out/ramag_infra_system-0123456789abcdef",
    ] {
        assert_eq!(sample_profile(Path::new(path))?, Path::new("/target/debug"));
    }
    for path in [
        "/target/debug/build/other/0123456789abcdef/out/test",
        "/target/debug/build/ramag-infra-system/invalid/out/test",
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
            "ramag-sealed-probe-{}-{}",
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

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_summary_obeys_authorization_and_publication() -> TestResult {
    let installation = Installation::new()?;
    let dir = fs::open(
        &installation.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let source = installation.0.join("ramag-system-summary-worker");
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
        let (result, observer) = finish(permit, fixture, case, &mut peer)?;
        verify_reaped(&observer);
        if let Some(error) = case.collection_rejection() {
            assert_eq!(result, Err(error));
        } else {
            let bytes = ok(result)?;
            assert!(bytes.len() <= crate::summary::invocation::MAX_RESULT_BYTES);
            let actual: serde_json::Value = serde_json::from_slice(&bytes)?;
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
