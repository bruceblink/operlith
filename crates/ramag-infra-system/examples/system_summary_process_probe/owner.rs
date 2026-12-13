//! Fixed probe-only direct child owner. No arbitrary command interface.
//! This does not prove process tree reclamation, kernel I/O interruption,
//! or the trusted identity of an installed worker.
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use std::{
    io::{self, Read},
    os::fd::AsFd,
    process::{Child, ChildStderr, ChildStdout, ExitStatus},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use ramag_infra_system::summary::invocation::MAX_RESULT_BYTES;

const REAP_WAIT: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(2);
const CHUNK: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum StopReason {
    Deadline,
    Cancelled,
    Authorization,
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
    child: Child,
    stdout: Option<ChildStdout>,
    stderr: Option<ChildStderr>,
    status: Option<ExitStatus>,
    used: bool,
}

impl Owner {
    pub(super) fn new(mut child: Child) -> Self {
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        Self {
            child,
            stdout,
            stderr,
            status: None,
            used: false,
        }
    }

    fn observe(&mut self) -> io::Result<()> {
        if self.status.is_none() {
            self.status = self.child.try_wait()?;
        }
        Ok(())
    }

    pub(super) fn reaped(&self) -> bool {
        self.status.is_some()
    }

    pub(super) fn run(&mut self, deadline: Instant, cancel: &AtomicBool) -> Outcome {
        self.run_guarded(|| interrupted(deadline, cancel))
    }

    pub(super) fn run_guarded(
        &mut self,
        mut checkpoint: impl FnMut() -> Option<StopReason>,
    ) -> Outcome {
        if self.used {
            return self.stop(StopReason::Io);
        }
        self.used = true;
        if self.child.stdin.is_some()
            || self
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
            if self.status.is_some_and(|status| !status.success()) {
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
            if self.status.is_some() && self.stdout.is_none() && self.stderr.is_none() {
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
        self.child.stdin = None;
        self.stdout = None;
        self.stderr = None;
        if self.observe().is_err() {
            return Outcome::Unreclaimed(reason);
        }
        if self.status.is_none() {
            // Exclusive direct-child ownership only; never signal a caller PID.
            // A kill request is not exit evidence.
            let _ = self.child.kill();
            let end = Instant::now() + REAP_WAIT;
            loop {
                if self.observe().is_err() {
                    return Outcome::Unreclaimed(reason);
                }
                if self.status.is_some() {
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
        if self.status.is_none() {
            let _ = self.stop(StopReason::Io);
        }
    }
}

fn interrupted(deadline: Instant, cancel: &AtomicBool) -> Option<StopReason> {
    if cancel.load(Ordering::Acquire) {
        Some(StopReason::Cancelled)
    } else if Instant::now() >= deadline {
        Some(StopReason::Deadline)
    } else {
        None
    }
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
