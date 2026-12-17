//! Fixed post-clone operations: raw syscalls only, no allocator.
use super::*;

// The only argv values the post-clone test fixture can select.
// No request data or arbitrary command can enter the sealed exec path.
#[derive(Clone, Copy, Debug)]
pub(super) enum SampleMode {
    Summary,
    AuditFds,
    Exact,
    Overflow,
    StreamOverflow,
    StreamStderr,
    StreamExact,
    Stderr,
    StderrWithSummary,
    Failure,
    InvalidSchema,
    Malformed,
}

impl SampleMode {
    fn arg(self) -> &'static std::ffi::CStr {
        match self {
            Self::Summary => c"--fixed-sample",
            Self::AuditFds => c"--fixed-sample-fd-audit",
            Self::Exact => c"--fixed-exact",
            Self::Overflow => c"--fixed-overflow",
            Self::StreamOverflow => c"--fixed-stream-overflow",
            Self::StreamStderr => c"--fixed-stream-stderr",
            Self::StreamExact => c"--fixed-stream-exact",
            Self::Stderr => c"--fixed-stderr",
            Self::StderrWithSummary => c"--fixed-stderr-with-summary",
            Self::Failure => c"--fixed-failure",
            Self::InvalidSchema => c"--fixed-invalid-schema",
            Self::Malformed => c"--fixed-malformed",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Payload {
    Fixed {
        hold_after_start: bool,
    },
    Sample {
        executable: RawFd,
        stderr: RawFd,
        mode: SampleMode,
    },
}

pub(super) fn close_ranges(keep: &mut [RawFd]) -> TestResult<[(u32, u32); 6]> {
    if !(4..=5).contains(&keep.len()) {
        return Err("invalid fixture descriptor count".into());
    }
    keep.sort_unstable();
    if keep[0] < 3 || keep.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("fixture pipe descriptors not distinct above stdio".into());
    }
    let mut ranges = [(1, 0); 6];
    let mut start = 0;
    for (index, fd) in keep.iter().copied().enumerate() {
        let fd = u32::try_from(fd)?;
        if start < fd {
            ranges[index] = (start, fd - 1);
        }
        start = fd + 1;
    }
    ranges[keep.len()] = (start, u32::MAX);
    Ok(ranges)
}

pub(super) fn child_body(
    ranges: [(u32, u32); 6],
    gate: RawFd,
    ready: RawFd,
    output: RawFd,
    scope: RawFd,
    payload: Payload,
) -> ! {
    // SAFETY: fork-like clone3 returns into this fixed code in the child.
    // All ranges and raw handles were prepared in the parent; only raw
    // syscalls and fixed-size stack data are used before _exit.
    unsafe {
        for (start, end) in ranges {
            if start <= end && libc::syscall(libc::SYS_close_range, start, end, 0u32) != 0 {
                libc::_exit(81);
            }
        }
        if libc::fcntl(scope, libc::F_GETFD) != -1
            || libc::write(ready, b"R".as_ptr().cast(), 1) != 1
        {
            libc::_exit(82);
        }
        let mut item = libc::pollfd {
            fd: gate,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut marker = 0u8;
        if libc::poll(&mut item, 1, 3000) != 1
            || libc::read(gate, (&mut marker as *mut u8).cast(), 1) != 1
            || marker != b'G'
        {
            libc::_exit(83);
        }
        libc::close(gate);
        // Separate proof of crossing the start gate. The parent verifies
        // this marker independently of the capability result.
        if libc::write(ready, b"S".as_ptr().cast(), 1) != 1 {
            libc::_exit(85);
        }
        libc::close(ready);
        // A separate fixed negative fixture stays alive after the start
        // marker until the retained owner stops it. No new command input.
        if matches!(
            payload,
            Payload::Fixed {
                hold_after_start: true
            }
        ) {
            let mut item = libc::pollfd {
                fd: -1,
                events: 0,
                revents: 0,
            };
            libc::poll(&mut item, 1, 3000);
            libc::_exit(86);
        }
        if let Payload::Sample {
            executable,
            stderr,
            mode,
        } = payload
        {
            if libc::dup2(output, 1) != 1 || libc::dup2(stderr, 2) != 2 {
                libc::_exit(87);
            }
            // Only the previously pinned executable is admissible. No
            // request-derived argv, environment, or pathname survives.
            let argv = [
                c"system_summary_process_probe".as_ptr(),
                mode.arg().as_ptr(),
                std::ptr::null(),
            ];
            let envp: [*const libc::c_char; 1] = [std::ptr::null()];
            libc::syscall(
                libc::SYS_execveat,
                executable,
                c"".as_ptr(),
                argv.as_ptr(),
                envp.as_ptr(),
                libc::AT_EMPTY_PATH,
            );
            libc::_exit(88);
        }
        if libc::write(output, DATA.as_ptr().cast(), DATA.len()) != DATA.len() as isize {
            libc::_exit(84);
        }
        libc::_exit(0);
    }
}
