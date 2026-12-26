//! Explicit trusted-local checkpoint authority candidate, separate from the
//! journal writer. Authentication is not freshness: a valid old envelope is
//! replayable unless a separately trusted minimum history is available.
//! This module does not create, store or obtain the caller's secret key.
//! Signing a snapshot is an explicit trust decision; never sign an
//! unverified recovered suffix or use a checkpoint as kernel authority.
use super::{
    MAX_JOURNAL_BYTES, ScopeIdentity, StoreError, canonical, lock_directory, persist_slots,
    present, read_bounded_slot,
};
use crate::summary::scope_recovery::{JournalError, ScopeJournal};
use hmac::{Hmac, Mac};
use rustix::fs;
use sha2::Sha256;
use std::{num::NonZeroU64, os::fd::OwnedFd, path::Path};

pub mod coordination;
pub mod evidence;
pub mod recovery;

const MAGIC: &[u8; 8] = b"RMGJCP01";
const DOMAIN: &[u8] = b"operlith.system.summary.checkpoint.v1\0";
const TAG_LEN: usize = 32;
const HEADER_LEN: usize = MAGIC.len() + 4;
pub const MAX_CHECKPOINT_BYTES: usize = HEADER_LEN + MAX_JOURNAL_BYTES + TAG_LEN;
const ANCHOR: &str = "scope-checkpoint.auth";
const PENDING_ANCHOR: &str = "scope-checkpoint.next";

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckpointError {
    InvalidEnvelope,
    AuthenticationFailed,
    InvalidKey,
    Journal(StoreError),
    NotAnExtension,
    SameDirectory,
    NeedsReconciliation,
}

impl From<StoreError> for CheckpointError {
    fn from(error: StoreError) -> Self {
        Self::Journal(error)
    }
}

impl From<rustix::io::Errno> for CheckpointError {
    fn from(error: rustix::io::Errno) -> Self {
        Self::Journal(error.into())
    }
}

fn mac(key: &[u8; 32]) -> Result<HmacSha256, CheckpointError> {
    if *key == [0; 32] {
        return Err(CheckpointError::InvalidKey);
    }
    let mut mac = HmacSha256::new_from_slice(key).map_err(|_| CheckpointError::InvalidKey)?;
    mac.update(DOMAIN);
    Ok(mac)
}

/// A verified envelope bound to the exact expected scope identity and
/// caller-supplied key. It proves integrity of bytes, not live ownership,
/// current freshness, reclamation, or permission to execute. No Debug/Clone
/// implementation is provided; the key is not retained in this object.
pub struct VerifiedCheckpoint {
    envelope: Vec<u8>,
    history: Vec<u8>,
    journal: ScopeJournal,
}

impl VerifiedCheckpoint {
    pub fn history(&self) -> &[u8] {
        &self.history
    }
    pub fn envelope(&self) -> &[u8] {
        &self.envelope
    }
    pub fn identity(&self) -> ScopeIdentity {
        self.journal.identity()
    }
    pub fn revision(&self) -> NonZeroU64 {
        self.journal.revision()
    }
    pub fn owner_epoch(&self) -> NonZeroU64 {
        self.journal.owner_epoch()
    }

    /// The caller must separately establish that the minimum is trustworthy
    /// and current. A valid but stale minimum cannot detect later rollback.
    pub fn require_at_least(&self, minimum: &Self) -> Result<(), CheckpointError> {
        if self.identity() != minimum.identity() || !self.history.starts_with(&minimum.history) {
            return Err(CheckpointError::NotAnExtension);
        }
        Ok(())
    }
}

/// Explicitly authenticate caller-approved canonical history. This is not a
/// function for blessing whatever happens to be present in a journal file.
pub fn seal_confirmed(
    key: &[u8; 32],
    identity: ScopeIdentity,
    confirmed: &[u8],
) -> Result<VerifiedCheckpoint, CheckpointError> {
    canonical(confirmed, identity)?;
    let len = u32::try_from(confirmed.len()).map_err(|_| CheckpointError::InvalidEnvelope)?;
    let mut envelope = Vec::with_capacity(HEADER_LEN + confirmed.len() + TAG_LEN);
    envelope.extend_from_slice(MAGIC);
    envelope.extend_from_slice(&len.to_be_bytes());
    envelope.extend_from_slice(confirmed);
    let mut mac = mac(key)?;
    mac.update(&envelope);
    envelope.extend_from_slice(&mac.finalize().into_bytes());
    verify(key, identity, &envelope)
}

