//! Independent, bounded evidence preservation for real owner-loss fixtures.
//! The archive is a historical observation, never authority to restore
//! custody, remove unresolved pending bytes, or declare reclamation.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::evidence::{
    EvidenceCapture, EvidenceError, RecoveryEvidence, read_archive,
};
use pending_evidence::RetainedPending;

const ARCHIVE_KEY: [u8; 32] = [0x53; 32]; // Separate synthetic fixture key.
const CAPTURE: &str = "summary::scope_recovery::kernel::tests::guardian_restart::guarded::owner_loss::archive_evidence::capture_child";
const ARCHIVE_DIR: &str = "evidence-archive";
const MINIMUM: &str = "evidence-minimum";
const DIGEST: &str = "expected-evidence-digest";

fn open_capture(
    root: &Path,
    identity: ScopeIdentity,
    before: &[u8],
) -> Result<EvidenceCapture, EvidenceError> {
    EvidenceCapture::open(
        &root.join("journal"),
        &root.join("anchor"),
        &root.join(ARCHIVE_DIR),
        &KEY,
        &ARCHIVE_KEY,
        identity,
        before,
    )
}

fn checked_archive(
    root: &Path,
    stage: RetainedPending,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
) -> TestResult<RecoveryEvidence> {
    let evidence = ok(read_archive(
        &root.join(ARCHIVE_DIR),
        &KEY,
        &ARCHIVE_KEY,
        before.identity(),
    ))?;
    assert_eq!(evidence.minimum().envelope(), before.envelope());
    assert_eq!(evidence.checkpoint_committed(), Some(before.envelope()));
    match stage {
        RetainedPending::Journal(stage) => {
            assert_eq!(evidence.journal_committed(), Some(before.history()));
            let pending = match stage {
                PendingJournalPhase::Created => &[][..],
                PendingJournalPhase::Written | PendingJournalPhase::FileSynced => target.history(),
            };
            assert_eq!(evidence.journal_pending(), Some(pending));
            assert_eq!(evidence.checkpoint_pending(), None);
        }
        RetainedPending::EmptyAnchor => {
            assert_eq!(evidence.journal_committed(), Some(target.history()));
            assert_eq!(evidence.journal_pending(), None);
            assert_eq!(evidence.checkpoint_pending(), Some(&[][..]));
        }
    }
    Ok(evidence)
}

pub(super) fn capture(
    stores: &PrivateStores,
    scope: &ObservedScope,
    stage: RetainedPending,
    before: &VerifiedCheckpoint,
    target: &VerifiedCheckpoint,
) -> TestResult {
    let root = &stores.0;
    stdfs::DirBuilder::new()
        .mode(0o700)
        .create(root.join(ARCHIVE_DIR))?;
    // The minimum originates from the independent in-memory oracle,
    // not from the possibly unconfirmed current journal or checkpoint.
    stdfs::write(root.join(MINIMUM), before.envelope())?;
    let mut child = ChildGuard(
        helper(CAPTURE)?
            .env("OPERLITH_OWNER_LOSS_ROOT", root)
            .stdin(Stdio::null())
            .spawn()?,
    );
    // No group fd, worker pidfd, custodian pidfd, lifeline, or control
    // socket is sent to the independent evidence-only child.
    assert!(wait_child(&mut child.0)?.success());
    let evidence = checked_archive(root, stage, before, target)?;
    let observation = ok(scope.observe_evidence(&evidence))?;
    assert_eq!(observation.evidence_digest, evidence.digest());
    assert_eq!(observation.kernel.occupancy, Occupancy::Populated);
    assert_eq!(observation.kernel.identity, before.identity());
    stdfs::write(root.join(DIGEST), evidence.digest())?;

    // Existing evidence is immutable under the cooperative store API.
    assert_eq!(
        open_capture(root, before.identity(), before.envelope()).err(),
        Some(EvidenceError::ArchiveExists)
    );
    let reopened = checked_archive(root, stage, before, target)?;
    assert_eq!(reopened.envelope(), evidence.envelope());
    stage.assert_preserved(root, before.identity(), before, target)?;
    Ok(())
}

pub(super) fn verify_replacement(
    root: &Path,
    scope: &ObservedScope,
    stage: Option<RetainedPending>,
    before: &VerifiedCheckpoint,
    occupancy: Occupancy,
) -> TestResult {
    let Some(stage) = stage else {
        return Ok(());
    };
    let target = ok(verify(
        &KEY,
        before.identity(),
        &stdfs::read(root.join("expected-pending-target"))?,
    ))?;
    let evidence = checked_archive(root, stage, before, &target)?;
    let digest = stdfs::read(root.join(DIGEST))?;
    assert_eq!(evidence.digest().as_slice(), digest);
    let observation = ok(scope.observe_evidence(&evidence))?;
    assert_eq!(observation.evidence_digest.as_slice(), digest);
    assert_eq!(observation.kernel.identity, before.identity());
    assert_eq!(observation.kernel.occupancy, occupancy);
    // Caller still tests MissingHandle and refusal of pending repair
    // and reclamation. Correlation does not confer custody.
    Ok(())
}

#[test]
#[ignore = "private independent evidence-only helper"]
fn capture_child() -> TestResult {
    let root = PathBuf::from(std::env::var("OPERLITH_OWNER_LOSS_ROOT")?);
    let identity: ScopeIdentity =
        serde_json::from_slice(&stdfs::read(root.join("expected-identity"))?)?;
    let before = stdfs::read(root.join(MINIMUM))?;
    let capture = ok(open_capture(&root, identity, &before))?;
    let evidence = ok(capture.preserve())?;
    assert_eq!(evidence.minimum().envelope(), before);
    Ok(())
}
