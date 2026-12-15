//! Real concurrent loss during creation or write of the authenticated
//! checkpoint pending file. An empty slot blocks repair. Complete exact
//! bytes may be explicitly resynchronized with independent approval;
//! neither observation nor repair grants custody.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::{
    CheckpointError, CommittedRelation, PendingRelation,
};

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_early_anchor_created_owner_loss() -> TestResult {
    run_boundary_cases(
        Boundary::EarlyAnchor(EarlyAnchorPhase::Created),
        Order::ConcurrentCrash,
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_early_anchor_written_owner_loss() -> TestResult {
    run_boundary_cases(
        Boundary::EarlyAnchor(EarlyAnchorPhase::Written),
        Order::ConcurrentCrash,
    )
}

pub(super) fn assert_empty_preserved(
    root: &Path,
    identity: ScopeIdentity,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
) -> TestResult {
    let journal_dir = root.join("journal");
    let anchor_dir = root.join("anchor");
    let anchor_file = anchor_dir.join("scope-checkpoint.auth");
    let pending_file = anchor_dir.join("scope-checkpoint.next");
    let files = ok(JournalStore::inspect(&journal_dir))?;
    assert_eq!(files.committed.as_deref(), Some(target.history()));
    assert!(files.pending.is_none());
    assert_eq!(stdfs::read(&anchor_file)?, before.envelope());
    // Empty but present is not absent: no automatic removal or rewrite.
    assert!(stdfs::read(&pending_file)?.is_empty());
    let assessment = ok(JournalStore::assess_authenticated(&journal_dir, before))?;
    assert_eq!(assessment.committed, CommittedRelation::UnanchoredExtension);
    assert_eq!(assessment.pending, PendingRelation::Absent);
    for checkpoint in [before, target] {
        assert_eq!(
            CheckpointStore::reopen(
                &anchor_dir,
                &journal_dir,
                &KEY,
                identity,
                checkpoint.envelope()
            )
            .err(),
            Some(CheckpointError::Journal(StoreError::PendingWrite))
        );
        let journal = ok(JournalStore::reopen_authenticated(
            &journal_dir,
            identity,
            checkpoint,
        ))?;
        assert_eq!(journal.checkpoint_bytes(), target.history());
        drop(journal);
        let mut history = ok(ScopeJournal::decode(checkpoint.history(), identity))?;
        assert_eq!(
            history.recovery_requirement(),
            RecoveryRequirement::ReconcileOutstanding
        );
        assert_eq!(
            history.append(
                identity,
                checkpoint.owner_epoch(),
                checkpoint.revision(),
                ScopeEvent::ReclamationObserved
            ),
            Err(JournalError::RecoveryClaimRequired)
        );
    }
    assert_eq!(
        CheckpointRepair::open(
            &journal_dir,
            &anchor_dir,
            &KEY,
            identity,
            before.envelope(),
            before.envelope()
        )
        .err(),
        Some(RepairError::JournalDoesNotMatchTarget)
    );
    assert_eq!(
        CheckpointRepair::open(
            &journal_dir,
            &anchor_dir,
            &KEY,
            identity,
            before.envelope(),
            target.envelope()
        )
        .err(),
        Some(RepairError::UnexpectedAnchorPending)
    );
    assert_eq!(ok(JournalStore::inspect(&journal_dir))?, files);
    assert_eq!(stdfs::read(anchor_file)?, before.envelope());
    assert!(stdfs::read(pending_file)?.is_empty());
    Ok(())
}

pub(super) fn repair_written(
    stores: &PrivateStores,
    identity: ScopeIdentity,
    floor: &VerifiedCheckpoint,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
) -> TestResult {
    let files = ok(JournalStore::inspect(&stores.journal()))?;
    assert_eq!(files.committed.as_deref(), Some(target.history()));
    assert!(files.pending.is_none());
    // The complete pending bytes are visible but the original writer
    // never file-synced them. Only the prior independent target may
    // approve resyncing those exact bytes and renaming them.
    assert_eq!(
        CheckpointStore::reopen(
            &stores.anchor(),
            &stores.journal(),
            &KEY,
            identity,
            target.envelope()
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::PendingWrite))
    );
    concurrent::repair_pending_anchor(stores, identity, floor, before, target)?;
    assert_eq!(ok(JournalStore::inspect(&stores.journal()))?, files);
    exact_checkpoint(stores, identity, target)
}