/// Verify the bounded binary envelope before parsing the embedded journal.
/// Uses the library's constant-time MAC verification; no raw tag equality.
pub fn verify(
    key: &[u8; 32],
    identity: ScopeIdentity,
    envelope: &[u8],
) -> Result<VerifiedCheckpoint, CheckpointError> {
    if envelope.len() > MAX_CHECKPOINT_BYTES
        || envelope.len() < HEADER_LEN + TAG_LEN
        || !envelope.starts_with(MAGIC)
    {
        return Err(CheckpointError::InvalidEnvelope);
    }
    let length: [u8; 4] = envelope[MAGIC.len()..HEADER_LEN]
        .try_into()
        .map_err(|_| CheckpointError::InvalidEnvelope)?;
    let len = u32::from_be_bytes(length) as usize;
    if len > MAX_JOURNAL_BYTES || envelope.len() != HEADER_LEN + len + TAG_LEN {
        return Err(CheckpointError::InvalidEnvelope);
    }
    let end = HEADER_LEN + len;
    let mut mac = mac(key)?;
    mac.update(&envelope[..end]);
    mac.verify_slice(&envelope[end..])
        .map_err(|_| CheckpointError::AuthenticationFailed)?;
    let history = &envelope[HEADER_LEN..end];
    let journal = canonical(history, identity)?;
    Ok(VerifiedCheckpoint {
        envelope: envelope.to_vec(),
        history: history.to_vec(),
        journal,
    })
}

/// Holds an independent private-directory advisory lock and a borrowed
/// external key. The directory must not be the journal directory. Distinct
/// directory inodes do not imply independent physical storage or protection
/// from same-UID adversaries; deployment must establish the trust boundary.
pub struct CheckpointStore<'a> {
    dir: OwnedFd,
    key: &'a [u8; 32],
    confirmed: VerifiedCheckpoint,
    blocked: bool,
}

fn independent_directory(path: &Path, journal_dir: &Path) -> Result<OwnedFd, CheckpointError> {
    // Open the journal directory without taking its lock. The caller may
    // hold a JournalStore writer. Both directory ancestors must be trusted.
    let journal = fs::open(
        journal_dir,
        fs::OFlags::RDONLY | fs::OFlags::DIRECTORY | fs::OFlags::NOFOLLOW | fs::OFlags::CLOEXEC,
        fs::Mode::empty(),
    )?;
    let candidate = fs::open(
        path,
        fs::OFlags::RDONLY | fs::OFlags::DIRECTORY | fs::OFlags::NOFOLLOW | fs::OFlags::CLOEXEC,
        fs::Mode::empty(),
    )?;
    let j = fs::fstat(&journal)?;
    let c = fs::fstat(&candidate)?;
    if (j.st_dev, j.st_ino) == (c.st_dev, c.st_ino) {
        return Err(CheckpointError::SameDirectory);
    }
    let dir = lock_directory(path)?;
    let locked = fs::fstat(&dir)?;
    if (locked.st_dev, locked.st_ino) != (c.st_dev, c.st_ino) {
        return Err(StoreError::UnsafeDirectory.into());
    }
    Ok(dir)
}

impl<'a> CheckpointStore<'a> {
    pub fn initialize(
        path: &Path,
        journal_dir: &Path,
        key: &'a [u8; 32],
        identity: ScopeIdentity,
        confirmed: &[u8],
    ) -> Result<Self, CheckpointError> {
        let dir = independent_directory(path, journal_dir)?;
        if present(&dir, PENDING_ANCHOR)? {
            return Err(StoreError::PendingWrite.into());
        }
        if present(&dir, ANCHOR)? {
            return Err(StoreError::AlreadyExists.into());
        }
        let confirmed = seal_confirmed(key, identity, confirmed)?;
        persist_slots(
            &dir,
            ANCHOR,
            PENDING_ANCHOR,
            confirmed.envelope(),
            true,
            |_| Ok(()),
        )?;
        Ok(Self {
            dir,
            key,
            confirmed,
            blocked: false,
        })
    }

    /// Reopen using a minimum authenticated envelope supplied independently.
    /// The store does not establish the freshness or provenance of minimum.
    pub fn reopen(
        path: &Path,
        journal_dir: &Path,
        key: &'a [u8; 32],
        identity: ScopeIdentity,
        minimum: &[u8],
    ) -> Result<Self, CheckpointError> {
        let dir = independent_directory(path, journal_dir)?;
        if present(&dir, PENDING_ANCHOR)? {
            return Err(StoreError::PendingWrite.into());
        }
        let minimum = verify(key, identity, minimum)?;
        let bytes = read_bounded_slot(&dir, ANCHOR, MAX_CHECKPOINT_BYTES)?
            .ok_or(StoreError::MissingJournal)?;
        let confirmed = verify(key, identity, &bytes)?;
        confirmed.require_at_least(&minimum)?;
        Ok(Self {
            dir,
            key,
            confirmed,
            blocked: false,
        })
    }

    pub fn confirmed(&self) -> &VerifiedCheckpoint {
        &self.confirmed
    }
    pub fn needs_reconciliation(&self) -> bool {
        self.blocked
    }

