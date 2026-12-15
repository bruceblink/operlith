//! Explicit local recovery experiment with a surviving independent
//! custodian. Only the custodian owns a fixed direct worker and consumes
//! wait. A replacement Guardian receives the original live descriptors
//! across a private socketpair and must claim a new recorded epoch.
//! This is not production custody or recovery from loss of every owner.
use super::*;
use crate::summary::scope_recovery::{
    JournalError, RecordedState, RecoveryRequirement, ScopeEvent, ScopeJournal,
    store::{
        JournalStore, StoreError,
        checkpoint::{
            CheckpointStore, VerifiedCheckpoint,
            coordination::{CoordinatedJournal, CoordinationError},
            recovery::{CheckpointRepair, RepairError, RepairOutcome},
            seal_confirmed, verify,
        },
    },
};
use rustix::{
    io::{Errno, fcntl_dupfd_cloexec},
    net::{AddressFamily, SocketFlags, SocketType, socketpair},
    process::{Pid, PidfdFlags, WaitId, WaitIdOptions, pidfd_open, waitid},
};
use std::{
    io::{Read, Write},
    os::fd::AsFd,
    os::unix::process::ExitStatusExt,
    process::ExitStatus,
};

mod channel;
const KEY: [u8; 32] = [0x71; 32]; // Synthetic fixture key only.
const HANDOFF: &[u8] = b"guardian-fixture-v1";
const CLAIMED: &[u8] = b"new-epoch-confirmed";
const GAP_DURABLE: &[u8] = b"journal-only-durable";
const PENDING_CONFIRMED: &[u8] = b"pending-reap-confirmed";
const REAPED: &[u8] = b"custodian-consumed-wait";
const FINISHED: &[u8] = b"fixture-reclamation-recorded";

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap_or(NonZeroU64::MIN)
}

struct PrivateStores(PathBuf);
impl PrivateStores {
    fn new() -> TestResult<Self> {
        let path = std::env::temp_dir().join(format!(
            "ramag-guardian-restart-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        stdfs::DirBuilder::new().mode(0o700).create(&path)?;
        let result = Self(path);
        for name in ["journal", "anchor"] {
            stdfs::DirBuilder::new()
                .mode(0o700)
                .create(result.0.join(name))?;
        }
        Ok(result)
    }
    fn journal(&self) -> PathBuf {
        self.0.join("journal")
    }
    fn anchor(&self) -> PathBuf {
        self.0.join("anchor")
    }
}
impl Drop for PrivateStores {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir_all(&self.0);
    }
}

struct Guardian {
    child: Child,
    socket: OwnedFd,
    reaped: bool,
}

impl Guardian {
    fn spawn(
        stores: &PrivateStores,
        phase: &str,
        scope: &OwnedFd,
        worker: &OwnedFd,
    ) -> TestResult<Self> {
        let (parent, child_socket) = ok(socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC,
            None,
        ))?;
        let child = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "summary::scope_recovery::kernel::tests::guardian_restart::guardian_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env_clear()
            .env("RAMAG_GUARDIAN_TEST_ROOT", &stores.0)
            .env("RAMAG_GUARDIAN_TEST_PHASE", phase)
            .stdin(Stdio::from(child_socket))
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()?;
        let guardian = Self {
            child,
            socket: parent,
            reaped: false,
        };
        channel::send(&guardian.socket, HANDOFF, &[scope.as_fd(), worker.as_fd()])?;
        Ok(guardian)
    }

