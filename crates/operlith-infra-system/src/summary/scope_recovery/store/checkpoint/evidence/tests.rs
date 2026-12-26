use super::*;
use crate::summary::scope_recovery::{
    JournalError, ScopeJournal,
    store::JournalStore,
    store::checkpoint::{self, CheckpointStore, seal_confirmed},
};
use std::{
    fs as stdfs,
    io::{self, Write},
    num::NonZeroU64,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const CHECKPOINT_KEY: [u8; 32] = [0x51; 32];
const EVIDENCE_KEY: [u8; 32] = [0x52; 32];
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> io::Result<Self> {
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!(
                "operlith-evidence-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match stdfs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => {
                    let fixture = Self(path);
                    for name in ["journal", "checkpoint", "archive"] {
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
        Err(io::Error::other("could not allocate private fixture"))
    }
    fn journal(&self) -> PathBuf {
        self.0.join("journal")
    }
    fn checkpoint(&self) -> PathBuf {
        self.0.join("checkpoint")
    }
    fn archive(&self) -> PathBuf {
        self.0.join("archive")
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
fn ok<T, E: std::fmt::Debug>(r: Result<T, E>) -> TestResult<T> {
    r.map_err(|e| format!("fixture: {e:?}").into())
}
fn floor() -> TestResult<VerifiedCheckpoint> {
    let model = ok(ScopeJournal::prepare(identity(), nz(1)))?;
    ok(seal_confirmed(
        &CHECKPOINT_KEY,
        identity(),
        &ok(model.encode())?,
    ))
}
fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = stdfs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
fn open(f: &Fixture, floor: &[u8]) -> Result<EvidenceCapture, EvidenceError> {
    EvidenceCapture::open(
        &f.journal(),
        &f.checkpoint(),
        &f.archive(),
        &CHECKPOINT_KEY,
        &EVIDENCE_KEY,
        identity(),
        floor,
    )
}
fn read(f: &Fixture) -> Result<RecoveryEvidence, EvidenceError> {
    read_archive(&f.archive(), &CHECKPOINT_KEY, &EVIDENCE_KEY, identity())
}

#[test]
fn capture_preserves_raw_bytes_missing_and_empty_without_source_mutation() -> TestResult {
    let f = Fixture::new()?;
    let floor = floor()?;
    let invalid = [0xff, 0, 1, b'\n'];
    put(&f.journal().join(COMMITTED), floor.history())?;
    put(&f.journal().join(PENDING), b"")?;
    put(&f.checkpoint().join(PENDING_ANCHOR), &invalid)?;
    let capture = ok(open(&f, floor.envelope()))?;
    assert_eq!(
        JournalStore::inspect(&f.journal()).err(),
        Some(StoreError::Locked)
    );
    assert_eq!(
        read(&f).err(),
        Some(EvidenceError::Store(StoreError::Locked))
    );
    let evidence = ok(capture.preserve())?;
    assert_eq!(evidence.minimum().envelope(), floor.envelope());
    assert_eq!(evidence.journal_committed(), Some(floor.history()));
    assert_eq!(evidence.journal_pending(), Some([].as_slice()));
    assert_eq!(evidence.checkpoint_committed(), None);
    assert_eq!(evidence.checkpoint_pending(), Some(invalid.as_slice()));
    let disk = ok(read(&f))?;
    assert_eq!(disk.envelope(), evidence.envelope());
    assert_eq!(disk.digest(), evidence.digest());
    assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, floor.history());
    assert_eq!(stdfs::read(f.journal().join(PENDING))?, b"");
    assert_eq!(stdfs::read(f.checkpoint().join(PENDING_ANCHOR))?, invalid);
    assert!(!f.checkpoint().join(ANCHOR).exists());
    assert_eq!(
        JournalStore::reopen(&f.journal(), identity(), floor.history()).err(),
        Some(StoreError::PendingWrite)
    );
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::ArchiveExists)
    );
    assert_eq!(stdfs::read(f.archive().join(ARCHIVE))?, evidence.envelope());
    Ok(())
}

#[test]
fn authenticated_evidence_is_not_a_checkpoint_and_rejects_tampering() -> TestResult {
    let f = Fixture::new()?;
    let floor = floor()?;
    let e = ok(ok(open(&f, floor.envelope()))?.preserve())?;
    assert_eq!(
        checkpoint::verify(&CHECKPOINT_KEY, identity(), e.envelope()).err(),
        Some(CheckpointError::InvalidEnvelope)
    );
    assert_eq!(
        verify(&CHECKPOINT_KEY, &CHECKPOINT_KEY, identity(), e.envelope()).err(),
        Some(EvidenceError::InvalidKey)
    );
    assert_eq!(
        verify(&CHECKPOINT_KEY, &[0; 32], identity(), e.envelope()).err(),
        Some(EvidenceError::InvalidKey)
    );
    assert_eq!(
        verify(&CHECKPOINT_KEY, &[0x53; 32], identity(), e.envelope()).err(),
        Some(EvidenceError::AuthenticationFailed)
    );
    assert_eq!(
        verify(&[0x54; 32], &EVIDENCE_KEY, identity(), e.envelope()).err(),
        Some(EvidenceError::Checkpoint(
            CheckpointError::AuthenticationFailed
        ))
    );
    let other = ScopeIdentity {
        resource_generation: nz(8),
        ..identity()
    };
    assert_eq!(
        verify(&CHECKPOINT_KEY, &EVIDENCE_KEY, other, e.envelope()).err(),
        Some(EvidenceError::Checkpoint(CheckpointError::Journal(
            StoreError::Journal(JournalError::IdentityMismatch)
        )))
    );
    for offset in [12, e.envelope().len() - 1] {
        let mut changed = e.envelope().to_vec();
        changed[offset] ^= 1;
        assert_eq!(
            verify(&CHECKPOINT_KEY, &EVIDENCE_KEY, identity(), &changed).err(),
            Some(EvidenceError::AuthenticationFailed)
        );
    }
    Ok(())
}

fn retag(payload: &mut Vec<u8>) -> TestResult {
    let mut mac = ok(mac(&EVIDENCE_KEY))?;
    mac.update(payload);
    payload.extend_from_slice(&mac.finalize().into_bytes());
    Ok(())
}

#[test]
fn strict_envelope_lengths_and_required_floor_are_enforced_even_with_valid_mac() -> TestResult {
    let f = Fixture::new()?;
    let floor = floor()?;
    let e = ok(ok(open(&f, floor.envelope()))?.preserve())?;
    let payload = &e.envelope()[..e.envelope().len() - TAG_LEN];
    let mut missing = payload.to_vec();
    missing[8..12].copy_from_slice(&ABSENT.to_be_bytes());
    retag(&mut missing)?;
    let mut huge = payload.to_vec();
    huge[8..12].copy_from_slice(&((MAX_CHECKPOINT_BYTES + 1) as u32).to_be_bytes());
    retag(&mut huge)?;
    let mut extra = payload.to_vec();
    extra.push(0);
    retag(&mut extra)?;
    let mut truncated = payload[..payload.len() - 1].to_vec();
    retag(&mut truncated)?;
    for invalid in [
        missing,
        huge,
        extra,
        truncated,
        vec![0; MAX_EVIDENCE_BYTES + 1],
    ] {
        assert_eq!(
            verify(&CHECKPOINT_KEY, &EVIDENCE_KEY, identity(), &invalid).err(),
            Some(EvidenceError::InvalidEnvelope)
        );
    }
    Ok(())
}

#[test]
fn bounded_capture_rejects_links_permissions_and_oversized_evidence_without_writes() -> TestResult {
    let f = Fixture::new()?;
    let floor = floor()?;
    let external = f.0.join("fixture-data");
    put(&external, b"untouched")?;
    let path = f.journal().join(PENDING);
    symlink(&external, &path)?;
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::Store(StoreError::UnsafeFile))
    );
    stdfs::remove_file(&path)?;
    stdfs::hard_link(&external, &path)?;
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::Store(StoreError::UnsafeFile))
    );
    stdfs::remove_file(&path)?;
    put(&path, &vec![0; MAX_JOURNAL_BYTES + 1])?;
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::Store(StoreError::Journal(
            JournalError::LimitExceeded
        )))
    );
    stdfs::set_permissions(&path, stdfs::Permissions::from_mode(0o644))?;
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::Store(StoreError::UnsafeFile))
    );
    assert_eq!(stdfs::read(external)?, b"untouched");
    assert!(!f.archive().join(ARCHIVE).exists());
    assert!(!f.archive().join(ARCHIVE_NEXT).exists());
    Ok(())
}

