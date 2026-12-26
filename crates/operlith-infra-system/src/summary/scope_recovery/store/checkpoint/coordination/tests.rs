use super::*;
use crate::summary::scope_recovery::store::checkpoint::{CommittedRelation, PendingRelation};
use crate::summary::scope_recovery::{JournalError, RecordedState};
use std::{
    fs as stdfs, io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const KEY: [u8; 32] = [0x75; 32];
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> io::Result<Self> {
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!(
                "operlith-coordination-test-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed),
            ));
            match stdfs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => {
                    let fixture = Self(path);
                    for subdir in ["journal", "anchor"] {
                        stdfs::DirBuilder::new()
                            .mode(0o700)
                            .create(fixture.0.join(subdir))?;
                    }
                    return Ok(fixture);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other(
            "could not allocate private fixture directory",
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

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap_or(NonZeroU64::MIN)
}
fn identity() -> ScopeIdentity {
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
fn result<T, E: std::fmt::Debug>(value: Result<T, E>) -> TestResult<T> {
    value.map_err(|error| format!("fixture: {error:?}").into())
}
fn initialize(fixture: &Fixture) -> TestResult<CoordinatedJournal<'static>> {
    let writer = result(JournalStore::initialize(
        &fixture.journal(),
        identity(),
        nz(1),
    ))?;
    let anchor = result(CheckpointStore::initialize(
        &fixture.anchor(),
        &fixture.journal(),
        &KEY,
        identity(),
        writer.checkpoint_bytes(),
    ))?;
    result(CoordinatedJournal::attach(writer, anchor))
}
fn reopen(fixture: &Fixture, floor: &[u8]) -> TestResult<CoordinatedJournal<'static>> {
    let anchor = result(CheckpointStore::reopen(
        &fixture.anchor(),
        &fixture.journal(),
        &KEY,
        identity(),
        floor,
    ))?;
    let writer = result(JournalStore::reopen_authenticated(
        &fixture.journal(),
        identity(),
        anchor.confirmed(),
    ))?;
    result(CoordinatedJournal::attach(writer, anchor))
}
fn commit(pair: &mut CoordinatedJournal<'_>, event: ScopeEvent) -> Result<(), CoordinationError> {
    let current = pair.last_confirmed();
    pair.commit_confirmed(
        current.identity(),
        current.owner_epoch(),
        current.revision(),
        event,
    )
}

#[test]
fn joint_commit_advances_both_exact_histories_and_requires_new_recovery_claim() -> TestResult {
    let fixture = Fixture::new()?;
    let mut pair = initialize(&fixture)?;
    let initial = pair.last_confirmed().envelope().to_vec();
    result(commit(&mut pair, ScopeEvent::Started))?;
    assert_eq!(pair.last_confirmed().revision(), nz(2));
    assert_eq!(
        stdfs::read(fixture.journal().join(COMMITTED))?,
        pair.last_confirmed().history()
    );
    assert_eq!(
        stdfs::read(fixture.anchor().join(ANCHOR))?,
        pair.last_confirmed().envelope()
    );
    assert!(!pair.needs_reconciliation());
    let current = pair.last_confirmed().envelope().to_vec();
    assert_eq!(
        pair.commit_confirmed(identity(), nz(1), nz(1), ScopeEvent::StopRequested),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::StaleRevision
        )))
    );
    assert_eq!(
        pair.commit_confirmed(identity(), nz(2), nz(2), ScopeEvent::StopRequested),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::StaleOwner
        )))
    );
    assert_eq!(pair.last_confirmed().envelope(), current);
    assert!(!pair.needs_reconciliation());
    assert_eq!(
        JournalStore::inspect(&fixture.journal()).err(),
        Some(StoreError::Locked)
    );
    assert_eq!(
        CheckpointStore::reopen(
            &fixture.anchor(),
            &fixture.journal(),
            &KEY,
            identity(),
            &initial
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::Locked))
    );
    drop(pair);
    let mut pair = reopen(&fixture, &initial)?;
    assert_eq!(pair.last_confirmed().envelope(), current);
    assert_eq!(
        commit(&mut pair, ScopeEvent::StopRequested),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::RecoveryClaimRequired
        )))
    );
    result(commit(&mut pair, ScopeEvent::RecoveryClaimed))?;
    assert_eq!(pair.last_confirmed().owner_epoch(), nz(2));
    assert_eq!(
        pair.journal.journal().recorded_state(),
        RecordedState::Unknown
    );
    assert_eq!(
        commit(&mut pair, ScopeEvent::Started),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::InvalidTransition
        )))
    );
    Ok(())
}

