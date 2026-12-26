//! Dispatch two actual SIGKILL requests from separate synchronized
//! threads, with no process wait between requests. This tests concurrent
//! injection, not identical kernel death timestamps or every scheduling
//! interleaving. The runner owns only its own directly created children.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::CheckpointError;
use std::sync::Barrier;

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_owner_loss_at_durable_claim_and_pending() -> TestResult {
    run_boundary_cases(Boundary::Durable, Order::ConcurrentCrash)
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_owner_loss_at_claim_and_pending_journal_gap() -> TestResult {
    run_boundary_cases(Boundary::JournalGap, Order::ConcurrentCrash)
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_concurrent_owner_loss_at_claim_and_pending_anchor_file_sync() -> TestResult {
    run_boundary_cases(Boundary::AnchorPending, Order::ConcurrentCrash)
}

pub(super) fn kill_both(
    first: &mut Guardian,
    custodian: &mut ChildGuard,
    observer: &ObservedScope,
) -> TestResult {
    // Both signal threads rendezvous before either dispatch. The
    // supervisor uses no inferred PID, and consumes neither exit before
    // both kill calls have completed. Actual death order is unspecified.
    let start = Barrier::new(2);
    std::thread::scope(|scope| -> TestResult {
        let guardian_signal = std::thread::Builder::new().spawn_scoped(scope, || {
            start.wait();
            first.child.kill()
        })?;
        let custodian_signal = match std::thread::Builder::new().spawn_scoped(scope, || {
            start.wait();
            custodian.0.kill()
        }) {
            Ok(thread) => thread,
            Err(error) => {
                // A failed thread creation must not strand the first
                // signal thread at the rendezvous. Fail this fixture,
                // release it, and let owned-child cleanup handle both.
                start.wait();
                let _ = guardian_signal.join();
                return Err(error.into());
            }
        };
        guardian_signal
            .join()
            .map_err(|_| "Guardian signal thread panicked")??;
        custodian_signal
            .join()
            .map_err(|_| "custodian signal thread panicked")??;
        Ok(())
    })?;
    assert_eq!(first.wait()?.signal(), Some(libc::SIGKILL));
    assert_eq!(wait_child(&mut custodian.0)?.signal(), Some(libc::SIGKILL));
    // The Guardian was never resumed from its real storage pause. EOF
    // with no queued response proves it sent no additional confirmation.
    assert!(channel::ready(&first.socket, 0)?);
    let mut bytes = [0u8; 64];
    assert_eq!(ok(rustix::io::read(&first.socket, &mut bytes[..]))?, 0);
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    Ok(())
}

pub(super) fn repair_pending_anchor(
    stores: &PrivateStores,
    identity: ScopeIdentity,
    floor: &VerifiedCheckpoint,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
) -> TestResult {
    // Fixed private test paths: the old authoritative anchor must
    // remain untouched and the pending file must match the separately
    // computed exact target. No approval is derived from disk contents.
    let anchor_file = stores.anchor().join("scope-checkpoint.auth");
    let pending_file = stores.anchor().join("scope-checkpoint.next");
    assert_eq!(stdfs::read(&anchor_file)?, before.envelope());
    assert_eq!(stdfs::read(&pending_file)?, target.envelope());
    assert_eq!(
        CheckpointStore::reopen(
            &stores.anchor(),
            &stores.journal(),
            &KEY,
            identity,
            floor.envelope()
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::PendingWrite))
    );
    let journal = ok(JournalStore::reopen_authenticated(
        &stores.journal(),
        identity,
        before,
    ))?;
    assert_eq!(journal.checkpoint_bytes(), target.history());
    drop(journal);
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
    assert_eq!(stdfs::read(&anchor_file)?, before.envelope());
    assert_eq!(stdfs::read(&pending_file)?, target.envelope());
    let repair = ok(CheckpointRepair::open(
        &stores.journal(),
        &stores.anchor(),
        &KEY,
        identity,
        before.envelope(),
        target.envelope(),
    ))?;
    assert_eq!(
        ok(repair.complete())?,
        RepairOutcome::CompletedConfirmedPendingCheckpoint
    );
    assert_eq!(stdfs::read(anchor_file)?, target.envelope());
    assert!(!pending_file.exists());
    exact_checkpoint(stores, identity, target)
}
