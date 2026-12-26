use super::*;
use crate::summary::scope_recovery::store::{JournalStore, PersistPhase};
use crate::summary::scope_recovery::{RecordedState, ScopeEvent};
use std::{
    fs as stdfs, io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const KEY: [u8; 32] = [0x63; 32];
const OTHER_KEY: [u8; 32] = [0x81; 32];
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> io::Result<Self> {
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!(
                "operlith-checkpoint-test-{}-{}",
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

fn model<T>(result: Result<T, JournalError>) -> TestResult<T> {
    result.map_err(|error| format!("model: {error:?}").into())
}
fn checkpoint<T>(result: Result<T, CheckpointError>) -> TestResult<T> {
    result.map_err(|error| format!("checkpoint: {error:?}").into())
}
fn store<T>(result: Result<T, StoreError>) -> TestResult<T> {
    result.map_err(|error| format!("store: {error:?}").into())
}

fn history() -> TestResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let mut journal = model(ScopeJournal::prepare(identity(), nz(1)))?;
    let initial = model(journal.encode())?;
    model(journal.append(identity(), nz(1), nz(1), ScopeEvent::Started))?;
    let started = model(journal.encode())?;
    model(journal.append(identity(), nz(1), nz(2), ScopeEvent::StopRequested))?;
    Ok((initial, started, model(journal.encode())?))
}

#[test]
fn authenticated_envelope_is_deterministic_and_rejects_tampering() -> TestResult {
    let (_, started, _) = history()?;
    let sealed = checkpoint(seal_confirmed(&KEY, identity(), &started))?;
    assert_eq!(sealed.revision(), nz(2));
    assert_eq!(sealed.owner_epoch(), nz(1));
    assert_eq!(sealed.identity(), identity());
    assert_eq!(sealed.history(), started);
    assert_eq!(
        checkpoint(seal_confirmed(&KEY, identity(), &started))?.envelope(),
        sealed.envelope()
    );
    assert_eq!(
        checkpoint(verify(&KEY, identity(), sealed.envelope()))?.history(),
        started
    );
    for offset in [
        HEADER_LEN,
        HEADER_LEN + started.len() / 2,
        sealed.envelope().len() - 1,
    ] {
        let mut tampered = sealed.envelope().to_vec();
        tampered[offset] ^= 1;
        assert_eq!(
            verify(&KEY, identity(), &tampered).err(),
            Some(CheckpointError::AuthenticationFailed)
        );
    }
    assert_eq!(
        verify(&OTHER_KEY, identity(), sealed.envelope()).err(),
        Some(CheckpointError::AuthenticationFailed)
    );
    assert_eq!(
        verify(&[0; 32], identity(), sealed.envelope()).err(),
        Some(CheckpointError::InvalidKey)
    );
    assert_eq!(
        seal_confirmed(&[0; 32], identity(), &started).err(),
        Some(CheckpointError::InvalidKey)
    );
    assert_eq!(
        verify(
            &KEY,
            ScopeIdentity {
                resource_generation: nz(8),
                ..identity()
            },
            sealed.envelope()
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::Journal(
            JournalError::IdentityMismatch
        )))
    );
    Ok(())
}

#[test]
fn malformed_envelopes_and_unconfirmed_noncanonical_input_are_rejected() -> TestResult {
    let (initial, _, _) = history()?;
    let sealed = checkpoint(seal_confirmed(&KEY, identity(), &initial))?;
    let mut bad_magic = sealed.envelope().to_vec();
    bad_magic[0] ^= 1;
    let mut bad_len = sealed.envelope().to_vec();
    bad_len[MAGIC.len()..HEADER_LEN].copy_from_slice(&u32::MAX.to_be_bytes());
    let mut extra = sealed.envelope().to_vec();
    extra.push(0);
    for bytes in [
        vec![],
        bad_magic,
        bad_len,
        extra,
        sealed.envelope()[..sealed.envelope().len() - 1].to_vec(),
        vec![0; MAX_CHECKPOINT_BYTES + 1],
    ] {
        assert_eq!(
            verify(&KEY, identity(), &bytes).err(),
            Some(CheckpointError::InvalidEnvelope)
        );
    }
    let text = String::from_utf8(initial)?.replace("\"version\":1", "\"version\": 1");
    assert_eq!(
        seal_confirmed(&KEY, identity(), text.as_bytes()).err(),
        Some(CheckpointError::Journal(StoreError::Journal(
            JournalError::InvalidEncoding
        )))
    );
    Ok(())
}

#[test]
fn authentic_old_checkpoint_is_not_a_freshness_proof() -> TestResult {
    let (initial, started, stopped) = history()?;
    let old = checkpoint(seal_confirmed(&KEY, identity(), &initial))?;
    let current = checkpoint(seal_confirmed(&KEY, identity(), &started))?;
    let next = checkpoint(seal_confirmed(&KEY, identity(), &stopped))?;
    // Authentication succeeds even for the old record. The separate floor is required.
    let old = checkpoint(verify(&KEY, identity(), old.envelope()))?;
    assert_eq!(
        old.require_at_least(&current),
        Err(CheckpointError::NotAnExtension)
    );
    checkpoint(current.require_at_least(&old))?;
    checkpoint(next.require_at_least(&current))?;
    let mut divergent = model(ScopeJournal::decode(&initial, identity()))?;
    model(divergent.append(identity(), nz(1), nz(1), ScopeEvent::RecoveryClaimed))?;
    let divergent = checkpoint(seal_confirmed(
        &KEY,
        identity(),
        &model(divergent.encode())?,
    ))?;
    assert_eq!(divergent.revision(), current.revision());
    assert_eq!(
        divergent.require_at_least(&current),
        Err(CheckpointError::NotAnExtension)
    );
    Ok(())
}

#[test]
fn separate_store_advances_reopens_and_blocks_anchored_journal_rollback() -> TestResult {
    let journal_dir = FixtureDir::new()?;
    let anchor_dir = FixtureDir::new()?;
    let mut writer = store(JournalStore::initialize(
        journal_dir.path(),
        identity(),
        nz(1),
    ))?;
    let initial = writer.checkpoint_bytes().to_vec();
    let mut anchor = checkpoint(CheckpointStore::initialize(
        anchor_dir.path(),
        journal_dir.path(),
        &KEY,
        identity(),
        &initial,
    ))?;
    let old = anchor.confirmed().envelope().to_vec();
    assert_eq!(
        CheckpointStore::initialize(
            journal_dir.path(),
            journal_dir.path(),
            &KEY,
            identity(),
            &initial
        )
        .err(),
        Some(CheckpointError::SameDirectory)
    );
    assert_eq!(
        CheckpointStore::reopen(
            anchor_dir.path(),
            journal_dir.path(),
            &KEY,
            identity(),
            &old
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::Locked))
    );
    store(writer.append(identity(), nz(1), nz(1), ScopeEvent::Started))?;
    let latest = writer.checkpoint_bytes().to_vec();
    checkpoint(anchor.advance_confirmed(&latest))?;
    let confirmed = anchor.confirmed().envelope().to_vec();
    checkpoint(anchor.advance_confirmed(&latest))?;
    assert_eq!(anchor.confirmed().envelope(), confirmed);
    assert_eq!(
        anchor.advance_confirmed(&initial),
        Err(CheckpointError::NotAnExtension)
    );
    drop(writer);
    drop(anchor);
    let anchor = checkpoint(CheckpointStore::reopen(
        anchor_dir.path(),
        journal_dir.path(),
        &KEY,
        identity(),
        &old,
    ))?;
    assert_eq!(anchor.confirmed().revision(), nz(2));
    let writer = store(JournalStore::reopen_authenticated(
        journal_dir.path(),
        identity(),
        anchor.confirmed(),
    ))?;
    assert_eq!(writer.journal().recorded_state(), RecordedState::Running);
    drop(writer);
    stdfs::write(journal_dir.path().join(super::super::COMMITTED), &initial)?;
    assert_eq!(
        JournalStore::reopen_authenticated(journal_dir.path(), identity(), anchor.confirmed())
            .err(),
        Some(StoreError::CheckpointMismatch)
    );
    drop(anchor);
    stdfs::write(anchor_dir.path().join(ANCHOR), old)?;
    assert_eq!(
        CheckpointStore::reopen(
            anchor_dir.path(),
            journal_dir.path(),
            &KEY,
            identity(),
            &confirmed
        )
        .err(),
        Some(CheckpointError::NotAnExtension)
    );
    Ok(())
}