#[test]
fn maximum_file_bounds_roundtrip_and_archive_cannot_be_reused() -> TestResult {
    let f = Fixture::new()?;
    let floor = floor()?;
    for (path, length, byte) in [
        (f.journal().join(COMMITTED), MAX_JOURNAL_BYTES, 1),
        (f.journal().join(PENDING), MAX_JOURNAL_BYTES, 2),
        (f.checkpoint().join(ANCHOR), MAX_CHECKPOINT_BYTES, 3),
        (f.checkpoint().join(PENDING_ANCHOR), MAX_CHECKPOINT_BYTES, 4),
    ] {
        put(&path, &vec![byte; length])?;
    }
    let e = ok(ok(open(&f, floor.envelope()))?.preserve())?;
    assert!(e.envelope().len() <= MAX_EVIDENCE_BYTES);
    assert_eq!(
        e.journal_committed(),
        Some(vec![1; MAX_JOURNAL_BYTES].as_slice())
    );
    assert_eq!(
        e.journal_pending(),
        Some(vec![2; MAX_JOURNAL_BYTES].as_slice())
    );
    assert_eq!(
        e.checkpoint_committed(),
        Some(vec![3; MAX_CHECKPOINT_BYTES].as_slice())
    );
    assert_eq!(
        e.checkpoint_pending(),
        Some(vec![4; MAX_CHECKPOINT_BYTES].as_slice())
    );
    assert_eq!(ok(read(&f))?.digest(), e.digest());
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::ArchiveExists)
    );
    Ok(())
}

