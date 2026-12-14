//! Real, explicitly delegated cgroup fixture. Never signal a process found
//! by enumerating a scope; cleanup belongs to the test's own direct child.
use super::*;

struct HeldChild(Child);

impl HeldChild {
    fn join(group: &Group) -> TestResult<Self> {
        let mut held = Self(group.spawn(true)?);
        let id = held.0.id().to_string();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            held.assert_live()?;
            if stdfs::read_to_string(group.0.join("cgroup.procs"))?
                .lines()
                .any(|line| line == id)
            {
                return Ok(held);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Err("owned fixture did not join its scope".into())
    }

    fn assert_live(&mut self) -> TestResult {
        if self.0.try_wait()?.is_some() {
            return Err("independent fixture exited unexpectedly".into());
        }
        Ok(())
    }

    fn cleanup(&mut self) -> io::Result<()> {
        if self.0.try_wait()?.is_none() {
            // Exclusive test-owned Child, never a PID obtained from cgroup.procs.
            self.0.kill()?;
            self.0.wait()?;
        }
        Ok(())
    }
}

impl Drop for HeldChild {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}

fn assert_disabled(session: &mut LocalSummarySession, grant: &LocalGrant) {
    assert_eq!(
        session.invoke(grant, REQUEST, &Cancellation::default()),
        Err(InvocationError::StateUnavailable)
    );
    assert_eq!(
        session.issue_local_grant(Duration::from_secs(1)).err(),
        Some(InvocationError::StateUnavailable)
    );
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn occupied_scope_at_prelaunch_rejects_and_preserves_the_other_owner() -> TestResult {
    let group = Group::new()?;
    let (mut fence, _peer) = group.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancellation = Cancellation::default();
    let mut permit =
        ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
    // A separate owner introduces a member after admission, before launch.
    let mut held = HeldChild::join(&group)?;
    assert_eq!(
        permit.checkpoint(),
        Err(InvocationError::ChildScopeUnconfirmed)
    );
    drop(permit);
    assert_disabled(&mut session, &grant);
    held.assert_live()?;
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
    held.cleanup()?;
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn successful_direct_child_cannot_publish_while_another_member_survives() -> TestResult {
    let group = Group::new()?;
    let (mut fence, _peer) = group.fence()?;
    let mut session = LocalSummarySession::new(NonZeroU64::MIN);
    let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
    let cancellation = Cancellation::default();
    let mut permit =
        ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
    ok(permit.checkpoint())?;
    let mut held = HeldChild::join(&group)?;
    // The result child is independent of the separately owned live member.
    // Non-consuming wait proves successful exit before the owner consumes it.
    let mut sample = group.spawn(false)?;
    let pid = Pid::from_raw(i32::try_from(sample.id())?).ok_or("invalid fixture pid")?;
    let observer = match pidfd_open(pid, PidfdFlags::empty()) {
        Ok(fd) => fd,
        Err(error) => {
            let _ = sample.kill();
            let _ = sample.wait();
            return Err(error.into());
        }
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    let exit = loop {
        if Instant::now() >= deadline {
            let _ = sample.kill();
            let _ = sample.wait();
            return Err("fixed sample did not exit".into());
        }
        match waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        ) {
            Ok(Some(status)) => break status.exit_status(),
            Ok(None) | Err(Errno::INTR) => std::thread::sleep(Duration::from_millis(2)),
            Err(error) => {
                let _ = sample.kill();
                let _ = sample.wait();
                return Err(error.into());
            }
        }
    };
    let result = permit.run_child(sample);
    assert_eq!(exit, Some(0));
    verify_reaped(&observer);
    assert_eq!(result, Err(InvocationError::ChildScopeUnconfirmed));
    assert_disabled(&mut session, &grant);
    // No implicit group-wide cleanup, no successful result and no new grant.
    held.assert_live()?;
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::Populated);
    held.cleanup()?;
    assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
    stdfs::remove_dir(&group.0)?;
    Ok(())
}
