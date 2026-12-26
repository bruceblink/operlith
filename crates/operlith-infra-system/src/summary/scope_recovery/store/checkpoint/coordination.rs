//! Trusted-local, fail-closed commit coordination for one scope.
//! The journal and checkpoint are two independently durable files, not a
//! single atomic transaction. A crash can leave a gap. A matching history
//! is necessary to attach, not proof of a live kernel identity or authority.
//! No key acquisition, process control, or automatic recovery decision.
use super::{ANCHOR, CheckpointError, CheckpointStore, PENDING_ANCHOR, VerifiedCheckpoint};
use crate::summary::scope_recovery::{
    ScopeEvent, ScopeIdentity,
    store::{
        COMMITTED, JournalStore, PENDING, PersistPhase, StoreError, present, read_bounded_slot,
        read_slot,
    },
};
use rustix::fs;
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoordinationError {
    Journal(StoreError),
    Checkpoint(CheckpointError),
    SameDirectory,
    IdentityMismatch,
    HistoriesDiffer,
    NeedsReconciliation,
}

impl From<StoreError> for CoordinationError {
    fn from(error: StoreError) -> Self {
        Self::Journal(error)
    }
}

impl From<CheckpointError> for CoordinationError {
    fn from(error: CheckpointError) -> Self {
        Self::Checkpoint(error)
    }
}

#[cfg(test)]
type CommitPauseHook = Box<dyn FnOnce() -> Result<(), StoreError> + Send + Sync>;

#[cfg(test)]
#[derive(Clone, Copy)]
pub(in crate::summary::scope_recovery) enum PendingJournalPhase {
    Created,
    Written,
    FileSynced,
}

#[cfg(test)]
#[derive(Clone, Copy)]
pub(in crate::summary::scope_recovery) enum EarlyAnchorPhase {
    Created,
    Written,
}

#[cfg(test)]
enum CommitPausePoint {
    Journal(PersistPhase),
    Anchor(PersistPhase),
}

/// Owns both cooperating directory locks. Does not expose either mutable
/// store, so this instance cannot acknowledge a journal-only write. The
/// caller must supply trusted directories, key and minimum history, and
/// explicitly validate any event before calling commit_confirmed.
pub struct CoordinatedJournal<'a> {
    journal: JournalStore,
    checkpoint: CheckpointStore<'a>,
    blocked: bool,
    #[cfg(test)]
    commit_pause: Option<(CommitPausePoint, CommitPauseHook)>,
}

impl<'a> CoordinatedJournal<'a> {
    /// Attach existing stores only when their exact canonical histories and
    /// identities agree. Never sign or promote an unanchored extension.
    /// The original retained directory handles, not paths, must differ.
    /// Any error releases both consumed stores; no evidence is rewritten.
    pub fn attach(
        journal: JournalStore,
        checkpoint: CheckpointStore<'a>,
    ) -> Result<Self, CoordinationError> {
        let pair = Self {
            journal,
            checkpoint,
            blocked: false,
            #[cfg(test)]
            commit_pause: None,
        };
        pair.check_pair()?;
        Ok(pair)
    }

    /// Last history jointly acknowledged by this instance, NOT a claim
    /// that both files are currently equal or the kernel scope is safe.
    /// After a failure this may precede the visible on-disk history.
    pub fn last_confirmed(&self) -> &VerifiedCheckpoint {
        self.checkpoint.confirmed()
    }

    pub fn needs_reconciliation(&self) -> bool {
        self.blocked
            || self.journal.needs_reconciliation()
            || self.checkpoint.needs_reconciliation()
    }

    fn check_pair(&self) -> Result<(), CoordinationError> {
        if self.needs_reconciliation() {
            return Err(CoordinationError::NeedsReconciliation);
        }
        if self.journal.journal().identity() != self.checkpoint.confirmed().identity() {
            return Err(CoordinationError::IdentityMismatch);
        }
        let j = fs::fstat(&self.journal.dir).map_err(StoreError::from)?;
        let c = fs::fstat(&self.checkpoint.dir).map_err(StoreError::from)?;
        if (j.st_dev, j.st_ino) == (c.st_dev, c.st_ino) {
            return Err(CoordinationError::SameDirectory);
        }
        if self.journal.checkpoint_bytes() != self.checkpoint.confirmed().history() {
            return Err(CoordinationError::HistoriesDiffer);
        }
        // Recheck both durable snapshots before changing either one.
        if present(&self.journal.dir, PENDING)? {
            return Err(StoreError::PendingWrite.into());
        }
        if read_slot(&self.journal.dir, COMMITTED)?.as_deref()
            != Some(self.journal.checkpoint_bytes())
        {
            return Err(StoreError::ChangedOnDisk.into());
        }
        let check_anchor = || -> Result<(), StoreError> {
            if present(&self.checkpoint.dir, PENDING_ANCHOR)? {
                return Err(StoreError::PendingWrite);
            }
            if read_bounded_slot(&self.checkpoint.dir, ANCHOR, super::MAX_CHECKPOINT_BYTES)?
                .as_deref()
                != Some(self.checkpoint.confirmed().envelope())
            {
                return Err(StoreError::ChangedOnDisk);
            }
            Ok(())
        };
        check_anchor().map_err(CheckpointError::from)?;
        Ok(())
    }

    // Instance-local, one-shot test injection at actual journal directory
    // fsync, before returning from append or advancing the checkpoint.
    // Neither this field nor this entry point exists in production.
    #[cfg(test)]
    pub(in crate::summary::scope_recovery) fn test_pause_after_journal_sync(
        &mut self,
        hook: impl FnOnce() -> Result<(), StoreError> + Send + Sync + 'static,
    ) {
        assert!(self.commit_pause.is_none());
        self.commit_pause = Some((
            CommitPausePoint::Journal(PersistPhase::DirectorySynced),
            Box::new(hook),
        ));
    }

