//! Fixed direct-child ownership helpers shared by the Guardian fixtures.
//! Only the test custodian can consume the original child's exit.
use super::*;
use rustix::process::{Pid, PidfdFlags, pidfd_open};
use std::io::{Read, Write};

pub(super) fn launch_worker(fixture: &mut Fixture, scope: &ObservedScope) -> TestResult<OwnedFd> {
    // The private fixed child joins its test-owned group itself. No
    // externally supplied command or PID from persistent records.
    fixture.child = Some(
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c",
                "import sys,select; f=open(sys.argv[1],'w'); f.write('0\\n'); f.close(); sys.stdout.write('ready\\n'); sys.stdout.flush(); sys.exit(0 if select.select([sys.stdin],[],[],20)[0] and sys.stdin.buffer.read(1)==b'X' else 88)"])
            .arg(fixture.path.join("cgroup.procs"))
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let worker = fixture.child.as_ref().ok_or("fixture worker missing")?;
    let pid = Pid::from_raw(i32::try_from(worker.id())?).ok_or("invalid fixture child")?;
    let pidfd = ok(pidfd_open(pid, PidfdFlags::empty()))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while ok(scope.observe())?.occupancy != Occupancy::Populated {
        if Instant::now() >= deadline {
            return Err("fixture never populated".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_live(scope, &pidfd)?;
    Ok(pidfd)
}

pub(super) fn assert_live(scope: &ObservedScope, worker: &OwnedFd) -> TestResult {
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(worker, 0)?);
    assert!(matches!(
        waitid(
            WaitId::PidFd(worker.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Ok(None)
    ));
    Ok(())
}

pub(super) fn reap_owned_worker(
    fixture: &mut Fixture,
    scope: &ObservedScope,
    fd: &OwnedFd,
) -> TestResult {
    let worker = fixture.child.as_mut().ok_or("fixture worker missing")?;
    worker
        .stdin
        .take()
        .ok_or("fixture input missing")?
        .write_all(b"X")?;
    assert!(wait_child(worker)?.success());
    assert!(channel::ready(fd, 0)?);
    assert_not_wait_owner(fd);
    let mut stdout = Vec::new();
    worker
        .stdout
        .take()
        .ok_or("fixture stdout missing")?
        .take(16)
        .read_to_end(&mut stdout)?;
    let mut stderr = Vec::new();
    worker
        .stderr
        .take()
        .ok_or("fixture stderr missing")?
        .take(16)
        .read_to_end(&mut stderr)?;
    assert_eq!(stdout, b"ready\n");
    assert!(stderr.is_empty());
    fixture.child = None;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    Ok(())
}
