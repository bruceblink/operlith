use super::*;
use crate::summary::scope_recovery::kernel::{ObservedScope, identify_new_scope};
use rustix::{
    fs::{self, Mode, OFlags},
    io::Errno,
    process::{Pid, PidfdFlags, WaitId, WaitIdOptions, getpid, pidfd_open, waitid},
};
use std::{
    fs as stdfs,
    os::{
        fd::AsFd,
        unix::{fs::DirBuilderExt, net::UnixStream},
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const REQUEST: &[u8] = br#"{"capability":"operlith.system.get_metrics","version":1,"resource":"local:system-summary","resource_generation":1,"params":{}}"#;
const DATA: &[u8] = br#"{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25.0},"memory_bytes":{"availability":"Available","value":{"used":1,"total":2}}}"#;

fn ok<T, E: std::fmt::Debug>(result: Result<T, E>) -> TestResult<T> {
    result.map_err(|e| format!("fixture: {e:?}").into())
}

struct Group(PathBuf);
impl Group {
    fn new() -> TestResult<Self> {
        if rustix::process::geteuid().is_root()
            || stdfs::read_to_string("/proc/self/cgroup")?.trim() != "0::/"
        {
            return Err("requires non-root isolated delegated cgroup namespace".into());
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = PathBuf::from("/sys/fs/cgroup").join(format!(
            "operlith-custodied-invoke-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        stdfs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }

    fn fence(&self) -> TestResult<(CustodyFence, UnixStream)> {
        let fd = ok(fs::open(
            &self.0,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ))?;
        let identity = ok(identify_new_scope(&fd, [3; 16], NonZeroU64::MIN))?;
        let scope = ok(ObservedScope::bind(fd, identity))?;
        let (socket, peer) = UnixStream::pair()?;
        // The trusted test runner is the still-live original custodian.
        let original = ok(pidfd_open(getpid(), PidfdFlags::empty()))?;
        Ok((
            ok(CustodyFence::bind(
                Some(scope),
                Some(original),
                Some(socket),
            ))?,
            peer,
        ))
    }

    fn spawn(&self, stall: bool) -> io::Result<Child> {
        // Fixed direct fixture child only, no request-selected code/path.
        const SCRIPT: &str = r#"
import os, sys, time
fd = os.open(sys.argv[1], os.O_WRONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
os.write(fd,b"0\n"); os.close(fd)
if sys.argv[2] == 'stall':
    time.sleep(10)
else:
    # The fixed fixture must remain alive through the parent handoff.
    time.sleep(0.3)
sys.stdout.write('{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25},"memory_bytes":{"availability":"Available","value":{"used":1,"total":2}}}')
sys.stdout.flush()
"#;
        self.spawn_joined(
            Command::new("/usr/bin/python3")
                .args(["-I", "-S", "-c", SCRIPT])
                .arg(self.0.join("cgroup.procs"))
                .arg(if stall { "stall" } else { "sample" }),
        )
    }

    fn spawn_joined(&self, command: &mut Command) -> io::Result<Child> {
        let mut child = command
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let expected = child.id().to_string();
        let deadline = Instant::now() + Duration::from_secs(2);
        let joined = (|| -> io::Result<()> {
            loop {
                if child.try_wait()?.is_some() {
                    return Err(io::Error::other("fixture exited before joining"));
                }
                if Instant::now() >= deadline {
                    return Err(io::Error::other("fixture did not join"));
                }
                if stdfs::read_to_string(self.0.join("cgroup.procs"))?
                    .lines()
                    .any(|line| line == expected)
                {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        })();
        if let Err(error) = joined {
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
                let _ = child.wait();
            }
            return Err(error);
        }
        Ok(child)
    }
}
impl Drop for Group {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir(&self.0);
    }
}

fn verify_reaped(fd: &impl AsFd) {
    assert!(matches!(
        waitid(
            WaitId::PidFd(fd.as_fd()),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT
        ),
        Err(Errno::CHILD)
    ));
}

#[test]
#[ignore = "requires explicit non-root delegated cgroup v2"]
fn real_custodied_result_or_loss_is_fail_closed() -> TestResult {
    for loss in [false, true] {
        let group = Group::new()?;
        let (mut fence, peer) = group.fence()?;
        let mut session = LocalSummarySession::new(NonZeroU64::MIN);
        let grant = ok(session.issue_local_grant(Duration::from_secs(10)))?;
        let cancel = Cancellation::default();
        let mut permit = ok(session.admit_custodied_fixture(&grant, REQUEST, &cancel, &mut fence))?;
        ok(permit.checkpoint())?;
        let mut child = group.spawn(loss)?;
        // The internal Owner consumes this direct child's actual wait.
        let observer = membership::observe_child(&mut child)?;
        let result = if loss {
            std::thread::scope(|scope| {
                scope.spawn(move || {
                    std::thread::sleep(Duration::from_millis(70));
                    drop(peer);
                });
                permit.run_child(child)
            })
        } else {
            let result = residual_scope::collect_after_successful_exit(permit, child, &observer)?;
            drop(peer);
            result
        };
        verify_reaped(&observer);
        if loss {
            assert_eq!(result, Err(InvocationError::CustodyUnavailable));
            assert!(fence.is_blocked());
            assert_eq!(
                session.invoke(&grant, REQUEST, &cancel),
                Err(InvocationError::StateUnavailable)
            );
            assert_eq!(
                session.issue_local_grant(Duration::from_secs(1)).err(),
                Some(InvocationError::StateUnavailable)
            );
        } else {
            let actual: serde_json::Value = serde_json::from_slice(&ok(result)?)?;
            let expected: serde_json::Value = serde_json::from_slice(DATA)?;
            assert_eq!(actual, expected);
        }
        stdfs::remove_dir(&group.0)?;
    }
    Ok(())
}

mod residual_scope;

mod membership;

mod atomic;

mod descendant;
