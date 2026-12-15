//! Concurrent real owner loss before the journal rename. A pending
//! snapshot, even complete and file-synced, is never a confirmed event
//! or a source of custody. Preserve it read-only for investigation.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::{CommittedRelation, PendingRelation};

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_journal_pending_after_create_owner_loss() -> TestResult {
    run_boundary_cases(
        Boundary::JournalPending(PendingJournalPhase::Created),
        Order::ConcurrentCrash,
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_journal_pending_after_write_owner_loss() -> TestResult {
    run_boundary_cases(
        Boundary::JournalPending(PendingJournalPhase::Written),
        Order::ConcurrentCrash,
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_journal_pending_after_file_sync_owner_loss() -> TestResult {
    run_boundary_cases(
        Boundary::JournalPending(PendingJournalPhase::FileSynced),
        Order::ConcurrentCrash,
    )
}

pub(super) fn replacement_phase(stage: Option<PendingJournalPhase>, occupancy: &str) -> String {
    let label = match stage {
        None => return occupancy.into(),
        Some(PendingJournalPhase::Created) => "created",
        Some(PendingJournalPhase::Written) => "written",
        Some(PendingJournalPhase::FileSynced) => "file-synced",
    };
    format!("{label}:{occupancy}")
}
pub(super) fn parse_replacement_phase(
    phase: &str,
) -> TestResult<(Option<PendingJournalPhase>, &str)> {
    let Some((stage, occupancy)) = phase.split_once(':') else {
        return Ok((None, phase));
    };
    let stage = match stage {
        "created" => PendingJournalPhase::Created,
        "written" => PendingJournalPhase::Written,
        "file-synced" => PendingJournalPhase::FileSynced,
        _ => return Err("unknown pending journal stage".into()),
    };
    Ok((Some(stage), occupancy))
}

pub(super) fn assert_preserved(
    root: &Path,
    identity: ScopeIdentity,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
    stage: PendingJournalPhase,
) -> TestResult {
    let journal_dir = root.join("journal");
    let anchor_dir = root.join("anchor");
    let anchor_file = anchor_dir.join("scope-checkpoint.auth");
    let pending_anchor_file = anchor_dir.join("scope-checkpoint.next");
    assert_eq!(stdfs::read(&anchor_file)?, before.envelope());
    assert!(!pending_anchor_file.exists());
    let files = ok(JournalStore::inspect(&journal_dir))?;
    let (expected_bytes, expected_relation) = match stage {
        PendingJournalPhase::Created => (&[][..], PendingRelation::Invalid),
        PendingJournalPhase::Written | PendingJournalPhase::FileSynced => {
            (target.history(), PendingRelation::SingleUnconfirmedAppend)
        }
    };
    assert_eq!(files.committed.as_deref(), Some(before.history()));
    assert_eq!(files.pending.as_deref(), Some(expected_bytes));
    let assessment = ok(JournalStore::assess_authenticated(&journal_dir, before))?;
    assert_eq!(assessment.committed, CommittedRelation::MatchesCheckpoint);
    assert_eq!(assessment.pending, expected_relation);

    let anchor = ok(CheckpointStore::reopen(
        &anchor_dir,
        &journal_dir,
        &KEY,
        identity,
        before.envelope(),
    ))?;
    assert_eq!(anchor.confirmed().envelope(), before.envelope());
    assert_eq!(
        JournalStore::reopen_authenticated(&journal_dir, identity, anchor.confirmed()).err(),
        Some(StoreError::PendingWrite)
    );
    drop(anchor);
    assert_eq!(
        JournalStore::reopen_authenticated(&journal_dir, identity, target).err(),
        Some(StoreError::PendingWrite)
    );
    // No pending-journal promotion or cleanup path. Even an exact
    // independently computed next target cannot authorize repair.
    for approved in [before, target] {
        assert_eq!(
            CheckpointRepair::open(
                &journal_dir,
                &anchor_dir,
                &KEY,
                identity,
                before.envelope(),
                approved.envelope()
            )
            .err(),
            Some(RepairError::UnexpectedJournalPending)
        );
    }
    let mut history = ok(ScopeJournal::decode(before.history(), identity))?;
    assert_eq!(
        history.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    assert_eq!(
        history.append(
            identity,
            before.owner_epoch(),
            before.revision(),
            ScopeEvent::ReclamationObserved
        ),
        Err(JournalError::RecoveryClaimRequired)
    );
    // All read-only assessments and failed reopen/repair attempts leave
    // both files and the former anchor byte-for-byte intact.
    assert_eq!(ok(JournalStore::inspect(&journal_dir))?, files);
    assert_eq!(stdfs::read(anchor_file)?, before.envelope());
    assert!(!pending_anchor_file.exists());
    Ok(())
}
