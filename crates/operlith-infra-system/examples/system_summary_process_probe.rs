//! Explicit Linux-only fixed summary fixture. Not an installed Worker or Agent API.
#[cfg(target_os = "linux")]
mod linux {
    use operlith_infra_system::summary::{
        LinuxSummarySampler,
        invocation::{
            Cancellation, InvocationError, LocalGrant, LocalSummarySession, MAX_RESULT_BYTES,
        },
        worker_image::MAX_WORKER_IMAGE_BYTES,
    };
    use rustix::fs::{
        Dir, FileType, Mode as FsMode, OFlags, PROC_SUPER_MAGIC, fstat, fstatfs, open,
    };
    use rustix::io::{Errno, FdFlags, fcntl_getfd};
    use rustix::process::{Pid, PidfdFlags, WaitId, WaitIdOptions, pidfd_open, waitid};
    use sha2::{Digest, Sha256};
    use std::{
        error::Error,
        fs::File,
        io::{self, Read, Write},
        num::NonZeroU64,
        os::fd::{AsFd, AsRawFd, OwnedFd},
        process::{Child, Command, Stdio},
        time::Duration,
    };

    const REQUEST: &[u8] = br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
    const SYNTHETIC: &[u8] = br#"{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25.0},"memory_bytes":{"availability":"Available","value":{"used":1,"total":2}}}"#;
    type Result<T> = std::result::Result<T, Box<dyn Error>>;
    type InvocationResult = std::result::Result<Vec<u8>, InvocationError>;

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

