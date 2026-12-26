use super::*;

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

fn append(journal: &mut ScopeJournal, event: ScopeEvent) -> Result<(), JournalError> {
    journal.append(
        journal.identity(),
        journal.owner_epoch(),
        journal.revision(),
        event,
    )
}

fn error(bytes: &[u8], expected: ScopeIdentity) -> Option<JournalError> {
    ScopeJournal::decode(bytes, expected).err()
}

#[test]
fn normal_lifecycle_roundtrips_without_authorizing_reuse() -> Result<(), JournalError> {
    let id = identity();
    let mut journal = ScopeJournal::prepare(id, nz(1))?;
    assert_eq!(journal.recorded_state(), RecordedState::Prepared);
    append(&mut journal, ScopeEvent::Started)?;
    append(&mut journal, ScopeEvent::StopRequested)?;
    append(&mut journal, ScopeEvent::ReapPending)?;
    append(&mut journal, ScopeEvent::ReclamationObserved)?;
    assert_eq!(journal.recorded_state(), RecordedState::ReclamationRecorded);
    let bytes = journal.encode()?;
    let mut restored = ScopeJournal::decode(&bytes, id)?;
    assert_eq!(restored.encode()?, bytes);
    assert_eq!(restored.revision(), nz(5));
    assert_eq!(
        restored.recovery_requirement(),
        RecoveryRequirement::RevalidateRecordedReclamation
    );
    assert_eq!(
        append(&mut restored, ScopeEvent::Started),
        Err(JournalError::RecoveryClaimRequired)
    );
    assert_eq!(
        append(&mut restored, ScopeEvent::RecoveryClaimed),
        Err(JournalError::InvalidTransition)
    );
    assert_eq!(restored.encode()?, bytes);
    Ok(())
}

