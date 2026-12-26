use super::*;
use crate::summary::scope_recovery::{
    JournalError, ScopeEvent, ScopeJournal,
    store::{
        JournalStore,
        checkpoint::{
            CheckpointStore,
            coordination::{CoordinatedJournal, CoordinationError},
            seal_confirmed,
        },
    },
};
use std::{
    fs as stdfs, io,
    num::NonZeroU64,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const KEY: [u8; 32] = [0x79; 32];
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> io::Result<Self> {
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!(
                "operlith-repair-test-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            match stdfs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => {
                    let fixture = Self(path);
                    for name in ["journal", "anchor"] {
                        stdfs::DirBuilder::new()
                            .mode(0o700)
                            .create(fixture.0.join(name))?;
                    }
                    return Ok(fixture);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other(
            "could not create private fixture directories",
        ))
    }
    fn journal(&self) -> PathBuf {
        self.0.join("journal")
    }
    fn anchor(&self) -> PathBuf {
        self.0.join("anchor")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir_all(&self.0);
    }
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap_or(NonZeroU64::MIN)
}
fn id() -> ScopeIdentity {
    ScopeIdentity {
        scope_id: [1; 16],
        boot_id: [2; 16],
        cgroup_namespace_inode: nz(3),
        mount_id: nz(4),
        directory_device: 5,
        directory_inode: nz(6),
        resource_generation: nz(7),
    }
}
fn ok<T, E: std::fmt::Debug>(r: Result<T, E>) -> TestResult<T> {
    r.map_err(|e| format!("fixture: {e:?}").into())
}
fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut file = stdfs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
type InitializedFixture = (JournalStore, Vec<u8>, Vec<u8>, Vec<u8>);

fn initialize(f: &Fixture) -> TestResult<InitializedFixture> {
    // The authoritative test model is independent of the files being repaired.
    let mut model = ok(ScopeJournal::prepare(id(), nz(1)))?;
    let initial = ok(seal_confirmed(&KEY, id(), &ok(model.encode())?))?;
    ok(model.append(id(), nz(1), nz(1), ScopeEvent::Started))?;
    let target = ok(seal_confirmed(&KEY, id(), &ok(model.encode())?))?;
    ok(model.append(id(), nz(1), nz(2), ScopeEvent::StopRequested))?;
    let later = ok(seal_confirmed(&KEY, id(), &ok(model.encode())?))?;
    let writer = ok(JournalStore::initialize(&f.journal(), id(), nz(1)))?;
    let anchor = ok(CheckpointStore::initialize(
        &f.anchor(),
        &f.journal(),
        &KEY,
        id(),
        initial.history(),
    ))?;
    drop(anchor);
    Ok((
        writer,
        initial.envelope().to_vec(),
        target.envelope().to_vec(),
        later.envelope().to_vec(),
    ))
}
fn gap(f: &Fixture) -> TestResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let (mut writer, initial, target, later) = initialize(f)?;
    ok(writer.append(id(), nz(1), nz(1), ScopeEvent::Started))?;
    drop(writer);
    Ok((initial, target, later))
}
fn open(f: &Fixture, floor: &[u8], target: &[u8]) -> Result<CheckpointRepair, RepairError> {
    CheckpointRepair::open(&f.journal(), &f.anchor(), &KEY, id(), floor, target)
}
fn assert_reopened_requires_new_claim(f: &Fixture, target: &[u8]) -> TestResult {
    let anchor = ok(CheckpointStore::reopen(
        &f.anchor(),
        &f.journal(),
        &KEY,
        id(),
        target,
    ))?;
    let writer = ok(JournalStore::reopen_authenticated(
        &f.journal(),
        id(),
        anchor.confirmed(),
    ))?;
    let mut pair = ok(CoordinatedJournal::attach(writer, anchor))?;
    assert_eq!(pair.last_confirmed().envelope(), target);
    assert_eq!(
        pair.commit_confirmed(id(), nz(1), nz(2), ScopeEvent::StopRequested),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::RecoveryClaimRequired
        )))
    );
    ok(pair.commit_confirmed(id(), nz(1), nz(2), ScopeEvent::RecoveryClaimed))?;
    assert_eq!(pair.last_confirmed().owner_epoch(), nz(2));
    Ok(())
}

