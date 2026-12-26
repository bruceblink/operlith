//! J1-A candidate for a bounded local recovery journal.
//! It models recorded observations, not live kernel identity or authority.
//! No filesystem, process, signal, grant or capability side effects.
//! A decoded journal is untrusted, even when its last entry records reclamation.
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{fmt, marker::PhantomData, num::NonZeroU64};

pub mod kernel;
pub mod store;

pub const MAX_JOURNAL_BYTES: usize = 32 * 1024;
pub const MAX_ENTRIES: usize = 32;
const MAX_ENTRY_BYTES: usize = 1024;
const VERSION: u32 = 1;

/// Candidate identity fields supplied by a trusted local launcher. Values
/// in a journal are claims, not a verified cgroup handle. The caller must
/// independently verify boot, namespace, mount and directory identity.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeIdentity {
    pub scope_id: [u8; 16],
    pub boot_id: [u8; 16],
    pub cgroup_namespace_inode: NonZeroU64,
    pub mount_id: NonZeroU64,
    pub directory_device: u64,
    pub directory_inode: NonZeroU64,
    pub resource_generation: NonZeroU64,
}

impl ScopeIdentity {
    fn valid(self) -> bool {
        self.scope_id != [0; 16] && self.boot_id != [0; 16]
    }
}

/// Observations are only recorded by this model; they confer no permission
/// to launch or terminate processes. ReclamationObserved is not a proof.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeEvent {
    Prepared,
    Started,
    StopRequested,
    ReapPending,
    ObservationLost,
    RecoveryClaimed,
    ReclamationObserved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordedState {
    Prepared,
    Running,
    Stopping,
    PendingReap,
    Unknown,
    ReclamationRecorded,
}

/// All decoded histories, including terminal ones, need independent
/// reconciliation. There is deliberately no "safe to reuse" outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryRequirement {
    ReconcileOutstanding,
    RevalidateRecordedReclamation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JournalError {
    InvalidEncoding,
    UnsupportedVersion,
    InvalidIdentity,
    IdentityMismatch,
    StaleOwner,
    StaleRevision,
    RecoveryClaimRequired,
    InvalidTransition,
    LimitExceeded,
    CounterExhausted,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    version: u32,
    #[serde(deserialize_with = "object_only")]
    identity: ScopeIdentity,
    owner_epoch: NonZeroU64,
    revision: NonZeroU64,
    event: ScopeEvent,
}

// Serde derived structs accept positional sequences. The record contract
// requires actual objects and rejects duplicate/unknown fields at each level.
fn object_only<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    struct ObjectVisitor<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
        type Value = T;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a JSON object")
        }
        fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(ObjectVisitor(PhantomData))
}

fn next(value: NonZeroU64) -> Result<NonZeroU64, JournalError> {
    value
        .get()
        .checked_add(1)
        .and_then(NonZeroU64::new)
        .ok_or(JournalError::CounterExhausted)
}

fn transition(state: RecordedState, event: ScopeEvent) -> Result<RecordedState, JournalError> {
    use RecordedState as S;
    use ScopeEvent as E;
    // No transition can restart a stopped, uncertain or terminal scope.
    // Recovery only records a new owner claim and returns to Unknown.
    match (state, event) {
        (S::Prepared, E::Started) => Ok(S::Running),
        (S::Prepared | S::Running, E::StopRequested) => Ok(S::Stopping),
        (S::Stopping | S::Unknown, E::ReapPending) => Ok(S::PendingReap),
        (S::Prepared | S::Running | S::Stopping | S::PendingReap, E::ObservationLost)
        | (
            S::Prepared | S::Running | S::Stopping | S::PendingReap | S::Unknown,
            E::RecoveryClaimed,
        ) => Ok(S::Unknown),
        (S::Running | S::Stopping | S::PendingReap | S::Unknown, E::ReclamationObserved) => {
            Ok(S::ReclamationRecorded)
        }
        _ => Err(JournalError::InvalidTransition),
    }
}

/// Single invocation, bounded append-only record model. Does not allocate
/// a kernel scope, generate IDs, hold an exclusive OS lock or persist bytes.
/// Never use a record (including a successful replay) as execution authority.
#[derive(Clone, Debug)]
pub struct ScopeJournal {
    entries: Vec<Entry>,
    identity: ScopeIdentity,
    owner_epoch: NonZeroU64,
    revision: NonZeroU64,
    state: RecordedState,
    must_claim: bool,
}

impl ScopeJournal {
    pub fn prepare(identity: ScopeIdentity, owner_epoch: NonZeroU64) -> Result<Self, JournalError> {
        if !identity.valid() {
            return Err(JournalError::InvalidIdentity);
        }
        let entry = Entry {
            version: VERSION,
            identity,
            owner_epoch,
            revision: NonZeroU64::MIN,
            event: ScopeEvent::Prepared,
        };
        Ok(Self {
            entries: vec![entry],
            identity,
            owner_epoch,
            revision: entry.revision,
            state: RecordedState::Prepared,
            must_claim: false,
        })
    }

    pub fn identity(&self) -> ScopeIdentity {
        self.identity
    }
    pub fn owner_epoch(&self) -> NonZeroU64 {
        self.owner_epoch
    }
    pub fn revision(&self) -> NonZeroU64 {
        self.revision
    }
    pub fn recorded_state(&self) -> RecordedState {
        self.state
    }
    pub fn recovery_requirement(&self) -> RecoveryRequirement {
        if self.state == RecordedState::ReclamationRecorded {
            RecoveryRequirement::RevalidateRecordedReclamation
        } else {
            RecoveryRequirement::ReconcileOutstanding
        }
    }

