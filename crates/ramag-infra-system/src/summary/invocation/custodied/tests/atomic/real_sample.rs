//! Explicit opt-in fixture executing the fixed, locally built sample probe.
use super::*;
use rustix::fs::{FileType, fstat};
use rustix::io::{FdFlags, fcntl_getfd};

use std::path::Path;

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

fn pinned_probe() -> TestResult<OwnedFd> {
    let current = std::env::current_exe()?;
    let path = sample_profile(&current)?.join("examples/system_summary_process_probe");
    let fd = fs::open(
        path,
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
    for case in [
        StartCase::Success,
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
        let fixture = AtomicFixture::spawn_with(&group, permit.fence, false, Some(&executable))?;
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
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}