#[test]
fn attach_rejects_unanchored_extension_without_signing_it() -> TestResult {
    let fixture = Fixture::new()?;
    let mut pair = initialize(&fixture)?;
    let initial = pair.last_confirmed().envelope().to_vec();
    // Deliberately use the lower-level fixture writer to construct a gap.
    result(
        pair.journal
            .append(identity(), nz(1), nz(1), ScopeEvent::Started),
    )?;
    let journal_bytes = pair.journal.checkpoint_bytes().to_vec();
    drop(pair);
    let anchor = result(CheckpointStore::reopen(
        &fixture.anchor(),
        &fixture.journal(),
        &KEY,
        identity(),
        &initial,
    ))?;
    let writer = result(JournalStore::reopen_authenticated(
        &fixture.journal(),
        identity(),
        anchor.confirmed(),
    ))?;
    assert_eq!(
        CoordinatedJournal::attach(writer, anchor).err(),
        Some(CoordinationError::HistoriesDiffer)
    );
    assert_eq!(
        stdfs::read(fixture.journal().join(COMMITTED))?,
        journal_bytes
    );
    assert_eq!(stdfs::read(fixture.anchor().join(ANCHOR))?, initial);
    Ok(())
}

#[test]
fn anchor_preflight_failure_leaves_journal_unchanged_and_blocks_writer() -> TestResult {
    let fixture = Fixture::new()?;
    let mut pair = initialize(&fixture)?;
    let initial = pair.last_confirmed().history().to_vec();
    let anchor = pair.last_confirmed().envelope().to_vec();
    let pending = fixture.anchor().join(PENDING_ANCHOR);
    use std::io::Write;
    let mut file = stdfs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&pending)?;
    file.write_all(b"interrupted")?;
    file.sync_all()?;
    drop(file);
    assert_eq!(
        commit(&mut pair, ScopeEvent::Started),
        Err(CoordinationError::Checkpoint(CheckpointError::Journal(
            StoreError::PendingWrite
        )))
    );
    assert!(pair.needs_reconciliation());
    assert_eq!(stdfs::read(fixture.journal().join(COMMITTED))?, initial);
    assert_eq!(stdfs::read(fixture.anchor().join(ANCHOR))?, anchor);
    assert_eq!(stdfs::read(&pending)?, b"interrupted");
    // Only the test fixture removes the file; the failed live writer
    // still cannot continue after an external change.
    stdfs::remove_file(pending)?;
    assert_eq!(
        commit(&mut pair, ScopeEvent::Started),
        Err(CoordinationError::NeedsReconciliation)
    );
    Ok(())
}

#[test]
fn checkpoint_failure_after_journal_sync_does_not_acknowledge_or_retry() -> TestResult {
    let fixture = Fixture::new()?;
    let mut pair = initialize(&fixture)?;
    let old_history = pair.last_confirmed().history().to_vec();
    let old_envelope = pair.last_confirmed().envelope().to_vec();
    let fault = StoreError::Io(io::ErrorKind::Other);
    assert_eq!(
        pair.commit_with(
            identity(),
            nz(1),
            nz(1),
            ScopeEvent::Started,
            |_| Ok(()),
            |phase| if phase == PersistPhase::FileSynced {
                Err(fault)
            } else {
                Ok(())
            }
        ),
        Err(CoordinationError::Checkpoint(CheckpointError::Journal(
            fault
        )))
    );
    assert!(pair.needs_reconciliation());
    assert_eq!(pair.last_confirmed().envelope(), old_envelope);
    let journal = stdfs::read(fixture.journal().join(COMMITTED))?;
    assert_ne!(journal, old_history);
    assert!(journal.starts_with(&old_history));
    assert_eq!(stdfs::read(fixture.anchor().join(ANCHOR))?, old_envelope);
    assert!(fixture.anchor().join(PENDING_ANCHOR).is_file());
    assert_eq!(
        commit(&mut pair, ScopeEvent::Started),
        Err(CoordinationError::NeedsReconciliation)
    );
    drop(pair);
    assert_eq!(
        CheckpointStore::reopen(
            &fixture.anchor(),
            &fixture.journal(),
            &KEY,
            identity(),
            &old_envelope
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::PendingWrite))
    );
    Ok(())
}

#[test]
fn journal_failure_does_not_advance_anchor() -> TestResult {
    let fixture = Fixture::new()?;
    let mut pair = initialize(&fixture)?;
    let old = pair.last_confirmed().envelope().to_vec();
    let fault = StoreError::Io(io::ErrorKind::Other);
    assert_eq!(
        pair.commit_with(
            identity(),
            nz(1),
            nz(1),
            ScopeEvent::Started,
            |phase| if phase == PersistPhase::Renamed {
                Err(fault)
            } else {
                Ok(())
            },
            |_| Err(StoreError::Io(io::ErrorKind::Unsupported))
        ),
        Err(CoordinationError::Journal(fault))
    );
    assert_eq!(stdfs::read(fixture.anchor().join(ANCHOR))?, old);
    assert!(!fixture.anchor().join(PENDING_ANCHOR).exists());
    assert_eq!(pair.last_confirmed().envelope(), old);
    assert!(pair.needs_reconciliation());
    Ok(())
}

fn child_command(root: &Path, phase: &str) -> TestResult<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args([
            "--exact",
            "summary::scope_recovery::store::checkpoint::coordination::tests::crash_child",
            "--ignored",
            "--nocapture",
        ])
        .env_clear()
        .env("OPERLITH_COORDINATION_TEST_ROOT", root)
        .env("OPERLITH_COORDINATION_TEST_PHASE", phase);
    Ok(command)
}