    /// Compare-and-append in this model only. A recovery claim advances
    /// the owner epoch exactly once and invalidates the old epoch. This
    /// is not an interprocess lock, kernel fencing token, or authorization.
    pub fn append(
        &mut self,
        expected_identity: ScopeIdentity,
        expected_epoch: NonZeroU64,
        expected_revision: NonZeroU64,
        event: ScopeEvent,
    ) -> Result<(), JournalError> {
        if expected_identity != self.identity {
            return Err(JournalError::IdentityMismatch);
        }
        if expected_epoch != self.owner_epoch {
            return Err(JournalError::StaleOwner);
        }
        if expected_revision != self.revision {
            return Err(JournalError::StaleRevision);
        }
        if self.must_claim && event != ScopeEvent::RecoveryClaimed {
            return Err(JournalError::RecoveryClaimRequired);
        }
        let owner_epoch = if event == ScopeEvent::RecoveryClaimed {
            next(self.owner_epoch)?
        } else {
            self.owner_epoch
        };
        self.apply(Entry {
            version: VERSION,
            identity: self.identity,
            owner_epoch,
            revision: next(self.revision)?,
            event,
        })?;
        self.must_claim = false;
        Ok(())
    }

    fn apply(&mut self, entry: Entry) -> Result<(), JournalError> {
        if self.entries.len() >= MAX_ENTRIES {
            return Err(JournalError::LimitExceeded);
        }
        if entry.version != VERSION {
            return Err(JournalError::UnsupportedVersion);
        }
        if entry.identity != self.identity {
            return Err(JournalError::IdentityMismatch);
        }
        let expected_epoch = if entry.event == ScopeEvent::RecoveryClaimed {
            next(self.owner_epoch)?
        } else {
            self.owner_epoch
        };
        if entry.owner_epoch != expected_epoch {
            return Err(JournalError::StaleOwner);
        }
        if entry.revision != next(self.revision)? {
            return Err(JournalError::StaleRevision);
        }
        let state = transition(self.state, entry.event)?;
        // Commit only after all checks pass; a rejected entry is inert.
        self.entries.push(entry);
        self.owner_epoch = entry.owner_epoch;
        self.revision = entry.revision;
        self.state = state;
        Ok(())
    }

    /// Deterministic bounded JSON Lines snapshot. No arbitrary paths,
    /// commands, numeric process identifiers, grant secrets or result data.
    pub fn encode(&self) -> Result<Vec<u8>, JournalError> {
        let mut bytes = Vec::new();
        for entry in &self.entries {
            let start = bytes.len();
            serde_json::to_writer(&mut bytes, entry).map_err(|_| JournalError::InvalidEncoding)?;
            if bytes.len() - start > MAX_ENTRY_BYTES {
                return Err(JournalError::LimitExceeded);
            }
            bytes.push(b'\n');
            if bytes.len() > MAX_JOURNAL_BYTES {
                return Err(JournalError::LimitExceeded);
            }
        }
        Ok(bytes)
    }

    /// Strict replay, requiring the independently supplied expected scope
    /// identity. A syntactically valid, complete old prefix cannot be
    /// detected here; durability, authenticity and rollback detection are
    /// external prerequisites. Never continue execution from replay.
    pub fn decode(bytes: &[u8], expected_identity: ScopeIdentity) -> Result<Self, JournalError> {
        if bytes.len() > MAX_JOURNAL_BYTES {
            return Err(JournalError::LimitExceeded);
        }
        let content = bytes
            .strip_suffix(b"\n")
            .ok_or(JournalError::InvalidEncoding)?;
        let mut lines = content.split(|byte| *byte == b'\n');
        let first = decode_entry(lines.next().ok_or(JournalError::InvalidEncoding)?)?;
        if first.identity != expected_identity {
            return Err(JournalError::IdentityMismatch);
        }
        if first.event != ScopeEvent::Prepared || first.revision != NonZeroU64::MIN {
            return Err(JournalError::InvalidTransition);
        }
        let mut journal = Self::prepare(first.identity, first.owner_epoch)?;
        for line in lines {
            if journal.entries.len() >= MAX_ENTRIES {
                return Err(JournalError::LimitExceeded);
            }
            journal.apply(decode_entry(line)?)?;
        }
        // Replay is not a surviving owner lease. Before appending any
        // observation, a recovery claim must record a new epoch. This
        // still does not authorize an OS operation or prove ownership.
        journal.must_claim = true;
        Ok(journal)
    }
}

fn decode_entry(line: &[u8]) -> Result<Entry, JournalError> {
    if line.len() > MAX_ENTRY_BYTES {
        return Err(JournalError::LimitExceeded);
    }
    if line.first() != Some(&b'{') || line.last() != Some(&b'}') {
        return Err(JournalError::InvalidEncoding);
    }
    let entry: Entry = serde_json::from_slice(line).map_err(|_| JournalError::InvalidEncoding)?;
    if entry.version != VERSION {
        return Err(JournalError::UnsupportedVersion);
    }
    if !entry.identity.valid() {
        return Err(JournalError::InvalidIdentity);
    }
    Ok(entry)
}

#[cfg(test)]
mod tests;
