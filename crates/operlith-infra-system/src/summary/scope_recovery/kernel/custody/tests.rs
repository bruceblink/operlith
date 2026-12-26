use super::*;
use crate::summary::scope_recovery::{
    ScopeJournal,
    store::{
        JournalStore,
        checkpoint::{CheckpointStore, seal_confirmed, verify},
    },
};
use rustix::{
    fs::{self, Mode, OFlags},
    io::fcntl_dupfd_cloexec,
    process::{Pid, PidfdFlags, pidfd_open, set_child_subreaper},
};
use std::{
    fs as stdfs,
    io::{Read, Write},
    os::unix::{fs::DirBuilderExt, process::ExitStatusExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const KEY: [u8; 32] = [0x72; 32];
static NEXT: AtomicU64 = AtomicU64::new(0);

fn ok<T, E: std::fmt::Debug>(result: Result<T, E>) -> TestResult<T> {
    result.map_err(|e| format!("fixture: {e:?}").into())
}
fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap_or(NonZeroU64::MIN)
}
fn pidfd(child: &Child) -> TestResult<OwnedFd> {
    let pid = Pid::from_raw(i32::try_from(child.id())?).ok_or("invalid fixture child")?;
    ok(pidfd_open(pid, PidfdFlags::empty()))
}

struct ChildOwner(Option<Child>);
impl Drop for ChildOwner {
    fn drop(&mut self) {
        if let Some(child) = self.0.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
fn wait_child(child: &mut Child) -> TestResult<std::process::ExitStatus> {
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err("fixture child wait deadline".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn silent_lifeline_rejects_data_shutdown_and_non_pidfd() -> TestResult {
    let mut child = ChildOwner(Some(
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "import time;time.sleep(10)"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    ));
    let child = child.0.as_mut().ok_or("missing child")?;
    let (socket, mut peer) = UnixStream::pair()?;
    let live = Lifeline {
        pidfd: pidfd(child)?,
        socket,
    };
    ok(live.check())?;
    peer.write_all(b"unexpected")?;
    assert_eq!(live.check(), Err(CustodyError::LifelineUnavailable));
    let (socket, peer) = UnixStream::pair()?;
    let live = Lifeline {
        pidfd: pidfd(child)?,
        socket,
    };
    peer.shutdown(std::net::Shutdown::Write)?;
    assert_eq!(live.check(), Err(CustodyError::LifelineUnavailable));
    let (socket, _peer) = UnixStream::pair()?;
    let invalid = ok(fs::open(
        "/proc",
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    ))?;
    let fake = Lifeline {
        pidfd: invalid,
        socket,
    };
    assert_eq!(fake.check(), Err(CustodyError::InvalidHandle));
    Ok(())
}

#[test]
fn exited_custodian_is_rejected_even_with_open_lifeline() -> TestResult {
    let mut child = ChildOwner(Some(
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "import time;time.sleep(10)"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    ));
    let owned = child.0.as_mut().ok_or("missing child")?;
    let (socket, _peer) = UnixStream::pair()?;
    let live = Lifeline {
        pidfd: pidfd(owned)?,
        socket,
    };
    ok(live.check())?;
    owned.kill()?;
    wait_child(owned)?;
    child.0 = None;
    assert_eq!(live.check(), Err(CustodyError::CustodianExited));
    Ok(())
}

#[test]
fn missing_original_scope_is_not_recreated() {
    assert!(matches!(
        CustodyFence::bind(None, None, None),
        Err(CustodyError::MissingHandle)
    ));
}

struct Fixture {
    group: PathBuf,
    root: PathBuf,
}
impl Fixture {
    fn new() -> TestResult<Self> {
        if rustix::process::geteuid().is_root()
            || stdfs::read_to_string("/proc/self/cgroup")?.trim() != "0::/"
        {
            return Err("requires non-root isolated delegated cgroup namespace".into());
        }
        let name = format!(
            "operlith-custody-loss-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let root = std::env::temp_dir().join(&name);
        stdfs::DirBuilder::new().mode(0o700).create(&root)?;
        let group = Path::new("/sys/fs/cgroup").join(&name);
        if let Err(error) = stdfs::DirBuilder::new().mode(0o700).create(&group) {
            let _ = stdfs::remove_dir(&root);
            return Err(error.into());
        }
        let fixture = Self { group, root };
        for sub in ["journal", "anchor"] {
            stdfs::DirBuilder::new()
                .mode(0o700)
                .create(fixture.root.join(sub))?;
        }
        Ok(fixture)
    }
    fn group_fd(&self) -> TestResult<OwnedFd> {
        ok(fs::open(
            &self.group,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ))
    }
    fn journal(&self) -> PathBuf {
        self.root.join("journal")
    }
    fn anchor(&self) -> PathBuf {
        self.root.join("anchor")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir(&self.group);
        let _ = stdfs::remove_dir_all(&self.root);
    }
}

// Only a dedicated isolated fixture runner is a subreaper. It owns all
// processes it waits for. No numeric PID or pathname is recovered from
// journal bytes, and no unknown worker is signalled after the crash.
struct AdoptedCleanup;
impl Drop for AdoptedCleanup {
    fn drop(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            match waitid(WaitId::All, WaitIdOptions::EXITED | WaitIdOptions::NOHANG) {
                Ok(Some(_)) => continue,
                Err(Errno::CHILD) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                _ => break,
            }
        }
    }
}
fn reap_adopted() -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        match waitid(WaitId::All, WaitIdOptions::EXITED | WaitIdOptions::NOHANG) {
            Ok(Some(status)) => {
                assert_eq!(status.exit_status(), Some(0));
                assert!(matches!(
                    waitid(WaitId::All, WaitIdOptions::EXITED | WaitIdOptions::NOHANG),
                    Err(Errno::CHILD)
                ));
                return Ok(());
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            result => return Err(format!("unexpected adopted fixture status: {result:?}").into()),
        }
    }
}

// The custodian alone opens the worker pidfd. The fixed worker closes
// inherited lifeline/stdout/stderr descriptors and has a finite lifetime.
// The runner receives only a readiness marker, never a numeric worker PID.
const CUSTODIAN: &str = r#"
import os, sys, time
group = os.open(sys.argv[1], os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
r, w = os.pipe2(os.O_CLOEXEC)
pid = os.fork()
if pid == 0:
    os.close(r)
    os.close(0); os.close(1); os.close(2)
    fd = os.open("cgroup.procs", os.O_WRONLY | os.O_NOFOLLOW, dir_fd=group)
    os.write(fd, b"0\n"); os.close(fd); os.close(group)
    os.write(w, b"R"); os.close(w)
    time.sleep(3)
    os._exit(0)
os.close(w)
worker_fd = os.pidfd_open(pid)
if os.read(r, 1) != b"R":
    os._exit(71)
os.close(r)
os.write(1, b"R")
time.sleep(15)
os._exit(72)
"#;

fn run_loss(phase: &str) -> TestResult {
    let fixture = Fixture::new()?;
    let _cleanup = AdoptedCleanup;
    let group = fixture.group_fd()?;
    let identity = ok(super::super::identify_new_scope(&group, [7; 16], nz(1)))?;
    let observer = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
    let (socket, peer) = UnixStream::pair()?;
    let mut custodian = ChildOwner(Some(
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", CUSTODIAN])
            .arg(&fixture.group)
            .env_clear()
            .stdin(Stdio::from(OwnedFd::from(peer)))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?,
    ));
    let child = custodian.0.as_mut().ok_or("missing custodian")?;
    let original = pidfd(child)?;
    let mut stdout = child.stdout.take().ok_or("missing readiness pipe")?;
    let mut pollfd = [PollFd::new(&stdout, PollFlags::IN | PollFlags::HUP)];
    let timeout = Timespec {
        tv_sec: 3,
        tv_nsec: 0,
    };
    assert_ne!(ok(poll(&mut pollfd, Some(&timeout)))?, 0);
    let mut ready = [0; 1];
    stdout.read_exact(&mut ready)?;
    assert_eq!(ready, *b"R");
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    let scope = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
    let fence = ok(CustodyFence::bind(
        Some(scope),
        Some(original),
        Some(socket),
    ))?;
    let journal = ok(JournalStore::initialize(
        &fixture.journal(),
        identity,
        nz(1),
    ))?;
    let anchor = ok(CheckpointStore::initialize(
        &fixture.anchor(),
        &fixture.journal(),
        &KEY,
        identity,
        journal.checkpoint_bytes(),
    ))?;
    let mut pair = ok(CoordinatedJournal::attach(journal, anchor))?;
    ok(pair.commit_confirmed(identity, nz(1), nz(1), ScopeEvent::Started))?;
    let floor = ok(verify(&KEY, identity, pair.last_confirmed().envelope()))?;
    let mut guarded = ok(GuardedRecovery::attach(pair, fence))?;
    match phase {
        "after" => {
            // Actual custodian death after coordinated write, before acknowledgement.
            let mut killed = false;
            let result = guarded.claim_with(identity, nz(1), nz(2), || {
                killed = child.kill().is_ok()
                    && wait_child(child).is_ok_and(|status| status.signal() == Some(libc::SIGKILL));
            });
            assert!(killed);
            assert_eq!(
                result,
                Err(RecoveryFenceError::Custody(CustodyError::CustodianExited))
            );
        }
        "before" => {
            child.kill()?;
            assert_eq!(wait_child(child)?.signal(), Some(libc::SIGKILL));
            assert_eq!(
                guarded.claim(identity, nz(1), nz(2)),
                Err(RecoveryFenceError::Custody(CustodyError::CustodianExited))
            );
        }
        "confirmed" => {
            // A live fence acknowledges exactly one recorded claim.
            assert_eq!(ok(guarded.claim(identity, nz(1), nz(2)))?, nz(2));
            assert_eq!(
                guarded.claim(identity, nz(2), nz(3)),
                Err(RecoveryFenceError::AlreadyClaimed)
            );
            child.kill()?;
            assert_eq!(wait_child(child)?.signal(), Some(libc::SIGKILL));
            assert_eq!(
                guarded.observe(),
                Err(RecoveryFenceError::Custody(CustodyError::CustodianExited))
            );
        }
        _ => return Err("unknown fixture phase".into()),
    }
    custodian.0 = None;
    assert_eq!(
        guarded.claim(identity, nz(1), nz(2)),
        Err(RecoveryFenceError::Unavailable)
    );
    assert_eq!(guarded.observe(), Err(RecoveryFenceError::Unavailable));
    // Worker still alive; its original pidfd was held only by the dead
    // custodian. The independent test runner owns no worker pidfd.
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    drop(guarded);
    let anchor = ok(CheckpointStore::reopen(
        &fixture.anchor(),
        &fixture.journal(),
        &KEY,
        identity,
        floor.envelope(),
    ))?;
    let expected = if phase != "before" {
        let mut model = ok(ScopeJournal::decode(floor.history(), identity))?;
        ok(model.append(identity, nz(1), nz(2), ScopeEvent::RecoveryClaimed))?;
        ok(seal_confirmed(&KEY, identity, &ok(model.encode())?))?
    } else {
        floor
    };
    assert_eq!(anchor.confirmed().envelope(), expected.envelope());
    let journal = ok(JournalStore::reopen_authenticated(
        &fixture.journal(),
        identity,
        anchor.confirmed(),
    ))?;
    let pair = ok(CoordinatedJournal::attach(journal, anchor))?;
    // Consistent history alone cannot supply the original lost handles.
    let scope = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
    let (unrelated_socket, _unrelated_peer) = UnixStream::pair()?;
    assert!(matches!(
        CustodyFence::bind(Some(scope), None, Some(unrelated_socket)),
        Err(CustodyError::MissingHandle)
    ));
    drop(pair);
    // Test-only cleanup via adopted direct-child ownership. This is NOT
    // authority granted by the failed gate or an arbitrary PID recovery.
    reap_adopted()?;
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&fixture.group)?;
    assert!(observer.observe().is_err());
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup and pidfd support"]
fn actual_custodian_loss_blocks_recovery_even_if_history_matches() -> TestResult {
    for phase in ["before", "after", "confirmed"] {
        let mut runner = ChildOwner(Some(
            Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "summary::scope_recovery::kernel::custody::tests::loss_runner",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env_clear()
                .env("OPERLITH_CUSTODY_LOSS_PHASE", phase)
                .stdin(Stdio::null())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()?,
        ));
        let child = runner.0.as_mut().ok_or("missing runner")?;
        // Each subcase has a finite worker lifetime and bounded waits.
        assert!(wait_child(child)?.success(), "phase {phase}");
        runner.0 = None;
    }
    Ok(())
}

#[test]
#[ignore = "dedicated subreaper fixture runner only"]
fn loss_runner() -> TestResult {
    ok(set_child_subreaper(Pid::from_raw(1)))?;
    match std::env::var("OPERLITH_CUSTODY_LOSS_PHASE")?.as_str() {
        phase @ ("before" | "after" | "confirmed") => run_loss(phase),
        _ => Err("unknown fixture phase".into()),
    }
}

mod pending_reap;