#[test]
fn repair_installs_only_independently_confirmed_checkpoint_and_keeps_journal() -> TestResult {
    let f = Fixture::new()?;
    let (initial, target, _) = gap(&f)?;
    let original = stdfs::read(f.journal().join(COMMITTED))?;
    let repair = ok(open(&f, &initial, &target))?;
    assert_eq!(
        JournalStore::inspect(&f.journal()).err(),
        Some(StoreError::Locked)
    );
    assert_eq!(
        CheckpointStore::reopen(&f.anchor(), &f.journal(), &KEY, id(), &initial).err(),
        Some(CheckpointError::Journal(StoreError::Locked))
    );
    assert_eq!(
        ok(repair.complete())?,
        RepairOutcome::InstalledConfirmedCheckpoint
    );
    assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, original);
    assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, target);
    assert!(!f.anchor().join(PENDING_ANCHOR).exists());
    assert_eq!(
        ok(ok(open(&f, &target, &target))?.complete())?,
        RepairOutcome::AlreadyMatched
    );
    assert_reopened_requires_new_claim(&f, &target)
}

#[test]
fn exact_confirmed_pending_can_be_completed_without_signing_new_history() -> TestResult {
    let f = Fixture::new()?;
    let (initial, target, _) = gap(&f)?;
    put(&f.anchor().join(PENDING_ANCHOR), &target)?;
    let original = stdfs::read(f.journal().join(COMMITTED))?;
    let outcome = ok(ok(open(&f, &initial, &target))?.complete())?;
    assert_eq!(outcome, RepairOutcome::CompletedConfirmedPendingCheckpoint);
    assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, target);
    assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, original);
    assert!(!f.anchor().join(PENDING_ANCHOR).exists());
    assert_reopened_requires_new_claim(&f, &target)
}

#[test]
fn invalid_target_floor_and_unconfirmed_journal_gap_are_inert() -> TestResult {
    let f = Fixture::new()?;
    let (initial, target, later) = gap(&f)?;
    let original = stdfs::read(f.journal().join(COMMITTED))?;
    let mut tampered = target.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    assert_eq!(
        open(&f, &initial, &tampered).err(),
        Some(RepairError::Checkpoint(
            CheckpointError::AuthenticationFailed
        ))
    );
    assert_eq!(
        open(&f, &later, &target).err(),
        Some(RepairError::Checkpoint(CheckpointError::NotAnExtension))
    );
    assert_eq!(
        open(&f, &initial, &initial).err(),
        Some(RepairError::JournalDoesNotMatchTarget)
    );
    assert_eq!(
        open(&f, &initial, &later).err(),
        Some(RepairError::JournalDoesNotMatchTarget)
    );
    assert_eq!(
        CheckpointRepair::open(
            &f.journal(),
            &f.anchor(),
            &[0x19; 32],
            id(),
            &initial,
            &target
        )
        .err(),
        Some(RepairError::Checkpoint(
            CheckpointError::AuthenticationFailed
        ))
    );
    assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, original);
    assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, initial);
    assert!(!f.anchor().join(PENDING_ANCHOR).exists());
    Ok(())
}

#[test]
fn unsupported_pending_records_preserve_every_byte() -> TestResult {
    let f = Fixture::new()?;
    let (initial, target, later) = gap(&f)?;
    let pending = f.anchor().join(PENDING_ANCHOR);
    put(&pending, b"incomplete")?;
    assert_eq!(
        open(&f, &initial, &target).err(),
        Some(RepairError::UnexpectedAnchorPending)
    );
    assert_eq!(stdfs::read(&pending)?, b"incomplete");
    stdfs::write(&pending, &later)?;
    assert_eq!(
        open(&f, &initial, &target).err(),
        Some(RepairError::UnexpectedAnchorPending)
    );
    assert_eq!(stdfs::read(&pending)?, later);
    // Only fixture setup modifies the evidence, not the repair API.
    stdfs::remove_file(&pending)?;
    put(&f.journal().join(PENDING), b"unconfirmed")?;
    assert_eq!(
        open(&f, &initial, &target).err(),
        Some(RepairError::UnexpectedJournalPending)
    );
    assert_eq!(stdfs::read(f.journal().join(PENDING))?, b"unconfirmed");
    assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, initial);
    Ok(())
}

