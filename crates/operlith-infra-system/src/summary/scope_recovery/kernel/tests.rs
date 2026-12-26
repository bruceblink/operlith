use super::*;
use std::{
    fs as stdfs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
static NEXT: AtomicU64 = AtomicU64::new(0);

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>) -> TestResult<T> {
    r.map_err(|e| format!("fixture: {e:?}").into())
}
fn open_dir(path: &Path) -> Result<OwnedFd, rustix::io::Errno> {
    fs::open(
        path,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
}

#[test]
fn boot_id_parser_rejects_malformed_zero_and_trailing_data() -> TestResult {
    assert_eq!(
        ok(parse_boot_id(b"00112233-4455-6677-8899-aabbccddeeff\n"))?,
        [
            0, 17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255
        ]
    );
    for bytes in [
        b"00000000-0000-0000-0000-000000000000\n".as_slice(),
        b"00112233-4455-6677-8899-aabbccddeeff".as_slice(),
        b"00112233+4455-6677-8899-aabbccddeeff\n".as_slice(),
        b"00112233-4455-6677-8899-aabbccddeefg\n".as_slice(),
        b"00112233-4455-6677-8899-aabbccddeeff\n ".as_slice(),
    ] {
        assert_eq!(parse_boot_id(bytes), Err(KernelError::InvalidBootId));
    }
    Ok(())
}

#[test]
fn event_parser_requires_one_valid_populated_value() {
    assert_eq!(parse_events(b"populated 0\nfrozen 0\n"), Ok(false));
    assert_eq!(
        parse_events(b"frozen 1\npopulated 1\nnew_field 12\n"),
        Ok(true)
    );
    for bytes in [
        b"".as_slice(),
        b"frozen 0\n".as_slice(),
        b"populated 0\npopulated 1\n".as_slice(),
        b"populated 2\n".as_slice(),
        b"populated 0".as_slice(),
        b"populated  0\n".as_slice(),
        b"populated 0\n\n".as_slice(),
        b"populated 0\nfrozen 0\nfrozen 0\n".as_slice(),
        b"populated 0\n\xff 0\n".as_slice(),
    ] {
        assert_eq!(parse_events(bytes), Err(KernelError::InvalidEvents));
    }
    assert_eq!(
        parse_events(&vec![0; MAX_EVENTS_BYTES + 1]),
        Err(KernelError::InputLimit)
    );
}

#[test]
fn only_consistent_empty_observations_are_empty() {
    for before in [false, true] {
        for members in [false, true] {
            for after in [false, true] {
                let state = classify_occupancy(before, members, after);
                if !before && !members && !after {
                    assert_eq!(state, Occupancy::EmptyObserved);
                } else if before && after {
                    assert_eq!(state, Occupancy::Populated);
                } else {
                    assert_eq!(state, Occupancy::Inconsistent);
                }
            }
        }
    }
}

#[test]
fn rejects_non_cgroup_directory_and_zero_scope_id() -> TestResult {
    let dir = open_dir(Path::new("/proc"))?;
    assert_eq!(
        identify_new_scope(&dir, [1; 16], NonZeroU64::MIN),
        Err(KernelError::WrongFilesystem)
    );
    assert_eq!(
        identify_new_scope(&dir, [0; 16], NonZeroU64::MIN),
        Err(KernelError::InvalidIdentity)
    );
    Ok(())
}

// Only the explicit local fixture creates fresh, disposable cgroups. The
// library under test never writes any cgroup control or terminates a child.
struct Fixture {
    path: PathBuf,
    child: Option<Child>,
}
impl Fixture {
    fn new() -> TestResult<Self> {
        let uid = rustix::process::geteuid();
        if uid.is_root() || stdfs::read_to_string("/proc/self/cgroup")?.trim() != "0::/" {
            return Err("requires non-root isolated delegated cgroup namespace".into());
        }
        let path = Path::new("/sys/fs/cgroup").join(format!(
            "operlith-kernel-observe-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        stdfs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self { path, child: None })
    }
    fn launch(&mut self) -> TestResult {
        self.child = Some(Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-c",
                "import sys,time; f=open(sys.argv[1], 'w'); f.write('0\\n'); f.close(); time.sleep(2)"])
            .arg(self.path.join("cgroup.procs"))
            .env_clear().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn()?);
        Ok(())
    }
    fn wait(&mut self) -> TestResult {
        let child = self.child.as_mut().ok_or("missing fixture child")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err("fixture child failed".into());
                }
                self.child = None;
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("fixture child deadline".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            // Only this directly owned fixture child. No PID from records.
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = stdfs::remove_dir(&self.path);
    }
}

#[test]
#[ignore = "requires explicit non-root delegated Linux cgroup v2 fixture"]
fn actual_cgroup_identity_occupancy_and_evidence_binding() -> TestResult {
    use super::super::{
        ScopeJournal,
        store::checkpoint::{evidence::EvidenceCapture, seal_confirmed},
    };
    let mut fixture = Fixture::new()?;
    let other = Fixture::new()?;
    let dir = open_dir(&fixture.path)?;
    let identity = ok(identify_new_scope(&dir, [1; 16], NonZeroU64::MIN))?;
    let altered = [
        ScopeIdentity {
            boot_id: [7; 16],
            ..identity
        },
        ScopeIdentity {
            cgroup_namespace_inode: NonZeroU64::MAX,
            ..identity
        },
        ScopeIdentity {
            mount_id: NonZeroU64::MAX,
            ..identity
        },
        ScopeIdentity {
            directory_device: identity.directory_device ^ 1,
            ..identity
        },
        ScopeIdentity {
            directory_inode: NonZeroU64::MAX,
            ..identity
        },
    ];
    for wrong in altered {
        assert_eq!(
            ObservedScope::bind(open_dir(&fixture.path)?, wrong).err(),
            Some(KernelError::IdentityMismatch)
        );
    }
    assert_eq!(
        ObservedScope::bind(open_dir(&other.path)?, identity).err(),
        Some(KernelError::IdentityMismatch)
    );
    let scope = ok(ObservedScope::bind(dir, identity))?;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    // Associate an independently authenticated synthetic historical archive
    // with this actual kernel observation. The archive contains no authority.
    let path = std::env::temp_dir().join(format!(
        "operlith-kernel-evidence-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    stdfs::DirBuilder::new().mode(0o700).create(&path)?;
    struct EvidenceFixture(PathBuf);
    impl Drop for EvidenceFixture {
        fn drop(&mut self) {
            let _ = stdfs::remove_dir_all(&self.0);
        }
    }
    let evidence_fixture = EvidenceFixture(path);
    let journal_dir = evidence_fixture.0.join("journal");
    let checkpoint_dir = evidence_fixture.0.join("checkpoint");
    let archive_dir = evidence_fixture.0.join("archive");
    for sub in [&journal_dir, &checkpoint_dir, &archive_dir] {
        stdfs::DirBuilder::new().mode(0o700).create(sub)?;
    }
    let ck = [11; 32];
    let ek = [12; 32];
    let journal = ok(ScopeJournal::prepare(identity, NonZeroU64::MIN))?;
    let minimum = ok(seal_confirmed(&ck, identity, &ok(journal.encode())?))?;
    let evidence = ok(ok(EvidenceCapture::open(
        &journal_dir,
        &checkpoint_dir,
        &archive_dir,
        &ck,
        &ek,
        identity,
        minimum.envelope(),
    ))?
    .preserve())?;
    let observed = ok(scope.observe_evidence(&evidence))?;
    assert_eq!(observed.evidence_digest, evidence.digest());
    assert_eq!(observed.kernel.occupancy, Occupancy::EmptyObserved);
    // The kernel cannot independently derive a logical scope ID. Even
    // when kernel metadata matches, a different logical ID must not be
    // associated with this archive.
    let wrong_logical = ScopeIdentity {
        scope_id: [2; 16],
        ..identity
    };
    let other_logical = ok(ObservedScope::bind(open_dir(&fixture.path)?, wrong_logical))?;
    assert_eq!(
        other_logical.observe_evidence(&evidence),
        Err(KernelError::IdentityMismatch)
    );
    drop(other_logical);

    fixture.launch()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if ok(scope.observe_evidence(&evidence))?.kernel.occupancy == Occupancy::Populated {
            break;
        }
        if Instant::now() >= deadline {
            return Err("fixture never observed populated".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    fixture.wait()?;
    assert_eq!(ok(scope.observe())?.occupancy, Occupancy::EmptyObserved);
    // Reopening a newly created distinct cgroup is never accepted for the
    // original identity. An unlinked retained group is not usable either.
    stdfs::remove_dir(&fixture.path)?;
    assert!(scope.observe().is_err());
    Ok(())
}

mod guardian_restart;
