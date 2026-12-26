use super::*;
use std::process::Command;

fn command(f: &Fixture, mode: &str) -> TestResult<Command> {
    let mut child = Command::new(std::env::current_exe()?);
    child.args([
        "--exact",
        "summary::scope_recovery::store::checkpoint::evidence::tests::interruption::capture_child",
        "--ignored",
        "--nocapture",
    ])
    .env_clear()
    .env("OPERLITH_EVIDENCE_TEST_ROOT", &f.0)
    .env("OPERLITH_EVIDENCE_TEST_MODE", mode);
    Ok(child)
}

#[test]
fn process_exit_during_evidence_capture_never_promotes_or_removes_source() -> TestResult {
    for mode in ["file_synced", "renamed", "directory_synced"] {
        let f = Fixture::new()?;
        let floor = floor()?;
        put(&f.0.join("trusted-floor"), floor.envelope())?;
        put(&f.journal().join(COMMITTED), floor.history())?;
        put(&f.journal().join(PENDING), b"unfinished")?;
        put(&f.checkpoint().join(ANCHOR), floor.envelope())?;
        put(&f.checkpoint().join(PENDING_ANCHOR), b"")?;
        assert_eq!(command(&f, mode)?.status()?.code(), Some(86), "{mode}");
        assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, floor.history());
        assert_eq!(stdfs::read(f.journal().join(PENDING))?, b"unfinished");
        assert_eq!(stdfs::read(f.checkpoint().join(ANCHOR))?, floor.envelope());
        assert_eq!(stdfs::read(f.checkpoint().join(PENDING_ANCHOR))?, b"");
        assert_eq!(
            JournalStore::reopen(&f.journal(), identity(), floor.history()).err(),
            Some(StoreError::PendingWrite)
        );
        if mode == "file_synced" {
            assert_eq!(read(&f).err(), Some(EvidenceError::ArchivePending));
            assert_eq!(
                open(&f, floor.envelope()).err(),
                Some(EvidenceError::ArchivePending)
            );
            let pending = stdfs::read(f.archive().join(ARCHIVE_NEXT))?;
            let observed = ok(verify(&CHECKPOINT_KEY, &EVIDENCE_KEY, identity(), &pending))?;
            assert_eq!(observed.journal_pending(), Some(b"unfinished".as_slice()));
        } else {
            let observed = ok(read(&f))?;
            assert_eq!(observed.journal_pending(), Some(b"unfinished".as_slice()));
            assert_eq!(observed.checkpoint_pending(), Some([].as_slice()));
            assert_eq!(
                open(&f, floor.envelope()).err(),
                Some(EvidenceError::ArchiveExists)
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "fixed child fixture; invoked explicitly by the parent"]
fn capture_child() -> TestResult {
    let root =
        PathBuf::from(std::env::var_os("OPERLITH_EVIDENCE_TEST_ROOT").ok_or("root required")?);
    let mode = std::env::var("OPERLITH_EVIDENCE_TEST_MODE")?;
    let stop = match mode.as_str() {
        "file_synced" => PersistPhase::FileSynced,
        "renamed" => PersistPhase::Renamed,
        "directory_synced" => PersistPhase::DirectorySynced,
        _ => return Err("unknown fixture phase".into()),
    };
    let floor = stdfs::read(root.join("trusted-floor"))?;
    let capture = ok(EvidenceCapture::open(
        &root.join("journal"),
        &root.join("checkpoint"),
        &root.join("archive"),
        &CHECKPOINT_KEY,
        &EVIDENCE_KEY,
        identity(),
        &floor,
    ))?;
    ok(capture.preserve_with(|phase| {
        if phase == stop {
            std::process::exit(86);
        }
        Ok(())
    }))?;
    Err("fixture did not reach its exit phase".into())
}
