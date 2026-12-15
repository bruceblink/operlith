//! Real Guardian replacement composed with the narrow GuardedRecovery
//! API. The surviving fixed custodian retains the original scope, worker
//! and custodian pidfds, and both ends of a dedicated silent lifeline.
//! Only the reader is duplicated to either Guardian; the unique peer is
//! never transferred. No observation grants actual wait/signal authority.
use super::*;
use crate::summary::scope_recovery::kernel::custody::{
    CustodyError, CustodyFence, GuardedRecovery, RecoveryFenceError,
};
use rustix::process::{PidfdFlags, getpid, pidfd_open};
use std::os::unix::net::UnixStream;

mod fault;
mod owner_loss;

const CUSTODY: &[u8] = b"original-custody-handles";
const CONTINUE: &[u8] = b"continue-guarded-observation";
const BLOCKED: &[u8] = b"guarded-observation-blocked";
const ENDED: &[u8] = b"guarded-observation-ended";

#[derive(Clone, Copy)]
enum Case {
    Confirmed,
    Gap,
    LostBeforeAttach,
    LostAfterClaim,
    StaleClaim,
}

impl Case {
    fn replacement(self) -> &'static str {
        match self {
            Self::Confirmed | Self::Gap => "guarded_replacement",
            Self::LostBeforeAttach => "guarded_lost_before",
            Self::LostAfterClaim => "guarded_lost_after",
            Self::StaleClaim => "guarded_stale",
        }
    }
    fn claims(self) -> bool {
        matches!(self, Self::Confirmed | Self::Gap | Self::LostAfterClaim)
    }
    fn records_pending(self) -> bool {
        matches!(self, Self::Confirmed | Self::Gap)
    }
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_pending_with_retained_lifeline() -> TestResult {
    run(Case::Confirmed)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_replacement_after_exact_gap_repair() -> TestResult {
    run(Case::Gap)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_lifeline_loss_before_attach() -> TestResult {
    run(Case::LostBeforeAttach)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_lifeline_loss_after_claim() -> TestResult {
    run(Case::LostAfterClaim)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup, pidfd and SCM_RIGHTS support"]
fn actual_guardian_restart_guarded_stale_claim_cannot_retry() -> TestResult {
    run(Case::StaleClaim)
}

fn spawn_guarded(
    stores: &PrivateStores,
    phase: &str,
    scope: &OwnedFd,
    worker: &OwnedFd,
    custodian: &OwnedFd,
    reader: &UnixStream,
) -> TestResult<Guardian> {
    let guardian = Guardian::spawn(stores, phase, scope, worker)?;
    // Two exact two-fd packets; use the original bounded ancillary
    // reader rather than permitting an unbounded number of descriptors.
    channel::send(
        &guardian.socket,
        CUSTODY,
        &[custodian.as_fd(), reader.as_fd()],
    )?;
    Ok(guardian)
}

fn run(case: Case) -> TestResult {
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
    // Keep the original reader for transfer after Guardian death, and
    // keep the unique silent peer solely here. Never create a replacement.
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

    // Independent expected history, built ahead of the child actions.
    let mut model = ok(ScopeJournal::prepare(identity, nz(1)))?;
    assert_eq!(
        expected_event(&mut model, ScopeEvent::Started)?.envelope(),
        floor.envelope()
    );
    let claim = expected_event(&mut model, ScopeEvent::RecoveryClaimed)?;
    let pending = expected_event(&mut model, ScopeEvent::ReapPending)?;
    let mut first = if matches!(case, Case::Gap) {
        // Deliberate journal-only fault injection retains the existing
        // raw-store path; GuardedRecovery cannot acknowledge such a gap.
        let g = Guardian::spawn(&stores, "first_pending_gap", &group, &worker)?;
        channel::receive(&g.socket, GAP_DURABLE, 0)?;
        g
    } else {
        let g = spawn_guarded(
            &stores,
            "guarded_first_pending",
            &group,
            &worker,
            &custodian,
            &reader,
        )?;
        channel::receive(&g.socket, PENDING_CONFIRMED, 0)?;
        g
    };
    first.child.kill()?;
    assert_eq!(first.wait()?.signal(), Some(libc::SIGKILL));
    assert_live(&scope, &worker)?;
    if matches!(case, Case::Gap) {
        repair_gap(&stores, identity, &floor, &claim, &pending)?;
        assert_live(&scope, &worker)?;
    }
    exact_checkpoint(&stores, identity, &pending)?;
    stdfs::write(stores.0.join("trusted-floor"), pending.envelope())?;

    let expected = if case.claims() {
        let new_claim = expected_event(&mut model, ScopeEvent::RecoveryClaimed)?;
        if case.records_pending() {
            expected_event(&mut model, ScopeEvent::ReapPending)?
        } else {
            new_claim
        }
    } else {
        pending
    };
    if matches!(case, Case::LostBeforeAttach) {
        drop(peer.take());
    }
    let mut second = spawn_guarded(
        &stores,
        case.replacement(),
        &group,
        &worker,
        &custodian,
        &reader,
    )?;
    if case.claims() {
        channel::receive(&second.socket, CLAIMED, 0)?;
        assert_live(&scope, &worker)?;
        if matches!(case, Case::LostAfterClaim) {
            drop(peer.take());
        }
        // Control messages use the private packet socket, never the
        // silent custody lifeline.
        channel::send(&second.socket, CONTINUE, &[])?;
    }
    channel::receive(
        &second.socket,
        if case.records_pending() {
            PENDING_CONFIRMED
        } else {
            BLOCKED
        },
        0,
    )?;
    assert_live(&scope, &worker)?;

    // Only the independent custodian can perform this actual wait.
    // No success, block or pending record may implicitly stop the worker.
    reap_owned_worker(&mut fixture, &scope, &worker)?;
    channel::send(&second.socket, REAPED, &[])?;
    channel::receive(&second.socket, ENDED, 0)?;
    assert!(second.wait()?.success());
    exact_checkpoint(&stores, identity, &expected)?;
    let stored = ok(ScopeJournal::decode(expected.history(), identity))?;
    assert_eq!(
        stored.recorded_state(),
        if matches!(case, Case::LostAfterClaim) {
            RecordedState::Unknown
        } else {
            RecordedState::PendingReap
        }
    );
    assert_eq!(
        stored.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    // Even observed empty scope and the custodian's actual wait do not
    // give GuardedRecovery a ReclamationObserved operation.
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

struct Handoff {
    identity: ScopeIdentity,
    floor: Vec<u8>,
    socket: std::io::Stdin,
    worker: OwnedFd,
    scope: ObservedScope,
    custodian: OwnedFd,
    reader: UnixStream,
}

fn receive_handoff(root: &Path) -> TestResult<Handoff> {
    let identity: ScopeIdentity =
        serde_json::from_slice(&stdfs::read(root.join("expected-identity"))?)?;
    let floor = stdfs::read(root.join("trusted-floor"))?;
    let socket = std::io::stdin();
    let mut fds = channel::receive(&socket, HANDOFF, 2)?;
    let worker = fds.pop().ok_or("missing worker pidfd")?;
    let group = fds.pop().ok_or("missing scope fd")?;
    let mut custody = channel::receive(&socket, CUSTODY, 2)?;
    let reader = UnixStream::from(custody.pop().ok_or("missing original lifeline")?);
    let custodian = custody.pop().ok_or("missing original custodian pidfd")?;
    let scope = ok(ObservedScope::bind(group, identity))?;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(&worker, 0)?);
    assert_not_wait_owner(&worker);
    assert!(!channel::ready(&custodian, 0)?);
    assert_not_wait_owner(&custodian);

    Ok(Handoff {
        identity,
        floor,
        socket,
        worker,
        scope,
        custodian,
        reader,
    })
}

pub(super) fn guardian_child(root: &Path, phase: &str) -> TestResult {
    if phase.starts_with("guarded_fault_") {
        return fault::guardian_child(root, phase);
    }
    let (epoch, revision) = match phase {
        "guarded_first_pending" => (nz(1), nz(2)),
        "guarded_replacement_claim" | "guarded_lost_before_claim" => (nz(2), nz(3)),
        "guarded_replacement" | "guarded_lost_before" | "guarded_lost_after" | "guarded_stale" => {
            (nz(2), nz(4))
        }
        _ => return Err("unknown guarded fixture phase".into()),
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
    assert_eq!(pair.last_confirmed().owner_epoch(), epoch);
    assert_eq!(pair.last_confirmed().revision(), revision);
    let fence = CustodyFence::bind(Some(scope), Some(custodian), Some(reader));
    if matches!(phase, "guarded_lost_before" | "guarded_lost_before_claim") {
        assert!(matches!(fence, Err(CustodyError::LifelineUnavailable)));
        assert_eq!(pair.last_confirmed().envelope(), floor);
        channel::send(&socket, BLOCKED, &[])?;
        receive_reaped(&socket, &worker)?;
        channel::send(&socket, ENDED, &[])?;
        return Ok(());
    }
    let mut guarded = ok(GuardedRecovery::attach(pair, ok(fence)?))?;
    assert_eq!(
        guarded.record_reap_pending(),
        Err(RecoveryFenceError::ClaimRequired)
    );
    if phase == "guarded_stale" {
        assert_eq!(
            guarded.claim(identity, nz(1), nz(2)),
            Err(RecoveryFenceError::Journal(CoordinationError::Journal(
                StoreError::Journal(JournalError::StaleOwner)
            )))
        );
        assert_eq!(
            guarded.claim(identity, epoch, revision),
            Err(RecoveryFenceError::Unavailable)
        );
        assert_eq!(
            guarded.record_reap_pending(),
            Err(RecoveryFenceError::Unavailable)
        );
        channel::send(&socket, BLOCKED, &[])?;
        receive_reaped(&socket, &worker)?;
        assert_eq!(guarded.observe(), Err(RecoveryFenceError::Unavailable));
        channel::send(&socket, ENDED, &[])?;
        return Ok(());
    }
    let next_epoch = ok(guarded.claim(identity, epoch, revision))?;
    assert_eq!(next_epoch.get(), epoch.get() + 1);
    assert_eq!(
        guarded.claim(identity, epoch, revision),
        Err(RecoveryFenceError::AlreadyClaimed)
    );
    if phase != "guarded_first_pending" {
        channel::send(&socket, CLAIMED, &[])?;
        channel::receive(&socket, CONTINUE, 0)?;
    }
    if phase == "guarded_lost_after" {
        assert_eq!(
            guarded.record_reap_pending(),
            Err(RecoveryFenceError::Custody(
                CustodyError::LifelineUnavailable
            ))
        );
        assert_eq!(
            guarded.record_reap_pending(),
            Err(RecoveryFenceError::Unavailable)
        );
        channel::send(&socket, BLOCKED, &[])?;
        receive_reaped(&socket, &worker)?;
        assert_eq!(guarded.observe(), Err(RecoveryFenceError::Unavailable));
        channel::send(&socket, ENDED, &[])?;
        return Ok(());
    }
    assert_eq!(ok(guarded.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(&worker, 0)?);
    assert_eq!(ok(guarded.record_reap_pending())?.get(), revision.get() + 2);
    assert_eq!(
        guarded.record_reap_pending(),
        Err(RecoveryFenceError::ReapPendingAlreadyRecorded)
    );
    channel::send(&socket, PENDING_CONFIRMED, &[])?;
    if phase == "guarded_first_pending" {
        channel::receive(&socket, b"never-sent", 0)?;
        return Err("first guarded Guardian unexpectedly survived".into());
    }
    receive_reaped(&socket, &worker)?;
    assert_eq!(ok(guarded.observe())?.occupancy, Occupancy::EmptyObserved);
    assert_eq!(
        guarded.record_reap_pending(),
        Err(RecoveryFenceError::ReapPendingAlreadyRecorded)
    );
    channel::send(&socket, ENDED, &[])?;
    Ok(())
}

fn receive_reaped(socket: &impl AsFd, worker: &OwnedFd) -> TestResult {
    channel::receive(socket, REAPED, 0)?;
    assert!(channel::ready(worker, 0)?);
    assert_not_wait_owner(worker);
    Ok(())
}
