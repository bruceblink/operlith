//! Internal owner for a trusted local fixed fixture child. No spawn interface.
//! This does not prove process tree reclamation, kernel I/O interruption,
//! or the trusted identity of an installed worker.
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::io::{Errno, FdFlags, fcntl_getfd};
use rustix::process::{
    Pid, PidfdFlags, Signal, WaitId, WaitIdOptions, pidfd_open, pidfd_send_signal, waitid,
};
use std::{
    io::{self, Read},
    os::fd::{AsFd, OwnedFd},
    process::{Child, ChildStderr, ChildStdout},
    time::{Duration, Instant},
};

use super::{InvocationError, MAX_RESULT_BYTES};

const REAP_WAIT: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(2);
const CHUNK: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum StopReason {
    Policy(InvocationError),
    OutputLimit,
    Stderr,
    Io,
    WorkerFailed,
}

#[derive(Debug)]
pub(super) enum Outcome {
    Completed(Vec<u8>),
    Stopped(StopReason),
    Unreclaimed(StopReason),
}

/// Retains the sole direct Child owner and both read pipes. No reader
/// threads. The caller must prohibit competing waiters and auto-reaping.
/// Once used, this owner cannot be reused for a subsequent invocation.
pub(super) struct Owner {
    // Retain the original Child handle even when pidfd acquisition fails.
    _child: Child,
    pidfd: Option<OwnedFd>,
    stdout: Option<ChildStdout>,
    stderr: Option<ChildStderr>,
    successful_exit: Option<bool>,
    used: bool,
}

impl Owner {
    pub(super) fn new(mut child: Child) -> Self {
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let has_stdin = child.stdin.take().is_some();
        // Exclusive direct-child ownership is a trusted host precondition.
        // A successful initial try_wait is already consumed exit evidence.
        let (successful_exit, pidfd) = match child.try_wait() {
            Ok(Some(status)) => (Some(status.success()), None),
            Ok(None) => (None, verified_pidfd(&child).ok()),
            Err(_) => (None, None),
        };
        Self {
            _child: child,
            pidfd,
            stdout,
            stderr,
            successful_exit,
            used: has_stdin,
        }
    }

