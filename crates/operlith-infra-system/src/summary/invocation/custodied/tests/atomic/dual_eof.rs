//! A live, parent-held write end models an escaped output descriptor.
//! No new descendant, signal target, or production authority is created.
use super::*;

pub(super) fn retained_writer(pipe: &File) -> TestResult<OwnedFd> {
    // Reopen only the test's own pipe, not a pathname selected by a
    // worker or a numeric PID learned from the scope.
    Ok(fs::open(
        format!("/proc/self/fd/{}", pipe.as_raw_fd()),
        OFlags::WRONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?)
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2 and clone3"]
fn atomic_success_requires_both_output_eofs_even_when_scope_is_empty() -> TestResult {
    // Positive control and each independently missing EOF, including both.
    for (hold_stdout, hold_stderr) in [(false, false), (true, false), (false, true), (true, true)] {
        let group = Group::new()?;
        let (mut fence, _peer) = group.fence()?;
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancellation = Cancellation::default();
        let admitted =
            ok(session.admit_custodied_fixture(&grant, REQUEST, &cancellation, &mut fence))?;
        let (result, writers) = collect(admitted, &group, hold_stdout, hold_stderr)?;
        assert_eq!(ok(fence.observe())?.occupancy, Occupancy::EmptyObserved);
        if hold_stdout || hold_stderr {
            assert_eq!(result, Err(InvocationError::ChildScopeUnconfirmed));
            assert_eq!(
                ok(session.poll_retained_child_reap())?,
                RetainedChildReap::Reaped
            );
            assert_eq!(
                session.invoke(&grant, REQUEST, &cancellation),
                Err(InvocationError::StateUnavailable)
            );
            assert_eq!(
                session.issue_local_grant(Duration::from_secs(1)).err(),
                Some(InvocationError::StateUnavailable)
            );
            // Release the independent writers only after proving rejection.
            // Later closure cannot retroactively authorize publication.
            drop(writers);
            assert_eq!(
                session.invoke(&grant, REQUEST, &cancellation),
                Err(InvocationError::StateUnavailable)
            );
            assert_eq!(
                session.issue_local_grant(Duration::from_secs(1)).err(),
                Some(InvocationError::StateUnavailable)
            );
        } else {
            let actual: serde_json::Value = serde_json::from_slice(&ok(result)?)?;
            assert_eq!(actual, serde_json::from_slice::<serde_json::Value>(DATA)?);
        }
        assert_eq!(
            ok(session.poll_retained_child_reap())?,
            RetainedChildReap::NoRetainedOwner
        );
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

type Collection = (Result<Vec<u8>, InvocationError>, [Option<OwnedFd>; 2]);

fn collect(
    admitted: CustodiedFixturePermit<'_>,
    group: &Group,
    hold_stdout: bool,
    hold_stderr: bool,
) -> TestResult<Collection> {
    let mut fixture = AtomicFixture::spawn(group, admitted.fence)?;
    let stdout = retained_writer(fixture.stdout.as_ref().ok_or("stdout unavailable")?)?;
    let stderr = retained_writer(fixture.stderr.as_ref().ok_or("stderr unavailable")?)?;
    let (owner, observer) = fixture.adopt()?;
    let CustodiedFixturePermit {
        mut permit,
        fence: bound,
    } = admitted;
    ok(permit.bind_live_child(&owner, bound))?;
    let gate = fixture.gate.take().ok_or("gate already consumed")?;
    ok(permit.release_fixture_gate(&owner, bound, gate))?;
    // The original directly created child must actually exit normally.
    // Do not consume its wait status outside the real collector.
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = waitid(
            WaitId::PidFd(observer.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )? {
            assert_eq!(status.exit_status(), Some(0));
            break;
        }
        if Instant::now() >= deadline {
            return Err("fixed result child did not exit".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    // Only the selected independent writer(s) survive collection.
    let stdout = hold_stdout.then_some(stdout);
    let stderr = hold_stderr.then_some(stderr);
    assert_eq!(ok(bound.observe())?.occupancy, Occupancy::EmptyObserved);
    permit.deadline = Instant::now() + Duration::from_millis(150);
    let result = permit.run_owned_child_with(owner, Some(bound), None);
    verify_reaped(&observer);
    Ok((result, [stdout, stderr]))
}
