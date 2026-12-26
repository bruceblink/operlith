//! Capture unresolved recovery evidence without accepting it as history.
//! A distinct MAC domain authenticates the observation, not the events in
//! the captured files. A capture may include arbitrary malformed bytes.
//! Never log those bytes or use an evidence bundle as an approval, a
//! checkpoint, proof of freshness, or authority to delete pending files.
//! The caller supplies trusted private directories and an independent
//! authenticated minimum checkpoint. No source file is changed here.
use super::{
    ANCHOR, CheckpointError, HmacSha256, MAX_CHECKPOINT_BYTES, PENDING_ANCHOR, VerifiedCheckpoint,
    verify as verify_checkpoint,
};
use crate::summary::scope_recovery::{
    MAX_JOURNAL_BYTES, ScopeIdentity,
    store::{
        COMMITTED, PENDING, PersistPhase, StoreError, lock_directory, persist_slots, present,
        read_bounded_slot, read_slot,
    },
};
use hmac::Mac;
use rustix::fs;
use sha2::{Digest, Sha256};
use std::{os::fd::OwnedFd, path::Path};

const MAGIC: &[u8; 8] = b"RMGEVD01";
const DOMAIN: &[u8] = b"operlith.system.summary.recovery-evidence.v1\0";
const ARCHIVE: &str = "recovery-evidence.auth";
const ARCHIVE_NEXT: &str = "recovery-evidence.next";
const TAG_LEN: usize = 32;
const ABSENT: u32 = u32::MAX;
const LIMITS: [usize; 5] = [
    MAX_CHECKPOINT_BYTES,
    MAX_JOURNAL_BYTES,
    MAX_JOURNAL_BYTES,
    MAX_CHECKPOINT_BYTES,
    MAX_CHECKPOINT_BYTES,
];
pub const MAX_EVIDENCE_BYTES: usize =
    8 + 5 * 4 + 3 * MAX_CHECKPOINT_BYTES + 2 * MAX_JOURNAL_BYTES + TAG_LEN;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceError {
    Store(StoreError),
    Checkpoint(CheckpointError),
    InvalidEnvelope,
    InvalidKey,
    AuthenticationFailed,
    SameDirectory,
    ArchiveExists,
    ArchivePending,
    MissingArchive,
    ChangedOnDisk,
}

impl From<StoreError> for EvidenceError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
impl From<CheckpointError> for EvidenceError {
    fn from(error: CheckpointError) -> Self {
        Self::Checkpoint(error)
    }
}

/// An authenticated historical observation. The minimum is authenticated
/// separately; the four optional files are raw evidence, not trusted
/// journal records. Missing files and empty files have distinct encodings.
/// Do not expose this type to untrusted callers or log its contents.
pub struct RecoveryEvidence {
    envelope: Vec<u8>,
    minimum: VerifiedCheckpoint,
    files: [Option<Vec<u8>>; 4],
}

impl RecoveryEvidence {
    pub fn envelope(&self) -> &[u8] {
        &self.envelope
    }
    pub fn minimum(&self) -> &VerifiedCheckpoint {
        &self.minimum
    }
    pub fn journal_committed(&self) -> Option<&[u8]> {
        self.files[0].as_deref()
    }
    pub fn journal_pending(&self) -> Option<&[u8]> {
        self.files[1].as_deref()
    }
    pub fn checkpoint_committed(&self) -> Option<&[u8]> {
        self.files[2].as_deref()
    }
    pub fn checkpoint_pending(&self) -> Option<&[u8]> {
        self.files[3].as_deref()
    }

    /// Correlate an independently verified capture with later decisions.
    /// A digest alone is not approval or proof of current disk contents.
    pub fn digest(&self) -> [u8; 32] {
        Sha256::digest(&self.envelope).into()
    }
}

fn mac(key: &[u8; 32]) -> Result<HmacSha256, EvidenceError> {
    if *key == [0; 32] {
        return Err(EvidenceError::InvalidKey);
    }
    let mut mac = HmacSha256::new_from_slice(key).map_err(|_| EvidenceError::InvalidKey)?;
    mac.update(DOMAIN);
    Ok(mac)
}

