use super::*;
use std::process::Command;

fn command(fixture: &Fixture, mode: &str) -> TestResult<Command> {
    let mut child = Command::new(std::env::current_exe()?);
    child
        .args([
            "--exact",
            "summary::scope_recovery::store::checkpoint::recovery::tests::interruption::repair_child",
            "--ignored",
            "--nocapture",
        ])
        .env_clear()
        .env("OPERLITH_REPAIR_TEST_ROOT", &fixture.0)
        .env("OPERLITH_REPAIR_TEST_MODE", mode);
    Ok(child)
}

#[test]
fn process_exit_during_repair_requires_fresh_confirmation_and_preserves_history() -> TestResult {
    for mode in ["new_file_synced", "pending_file_synced", "pending_renamed"] {
        let f = Fixture::new()?;
        let (initial, target, _) = gap(&f)?;
        let journal = stdfs::read(f.journal().join(COMMITTED))?;
        // The trusted fixture supplies the approval independently from
        // the two stores. These files are not production trust anchors.
        put(&f.0.join("approved-floor"), &initial)?;
        put(&f.0.join("approved-target"), &target)?;
        if mode.starts_with("pending_") {
            put(&f.anchor().join(PENDING_ANCHOR), &target)?;
        }
        assert_eq!(command(&f, mode)?.status()?.code(), Some(85), "{mode}");
        assert_eq!(stdfs::read(f.journal().join(COMMITTED))?, journal);
        if mode == "pending_renamed" {
            assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, target);
            assert!(!f.anchor().join(PENDING_ANCHOR).exists());
            assert_eq!(
                ok(ok(open(&f, &initial, &target))?.complete())?,
                RepairOutcome::AlreadyMatched
            );
        } else {
            assert_eq!(stdfs::read(f.anchor().join(ANCHOR))?, initial);
            assert_eq!(stdfs::read(f.anchor().join(PENDING_ANCHOR))?, target);
            assert_eq!(
                ok(ok(open(&f, &initial, &target))?.complete())?,
                RepairOutcome::CompletedConfirmedPendingCheckpoint
            );
        }
        assert_reopened_requires_new_claim(&f, &target)?;
    }
    Ok(())
}

#[test]
#[ignore = "fixed child fixture; explicitly invoked by the parent"]
fn repair_child() -> TestResult {
    let root = PathBuf::from(std::env::var_os("OPERLITH_REPAIR_TEST_ROOT").ok_or("root required")?);
    let mode = std::env::var("OPERLITH_REPAIR_TEST_MODE")?;
    let target_phase = match mode.as_str() {
        "new_file_synced" | "pending_file_synced" => PersistPhase::FileSynced,
        "pending_renamed" => PersistPhase::Renamed,
        _ => return Err("unknown fixed phase".into()),
    };
    let floor = stdfs::read(root.join("approved-floor"))?;
    let target = stdfs::read(root.join("approved-target"))?;
    let mut repair = ok(CheckpointRepair::open(
        &root.join("journal"),
        &root.join("anchor"),
        &KEY,
        id(),
        &floor,
        &target,
    ))?;
    ok(repair.complete_with(|phase| {
        if phase == target_phase {
            std::process::exit(85);
        }
        Ok(())
    }))?;
    Err("fixture did not reach its exit phase".into())
}
