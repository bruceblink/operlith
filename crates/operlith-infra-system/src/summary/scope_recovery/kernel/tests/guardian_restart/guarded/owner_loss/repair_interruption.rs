//! Actual original owner loss followed by a second, independent process
//! crash inside CheckpointRepair. The repair children receive only private
//! approval files and a control socket, never custody or worker handles.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::CheckpointError;
pub(super) use crate::summary::scope_recovery::store::checkpoint::recovery::RepairPause;

const CHILD: &str = "summary::scope_recovery::kernel::tests::guardian_restart::guarded::owner_loss::repair_interruption::repair_child";
const PAUSED: &[u8] = b"repair-storage-paused";
const FINISHED_PENDING: &[u8] = b"repair-completed-confirmed-pending";
const FINISHED_MATCHED: &[u8] = b"repair-already-matched-synced";

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_gap_file_synced() -> TestResult {
    run_cases_with_repair(
        Boundary::JournalGap,
        Order::ConcurrentCrash,
        Some(RepairPause::FileSynced),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_gap_renamed() -> TestResult {
    run_cases_with_repair(
        Boundary::JournalGap,
        Order::ConcurrentCrash,
        Some(RepairPause::Renamed),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_pending_file_synced() -> TestResult {
    run_cases_with_repair(
        Boundary::AnchorPending,
        Order::ConcurrentCrash,
        Some(RepairPause::FileSynced),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_pending_renamed() -> TestResult {
    run_cases_with_repair(
        Boundary::AnchorPending,
        Order::ConcurrentCrash,
        Some(RepairPause::Renamed),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_gap_created() -> TestResult {
    run_cases_with_repair(
        Boundary::JournalGap,
        Order::ConcurrentCrash,
        Some(RepairPause::Created),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_gap_written() -> TestResult {
    run_cases_with_repair(
        Boundary::JournalGap,
        Order::ConcurrentCrash,
        Some(RepairPause::Written),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_gap_directory_synced() -> TestResult {
    run_cases_with_repair(
        Boundary::JournalGap,
        Order::ConcurrentCrash,
        Some(RepairPause::DirectorySynced),
    )
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_repair_reinterruption_pending_directory_synced() -> TestResult {
    run_cases_with_repair(
        Boundary::AnchorPending,
        Order::ConcurrentCrash,
        Some(RepairPause::DirectorySynced),
    )
}

pub(super) fn label(pause: Option<RepairPause>) -> &'static str {
    match pause {
        None => "none",
        Some(RepairPause::Created) => "created",
        Some(RepairPause::Written) => "written",
        Some(RepairPause::FileSynced) => "file-synced",
        Some(RepairPause::Renamed) => "renamed",
        Some(RepairPause::DirectorySynced) => "directory-synced",
    }
}

pub(super) fn parse(label: &str) -> TestResult<Option<RepairPause>> {
    match label {
        "none" => Ok(None),
        "created" => Ok(Some(RepairPause::Created)),
        "written" => Ok(Some(RepairPause::Written)),
        "file-synced" => Ok(Some(RepairPause::FileSynced)),
        "renamed" => Ok(Some(RepairPause::Renamed)),
        "directory-synced" => Ok(Some(RepairPause::DirectorySynced)),
        _ => Err("unknown repair pause".into()),
    }
}

pub(super) fn write_approval(
    stores: &PrivateStores,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
) -> TestResult {
    // Produced independently before either original child is spawned.
    // Neither approval originates from recovered disk history.
    stdfs::write(stores.0.join("repair-approved-floor"), before.envelope())?;
    stdfs::write(stores.0.join("repair-approved-target"), target.envelope())?;
    Ok(())
}

fn spawn(stores: &PrivateStores, phase: &str) -> TestResult<(ChildGuard, OwnedFd)> {
    let (parent, control) = ok(socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    ))?;
    let child = helper(CHILD)?
        .env("OPERLITH_REPAIR_LOSS_ROOT", &stores.0)
        .env("OPERLITH_REPAIR_LOSS_PHASE", phase)
        .stdin(Stdio::from(control))
        .spawn()?;
    Ok((ChildGuard(child), parent))
}

pub(super) fn run(
    stores: &PrivateStores,
    observer: &ObservedScope,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
    boundary: Boundary,
    pause: RepairPause,
) -> TestResult<Option<pending_evidence::RetainedPending>> {
    let identity = before.identity();
    let anchor = stores.anchor().join("scope-checkpoint.auth");
    let pending = stores.anchor().join("scope-checkpoint.next");
    let files = ok(JournalStore::inspect(&stores.journal()))?;
    assert_eq!(files.committed.as_deref(), Some(target.history()));
    assert!(files.pending.is_none());
    assert_eq!(stdfs::read(&anchor)?, before.envelope());
    match boundary {
        Boundary::JournalGap => assert!(!pending.exists()),
        Boundary::AnchorPending => {
            // A pre-existing pending file is resynced, not created or written.
            assert!(!matches!(
                pause,
                RepairPause::Created | RepairPause::Written
            ));
            assert_eq!(stdfs::read(&pending)?, target.envelope());
        }
        _ => return Err("invalid initial repair boundary".into()),
    }
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    let (mut first, control) = spawn(stores, label(Some(pause)))?;
    channel::receive(&control, PAUSED, 0)?;
    assert!(!channel::ready(&control, 0)?);
    // Repair actually owns the cooperative journal lock at this point.
    assert_eq!(
        JournalStore::inspect(&stores.journal()).err(),
        Some(StoreError::Locked)
    );
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    first.0.kill()?;
    assert_eq!(wait_child(&mut first.0)?.signal(), Some(libc::SIGKILL));
    assert!(channel::ready(&control, 0)?);
    let mut bytes = [0u8; 64];
    assert_eq!(ok(rustix::io::read(&control, &mut bytes[..]))?, 0);
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    assert_eq!(ok(JournalStore::inspect(&stores.journal()))?, files);

    // A second interrupted repair can create an empty pending file. It
    // is evidence, not an exact approved target. Keep it and exercise
    // both independent replacement states without attempting promotion.
    if matches!(pause, RepairPause::Created) {
        anchor_early::assert_empty_preserved(&stores.0, identity, before, target)?;
        return Ok(Some(pending_evidence::RetainedPending::EmptyAnchor));
    }
    let (visible, retry, marker) = match pause {
        RepairPause::Created => unreachable!(),
        RepairPause::Written | RepairPause::FileSynced => {
            assert_eq!(stdfs::read(&pending)?, target.envelope());
            assert_eq!(
                CheckpointStore::reopen(
                    &stores.anchor(),
                    &stores.journal(),
                    &KEY,
                    identity,
                    before.envelope()
                )
                .err(),
                Some(CheckpointError::Journal(StoreError::PendingWrite))
            );
            (before, "finish-pending", FINISHED_PENDING)
        }
        RepairPause::Renamed | RepairPause::DirectorySynced => {
            assert!(!pending.exists());
            exact_checkpoint(stores, identity, target)?;
            (target, "finish-matched", FINISHED_MATCHED)
        }
    };
    assert_eq!(stdfs::read(&anchor)?, visible.envelope());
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
    assert_eq!(stdfs::read(&anchor)?, visible.envelope());
    match pause {
        RepairPause::Created => unreachable!(),
        RepairPause::Written | RepairPause::FileSynced => {
            assert_eq!(stdfs::read(&pending)?, target.envelope());
        }
        RepairPause::Renamed | RepairPause::DirectorySynced => assert!(!pending.exists()),
    }
    // A fresh process acquires new locks, revalidates independent exact
    // approval and synchronizes the remaining files before responding.
    let (mut second, control) = spawn(stores, retry)?;
    channel::receive(&control, marker, 0)?;
    assert!(wait_child(&mut second.0)?.success());
    assert_eq!(ok(JournalStore::inspect(&stores.journal()))?, files);
    assert_eq!(stdfs::read(anchor)?, target.envelope());
    assert!(!pending.exists());
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    exact_checkpoint(stores, identity, target)?;
    Ok(None)
}

#[test]
#[ignore = "private independent repair process only"]
fn repair_child() -> TestResult {
    let root = PathBuf::from(std::env::var("OPERLITH_REPAIR_LOSS_ROOT")?);
    let mode = std::env::var("OPERLITH_REPAIR_LOSS_PHASE")?;
    let identity: ScopeIdentity =
        serde_json::from_slice(&stdfs::read(root.join("expected-identity"))?)?;
    let floor = stdfs::read(root.join("repair-approved-floor"))?;
    let target = stdfs::read(root.join("repair-approved-target"))?;
    let repair = ok(CheckpointRepair::open(
        &root.join("journal"),
        &root.join("anchor"),
        &KEY,
        identity,
        &floor,
        &target,
    ))?;
    let socket = std::io::stdin();
    let (expected, marker) = match mode.as_str() {
        "finish-pending" => (
            RepairOutcome::CompletedConfirmedPendingCheckpoint,
            FINISHED_PENDING,
        ),
        "finish-matched" => (RepairOutcome::AlreadyMatched, FINISHED_MATCHED),
        _ => {
            let pause = parse(&mode)?.ok_or("missing repair boundary")?;
            let result = repair.test_complete_paused(pause, || {
                channel::send(&socket, PAUSED, &[])
                    .map_err(|_| StoreError::Io(std::io::ErrorKind::BrokenPipe))?;
                channel::receive(&socket, b"never-sent", 0)
                    .map_err(|_| StoreError::Io(std::io::ErrorKind::Interrupted))?;
                Err(StoreError::Io(std::io::ErrorKind::Interrupted))
            });
            return Err(format!("repair unexpectedly survived: {result:?}").into());
        }
    };
    assert_eq!(ok(repair.complete())?, expected);
    channel::send(&socket, marker, &[])?;
    Ok(())
}