#[test]
fn ambiguous_anchor_write_and_pending_evidence_block_reuse() -> TestResult {
    let journal_dir = FixtureDir::new()?;
    let anchor_dir = FixtureDir::new()?;
    let (initial, started, stopped) = history()?;
    let mut anchor = checkpoint(CheckpointStore::initialize(
        anchor_dir.path(),
        journal_dir.path(),
        &KEY,
        identity(),
        &initial,
    ))?;
    let old = anchor.confirmed().envelope().to_vec();
    let injected = StoreError::Io(io::ErrorKind::Other);
    assert_eq!(
        anchor.advance_with(&started, |phase| {
            if phase == PersistPhase::Renamed {
                Err(injected)
            } else {
                Ok(())
            }
        }),
        Err(CheckpointError::Journal(injected))
    );
    assert!(anchor.needs_reconciliation());
    assert_eq!(anchor.confirmed().envelope(), old);
    assert_eq!(
        anchor.advance_confirmed(&started),
        Err(CheckpointError::NeedsReconciliation)
    );
    drop(anchor);
    let mut anchor = checkpoint(CheckpointStore::reopen(
        anchor_dir.path(),
        journal_dir.path(),
        &KEY,
        identity(),
        &old,
    ))?;
    assert_eq!(anchor.confirmed().history(), started);
    assert_eq!(
        anchor.advance_with(&stopped, |phase| {
            if phase == PersistPhase::FileSynced {
                Err(injected)
            } else {
                Ok(())
            }
        }),
        Err(CheckpointError::Journal(injected))
    );
    assert!(anchor.needs_reconciliation());
    assert_eq!(anchor.confirmed().history(), started);
    drop(anchor);
    assert_eq!(
        CheckpointStore::reopen(
            anchor_dir.path(),
            journal_dir.path(),
            &KEY,
            identity(),
            &old
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::PendingWrite))
    );
    let pending = stdfs::read(anchor_dir.path().join(PENDING_ANCHOR))?;
    assert_eq!(
        checkpoint(verify(&KEY, identity(), &pending))?.history(),
        stopped
    );
    Ok(())
}