    // Actual rename has completed but directory fsync has not started.
    // A visible replacement is not an acknowledgement of durability.
    #[cfg(test)]
    pub(in crate::summary::scope_recovery) fn test_pause_after_rename(
        &mut self,
        anchor: bool,
        hook: impl FnOnce() -> Result<(), StoreError> + Send + Sync + 'static,
    ) {
        assert!(self.commit_pause.is_none());
        let point = if anchor {
            CommitPausePoint::Anchor(PersistPhase::Renamed)
        } else {
            CommitPausePoint::Journal(PersistPhase::Renamed)
        };
        self.commit_pause = Some((point, Box::new(hook)));
    }

    // A real append may be interrupted before rename. The old journal
    // and checkpoint must remain authoritative; no approval is inferred
    // from the uncommitted pending bytes. Test-only one-shot hook.
    #[cfg(test)]
    pub(in crate::summary::scope_recovery) fn test_pause_at_journal_pending(
        &mut self,
        phase: PendingJournalPhase,
        hook: impl FnOnce() -> Result<(), StoreError> + Send + Sync + 'static,
    ) {
        let phase = match phase {
            PendingJournalPhase::Created => PersistPhase::Created,
            PendingJournalPhase::Written => PersistPhase::Written,
            PendingJournalPhase::FileSynced => PersistPhase::FileSynced,
        };
        assert!(self.commit_pause.is_none());
        self.commit_pause = Some((CommitPausePoint::Journal(phase), Box::new(hook)));
    }

    // Interrupt the actual authenticated checkpoint pending create/write,
    // after journal sync but before checkpoint file sync.
    #[cfg(test)]
    pub(in crate::summary::scope_recovery) fn test_pause_at_early_anchor(
        &mut self,
        phase: EarlyAnchorPhase,
        hook: impl FnOnce() -> Result<(), StoreError> + Send + Sync + 'static,
    ) {
        assert!(self.commit_pause.is_none());
        let phase = match phase {
            EarlyAnchorPhase::Created => PersistPhase::Created,
            EarlyAnchorPhase::Written => PersistPhase::Written,
        };
        self.commit_pause = Some((CommitPausePoint::Anchor(phase), Box::new(hook)));
    }

    // The pending authenticated checkpoint has been file-synced but
    // has not been renamed over the prior authoritative checkpoint.
    #[cfg(test)]
    pub(in crate::summary::scope_recovery) fn test_pause_after_anchor_file_sync(
        &mut self,
        hook: impl FnOnce() -> Result<(), StoreError> + Send + Sync + 'static,
    ) {
        assert!(self.commit_pause.is_none());
        self.commit_pause = Some((
            CommitPausePoint::Anchor(PersistPhase::FileSynced),
            Box::new(hook),
        ));
    }

    /// Record exactly one caller-confirmed event. Validate identity,
    /// epoch, revision and transition before any write. Sync the journal
    /// first, then authenticate and sync the exact new snapshot. Return
    /// success only after both operations succeed. After replay the
    /// existing model still requires RecoveryClaimed before other events.
    pub fn commit_confirmed(
        &mut self,
        identity: ScopeIdentity,
        epoch: NonZeroU64,
        revision: NonZeroU64,
        event: ScopeEvent,
    ) -> Result<(), CoordinationError> {
        #[cfg(test)]
        if let Some((point, hook)) = self.commit_pause.take() {
            let (journal_target, anchor_target, mut journal_hook, mut anchor_hook) = match point {
                CommitPausePoint::Journal(phase) => (Some(phase), None, Some(hook), None),
                CommitPausePoint::Anchor(phase) => (None, Some(phase), None, Some(hook)),
            };
            return self.commit_with(
                identity,
                epoch,
                revision,
                event,
                |phase| {
                    if Some(phase) == journal_target
                        && let Some(hook) = journal_hook.take()
                    {
                        return hook();
                    }
                    Ok(())
                },
                |phase| {
                    if Some(phase) == anchor_target
                        && let Some(hook) = anchor_hook.take()
                    {
                        return hook();
                    }
                    Ok(())
                },
            );
        }
        self.commit_with(identity, epoch, revision, event, |_| Ok(()), |_| Ok(()))
    }

    fn commit_with(
        &mut self,
        identity: ScopeIdentity,
        epoch: NonZeroU64,
        revision: NonZeroU64,
        event: ScopeEvent,
        journal_phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
        anchor_phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
    ) -> Result<(), CoordinationError> {
        if let Err(error) = self.check_pair() {
            self.blocked = true;
            return Err(error);
        }
        // Pure model errors are inert; they need not disable a healthy
        // writer. No signing decision has been made from recovered data.
        let mut candidate = self.journal.journal().clone();
        candidate
            .append(identity, epoch, revision, event)
            .map_err(StoreError::from)?;
        candidate.encode().map_err(StoreError::from)?;
        if let Err(error) =
            self.journal
                .append_with(identity, epoch, revision, event, journal_phase)
        {
            self.blocked = true;
            return Err(error.into());
        }
        // A durable journal with an unconfirmed anchor is an uncertainty
        // boundary. Keep the prior anchor and never retry automatically.
        if let Err(error) = self
            .checkpoint
            .advance_with(self.journal.checkpoint_bytes(), anchor_phase)
        {
            self.blocked = true;
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
