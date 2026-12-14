use super::*;
use rustix::process::{Pid, PidfdFlags, pidfd_open};
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn strict_pidfd_identity_fields() {
    assert!(matches_identity(b"pos:\t0\nPid:\t42\nNSpid:\t42\n", 42));
    assert!(matches_identity(b"NSpid: 42\nPid: 42\n", 42));
    for invalid in [
        &b"Pid: 42\n"[..],
        b"NSpid: 42\n",
        b"Pid: 42\nNSpid: 42",
        b"Pid: 142\nNSpid: 42\n",
        b"Pid: 42\nNSpid: 42 7\n",
        b"Pid: 42\nPid: 42\nNSpid: 42\n",
        b"Pid: 42\nNSpid: 42\nNSpid: 42\n",
        b"Pid: 042\nNSpid: 42\n",
        b"Pid: -1\nNSpid: -1\n",
        b"Pid: 42949672960\nNSpid: 42\n",
        b"Pid: +42\nNSpid: 42\n",
        b"Pid: 42\r\nNSpid: 42\n",
        b"Pid: 42\nNSpid: \xff\n",
    ] {
        assert!(!matches_identity(invalid, 42));
    }
    assert!(!matches_identity(b"Pid: 0\nNSpid: 0\n", 0));
    let mut large = b"Pid: 42\nNSpid: 42\n".to_vec();
    large.resize(MAX_FDINFO_BYTES + 1, b'\n');
    assert!(!matches_identity(&large, 42));
}

struct Fixture(Child, bool);

impl Fixture {
    fn new() -> io::Result<Self> {
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "import time; time.sleep(4)"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|child| Self(child, false))
    }

    fn pidfd(&self) -> TestResult<OwnedFd> {
        let pid = Pid::from_raw(i32::try_from(self.0.id())?).ok_or("invalid fixture pid")?;
        Ok(pidfd_open(pid, PidfdFlags::empty())?)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // The fixture exclusively owns this direct child. Never clean up
        // a child identified by an fdinfo value or a mismatched handle.
        if !self.1 && self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[test]
fn wrong_waitable_child_and_non_pidfd_are_rejected() -> TestResult {
    let mut first = Fixture::new()?;
    let mut second = Fixture::new()?;
    let first_fd = first.pidfd()?;
    let second_fd = second.pidfd()?;
    verify(&first_fd, first.0.id())?;
    verify(&second_fd, second.0.id())?;
    // Both are genuinely waitable by this parent. Waitability alone would
    // not detect an accidentally exchanged original handle.
    assert!(verify(&second_fd, first.0.id()).is_err());
    assert!(verify(&first_fd, second.0.id()).is_err());
    let duplicate_without_cloexec = rustix::io::dup(&first_fd)?;
    assert!(verify(&duplicate_without_cloexec, first.0.id()).is_err());
    let wrong = open("/dev/null", OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
    assert!(verify(&wrong, first.0.id()).is_err());
    assert!(first.0.try_wait()?.is_none());
    assert!(second.0.try_wait()?.is_none());
    Ok(())
}

#[test]
fn verification_never_consumes_exit_and_rejects_reaped_identity() -> TestResult {
    let mut fixture = Fixture::new()?;
    let fd = fixture.pidfd()?;
    verify(&fd, fixture.0.id())?;
    fixture.0.kill()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match waitid(
            WaitId::PidFd(fd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )? {
            Some(_) => break,
            None if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(2)),
            None => return Err("fixture exit not observed".into()),
        }
    }
    verify(&fd, fixture.0.id())?;
    // Verification must not consume the actual wait.
    let result = waitid(
        WaitId::PidFd(fd.as_fd()),
        WaitIdOptions::EXITED | WaitIdOptions::NOHANG,
    )?;
    // Disarm numeric cleanup immediately after consuming the owned wait.
    fixture.1 = result.is_some();
    assert!(fixture.1);
    assert!(verify(&fd, fixture.0.id()).is_err());
    Ok(())
}

#[test]
fn own_pidfd_is_not_a_waitable_direct_child() -> TestResult {
    let own = pidfd_open(rustix::process::getpid(), PidfdFlags::empty())?;
    assert!(verify(&own, std::process::id()).is_err());
    Ok(())
}
