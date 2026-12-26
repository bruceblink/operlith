//! Real cross-process interruption at the GuardedRecovery durable-write
//! / confirmation boundary. The test custodian alone retains original
//! ownership. A durable record without acknowledgement never grants
//! authority, including when the original silent lifeline is lost.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::coordination::{
    EarlyAnchorPhase, PendingJournalPhase,
};

pub(super) const DURABLE: &[u8] = b"stores-durable-before-confirmation";
pub(super) const ANCHOR_PENDING_DURABLE: &[u8] = b"checkpoint-pending-file-synced";
pub(super) fn journal_pending_marker(phase: PendingJournalPhase) -> &'static [u8] {
    match phase {
        PendingJournalPhase::Created => b"journal-pending-created",
        PendingJournalPhase::Written => b"journal-pending-written",
        PendingJournalPhase::FileSynced => b"journal-pending-file-synced",
    }
}

pub(super) fn early_anchor_marker(phase: EarlyAnchorPhase) -> &'static [u8] {
    match phase {
        EarlyAnchorPhase::Created => b"checkpoint-pending-created",
        EarlyAnchorPhase::Written => b"checkpoint-pending-written",
    }
}

pub(super) const JOURNAL_RENAMED: &[u8] = b"journal-renamed-before-directory-sync";
pub(super) const ANCHOR_RENAMED: &[u8] = b"checkpoint-renamed-before-directory-sync";

pub(super) const RESUME: &[u8] = b"resume-postcommit-check";

#[derive(Clone, Copy)]
enum Point {
    Claim,
    Pending,
}

#[derive(Clone, Copy)]
enum Cut {
    CrashLost,
    ObserveLossThenCrash,
    CrashRetained,
    JournalGapLost,
}