#[test]
fn restart_from_prepared_cannot_start_and_recovery_fences_old_owner() -> Result<(), JournalError> {
    let id = identity();
    let original = ScopeJournal::prepare(id, nz(17))?;
    let mut journal = ScopeJournal::decode(&original.encode()?, id)?;
    assert_eq!(
        append(&mut journal, ScopeEvent::Started),
        Err(JournalError::RecoveryClaimRequired)
    );
    assert_eq!(
        journal.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    append(&mut journal, ScopeEvent::RecoveryClaimed)?;
    assert_eq!(journal.recorded_state(), RecordedState::Unknown);
    assert_eq!(journal.owner_epoch(), nz(18));
    let snapshot = journal.encode()?;
    assert_eq!(
        journal.append(id, nz(17), nz(2), ScopeEvent::ReclamationObserved),
        Err(JournalError::StaleOwner)
    );
    assert_eq!(
        journal.append(id, nz(18), nz(1), ScopeEvent::ReclamationObserved),
        Err(JournalError::StaleRevision)
    );
    assert_eq!(
        append(&mut journal, ScopeEvent::Started),
        Err(JournalError::InvalidTransition)
    );
    assert_eq!(journal.encode()?, snapshot);
    append(&mut journal, ScopeEvent::ReapPending)?;
    append(&mut journal, ScopeEvent::ReclamationObserved)?;
    assert_eq!(
        journal.recovery_requirement(),
        RecoveryRequirement::RevalidateRecordedReclamation
    );
    Ok(())
}

#[test]
fn live_uncertain_scope_never_restarts() -> Result<(), JournalError> {
    let mut journal = ScopeJournal::prepare(identity(), nz(1))?;
    append(&mut journal, ScopeEvent::Started)?;
    append(&mut journal, ScopeEvent::ObservationLost)?;
    assert_eq!(journal.recorded_state(), RecordedState::Unknown);
    assert_eq!(
        append(&mut journal, ScopeEvent::Started),
        Err(JournalError::InvalidTransition)
    );
    append(&mut journal, ScopeEvent::RecoveryClaimed)?;
    assert_eq!(journal.owner_epoch(), nz(2));
    append(&mut journal, ScopeEvent::ReapPending)?;
    assert_eq!(
        append(&mut journal, ScopeEvent::StopRequested),
        Err(JournalError::InvalidTransition)
    );
    append(&mut journal, ScopeEvent::ObservationLost)?;
    assert_eq!(
        journal.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    Ok(())
}

#[test]
fn every_identity_field_is_bound() -> Result<(), JournalError> {
    let id = identity();
    let mut journal = ScopeJournal::prepare(id, nz(1))?;
    let bytes = journal.encode()?;
    let mismatches = [
        ScopeIdentity {
            scope_id: [8; 16],
            ..id
        },
        ScopeIdentity {
            boot_id: [8; 16],
            ..id
        },
        ScopeIdentity {
            cgroup_namespace_inode: nz(8),
            ..id
        },
        ScopeIdentity {
            mount_id: nz(8),
            ..id
        },
        ScopeIdentity {
            directory_device: 8,
            ..id
        },
        ScopeIdentity {
            directory_inode: nz(8),
            ..id
        },
        ScopeIdentity {
            resource_generation: nz(8),
            ..id
        },
    ];
    for mismatch in mismatches {
        assert_eq!(
            error(&bytes, mismatch),
            Some(JournalError::IdentityMismatch)
        );
        assert_eq!(
            journal.append(mismatch, nz(1), nz(1), ScopeEvent::Started),
            Err(JournalError::IdentityMismatch)
        );
    }
    assert_eq!(journal.encode()?, bytes);
    assert_eq!(
        ScopeJournal::prepare(
            ScopeIdentity {
                scope_id: [0; 16],
                ..id
            },
            nz(1)
        )
        .err(),
        Some(JournalError::InvalidIdentity)
    );
    assert_eq!(
        ScopeJournal::prepare(
            ScopeIdentity {
                boot_id: [0; 16],
                ..id
            },
            nz(1)
        )
        .err(),
        Some(JournalError::InvalidIdentity)
    );
    Ok(())
}

#[test]
fn replay_rejects_gaps_duplicates_mixed_scope_and_forged_owner_change() -> Result<(), JournalError>
{
    let id = identity();
    let mut journal = ScopeJournal::prepare(id, nz(1))?;
    append(&mut journal, ScopeEvent::Started)?;
    let first = journal.entries[0];
    let second = journal.entries[1];
    fn bytes(entries: &[Entry]) -> Result<Vec<u8>, JournalError> {
        let mut output = Vec::new();
        for entry in entries {
            serde_json::to_writer(&mut output, entry).map_err(|_| JournalError::InvalidEncoding)?;
            output.push(b'\n');
        }
        Ok(output)
    }
    for (entry, expected) in [
        (first, JournalError::StaleRevision),
        (
            Entry {
                revision: nz(3),
                ..second
            },
            JournalError::StaleRevision,
        ),
        (
            Entry {
                owner_epoch: nz(2),
                ..second
            },
            JournalError::StaleOwner,
        ),
        (
            Entry {
                event: ScopeEvent::RecoveryClaimed,
                ..second
            },
            JournalError::StaleOwner,
        ),
        (
            Entry {
                event: ScopeEvent::RecoveryClaimed,
                owner_epoch: nz(3),
                ..second
            },
            JournalError::StaleOwner,
        ),
        (
            Entry {
                identity: ScopeIdentity {
                    resource_generation: nz(8),
                    ..id
                },
                ..second
            },
            JournalError::IdentityMismatch,
        ),
        (
            Entry {
                event: ScopeEvent::Prepared,
                ..second
            },
            JournalError::InvalidTransition,
        ),
        (
            Entry {
                event: ScopeEvent::ReclamationObserved,
                ..second
            },
            JournalError::InvalidTransition,
        ),
        (
            Entry {
                version: 2,
                ..second
            },
            JournalError::UnsupportedVersion,
        ),
    ] {
        assert_eq!(error(&bytes(&[first, entry])?, id), Some(expected));
    }
    assert_eq!(
        error(&bytes(&[second])?, id),
        Some(JournalError::InvalidTransition)
    );
    Ok(())
}

#[test]
fn malformed_unknown_duplicate_nested_fields_and_array_shapes_fail_closed()
-> Result<(), JournalError> {
    let id = identity();
    let journal = ScopeJournal::prepare(id, nz(1))?;
    let valid = String::from_utf8(journal.encode()?).map_err(|_| JournalError::InvalidEncoding)?;
    for malformed in [
        valid.replace("\"version\":1", "\"version\":1,\"version\":1"),
        valid.replace("\"version\":1", "\"version\":1,\"unknown\":0"),
        valid.replace(
            "\"directory_device\":5",
            "\"directory_device\":5,\"directory_device\":5",
        ),
        valid.replace(
            "\"directory_device\":5",
            "\"directory_device\":5,\"unknown\":0",
        ),
        valid.replace("\"directory_device\":5,", ""),
        valid.replace("\"owner_epoch\":1", "\"owner_epoch\":0"),
        valid.replace("\"revision\":1", "\"revision\":0"),
        valid.replace("\"mount_id\":4", "\"mount_id\":0"),
        valid.replace("\"prepared\"", "\"arbitrary\""),
        valid.replace("\"identity\":{", "\"identity\":["),
        "[]\n".to_string(),
        format!("{valid}\n"),
        format!("{valid}invalid\n"),
        valid.trim_end_matches('\n').to_string(),
    ] {
        assert_eq!(
            error(malformed.as_bytes(), id),
            Some(JournalError::InvalidEncoding)
        );
    }
    // Nested arrays would otherwise be accepted by Serde's struct visitor.
    let nested = format!(
        "{{\"version\":1,\"identity\":[[{}],[{}],3,4,5,6,7],\"owner_epoch\":1,\"revision\":1,\"event\":\"prepared\"}}\n",
        ["1"; 16].join(","),
        ["2"; 16].join(",")
    );
    assert_eq!(
        error(nested.as_bytes(), id),
        Some(JournalError::InvalidEncoding)
    );
    assert_eq!(error(&[], id), Some(JournalError::InvalidEncoding));
    Ok(())
}

#[test]
fn complete_old_prefix_remains_untrusted_and_truncated_tail_is_rejected() -> Result<(), JournalError>
{
    let id = identity();
    let mut journal = ScopeJournal::prepare(id, nz(1))?;
    let prefix = journal.encode()?;
    append(&mut journal, ScopeEvent::Started)?;
    let mut bytes = journal.encode()?;
    bytes.pop();
    assert_eq!(error(&bytes, id), Some(JournalError::InvalidEncoding));
    // A complete old prefix is valid data, not evidence of a current scope.
    let mut restored = ScopeJournal::decode(&prefix, id)?;
    assert_eq!(
        restored.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    assert_eq!(
        append(&mut restored, ScopeEvent::Started),
        Err(JournalError::RecoveryClaimRequired)
    );
    Ok(())
}

#[test]
fn counter_and_size_limits_do_not_mutate_model() -> Result<(), JournalError> {
    let id = identity();
    let mut journal = ScopeJournal::prepare(id, NonZeroU64::MAX)?;
    let before = journal.encode()?;
    assert_eq!(
        append(&mut journal, ScopeEvent::RecoveryClaimed),
        Err(JournalError::CounterExhausted)
    );
    assert_eq!(journal.encode()?, before);
    let mut journal = ScopeJournal::prepare(id, nz(1))?;
    for _ in 1..MAX_ENTRIES {
        append(&mut journal, ScopeEvent::RecoveryClaimed)?;
    }
    assert_eq!(journal.revision().get(), MAX_ENTRIES as u64);
    let before = journal.encode()?;
    assert_eq!(
        append(&mut journal, ScopeEvent::ReclamationObserved),
        Err(JournalError::LimitExceeded)
    );
    assert_eq!(journal.encode()?, before);
    assert_eq!(ScopeJournal::decode(&before, id)?.encode()?, before);
    let mut too_many = before;
    too_many.extend_from_slice(b"{}\n");
    assert_eq!(error(&too_many, id), Some(JournalError::LimitExceeded));
    assert_eq!(
        error(&vec![b'x'; MAX_JOURNAL_BYTES + 1], id),
        Some(JournalError::LimitExceeded)
    );
    let mut long_line = vec![b'x'; MAX_ENTRY_BYTES + 1];
    long_line.push(b'\n');
    assert_eq!(error(&long_line, id), Some(JournalError::LimitExceeded));
    Ok(())
}

#[test]
fn transition_matrix_does_not_restart_any_nonprepared_state() {
    use RecordedState as S;
    use ScopeEvent as E;
    let states = [
        S::Prepared,
        S::Running,
        S::Stopping,
        S::PendingReap,
        S::Unknown,
        S::ReclamationRecorded,
    ];
    let events = [
        E::Prepared,
        E::Started,
        E::StopRequested,
        E::ReapPending,
        E::ObservationLost,
        E::RecoveryClaimed,
        E::ReclamationObserved,
    ];
    for state in states {
        for event in events {
            let result = transition(state, event);
            if result == Ok(S::Running) {
                assert_eq!((state, event), (S::Prepared, E::Started));
            }
            if state == S::ReclamationRecorded || event == E::Prepared {
                assert_eq!(result, Err(JournalError::InvalidTransition));
            }
        }
    }
}
