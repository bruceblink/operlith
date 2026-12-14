//! Read-only identity verification for an already-owned direct-child pidfd.
//! A successful kernel creation/open is still the provenance requirement.
//! This is not a constructor from an untrusted PID, raw fd number, or journal.
use rustix::{
    fs::{FileType, Mode, OFlags, PROC_SUPER_MAGIC, fstat, fstatfs, open, openat},
    io::{FdFlags, fcntl_getfd},
    process::{WaitId, WaitIdOptions, waitid},
};
use std::{
    fs::File,
    io::{self, Read},
    os::fd::{AsFd, AsRawFd, OwnedFd},
};

const MAX_FDINFO_BYTES: usize = 4096;

fn invalid_identity() -> io::Error {
    io::Error::other("direct child pidfd identity unconfirmed")
}

// The existing trusted procfs/current PID namespace precondition remains.
// Refuse nested namespace translations rather than guessing which PID is
// represented by the descriptor. Unknown unrelated fdinfo fields are allowed.
fn matches_identity(bytes: &[u8], expected: u32) -> bool {
    if expected == 0
        || expected > i32::MAX as u32
        || bytes.len() > MAX_FDINFO_BYTES
        || !bytes.ends_with(b"\n")
    {
        return false;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut pid = None;
    let mut namespace_pid = None;
    for line in text.split_terminator('\n') {
        let (slot, value) = if let Some(value) = line.strip_prefix("Pid:") {
            (&mut pid, value)
        } else if let Some(value) = line.strip_prefix("NSpid:") {
            (&mut namespace_pid, value)
        } else {
            continue;
        };
        if slot.is_some() {
            return false;
        }
        let value = value.trim_matches([' ', '\t']);
        if value.is_empty()
            || value.starts_with('0')
            || !value.bytes().all(|byte| byte.is_ascii_digit())
        {
            return false;
        }
        let Ok(parsed) = value.parse::<u32>() else {
            return false;
        };
        if parsed != expected {
            return false;
        }
        *slot = Some(parsed);
    }
    pid == Some(expected) && namespace_pid == Some(expected)
}

/// Verify an owned descriptor before any consumption or signal. Reading
/// fdinfo alone is not a proof of parentage: WNOWAIT must also succeed.
/// The trusted caller owns the child exclusively, prevents concurrent
/// waits, and retains the descriptor throughout the observation.
pub(super) fn verify(fd: &OwnedFd, expected: u32) -> io::Result<()> {
    if !fcntl_getfd(fd)?.contains(FdFlags::CLOEXEC) {
        return Err(invalid_identity());
    }
    let dir = open(
        "/proc/thread-self/fdinfo",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    if fstatfs(&dir)?.f_type != PROC_SUPER_MAGIC {
        return Err(invalid_identity());
    }
    let info = openat(
        &dir,
        fd.as_raw_fd().to_string(),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )?;
    if fstatfs(&info)?.f_type != PROC_SUPER_MAGIC
        || FileType::from_raw_mode(fstat(&info)?.st_mode) != FileType::RegularFile
    {
        return Err(invalid_identity());
    }
    let mut bytes = Vec::new();
    File::from(info)
        .take((MAX_FDINFO_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if !matches_identity(&bytes, expected) {
        return Err(invalid_identity());
    }
    waitid(
        WaitId::PidFd(fd.as_fd()),
        WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