#[test]
fn disk_replacement_and_pending_do_not_get_overwritten() -> TestResult {
    let journal_dir = FixtureDir::new()?;
    let anchor_dir = FixtureDir::new()?;
    let (initial, started, _) = history()?;
    let mut anchor = checkpoint(CheckpointStore::initialize(
        anchor_dir.path(),
        journal_dir.path(),
        &KEY,
        identity(),
        &initial,
    ))?;
    stdfs::write(anchor_dir.path().join(ANCHOR), b"tampered")?;
    assert_eq!(
        anchor.advance_confirmed(&started),
        Err(CheckpointError::Journal(StoreError::ChangedOnDisk))
    );
    assert!(anchor.needs_reconciliation());
    assert_eq!(stdfs::read(anchor_dir.path().join(ANCHOR))?, b"tampered");
    let old = anchor.confirmed().envelope().to_vec();
    drop(anchor);
    stdfs::write(anchor_dir.path().join(ANCHOR), &old)?;
    let mut pending = stdfs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(anchor_dir.path().join(PENDING_ANCHOR))?;
    use std::io::Write;
    pending.write_all(b"interrupted")?;
    pending.sync_all()?;
    assert_eq!(
        CheckpointStore::reopen(
            anchor_dir.path(),
            journal_dir.path(),
            &KEY,
            identity(),
            &old
        )
        .err(),
        Some(CheckpointError::Journal(StoreError::PendingWrite))
    );
    assert_eq!(
        stdfs::read(anchor_dir.path().join(PENDING_ANCHOR))?,
        b"interrupted"
    );
    Ok(())
}

#[test]
fn read_only_assessment_never_promotes_an_unconfirmed_append() -> TestResult {
    use crate::summary::scope_recovery::store::{COMMITTED, PENDING};
    let dir = FixtureDir::new()?;
    let (initial, started, stopped) = history()?;
    let anchor = checkpoint(seal_confirmed(&KEY, identity(), &started))?;
    let writer = store(JournalStore::initialize(dir.path(), identity(), nz(1)))?;
    drop(writer);
    let committed = dir.path().join(COMMITTED);
    let pending = dir.path().join(PENDING);
    let assess = || store(JournalStore::assess_authenticated(dir.path(), &anchor));
    assert_eq!(
        assess()?,
        RecoveryAssessment {
            committed: CommittedRelation::BeforeCheckpoint,
            pending: PendingRelation::Absent,
        }
    );
    stdfs::write(&committed, &started)?;
    let mut file = stdfs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&pending)?;
    use std::io::Write;
    file.write_all(&stopped)?;
    file.sync_all()?;
    drop(file);
    assert_eq!(
        assess()?,
        RecoveryAssessment {
            committed: CommittedRelation::MatchesCheckpoint,
            pending: PendingRelation::SingleUnconfirmedAppend,
        }
    );
    assert_eq!(stdfs::read(&committed)?, started);
    assert_eq!(stdfs::read(&pending)?, stopped);
    assert_eq!(
        JournalStore::reopen_authenticated(dir.path(), identity(), &anchor).err(),
        Some(StoreError::PendingWrite)
    );
    stdfs::write(&committed, &initial)?;
    assert_eq!(
        assess()?,
        RecoveryAssessment {
            committed: CommittedRelation::BeforeCheckpoint,
            pending: PendingRelation::NoComparableCommitted,
        }
    );
    stdfs::write(&committed, &started)?;
    stdfs::write(&pending, &started)?;
    assert_eq!(assess()?.pending, PendingRelation::NotSingleAppend);
    stdfs::write(&pending, b"partial")?;
    assert_eq!(assess()?.pending, PendingRelation::Invalid);
    stdfs::write(&committed, b"bad")?;
    assert_eq!(assess()?.committed, CommittedRelation::Invalid);
    let mut alternative = model(ScopeJournal::decode(&initial, identity()))?;
    model(alternative.append(identity(), nz(1), nz(1), ScopeEvent::RecoveryClaimed))?;
    stdfs::write(&committed, model(alternative.encode())?)?;
    assert_eq!(assess()?.committed, CommittedRelation::Diverged);
    stdfs::remove_file(&committed)?;
    assert_eq!(assess()?.committed, CommittedRelation::Missing);
    // Only the test fixture removes its own files; assessment itself is read-only.
    stdfs::remove_file(&pending)?;
    let mut file = stdfs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&committed)?;
    file.write_all(&stopped)?;
    file.sync_all()?;
    assert_eq!(
        assess()?,
        RecoveryAssessment {
            committed: CommittedRelation::UnanchoredExtension,
            pending: PendingRelation::Absent,
        }
    );
    Ok(())
}
