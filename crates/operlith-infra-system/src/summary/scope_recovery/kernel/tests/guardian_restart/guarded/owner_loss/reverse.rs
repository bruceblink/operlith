//! Reverse ordered crash: the runner independently owns both test
//! processes but never receives the worker or custody descriptors.
//! Their original handoff travels directly from custodian to Guardian.
use super::*;
const FORWARD: &[u8] = b"direct-guardian-control-endpoint";
const HANDOFF_DONE: &[u8] = b"original-handoff-sent";

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_custodian_first_loss_at_durable_claim_and_pending() -> TestResult {
    run_cases(false, Order::CustodianFirstCrash)
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_custodian_first_loss_at_claim_and_pending_journal_gap() -> TestResult {
    run_cases(true, Order::CustodianFirstCrash)
}

#[test]
#[ignore = "requires non-root isolated cgroup v2, pidfd and SCM_RIGHTS"]
fn actual_custodian_first_observed_loss_at_durable_claim_and_pending() -> TestResult {
    run_cases(false, Order::CustodianFirstObserve)
}

pub(super) fn independent_owner_loss(
    stores: &PrivateStores,
    cut: Cut,
    order: Order,
    path: &Path,
    observer: &ObservedScope,
) -> TestResult {
    let observe = matches!(order, Order::CustodianFirstObserve);
    assert!(matches!(cut.boundary, Boundary::Durable) || !observe);
    let phase = if observe {
        if cut.pending {
            "guarded_fault_pending_custodian_exit"
        } else {
            "guarded_fault_claim_custodian_exit"
        }
    } else {
        cut.phase()
    };
    let mut first = Guardian::spawn_deferred(stores, phase)?;
    let (mut custodian, control) = spawn_helper(
        CUSTODIAN_TEST,
        stores,
        &format!("handoff_{}", cut.phase()),
        path,
    )?;
    // Send only the private control endpoint to the custodian. Its
    // original handle packets go directly to Guardian, not the runner.
    channel::send(&control, FORWARD, &[first.socket.as_fd()])?;
    channel::receive(&control, HANDOFF_DONE, 0)?;
    channel::receive(&first.socket, cut.marker(), 0)?;
    assert!(!channel::ready(&first.socket, 0)?);
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);

    if matches!(order, Order::ConcurrentCrash) {
        return concurrent::kill_both(&mut first, &mut custodian, observer);
    }

    // Both processes are direct children of this dedicated runner.
    // Losing custodian closes its unique lifeline peer; the independent
    // Guardian control channel remains open.
    custodian.0.kill()?;
    assert_eq!(wait_child(&mut custodian.0)?.signal(), Some(libc::SIGKILL));
    drop(custodian);
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    assert!(!channel::ready(&first.socket, 0)?);
    if observe {
        // Resume only after actual wait certifies custodian death.
        // The Guardian checks CustodianExited, refuses success, and
        // proves observe/claim/pending remain permanently unavailable.
        channel::send(&first.socket, fault::RESUME, &[])?;
        channel::receive(&first.socket, BLOCKED, 0)?;
        assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    }
    first.child.kill()?;
    assert_eq!(first.wait()?.signal(), Some(libc::SIGKILL));
    assert_eq!(ok(observer.observe())?.occupancy, Occupancy::Populated);
    Ok(())
}

pub(super) fn forward_original_handles(
    group: &OwnedFd,
    worker: &OwnedFd,
    custodian: &OwnedFd,
    reader: &UnixStream,
) -> TestResult {
    let control = std::io::stdin();
    let mut descriptors = channel::receive(&control, FORWARD, 1)?;
    let guardian = descriptors.pop().ok_or("missing Guardian endpoint")?;
    channel::send(&guardian, HANDOFF, &[group.as_fd(), worker.as_fd()])?;
    channel::send(&guardian, CUSTODY, &[custodian.as_fd(), reader.as_fd()])?;
    drop(guardian);
    // This packet carries no handles, and the runner never observes
    // the direct transfer. The unique silent peer remains in caller.
    channel::send(&control, HANDOFF_DONE, &[])?;
    channel::receive(&control, b"never-sent", 0)?;
    Err("forwarding custodian unexpectedly survived".into())
}