#[test]
fn rejects_divergent_and_multi_revision_predecessors() -> TestResult {
    let f = Fixture::new()?;
    let (mut writer, initial, target, later) = initialize(&f)?;
    ok(writer.append(id(), nz(1), nz(1), ScopeEvent::Started))?;
    ok(writer.append(id(), nz(1), nz(2), ScopeEvent::StopRequested))?;
    drop(writer);
    assert_eq!(
        open(&f, &initial, &later).err(),
        Some(RepairError::AnchorNotImmediatePredecessor)
    );
    let initial_model = ok(verify(&KEY, id(), &initial))?;
    let mut alternative = ok(ScopeJournal::decode(initial_model.history(), id()))?;
    ok(alternative.append(id(), nz(1), nz(1), ScopeEvent::RecoveryClaimed))?;
    let alternative = ok(seal_confirmed(&KEY, id(), &ok(alternative.encode())?))?;
    stdfs::write(f.anchor().join(ANCHOR), alternative.envelope())?;
    assert_eq!(
        open(&f, &initial, &later).err(),
        Some(RepairError::AnchorNotImmediatePredecessor)
    );
    // A newer/divergent anchor must not be replaced by an older target.
    stdfs::write(
        f.journal().join(COMMITTED),
        ok(verify(&KEY, id(), &target))?.history(),
    )?;
    assert_eq!(
        open(&f, &initial, &target).err(),
        Some(RepairError::AnchorNotImmediatePredecessor)
    );
    assert_eq!(
        stdfs::read(f.anchor().join(ANCHOR))?,
        alternative.envelope()
    );
    Ok(())
}

#[test]
fn detects_changed_snapshot_and_refuses_reuse_after_failure() -> TestResult {
    let f = Fixture::new()?;
    let (initial, target, _) = gap(&f)?;
    let mut repair = ok(open(&f, &initial, &target))?;
    put(&f.anchor().join(PENDING_ANCHOR), b"unexpected")?;
    assert_eq!(
        repair.complete_with(|_| Ok(())),
        Err(RepairError::UnexpectedAnchorPending)
    );
    assert_eq!(
        repair.complete_with(|_| Ok(())),
        Err(RepairError::NeedsReconciliation)
    );
    assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, initial);
    assert_eq!(stdfs::read(f.anchor().join(PENDING_ANCHOR))?, b"unexpected");
    Ok(())
}

#[test]
fn injected_rename_failure_preserves_uncertainty_and_fresh_inspection() -> TestResult {
    for pending in [false, true] {
        let f = Fixture::new()?;
        let (initial, target, _) = gap(&f)?;
        if pending {
            put(&f.anchor().join(PENDING_ANCHOR), &target)?;
        }
        let mut repair = ok(open(&f, &initial, &target))?;
        let fault = StoreError::Io(io::ErrorKind::Other);
        assert_eq!(
            repair.complete_with(|phase| if phase == PersistPhase::Renamed {
                Err(fault)
            } else {
                Ok(())
            }),
            Err(RepairError::Checkpoint(CheckpointError::Journal(fault)))
        );
        assert_eq!(
            repair.complete_with(|_| Ok(())),
            Err(RepairError::NeedsReconciliation)
        );
        drop(repair);
        assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, target);
        assert_eq!(
            ok(ok(open(&f, &initial, &target))?.complete())?,
            RepairOutcome::AlreadyMatched
        );
    }
    Ok(())
}

mod interruption;
