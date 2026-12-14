//! Fixed, test-only clone3 handoff. No production spawn or arbitrary command.
//! After clone the child executes only fixed raw, async-signal-safe calls
//! and _exit, without entering the Rust allocator or test runtime.
use super::*;
use rustix::io::fcntl_dupfd_cloexec;
use std::{
    fs::File,
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
};

#[repr(C)]
#[derive(Default)]
struct CloneArgs {
    flags: u64,
    pidfd: u64,
    child_tid: u64,
    parent_tid: u64,
    exit_signal: u64,
    stack: u64,
    stack_size: u64,
    tls: u64,
    set_tid: u64,
    set_tid_size: u64,
    cgroup: u64,
}

// Linux UAPI CLONE_INTO_CGROUP from linux/sched.h.
const CLONE_INTO_CGROUP: u64 = 0x2_0000_0000;

fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [-1; 2];
    // SAFETY: pipe2 writes two valid descriptors on success.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful pipe2 transferred both ends exactly once.
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

fn close_ranges(mut keep: [RawFd; 4]) -> TestResult<[(u32, u32); 5]> {
    keep.sort_unstable();
    if keep[0] < 3 || keep.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("fixture pipe descriptors not distinct above stdio".into());
    }
    let mut ranges = [(1, 0); 5];
    let mut start = 0;
    for (index, fd) in keep.into_iter().enumerate() {
        let fd = u32::try_from(fd)?;
        if start < fd {
            ranges[index] = (start, fd - 1);
        }
        start = fd + 1;
    }
    ranges[4] = (start, u32::MAX);
    Ok(ranges)
}

fn child_body(
    ranges: [(u32, u32); 5],
    gate: RawFd,
    ready: RawFd,
    output: RawFd,
    scope: RawFd,
) -> ! {
    // SAFETY: fork-like clone3 returns into this fixed code in the child.
    // All ranges and raw handles were prepared in the parent; only raw
    // syscalls and fixed-size stack data are used before _exit.
    unsafe {
        for (start, end) in ranges {
            if start <= end && libc::syscall(libc::SYS_close_range, start, end, 0u32) != 0 {
                libc::_exit(81);
            }
        }
        if libc::fcntl(scope, libc::F_GETFD) != -1
            || libc::write(ready, b"R".as_ptr().cast(), 1) != 1
        {
            libc::_exit(82);
        }
        let mut item = libc::pollfd {
            fd: gate,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut marker = 0u8;
        if libc::poll(&mut item, 1, 3000) != 1
            || libc::read(gate, (&mut marker as *mut u8).cast(), 1) != 1
            || marker != b'G'
        {
            libc::_exit(83);
        }
        libc::close(gate);
        // Separate proof of crossing the start gate. The parent verifies
        // this marker independently of the capability result.
        if libc::write(ready, b"S".as_ptr().cast(), 1) != 1 {
            libc::_exit(85);
        }
        libc::close(ready);
        if libc::write(output, DATA.as_ptr().cast(), DATA.len()) != DATA.len() as isize {
            libc::_exit(84);
        }
        libc::_exit(0);
    }
}

// Only created from a successful clone3 syscall; never use an output slot
// from a failed call. The temporary guard owns cleanup until adoption.
struct AtomicFixture {
    pid: u32,
    original: Option<OwnedFd>,
    stdout: Option<File>,
    stderr: Option<File>,
    gate: Option<File>,
    ready: File,
}

impl Drop for AtomicFixture {
    fn drop(&mut self) {
        if let Some(fd) = self.original.as_ref() {
            let _ = rustix::process::pidfd_send_signal(fd, rustix::process::Signal::KILL);
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                match waitid(
                    WaitId::PidFd(fd.as_fd()),
                    WaitIdOptions::EXITED | WaitIdOptions::NOHANG,
                ) {
                    Ok(Some(_)) | Err(Errno::CHILD) => break,
                    Ok(None) | Err(Errno::INTR) => std::thread::sleep(Duration::from_millis(2)),
                    Err(_) => break,
                }
            }
        }
    }
}

