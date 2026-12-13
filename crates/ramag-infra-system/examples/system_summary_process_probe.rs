//! Explicit Linux-only isolated summary execution probe.
//! Fixed self-exec modes; never accepts external program paths or commands.
//! Not a production capability, a trusted installed worker, or a wire API.
#[cfg(target_os = "linux")]
#[path = "system_summary_process_probe/owner.rs"]
mod owner;

#[cfg(target_os = "linux")]
mod linux {
    use super::owner::{Outcome, Owner, StopReason};
    use ramag_infra_system::summary::{LinuxSummarySampler, invocation::MAX_RESULT_BYTES};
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
        let child = Command::new(std::env::current_exe()?)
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

    fn completed_sample() -> Result<(), Box<dyn Error>> {
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut owner = spawn(Mode::Sample)?;
        let Outcome::Completed(bytes) = owner.run(deadline, &cancel) else {
            return Err("sample did not complete with successful direct-child reap".into());
        };
        assert!(owner.reaped());
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        let valid = value.as_object().is_some_and(|obj| obj.len() == 3)
            && value["captured_unix_ms"].as_u64().is_some()
            && value["cpu_percent"]["availability"] == "Available"
            && value["cpu_percent"]["value"]
                .as_f64()
                .is_some_and(|n| (0.0..=100.0).contains(&n))
            && value["memory_bytes"]["availability"] == "Available"
            && value["memory_bytes"]["value"]["used"]
                .as_u64()
                .zip(value["memory_bytes"]["value"]["total"].as_u64())
                .is_some_and(|(used, total)| total > 0 && used <= total);
        if !valid {
            return Err("invalid fixed sample".into());
        }
        println!(
            "PROCESS_PROBE_SAMPLE_PASS bytes={} reaped=true",
            bytes.len()
        );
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
                println!("PROCESS_PROBE_PASS cases=7 direct_child_only=true");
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
