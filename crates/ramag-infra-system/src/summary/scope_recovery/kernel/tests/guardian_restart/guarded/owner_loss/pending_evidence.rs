//! The replacement receives no custody handles. Retained evidence is
//! rechecked in the independent process, never interpreted as approval.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum RetainedPending {
    Journal(PendingJournalPhase),
    EmptyAnchor,
}

impl RetainedPending {
    pub(super) fn assert_preserved(
        self,
        root: &Path,
        identity: ScopeIdentity,
        before: &VerifiedCheckpoint,
        target: &VerifiedCheckpoint,
    ) -> TestResult {
        match self {
            Self::Journal(stage) => {
                journal_pending::assert_preserved(root, identity, before, target, stage)
            }
            Self::EmptyAnchor => {
                anchor_early::assert_empty_preserved(root, identity, before, target)
            }
        }
    }
}

pub(super) fn replacement_phase(stage: Option<RetainedPending>, occupancy: &str) -> String {
    let label = match stage {
        None => return occupancy.into(),
        Some(RetainedPending::Journal(PendingJournalPhase::Created)) => "journal-created",
        Some(RetainedPending::Journal(PendingJournalPhase::Written)) => "journal-written",
        Some(RetainedPending::Journal(PendingJournalPhase::FileSynced)) => "journal-file-synced",
        Some(RetainedPending::EmptyAnchor) => "anchor-created",
    };
    format!("{label}:{occupancy}")
}

pub(super) fn parse_replacement_phase(phase: &str) -> TestResult<(Option<RetainedPending>, &str)> {
    let Some((stage, occupancy)) = phase.split_once(':') else {
        return Ok((None, phase));
    };
    let stage = match stage {
        "journal-created" => RetainedPending::Journal(PendingJournalPhase::Created),
        "journal-written" => RetainedPending::Journal(PendingJournalPhase::Written),
        "journal-file-synced" => RetainedPending::Journal(PendingJournalPhase::FileSynced),
        "anchor-created" => RetainedPending::EmptyAnchor,
        _ => return Err("unknown retained pending stage".into()),
    };
    Ok((Some(stage), occupancy))
}