impl AtomicFixture {
    fn spawn(group: &Group, fence: &CustodyFence) -> TestResult<Self> {
        let scope = fs::open(
            &group.0,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        let identity = ok(identify_new_scope(&scope, [3; 16], NonZeroU64::MIN))?;
        assert_eq!(identity, fence.identity());
        let (gate_read, gate_write) = pipe()?;
        let (ready_read, ready_write) = pipe()?;
        let (stdout_read, stdout_write) = pipe()?;
        let (stderr_read, stderr_write) = pipe()?;
        let gate = gate_read.as_raw_fd();
        let ready = ready_write.as_raw_fd();
        let output = stdout_write.as_raw_fd();
        let scope_fd = scope.as_raw_fd();
        let ranges = close_ranges([gate, ready, output, stderr_write.as_raw_fd()])?;
        let mut raw_pidfd = -1i32;
        let args = CloneArgs {
            flags: CLONE_INTO_CGROUP | libc::CLONE_PIDFD as u64,
            pidfd: (&mut raw_pidfd as *mut i32) as usize as u64,
            exit_signal: libc::SIGCHLD as u64,
            cgroup: u64::try_from(scope_fd)?,
            ..CloneArgs::default()
        };
        // SAFETY: Linux clone_args UAPI layout, stack/TLS left at zero and
        // no CLONE_VM or CLONE_FILES. The child never returns to Rust.
        let child = unsafe { libc::syscall(libc::SYS_clone3, &args, size_of::<CloneArgs>()) };
        if child == 0 {
            child_body(ranges, gate, ready, output, scope_fd);
        }
        if child < 0 {
            // The kernel may have written raw_pidfd even though creation
            // failed. Do not adopt, close, or otherwise use that slot.
            return Err(io::Error::last_os_error().into());
        }
        drop(gate_read);
        drop(ready_write);
        drop(stdout_write);
        drop(stderr_write);
        if raw_pidfd < 0 {
            // Unexpected ABI failure: close the gate and only wait for
            // this directly created fixture; never signal a numeric PID.
            drop(gate_write);
            let deadline = Instant::now() + Duration::from_secs(4);
            while Instant::now() < deadline {
                // SAFETY: this is the direct child returned by clone3.
                let result = unsafe {
                    libc::waitpid(child as libc::pid_t, std::ptr::null_mut(), libc::WNOHANG)
                };
                if result != 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            return Err("successful clone3 did not return pidfd".into());
        }
        // SAFETY: successful clone3 transferred the original pidfd.
        let original = unsafe { OwnedFd::from_raw_fd(raw_pidfd) };
        let mut fixture = Self {
            pid: u32::try_from(child)?,
            original: Some(original),
            stdout: Some(File::from(stdout_read)),
            stderr: Some(File::from(stderr_read)),
            gate: Some(File::from(gate_write)),
            ready: File::from(ready_read),
        };
        let mut poll = [rustix::event::PollFd::new(
            &fixture.ready,
            rustix::event::PollFlags::IN,
        )];
        let timeout = rustix::event::Timespec {
            tv_sec: 3,
            tv_nsec: 0,
        };
        if rustix::event::poll(&mut poll, Some(&timeout))? != 1 {
            return Err("fixed child readiness timeout".into());
        }
        let mut marker = [0u8; 1];
        use std::io::Read;
        fixture.ready.read_exact(&mut marker)?;
        if marker != *b"R" {
            return Err("fixed child readiness invalid".into());
        }
        Ok(fixture)
    }

    fn adopt(&mut self) -> TestResult<(Owner, OwnedFd)> {
        let original = self.original.as_ref().ok_or("original pidfd unavailable")?;
        let observer = fcntl_dupfd_cloexec(original, 3)?;
        let stdout = self.stdout.take().ok_or("stdout unavailable")?;
        let stderr = self.stderr.take().ok_or("stderr unavailable")?;
        let original = self.original.take().ok_or("original pidfd unavailable")?;
        match Owner::from_atomic_fixture(self.pid, original, stdout, stderr) {
            Ok(owner) => Ok((owner, observer)),
            Err((error, original)) => {
                self.original = Some(original);
                Err(error.into())
            }
        }
    }
}

#[derive(Clone, Copy)]
enum StartCase {
    Success,
    Cancel,
    Revoke,
    ExpireGrant,
    ExpireDeadline,
    Busy,
    LoseCustody,
    RevokeAfterRelease,
    CancelAfterRelease,
    ExpireGrantAfterRelease,
    ExpireDeadlineAfterRelease,
    LoseCustodyAfterRelease,
    RevokeAndLoseCustodyAfterRelease,
}

impl StartCase {
    fn rejection(self) -> Option<InvocationError> {
        match self {
            Self::Success
            | Self::RevokeAfterRelease
            | Self::CancelAfterRelease
            | Self::ExpireGrantAfterRelease
            | Self::ExpireDeadlineAfterRelease
            | Self::LoseCustodyAfterRelease
            | Self::RevokeAndLoseCustodyAfterRelease => None,
            Self::Cancel => Some(InvocationError::CancelledInFlight),
            Self::Revoke => Some(InvocationError::Denied),
            Self::ExpireGrant => Some(InvocationError::GrantExpired),
            Self::ExpireDeadline => Some(InvocationError::DeadlineInFlight),
            Self::Busy => Some(InvocationError::Busy),
            Self::LoseCustody => Some(InvocationError::CustodyUnavailable),
        }
    }

    fn collection_rejection(self) -> Option<InvocationError> {
        match self {
            Self::RevokeAfterRelease => Some(InvocationError::Denied),
            Self::CancelAfterRelease => Some(InvocationError::CancelledInFlight),
            Self::ExpireGrantAfterRelease => Some(InvocationError::GrantExpired),
            Self::ExpireDeadlineAfterRelease => Some(InvocationError::DeadlineInFlight),
            Self::LoseCustodyAfterRelease | Self::RevokeAndLoseCustodyAfterRelease => {
                Some(InvocationError::CustodyUnavailable)
            }
            _ => self.rejection(),
        }
    }
}

fn finish(
    permit: CustodiedFixturePermit<'_>,
    mut fixture: AtomicFixture,
    case: StartCase,
    peer: &mut Option<UnixStream>,
) -> TestResult<(Result<Vec<u8>, InvocationError>, OwnedFd)> {
    let CustodiedFixturePermit { mut permit, fence } = permit;
    let (owner, observer) = fixture.adopt()?;
    // Ensure the fixed child is still gated, and verify membership before
    // changing policy. The release method must not reuse this observation.
    ok(permit.bind_live_child(&owner, fence))?;
    ok(permit.observe_bound_child(&owner, fence))?;
    match case {
        StartCase::Success
        | StartCase::Busy
        | StartCase::RevokeAfterRelease
        | StartCase::CancelAfterRelease
        | StartCase::ExpireGrantAfterRelease
        | StartCase::ExpireDeadlineAfterRelease
        | StartCase::LoseCustodyAfterRelease
        | StartCase::RevokeAndLoseCustodyAfterRelease => {}
        StartCase::Cancel => permit.cancellation.cancel(),
        StartCase::Revoke => ok(permit.session.revoke())?,
        StartCase::ExpireGrant => {
            let mut lease = ok(lock_available(&permit.session.lease))?;
            lease.as_mut().ok_or("fixture lease missing")?.expires = Instant::now();
        }
        StartCase::ExpireDeadline => permit.deadline = Instant::now(),
        StartCase::LoseCustody => drop(peer.take()),
    }
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    let rejection = if matches!(case, StartCase::Busy) {
        let held = ok(lock_available(&permit.session.lease))?;
        let result = permit.release_fixture_gate(&owner, fence, gate).err();
        drop(held);
        result
    } else {
        permit.release_fixture_gate(&owner, fence, gate).err()
    };
    // Retain the original owner for every rejection, including failed
    // policy checks. Only an actual wait may complete the cleanup.
    if rejection.is_none() {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match waitid(
                WaitId::PidFd(observer.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
            )? {
                Some(status) => {
                    assert_eq!(status.exit_status(), Some(0));
                    break;
                }
                None if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(2)),
                None => return Err("atomic fixed child did not exit".into()),
            }
        }
    }
    // The successful non-consuming wait above proves that the fixed child
    // produced its output before the policy change. Do not use the gate's
    // earlier authorization as permission to publish that output.
    if rejection.is_none() {
        match case {
            StartCase::RevokeAfterRelease => ok(permit.session.revoke())?,
            StartCase::CancelAfterRelease => permit.cancellation.cancel(),
            StartCase::ExpireGrantAfterRelease => {
                let mut lease = ok(lock_available(&permit.session.lease))?;
                lease.as_mut().ok_or("fixture lease missing")?.expires = Instant::now();
            }
            StartCase::ExpireDeadlineAfterRelease => permit.deadline = Instant::now(),
            StartCase::LoseCustodyAfterRelease => drop(peer.take()),
            StartCase::RevokeAndLoseCustodyAfterRelease => {
                ok(permit.session.revoke())?;
                drop(peer.take());
            }
            _ => {}
        }
    }
    let result = permit.run_owned_child_with(owner, Some(fence), rejection);
    verify_reaped(&observer);
    assert_eq!(rejection, case.rejection());
    // Independent fixed marker: gate rejection prevents payload execution;
    // a later collection rejection cannot erase the start marker.
    use std::io::Read;
    let flags = rustix::fs::fcntl_getfl(&fixture.ready)?;
    rustix::fs::fcntl_setfl(&fixture.ready, flags | OFlags::NONBLOCK)?;
    let mut markers = Vec::new();
    Read::by_ref(&mut fixture.ready)
        .take(2)
        .read_to_end(&mut markers)?;
    assert_eq!(
        markers,
        if rejection.is_none() {
            b"S".as_slice()
        } else {
            b"".as_slice()
        }
    );
    assert_eq!(result.as_ref().err().copied(), case.collection_rejection());
    Ok((result, observer))
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn atomic_creation_original_pidfd_enters_rust_collector() -> TestResult {
    for case in [StartCase::Success, StartCase::Cancel] {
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
        verify_reaped(&observer);
        if let Some(error) = case.rejection() {
            assert_eq!(result, Err(error));
        } else {
            let actual: serde_json::Value = serde_json::from_slice(&ok(result)?)?;
            assert_eq!(actual, serde_json::from_slice::<serde_json::Value>(DATA)?);
        }
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn failed_atomic_handoff_returns_the_original_owned_pidfd() -> TestResult {
    let group = Group::new()?;
    let (mut fence, _peer) = group.fence()?;
    let mut fixture = AtomicFixture::spawn(&group, &fence)?;
    let original = fixture
        .original
        .as_ref()
        .ok_or("original pidfd unavailable")?;
    let observer = fcntl_dupfd_cloexec(original, 3)?;
    let original_number = original.as_raw_fd();
    let stdout = fixture.stdout.take().ok_or("stdout unavailable")?;
    let stderr = fixture.stderr.take().ok_or("stderr unavailable")?;
    let original = fixture
        .original
        .take()
        .ok_or("original pidfd unavailable")?;
    // Deliberately mismatch the expected identity, not the kernel handle.
    // The rejected transfer must return that same descriptor to its owner.
    match Owner::from_atomic_fixture(0, original, stdout, stderr) {
        Ok(_) => return Err("invalid expected identity was accepted".into()),
        Err((_error, original)) => {
            let returned_number = original.as_raw_fd();
            fixture.original = Some(original);
            assert_eq!(returned_number, original_number);
        }
    }
    assert!(
        waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )?
        .is_none()
    );
    drop(fixture);
    verify_reaped(&observer);
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn atomic_gate_rechecks_policy_and_custody_before_payload() -> TestResult {
    for case in [
        StartCase::Revoke,
        StartCase::ExpireGrant,
        StartCase::ExpireDeadline,
        StartCase::Busy,
        StartCase::LoseCustody,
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
        verify_reaped(&observer);
        assert_eq!(result.err(), case.rejection());
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        if matches!(case, StartCase::LoseCustody) {
            assert!(fence.is_blocked());
            assert_eq!(
                session.invoke(&grant, REQUEST, &cancellation),
                Err(InvocationError::StateUnavailable)
            );
        }
        if !fence.is_blocked() {
            assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        } else {
            assert!(
                stdfs::read_to_string(group.0.join("cgroup.procs"))?
                    .trim()
                    .is_empty()
            );
        }
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn atomic_gate_post_release_policy_blocks_publication() -> TestResult {
    for case in [
        StartCase::RevokeAfterRelease,
        StartCase::CancelAfterRelease,
        StartCase::ExpireGrantAfterRelease,
        StartCase::ExpireDeadlineAfterRelease,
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
        assert_eq!(result.err(), case.collection_rejection());
        verify_reaped(&observer);
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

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
