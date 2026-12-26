//! Observe extra file-descriptor closure in the actual sealed image.
use super::*;
use rustix::io::{fcntl_dupfd_cloexec, fcntl_setfd};
use std::process::{Command, Stdio};

#[test]
#[ignore = "requires non-root delegated cgroup v2, clone3, executable memfd seals and built probe"]
fn atomic_sealed_sample_closes_inherited_descriptors() -> TestResult {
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

    // Fixed anonymous pipe handles, deliberately not CLOEXEC. High,
    // distinct descriptors exercise the actual close_range sweep, not
    // merely the automatic CLOEXEC removal on exec.
    let (read, write) = pipe()?;
    let sentinels = [
        fcntl_dupfd_cloexec(read.as_fd(), 64)?,
        fcntl_dupfd_cloexec(write.as_fd(), 128)?,
    ];
    assert!(sentinels[0].as_raw_fd() >= 64);
    assert!(sentinels[1].as_raw_fd() >= 128);
    assert_ne!(sentinels[0].as_raw_fd(), sentinels[1].as_raw_fd());
    for fd in &sentinels {
        // The Linux rustix API exposes the CLOEXEC duplicate operation.
        // Clear the flag only on our two dedicated test-owned sentinels.
        fcntl_setfd(fd, FdFlags::empty())?;
        assert!(!fcntl_getfd(fd)?.contains(FdFlags::CLOEXEC));
    }

    // Negative control: a direct fixed probe with inherited sentinels
    // must fail the same in-image audit, with no summary on stdout.
    // The trusted test-built probe is the only executable selected.
    let control = Command::new(probe_path()?)
        .arg("--fixed-sample-fd-audit")
        .env_clear()
        .stdin(Stdio::null())
        .output()?;
    assert!(!control.status.success());
    assert!(control.stdout.is_empty());
    assert!(
        std::str::from_utf8(&control.stderr)?
            .contains("fixed worker inherited unexpected descriptor")
    );

    // Now use the retained sealed image and the actual raw clone gate.
    // The sentinel handles remain open in the parent through exec.
    let group = Group::new()?;
    let (mut fence, peer) = group.fence()?;
    let mut peer = Some(peer);
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(permit.checkpoint())?;
    let fixture = AtomicFixture::spawn_audited_sample(&group, permit.fence, image.descriptor())?;
    let (result, observer) = finish(permit, fixture, StartCase::Success, &mut peer)?;
    verify_reaped(&observer);
    assert_summary(&ok(result)?)?;
    for fd in &sentinels {
        assert!(!fcntl_getfd(fd)?.contains(FdFlags::CLOEXEC));
    }
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}
