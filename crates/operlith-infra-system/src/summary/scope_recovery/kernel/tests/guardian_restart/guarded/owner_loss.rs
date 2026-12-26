//! Separate fixture processes lose both the first Guardian and the
//! independent custodian. The subreaper never receives the worker pidfd
//! or either lifeline endpoint. Its adopted wait is test cleanup only.
use super::*;
use crate::summary::scope_recovery::store::checkpoint::coordination::{
    EarlyAnchorPhase, PendingJournalPhase,
};
use rustix::process::{Pid, set_child_subreaper};
use std::mem::ManuallyDrop;

mod anchor_early;
mod archive_evidence;
mod concurrent;
mod journal_pending;
mod pending_evidence;
mod rename;
mod repair_interruption;
mod reverse;

const RUNNER: &str =
    "summary::scope_recovery::kernel::tests::guardian_restart::guarded::owner_loss::loss_runner";
const CUSTODIAN_TEST: &str = "summary::scope_recovery::kernel::tests::guardian_restart::guarded::owner_loss::custodian_child";
const REPLACEMENT: &str = "summary::scope_recovery::kernel::tests::guardian_restart::guarded::owner_loss::replacement_child";
const KILLED: &[u8] = b"guardian-killed-and-waited";
const SCOPE_ONLY: &[u8] = b"observation-scope-only";
const RELEASE: &str = "release-fixed-worker";

#[derive(Clone, Copy)]
enum Boundary {
    Durable,
    JournalGap,
    AnchorPending,
    EarlyAnchor(EarlyAnchorPhase),
    JournalPending(PendingJournalPhase),
    JournalRenamed,
    AnchorRenamed,
}