fn encode_field(
    out: &mut Vec<u8>,
    field: Option<&[u8]>,
    limit: usize,
) -> Result<(), EvidenceError> {
    match field {
        None => out.extend_from_slice(&ABSENT.to_be_bytes()),
        Some(bytes) => {
            if bytes.len() > limit {
                return Err(EvidenceError::InvalidEnvelope);
            }
            let len = u32::try_from(bytes.len()).map_err(|_| EvidenceError::InvalidEnvelope)?;
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(bytes);
        }
    }
    Ok(())
}

fn decode_field<'a>(input: &mut &'a [u8], limit: usize) -> Result<Option<&'a [u8]>, EvidenceError> {
    let len: [u8; 4] = input
        .get(..4)
        .ok_or(EvidenceError::InvalidEnvelope)?
        .try_into()
        .map_err(|_| EvidenceError::InvalidEnvelope)?;
    *input = input.get(4..).ok_or(EvidenceError::InvalidEnvelope)?;
    let len = u32::from_be_bytes(len);
    if len == ABSENT {
        return Ok(None);
    }
    let len = len as usize;
    if len > limit {
        return Err(EvidenceError::InvalidEnvelope);
    }
    let bytes = input.get(..len).ok_or(EvidenceError::InvalidEnvelope)?;
    *input = input.get(len..).ok_or(EvidenceError::InvalidEnvelope)?;
    Ok(Some(bytes))
}

fn seal(
    checkpoint_key: &[u8; 32],
    evidence_key: &[u8; 32],
    identity: ScopeIdentity,
    minimum: &VerifiedCheckpoint,
    files: &[Option<Vec<u8>>; 4],
) -> Result<RecoveryEvidence, EvidenceError> {
    let mut envelope = MAGIC.to_vec();
    encode_field(&mut envelope, Some(minimum.envelope()), LIMITS[0])?;
    for (file, limit) in files.iter().zip(LIMITS[1..].iter()) {
        encode_field(&mut envelope, file.as_deref(), *limit)?;
    }
    let mut mac = mac(evidence_key)?;
    mac.update(&envelope);
    envelope.extend_from_slice(&mac.finalize().into_bytes());
    verify(checkpoint_key, evidence_key, identity, &envelope)
}

/// Verify the separate observation envelope, then the embedded checkpoint.
/// Neither this method nor the embedded checkpoint establishes freshness.
/// The checkpoint key and evidence key are supplied by the trusted caller.
pub fn verify(
    checkpoint_key: &[u8; 32],
    evidence_key: &[u8; 32],
    identity: ScopeIdentity,
    envelope: &[u8],
) -> Result<RecoveryEvidence, EvidenceError> {
    if checkpoint_key == evidence_key {
        return Err(EvidenceError::InvalidKey);
    }
    if envelope.len() < MAGIC.len() + LIMITS.len() * 4 + TAG_LEN
        || envelope.len() > MAX_EVIDENCE_BYTES
        || !envelope.starts_with(MAGIC)
    {
        return Err(EvidenceError::InvalidEnvelope);
    }
    let end = envelope.len() - TAG_LEN;
    let mut mac = mac(evidence_key)?;
    mac.update(&envelope[..end]);
    mac.verify_slice(&envelope[end..])
        .map_err(|_| EvidenceError::AuthenticationFailed)?;
    let mut fields = &envelope[MAGIC.len()..end];
    let floor = decode_field(&mut fields, LIMITS[0])?.ok_or(EvidenceError::InvalidEnvelope)?;
    let minimum = verify_checkpoint(checkpoint_key, identity, floor)?;
    let mut files = [None, None, None, None];
    for (file, limit) in files.iter_mut().zip(LIMITS[1..].iter()) {
        *file = decode_field(&mut fields, *limit)?.map(<[u8]>::to_vec);
    }
    if !fields.is_empty() {
        return Err(EvidenceError::InvalidEnvelope);
    }
    Ok(RecoveryEvidence {
        envelope: envelope.to_vec(),
        minimum,
        files,
    })
}

fn separate(dirs: &[&OwnedFd]) -> Result<(), EvidenceError> {
    let mut identities = Vec::with_capacity(dirs.len());
    for dir in dirs {
        let stat = fs::fstat(dir).map_err(StoreError::from)?;
        let identity = (stat.st_dev, stat.st_ino);
        if identities.contains(&identity) {
            return Err(EvidenceError::SameDirectory);
        }
        identities.push(identity);
    }
    Ok(())
}