impl Cut {
    fn lost(self) -> bool {
        !matches!(self, Self::CrashRetained)
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_claim_durable_crash_with_loss() -> TestResult {
    run(Point::Claim, Cut::CrashLost)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_pending_durable_crash_with_loss() -> TestResult {
    run(Point::Pending, Cut::CrashLost)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_claim_durable_observed_loss_then_crash() -> TestResult {
    run(Point::Claim, Cut::ObserveLossThenCrash)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_pending_durable_observed_loss_then_crash() -> TestResult {
    run(Point::Pending, Cut::ObserveLossThenCrash)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_claim_durable_crash_retained_control() -> TestResult {
    run(Point::Claim, Cut::CrashRetained)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_pending_durable_crash_retained_control() -> TestResult {
    run(Point::Pending, Cut::CrashRetained)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_claim_journal_gap_with_lost_lifeline() -> TestResult {
    run(Point::Claim, Cut::JournalGapLost)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_pending_journal_gap_with_lost_lifeline() -> TestResult {
    run(Point::Pending, Cut::JournalGapLost)
}

fn run(point: Point, cut: Cut) -> TestResult {
    let mut fixture = Fixture::new()?;
    let stores = PrivateStores::new()?;
    let group = open_dir(&fixture.path)?;
    let identity = ok(identify_new_scope(&group, [9; 16], nz(1)))?;
    let scope = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    let worker = launch_worker(&mut fixture, &scope)?;
    let custodian = ok(pidfd_open(getpid(), PidfdFlags::empty()))?;
    let (reader, peer) = UnixStream::pair()?;
    let mut peer = Some(peer);
    let journal = ok(JournalStore::initialize(&stores.journal(), identity, nz(1)))?;
    let anchor = ok(CheckpointStore::initialize(
        &stores.anchor(),
        &stores.journal(),
        &KEY,
        identity,
        journal.checkpoint_bytes(),
    ))?;
    let mut pair = ok(CoordinatedJournal::attach(journal, anchor))?;
    confirm(&mut pair, ScopeEvent::Started)?;
    let floor = ok(verify(&KEY, identity, pair.last_confirmed().envelope()))?;
    drop(pair);
    stdfs::write(
        stores.0.join("expected-identity"),
        serde_json::to_vec(&identity)?,
    )?;
    stdfs::write(stores.0.join("trusted-floor"), floor.envelope())?;

    // Freeze the exact independently authorized expected histories before
    // the child actions. Never derive a signing target from disk bytes.
    let mut model = ok(ScopeJournal::prepare(identity, nz(1)))?;
    assert_eq!(
        expected_event(&mut model, ScopeEvent::Started)?.envelope(),
        floor.envelope()
    );
    let claim = expected_event(&mut model, ScopeEvent::RecoveryClaimed)?;
    let pending = if matches!(point, Point::Pending) {
        Some(expected_event(&mut model, ScopeEvent::ReapPending)?)
    } else {
        None
    };
    let durable = pending.as_ref().unwrap_or(&claim);

    let first_phase = match (point, matches!(cut, Cut::JournalGapLost)) {
        (Point::Claim, false) => "guarded_fault_claim",
        (Point::Pending, false) => "guarded_fault_pending",
        (Point::Claim, true) => "guarded_fault_claim_gap",
        (Point::Pending, true) => "guarded_fault_pending_gap",
    };
    let mut first = spawn_guarded(&stores, first_phase, &group, &worker, &custodian, &reader)?;
    channel::receive(
        &first.socket,
        if matches!(cut, Cut::JournalGapLost) {
            GAP_DURABLE
        } else {
            DURABLE
        },
        0,
    )?;
    // The durable marker comes from the actual journal-directory fsync
    // or post-commit hook, not from return of claim()/record_reap_pending().
    // No success response
    // is permitted while the child waits for the fixed control packet.
    assert!(!channel::ready(&first.socket, 0)?);
    assert_live(&scope, &worker)?;
    if cut.lost() {
        drop(peer.take());
    }
    if matches!(cut, Cut::ObserveLossThenCrash) {
        // Let the original process actually observe loss after its
        // durable write, then verify its blocked state before killing it.
        channel::send(&first.socket, RESUME, &[])?;
        channel::receive(&first.socket, BLOCKED, 0)?;
        assert!(!channel::ready(&first.socket, 0)?);
        assert_live(&scope, &worker)?;
    }
    first.child.kill()?;
    assert_eq!(first.wait()?.signal(), Some(libc::SIGKILL));
    assert_live(&scope, &worker)?;
    if matches!(cut, Cut::JournalGapLost) {
        // The helper rejects mismatching history and the old target
        // before an explicit, independently authorized exact repair.
        // Historical repair does not restore the now-lost lifeline.
        let prior = if matches!(point, Point::Pending) {
            &claim
        } else {
            &floor
        };
        repair_gap(&stores, identity, &floor, prior, durable)?;
        assert_live(&scope, &worker)?;
    }
    exact_checkpoint(&stores, identity, durable)?;
    stdfs::write(stores.0.join("trusted-floor"), durable.envelope())?;

    // For retained-custody controls, the new writer must still claim a
    // fresh epoch and independently observe a populated scope. For loss
    // cases, no new claim, observation, or reclamation may be recorded.
    let expected = if cut.lost() {
        None
    } else {
        expected_event(&mut model, ScopeEvent::RecoveryClaimed)?;
        Some(expected_event(&mut model, ScopeEvent::ReapPending)?)
    };
    let replacement_phase = match (point, cut.lost()) {
        (Point::Claim, true) => "guarded_lost_before_claim",
        (Point::Pending, true) => "guarded_lost_before",
        (Point::Claim, false) => "guarded_replacement_claim",
        (Point::Pending, false) => "guarded_replacement",
    };
    let mut second = spawn_guarded(
        &stores,
        replacement_phase,
        &group,
        &worker,
        &custodian,
        &reader,
    )?;
    if cut.lost() {
        channel::receive(&second.socket, BLOCKED, 0)?;
    } else {
        channel::receive(&second.socket, CLAIMED, 0)?;
        assert_live(&scope, &worker)?;
        channel::send(&second.socket, CONTINUE, &[])?;
        channel::receive(&second.socket, PENDING_CONFIRMED, 0)?;
    }
    assert_live(&scope, &worker)?;
    reap_owned_worker(&mut fixture, &scope, &worker)?;
    channel::send(&second.socket, REAPED, &[])?;
    channel::receive(&second.socket, ENDED, 0)?;
    assert!(second.wait()?.success());

    let expected = expected.as_ref().unwrap_or(durable);
    exact_checkpoint(&stores, identity, expected)?;
    let history = ok(ScopeJournal::decode(expected.history(), identity))?;
    assert_eq!(
        history.recorded_state(),
        if cut.lost() && matches!(point, Point::Claim) {
            RecordedState::Unknown
        } else {
            RecordedState::PendingReap
        }
    );
    assert_eq!(
        history.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    let mut reopened = open_pair(&stores.0, identity, expected.envelope())?;
    assert_eq!(
        reopened.commit_confirmed(
            identity,
            expected.owner_epoch(),
            expected.revision(),
            ScopeEvent::ReclamationObserved
        ),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::RecoveryClaimRequired
        )))
    );
    assert_eq!(reopened.last_confirmed().envelope(), expected.envelope());
    drop(reopened);
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&fixture.path)?;
    assert!(scope.observe().is_err());
    Ok(())
}

enum StorageCut {
    Durable,
    JournalGap,
    AnchorPending,
    EarlyAnchor(EarlyAnchorPhase),
    JournalPending(PendingJournalPhase),
    JournalRenamed,
    AnchorRenamed,
}

pub(super) fn guardian_child(root: &Path, phase: &str) -> TestResult {
    use PendingJournalPhase as P;
    use StorageCut as S;
    let (point, storage_cut) = match phase {
        "guarded_fault_claim" | "guarded_fault_claim_custodian_exit" => (Point::Claim, S::Durable),
        "guarded_fault_pending" | "guarded_fault_pending_custodian_exit" => {
            (Point::Pending, S::Durable)
        }
        "guarded_fault_claim_gap" => (Point::Claim, S::JournalGap),
        "guarded_fault_pending_gap" => (Point::Pending, S::JournalGap),
        "guarded_fault_claim_anchor_pending" => (Point::Claim, S::AnchorPending),
        "guarded_fault_pending_anchor_pending" => (Point::Pending, S::AnchorPending),
        "guarded_fault_claim_anchor_created" => {
            (Point::Claim, S::EarlyAnchor(EarlyAnchorPhase::Created))
        }
        "guarded_fault_pending_anchor_created" => {
            (Point::Pending, S::EarlyAnchor(EarlyAnchorPhase::Created))
        }
        "guarded_fault_claim_anchor_written" => {
            (Point::Claim, S::EarlyAnchor(EarlyAnchorPhase::Written))
        }
        "guarded_fault_pending_anchor_written" => {
            (Point::Pending, S::EarlyAnchor(EarlyAnchorPhase::Written))
        }
        "guarded_fault_claim_journal_renamed" => (Point::Claim, S::JournalRenamed),
        "guarded_fault_pending_journal_renamed" => (Point::Pending, S::JournalRenamed),
        "guarded_fault_claim_anchor_renamed" => (Point::Claim, S::AnchorRenamed),
        "guarded_fault_pending_anchor_renamed" => (Point::Pending, S::AnchorRenamed),
        "guarded_fault_claim_journal_created" => (Point::Claim, S::JournalPending(P::Created)),
        "guarded_fault_pending_journal_created" => (Point::Pending, S::JournalPending(P::Created)),
        "guarded_fault_claim_journal_written" => (Point::Claim, S::JournalPending(P::Written)),
        "guarded_fault_pending_journal_written" => (Point::Pending, S::JournalPending(P::Written)),
        "guarded_fault_claim_journal_file_synced" => {
            (Point::Claim, S::JournalPending(P::FileSynced))
        }
        "guarded_fault_pending_journal_file_synced" => {
            (Point::Pending, S::JournalPending(P::FileSynced))
        }
        _ => return Err("unknown guarded fault fixture phase".into()),
    };
    let Handoff {
        identity,
        floor,
        socket,
        worker,
        scope,
        custodian,
        reader,
    } = receive_handoff(root)?;
    let pair = open_pair(root, identity, &floor)?;
    assert_eq!(pair.last_confirmed().owner_epoch(), nz(1));
    assert_eq!(pair.last_confirmed().revision(), nz(2));
    assert_eq!(pair.last_confirmed().envelope(), floor);
    let fence = ok(CustodyFence::bind(
        Some(scope),
        Some(custodian),
        Some(reader),
    ))?;
    let mut guarded = ok(GuardedRecovery::attach(pair, fence))?;
    assert_eq!(
        guarded.record_reap_pending(),
        Err(RecoveryFenceError::ClaimRequired)
    );
    if matches!(point, Point::Pending) {
        assert_eq!(ok(guarded.claim(identity, nz(1), nz(2)))?, nz(2));
        assert_eq!(ok(guarded.observe())?.occupancy, Occupancy::Populated);
        assert!(!channel::ready(&worker, 0)?);
    }

    if !matches!(storage_cut, S::Durable) {
        // Arm an instance-local seam after any prerequisite claim. The
        // marker identifies the real storage boundary; none authorizes
        // the interrupted event or proceeding past the pause.
        let pause_socket = ok(fcntl_dupfd_cloexec(&socket, 3))?;
        let marker = match storage_cut {
            S::JournalGap => GAP_DURABLE,
            S::AnchorPending => ANCHOR_PENDING_DURABLE,
            S::EarlyAnchor(stage) => early_anchor_marker(stage),
            S::JournalPending(stage) => journal_pending_marker(stage),
            S::JournalRenamed => JOURNAL_RENAMED,
            S::AnchorRenamed => ANCHOR_RENAMED,
            S::Durable => unreachable!(),
        };
        let pause = move || {
            channel::send(&pause_socket, marker, &[])
                .map_err(|_| StoreError::Io(std::io::ErrorKind::BrokenPipe))?;
            // Never allow this deliberate fault to finish the commit.
            channel::receive(&pause_socket, b"never-sent", 0)
                .map_err(|_| StoreError::Io(std::io::ErrorKind::Interrupted))?;
            Err(StoreError::Io(std::io::ErrorKind::Interrupted))
        };
        match storage_cut {
            S::JournalGap => guarded.test_pause_after_journal_sync(pause),
            S::AnchorPending => guarded.test_pause_after_anchor_file_sync(pause),
            S::EarlyAnchor(stage) => guarded.test_pause_at_early_anchor(stage, pause),
            S::JournalPending(stage) => guarded.test_pause_at_journal_pending(stage, pause),
            S::JournalRenamed => guarded.test_pause_after_rename(false, pause),
            S::AnchorRenamed => guarded.test_pause_after_rename(true, pause),
            S::Durable => unreachable!(),
        }
        let result = match point {
            Point::Claim => guarded.claim(identity, nz(1), nz(2)),
            Point::Pending => guarded.record_reap_pending(),
        };
        return Err(
            format!("storage-interruption Guardian unexpectedly survived: {result:?}").into(),
        );
    }

    // The existing internal callbacks execute only after the normal
    // coordinated commit returns success and BEFORE the final custody
    // check. The callback intentionally blocks on a private test packet
    // so the parent can either SIGKILL here or arrange deterministic loss.
    let mut handshake: TestResult = Ok(());
    let pause = || {
        handshake = (|| {
            channel::send(&socket, DURABLE, &[])?;
            channel::receive(&socket, RESUME, 0)?;
            Ok(())
        })();
    };
    let result = match point {
        Point::Claim => guarded.test_claim_after_commit(identity, nz(1), nz(2), pause),
        Point::Pending => guarded.test_pending_after_commit(pause),
    };
    handshake?;
    // The runner resumes only after closing the unique original peer
    // or after actually killing and waiting for the original custodian.
    // Neither durable record permits a successful confirmation.
    let expected_loss = if phase.ends_with("_custodian_exit") {
        CustodyError::CustodianExited
    } else {
        CustodyError::LifelineUnavailable
    };
    assert_eq!(result, Err(RecoveryFenceError::Custody(expected_loss)));
    assert_eq!(guarded.observe(), Err(RecoveryFenceError::Unavailable));
    assert_eq!(
        guarded.claim(identity, nz(2), nz(3)),
        Err(RecoveryFenceError::Unavailable)
    );
    assert_eq!(
        guarded.record_reap_pending(),
        Err(RecoveryFenceError::Unavailable)
    );
    assert!(!channel::ready(&worker, 0)?);
    assert_not_wait_owner(&worker);
    channel::send(&socket, BLOCKED, &[])?;
    channel::receive(&socket, b"never-sent", 0)?;
    Err("fault Guardian unexpectedly survived".into())
}
