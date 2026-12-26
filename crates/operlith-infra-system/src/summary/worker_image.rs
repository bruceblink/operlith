//! Trusted-local Linux worker image preparation. No process creation,
//! request-selected path, launch permission, signature or release authority.
use rustix::{
    fs::{self, FileType, MemfdFlags, Mode, OFlags, PROC_SUPER_MAGIC, SealFlags, Stat},
    io::{FdFlags, fcntl_getfd},
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd},
};

const WORKER_NAME: &str = "operlith-system-summary-worker";
pub const MAX_WORKER_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const REQUIRED_SEALS: SealFlags = SealFlags::SEAL
    .union(SealFlags::SHRINK)
    .union(SealFlags::GROW)
    .union(SealFlags::WRITE)
    .union(SealFlags::EXEC);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerImageError {
    InvalidDirectory,
    InvalidFile,
    SizeLimit,
    DigestMismatch,
    SourceChanged,
    Io,
    SealUnavailable,
}

// Owned and non-cloneable: callers must retain this exact object, never
// reopen the installation pathname after verifying it.
pub struct SealedWorkerImage {
    fd: OwnedFd,
    digest: [u8; 32],
    len: u64,
}

impl SealedWorkerImage {
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }

    pub fn byte_len(&self) -> u64 {
        self.len
    }

    /// Borrow only the sealed image; this is not executable permission.
    pub fn descriptor(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

fn directory(stat: &Stat, uid: u32) -> Result<(), WorkerImageError> {
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory
        || stat.st_uid != uid
        || stat.st_mode & 0o022 != 0
        || stat.st_ino == 0
    {
        return Err(WorkerImageError::InvalidDirectory);
    }
    Ok(())
}

fn image_size(stat: &Stat, uid: u32) -> Result<u64, WorkerImageError> {
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_uid != uid
        || stat.st_mode & 0o7022 != 0
        || stat.st_mode & 0o100 == 0
        || stat.st_nlink != 1
        || stat.st_ino == 0
    {
        return Err(WorkerImageError::InvalidFile);
    }
    let size = u64::try_from(stat.st_size).map_err(|_| WorkerImageError::SizeLimit)?;
    if size == 0 || size > MAX_WORKER_IMAGE_BYTES {
        return Err(WorkerImageError::SizeLimit);
    }
    Ok(size)
}

fn same_file(a: &Stat, b: &Stat) -> bool {
    a.st_dev == b.st_dev
        && a.st_ino == b.st_ino
        && a.st_mode == b.st_mode
        && a.st_uid == b.st_uid
        && a.st_gid == b.st_gid
        && a.st_nlink == b.st_nlink
        && a.st_size == b.st_size
        && a.st_mtime == b.st_mtime
        && a.st_mtime_nsec == b.st_mtime_nsec
        && a.st_ctime == b.st_ctime
        && a.st_ctime_nsec == b.st_ctime_nsec
}

fn open_pinned(dir: BorrowedFd<'_>, uid: u32) -> Result<(OwnedFd, Stat, u64), WorkerImageError> {
    directory(&fs::fstat(dir).map_err(|_| WorkerImageError::Io)?, uid)?;
    // Inspect a path-only descriptor first; do not open a FIFO or device
    // for reading just to discover that it is not a regular file.
    let pin = fs::openat(
        dir,
        WORKER_NAME,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| WorkerImageError::InvalidFile)?;
    let before = fs::fstat(&pin).map_err(|_| WorkerImageError::Io)?;
    let size = image_size(&before, uid)?;
    // Reopen the exact original object through trusted procfs, not the
    // mutable installation name. Fail if procfs is unavailable.
    let proc = fs::open(
        "/proc/self/fd",
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| WorkerImageError::Io)?;
    if fs::fstatfs(&proc).map_err(|_| WorkerImageError::Io)?.f_type != PROC_SUPER_MAGIC {
        return Err(WorkerImageError::Io);
    }
    let fd = fs::openat(
        &proc,
        pin.as_raw_fd().to_string(),
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| WorkerImageError::Io)?;
    if !same_file(&before, &fs::fstat(&fd).map_err(|_| WorkerImageError::Io)?) {
        return Err(WorkerImageError::SourceChanged);
    }
    Ok((fd, before, size))
}

/// Prepare a sealed image of the one fixed worker file under a retained,
/// independently trusted installation directory. The caller must know
/// the installing UID and expected digest from an independent trusted
/// release source. This function does not authenticate that source,
/// check executable dependencies, establish freshness, or grant execution.
/// Linux 6.3+ executable memfd and seals are required; no weaker fallback.
pub fn prepare_worker_image(
    dir: BorrowedFd<'_>,
    trusted_uid: u32,
    expected_sha256: [u8; 32],
) -> Result<SealedWorkerImage, WorkerImageError> {
    let (source, before, size) = open_pinned(dir, trusted_uid)?;
    let mut source = File::from(source);
    let image = fs::memfd_create(
        "operlith-system-summary-worker",
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING | MemfdFlags::EXEC,
    )
    .map_err(|_| WorkerImageError::SealUnavailable)?;
    let mut image = File::from(image);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 16 * 1024];
    let mut remaining = size;
    while remaining != 0 {
        let limit = remaining.min(buffer.len() as u64) as usize;
        let count = source
            .read(&mut buffer[..limit])
            .map_err(|_| WorkerImageError::Io)?;
        if count == 0 {
            return Err(WorkerImageError::SourceChanged);
        }
        hasher.update(&buffer[..count]);
        image
            .write_all(&buffer[..count])
            .map_err(|_| WorkerImageError::Io)?;
        remaining -= count as u64;
    }
    if source
        .read(&mut buffer[..1])
        .map_err(|_| WorkerImageError::Io)?
        != 0
        || !same_file(
            &before,
            &fs::fstat(&source).map_err(|_| WorkerImageError::Io)?,
        )
    {
        return Err(WorkerImageError::SourceChanged);
    }
    let digest: [u8; 32] = hasher.finalize().into();
    if digest != expected_sha256 {
        return Err(WorkerImageError::DigestMismatch);
    }
    fs::fchmod(&image, Mode::RUSR | Mode::XUSR).map_err(|_| WorkerImageError::SealUnavailable)?;
    fs::fcntl_add_seals(&image, REQUIRED_SEALS).map_err(|_| WorkerImageError::SealUnavailable)?;
    if !fs::fcntl_get_seals(&image)
        .map_err(|_| WorkerImageError::SealUnavailable)?
        .contains(REQUIRED_SEALS)
        || !fcntl_getfd(&image)
            .map_err(|_| WorkerImageError::SealUnavailable)?
            .contains(FdFlags::CLOEXEC)
    {
        return Err(WorkerImageError::SealUnavailable);
    }
    Ok(SealedWorkerImage {
        fd: image.into(),
        digest,
        len: size,
    })
}

#[cfg(test)]
mod tests;