    /// Advance only on explicit approval of an exact canonical extension.
    /// Equal history is a no-op, but still checks disk consistency. A disk
    /// or write error permanently blocks this instance; never auto-retry.
    pub fn advance_confirmed(&mut self, history: &[u8]) -> Result<(), CheckpointError> {
        self.advance_with(history, |_| Ok(()))
    }

    fn advance_with(
        &mut self,
        history: &[u8],
        phase: impl FnMut(super::PersistPhase) -> Result<(), StoreError>,
    ) -> Result<(), CheckpointError> {
        if self.blocked {
            return Err(CheckpointError::NeedsReconciliation);
        }
        let next = seal_confirmed(self.key, self.confirmed.identity(), history)?;
        next.require_at_least(&self.confirmed)?;
        let result = (|| {
            if present(&self.dir, PENDING_ANCHOR)? {
                return Err(StoreError::PendingWrite);
            }
            if read_bounded_slot(&self.dir, ANCHOR, MAX_CHECKPOINT_BYTES)?.as_deref()
                != Some(self.confirmed.envelope())
            {
                return Err(StoreError::ChangedOnDisk);
            }
            if next.history() != self.confirmed.history() {
                persist_slots(
                    &self.dir,
                    ANCHOR,
                    PENDING_ANCHOR,
                    next.envelope(),
                    false,
                    phase,
                )?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.blocked = true;
            return Err(error.into());
        }
        self.confirmed = next;
        Ok(())
    }
}

impl super::JournalStore {
    /// Verify both the stored journal's canonical prefix and the supplied
    /// checkpoint's scope. Authentication of the checkpoint was performed
    /// by its caller; freshness is still external.
    pub fn reopen_authenticated(
        directory: &Path,
        identity: ScopeIdentity,
        checkpoint: &VerifiedCheckpoint,
    ) -> Result<Self, StoreError> {
        if identity != checkpoint.identity() {
            return Err(StoreError::Journal(JournalError::IdentityMismatch));
        }
        Self::reopen(directory, identity, checkpoint.history())
    }
}

/// Relationship of the committed file to independently authenticated history.
/// Even a matching file is not proof that the kernel scope has been reclaimed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommittedRelation {
    Missing,
    Invalid,
    BeforeCheckpoint,
    Diverged,
    MatchesCheckpoint,
    UnanchoredExtension,
}

/// Relationship of the pending file to the observed committed record.
/// A complete single append is only an unconfirmed observation, never a
/// promotion decision or proof that the corresponding event occurred.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PendingRelation {
    Absent,
    Invalid,
    NoComparableCommitted,
    NotSingleAppend,
    SingleUnconfirmedAppend,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryAssessment {
    pub committed: CommittedRelation,
    pub pending: PendingRelation,
}

impl super::JournalStore {
    /// Take a bounded read-only snapshot under the existing directory lock.
    /// Classify exact canonical history against the authenticated anchor.
    /// No writes, promotion, deletion, recovery claim or result publication.
    /// The caller must not treat these classifications as execution authority.
    pub fn assess_authenticated(
        directory: &Path,
        checkpoint: &VerifiedCheckpoint,
    ) -> Result<RecoveryAssessment, StoreError> {
        let files = Self::inspect(directory)?;
        Ok(assess_files(&files, checkpoint))
    }
}

fn assess_files(
    files: &super::RecoveryFiles,
    checkpoint: &VerifiedCheckpoint,
) -> RecoveryAssessment {
    use CommittedRelation as C;
    use PendingRelation as P;
    let identity = checkpoint.identity();
    let committed = match &files.committed {
        None => C::Missing,
        Some(bytes) if canonical(bytes, identity).is_err() => C::Invalid,
        Some(bytes) if bytes == checkpoint.history() => C::MatchesCheckpoint,
        Some(bytes) if bytes.starts_with(checkpoint.history()) => C::UnanchoredExtension,
        Some(bytes) if checkpoint.history().starts_with(bytes) => C::BeforeCheckpoint,
        Some(_) => C::Diverged,
    };
    let pending = match &files.pending {
        None => P::Absent,
        Some(bytes) if canonical(bytes, identity).is_err() => P::Invalid,
        Some(bytes) if matches!(committed, C::MatchesCheckpoint | C::UnanchoredExtension) => {
            if let Some(previous) = files.committed.as_ref()
                && bytes.starts_with(previous)
                && canonical(previous, identity)
                    .ok()
                    .and_then(|journal| journal.revision().get().checked_add(1))
                    == canonical(bytes, identity)
                        .ok()
                        .map(|journal| journal.revision().get())
            {
                P::SingleUnconfirmedAppend
            } else {
                P::NotSingleAppend
            }
        }
        Some(_) => P::NoComparableCommitted,
    };
    RecoveryAssessment { committed, pending }
}

#[cfg(test)]
mod tests;
