//! Narrow forward-only repair of a checkpoint commit gap. This is not a
//! general pending-file cleanup API or proof of kernel reclamation.
//! The caller must independently establish the latest confirmed target
//! and minimum history. Never obtain that approval by merely reading or
//! authenticating the potentially stale local files being repaired.
//! No new MAC is signed here; only exact externally approved bytes may be
//! installed. The journal is never rewritten, and uncertain evidence
//! outside the supported states remains in place.
use super::{
    ANCHOR, CheckpointError, MAX_CHECKPOINT_BYTES, PENDING_ANCHOR, VerifiedCheckpoint, verify,
};
use crate::summary::scope_recovery::{
    ScopeIdentity,
    store::{
        COMMITTED, PENDING, PersistPhase, StoreError, check_file, lock_directory, persist_slots,
        read_bounded_slot, read_slot,
    },
};
use rustix::fs::{self, Mode, OFlags};
use std::{fs::File, io::Read, os::fd::OwnedFd, path::Path};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepairError {
    Journal(StoreError),
    Checkpoint(CheckpointError),
    SameDirectory,
    JournalDoesNotMatchTarget,
    AnchorNotImmediatePredecessor,
    UnexpectedJournalPending,
    UnexpectedAnchorPending,
    NeedsReconciliation,
}

impl From<StoreError> for RepairError {
    fn from(error: StoreError) -> Self {
        Self::Journal(error)
    }
}

impl From<CheckpointError> for RepairError {
    fn from(error: CheckpointError) -> Self {
        Self::Checkpoint(error)
    }
}

/// What was durably observed/repaired in the two stores. This is not an
/// execution permit, an owner lease, or a resource-reclamation result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepairOutcome {
    AlreadyMatched,
    InstalledConfirmedCheckpoint,
    CompletedConfirmedPendingCheckpoint,
}

/// Hold both cooperative directory locks on the exact retained inodes.
/// Directory ancestors, file system semantics and key provenance are
/// external preconditions. A returned error after a write may mean the
/// operation happened. Reinspect under new locks and independent approval.
pub struct CheckpointRepair {
    journal_dir: OwnedFd,
    anchor_dir: OwnedFd,
    target: VerifiedCheckpoint,
    previous: VerifiedCheckpoint,
    pending_matches: bool,
    blocked: bool,
}

// Test-only admission to an actual repair persistence boundary. Not an
// externally callable recovery policy or a second production commit path.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(in crate::summary::scope_recovery) enum RepairPause {
    Created,
    Written,
    FileSynced,
    Renamed,
    DirectorySynced,
}

impl CheckpointRepair {
    /// The target must be independently confirmed, not just a local
    /// authenticated record; minimum is the independently trusted floor.
    /// Only an exact journal match and a checkpoint at target or exactly
    /// one revision behind it are admitted. A pending checkpoint is
    /// accepted only when it is byte-for-byte the confirmed next envelope.
    /// A pending journal always blocks this narrow repair path.
    pub fn open(
        journal_dir: &Path,
        anchor_dir: &Path,
        key: &[u8; 32],
        identity: ScopeIdentity,
        minimum: &[u8],
        confirmed_target: &[u8],
    ) -> Result<Self, RepairError> {
        let minimum = verify(key, identity, minimum)?;
        let target = verify(key, identity, confirmed_target)?;
        target.require_at_least(&minimum)?;
        // Both locks are nonblocking. Keep the actual handles rather than
        // reopen either path for reads, syncs or replacement.
        let journal_dir = lock_directory(journal_dir)?;
        // A same-inode alias is rejected by the lock (Locked), too.
        let anchor_dir = lock_directory(anchor_dir).map_err(CheckpointError::from)?;
        let j = fs::fstat(&journal_dir).map_err(StoreError::from)?;
        let a = fs::fstat(&anchor_dir).map_err(StoreError::from)?;
        if (j.st_dev, j.st_ino) == (a.st_dev, a.st_ino) {
            return Err(RepairError::SameDirectory);
        }
        if read_slot(&journal_dir, PENDING)?.is_some() {
            return Err(RepairError::UnexpectedJournalPending);
        }
        if read_slot(&journal_dir, COMMITTED)?.as_deref() != Some(target.history()) {
            return Err(RepairError::JournalDoesNotMatchTarget);
        }
        let prior = read_bounded_slot(&anchor_dir, ANCHOR, MAX_CHECKPOINT_BYTES)
            .map_err(CheckpointError::from)?
            .ok_or(CheckpointError::Journal(StoreError::MissingJournal))?;
        let previous = verify(key, identity, &prior)?;
        let matched = previous.envelope() == target.envelope();
        if !matched
            && (target.require_at_least(&previous).is_err()
                || previous.revision().get().checked_add(1) != Some(target.revision().get()))
        {
            return Err(RepairError::AnchorNotImmediatePredecessor);
        }
        let pending = read_bounded_slot(&anchor_dir, PENDING_ANCHOR, MAX_CHECKPOINT_BYTES)
            .map_err(CheckpointError::from)?;
        let pending_matches = match pending {
            None => false,
            Some(bytes) if !matched && bytes == target.envelope() => true,
            Some(_) => return Err(RepairError::UnexpectedAnchorPending),
        };
        Ok(Self {
            journal_dir,
            anchor_dir,
            target,
            previous,
            pending_matches,
            blocked: false,
        })
    }

