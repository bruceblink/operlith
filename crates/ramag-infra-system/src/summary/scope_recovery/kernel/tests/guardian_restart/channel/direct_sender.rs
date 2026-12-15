//! Test-only binding of a packet sender to an exclusively owned direct child.
//! Socketpair peer credentials are not sufficient: the endpoint can be
//! inherited or duplicated. Per-message credentials plus retained wait
//! ownership reject a different same-UID sender without reopening a PID.
use super::*;
use rustix::{
    net::sockopt::set_socket_passcred,
    process::{Pid, PidfdFlags, WaitId, WaitIdOptions, getgid, getuid, pidfd_open, waitid},
};
use std::process::Child;

/// The immutable borrow prevents the trusted fixture from reaping its
/// original Child while this binding is used. Retain the exact receiver
/// as a borrow too: a later call cannot substitute another socket.
/// No competing waiters or
/// auto-reap policy are allowed; a terminal, unreaped child is acceptable.
pub(in crate::summary::scope_recovery::kernel::tests::guardian_restart) struct DirectSender<'a> {
    _child: &'a Child,
    receiver: BorrowedFd<'a>,
    pidfd: OwnedFd,
    expected: UCred,
}

impl<'a> DirectSender<'a> {
    pub(in crate::summary::scope_recovery::kernel::tests::guardian_restart) fn bind(
        socket: &'a impl AsFd,
        child: &'a Child,
    ) -> TestResult<Self> {
        // Only a trusted direct Child—not a value from a packet or journal.
        let pid = Pid::from_raw(i32::try_from(child.id())?).ok_or("invalid fixture child")?;
        let result = Self {
            _child: child,
            receiver: socket.as_fd(),
            pidfd: ok(pidfd_open(pid, PidfdFlags::empty()))?,
            expected: UCred {
                pid,
                uid: getuid(),
                gid: getgid(),
            },
        };
        result.check()?;
        ok(set_socket_passcred(socket, true))?;
        Ok(result)
    }

    fn check(&self) -> TestResult {
        if !ok(fcntl_getfd(&self.pidfd))?.contains(FdFlags::CLOEXEC) {
            return Err("fixture sender pidfd not CLOEXEC".into());
        }
        // ECHILD is rejection, not liveness/ownership proof. Keep the
        // original child unreaped even for terminal acknowledgements.
        ok(waitid(
            WaitId::PidFd(self.pidfd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        ))?;
        Ok(())
    }

    pub(in crate::summary::scope_recovery::kernel::tests::guardian_restart) fn receive(
        &self,
        message: &[u8],
        expected_count: usize,
    ) -> TestResult<Vec<OwnedFd>> {
        self.check()?;
        let descriptors =
            receive_checked(&self.receiver, message, expected_count, Some(self.expected))?;
        self.check()?;
        Ok(descriptors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::{
        fs::{self, Mode, OFlags},
        io::fcntl_dupfd_cloexec,
        net::{AddressFamily, SocketFlags, SocketType, socketpair},
    };
    use std::process::{Command, Stdio};

    struct OwnedChild(Child);
    impl Drop for OwnedChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn rejects_same_uid_duplicate_endpoint_sender_and_accepts_actual_child() -> TestResult {
        let (receiver, endpoint) = ok(socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC,
            None,
        ))?;
        let duplicate = ok(fcntl_dupfd_cloexec(&endpoint, 3))?;
        let dir = ok(fs::open(
            "/proc",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ))?;
        // The child must wait for the fixed go message; a different same-UID
        // process (the parent) holds a duplicate of its endpoint.
        const SCRIPT: &str = r#"
import array, os, socket
s = socket.socket(fileno=0)
s.settimeout(5)
fd = os.open('/proc', os.O_PATH | os.O_DIRECTORY | os.O_CLOEXEC)
rights = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', [fd]))]
for command, payload, ancillary in [
    (b'no-cred', b'fixed', rights),
    (b'wrong-data', b'wrong', rights),
    (b'no-fd', b'fixed', []),
    (b'go', b'fixed', rights),
]:
    assert s.recv(16) == command
    s.sendmsg([payload], ancillary)
os.close(fd)
assert s.recv(16) == b'done'
"#;
        let mut child = OwnedChild(
            Command::new("/usr/bin/python3")
                .args(["-I", "-S", "-c", SCRIPT])
                .env_clear()
                .stdin(Stdio::from(endpoint))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        let sender = DirectSender::bind(&receiver, &child.0)?;
        send(&duplicate, b"fixed", &[dir.as_fd()])?;
        assert!(sender.receive(b"fixed", 1).is_err());
        // The actual direct child sends valid payload and descriptors
        // with receipt of credentials intentionally disabled. It must
        // still be rejected, rather than falling back to endpoint trust.
        ok(set_socket_passcred(&receiver, false))?;
        send(&receiver, b"no-cred", &[])?;
        assert!(sender.receive(b"fixed", 1).is_err());
        ok(set_socket_passcred(&receiver, true))?;
        send(&receiver, b"wrong-data", &[])?;
        assert!(sender.receive(b"fixed", 1).is_err());
        send(&receiver, b"no-fd", &[])?;
        assert!(sender.receive(b"fixed", 1).is_err());
        // Rejections do not expose any descriptors; the next valid
        // packet still works on precisely the original receiver.
        send(&receiver, b"go", &[])?;
        let received = sender.receive(b"fixed", 1)?;
        assert_eq!(received.len(), 1);
        let original = ok(fs::fstat(&dir))?;
        let actual = ok(fs::fstat(&received[0]))?;
        assert_eq!(
            (actual.st_dev, actual.st_ino),
            (original.st_dev, original.st_ino)
        );
        send(&receiver, b"done", &[])?;
        drop(sender);
        assert!(child.0.wait()?.success());
        Ok(())
    }
}