fn snapshot(
    journal: &OwnedFd,
    checkpoint: &OwnedFd,
) -> Result<[Option<Vec<u8>>; 4], EvidenceError> {
    Ok([
        read_slot(journal, COMMITTED)?,
        read_slot(journal, PENDING)?,
        read_bounded_slot(checkpoint, ANCHOR, MAX_CHECKPOINT_BYTES)?,
        read_bounded_slot(checkpoint, PENDING_ANCHOR, MAX_CHECKPOINT_BYTES)?,
    ])
}

/// Capture one bounded snapshot under both source locks and the separate
/// archive-directory lock. All three directories are pre-existing private
/// mode-0700 directories with trusted ancestors. One archive per directory;
/// never overwrite an archive or discard a partial archive. No source
/// mutation, no pending-file promotion and no automatic recovery claim.
/// A failed write may have taken effect; inspect the archive explicitly.
pub struct EvidenceCapture {
    journal_dir: OwnedFd,
    checkpoint_dir: OwnedFd,
    archive_dir: OwnedFd,
    evidence: RecoveryEvidence,
}

impl EvidenceCapture {
    pub fn open(
        journal_dir: &Path,
        checkpoint_dir: &Path,
        archive_dir: &Path,
        checkpoint_key: &[u8; 32],
        evidence_key: &[u8; 32],
        identity: ScopeIdentity,
        trusted_minimum: &[u8],
    ) -> Result<Self, EvidenceError> {
        let minimum = verify_checkpoint(checkpoint_key, identity, trusted_minimum)?;
        let journal_dir = lock_directory(journal_dir)?;
        let checkpoint_dir = lock_directory(checkpoint_dir)?;
        let archive_dir = lock_directory(archive_dir)?;
        separate(&[&journal_dir, &checkpoint_dir, &archive_dir])?;
        if present(&archive_dir, ARCHIVE_NEXT)? {
            return Err(EvidenceError::ArchivePending);
        }
        if present(&archive_dir, ARCHIVE)? {
            return Err(EvidenceError::ArchiveExists);
        }
        let files = snapshot(&journal_dir, &checkpoint_dir)?;
        let evidence = seal(checkpoint_key, evidence_key, identity, &minimum, &files)?;
        Ok(Self {
            journal_dir,
            checkpoint_dir,
            archive_dir,
            evidence,
        })
    }

    pub fn preserve(self) -> Result<RecoveryEvidence, EvidenceError> {
        self.preserve_with(|_| Ok(()))
    }

    // Consume on either success or failure. A new attempt requires a new
    // observation, locks and independently supplied trusted minimum.
    fn preserve_with(
        self,
        phase: impl FnMut(PersistPhase) -> Result<(), StoreError>,
    ) -> Result<RecoveryEvidence, EvidenceError> {
        if snapshot(&self.journal_dir, &self.checkpoint_dir)? != self.evidence.files {
            return Err(EvidenceError::ChangedOnDisk);
        }
        if present(&self.archive_dir, ARCHIVE_NEXT)? {
            return Err(EvidenceError::ArchivePending);
        }
        if present(&self.archive_dir, ARCHIVE)? {
            return Err(EvidenceError::ArchiveExists);
        }
        persist_slots(
            &self.archive_dir,
            ARCHIVE,
            ARCHIVE_NEXT,
            self.evidence.envelope(),
            true,
            phase,
        )?;
        Ok(self.evidence)
    }
}

/// Read a completed archive without mutating it or either source. A pending
/// archive blocks this path even if a committed archive also exists.
/// A valid historical archive is NOT proof that the current sources match.
pub fn read_archive(
    archive_dir: &Path,
    checkpoint_key: &[u8; 32],
    evidence_key: &[u8; 32],
    identity: ScopeIdentity,
) -> Result<RecoveryEvidence, EvidenceError> {
    let dir = lock_directory(archive_dir)?;
    if present(&dir, ARCHIVE_NEXT)? {
        return Err(EvidenceError::ArchivePending);
    }
    let bytes = read_bounded_slot(&dir, ARCHIVE, MAX_EVIDENCE_BYTES)?
        .ok_or(EvidenceError::MissingArchive)?;
    verify(checkpoint_key, evidence_key, identity, &bytes)
}

#[cfg(test)]
mod tests;