    fn observe(&mut self) -> io::Result<()> {
        if self.successful_exit.is_some() {
            return Ok(());
        }
        // Never fall back to numeric PID signalling or waiting after
        // identity acquisition/ownership failure.
        let pidfd = self
            .pidfd
            .as_ref()
            .ok_or_else(|| io::Error::other("no verified child pidfd"))?;
        match waitid(
            WaitId::PidFd(pidfd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG,
        ) {
            Ok(Some(status)) => {
                self.successful_exit = Some(status.exit_status() == Some(0));
                self.pidfd = None;
                Ok(())
            }
            Ok(None) | Err(Errno::INTR) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub(super) fn reaped(&self) -> bool {
        self.successful_exit.is_some()
    }

    pub(super) fn run_guarded(
        &mut self,
        mut checkpoint: impl FnMut() -> Option<StopReason>,
    ) -> Outcome {
        if self.used {
            return self.stop(StopReason::Io);
        }
        self.used = true;
        if self
            .stdout
            .as_ref()
            .is_none_or(|fd| nonblocking(fd).is_err())
            || self
                .stderr
                .as_ref()
                .is_none_or(|fd| nonblocking(fd).is_err())
        {
            return self.stop(StopReason::Io);
        }
        let mut bytes = Vec::with_capacity(MAX_RESULT_BYTES);
        loop {
            if let Some(reason) = checkpoint() {
                return self.stop(reason);
            }
            if self.observe().is_err() {
                return self.stop(StopReason::Io);
            }
            if self.successful_exit == Some(false) {
                return self.stop(StopReason::WorkerFailed);
            }
            if let Err(reason) = read_output(&mut self.stdout, &mut bytes) {
                return self.stop(reason);
            }
            if let Err(reason) = reject_stderr(&mut self.stderr) {
                return self.stop(reason);
            }
            // Completion requires both stream EOFs and an actual successful wait.
            // Cancellation and deadline win before publication.
            if self.successful_exit.is_some() && self.stdout.is_none() && self.stderr.is_none() {
                return match checkpoint() {
                    Some(reason) => self.stop(reason),
                    None => Outcome::Completed(bytes),
                };
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    fn stop(&mut self, reason: StopReason) -> Outcome {
        // Close pipes first. Do not expose partial stdout or stderr.
        self.stdout = None;
        self.stderr = None;
        if self.observe().is_err() {
            return Outcome::Unreclaimed(reason);
        }
        if self.successful_exit.is_none() {
            // Only the verified retained pidfd may receive the fixed signal.
            // A kill request is not evidence of actual exit/reap.
            let Some(pidfd) = self.pidfd.as_ref() else {
                return Outcome::Unreclaimed(reason);
            };
            let _ = pidfd_send_signal(pidfd, Signal::KILL);
            let end = Instant::now() + REAP_WAIT;
            loop {
                if self.observe().is_err() {
                    return Outcome::Unreclaimed(reason);
                }
                if self.successful_exit.is_some() {
                    break;
                }
                if Instant::now() >= end {
                    return Outcome::Unreclaimed(reason);
                }
                std::thread::sleep(POLL_INTERVAL);
            }
        }
        Outcome::Stopped(reason)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // Best effort only. Explicit Unreclaimed is never converted into success.
        if self.successful_exit.is_none() {
            let _ = self.stop(StopReason::Io);
        }
    }
}

fn verified_pidfd(child: &Child) -> io::Result<OwnedFd> {
    let pid = i32::try_from(child.id())
        .ok()
        .and_then(Pid::from_raw)
        .ok_or_else(|| io::Error::other("invalid direct child identity"))?;
    let fd = pidfd_open(pid, PidfdFlags::empty())?;
    if !fcntl_getfd(&fd)?.contains(FdFlags::CLOEXEC) {
        return Err(io::Error::other("pidfd is not close-on-exec"));
    }
    // Verify the descriptor refers to a waitable child of this parent.
    // WNOWAIT retains an available exit until the owned wait below.
    waitid(
        WaitId::PidFd(fd.as_fd()),
        WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
    )?;
    Ok(fd)
}

fn nonblocking(fd: &impl AsFd) -> io::Result<()> {
    let flags = fcntl_getfl(fd)?;
    fcntl_setfl(fd, flags | OFlags::NONBLOCK)?;
    Ok(())
}

fn read_output(pipe: &mut Option<ChildStdout>, bytes: &mut Vec<u8>) -> Result<(), StopReason> {
    let Some(fd) = pipe.as_mut() else {
        return Ok(());
    };
    let mut chunk = [0; CHUNK];
    let remaining = MAX_RESULT_BYTES - bytes.len();
    let count = chunk.len().min(remaining + 1);
    match fd.read(&mut chunk[..count]) {
        Ok(0) => *pipe = None,
        Ok(n) if n <= remaining => bytes.extend_from_slice(&chunk[..n]),
        Ok(_) => return Err(StopReason::OutputLimit),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) => {}
        Err(_) => return Err(StopReason::Io),
    }
    Ok(())
}

fn reject_stderr(pipe: &mut Option<ChildStderr>) -> Result<(), StopReason> {
    let Some(fd) = pipe.as_mut() else {
        return Ok(());
    };
    match fd.read(&mut [0u8; 1]) {
        Ok(0) => *pipe = None,
        Ok(_) => return Err(StopReason::Stderr),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) => {}
        Err(_) => return Err(StopReason::Io),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::summary::invocation::{Cancellation, LocalSummarySession};
    use std::{
        num::NonZeroU64,
        process::{Command, Stdio},
    };

    #[test]
    fn missing_pidfd_retains_owner_and_disables_session() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = session
            .issue_local_grant(Duration::from_secs(10))
            .map_err(|e| format!("grant: {e:?}"))?;
        let cancel = Cancellation::default();
        let request = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
        let permit = session
            .admit_isolated_fixture(&grant, request, &cancel)
            .map_err(|e| format!("admission: {e:?}"))?;
        let child = Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "import time; time.sleep(3)"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut owner = Owner::new(child);
        // Inject loss of the verified handle without relying on a real
        // uninterruptible task. The saved test-only handle permits cleanup.
        let saved = owner
            .pidfd
            .take()
            .ok_or_else(|| io::Error::other("fixture has no pidfd"))?;
        let observed = permit.run_owned_child(owner);
        let retained = session
            .unreclaimed
            .get_mut()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(owner) = retained.as_mut() {
            // Restore a duplicated handle ONLY for test cleanup, never
            // re-enable the disabled session or claim failure recovered.
            owner.pidfd = Some(rustix::io::dup(&saved)?);
        } else {
            // Defensive test cleanup if the retention invariant regresses.
            let _ = pidfd_send_signal(&saved, Signal::KILL);
            let end = Instant::now() + REAP_WAIT;
            loop {
                match waitid(
                    WaitId::PidFd(saved.as_fd()),
                    WaitIdOptions::EXITED | WaitIdOptions::NOHANG,
                ) {
                    Ok(Some(_)) | Err(Errno::CHILD) => break,
                    Ok(None) | Err(Errno::INTR) if Instant::now() < end => {
                        std::thread::sleep(POLL_INTERVAL)
                    }
                    _ => break,
                }
            }
            return Err("unreclaimed fixture owner was lost".into());
        }
        assert_eq!(observed, Err(InvocationError::ChildUnreclaimed));
        assert!(matches!(
            session.admit_isolated_fixture(&grant, request, &cancel),
            Err(InvocationError::StateUnavailable)
        ));
        assert!(matches!(
            session.issue_local_grant(Duration::from_secs(1)),
            Err(InvocationError::StateUnavailable)
        ));
        drop(session);
        assert!(matches!(
            waitid(
                WaitId::PidFd(saved.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
            ),
            Err(Errno::CHILD)
        ));
        Ok(())
    }
}
