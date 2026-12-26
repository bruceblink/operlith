//! A real process crash after rename, before directory fsync. Visible
//! bytes do not prove power-loss durability. Revalidate and synchronize
//! the exact independently approved target without restoring custody.
use super::*;

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_rename_journal_owner_loss() -> TestResult {
    run_boundary_cases(Boundary::JournalRenamed, Order::ConcurrentCrash)
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_rename_anchor_owner_loss() -> TestResult {
    run_boundary_cases(Boundary::AnchorRenamed, Order::ConcurrentCrash)
}

pub(super) fn repair_renamed(
    stores: &PrivateStores,
    identity: ScopeIdentity,
    floor: &VerifiedCheckpoint,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
    anchor_renamed: bool,
) -> TestResult {
    let anchor_file = stores.anchor().join("scope-checkpoint.auth");
    let pending_anchor = stores.anchor().join("scope-checkpoint.next");
    let files = ok(JournalStore::inspect(&stores.journal()))?;
    assert_eq!(files.committed.as_deref(), Some(target.history()));
    assert!(files.pending.is_none());
    assert!(!pending_anchor.exists());
    let visible = if anchor_renamed { target } else { before };
    assert_eq!(stdfs::read(&anchor_file)?, visible.envelope());

    // A prior target is insufficient even if its envelope is authentic.
    assert_eq!(
        CheckpointRepair::open(
            &stores.journal(),
            &stores.anchor(),
            &KEY,
            identity,
            before.envelope(),
            before.envelope()
        )
        .err(),
        Some(RepairError::JournalDoesNotMatchTarget)
    );
    assert_eq!(ok(JournalStore::inspect(&stores.journal()))?, files);
    assert_eq!(stdfs::read(&anchor_file)?, visible.envelope());
    assert!(!pending_anchor.exists());

    if anchor_renamed {
        // Ordinary authenticated reopen recognizes matching bytes,
        // but does not prove the interrupted directory sync occurred.
        exact_checkpoint(stores, identity, target)?;
        let repair = ok(CheckpointRepair::open(
            &stores.journal(),
            &stores.anchor(),
            &KEY,
            identity,
            before.envelope(),
            target.envelope(),
        ))?;
        assert_eq!(ok(repair.complete())?, RepairOutcome::AlreadyMatched);
    } else {
        // Old checkpoint/new journal. A fresh pair cannot attach.
        // Explicit repair syncs the journal before installing the target.
        repair_gap(stores, identity, floor, before, target)?;
    }

    assert_eq!(ok(JournalStore::inspect(&stores.journal()))?, files);
    assert_eq!(stdfs::read(anchor_file)?, target.envelope());
    assert!(!pending_anchor.exists());
    exact_checkpoint(stores, identity, target)
}
