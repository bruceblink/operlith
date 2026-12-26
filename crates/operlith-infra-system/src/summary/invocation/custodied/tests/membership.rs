//! Real fixed children in private test scopes, no external PID or group signals.
use super::*;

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

pub(super) fn observe_child(child: &mut Child) -> TestResult<std::os::fd::OwnedFd> {
    let result = Pid::from_raw(i32::try_from(child.id())?)
        .ok_or("invalid fixture PID")
        .and_then(|pid| pidfd_open(pid, PidfdFlags::empty()).map_err(|_| "pidfd unavailable"));
    match result {
        Ok(fd) => Ok(fd),
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error.into())
        }
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn live_child_in_another_scope_cannot_publish() -> TestResult {
    let target = Group::new()?;
    let other = Group::new()?;
    let (mut fence, _peer) = target.fence()?;
    let (mut other_fence, _other_peer) = other.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(permit.checkpoint())?;
    let mut child = other.spawn(true)?;
    let observer = observe_child(&mut child)?;
    // The tested owner must clean up only this direct child using its
    // retained pidfd. The other group is never a source of authority.
    assert_eq!(
        permit.run_child(child),
        Err(InvocationError::ChildMembershipUnconfirmed)
    );
    verify_reaped(&observer);
    assert_disabled(&mut session, &grant);
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    assert_eq!(
        ok(other_fence.observe())?.occupancy,
        Occupancy::EmptyObserved
    );
    stdfs::remove_dir(&target.0)?;
    stdfs::remove_dir(&other.0)?;
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn already_exited_member_cannot_publish_even_valid_output() -> TestResult {
    let group = Group::new()?;
    let (mut fence, _peer) = group.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancel = Cancellation::default();
    let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
    ok(permit.checkpoint())?;
    let mut child = group.spawn(false)?;
    let observer = observe_child(&mut child)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let status = loop {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("fixture did not exit".into());
        }
        match waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        ) {
            Ok(Some(status)) => break status.exit_status(),
            Ok(None) | Err(Errno::INTR) => std::thread::sleep(Duration::from_millis(2)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.into());
            }
        }
    };
    let result = permit.run_child(child);
    assert_eq!(status, Some(0));
    verify_reaped(&observer);
    assert_eq!(result, Err(InvocationError::ChildMembershipUnconfirmed));
    assert_disabled(&mut session, &grant);
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

// The fixed fixture migrates itself. The parent never writes a numeric
// PID to cgroup.procs while the collector may consume the child's wait.
struct MigrationGate(PathBuf);

impl MigrationGate {
    fn new(target: &Group) -> TestResult<Self> {
        let name = target.0.file_name().ok_or("missing fixture group name")?;
        let root = std::env::temp_dir().join(name);
        stdfs::DirBuilder::new().mode(0o700).create(&root)?;
        Ok(Self(root))
    }

    fn release_path(&self) -> PathBuf {
        self.0.join("release")
    }

    fn release(&self) -> io::Result<()> {
        stdfs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.release_path())?;
        Ok(())
    }

    fn spawn(&self, source: &Group, destination: &Group) -> io::Result<Child> {
        const SCRIPT: &str = r#"
import os, sys, time
def join(path):
    fd = os.open(path, os.O_WRONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
    os.write(fd, b"0\n")
    os.close(fd)
join(sys.argv[1])
deadline = time.monotonic() + 4
while not os.path.exists(sys.argv[3]):
    if time.monotonic() >= deadline:
        sys.exit(1)
    time.sleep(0.002)
join(sys.argv[2])
time.sleep(10)
"#;
        source.spawn_joined(
            Command::new("/usr/bin/python3")
                .args(["-I", "-S", "-c", SCRIPT])
                .arg(source.0.join("cgroup.procs"))
                .arg(destination.0.join("cgroup.procs"))
                .arg(self.release_path()),
        )
    }
}

impl Drop for MigrationGate {
    fn drop(&mut self) {
        let _ = stdfs::remove_file(self.release_path());
        let _ = stdfs::remove_dir(&self.0);
    }
}

fn collect_after_migration(
    permit: CustodiedFixturePermit<'_>,
    child: Child,
    gate: &MigrationGate,
    destination: &Group,
    during_collection: bool,
) -> TestResult<Result<Vec<u8>, InvocationError>> {
    let CustodiedFixturePermit { permit, fence } = permit;
    let owner = Owner::new(child);
    ok(permit.bind_live_child(&owner, fence))?;
    ok(permit.observe_bound_child(&owner, fence))?;
    let pid = owner.live_pid()?.ok_or("fixture exited before migration")?;
    if during_collection {
        std::thread::scope(|scope| {
            let release = scope.spawn(|| {
                // The fixture starts correctly bound and awaits the gate.
                std::thread::sleep(Duration::from_millis(80));
                gate.release()
            });
            let result = permit.run_owned_child_with(owner, Some(fence), None);
            release.join().map_err(|_| "migration gate panicked")??;
            Ok(result)
        })
    } else {
        gate.release()?;
        let expected = pid.to_string();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if owner.live_pid()? != Some(pid) || Instant::now() >= deadline {
                return Err("fixture did not migrate while live".into());
            }
            if stdfs::read_to_string(destination.0.join("cgroup.procs"))?
                .lines()
                .any(|line| line == expected)
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(permit.run_owned_child_with(owner, Some(fence), None))
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn live_child_moved_after_handoff_is_rejected() -> TestResult {
    for during_collection in [false, true] {
        let target = Group::new()?;
        let other = Group::new()?;
        let (mut fence, _peer) = target.fence()?;
        let (mut other_fence, _other_peer) = other.fence()?;
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancel = Cancellation::default();
        let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
        ok(permit.checkpoint())?;
        let gate = MigrationGate::new(&target)?;
        let mut child = gate.spawn(&target, &other)?;
        let observer = observe_child(&mut child)?;
        let result = collect_after_migration(permit, child, &gate, &other, during_collection)?;
        assert_eq!(result, Err(InvocationError::ChildMembershipUnconfirmed));
        verify_reaped(&observer);
        assert_disabled(&mut session, &grant);
        assert!(
            stdfs::read_to_string(target.0.join("cgroup.procs"))?
                .trim()
                .is_empty()
        );
        assert_eq!(
            ok(other_fence.observe())?.occupancy,
            Occupancy::EmptyObserved
        );
        if !fence.is_blocked() {
            assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        }
        stdfs::remove_dir(&target.0)?;
        stdfs::remove_dir(&other.0)?;
    }
    Ok(())
}