#[derive(Clone, Copy)]
struct Cut {
    pending: bool,
    boundary: Boundary,
}
impl Cut {
    fn phase(self) -> &'static str {
        match (self.pending, self.boundary) {
            (false, Boundary::Durable) => "guarded_fault_claim",
            (true, Boundary::Durable) => "guarded_fault_pending",
            (false, Boundary::JournalGap) => "guarded_fault_claim_gap",
            (true, Boundary::JournalGap) => "guarded_fault_pending_gap",
            (false, Boundary::AnchorPending) => "guarded_fault_claim_anchor_pending",
            (true, Boundary::AnchorPending) => "guarded_fault_pending_anchor_pending",
            (false, Boundary::EarlyAnchor(EarlyAnchorPhase::Created)) => {
                "guarded_fault_claim_anchor_created"
            }
            (true, Boundary::EarlyAnchor(EarlyAnchorPhase::Created)) => {
                "guarded_fault_pending_anchor_created"
            }
            (false, Boundary::EarlyAnchor(EarlyAnchorPhase::Written)) => {
                "guarded_fault_claim_anchor_written"
            }
            (true, Boundary::EarlyAnchor(EarlyAnchorPhase::Written)) => {
                "guarded_fault_pending_anchor_written"
            }
            (false, Boundary::JournalRenamed) => "guarded_fault_claim_journal_renamed",
            (true, Boundary::JournalRenamed) => "guarded_fault_pending_journal_renamed",
            (false, Boundary::AnchorRenamed) => "guarded_fault_claim_anchor_renamed",
            (true, Boundary::AnchorRenamed) => "guarded_fault_pending_anchor_renamed",
            (false, Boundary::JournalPending(PendingJournalPhase::Created)) => {
                "guarded_fault_claim_journal_created"
            }
            (true, Boundary::JournalPending(PendingJournalPhase::Created)) => {
                "guarded_fault_pending_journal_created"
            }
            (false, Boundary::JournalPending(PendingJournalPhase::Written)) => {
                "guarded_fault_claim_journal_written"
            }
            (true, Boundary::JournalPending(PendingJournalPhase::Written)) => {
                "guarded_fault_pending_journal_written"
            }
            (false, Boundary::JournalPending(PendingJournalPhase::FileSynced)) => {
                "guarded_fault_claim_journal_file_synced"
            }
            (true, Boundary::JournalPending(PendingJournalPhase::FileSynced)) => {
                "guarded_fault_pending_journal_file_synced"
            }
        }
    }
    fn marker(self) -> &'static [u8] {
        match self.boundary {
            Boundary::Durable => fault::DURABLE,
            Boundary::JournalGap => GAP_DURABLE,
            Boundary::AnchorPending => fault::ANCHOR_PENDING_DURABLE,
            Boundary::EarlyAnchor(stage) => fault::early_anchor_marker(stage),
            Boundary::JournalPending(stage) => fault::journal_pending_marker(stage),
            Boundary::JournalRenamed => fault::JOURNAL_RENAMED,
            Boundary::AnchorRenamed => fault::ANCHOR_RENAMED,
        }
    }
    fn parse(phase: &str) -> TestResult<Self> {
        let (pending, boundary) = match phase {
            "guarded_fault_claim" => (false, Boundary::Durable),
            "guarded_fault_pending" => (true, Boundary::Durable),
            "guarded_fault_claim_gap" => (false, Boundary::JournalGap),
            "guarded_fault_pending_gap" => (true, Boundary::JournalGap),
            "guarded_fault_claim_anchor_pending" => (false, Boundary::AnchorPending),
            "guarded_fault_pending_anchor_pending" => (true, Boundary::AnchorPending),
            "guarded_fault_claim_anchor_created" => {
                (false, Boundary::EarlyAnchor(EarlyAnchorPhase::Created))
            }
            "guarded_fault_pending_anchor_created" => {
                (true, Boundary::EarlyAnchor(EarlyAnchorPhase::Created))
            }
            "guarded_fault_claim_anchor_written" => {
                (false, Boundary::EarlyAnchor(EarlyAnchorPhase::Written))
            }
            "guarded_fault_pending_anchor_written" => {
                (true, Boundary::EarlyAnchor(EarlyAnchorPhase::Written))
            }
            "guarded_fault_claim_journal_renamed" => (false, Boundary::JournalRenamed),
            "guarded_fault_pending_journal_renamed" => (true, Boundary::JournalRenamed),
            "guarded_fault_claim_anchor_renamed" => (false, Boundary::AnchorRenamed),
            "guarded_fault_pending_anchor_renamed" => (true, Boundary::AnchorRenamed),
            "guarded_fault_claim_journal_created" => (
                false,
                Boundary::JournalPending(PendingJournalPhase::Created),
            ),
            "guarded_fault_pending_journal_created" => {
                (true, Boundary::JournalPending(PendingJournalPhase::Created))
            }
            "guarded_fault_claim_journal_written" => (
                false,
                Boundary::JournalPending(PendingJournalPhase::Written),
            ),
            "guarded_fault_pending_journal_written" => {
                (true, Boundary::JournalPending(PendingJournalPhase::Written))
            }
            "guarded_fault_claim_journal_file_synced" => (
                false,
                Boundary::JournalPending(PendingJournalPhase::FileSynced),
            ),
            "guarded_fault_pending_journal_file_synced" => (
                true,
                Boundary::JournalPending(PendingJournalPhase::FileSynced),
            ),
            _ => return Err("unknown owner-loss fixture phase".into()),
        };
        Ok(Self { pending, boundary })
    }
}
struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        // Only a freshly spawned direct child; never a recorded PID.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn helper(test: &str) -> TestResult<Command> {
    let mut child = Command::new(std::env::current_exe()?);
    child
        .args([
            "--exact",
            test,
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env_clear()
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    Ok(child)
}
fn spawn_helper(
    test: &str,
    stores: &PrivateStores,
    phase: &str,
    group: &Path,
) -> TestResult<(ChildGuard, OwnedFd)> {
    let (parent, child_socket) = ok(socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    ))?;
    let child = helper(test)?
        .env("OPERLITH_OWNER_LOSS_ROOT", &stores.0)
        .env("OPERLITH_OWNER_LOSS_PHASE", phase)
        .env("OPERLITH_OWNER_LOSS_GROUP", group)
        .stdin(Stdio::from(child_socket))
        .spawn()?;
    Ok((ChildGuard(child), parent))
}
fn reap_adopted(require_success: bool) -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut count = 0;
    loop {
        match waitid(WaitId::All, WaitIdOptions::EXITED | WaitIdOptions::NOHANG) {
            Ok(Some(status)) => {
                if require_success {
                    assert_eq!(status.exit_status(), Some(0));
                }
                count += 1;
            }
            Err(Errno::CHILD) => {
                if require_success {
                    assert_eq!(count, 1);
                }
                return Ok(());
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            result => return Err(format!("adopted fixture cleanup: {result:?}").into()),
        }
    }
}
struct AdoptedCleanup(PathBuf);
impl Drop for AdoptedCleanup {
    fn drop(&mut self) {
        let _ = stdfs::write(&self.0, b"release");
        let _ = reap_adopted(false);
    }
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_guardian_custodian_loss_at_durable_claim_and_pending() -> TestResult {
    run_cases(false, Order::GuardianFirst)
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_guardian_custodian_loss_at_claim_and_pending_journal_gap() -> TestResult {
    run_cases(true, Order::GuardianFirst)
}

#[derive(Clone, Copy)]
enum Order {
    GuardianFirst,
    CustodianFirstCrash,
    CustodianFirstObserve,
    ConcurrentCrash,
}
impl Order {
    fn name(self) -> &'static str {
        match self {
            Self::GuardianFirst => "guardian-first",
            Self::CustodianFirstCrash => "custodian-first-crash",
            Self::CustodianFirstObserve => "custodian-first-observe",
            Self::ConcurrentCrash => "concurrent-crash",
        }
    }
    fn parse(name: &str) -> TestResult<Self> {
        match name {
            "guardian-first" => Ok(Self::GuardianFirst),
            "custodian-first-crash" => Ok(Self::CustodianFirstCrash),
            "custodian-first-observe" => Ok(Self::CustodianFirstObserve),
            "concurrent-crash" => Ok(Self::ConcurrentCrash),
            _ => Err("unknown owner-loss order".into()),
        }
    }
}

fn run_cases(gap: bool, order: Order) -> TestResult {
    run_boundary_cases(
        if gap {
            Boundary::JournalGap
        } else {
            Boundary::Durable
        },
        order,
    )
}

fn run_boundary_cases(boundary: Boundary, order: Order) -> TestResult {
    run_cases_with_repair(boundary, order, None)
}

fn run_cases_with_repair(
    boundary: Boundary,
    order: Order,
    repair_pause: Option<repair_interruption::RepairPause>,
) -> TestResult {
    for pending in [false, true] {
        let mut runner = ChildGuard(
            helper(RUNNER)?
                .env(
                    "OPERLITH_OWNER_LOSS_PHASE",
                    Cut { pending, boundary }.phase(),
                )
                .env("OPERLITH_OWNER_LOSS_ORDER", order.name())
                .env(
                    "OPERLITH_OWNER_LOSS_REPAIR",
                    repair_interruption::label(repair_pause),
                )
                .stdin(Stdio::null())
                .spawn()?,
        );
        // Includes independent repair, replacement and adopted cleanup.
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = runner.0.try_wait()? {
                assert!(
                    status.success(),
                    "owner-loss runner: {pending}/{}",
                    order.name()
                );
                break;
            }
            assert!(Instant::now() < deadline, "owner-loss runner deadline");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}

#[test]
#[ignore = "dedicated isolated subreaper runner only"]
fn loss_runner() -> TestResult {
    let cut = Cut::parse(&std::env::var("OPERLITH_OWNER_LOSS_PHASE")?)?;
    let order = Order::parse(&std::env::var("OPERLITH_OWNER_LOSS_ORDER")?)?;
    let repair_pause = repair_interruption::parse(&std::env::var("OPERLITH_OWNER_LOSS_REPAIR")?)?;
    ok(set_child_subreaper(Pid::from_raw(1)))?;
    let fixture = Fixture::new()?;
    let stores = PrivateStores::new()?;
    let _cleanup = AdoptedCleanup(stores.0.join(RELEASE));
    let group = open_dir(&fixture.path)?;
    let identity = ok(identify_new_scope(&group, [0x59; 16], nz(1)))?;
    let observer = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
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
    let mut model = ok(ScopeJournal::prepare(identity, nz(1)))?;
    assert_eq!(
        expected_event(&mut model, ScopeEvent::Started)?.envelope(),
        floor.envelope()
    );
    let claim = expected_event(&mut model, ScopeEvent::RecoveryClaimed)?;
    let pending = if cut.pending {
        Some(expected_event(&mut model, ScopeEvent::ReapPending)?)
    } else {
        None
    };
    let durable = pending.as_ref().unwrap_or(&claim);
    let before = if cut.pending { &claim } else { &floor };
    if repair_pause.is_some() {
        assert!(matches!(order, Order::ConcurrentCrash));
        assert!(matches!(
            cut.boundary,
            Boundary::JournalGap | Boundary::AnchorPending
        ));
        repair_interruption::write_approval(&stores, before, durable)?;
    }

    match order {
        Order::GuardianFirst => guardian_first_loss(&stores, cut, &fixture.path, &observer)?,
        Order::CustodianFirstCrash | Order::CustodianFirstObserve | Order::ConcurrentCrash => {
            reverse::independent_owner_loss(&stores, cut, order, &fixture.path, &observer)?
        }
    }

    let pending_stage = match cut.boundary {
        Boundary::JournalGap | Boundary::AnchorPending if repair_pause.is_some() => {
            repair_interruption::run(
                &stores,
                &observer,
                before,
                durable,
                cut.boundary,
                repair_pause.ok_or("missing repair pause")?,
            )?
        }
        Boundary::Durable => None,
        Boundary::JournalGap => {
            repair_gap(&stores, identity, &floor, before, durable)?;
            None
        }
        Boundary::AnchorPending => {
            concurrent::repair_pending_anchor(&stores, identity, &floor, before, durable)?;
            None
        }
        Boundary::JournalRenamed => {
            rename::repair_renamed(&stores, identity, &floor, before, durable, false)?;
            None
        }
        Boundary::AnchorRenamed => {
            rename::repair_renamed(&stores, identity, &floor, before, durable, true)?;
            None
        }
        Boundary::EarlyAnchor(EarlyAnchorPhase::Written) => {
            anchor_early::repair_written(&stores, identity, &floor, before, durable)?;
            None
        }
        Boundary::EarlyAnchor(EarlyAnchorPhase::Created) => {
            Some(pending_evidence::RetainedPending::EmptyAnchor)
        }
        Boundary::JournalPending(stage) => Some(pending_evidence::RetainedPending::Journal(stage)),
    };
    let confirmed = if let Some(stage) = pending_stage {
        stage.assert_preserved(&stores.0, identity, before, durable)?;
        // Independently generated test expectation, not approval to discard
        // or install unknown pending bytes.
        stdfs::write(stores.0.join("expected-pending-target"), durable.envelope())?;
        archive_evidence::capture(&stores, &observer, stage, before, durable)?;
        before
    } else {
        exact_checkpoint(&stores, identity, durable)?;
        durable
    };
    stdfs::write(stores.0.join("trusted-floor"), confirmed.envelope())?;
    // Fresh process receives only an observation fd, never the dead
    // custodian's original pidfd, lifeline, worker pidfd or pipe ends.
    check_replacement(
        &stores,
        &fixture.path,
        &group,
        &pending_evidence::replacement_phase(pending_stage, "populated"),
    )?;
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    stdfs::write(stores.0.join(RELEASE), b"release")?;
    reap_adopted(true)?;
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::EmptyObserved);
    check_replacement(
        &stores,
        &fixture.path,
        &group,
        &pending_evidence::replacement_phase(pending_stage, "empty"),
    )?;
    if let Some(stage) = pending_stage {
        stage.assert_preserved(&stores.0, identity, before, durable)?;
    } else {
        exact_checkpoint(&stores, identity, durable)?;
    }
    stdfs::remove_dir(&fixture.path)?;
    assert!(observer.observe().is_err());
    Ok(())
}
fn guardian_first_loss(
    stores: &PrivateStores,
    cut: Cut,
    path: &Path,
    observer: &ObservedScope,
) -> TestResult {
    let (mut custodian, control) = spawn_helper(CUSTODIAN_TEST, stores, cut.phase(), path)?;
    // Child custodian observed the real durable marker, killed its
    // Guardian and consumed wait. No worker or lifeline fd is transferred.
    channel::receive(&control, KILLED, 0)?;
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    custodian.0.kill()?;
    assert_eq!(wait_child(&mut custodian.0)?.signal(), Some(libc::SIGKILL));
    drop(custodian);
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);

