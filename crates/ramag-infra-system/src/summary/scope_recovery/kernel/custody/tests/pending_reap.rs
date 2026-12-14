//! Real retained-custody observations and durable pending history.
use super::*;
use crate::summary::scope_recovery::{RecordedState, RecoveryRequirement};
use rustix::process::getpid;

fn spawn_member(fixture: &Fixture) -> TestResult<ChildOwner> {
    // Fixed direct child in this new test-owned group; no PID is recovered
    // from the journal or signalled on behalf of the recovery fence.
    const WORKER: &str = r#"
import os, sys, time
fd = os.open(sys.argv[1], os.O_WRONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
os.write(fd, b'0\n'); os.close(fd)
os.write(1, b'R')
time.sleep(10)
"#;
    let mut owned = ChildOwner(Some(
        Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c", WORKER])
            .arg(fixture.group.join("cgroup.procs"))
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?,
    ));
    let child = owned.0.as_mut().ok_or("missing member")?;
    let mut stdout = child.stdout.take().ok_or("missing readiness pipe")?;
    let mut pollfd = [PollFd::new(&stdout, PollFlags::IN | PollFlags::HUP)];
    let timeout = Timespec {
        tv_sec: 3,
        tv_nsec: 0,
    };
    assert_ne!(ok(poll(&mut pollfd, Some(&timeout)))?, 0);
    let mut ready = [0; 1];
    stdout.read_exact(&mut ready)?;
    assert_eq!(ready, *b"R");
    assert!(child.try_wait()?.is_none());
    Ok(owned)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup and pidfd support"]
fn actual_pending_reap_history_requires_live_custody_and_population() -> TestResult {
    for phase in ["confirmed", "before", "after"] {
        let fixture = Fixture::new()?;
        let group = fixture.group_fd()?;
        let identity = ok(super::super::super::identify_new_scope(
            &group,
            [9; 16],
            nz(1),
        ))?;
        let observer = ok(ObservedScope::bind(
            ok(fcntl_dupfd_cloexec(&group, 3))?,
            identity,
        ))?;
        let scope = ok(ObservedScope::bind(
            ok(fcntl_dupfd_cloexec(&group, 3))?,
            identity,
        ))?;
        let (socket, peer) = UnixStream::pair()?;
        let mut peer = Some(peer);
        let original = ok(pidfd_open(getpid(), PidfdFlags::empty()))?;
        let fence = ok(CustodyFence::bind(
            Some(scope),
            Some(original),
            Some(socket),
        ))?;
        let journal = ok(JournalStore::initialize(
            &fixture.journal(),
            identity,
            nz(1),
        ))?;
        let anchor = ok(CheckpointStore::initialize(
            &fixture.anchor(),
            &fixture.journal(),
            &KEY,
            identity,
            journal.checkpoint_bytes(),
        ))?;
        let mut pair = ok(CoordinatedJournal::attach(journal, anchor))?;
        ok(pair.commit_confirmed(identity, nz(1), nz(1), ScopeEvent::Started))?;
        let floor = ok(verify(&KEY, identity, pair.last_confirmed().envelope()))?;
        let mut guarded = ok(GuardedRecovery::attach(pair, fence))?;
        assert_eq!(
            guarded.record_reap_pending(),
            Err(RecoveryFenceError::ClaimRequired)
        );
        assert_eq!(guarded.pair.last_confirmed().envelope(), floor.envelope());
        assert_eq!(ok(guarded.claim(identity, nz(1), nz(2)))?, nz(2));
        let claimed = ok(verify(
            &KEY,
            identity,
            guarded.pair.last_confirmed().envelope(),
        ))?;
        assert_eq!(ok(guarded.observe())?.occupancy, Occupancy::EmptyObserved);
        assert_eq!(
            guarded.record_reap_pending(),
            Err(RecoveryFenceError::ScopeNotPopulated)
        );
        assert_eq!(guarded.pair.last_confirmed().envelope(), claimed.envelope());

        let mut member = spawn_member(&fixture)?;
        assert_eq!(ok(guarded.observe())?.occupancy, Occupancy::Populated);
        match phase {
            "confirmed" => {
                assert_eq!(ok(guarded.record_reap_pending())?, nz(4));
                assert_eq!(
                    guarded.record_reap_pending(),
                    Err(RecoveryFenceError::ReapPendingAlreadyRecorded)
                );
            }
            "before" => {
                drop(peer.take());
                assert_eq!(
                    guarded.record_reap_pending(),
                    Err(RecoveryFenceError::Custody(
                        CustodyError::LifelineUnavailable
                    ))
                );
                assert_eq!(
                    guarded.record_reap_pending(),
                    Err(RecoveryFenceError::Unavailable)
                );
            }
            "after" => {
                assert_eq!(
                    guarded.record_reap_pending_with(|| drop(peer.take())),
                    Err(RecoveryFenceError::Custody(
                        CustodyError::LifelineUnavailable
                    ))
                );
                assert_eq!(
                    guarded.record_reap_pending(),
                    Err(RecoveryFenceError::Unavailable)
                );
            }
            _ => unreachable!(),
        }
        // No implicit signal or reaping authority was created by the record.
        let child = member.0.as_mut().ok_or("missing member")?;
        assert!(child.try_wait()?.is_none());
        assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
        child.kill()?;
        assert_eq!(wait_child(child)?.signal(), Some(libc::SIGKILL));
        member.0 = None;
        assert_eq!(ok(observer.observe())?.occupancy, Occupancy::EmptyObserved);
        if phase == "confirmed" {
            assert_eq!(ok(guarded.observe())?.occupancy, Occupancy::EmptyObserved);
            assert_eq!(
                guarded.record_reap_pending(),
                Err(RecoveryFenceError::ReapPendingAlreadyRecorded)
            );
        } else {
            assert_eq!(guarded.observe(), Err(RecoveryFenceError::Unavailable));
        }
        drop(guarded);
        // Independent expected history: exact one claim, and at most one
        // pending event. Neither path can manufacture reclamation evidence.
        let mut expected = ok(ScopeJournal::decode(floor.history(), identity))?;
        ok(expected.append(identity, nz(1), nz(2), ScopeEvent::RecoveryClaimed))?;
        if phase != "before" {
            ok(expected.append(identity, nz(2), nz(3), ScopeEvent::ReapPending))?;
        }
        let expected = ok(seal_confirmed(&KEY, identity, &ok(expected.encode())?))?;
        let anchor = ok(CheckpointStore::reopen(
            &fixture.anchor(),
            &fixture.journal(),
            &KEY,
            identity,
            floor.envelope(),
        ))?;
        assert_eq!(anchor.confirmed().envelope(), expected.envelope());
        let journal = ok(JournalStore::reopen_authenticated(
            &fixture.journal(),
            identity,
            anchor.confirmed(),
        ))?;
        assert_eq!(
            journal.journal().recorded_state(),
            if phase == "before" {
                RecordedState::Unknown
            } else {
                RecordedState::PendingReap
            }
        );
        assert_eq!(
            journal.journal().recovery_requirement(),
            RecoveryRequirement::ReconcileOutstanding
        );
        drop(ok(CoordinatedJournal::attach(journal, anchor))?);
        stdfs::remove_dir(&fixture.group)?;
    }
    Ok(())
}