#[test]
fn real_child_exit_across_both_commit_boundaries_preserves_uncertainty() -> TestResult {
    for phase in [
        "journal_written",
        "journal_synced",
        "anchor_synced",
        "anchor_renamed",
        "anchor_directory_synced",
    ] {
        let fixture = Fixture::new()?;
        let pair = initialize(&fixture)?;
        let floor = pair.last_confirmed().envelope().to_vec();
        drop(pair);
        assert_eq!(
            child_command(&fixture.0, phase)?.status()?.code(),
            Some(84),
            "phase {phase}"
        );
        let original = result(super::super::verify(&KEY, identity(), &floor))?;
        let assessment = result(JournalStore::assess_authenticated(
            &fixture.journal(),
            &original,
        ))?;
        match phase {
            "journal_written" => {
                assert_eq!(assessment.committed, CommittedRelation::MatchesCheckpoint);
                assert_eq!(assessment.pending, PendingRelation::SingleUnconfirmedAppend);
                assert_eq!(
                    JournalStore::reopen_authenticated(&fixture.journal(), identity(), &original)
                        .err(),
                    Some(StoreError::PendingWrite)
                );
                assert_eq!(stdfs::read(fixture.anchor().join(ANCHOR))?, floor);
            }
            "journal_synced" => {
                assert_eq!(assessment.committed, CommittedRelation::UnanchoredExtension);
                assert_eq!(assessment.pending, PendingRelation::Absent);
                let anchor = result(CheckpointStore::reopen(
                    &fixture.anchor(),
                    &fixture.journal(),
                    &KEY,
                    identity(),
                    &floor,
                ))?;
                let journal = result(JournalStore::reopen_authenticated(
                    &fixture.journal(),
                    identity(),
                    anchor.confirmed(),
                ))?;
                assert_eq!(
                    CoordinatedJournal::attach(journal, anchor).err(),
                    Some(CoordinationError::HistoriesDiffer)
                );
            }
            "anchor_synced" => {
                assert_eq!(assessment.committed, CommittedRelation::UnanchoredExtension);
                assert!(fixture.anchor().join(PENDING_ANCHOR).is_file());
                assert_eq!(
                    CheckpointStore::reopen(
                        &fixture.anchor(),
                        &fixture.journal(),
                        &KEY,
                        identity(),
                        &floor
                    )
                    .err(),
                    Some(CheckpointError::Journal(StoreError::PendingWrite))
                );
            }
            "anchor_renamed" | "anchor_directory_synced" => {
                assert_eq!(assessment.committed, CommittedRelation::UnanchoredExtension);
                let mut pair = reopen(&fixture, &floor)?;
                assert_eq!(pair.last_confirmed().owner_epoch(), nz(2));
                assert_eq!(
                    commit(&mut pair, ScopeEvent::ReclamationObserved),
                    Err(CoordinationError::Journal(StoreError::Journal(
                        JournalError::RecoveryClaimRequired
                    )))
                );
                result(commit(&mut pair, ScopeEvent::RecoveryClaimed))?;
                assert_eq!(pair.last_confirmed().owner_epoch(), nz(3));
            }
            _ => return Err("unknown fixed phase".into()),
        }
    }
    Ok(())
}

#[test]
#[ignore = "fixed child fixture; invoked by the parent with its private directories"]
fn crash_child() -> TestResult {
    let root = PathBuf::from(
        std::env::var_os("OPERLITH_COORDINATION_TEST_ROOT").ok_or("fixture root required")?,
    );
    let phase = std::env::var("OPERLITH_COORDINATION_TEST_PHASE")?;
    // Do not own/drop the parent-created fixture directory in this child.
    let journal_dir = root.join("journal");
    let anchor_dir = root.join("anchor");
    let floor = stdfs::read(anchor_dir.join(ANCHOR))?;
    let anchor = result(CheckpointStore::reopen(
        &anchor_dir,
        &journal_dir,
        &KEY,
        identity(),
        &floor,
    ))?;
    let journal = result(JournalStore::reopen_authenticated(
        &journal_dir,
        identity(),
        anchor.confirmed(),
    ))?;
    let mut pair = result(CoordinatedJournal::attach(journal, anchor))?;
    let (journal_target, anchor_target) = match phase.as_str() {
        "journal_written" => (Some(PersistPhase::Written), None),
        "journal_synced" => (Some(PersistPhase::DirectorySynced), None),
        "anchor_synced" => (None, Some(PersistPhase::FileSynced)),
        "anchor_renamed" => (None, Some(PersistPhase::Renamed)),
        "anchor_directory_synced" => (None, Some(PersistPhase::DirectorySynced)),
        _ => return Err("unknown fixed phase".into()),
    };
    result(pair.commit_with(
        identity(),
        nz(1),
        nz(1),
        ScopeEvent::RecoveryClaimed,
        |phase| {
            if Some(phase) == journal_target {
                std::process::exit(84);
            }
            Ok(())
        },
        |phase| {
            if Some(phase) == anchor_target {
                std::process::exit(84);
            }
            Ok(())
        },
    ))?;
    Err("crash phase not reached".into())
}