#[test]
fn capture_rechecks_sources_and_refuses_aliases_or_existing_pending_archive() -> TestResult {
    let f = Fixture::new()?;
    let floor = floor()?;
    let same = EvidenceCapture::open(
        &f.journal(),
        &f.checkpoint(),
        &f.journal(),
        &CHECKPOINT_KEY,
        &EVIDENCE_KEY,
        identity(),
        floor.envelope(),
    );
    assert!(matches!(
        same.err(),
        Some(EvidenceError::SameDirectory | EvidenceError::Store(StoreError::Locked))
    ));
    put(&f.journal().join(PENDING), b"first")?;
    let capture = ok(open(&f, floor.envelope()))?;
    // Noncooperating fixture change; the capture must recheck before writing.
    stdfs::write(f.journal().join(PENDING), b"changed")?;
    assert_eq!(capture.preserve().err(), Some(EvidenceError::ChangedOnDisk));
    assert!(!f.archive().join(ARCHIVE).exists());
    put(&f.archive().join(ARCHIVE_NEXT), b"interrupted archive")?;
    assert_eq!(
        open(&f, floor.envelope()).err(),
        Some(EvidenceError::ArchivePending)
    );
    assert_eq!(read(&f).err(), Some(EvidenceError::ArchivePending));
    assert_eq!(
        stdfs::read(f.archive().join(ARCHIVE_NEXT))?,
        b"interrupted archive"
    );
    Ok(())
}

#[test]
fn archive_interruption_never_changes_source_records_or_retries_ambiguous_write() -> TestResult {
    for stop in [PersistPhase::FileSynced, PersistPhase::Renamed] {
        let f = Fixture::new()?;
        let floor = floor()?;
        put(&f.journal().join(COMMITTED), floor.history())?;
        put(&f.journal().join(PENDING), b"unresolved")?;
        put(&f.checkpoint().join(ANCHOR), floor.envelope())?;
        let fault = StoreError::Io(io::ErrorKind::Other);
        let capture = ok(open(&f, floor.envelope()))?;
        assert_eq!(
            capture
                .preserve_with(|phase| if phase == stop { Err(fault) } else { Ok(()) })
                .err(),
            Some(EvidenceError::Store(fault))
        );
        assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, floor.history());
        assert_eq!(stdfs::read(f.journal().join(PENDING))?, b"unresolved");
        assert_eq!(stdfs::read(f.checkpoint().join(ANCHOR))?, floor.envelope());
        assert!(
            CheckpointStore::reopen(
                &f.checkpoint(),
                &f.journal(),
                &CHECKPOINT_KEY,
                identity(),
                floor.envelope()
            )
            .is_ok()
        );
        assert_eq!(
            JournalStore::reopen(&f.journal(), identity(), floor.history()).err(),
            Some(StoreError::PendingWrite)
        );
        if stop == PersistPhase::FileSynced {
            assert_eq!(read(&f).err(), Some(EvidenceError::ArchivePending));
            assert_eq!(
                open(&f, floor.envelope()).err(),
                Some(EvidenceError::ArchivePending)
            );
        } else {
            assert_eq!(
                ok(read(&f))?.journal_pending(),
                Some(b"unresolved".as_slice())
            );
            assert_eq!(
                open(&f, floor.envelope()).err(),
                Some(EvidenceError::ArchiveExists)
            );
        }
    }
    Ok(())
}

mod interruption;