    // This fixture pins its own executable object, not an installation path
    // chosen by the request. It assumes trusted, unchanged procfs and image
    // contents. A production signed/immutable worker is a separate contract.
    fn spawn(mode: Mode) -> io::Result<Child> {
        let proc = open(
            "/proc",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            FsMode::empty(),
        )?;
        if fstatfs(&proc)?.f_type != PROC_SUPER_MAGIC {
            return Err(io::Error::other("fixture procfs identity rejected"));
        }
        let executable = open(
            "/proc/self/exe",
            OFlags::PATH | OFlags::CLOEXEC,
            FsMode::empty(),
        )?;
        let stat = fstat(&executable)?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
            || stat.st_ino == 0
            || stat.st_mode & 0o111 == 0
            || executable.as_raw_fd() <= 2
            || !fcntl_getfd(&executable)?.contains(FdFlags::CLOEXEC)
        {
            return Err(io::Error::other("fixture executable identity rejected"));
        }
        // The retained handle remains live through spawn. CLOEXEC closes
        // it in the new image; no user-provided command or path is accepted.
        Command::new(format!("/proc/self/fd/{}", executable.as_raw_fd()))
            .arg(mode.arg())
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    // Run before sampling or starting any worker thread. The process
    // inspects only descriptor numbers, not descriptor targets or contents.
    // Exclude the directory descriptor we opened ourselves, not any other
    // descriptor. This is a fixed fixture observation, not a sandbox proof.
    fn audit_inherited_descriptors() -> Result<()> {
        let fd = open(
            "/proc/self/fd",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            FsMode::empty(),
        )?;
        if fstatfs(&fd)?.f_type != PROC_SUPER_MAGIC {
            return Err("fixture descriptor directory is not procfs".into());
        }
        let mut entries = Dir::new(fd)?;
        let own_fd = entries.fd()?.as_raw_fd();
        while let Some(entry) = entries.read() {
            let entry = entry?;
            let name = entry.file_name().to_str()?;
            if name == "." || name == ".." {
                continue;
            }
            let fd: i32 = name.parse()?;
            if fd > 2 && fd != own_fd {
                return Err("fixed worker inherited unexpected descriptor".into());
            }
        }
        Ok(())
    }

    // Report the bytes of the image that actually entered this fixed probe.
    // This is a fixture assertion for sealed-memfd tests, not a release trust
    // anchor or an installation/version authentication mechanism.
    fn self_image_sha256() -> Result<()> {
        let proc = open(
            "/proc",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            FsMode::empty(),
        )?;
        if fstatfs(&proc)?.f_type != PROC_SUPER_MAGIC {
            return Err("fixture procfs identity rejected".into());
        }
        let executable = open(
            "/proc/self/exe",
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
            FsMode::empty(),
        )?;
        let stat = fstat(&executable)?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
            || stat.st_ino == 0
            || stat.st_mode & 0o111 == 0
            || stat.st_size <= 0
            || u64::try_from(stat.st_size)? > MAX_WORKER_IMAGE_BYTES
        {
            return Err("fixture executable image rejected".into());
        }
        let mut bytes = Vec::new();
        File::from(executable)
            .take(MAX_WORKER_IMAGE_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_WORKER_IMAGE_BYTES {
            return Err("fixture executable image exceeds bounds".into());
        }
        for byte in Sha256::digest(&bytes) {
            write!(io::stdout().lock(), "{byte:02x}")?;
        }
        writeln!(io::stdout().lock())?;
        Ok(())
    }

    fn worker(mode: &str) -> Result<()> {
        match mode {
            "--fixed-self-image-sha256" => self_image_sha256()?,
            "--fixed-sample" | "--fixed-sample-fd-audit" => {
                if mode == "--fixed-sample-fd-audit" {
                    audit_inherited_descriptors()?;
                }
                let mut sampler = LinuxSummarySampler::default();
                let _ = sampler.sample();
                std::thread::sleep(Duration::from_millis(250));
                let data = serde_json::to_vec(&sampler.sample())?;
                if data.len() > MAX_RESULT_BYTES {
                    return Err("fixed sample exceeds output budget".into());
                }
                io::stdout().lock().write_all(&data)?;
            }
            "--fixed-exact"
            | "--fixed-overflow"
            | "--fixed-stream-overflow"
            | "--fixed-stream-stderr"
            | "--fixed-stream-exact" => {
                let mut data = SYNTHETIC.to_vec();
                data.resize(
                    MAX_RESULT_BYTES
                        + usize::from(matches!(
                            mode,
                            "--fixed-overflow" | "--fixed-stream-overflow"
                        )),
                    b' ',
                );
                if mode == "--fixed-stream-exact" {
                    let stdout = io::stdout();
                    let mut output = stdout.lock();
                    for chunk in data.chunks(1024) {
                        output.write_all(chunk)?;
                    }
                } else {
                    io::stdout().lock().write_all(&data)?;
                }
                if mode == "--fixed-stream-stderr" {
                    io::stderr()
                        .lock()
                        .write_all(b"synthetic streaming failure")?;
                }
                if matches!(mode, "--fixed-stream-overflow" | "--fixed-stream-stderr") {
                    // Keep the fixed producer alive until the collector stops it.
                    // This is not an extension of the invocation deadline.
                    std::thread::sleep(Duration::from_secs(15));
                }
            }
            "--fixed-stderr" => io::stderr().lock().write_all(b"synthetic failure")?,
            "--fixed-stderr-with-summary" => {
                io::stdout().lock().write_all(SYNTHETIC)?;
                io::stderr().lock().write_all(b"synthetic failure")?;
            }
            "--fixed-invalid-schema" => {
                io::stdout().lock().write_all(br#"{"raw":"unexpected"}"#)?
            }
            "--fixed-malformed" => io::stdout().lock().write_all(br#"{"captured_unix_ms":"#)?,
            "--fixed-failure" => std::process::exit(2),
            "--fixed-stall" => std::thread::sleep(Duration::from_secs(15)),
            _ => return Err("unknown fixed probe mode".into()),
        }
        Ok(())
    }

    fn observer(child: &Child) -> io::Result<OwnedFd> {
        let pid = i32::try_from(child.id())
            .ok()
            .and_then(Pid::from_raw)
            .ok_or_else(|| io::Error::other("invalid fixture pid"))?;
        Ok(pidfd_open(pid, PidfdFlags::empty())?)
    }

    fn assert_reaped(fd: OwnedFd) -> Result<()> {
        // Independent non-consuming observation, after the sole owner has
        // returned. ECHILD means this parent cannot wait the child again.
        if !matches!(
            waitid(
                WaitId::PidFd(fd.as_fd()),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
            ),
            Err(Errno::CHILD)
        ) {
            return Err("fixture child still waitable".into());
        }
        Ok(())
    }

    fn new_session() -> Result<(LocalSummarySession, LocalGrant)> {
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = session
            .issue_local_grant(Duration::from_secs(10))
            .map_err(|e| format!("grant: {e:?}"))?;
        Ok((session, grant))
    }

    fn execute(
        session: &LocalSummarySession,
        grant: &LocalGrant,
        cancel: &Cancellation,
        mode: Mode,
    ) -> Result<InvocationResult> {
        let permit = session
            .admit_isolated_fixture(grant, REQUEST, cancel)
            .map_err(|e| format!("admission: {e:?}"))?;
        permit
            .checkpoint()
            .map_err(|e| format!("pre-spawn: {e:?}"))?;
        let child = spawn(mode)?;
        // Even an observer failure must not discard the fresh child.
        let fd = observer(&child);
        let result = permit.run_child(child);
        assert_reaped(fd?)?;
        Ok(result)
    }

    fn completed() -> Result<()> {
        let (session, grant) = new_session()?;
        let cancel = Cancellation::default();
        let bytes = execute(&session, &grant, &cancel, Mode::Sample)?
            .map_err(|e| format!("sample: {e:?}"))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if value["cpu_percent"]["availability"] != "Available"
            || value["memory_bytes"]["availability"] != "Available"
        {
            return Err("fixed sample unavailable".into());
        }
        println!(
            "PROCESS_PROBE_SAMPLE_PASS bytes={} reaped=true authorized=true pinned_self=true",
            bytes.len()
        );
        let exact = execute(&session, &grant, &cancel, Mode::Exact)?
            .map_err(|e| format!("exact limit: {e:?}"))?;
        let expected: serde_json::Value = serde_json::from_slice(SYNTHETIC)?;
        let actual: serde_json::Value = serde_json::from_slice(&exact)?;
        assert_eq!(actual, expected);
        println!(
            "PROCESS_PROBE_EXACT_LIMIT_PASS input_bytes={} normalized_bytes={} reaped=true",
            MAX_RESULT_BYTES,
            exact.len()
        );
        Ok(())
    }

    fn rejected(mode: Mode, reason: InvocationError) -> Result<()> {
        let (session, grant) = new_session()?;
        let cancel = Cancellation::default();
        assert_eq!(execute(&session, &grant, &cancel, mode)?, Err(reason));
        println!("PROCESS_PROBE_REJECTED_PASS reason={reason:?} reaped=true");
        Ok(())
    }

    fn interrupted(revoke: bool) -> Result<()> {
        let (session, grant) = new_session()?;
        let cancel = Cancellation::default();
        let permit = session
            .admit_isolated_fixture(&grant, REQUEST, &cancel)
            .map_err(|e| format!("admission: {e:?}"))?;
        permit
            .checkpoint()
            .map_err(|e| format!("pre-spawn: {e:?}"))?;
        let child = spawn(Mode::Stall)?;
        let fd = observer(&child);
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(60));
                if revoke {
                    assert!(session.revoke().is_ok());
                } else {
                    cancel.cancel();
                }
            });
            permit.run_child(child)
        });
        assert_reaped(fd?)?;
        if revoke {
            assert_eq!(result, Err(InvocationError::Denied));
            assert!(matches!(
                session.admit_isolated_fixture(&grant, REQUEST, &cancel),
                Err(InvocationError::Denied)
            ));
            println!("PROCESS_PROBE_REVOCATION_PASS reaped=true later_admission_denied=true");
        } else {
            assert_eq!(result, Err(InvocationError::CancelledInFlight));
            println!("PROCESS_PROBE_CANCEL_PASS reaped=true");
        }
        Ok(())
    }

    pub(super) fn main() -> Result<()> {
        let mut args = std::env::args().skip(1);
        match (args.next(), args.next()) {
            (Some(mode), None) => worker(&mode),
            (None, None) => {
                completed()?;
                rejected(Mode::Overflow, InvocationError::OutputLimit)?;
                rejected(Mode::Stderr, InvocationError::WorkerStderr)?;
                rejected(Mode::Failure, InvocationError::WorkerFailed)?;
                rejected(Mode::Stall, InvocationError::DeadlineInFlight)?;
                interrupted(false)?;
                interrupted(true)?;
                println!("PROCESS_PROBE_PASS cases=8 direct_child_only=true owner_finalized=true");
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