    /// Recheck the exact admitted snapshots under both locks and sync the
    /// journal before any checkpoint write. Completion only acknowledges
    /// the local files; a subsequent session still requires new recovery
    /// ownership and independent kernel checks.
    pub fn complete(mut self) -> Result<RepairOutcome, RepairError> {
        self.complete_with(|_| Ok(()))
    }

    #[cfg(test)]
    pub(in crate::summary::scope_recovery) fn test_complete_paused(
        mut self,
        pause: RepairPause,
        hook: impl FnOnce() -> Result<(), StoreError>,
    ) -> Result<RepairOutcome, RepairError> {
        let target_phase = match pause {
            RepairPause::Created => PersistPhase::Created,
            RepairPause::Written => PersistPhase::Written,
            RepairPause::FileSynced => PersistPhase::FileSynced,
            RepairPause::Renamed => PersistPhase::Renamed,
            RepairPause::DirectorySynced => PersistPhase::DirectorySynced,
        };
        let mut hook = Some(hook);
        self.complete_with(|phase| {
            if phase == target_phase
                && let Some(hook) = hook.take()
            {
                return hook();
            }
            Ok(())
        })
    }

    fn complete_with(
        &mut self,
        phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
    ) -> Result<RepairOutcome, RepairError> {
        if self.blocked {
            return Err(RepairError::NeedsReconciliation);
        }
        // Single use even on failure. Never repeat a possibly completed
        // write or try to roll either file back.
        self.blocked = true;
        if read_slot(&self.journal_dir, PENDING)?.is_some() {
            return Err(RepairError::UnexpectedJournalPending);
        }
        if read_slot(&self.journal_dir, COMMITTED)?.as_deref() != Some(self.target.history()) {
            return Err(RepairError::JournalDoesNotMatchTarget);
        }
        if read_bounded_slot(&self.anchor_dir, ANCHOR, MAX_CHECKPOINT_BYTES)
            .map_err(CheckpointError::from)?
            .as_deref()
            != Some(self.previous.envelope())
        {
            return Err(CheckpointError::Journal(StoreError::ChangedOnDisk).into());
        }
        let expected_pending = self.pending_matches.then_some(self.target.envelope());
        if read_bounded_slot(&self.anchor_dir, PENDING_ANCHOR, MAX_CHECKPOINT_BYTES)
            .map_err(CheckpointError::from)?
            .as_deref()
            != expected_pending
        {
            return Err(RepairError::UnexpectedAnchorPending);
        }
        // A process may have died after rename but before directory fsync.
        // Make the exact journal snapshot durable before touching the anchor.
        sync_exact(&self.journal_dir, COMMITTED, self.target.history())?;
        fs::fsync(&self.journal_dir).map_err(StoreError::from)?;

        if self.previous.envelope() == self.target.envelope() {
            sync_exact(&self.anchor_dir, ANCHOR, self.target.envelope())
                .map_err(CheckpointError::from)?;
            fs::fsync(&self.anchor_dir).map_err(|e| CheckpointError::from(StoreError::from(e)))?;
            return Ok(RepairOutcome::AlreadyMatched);
        }
        if self.pending_matches {
            // Only exact, independently approved, authenticated pending
            // bytes can be promoted. No new signature; no arbitrary suffix.
            sync_exact(&self.anchor_dir, PENDING_ANCHOR, self.target.envelope())
                .map_err(CheckpointError::from)?;
            let mut phase = phase;
            phase(PersistPhase::FileSynced).map_err(CheckpointError::from)?;
            fs::renameat(&self.anchor_dir, PENDING_ANCHOR, &self.anchor_dir, ANCHOR)
                .map_err(|e| CheckpointError::from(StoreError::from(e)))?;
            phase(PersistPhase::Renamed).map_err(CheckpointError::from)?;
            fs::fsync(&self.anchor_dir).map_err(|e| CheckpointError::from(StoreError::from(e)))?;
            phase(PersistPhase::DirectorySynced).map_err(CheckpointError::from)?;
            Ok(RepairOutcome::CompletedConfirmedPendingCheckpoint)
        } else {
            persist_slots(
                &self.anchor_dir,
                ANCHOR,
                PENDING_ANCHOR,
                self.target.envelope(),
                false,
                phase,
            )
            .map_err(CheckpointError::from)?;
            Ok(RepairOutcome::InstalledConfirmedCheckpoint)
        }
    }
}

fn sync_exact(dir: &OwnedFd, name: &'static str, expected: &[u8]) -> Result<(), StoreError> {
    let fd = fs::openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    check_file(dir, &fd)?;
    let file = File::from(fd);
    let mut observed = Vec::new();
    (&file)
        .take((expected.len() + 1) as u64)
        .read_to_end(&mut observed)?;
    if observed != expected {
        return Err(StoreError::ChangedOnDisk);
    }
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