    Ok(())
}

fn check_replacement(
    stores: &PrivateStores,
    path: &Path,
    group: &OwnedFd,
    phase: &str,
) -> TestResult {
    let (mut replacement, socket) = spawn_helper(REPLACEMENT, stores, phase, path)?;
    channel::send(&socket, SCOPE_ONLY, &[group.as_fd()])?;
    channel::receive(&socket, BLOCKED, 0)?;
    assert!(wait_child(&mut replacement.0)?.success());
    Ok(())
}

#[test]
#[ignore = "private custodian helper only"]
fn custodian_child() -> TestResult {
    let root = PathBuf::from(std::env::var("OPERLITH_OWNER_LOSS_ROOT")?);
    let stores = ManuallyDrop::new(PrivateStores(root));
    let path = PathBuf::from(std::env::var("OPERLITH_OWNER_LOSS_GROUP")?);
    let phase = std::env::var("OPERLITH_OWNER_LOSS_PHASE")?;
    let forwarded = phase.strip_prefix("handoff_");
    let cut = Cut::parse(forwarded.unwrap_or(&phase))?;
    let identity: ScopeIdentity =
        serde_json::from_slice(&stdfs::read(stores.0.join("expected-identity"))?)?;
    let group = open_dir(&path)?;
    let scope = ok(ObservedScope::bind(
        ok(fcntl_dupfd_cloexec(&group, 3))?,
        identity,
    ))?;
    // Fixed bounded worker closes inherited control/stdio on exec.
    // Release file is only a private test-cleanup gate, not an authority.
    let worker = ChildGuard(Command::new("/usr/bin/python3")
        .args(["-I", "-S", "-c", "import sys,time,os; f=open(sys.argv[1],'w'); f.write('0\\n'); f.close(); end=time.monotonic()+12;\nwhile not os.path.exists(sys.argv[2]) and time.monotonic()<end: time.sleep(0.01)\nsys.exit(0 if os.path.exists(sys.argv[2]) else 89)"])
        .arg(path.join("cgroup.procs")).arg(stores.0.join(RELEASE))
        .env_clear().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?);
    let pid = Pid::from_raw(i32::try_from(worker.0.id())?).ok_or("invalid worker")?;
    let worker_fd = ok(pidfd_open(pid, PidfdFlags::empty()))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while ok(scope.observe())?.occupancy != Occupancy::Populated {
        assert!(Instant::now() < deadline, "worker never populated");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_live(&scope, &worker_fd)?;
    let custodian_fd = ok(pidfd_open(getpid(), PidfdFlags::empty()))?;
    let (reader, _peer) = UnixStream::pair()?;
    if forwarded.is_some() {
        return reverse::forward_original_handles(&group, &worker_fd, &custodian_fd, &reader);
    }
    let mut first = spawn_guarded(
        &stores,
        cut.phase(),
        &group,
        &worker_fd,
        &custodian_fd,
        &reader,
    )?;
    channel::receive(&first.socket, cut.marker(), 0)?;
    assert!(!channel::ready(&first.socket, 0)?);
    first.child.kill()?;
    assert_eq!(first.wait()?.signal(), Some(libc::SIGKILL));
    assert_live(&scope, &worker_fd)?;
    let socket = std::io::stdin();
    channel::send(&socket, KILLED, &[])?;
    channel::receive(&socket, b"never-sent", 0)?;
    Err("custodian unexpectedly survived".into())
}

#[test]
#[ignore = "private replacement helper only"]
fn replacement_child() -> TestResult {
    let root = PathBuf::from(std::env::var("OPERLITH_OWNER_LOSS_ROOT")?);
    let identity: ScopeIdentity =
        serde_json::from_slice(&stdfs::read(root.join("expected-identity"))?)?;
    let floor = stdfs::read(root.join("trusted-floor"))?;
    let socket = std::io::stdin();
    let mut fds = channel::receive(&socket, SCOPE_ONLY, 1)?;
    let scope = ok(ObservedScope::bind(
        fds.pop().ok_or("missing observer fd")?,
        identity,
    ))?;
    let phase = std::env::var("OPERLITH_OWNER_LOSS_PHASE")?;
    let (pending_stage, phase) = pending_evidence::parse_replacement_phase(&phase)?;
    let occupancy = match phase {
        "populated" => Occupancy::Populated,
        "empty" => Occupancy::EmptyObserved,
        _ => return Err("unknown replacement phase".into()),
    };
    assert_eq!(ok(scope.observe())?.occupancy, occupancy);
    let expected = ok(verify(&KEY, identity, &floor))?;
    archive_evidence::verify_replacement(&root, &scope, pending_stage, &expected, occupancy)?;
    let (unrelated_reader, _unrelated_peer) = UnixStream::pair()?;
    assert!(matches!(
        CustodyFence::bind(Some(scope), None, Some(unrelated_reader)),
        Err(CustodyError::MissingHandle)
    ));
    if let Some(stage) = pending_stage {
        let target = ok(verify(
            &KEY,
            identity,
            &stdfs::read(root.join("expected-pending-target"))?,
        ))?;
        stage.assert_preserved(&root, identity, &expected, &target)?;
        channel::send(&socket, BLOCKED, &[])?;
        return Ok(());
    }
    let mut pair = open_pair(&root, identity, &floor)?;
    assert_eq!(pair.last_confirmed().envelope(), expected.envelope());
    let history = ok(ScopeJournal::decode(expected.history(), identity))?;
    assert_eq!(
        history.recovery_requirement(),
        RecoveryRequirement::ReconcileOutstanding
    );
    assert_eq!(
        pair.commit_confirmed(
            identity,
            expected.owner_epoch(),
            expected.revision(),
            ScopeEvent::ReclamationObserved
        ),
        Err(CoordinationError::Journal(StoreError::Journal(
            JournalError::RecoveryClaimRequired
        )))
    );
    assert_eq!(pair.last_confirmed().envelope(), expected.envelope());
    channel::send(&socket, BLOCKED, &[])?;
    Ok(())
}
