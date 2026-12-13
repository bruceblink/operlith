//! Explicit Linux-only isolated summary execution probe.
//! Fixed self-exec modes; never accepts external program paths or commands.
//! Not a production capability, a trusted installed worker, or a wire API.
#[cfg(target_os = "linux")]
#[path = "system_summary_process_probe/owner.rs"]
mod owner;

#[cfg(target_os = "linux")]
mod linux {
    use super::owner::{Outcome, Owner, StopReason};
    use ramag_infra_system::summary::{
        LinuxSummarySampler,
        invocation::{Cancellation, InvocationError, LocalSummarySession, MAX_RESULT_BYTES},
    };
    use std::{
        error::Error,
        io::{self, Write},
        process::{Command, Stdio},
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };

    #[derive(Clone, Copy)]
    enum Mode {
        Sample,
        Exact,
        Overflow,
        Stderr,
        Failure,
        Stall,
    }

    impl Mode {
        fn arg(self) -> &'static str {
            match self {
                Self::Sample => "--fixed-sample",
                Self::Exact => "--fixed-exact",
                Self::Overflow => "--fixed-overflow",
                Self::Stderr => "--fixed-stderr",
                Self::Failure => "--fixed-failure",
                Self::Stall => "--fixed-stall",
            }
        }
    }

    // The trusted local probe alone selects a closed set of fixed modes.
    fn spawn(mode: Mode) -> io::Result<Owner> {
        // Fixed Linux self-exec, not a path taken from a request. The
        // fixture assumes a trusted, unchanged procfs mount.
        use rustix::fs::{Mode, OFlags, PROC_SUPER_MAGIC, fstatfs, open};
        let proc = open(
            "/proc",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        if fstatfs(&proc)?.f_type != PROC_SUPER_MAGIC {
            return Err(io::Error::other("fixture procfs identity rejected"));
        }
        let child = Command::new("/proc/self/exe")
            .arg(mode.arg())
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Ok(Owner::new(child))
    }

    fn worker(mode: &str) -> Result<(), Box<dyn Error>> {
        match mode {
            "--fixed-sample" => {
                let mut sampler = LinuxSummarySampler::default();
                let _ = sampler.sample();
                std::thread::sleep(Duration::from_millis(250));
                let value = sampler.sample();
                let data = serde_json::to_vec(&value)?;
                if data.len() > MAX_RESULT_BYTES {
                    return Err("fixed sample exceeds output budget".into());
                }
                io::stdout().lock().write_all(&data)?;
            }
            "--fixed-exact" | "--fixed-overflow" => {
                let size = MAX_RESULT_BYTES + usize::from(mode == "--fixed-overflow");
                io::stdout().lock().write_all(&vec![b'x'; size])?;
            }
            "--fixed-stderr" => io::stderr().lock().write_all(b"synthetic failure")?,
            "--fixed-failure" => std::process::exit(2),
            "--fixed-stall" => std::thread::sleep(Duration::from_secs(15)),
            _ => return Err("unknown fixed probe mode".into()),
        }
        Ok(())
    }

    const REQUEST: &[u8] = br#"{"capability":"ramag.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;

    fn policy_stop(result: Result<(), InvocationError>) -> Option<StopReason> {
        match result {
            Ok(()) => None,
            Err(InvocationError::CancelledInFlight) => Some(StopReason::Cancelled),
            Err(InvocationError::DeadlineInFlight) => Some(StopReason::Deadline),
            Err(_) => Some(StopReason::Authorization),
        }
    }

    fn completed_sample() -> Result<(), Box<dyn Error>> {
        let mut session = LocalSummarySession::new(std::num::NonZeroU64::MIN);
        let grant = session
            .issue_local_grant(Duration::from_secs(10))
            .map_err(|e| format!("grant: {e:?}"))?;
        let cancellation = Cancellation::default();
        let permit = session
            .admit_isolated_fixture(&grant, REQUEST, &cancellation)
            .map_err(|e| format!("admission: {e:?}"))?;
        permit
            .checkpoint()
            .map_err(|e| format!("before spawn: {e:?}"))?;
        let mut owner = spawn(Mode::Sample)?;
        let bytes = match owner.run_guarded(|| policy_stop(permit.checkpoint())) {
            Outcome::Completed(bytes) if owner.reaped() => permit
                .finish_reaped(&bytes)
                .map_err(|e| format!("publication: {e:?}"))?,
            Outcome::Stopped(reason) if owner.reaped() => {
                permit.discard_reaped();
                return Err(format!("sample stopped: {reason:?}").into());
            }
            _ => return Err("sample not confirmed reaped".into()),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        let valid = value["cpu_percent"]["availability"] == "Available"
            && value["memory_bytes"]["availability"] == "Available";
        if !valid {
            return Err("fixed sample unavailable".into());
        }
        println!(
            "PROCESS_PROBE_SAMPLE_PASS bytes={} reaped=true authorized=true",
            bytes.len()
        );
        Ok(())
    }

    fn authorized_revocation() -> Result<(), Box<dyn Error>> {
        let mut session = LocalSummarySession::new(std::num::NonZeroU64::MIN);
        let grant = session
            .issue_local_grant(Duration::from_secs(10))
            .map_err(|e| format!("grant: {e:?}"))?;
        let cancellation = Cancellation::default();
        let permit = session
            .admit_isolated_fixture(&grant, REQUEST, &cancellation)
            .map_err(|e| format!("admission: {e:?}"))?;
        permit
            .checkpoint()
            .map_err(|e| format!("before spawn: {e:?}"))?;
        let mut owner = spawn(Mode::Stall)?;
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(60));
                session.revoke()
            });
            owner.run_guarded(|| policy_stop(permit.checkpoint()))
        });
        if !matches!(result, Outcome::Stopped(StopReason::Authorization)) || !owner.reaped() {
            return Err("revoked child not confirmed reaped".into());
        }
        permit.discard_reaped();
        if !matches!(
            session.admit_isolated_fixture(&grant, REQUEST, &cancellation),
            Err(InvocationError::Denied)
        ) {
            return Err("revoked grant accepted again".into());
        }
        println!("PROCESS_PROBE_REVOCATION_PASS reaped=true later_admission_denied=true");
        Ok(())
    }

    fn exact_output() -> Result<(), Box<dyn Error>> {
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut owner = spawn(Mode::Exact)?;
        let Outcome::Completed(bytes) = owner.run(deadline, &cancel) else {
            return Err("exact budget fixture failed".into());
        };
        assert!(owner.reaped() && bytes.len() == MAX_RESULT_BYTES);
        assert!(bytes.iter().all(|byte| *byte == b'x'));
        println!(
            "PROCESS_PROBE_EXACT_LIMIT_PASS bytes={} reaped=true",
            bytes.len()
        );
        Ok(())
    }

    fn rejected(mode: Mode, budget: Duration, reason: StopReason) -> Result<(), Box<dyn Error>> {
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + budget;
        let mut owner = spawn(mode)?;
        match owner.run(deadline, &cancel) {
            Outcome::Stopped(actual) if actual == reason && owner.reaped() => {
                println!("PROCESS_PROBE_REJECTED_PASS reason={reason:?} reaped=true");
                Ok(())
            }
            Outcome::Unreclaimed(actual) => {
                Err(format!("direct child unreclaimed: {actual:?}").into())
            }
            Outcome::Stopped(actual) => Err(format!("unexpected stop reason: {actual:?}").into()),
            Outcome::Completed(_) => Err("rejected fixture unexpectedly completed".into()),
        }
    }

    fn cancelled() -> Result<(), Box<dyn Error>> {
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut owner = spawn(Mode::Stall)?;
        let outcome = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(60));
                cancel.store(true, Ordering::Release);
            });
            owner.run(deadline, &cancel)
        });
        if !matches!(outcome, Outcome::Stopped(StopReason::Cancelled)) || !owner.reaped() {
            return Err("cancelled child was not confirmed reaped".into());
        }
        println!("PROCESS_PROBE_CANCEL_PASS reaped=true");
        Ok(())
    }

    pub(super) fn main() -> Result<(), Box<dyn Error>> {
        let mut args = std::env::args().skip(1);
        match (args.next(), args.next()) {
            (Some(mode), None) => worker(&mode),
            (None, None) => {
                completed_sample()?;
                exact_output()?;
                rejected(
                    Mode::Overflow,
                    Duration::from_secs(5),
                    StopReason::OutputLimit,
                )?;
                rejected(Mode::Stderr, Duration::from_secs(5), StopReason::Stderr)?;
                rejected(
                    Mode::Failure,
                    Duration::from_secs(5),
                    StopReason::WorkerFailed,
                )?;
                rejected(
                    Mode::Stall,
                    Duration::from_millis(120),
                    StopReason::Deadline,
                )?;
                cancelled()?;
                authorized_revocation()?;
                println!("PROCESS_PROBE_PASS cases=8 direct_child_only=true");
                Ok(())
            }
            _ => Err("unexpected probe arguments".into()),
        }
    }
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    linux::main()
}

#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("Linux-only fixed summary process probe".into())
}
