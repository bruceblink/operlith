//! Linux-only local journal persistence candidate. The caller supplies an
//! existing private directory with trusted ancestors, and independently
//! trusted checkpoint bytes on recovery. No live scope or signal authority.
//! Advisory locking only excludes cooperating writers on the same directory
//! inode. Same-UID malicious writers and directory replacement are outside
//! this contract; neither a valid journal nor a successful fsync proves
//! kernel identity, reclamation or permission to execute.
use super::{JournalError, MAX_JOURNAL_BYTES, ScopeEvent, ScopeIdentity, ScopeJournal};
use rustix::{
    fs::{self, AtFlags, FileType, FlockOperation, Mode, OFlags, RenameFlags},
    io::Errno,
    process::geteuid,
};
use std::{
    fs::File,
    io::{self, Read, Write},
    num::NonZeroU64,
    os::fd::{AsFd, OwnedFd},
    path::Path,
};

pub mod checkpoint;

const COMMITTED: &str = "scope-journal.jsonl";
const PENDING: &str = "scope-journal.next";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    Locked,
    UnsafeDirectory,
    UnsafeFile,
    AlreadyExists,
    MissingJournal,
    PendingWrite,
    CheckpointMismatch,
    ChangedOnDisk,
    NeedsReconciliation,
    Journal(JournalError),
    Io(io::ErrorKind),
}

impl From<JournalError> for StoreError {
    fn from(value: JournalError) -> Self {
        Self::Journal(value)
    }
}

impl From<io::Error> for StoreError {
    fn from(value: io::Error) -> Self {
        Self::Io(value.kind())
    }
}

impl From<Errno> for StoreError {
    fn from(value: Errno) -> Self {
        io::Error::from(value).into()
    }
}

/// Read-only recovery evidence, not a permission or a promotion decision.
/// Incomplete or malformed pending bytes may be retained for examination.
/// No API automatically deletes or promotes a pending file.
#[derive(Debug, Eq, PartialEq)]
pub struct RecoveryFiles {
    pub committed: Option<Vec<u8>>,
    pub pending: Option<Vec<u8>>,
}

/// A single cooperating writer holding a nonblocking exclusive flock on
/// the original directory handle. File operations use only fixed names
/// relative to this handle. Directory ancestors must be trusted.
pub struct JournalStore {
    dir: OwnedFd,
    journal: ScopeJournal,
    committed: Vec<u8>,
    blocked: bool,
}

impl JournalStore {
    /// Create the first record in an existing mode-0700 private directory.
    /// Never overwrite a previous record or an interrupted write.
    pub fn initialize(
        directory: &Path,
        identity: ScopeIdentity,
        owner_epoch: NonZeroU64,
    ) -> Result<Self, StoreError> {
        let dir = lock_directory(directory)?;
        if present(&dir, PENDING)? {
            return Err(StoreError::PendingWrite);
        }
        if present(&dir, COMMITTED)? {
            return Err(StoreError::AlreadyExists);
        }
        let journal = ScopeJournal::prepare(identity, owner_epoch)?;
        let committed = journal.encode()?;
        persist(&dir, &committed, true, |_| Ok(()))?;
        Ok(Self {
            dir,
            journal,
            committed,
            blocked: false,
        })
    }

    /// Open committed canonical history and require a complete independently
    /// trusted canonical prefix. This detects rollback below that checkpoint
    /// and divergence from it, not rollback of an unanchored suffix or a
    /// forged extension. A pending file always blocks writable recovery.
    /// The replayed model requires a fresh recovery claim before append.
    pub fn reopen(
        directory: &Path,
        identity: ScopeIdentity,
        trusted_checkpoint: &[u8],
    ) -> Result<Self, StoreError> {
        let dir = lock_directory(directory)?;
        if present(&dir, PENDING)? {
            return Err(StoreError::PendingWrite);
        }
        let committed = read_slot(&dir, COMMITTED)?.ok_or(StoreError::MissingJournal)?;
        let journal = canonical(&committed, identity)?;
        canonical(trusted_checkpoint, identity)?;
        if !committed.starts_with(trusted_checkpoint) {
            return Err(StoreError::CheckpointMismatch);
        }
        Ok(Self {
            dir,
            journal,
            committed,
            blocked: false,
        })
    }

    /// Acquire the same lock and read both bounded files without changing
    /// either. Missing, partial or invalid contents are not auto-repaired.
    pub fn inspect(directory: &Path) -> Result<RecoveryFiles, StoreError> {
        let dir = lock_directory(directory)?;
        Ok(RecoveryFiles {
            committed: read_slot(&dir, COMMITTED)?,
            pending: read_slot(&dir, PENDING)?,
        })
    }

    pub fn journal(&self) -> &ScopeJournal {
        &self.journal
    }

    /// The last bytes returned after successful file and directory sync,
    /// or read during reopen. Storing a trusted copy independently is the
    /// caller's responsibility. A blocked writer may not report a new commit.
    pub fn checkpoint_bytes(&self) -> &[u8] {
        &self.committed
    }

    pub fn needs_reconciliation(&self) -> bool {
        self.blocked
    }

