use super::*;
use crate::summary::scope_recovery::{RecordedState, RecoveryRequirement};
use std::{
    fs as stdfs,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink},
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> io::Result<Self> {
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!(
                "operlith-journal-test-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed),
            ));
            match stdfs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other(
            "could not allocate private fixture directory",
        ))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        // Only this test's own freshly allocated temporary directory.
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

fn store_result<T>(result: Result<T, StoreError>) -> TestResult<T> {
    result.map_err(|error| format!("store: {error:?}").into())
}

fn initial_bytes() -> TestResult<Vec<u8>> {
    let journal = ScopeJournal::prepare(identity(), nz(1)).map_err(|e| format!("{e:?}"))?;
    journal.encode().map_err(|e| format!("{e:?}").into())
}

fn append(store: &mut JournalStore, event: ScopeEvent) -> Result<(), StoreError> {
    store.append(
        store.journal().identity(),
        store.journal().owner_epoch(),
        store.journal().revision(),
        event,
    )
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = stdfs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[test]
fn committed_snapshot_is_reopened_with_a_fresh_claim() -> TestResult {
    let dir = FixtureDir::new()?;
    let mut store = store_result(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
    let initial = store.checkpoint_bytes().to_vec();
    store_result(append(&mut store, ScopeEvent::Started))?;
    store_result(append(&mut store, ScopeEvent::StopRequested))?;
    let latest = store.checkpoint_bytes().to_vec();
    assert!(latest.starts_with(&initial));
    assert_eq!(stdfs::read(dir.path().join(COMMITTED))?, latest);
    assert!(!dir.path().join(PENDING).exists());
    drop(store);
    assert_eq!(
        JournalStore::initialize(dir.path(), identity(), nz(1)).err(),
        Some(StoreError::AlreadyExists)
    );
    let mut restored = store_result(JournalStore::reopen(dir.path(), identity(), &initial))?;
    assert_eq!(restored.journal().recorded_state(), RecordedState::Stopping);
    assert_eq!(
        restored.journal().recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    assert_eq!(
        append(&mut restored, ScopeEvent::ReclamationObserved),
        Err(StoreError::Journal(JournalError::RecoveryClaimRequired))
    );
    store_result(append(&mut restored, ScopeEvent::RecoveryClaimed))?;
    assert_eq!(restored.journal().owner_epoch(), nz(2));
    assert_eq!(restored.journal().recorded_state(), RecordedState::Unknown);
    assert_eq!(
        restored.append(identity(), nz(1), nz(4), ScopeEvent::ReapPending),
        Err(StoreError::Journal(JournalError::StaleOwner))
    );
    store_result(append(&mut restored, ScopeEvent::ReclamationObserved))?;
    let terminal = restored.checkpoint_bytes().to_vec();
    drop(restored);
    let mut restored = store_result(JournalStore::reopen(dir.path(), identity(), &terminal))?;
    assert_eq!(
        restored.journal().recovery_requirement(),
        RecoveryRequirement::RevalidateRecordedReclamation
    );
    assert_eq!(
        append(&mut restored, ScopeEvent::RecoveryClaimed),
        Err(StoreError::Journal(JournalError::InvalidTransition))
    );
    assert_eq!(restored.checkpoint_bytes(), terminal);
    Ok(())
}

#[test]
fn independently_anchored_history_detects_complete_prefix_rollback_and_divergence() -> TestResult {
    let dir = FixtureDir::new()?;
    let mut store = store_result(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
    let prefix = store.checkpoint_bytes().to_vec();
    store_result(append(&mut store, ScopeEvent::Started))?;
    let checkpoint = store.checkpoint_bytes().to_vec();
    drop(store);
    stdfs::write(dir.path().join(COMMITTED), &prefix)?;
    assert_eq!(
        JournalStore::reopen(dir.path(), identity(), &checkpoint).err(),
        Some(StoreError::CheckpointMismatch)
    );
    // Same initial revision, different valid event at the anchored revision.
    let mut alternative =
        ScopeJournal::decode(&prefix, identity()).map_err(|e| format!("{e:?}"))?;
    alternative
        .append(identity(), nz(1), nz(1), ScopeEvent::RecoveryClaimed)
        .map_err(|e| format!("{e:?}"))?;
    stdfs::write(
        dir.path().join(COMMITTED),
        alternative.encode().map_err(|e| format!("{e:?}"))?,
    )?;
    assert_eq!(
        JournalStore::reopen(dir.path(), identity(), &checkpoint).err(),
        Some(StoreError::CheckpointMismatch)
    );
    // The earlier checkpoint cannot detect divergence in the unanchored suffix.
    let reopened = store_result(JournalStore::reopen(dir.path(), identity(), &prefix))?;
    assert_eq!(
        reopened.journal().recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    Ok(())
}

#[test]
fn on_disk_change_or_pending_write_permanently_blocks_live_writer() -> TestResult {
    let dir = FixtureDir::new()?;
    let mut store = store_result(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
    let original = store.checkpoint_bytes().to_vec();
    store_result(append(&mut store, ScopeEvent::Started))?;
    let latest = store.checkpoint_bytes().to_vec();
    stdfs::write(dir.path().join(COMMITTED), &original)?;
    assert_eq!(
        append(&mut store, ScopeEvent::StopRequested),
        Err(StoreError::ChangedOnDisk)
    );
    assert!(store.needs_reconciliation());
    assert_eq!(store.checkpoint_bytes(), latest);
    stdfs::write(dir.path().join(COMMITTED), &latest)?;
    assert_eq!(
        append(&mut store, ScopeEvent::StopRequested),
        Err(StoreError::NeedsReconciliation)
    );
    drop(store);
    let mut store = store_result(JournalStore::reopen(dir.path(), identity(), &latest))?;
    write_private(&dir.path().join(PENDING), b"partial")?;
    assert_eq!(
        append(&mut store, ScopeEvent::RecoveryClaimed),
        Err(StoreError::PendingWrite)
    );
    assert!(store.needs_reconciliation());
    drop(store);
    assert_eq!(
        JournalStore::reopen(dir.path(), identity(), &latest).err(),
        Some(StoreError::PendingWrite)
    );
    let files = store_result(JournalStore::inspect(dir.path()))?;
    assert_eq!(files.committed, Some(latest));
    assert_eq!(files.pending, Some(b"partial".to_vec()));
    Ok(())
}

#[test]
fn private_directory_and_fixed_regular_single_link_files_required() -> TestResult {
    let dir = FixtureDir::new()?;
    stdfs::set_permissions(dir.path(), stdfs::Permissions::from_mode(0o755))?;
    assert_eq!(
        JournalStore::inspect(dir.path()).err(),
        Some(StoreError::UnsafeDirectory)
    );
    stdfs::set_permissions(dir.path(), stdfs::Permissions::from_mode(0o700))?;
    let other = FixtureDir::new()?;
    symlink(dir.path(), other.path().join("directory-link"))?;
    assert_eq!(
        JournalStore::inspect(&other.path().join("directory-link")).err(),
        Some(StoreError::UnsafeDirectory)
    );
    let target = other.path().join("untouched");
    write_private(&target, b"fixture")?;
    symlink(&target, dir.path().join(COMMITTED))?;
    assert_eq!(
        JournalStore::inspect(dir.path()).err(),
        Some(StoreError::UnsafeFile)
    );
    assert_eq!(
        JournalStore::initialize(dir.path(), identity(), nz(1)).err(),
        Some(StoreError::AlreadyExists)
    );
    stdfs::remove_file(dir.path().join(COMMITTED))?;
    stdfs::hard_link(&target, dir.path().join(COMMITTED))?;
    assert_eq!(
        JournalStore::inspect(dir.path()).err(),
        Some(StoreError::UnsafeFile)
    );
    stdfs::remove_file(dir.path().join(COMMITTED))?;
    write_private(&dir.path().join(COMMITTED), &initial_bytes()?)?;
    stdfs::set_permissions(
        dir.path().join(COMMITTED),
        stdfs::Permissions::from_mode(0o644),
    )?;
    assert_eq!(
        JournalStore::inspect(dir.path()).err(),
        Some(StoreError::UnsafeFile)
    );
    assert_eq!(stdfs::read(&target)?, b"fixture");
    Ok(())
}

#[test]
fn missing_noncanonical_oversize_and_initial_pending_histories_fail_closed() -> TestResult {
    let dir = FixtureDir::new()?;
    let initial = initial_bytes()?;
    assert_eq!(
        JournalStore::reopen(dir.path(), identity(), &initial).err(),
        Some(StoreError::MissingJournal)
    );
    write_private(&dir.path().join(PENDING), b"")?;
    assert_eq!(
        JournalStore::initialize(dir.path(), identity(), nz(1)).err(),
        Some(StoreError::PendingWrite)
    );
    assert_eq!(
        store_result(JournalStore::inspect(dir.path()))?.pending,
        Some(Vec::new())
    );
    stdfs::remove_file(dir.path().join(PENDING))?;
    let text = String::from_utf8(initial.clone())?.replace("\"version\":1", "\"version\": 1");
    write_private(&dir.path().join(COMMITTED), text.as_bytes())?;
    assert_eq!(
        JournalStore::reopen(dir.path(), identity(), &initial).err(),
        Some(StoreError::Journal(JournalError::InvalidEncoding))
    );
    stdfs::write(
        dir.path().join(COMMITTED),
        vec![b'x'; MAX_JOURNAL_BYTES + 1],
    )?;
    assert_eq!(
        JournalStore::inspect(dir.path()).err(),
        Some(StoreError::Journal(JournalError::LimitExceeded))
    );
    Ok(())
}

fn child_command(dir: &Path, mode: &str) -> TestResult<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args([
            "--exact",
            "summary::scope_recovery::store::tests::interruption_child",
            "--ignored",
            "--nocapture",
        ])
        .env_clear()
        .env("OPERLITH_JOURNAL_TEST_DIR", dir)
        .env("OPERLITH_JOURNAL_TEST_MODE", mode);
    Ok(command)
}

#[test]
fn directory_lock_excludes_another_process_and_releases_on_exit() -> TestResult {
    let dir = FixtureDir::new()?;
    let store = store_result(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
    let initial = store.checkpoint_bytes().to_vec();
    assert_eq!(
        JournalStore::inspect(dir.path()).err(),
        Some(StoreError::Locked)
    );
    assert!(child_command(dir.path(), "locked")?.status()?.success());
    drop(store);
    assert_eq!(
        store_result(JournalStore::reopen(dir.path(), identity(), &initial))?.checkpoint_bytes(),
        initial
    );
    Ok(())
}

#[test]
fn process_interruption_at_each_persistence_boundary_preserves_evidence() -> TestResult {
    for mode in [
        "created",
        "written",
        "file_synced",
        "renamed",
        "directory_synced",
    ] {
        let dir = FixtureDir::new()?;
        let store = store_result(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
        let initial = store.checkpoint_bytes().to_vec();
        drop(store);
        let status = child_command(dir.path(), mode)?.status()?;
        assert_eq!(status.code(), Some(83), "fixture phase {mode}");
        let files = store_result(JournalStore::inspect(dir.path()))?;
        if ["created", "written", "file_synced"].contains(&mode) {
            assert_eq!(files.committed.as_deref(), Some(initial.as_slice()));
            let pending = files.pending.ok_or("missing pending evidence")?;
            if mode == "created" {
                assert!(pending.is_empty());
            } else {
                assert!(pending.starts_with(&initial));
                assert!(pending.len() > initial.len());
                assert_eq!(
                    ScopeJournal::decode(&pending, identity())
                        .map_err(|e| format!("{e:?}"))?
                        .recorded_state(),
                    RecordedState::Unknown
                );
            }
            assert_eq!(
                JournalStore::reopen(dir.path(), identity(), &initial).err(),
                Some(StoreError::PendingWrite)
            );
        } else {
            assert!(files.pending.is_none());
            let mut restored =
                store_result(JournalStore::reopen(dir.path(), identity(), &initial))?;
            assert_eq!(restored.journal().recorded_state(), RecordedState::Unknown);
            assert_eq!(restored.journal().owner_epoch(), nz(2));
            assert_eq!(
                append(&mut restored, ScopeEvent::ReclamationObserved),
                Err(StoreError::Journal(JournalError::RecoveryClaimRequired))
            );
            store_result(append(&mut restored, ScopeEvent::RecoveryClaimed))?;
            assert_eq!(restored.journal().owner_epoch(), nz(3));
        }
    }
    Ok(())
}

#[test]
#[ignore = "fixed child fixture; invoked explicitly by parent tests with a private directory"]
fn interruption_child() -> TestResult {
    let dir = PathBuf::from(
        std::env::var_os("OPERLITH_JOURNAL_TEST_DIR").ok_or("fixture directory required")?,
    );
    let mode = std::env::var("OPERLITH_JOURNAL_TEST_MODE")?;
    if mode == "locked" {
        assert_eq!(JournalStore::inspect(&dir).err(), Some(StoreError::Locked));
        return Ok(());
    }
    let target = match mode.as_str() {
        "created" => PersistPhase::Created,
        "written" => PersistPhase::Written,
        "file_synced" => PersistPhase::FileSynced,
        "renamed" => PersistPhase::Renamed,
        "directory_synced" => PersistPhase::DirectorySynced,
        _ => return Err("unknown fixed fixture phase".into()),
    };
    let initial = initial_bytes()?;
    let mut store = store_result(JournalStore::reopen(&dir, identity(), &initial))?;
    store_result(store.append_with(
        identity(),
        nz(1),
        nz(1),
        ScopeEvent::RecoveryClaimed,
        |phase| {
            if phase == target {
                // Process exits before Rust destructors or application-level
                // completion. This is not a simulated power-loss filesystem.
                std::process::exit(83);
            }
            Ok(())
        },
    ))?;
    Err("interruption phase not reached".into())
}

#[test]
fn failure_after_rename_does_not_acknowledge_or_retry_the_uncertain_commit() -> TestResult {
    let dir = FixtureDir::new()?;
    let mut store = store_result(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
    let initial = store.checkpoint_bytes().to_vec();
    let error = StoreError::Io(io::ErrorKind::Other);
    assert_eq!(
        store.append_with(identity(), nz(1), nz(1), ScopeEvent::Started, |phase| {
            if phase == PersistPhase::Renamed {
                Err(error)
            } else {
                Ok(())
            }
        }),
        Err(error)
    );
    assert!(store.needs_reconciliation());
    assert_eq!(store.journal().revision(), nz(1));
    assert_eq!(store.checkpoint_bytes(), initial);
    assert_eq!(
        append(&mut store, ScopeEvent::Started),
        Err(StoreError::NeedsReconciliation)
    );
    drop(store);
    let files = store_result(JournalStore::inspect(dir.path()))?;
    let visible = files.committed.ok_or("missing committed file")?;
    assert!(visible.starts_with(&initial));
    assert_ne!(visible, initial);
    assert!(files.pending.is_none());
    let mut reopened = store_result(JournalStore::reopen(dir.path(), identity(), &initial))?;
    assert_eq!(reopened.journal().recorded_state(), RecordedState::Running);
    assert_eq!(
        append(&mut reopened, ScopeEvent::StopRequested),
        Err(StoreError::Journal(JournalError::RecoveryClaimRequired))
    );
    store_result(append(&mut reopened, ScopeEvent::RecoveryClaimed))?;
    assert_eq!(reopened.journal().recorded_state(), RecordedState::Unknown);
    Ok(())
}
