//! Fixed real descendant lifecycle. A separate test process is a subreaper
//! only for its own fixture; the collector never gains descendant ownership.
use super::*;
use rustix::process::{WaitOptions, set_child_subreaper, waitpid};

const RUNNER: &str = "summary::invocation::custodied::tests::descendant::descendant_runner";
const SCRIPT: &str = r#"
import os, sys, time
group, root, mode = sys.argv[1:]
def wait_marker(name):
    deadline = time.monotonic() + 5
    while not os.path.exists(os.path.join(root, name)):
        if time.monotonic() >= deadline:
            os._exit(91)
        time.sleep(0.005)
fd = os.open(group, os.O_WRONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
os.write(fd, b'0\n')
os.close(fd)
wait_marker('go')
pid = os.fork()
if pid == 0:
    if mode not in ('stdout', 'both', 'kill'):
        os.close(1)
    if mode not in ('stderr', 'both', 'kill'):
        os.close(2)
    with open(os.path.join(root, 'ready.tmp'), 'x') as f:
        f.write(str(os.getpid()))
    os.rename(os.path.join(root, 'ready.tmp'), os.path.join(root, 'ready'))
    wait_marker('release')
    os._exit(0)
wait_marker('ready')
if mode == 'kill':
    wait_marker('release')
if mode == 'positive':
    _, status = os.waitpid(pid, 0)
    if status != 0:
        os._exit(92)
os.write(1, b'{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25.0},"memory_bytes":{"availability":"Available","value":{"used":1,"total":2}}}')
os._exit(0)
"#;

struct Control(PathBuf);
impl Control {
    fn new() -> TestResult<Self> {
        let path = std::env::temp_dir().join(format!(
            "operlith-descendant-control-{}",
            std::process::id()
        ));
        stdfs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }

    fn release(&self, marker: &str) -> io::Result<()> {
        stdfs::write(self.0.join(marker), b"1")
    }

    fn ready(&self) -> TestResult<Pid> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match stdfs::read_to_string(self.0.join("ready")) {
                Ok(pid) => {
                    return Pid::from_raw(pid.parse()?).ok_or_else(|| "invalid ready PID".into());
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(e) => return Err(e.into()),
            }
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        // Error paths also release finite fixture children. This dedicated
        // subreaper owns all its waitable children; no PID lookup or signal.
        let _ = self.release("go");
        let _ = self.release("release");
        let deadline = Instant::now() + Duration::from_secs(7);
        loop {
            match waitid(WaitId::All, WaitIdOptions::EXITED | WaitIdOptions::NOHANG) {
                Ok(Some(_)) => continue,
                Err(Errno::CHILD) => break,
                Ok(None) | Err(Errno::INTR) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(2))
                }
                _ => break,
            }
        }
        let _ = stdfs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and fork/subreaper"]
fn actual_descendant_exit_and_dual_eof_gate_publication() -> TestResult {
    for mode in ["positive", "closed", "stdout", "stderr", "both", "kill"] {
        let mut runner = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                RUNNER,
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env_clear()
            .env("OPERLITH_REAL_DESCENDANT_CASE", mode)
            .stdin(Stdio::null())
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = runner.try_wait()? {
                assert!(status.success(), "descendant mode {mode}: {status}");
                break;
            }
            if Instant::now() >= deadline {
                // Only this originally owned dedicated test runner.
                runner.kill()?;
                runner.wait()?;
                return Err(format!("descendant mode {mode}: runner timeout").into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}

#[test]
#[ignore = "dedicated isolated subreaper; invoked by fixed parent fixture"]
fn descendant_runner() -> TestResult {
    let mode = std::env::var("OPERLITH_REAL_DESCENDANT_CASE")?;
    if !["positive", "closed", "stdout", "stderr", "both", "kill"].contains(&mode.as_str()) {
        return Err("invalid fixed descendant mode".into());
    }
    let group = Group::new()?;
    ok(set_child_subreaper(Pid::from_raw(1)))?;
    let control = Control::new()?;
    // Retain a separate original handle to this fresh test-owned scope.
    // The production fence remains read-only and never receives kill authority.
    let scope_dir = fs::open(
        &group.0,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let (mut fence, _peer) = group.fence()?;
    assert_eq!(
        ok(identify_new_scope(&scope_dir, [3; 16], NonZeroU64::MIN))?,
        fence.identity()
    );
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancellation = Cancellation::default();
    let mut admitted =
        ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
    ok(admitted.checkpoint())?;
    let mut child = group.spawn_joined(
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", SCRIPT])
            .arg(group.0.join("cgroup.procs"))
            .arg(&control.0)
            .arg(&mode),
    )?;
    let observer = membership::observe_child(&mut child)?;
    let direct = child.id();
    let (result, descendant) = collect(admitted, child, &observer, &control, &scope_dir, &mode)?;
    verify_reaped(&observer);
    if mode == "positive" {
        let actual: serde_json::Value = serde_json::from_slice(&ok(result)?)?;
        assert_eq!(actual, serde_json::from_slice::<serde_json::Value>(DATA)?);
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    } else if mode == "kill" {
        assert_eq!(result, Err(InvocationError::WorkerFailed));
        assert_ne!(direct, descendant.as_raw_nonzero().get() as u32);
        wait_adopted(descendant, Some(libc::SIGKILL))?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    } else {
        assert_eq!(result, Err(InvocationError::ChildScopeUnconfirmed));
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
        // The only actual surviving member is the original descendant.
        // The PID marker is evidence only, never a signal or wait target.
        let members = stdfs::read_to_string(group.0.join("cgroup.procs"))?;
        assert_eq!(members.trim(), descendant.as_raw_nonzero().to_string());
        assert!(
            waitid(
                WaitId::All,
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
            )?
            .is_none()
        );
        let retained = ok(session.poll_retained_child_reap())?;
        assert_eq!(
            retained,
            if mode == "closed" {
                RetainedChildReap::NoRetainedOwner
            } else {
                RetainedChildReap::Reaped
            }
        );
        assert_disabled(&mut session, &grant);
        control.release("release")?;
        wait_adopted(descendant, None)?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        assert_disabled(&mut session, &grant);
    }
    assert_eq!(
        ok(session.poll_retained_child_reap())?,
        RetainedChildReap::NoRetainedOwner
    );
    assert!(matches!(
        waitid(WaitId::All, WaitIdOptions::EXITED | WaitIdOptions::NOHANG),
        Err(Errno::CHILD)
    ));
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

fn collect(
    admitted: CustodiedFixturePermit<'_>,
    child: Child,
    observer: &impl AsFd,
    control: &Control,
    scope_dir: &std::os::fd::OwnedFd,
    mode: &str,
) -> TestResult<(Result<Vec<u8>, InvocationError>, Pid)> {
    let CustodiedFixturePermit { mut permit, fence } = admitted;
    let direct = child.id();
    let owner = Owner::new(child);
    ok(permit.bind_live_child(&owner, fence))?;
    ok(permit.observe_bound_child(&owner, fence))?;
    control.release("go")?;
    let descendant = control.ready()?;
    if mode == "positive" {
        control.release("release")?;
    } else if mode == "kill" {
        kill_fixture_scope(scope_dir, fence, direct, descendant)?;
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )? {
            if mode == "kill" {
                assert_eq!(status.terminating_signal(), Some(libc::SIGKILL));
            } else {
                assert_eq!(status.exit_status(), Some(0));
            }
            break;
        }
        if Instant::now() >= deadline {
            return Err("direct fixture did not exit".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    if mode == "kill" {
        // The kernel group is empty only once both actual writers have exited.
        // This observation is not descendant wait evidence; the isolated
        // runner still performs its own adopted-child wait below.
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if ok(fence.observe())?.occupancy == Occupancy::EmptyObserved {
                break;
            }
            if Instant::now() >= deadline {
                return Err("killed scope remained populated".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(
        ok(fence.observe())?.occupancy,
        if mode == "positive" || mode == "kill" {
            Occupancy::EmptyObserved
        } else {
            Occupancy::Populated
        }
    );
    permit.deadline = Instant::now() + Duration::from_millis(150);
    Ok((
        permit.run_owned_child_with(owner, Some(fence), None),
        descendant,
    ))
}

// This helper is test-only and operates on a fresh private group whose
// only members are the fixed direct child and its single fixed descendant.
// No path or PID supplied by a request can select a target.
fn kill_fixture_scope(
    dir: &std::os::fd::OwnedFd,
    fence: &mut CustodyFence,
    direct: u32,
    descendant: Pid,
) -> TestResult {
    assert_eq!(
        ok(identify_new_scope(dir, [3; 16], NonZeroU64::MIN))?,
        fence.identity()
    );
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
    let members = fs::openat(
        dir,
        "cgroup.procs",
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    use std::io::Read;
    let mut contents = String::new();
    stdfs::File::from(members)
        .take(8192)
        .read_to_string(&mut contents)?;
    let mut actual = contents
        .lines()
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()?;
    actual.sort_unstable();
    let mut expected = [direct, descendant.as_raw_nonzero().get() as u32];
    expected.sort_unstable();
    assert_eq!(actual, expected);
    let kill = fs::openat(
        dir,
        "cgroup.kill",
        OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    assert_eq!(rustix::io::write(&kill, b"1")?, 1);
    Ok(())
}

fn wait_adopted(expected: Pid, signal: Option<i32>) -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match waitpid(None, WaitOptions::NOHANG) {
            Ok(Some((pid, status))) => {
                assert_eq!(pid, expected);
                if let Some(signal) = signal {
                    assert_eq!(status.terminating_signal(), Some(signal));
                } else {
                    assert_eq!(status.exit_status(), Some(0));
                }
                return Ok(());
            }
            Ok(None) | Err(Errno::INTR) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(2))
            }
            other => return Err(format!("unexpected adopted exit: {other:?}").into()),
        }
    }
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