    /// Compare and append a model event, then persist the complete bounded
    /// snapshot before updating the in-memory state. An observed I/O or
    /// disk-state failure permanently blocks this writer; it never retries
    /// an ambiguous commit or deletes evidence of an interrupted write.
    pub fn append(
        &mut self,
        expected_identity: ScopeIdentity,
        expected_epoch: NonZeroU64,
        expected_revision: NonZeroU64,
        event: ScopeEvent,
    ) -> Result<(), StoreError> {
        self.append_with(
            expected_identity,
            expected_epoch,
            expected_revision,
            event,
            |_| Ok(()),
        )
    }

    fn append_with(
        &mut self,
        expected_identity: ScopeIdentity,
        expected_epoch: NonZeroU64,
        expected_revision: NonZeroU64,
        event: ScopeEvent,
        phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        if self.blocked {
            return Err(StoreError::NeedsReconciliation);
        }
        let mut candidate = self.journal.clone();
        candidate.append(expected_identity, expected_epoch, expected_revision, event)?;
        let bytes = candidate.encode()?;
        let result = (|| {
            if present(&self.dir, PENDING)? {
                return Err(StoreError::PendingWrite);
            }
            if read_slot(&self.dir, COMMITTED)?.as_deref() != Some(self.committed.as_slice()) {
                return Err(StoreError::ChangedOnDisk);
            }
            persist(&self.dir, &bytes, false, phase)
        })();
        if let Err(error) = result {
            self.blocked = true;
            return Err(error);
        }
        self.committed = bytes;
        self.journal = candidate;
        Ok(())
    }
}

fn canonical(bytes: &[u8], identity: ScopeIdentity) -> Result<ScopeJournal, StoreError> {
    let journal = ScopeJournal::decode(bytes, identity)?;
    if journal.encode()? != bytes {
        return Err(JournalError::InvalidEncoding.into());
    }
    Ok(journal)
}

fn lock_directory(path: &Path) -> Result<OwnedFd, StoreError> {
    let dir = fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| match error {
        Errno::LOOP | Errno::NOTDIR => StoreError::UnsafeDirectory,
        _ => error.into(),
    })?;
    let stat = fs::fstat(&dir)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory
        || stat.st_uid != geteuid().as_raw()
        || stat.st_mode & 0o7777 != 0o700
    {
        return Err(StoreError::UnsafeDirectory);
    }
    fs::flock(&dir, FlockOperation::NonBlockingLockExclusive).map_err(|error| {
        if error == Errno::WOULDBLOCK {
            StoreError::Locked
        } else {
            error.into()
        }
    })?;
    Ok(dir)
}

fn present(dir: &impl AsFd, name: &str) -> Result<bool, StoreError> {
    match fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn check_file(dir: &impl AsFd, file: &impl AsFd) -> Result<(), StoreError> {
    let stat = fs::fstat(file)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_uid != geteuid().as_raw()
        || stat.st_mode & 0o7777 != 0o600
        || stat.st_nlink != 1
        || stat.st_dev != fs::fstat(dir)?.st_dev
    {
        return Err(StoreError::UnsafeFile);
    }
    Ok(())
}

fn read_slot(dir: &impl AsFd, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
    read_bounded_slot(dir, name, MAX_JOURNAL_BYTES)
}

fn read_bounded_slot(
    dir: &impl AsFd,
    name: &str,
    limit: usize,
) -> Result<Option<Vec<u8>>, StoreError> {
    let fd = match fs::openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(None),
        Err(Errno::LOOP) => return Err(StoreError::UnsafeFile),
        Err(error) => return Err(error.into()),
    };
    check_file(dir, &fd)?;
    let mut bytes = Vec::new();
    File::from(fd)
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(JournalError::LimitExceeded.into());
    }
    Ok(Some(bytes))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PersistPhase {
    Created,
    Written,
    FileSynced,
    Renamed,
    DirectorySynced,
}

fn persist(
    dir: &impl AsFd,
    bytes: &[u8],
    initial: bool,
    phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    persist_slots(dir, COMMITTED, PENDING, bytes, initial, phase)
}

fn persist_slots(
    dir: &impl AsFd,
    committed: &'static str,
    pending: &'static str,
    bytes: &[u8],
    initial: bool,
    mut phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let fd = fs::openat(
        dir,
        pending,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(|error| {
        if error == Errno::EXIST {
            StoreError::PendingWrite
        } else {
            error.into()
        }
    })?;
    check_file(dir, &fd)?;
    phase(PersistPhase::Created)?;
    let mut file = File::from(fd);
    file.write_all(bytes)?;
    phase(PersistPhase::Written)?;
    file.sync_all()?;
    phase(PersistPhase::FileSynced)?;
    if initial {
        fs::renameat_with(dir, pending, dir, committed, RenameFlags::NOREPLACE)?;
    } else {
        fs::renameat(dir, pending, dir, committed)?;
    }
    phase(PersistPhase::Renamed)?;
    fs::fsync(dir)?;
    phase(PersistPhase::DirectorySynced)?;
    Ok(())
}

#[cfg(test)]
mod tests;
