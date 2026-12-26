//! Candidate recovery fence for a trusted launcher retaining live handles.
//! This is NOT an execution permit, production IPC authentication, or
//! proof of historical cgroup ownership. The launcher must establish that
//! the pidfd, silent lifeline, and scope fd are the original matching
//! handles; no journal metadata, numeric PID, or path can replace them.
//! Checks are instantaneous observations, not atomic with storage or kernel
//! operations. An observed loss permanently blocks this instance.
use super::{KernelError, KernelObservation, ObservedScope, Occupancy};
use crate::summary::scope_recovery::{
    ScopeEvent, ScopeIdentity,
    store::checkpoint::coordination::{CoordinatedJournal, CoordinationError},
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::{Errno, FdFlags, fcntl_getfd},
    process::{WaitId, WaitIdOptions, waitid},
};
use std::{
    io,
    num::NonZeroU64,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CustodyError {
    MissingHandle,
    InvalidHandle,
    CustodianExited,
    LifelineUnavailable,
    ObservationInconsistent,
    Kernel(KernelError),
    Io(io::ErrorKind),
    Unavailable,
}

impl From<Errno> for CustodyError {
    fn from(error: Errno) -> Self {
        Self::Io(io::Error::from(error).kind())
    }
}

/// Retains the original custodian pidfd and the read end of a dedicated
/// silent socket. The trusted bootstrap must keep the unique peer with
/// the custodian, never pass it on, and establish the pidfd's provenance.
/// Readability (including data), EOF, shutdown or any poll error on this
/// channel means the continuity observation is no longer usable.
struct Lifeline {
    pidfd: OwnedFd,
    socket: UnixStream,
}

impl Lifeline {
    fn check(&self) -> Result<(), CustodyError> {
        if !fcntl_getfd(&self.pidfd)?.contains(FdFlags::CLOEXEC)
            || !fcntl_getfd(&self.socket)?.contains(FdFlags::CLOEXEC)
        {
            return Err(CustodyError::InvalidHandle);
        }
        // Non-consuming sanity check. A non-parent can receive ECHILD
        // for a valid pidfd; that does not prove ownership or liveness.
        match waitid(
            WaitId::PidFd(self.pidfd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        ) {
            Ok(None) | Err(Errno::CHILD) => {}
            Ok(Some(_)) => return Err(CustodyError::CustodianExited),
            Err(Errno::BADF | Errno::INVAL) => return Err(CustodyError::InvalidHandle),
            Err(error) => return Err(error.into()),
        }
        let mut fds = [
            PollFd::new(&self.pidfd, PollFlags::IN | PollFlags::HUP),
            PollFd::new(
                &self.socket,
                PollFlags::IN | PollFlags::HUP | PollFlags::RDHUP,
            ),
        ];
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let _ = poll(&mut fds, Some(&timeout))?;
        let pid = fds[0].revents();
        if pid.intersects(PollFlags::IN | PollFlags::HUP) {
            return Err(CustodyError::CustodianExited);
        }
        if !pid.is_empty() {
            return Err(CustodyError::InvalidHandle);
        }
        if !fds[1].revents().is_empty() {
            return Err(CustodyError::LifelineUnavailable);
        }
        Ok(())
    }
}

/// The absence of any original handle is a recovery blocker, even when
/// the saved journal and checkpoint agree. There is deliberately no API
/// to replace a lost handle, reset this fence, or reopen from a record.
pub struct CustodyFence {
    scope: ObservedScope,
    lifeline: Lifeline,
    lost: bool,
}

impl CustodyFence {
    /// All three inputs must have trusted original provenance. An already
    /// opened scope alone or a live socket alone is insufficient.
    pub fn bind(
        scope: Option<ObservedScope>,
        custodian_pidfd: Option<OwnedFd>,
        silent_lifeline: Option<UnixStream>,
    ) -> Result<Self, CustodyError> {
        let mut fence = Self {
            scope: scope.ok_or(CustodyError::MissingHandle)?,
            lifeline: Lifeline {
                pidfd: custodian_pidfd.ok_or(CustodyError::MissingHandle)?,
                socket: silent_lifeline.ok_or(CustodyError::MissingHandle)?,
            },
            lost: false,
        };
        fence.observe()?;
        Ok(fence)
    }

    pub fn identity(&self) -> ScopeIdentity {
        self.scope.identity()
    }

    pub fn is_blocked(&self) -> bool {
        self.lost
    }

    /// Bounded observation for the invocation's already-owned direct child.
    /// The caller must bracket this with non-consuming waits on its original
    /// pidfd. This never grants execution or exposes a list of members.
    pub(in crate::summary) fn contains_member(&mut self, pid: u32) -> Result<bool, CustodyError> {
        self.observe()?;
        let result = (|| {
            let found = self
                .scope
                .contains_member(pid)
                .map_err(CustodyError::Kernel)?;
            self.observe()?;
            Ok(found)
        })();
        if result.is_err() {
            self.lost = true;
        }
        result
    }

    /// Sample one live child's membership without classifying occupancy.
    /// A live child may exit during the reads; that is not by itself a
    /// lost custodian or an invalid scope handle. The caller brackets this
    /// sample with the original child pidfd and rejects negative samples.
    /// Admission, recovery, and final empty-scope observations remain strict.
    pub(in crate::summary) fn sample_live_member(
        &mut self,
        pid: u32,
    ) -> Result<bool, CustodyError> {
        if self.lost {
            return Err(CustodyError::Unavailable);
        }
        let result = (|| {
            self.lifeline.check()?;
            if !fcntl_getfd(&self.scope.dir)?.contains(FdFlags::CLOEXEC) {
                return Err(CustodyError::InvalidHandle);
            }
            let found = self
                .scope
                .contains_member(pid)
                .map_err(CustodyError::Kernel)?;
            if !fcntl_getfd(&self.scope.dir)?.contains(FdFlags::CLOEXEC) {
                return Err(CustodyError::InvalidHandle);
            }
            self.lifeline.check()?;
            Ok(found)
        })();
        if result.is_err() {
            self.lost = true;
        }
        result
    }

    /// Check liveness before and after the real scope observation.
    /// Neither an empty scope nor a live custodian grants execution,
    /// reaping or pending-file disposal authority.
    pub fn observe(&mut self) -> Result<KernelObservation, CustodyError> {
        if self.lost {
            return Err(CustodyError::Unavailable);
        }
        let result = (|| {
            self.lifeline.check()?;
            if !fcntl_getfd(&self.scope.dir)?.contains(FdFlags::CLOEXEC) {
                return Err(CustodyError::InvalidHandle);
            }
            let observation = self.scope.observe().map_err(CustodyError::Kernel)?;
            self.lifeline.check()?;
            if observation.occupancy == Occupancy::Inconsistent {
                return Err(CustodyError::ObservationInconsistent);
            }
            Ok(observation)
        })();
        if result.is_err() {
            self.lost = true;
        }
        result
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryFenceError {
    Custody(CustodyError),
    Journal(CoordinationError),
    IdentityMismatch,
    AlreadyClaimed,
    ClaimRequired,
    ReapPendingAlreadyRecorded,
    ScopeNotPopulated,
    Unavailable,
}

impl From<CustodyError> for RecoveryFenceError {
    fn from(error: CustodyError) -> Self {
        Self::Custody(error)
    }
}
impl From<CoordinationError> for RecoveryFenceError {
    fn from(error: CoordinationError) -> Self {
        Self::Journal(error)
    }
}

/// Narrow one-claim recovery candidate with a bounded pending observation.
/// Owns the coordinated stores and original-handle fence without exposing
/// either mutably. No launch, signal, grant or reclamation operation is provided. On loss after a
/// durable write, the disk may contain the event, but this object never
/// acknowledges it and cannot retry or authorize further events.
pub struct GuardedRecovery<'a> {
    pair: CoordinatedJournal<'a>,
    fence: CustodyFence,
    claimed: bool,
    pending_recorded: bool,
    blocked: bool,
}

impl<'a> GuardedRecovery<'a> {
    pub fn attach(
        pair: CoordinatedJournal<'a>,
        mut fence: CustodyFence,
    ) -> Result<Self, RecoveryFenceError> {
        if pair.last_confirmed().identity() != fence.identity() {
            return Err(RecoveryFenceError::IdentityMismatch);
        }
        fence.observe()?;
        if pair.needs_reconciliation() {
            return Err(RecoveryFenceError::Unavailable);
        }
        Ok(Self {
            pair,
            fence,
            claimed: false,
            pending_recorded: false,
            blocked: false,
        })
    }

    /// One caller-approved RecoveryClaimed observation. The recorded epoch
    /// is not a lease or kernel fencing token. A success still requires the
    /// caller to independently establish resource ownership before acting.
    pub fn claim(
        &mut self,
        identity: ScopeIdentity,
        old_epoch: NonZeroU64,
        old_revision: NonZeroU64,
    ) -> Result<NonZeroU64, RecoveryFenceError> {
        self.claim_with(identity, old_epoch, old_revision, || {})
    }

    // Arm the existing coordination fault seam for one real event.
    // No production API can install this callback.
    #[cfg(test)]
    pub(super) fn test_pause_after_journal_sync(
        &mut self,
        hook: impl FnOnce() -> Result<(), crate::summary::scope_recovery::store::StoreError>
        + Send
        + Sync
        + 'static,
    ) {
        self.pair.test_pause_after_journal_sync(hook);
    }

    // Pause the actual guarded journal append before rename at one of
    // the pending-file boundaries; not present in production builds.
    #[cfg(test)]
    pub(super) fn test_pause_at_journal_pending(
        &mut self,
        phase: crate::summary::scope_recovery::store::checkpoint::coordination::PendingJournalPhase,
        hook: impl FnOnce() -> Result<(), crate::summary::scope_recovery::store::StoreError>
        + Send
        + Sync
        + 'static,
    ) {
        self.pair.test_pause_at_journal_pending(phase, hook);
    }

    // Pause after actual journal or checkpoint rename, before directory fsync.
    #[cfg(test)]
    pub(super) fn test_pause_after_rename(
        &mut self,
        anchor: bool,
        hook: impl FnOnce() -> Result<(), crate::summary::scope_recovery::store::StoreError>
        + Send
        + Sync
        + 'static,
    ) {
        self.pair.test_pause_after_rename(anchor, hook);
    }

    // Pause the actual checkpoint pending creation or write before file sync.
    #[cfg(test)]
    pub(super) fn test_pause_at_early_anchor(
        &mut self,
        phase: crate::summary::scope_recovery::store::checkpoint::coordination::EarlyAnchorPhase,
        hook: impl FnOnce() -> Result<(), crate::summary::scope_recovery::store::StoreError>
        + Send
        + Sync
        + 'static,
    ) {
        self.pair.test_pause_at_early_anchor(phase, hook);
    }

    // Pause an actual guarded event at the authenticated pending
    // checkpoint file fsync, prior to rename. Test builds only.
    #[cfg(test)]
    pub(super) fn test_pause_after_anchor_file_sync(
        &mut self,
        hook: impl FnOnce() -> Result<(), crate::summary::scope_recovery::store::StoreError>
        + Send
        + Sync
        + 'static,
    ) {
        self.pair.test_pause_after_anchor_file_sync(hook);
    }

    // Explicit test-only pause after both stores have committed, before
    // the post-commit custody check and the caller-visible confirmation.
    #[cfg(test)]
    pub(super) fn test_claim_after_commit(
        &mut self,
        identity: ScopeIdentity,
        old_epoch: NonZeroU64,
        old_revision: NonZeroU64,
        after_commit: impl FnOnce(),
    ) -> Result<NonZeroU64, RecoveryFenceError> {
        self.claim_with(identity, old_epoch, old_revision, after_commit)
    }

    fn claim_with(
        &mut self,
        identity: ScopeIdentity,
        old_epoch: NonZeroU64,
        old_revision: NonZeroU64,
        after_commit: impl FnOnce(),
    ) -> Result<NonZeroU64, RecoveryFenceError> {
        if self.blocked {
            return Err(RecoveryFenceError::Unavailable);
        }
        if self.claimed {
            return Err(RecoveryFenceError::AlreadyClaimed);
        }
        let result = (|| {
            self.fence.observe()?;
            self.pair.commit_confirmed(
                identity,
                old_epoch,
                old_revision,
                ScopeEvent::RecoveryClaimed,
            )?;
            after_commit();
            self.fence.observe()?;
            Ok(self.pair.last_confirmed().owner_epoch())
        })();
        match result {
            Ok(epoch) => {
                self.claimed = true;
                Ok(epoch)
            }
            Err(error) => {
                self.blocked = true;
                Err(error)
            }
        }
    }

    /// Record one real populated-scope observation after an acknowledged
    /// recovery claim. This records pending work, never reclamation, a stop
    /// request, or authority to signal any member. An empty observation is
    /// inert: even an empty scope does not prove the original children were
    /// reaped. Check custody before and after the coordinated writes;
    /// these are observations, not a continuous custody guarantee.
    /// Returns the acknowledged revision, not a lease or a current snapshot.
    pub fn record_reap_pending(&mut self) -> Result<NonZeroU64, RecoveryFenceError> {
        self.record_reap_pending_with(|| {})
    }

    #[cfg(test)]
    pub(super) fn test_pending_after_commit(
        &mut self,
        after_commit: impl FnOnce(),
    ) -> Result<NonZeroU64, RecoveryFenceError> {
        self.record_reap_pending_with(after_commit)
    }

    fn record_reap_pending_with(
        &mut self,
        after_commit: impl FnOnce(),
    ) -> Result<NonZeroU64, RecoveryFenceError> {
        if self.blocked {
            return Err(RecoveryFenceError::Unavailable);
        }
        if !self.claimed {
            return Err(RecoveryFenceError::ClaimRequired);
        }
        if self.pending_recorded {
            return Err(RecoveryFenceError::ReapPendingAlreadyRecorded);
        }
        let observation = self.observe()?;
        if observation.occupancy != Occupancy::Populated {
            return Err(RecoveryFenceError::ScopeNotPopulated);
        }
        let confirmed = self.pair.last_confirmed();
        let identity = confirmed.identity();
        let epoch = confirmed.owner_epoch();
        let revision = confirmed.revision();
        let result = (|| {
            if observation.identity != identity {
                return Err(RecoveryFenceError::IdentityMismatch);
            }
            self.pair
                .commit_confirmed(identity, epoch, revision, ScopeEvent::ReapPending)?;
            after_commit();
            // Occupancy may have changed; this is a historical pending
            // observation. Only custody continuity is required here.
            self.fence.observe()?;
            Ok(self.pair.last_confirmed().revision())
        })();
        match result {
            Ok(revision) => {
                self.pending_recorded = true;
                Ok(revision)
            }
            Err(error) => {
                // A durable write may already exist. Never acknowledge it
                // after loss, retry it automatically, or restore authority.
                self.blocked = true;
                Err(error)
            }
        }
    }

    /// Historical observations are not a fallback once this instance
    /// fails. An acknowledged claim does not keep the custodian alive.
    pub fn observe(&mut self) -> Result<KernelObservation, RecoveryFenceError> {
        if self.blocked {
            return Err(RecoveryFenceError::Unavailable);
        }
        match self.fence.observe() {
            Ok(observation) => Ok(observation),
            Err(error) => {
                self.blocked = true;
                Err(error.into())
            }
        }
    }
}

#[cfg(test)]
mod tests;