    fn wait(&mut self) -> TestResult<ExitStatus> {
        let status = wait_child(&mut self.child)?;
        self.reaped = true;
        Ok(status)
    }
}
impl Drop for Guardian {
    fn drop(&mut self) {
        if !self.reaped {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
fn wait_child(child: &mut Child) -> TestResult<ExitStatus> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err("fixture child wait deadline".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn assert_not_wait_owner(pidfd: &OwnedFd) {
    assert!(matches!(
        waitid(
            WaitId::PidFd(pidfd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Err(Errno::CHILD)
    ));
}
fn open_pair(
    root: &Path,
    identity: ScopeIdentity,
    floor: &[u8],
) -> TestResult<CoordinatedJournal<'static>> {
    let anchor = ok(CheckpointStore::reopen(
        &root.join("anchor"),
        &root.join("journal"),
        &KEY,
        identity,
        floor,
    ))?;
    let journal = ok(JournalStore::reopen_authenticated(
        &root.join("journal"),
        identity,
        anchor.confirmed(),
    ))?;
    ok(CoordinatedJournal::attach(journal, anchor))
}
fn confirm(pair: &mut CoordinatedJournal<'_>, event: ScopeEvent) -> TestResult {
    let current = pair.last_confirmed();
    ok(pair.commit_confirmed(
        current.identity(),
        current.owner_epoch(),
        current.revision(),
        event,
    ))
}
fn expected_event(model: &mut ScopeJournal, event: ScopeEvent) -> TestResult<VerifiedCheckpoint> {
    // Build an independent expected history from Prepared. Never sign
    // recovered disk bytes or bypass the replay-required claim gate.
    let identity = model.identity();
    ok(model.append(identity, model.owner_epoch(), model.revision(), event))?;
    ok(seal_confirmed(&KEY, identity, &ok(model.encode())?))
}
fn exact_checkpoint(
    stores: &PrivateStores,
    identity: ScopeIdentity,
    expected: &VerifiedCheckpoint,
) -> TestResult {
    let pair = open_pair(&stores.0, identity, expected.envelope())?;
    assert_eq!(pair.last_confirmed().envelope(), expected.envelope());
    Ok(())
}

/// The parent explicitly runs this ignored fixture on a non-root delegated
/// cgroup host. The worker is a fixed, single process, not arbitrary code
/// or a general subtree. The parent retains its Child, pidfd and group fd.
#[test]
#[ignore = "requires explicit non-root delegated cgroup and pidfd/SCM_RIGHTS support"]
fn actual_guardian_restart_with_retained_custodian_and_new_epoch() -> TestResult {
    run_restart(RestartPoint::Claim)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup and pidfd/SCM_RIGHTS support"]
fn actual_guardian_restart_after_journal_only_commit_requires_repair() -> TestResult {
    run_restart(RestartPoint::ClaimGap)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup and pidfd/SCM_RIGHTS support"]
fn actual_guardian_restart_after_pending_reap_requires_fresh_claim() -> TestResult {
    run_restart(RestartPoint::Pending)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup and pidfd/SCM_RIGHTS support"]
fn actual_guardian_restart_after_pending_reap_journal_gap_requires_repair() -> TestResult {
    run_restart(RestartPoint::PendingGap)
}

#[derive(Clone, Copy)]
enum RestartPoint {
    Claim,
    ClaimGap,
    Pending,
    PendingGap,
}

impl RestartPoint {
    fn first_phase(self) -> &'static str {
        match self {
            Self::Claim => "first",
            Self::ClaimGap => "first_gap",
            Self::Pending => "first_pending",
            Self::PendingGap => "first_pending_gap",
        }
    }
    fn has_pending(self) -> bool {
        matches!(self, Self::Pending | Self::PendingGap)
    }
    fn has_gap(self) -> bool {
        matches!(self, Self::ClaimGap | Self::PendingGap)
    }
    fn first_marker(self) -> &'static [u8] {
        if self.has_gap() {
            GAP_DURABLE
        } else if self.has_pending() {
            PENDING_CONFIRMED
        } else {
            CLAIMED
        }
    }
}

fn run_restart(point: RestartPoint) -> TestResult {
    let mut fixture = Fixture::new()?;
    let stores = PrivateStores::new()?;
    let group = open_dir(&fixture.path)?;
    let identity = ok(identify_new_scope(&group, [9; 16], nz(1)))?;
    let scope = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    fixture.child = Some(Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c",
            "import sys,select; f=open(sys.argv[1],'w'); f.write('0\\n'); f.close(); sys.stdout.write('ready\\n'); sys.stdout.flush(); sys.exit(0 if select.select([sys.stdin],[],[],20)[0] and sys.stdin.buffer.read(1)==b'X' else 88)"])
        .arg(fixture.path.join("cgroup.procs")).env_clear()
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?);
    let worker = fixture.child.as_mut().ok_or("fixture worker missing")?;
    let pid = Pid::from_raw(i32::try_from(worker.id())?).ok_or("invalid fixture child")?;
    let pidfd = ok(pidfd_open(pid, PidfdFlags::empty()))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while ok(scope.observe())?.occupancy != Occupancy::Populated {
        if Instant::now() >= deadline {
            return Err("fixture never populated".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!channel::ready(&pidfd, 0)?);
    assert!(matches!(
        waitid(
            WaitId::PidFd(pidfd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Ok(None)
    ));
    let journal = ok(JournalStore::initialize(&stores.journal(), identity, nz(1)))?;
    let anchor = ok(CheckpointStore::initialize(
        &stores.anchor(),
        &stores.journal(),
        &KEY,
        identity,
        journal.checkpoint_bytes(),
    ))?;
    let mut pair = ok(CoordinatedJournal::attach(journal, anchor))?;
    confirm(&mut pair, ScopeEvent::Started)?;
    let floor = ok(verify(&KEY, identity, pair.last_confirmed().envelope()))?;
    drop(pair);
    stdfs::write(
        stores.0.join("expected-identity"),
        serde_json::to_vec(&identity)?,
    )?;
    stdfs::write(stores.0.join("trusted-floor"), floor.envelope())?;

    let mut expected = ok(ScopeJournal::prepare(identity, nz(1)))?;
    let expected_floor = expected_event(&mut expected, ScopeEvent::Started)?;
    assert_eq!(expected_floor.envelope(), floor.envelope());
    let claim = expected_event(&mut expected, ScopeEvent::RecoveryClaimed)?;
    let pending = if point.has_pending() {
        Some(expected_event(&mut expected, ScopeEvent::ReapPending)?)
    } else {
        None
    };
    let confirmed_before_gap = if point.has_pending() { &claim } else { &floor };
    let first_expected = pending.as_ref().unwrap_or(&claim);
    let mut first = Guardian::spawn(&stores, point.first_phase(), &group, &pidfd)?;
    channel::receive(&first.socket, point.first_marker(), 0)?;
    // Kill only the freshly created fixture Guardian, not a recorded PID.
    first.child.kill()?;
    assert_eq!(first.wait()?.signal(), Some(libc::SIGKILL));
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(&pidfd, 0)?);
    if point.has_gap() {
        // The first Guardian durably appended the expected event without
        // advancing its checkpoint. A fresh writer cannot attach to the gap.
        let anchor = ok(CheckpointStore::reopen(
            &stores.anchor(),
            &stores.journal(),
            &KEY,
            identity,
            floor.envelope(),
        ))?;
        assert_eq!(
            anchor.confirmed().envelope(),
            confirmed_before_gap.envelope()
        );
        let journal = ok(JournalStore::reopen_authenticated(
            &stores.journal(),
            identity,
            anchor.confirmed(),
        ))?;
        assert_eq!(journal.checkpoint_bytes(), first_expected.history());
        assert_eq!(
            CoordinatedJournal::attach(journal, anchor).err(),
            Some(CoordinationError::HistoriesDiffer),
        );
        // Do not sign local bytes. The custodian computed and authorized
        // the exact next event independently before the child ran, and
        // observed the journal-only synchronization handshake and death.
        // An old approved target cannot bless the new on-disk history.
        assert_eq!(
            CheckpointRepair::open(
                &stores.journal(),
                &stores.anchor(),
                &KEY,
                identity,
                confirmed_before_gap.envelope(),
                confirmed_before_gap.envelope(),
            )
            .err(),
            Some(RepairError::JournalDoesNotMatchTarget),
        );
        let repair = ok(CheckpointRepair::open(
            &stores.journal(),
            &stores.anchor(),
            &KEY,
            identity,
            confirmed_before_gap.envelope(),
            first_expected.envelope(),
        ))?;
        assert_eq!(
            ok(repair.complete())?,
            RepairOutcome::InstalledConfirmedCheckpoint
        );
        assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
        assert!(!channel::ready(&pidfd, 0)?);
    }
    exact_checkpoint(&stores, identity, first_expected)?;
    let first_model = ok(ScopeJournal::decode(first_expected.history(), identity))?;
    assert_eq!(
        first_model.recorded_state(),
        if point.has_pending() {
            RecordedState::PendingReap
        } else {
            RecordedState::Unknown
        }
    );
    assert_eq!(
        first_model.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    // The surviving custodian advances its independent expected floor.
    stdfs::write(stores.0.join("trusted-floor"), first_expected.envelope())?;

    {
        // A durable pending history (even repaired and authenticated) is
        // not authority to complete the previous owner's reclamation.
        let mut reopened = open_pair(&stores.0, identity, first_expected.envelope())?;
        assert_eq!(
            reopened.commit_confirmed(
                identity,
                first_expected.owner_epoch(),
                first_expected.revision(),
                ScopeEvent::ReclamationObserved,
            ),
            Err(CoordinationError::Journal(StoreError::Journal(
                JournalError::RecoveryClaimRequired
            )))
        );
        assert_eq!(
            reopened.last_confirmed().envelope(),
            first_expected.envelope()
        );
    }
    let epoch3 = expected_event(&mut expected, ScopeEvent::RecoveryClaimed)?;
    let replacement_phase = if point.has_pending() {
        "replacement_pending"
    } else {
        "replacement"
    };
    let mut second = Guardian::spawn(&stores, replacement_phase, &group, &pidfd)?;
    channel::receive(&second.socket, CLAIMED, 0)?;
    // Replacement sees the same live scope, but does not inherit wait.
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(&pidfd, 0)?);
    // Custodian alone consumes the actual direct-child exit and both EOFs.
    worker
        .stdin
        .take()
        .ok_or("fixture input missing")?
        .write_all(b"X")?;
    assert!(wait_child(worker)?.success());
    assert!(channel::ready(&pidfd, 0)?);
    assert_not_wait_owner(&pidfd);
    let mut stdout = Vec::new();
    worker
        .stdout
        .take()
        .ok_or("fixture stdout missing")?
        .take(16)
        .read_to_end(&mut stdout)?;
    let mut stderr = Vec::new();
    worker
        .stderr
        .take()
        .ok_or("fixture stderr missing")?
        .take(16)
        .read_to_end(&mut stderr)?;
    assert_eq!(stdout, b"ready\n");
    assert!(stderr.is_empty());
    fixture.child = None;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    channel::send(&second.socket, REAPED, &[])?;
    channel::receive(&second.socket, FINISHED, 0)?;
    assert!(second.wait()?.success());
    // Build the terminal expectation independently of any recovered bytes.
    let terminal = expected_event(&mut expected, ScopeEvent::ReclamationObserved)?;
    assert!(terminal.history().starts_with(epoch3.history()));
    exact_checkpoint(&stores, identity, &terminal)?;
    assert_eq!(
        ok(ScopeJournal::decode(terminal.history(), identity))?.recorded_state(),
        RecordedState::ReclamationRecorded
    );
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&fixture.path)?;
    assert!(scope.observe().is_err());
    Ok(())
}

#[test]
#[ignore = "fixed child fixture; invoked explicitly by the parent custodian"]
fn guardian_child() -> TestResult {
    let root = PathBuf::from(std::env::var_os("RAMAG_GUARDIAN_TEST_ROOT").ok_or("root required")?);
    let phase = std::env::var("RAMAG_GUARDIAN_TEST_PHASE")?;
    let (old_epoch, old_revision) = match phase.as_str() {
        "first" | "first_gap" | "first_pending" | "first_pending_gap" => (nz(1), nz(2)),
        "replacement" => (nz(2), nz(3)),
        "replacement_pending" => (nz(2), nz(4)),
        _ => return Err("unknown fixture phase".into()),
    };
    let identity: ScopeIdentity =
        serde_json::from_slice(&stdfs::read(root.join("expected-identity"))?)?;
    let floor = stdfs::read(root.join("trusted-floor"))?;
    let socket = std::io::stdin();
    let mut fds = channel::receive(&socket, HANDOFF, 2)?;
    let pidfd = fds.pop().ok_or("missing worker pidfd")?;
    let group = fds.pop().ok_or("missing scope fd")?;
    let scope = ok(ObservedScope::bind(group, identity))?;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(&pidfd, 0)?);
    assert_not_wait_owner(&pidfd);
    if matches!(phase.as_str(), "first_gap" | "first_pending_gap") {
        // Test-only deliberate fault between the two durable stores.
        // Hold both locks; do not use the ordinary coordinated writer
        // because it intentionally provides no journal-only success.
        let mut anchor = ok(CheckpointStore::reopen(
            &root.join("anchor"),
            &root.join("journal"),
            &KEY,
            identity,
            &floor,
        ))?;
        assert_eq!(anchor.confirmed().envelope(), floor);
        let mut journal = ok(JournalStore::reopen_authenticated(
            &root.join("journal"),
            identity,
            anchor.confirmed(),
        ))?;
        assert_eq!(journal.journal().owner_epoch(), old_epoch);
        assert_eq!(journal.journal().revision(), old_revision);
        ok(journal.append(
            identity,
            old_epoch,
            old_revision,
            ScopeEvent::RecoveryClaimed,
        ))?;
        if phase == "first_pending_gap" {
            // Finish the claim first. Interrupt only the following pending
            // observation, while this same journal writer retains its epoch.
            ok(anchor.advance_confirmed(journal.checkpoint_bytes()))?;
            assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
            assert!(!channel::ready(&pidfd, 0)?);
            ok(journal.append(identity, nz(2), nz(3), ScopeEvent::ReapPending))?;
        }
        // A journal-only acknowledgement is a fault-injection marker,
        // not an authorization or a completed coordinated commit.
        channel::send(&socket, GAP_DURABLE, &[])?;
        channel::receive(&socket, b"never-sent", 0)?;
        return Err("gap Guardian unexpectedly survived".into());
    }
    let mut pair = open_pair(&root, identity, &floor)?;
    assert_eq!(pair.last_confirmed().owner_epoch(), old_epoch);
    assert_eq!(pair.last_confirmed().revision(), old_revision);
    confirm(&mut pair, ScopeEvent::RecoveryClaimed)?;
    assert_eq!(
        pair.last_confirmed().owner_epoch().get(),
        old_epoch.get() + 1
    );
    assert_eq!(
        pair.commit_confirmed(
            identity,
            old_epoch,
            old_revision,
            ScopeEvent::ReclamationObserved
        ),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::StaleOwner
        )))
    );
    if phase == "first_pending" {
        assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
        assert!(!channel::ready(&pidfd, 0)?);
        confirm(&mut pair, ScopeEvent::ReapPending)?;
        assert_eq!(pair.last_confirmed().revision(), nz(4));
        channel::send(&socket, PENDING_CONFIRMED, &[])?;
    } else {
        assert_eq!(ok(scope.observe())?.occupancy, Occupancy::Populated);
        assert!(!channel::ready(&pidfd, 0)?);
        channel::send(&socket, CLAIMED, &[])?;
    }
    if matches!(phase.as_str(), "first" | "first_pending") {
        // Parent must actually kill this process, not simulate a return.
        channel::receive(&socket, b"never-sent", 0)?;
        return Err("first Guardian unexpectedly survived".into());
    }
    channel::receive(&socket, REAPED, 0)?;
    assert!(channel::ready(&pidfd, 0)?);
    assert_not_wait_owner(&pidfd);
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    // This is a fixture-only report from the trusted custodian, which
    // separately verified wait and EOF. No generic reclamation authority.
    confirm(&mut pair, ScopeEvent::ReclamationObserved)?;
    channel::send(&socket, FINISHED, &[])?;
    Ok(())
}
