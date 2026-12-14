//! Internal owner for a trusted local fixed fixture child. No spawn interface.
//! This does not prove process tree reclamation, kernel I/O interruption,
//! or the trusted identity of an installed worker.
use rustix::event::{PollFd, PollFlags, Timespec, poll};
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
    ScopeUnconfirmed(StopReason),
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
    stop_deadline: Option<Instant>,
    stop_sent: bool,
    pipes_verifiable: bool,
    pipes_discarded: bool,
}

impl Owner {
    pub(super) fn new(mut child: Child) -> Self {
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let has_stdin = child.stdin.take().is_some();
        let pipes_verifiable = stdout.is_some() && stderr.is_some();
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
            stop_deadline: None,
            stop_sent: false,
            pipes_verifiable,
            pipes_discarded: false,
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

    /// None means actual exit observed (or already reaped), never an
    /// unavailable handle. Exclusive wait ownership prevents PID reuse.
    /// No numeric PID is reopened or used to signal here.
    pub(super) fn live_pid(&self) -> io::Result<Option<u32>> {
        if self.reaped() {
            return Ok(None);
        }
        let fd = self
            .pidfd
            .as_ref()
            .ok_or_else(|| io::Error::other("missing pidfd"))?;
        if !fcntl_getfd(fd)?.contains(FdFlags::CLOEXEC) {
            return Err(io::Error::other("pidfd is not close-on-exec"));
        }
        match waitid(
            WaitId::PidFd(fd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )? {
            None => Ok(Some(self._child.id())),
            Some(_) => Ok(None),
        }
    }

    pub(super) fn reaped(&self) -> bool {
        self.successful_exit.is_some()
    }

    pub(super) fn run_guarded(
        &mut self,
        mut checkpoint: impl FnMut(&Self) -> Option<StopReason>,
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
            if let Some(reason) = checkpoint(self) {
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
                return match checkpoint(self) {
                    Some(reason) => self.stop(reason),
                    None => Outcome::Completed(bytes),
                };
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// Observe late direct-child reap only. Never recreate identity, renew
    /// the stop budget, or signal a new PID. A positive observation does
    /// not prove that any descendants or transferred FDs have gone away.
    pub(super) fn poll_retained_reap(&mut self) -> bool {
        self.observe().is_ok() && self.reaped()
    }

    fn discard_streams(&mut self) {
        self.stdout = None;
        self.stderr = None;
        self.pipes_discarded = true;
    }

    pub(super) fn stop(&mut self, reason: StopReason) -> Outcome {
        // One absolute cleanup budget, even if Drop runs after a failed stop.
        // Never renew the budget or publish any partial output.
        let end = *self
            .stop_deadline
            .get_or_insert_with(|| Instant::now() + REAP_WAIT);
        if self.observe().is_err() {
            self.discard_streams();
            return Outcome::Unreclaimed(reason);
        }
        if !self.reaped() && !self.stop_sent && Instant::now() < end {
            let Some(pidfd) = self.pidfd.as_ref() else {
                self.discard_streams();
                return Outcome::Unreclaimed(reason);
            };
            self.stop_sent = true;
            // A signal attempt (including ESRCH) is never reap evidence.
            let _ = pidfd_send_signal(pidfd, Signal::KILL);
        }
        while !self.reaped() {
            if Instant::now() >= end || self.observe().is_err() {
                self.discard_streams();
                return Outcome::Unreclaimed(reason);
            }
            if !self.reaped() {
                std::thread::sleep(
                    POLL_INTERVAL.min(end.saturating_duration_since(Instant::now())),
                );
            }
        }
        // The direct child may have transferred its write ends. Poll HUP
        // without reading any more payload, then close the retained reads.
        // If we lost the pipes previously, closure cannot be established.
        let closed = self.pipes_verifiable
            && !self.pipes_discarded
            && writer_closed(self.stdout.as_ref())
            && writer_closed(self.stderr.as_ref());
        self.discard_streams();
        if closed {
            Outcome::Stopped(reason)
        } else {
            Outcome::ScopeUnconfirmed(reason)
        }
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

// None means EOF was actually observed, provided pipes_verifiable is true
// and the caller has not previously discarded them.
fn writer_closed(fd: Option<&impl AsFd>) -> bool {
    let Some(fd) = fd else {
        return true;
    };
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if poll(&mut fds, Some(&timeout)).is_err() {
        return false;
    }
    let events = fds[0].revents();
    events.contains(PollFlags::HUP) && !events.intersects(PollFlags::ERR | PollFlags::NVAL)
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
    fn reaped_child_with_other_pipe_writer_disables_session()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::summary::invocation::RetainedChildReap;
        use rustix::fs::{Mode, open};
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = session
            .issue_local_grant(Duration::from_secs(10))
            .map_err(|e| format!("grant: {e:?}"))?;
        let cancel = Cancellation::default();
        let request = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
        let mut permit = session
            .admit_isolated_fixture(&grant, request, &cancel)
            .map_err(|e| format!("admission: {e:?}"))?;
        let child = Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "import time; time.sleep(1)"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut owner = Owner::new(child);
        // Simulate a write end held outside the direct child, using a
        // fixed trusted fixture and a parent-owned handle. No descendants
        // are launched and no orphan is left behind.
        let extra = open(
            format!("/proc/{}/fd/1", owner._child.id()),
            OFlags::WRONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        );
        if extra.is_err() {
            // Preserve ownership and clean up if fixture setup failed.
            let _ = owner.stop(StopReason::Io);
        }
        let extra = extra?;
        // Prove natural direct-child reap before exercising the still-open
        // writer. Reaping alone must not permit successful publication.
        let end = Instant::now() + Duration::from_secs(3);
        while !owner.poll_retained_reap() {
            if Instant::now() >= end {
                let _ = owner.stop(StopReason::Io);
                return Err("fixture did not exit naturally".into());
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        assert_eq!(owner.successful_exit, Some(true));
        permit.deadline = Instant::now() + Duration::from_millis(50);
        let outcome = permit.run_owned_child(owner);
        assert_eq!(outcome, Err(InvocationError::ChildScopeUnconfirmed));
        assert_eq!(
            session.poll_retained_child_reap(),
            Ok(RetainedChildReap::Reaped)
        );
        // Even release of the simulated extra writer cannot reopen admission.
        drop(extra);
        assert_eq!(
            session.poll_retained_child_reap(),
            Ok(RetainedChildReap::NoRetainedOwner)
        );
        assert!(matches!(
            session.issue_local_grant(Duration::from_secs(1)),
            Err(InvocationError::StateUnavailable)
        ));
        Ok(())
    }

    #[test]
    fn missing_output_pipe_cannot_be_treated_as_observed_eof()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::summary::invocation::RetainedChildReap;
        // Exercise each missing pipe independently. Child::stdout/stderr
        // being None at transfer is not evidence that EOF was observed.
        for missing_stdout in [true, false] {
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
                .args(["-I", "-S", "-c", "pass"])
                .env_clear()
                .stdin(Stdio::null())
                .stdout(if missing_stdout {
                    Stdio::null()
                } else {
                    Stdio::piped()
                })
                .stderr(if missing_stdout {
                    Stdio::piped()
                } else {
                    Stdio::null()
                })
                .spawn()?;
            assert_eq!(
                permit.run_child(child),
                Err(InvocationError::ChildScopeUnconfirmed)
            );
            assert_eq!(
                session.poll_retained_child_reap(),
                Ok(RetainedChildReap::Reaped)
            );
            assert_eq!(
                session.poll_retained_child_reap(),
                Ok(RetainedChildReap::NoRetainedOwner)
            );
            assert!(matches!(
                session.issue_local_grant(Duration::from_secs(1)),
                Err(InvocationError::StateUnavailable)
            ));
        }
        Ok(())
    }

    #[test]
    fn expired_cleanup_budget_is_not_renewed_or_resignalled()
    -> Result<(), Box<dyn std::error::Error>> {
        let child = Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", "import time; time.sleep(3)"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut owner = Owner::new(child);
        let fd = owner
            .pidfd
            .as_ref()
            .ok_or_else(|| io::Error::other("fixture has no pidfd"))?;
        let observer = rustix::io::dup(fd)?;
        let deadline = Instant::now();
        owner.stop_deadline = Some(deadline);
        let first = owner.stop(StopReason::Io);
        let second = owner.stop(StopReason::Io);
        let unchanged = owner.stop_deadline == Some(deadline) && !owner.stop_sent;
        // Fixed test-only cleanup via retained descriptor, never PID fallback.
        pidfd_send_signal(&observer, Signal::KILL)?;
        let end = Instant::now() + REAP_WAIT;
        while !owner.poll_retained_reap() {
            if Instant::now() >= end {
                return Err("test child not reclaimed".into());
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        assert!(matches!(first, Outcome::Unreclaimed(StopReason::Io)));
        assert!(matches!(second, Outcome::Unreclaimed(StopReason::Io)));
        assert!(unchanged);
        Ok(())
    }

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
        assert_eq!(
            session.poll_retained_child_reap(),
            Ok(crate::summary::invocation::RetainedChildReap::Pending)
        );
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
        // Explicit late cleanup uses only the saved handle (test-only
        // injection) and a fresh nonblocking observation, not a new owner.
        pidfd_send_signal(&saved, Signal::KILL)?;
        let end = Instant::now() + REAP_WAIT;
        loop {
            match session.poll_retained_child_reap() {
                Ok(crate::summary::invocation::RetainedChildReap::Reaped) => break,
                Ok(crate::summary::invocation::RetainedChildReap::Pending)
                    if Instant::now() < end =>
                {
                    std::thread::sleep(POLL_INTERVAL);
                }
                other => return Err(format!("unexpected late reap observation: {other:?}").into()),
            }
        }
        assert_eq!(
            session.poll_retained_child_reap(),
            Ok(crate::summary::invocation::RetainedChildReap::NoRetainedOwner)
        );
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
