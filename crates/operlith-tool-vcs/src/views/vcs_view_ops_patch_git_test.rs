//! 使用真实临时 Git 仓库验证显示片段与工作树变化的关系。
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

use futures::executor::block_on;
use operlith_domain::entities::{DiffKind, RepoId};
use operlith_domain::traits::GitDriver;
use operlith_infra_git::GitDriverImpl;

use super::{find_hunk_index_by_key, stage_displayed_hunk};
use crate::views::helpers::stable_hunk_key;

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("run git");
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8(output.stdout).expect("git output is UTF-8")
}

fn setup(content: &str) -> (tempfile::TempDir, GitDriverImpl, RepoId) {
    let directory = tempfile::tempdir().expect("temporary repository");
    let path = directory.path();
    let driver = GitDriverImpl::new();
    block_on(driver.init_repo(path)).expect("init repository");
    git(path, &["config", "user.name", "Operlith Test"]);
    git(path, &["config", "user.email", "test@example.invalid"]);
    git(path, &["config", "commit.gpgsign", "false"]);
    git(path, &["config", "core.autocrlf", "false"]);
    let repo = block_on(driver.open_repo(path))
        .expect("open repository")
        .id;
    std::fs::write(path.join("file.txt"), content).expect("write base");
    block_on(driver.stage(&repo, &["file.txt".into()])).expect("stage base");
    block_on(driver.commit(&repo, "base", false, false)).expect("commit base");
    (directory, driver, repo)
}

#[test]
fn stale_worktree_hunk_is_rejected_and_fresh_retry_stages_only_selected_hunk() {
    let base = "first\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\nlast\n";
    let shown = base.replace("first", "shown").replace("last", "other");
    let changed = shown.replace("shown", "external");
    let (directory, driver, repo) = setup(base);
    let path = directory.path().join("file.txt");
    std::fs::write(&path, &shown).expect("write displayed change");
    let displayed = block_on(driver.diff_file(&repo, "file.txt", DiffKind::WorkingTreeVsIndex))
        .expect("read displayed diff");
    assert_eq!(displayed.hunks.len(), 2);
    let old_key = stable_hunk_key(&displayed, 0).expect("first hunk key");

    std::fs::write(&path, &changed).expect("external edit");
    let result = block_on(stage_displayed_hunk(
        &driver, &repo, &displayed, &old_key, 3,
    ));
    assert!(result.is_err(), "stale hunk must not be staged");
    assert_eq!(git(directory.path(), &["show", ":file.txt"]), base);
    assert_eq!(
        std::fs::read_to_string(&path).expect("read worktree"),
        changed
    );

    let fresh = block_on(driver.diff_file(&repo, "file.txt", DiffKind::WorkingTreeVsIndex))
        .expect("read fresh diff");
    assert!(find_hunk_index_by_key(&fresh, &old_key).is_none());
    assert!(block_on(stage_displayed_hunk(&driver, &repo, &fresh, &old_key, 3)).is_err());
    let fresh_key = stable_hunk_key(&fresh, 0).expect("fresh first hunk key");
    block_on(stage_displayed_hunk(&driver, &repo, &fresh, &fresh_key, 3))
        .expect("stage fresh hunk");
    assert_eq!(
        git(directory.path(), &["show", ":file.txt"]),
        base.replace("first", "external")
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("read worktree"),
        changed
    );
    let remaining = block_on(driver.diff_file(&repo, "file.txt", DiffKind::WorkingTreeVsIndex))
        .expect("read remaining diff");
    assert_eq!(remaining.hunks.len(), 1);
    assert!(
        remaining.hunks[0]
            .lines
            .iter()
            .any(|line| line.text == "other")
    );
}

#[test]
fn changed_eof_state_rejects_old_hunk_and_preserves_newline_on_retry() {
    let (directory, driver, repo) = setup("base");
    let path = directory.path().join("file.txt");
    std::fs::write(&path, "changed").expect("write displayed change");
    let displayed = block_on(driver.diff_file(&repo, "file.txt", DiffKind::WorkingTreeVsIndex))
        .expect("read displayed diff");
    let old_key = stable_hunk_key(&displayed, 0).expect("old key");
    std::fs::write(&path, "changed\n").expect("external newline edit");
    assert!(
        block_on(stage_displayed_hunk(
            &driver, &repo, &displayed, &old_key, 3
        ))
        .is_err()
    );
    assert_eq!(git(directory.path(), &["show", ":file.txt"]), "base");
    let fresh = block_on(driver.diff_file(&repo, "file.txt", DiffKind::WorkingTreeVsIndex))
        .expect("read fresh diff");
    let fresh_key = stable_hunk_key(&fresh, 0).expect("fresh key");
    block_on(stage_displayed_hunk(&driver, &repo, &fresh, &fresh_key, 3))
        .expect("stage fresh hunk");
    assert_eq!(git(directory.path(), &["show", ":file.txt"]), "changed\n");
    assert_eq!(
        std::fs::read_to_string(path).expect("read worktree"),
        "changed\n"
    );
}

#[test]
fn unchanged_hunk_can_be_staged_after_another_hunk_changes() {
    let base = "first\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\nlast\n";
    let shown = base.replace("first", "shown").replace("last", "other");
    let changed = shown.replace("shown", "external");
    let (directory, driver, repo) = setup(base);
    let path = directory.path().join("file.txt");
    std::fs::write(&path, &shown).expect("write displayed change");
    let displayed = block_on(driver.diff_file(&repo, "file.txt", DiffKind::WorkingTreeVsIndex))
        .expect("read displayed diff");
    let second_key = stable_hunk_key(&displayed, 1).expect("second key");
    std::fs::write(&path, &changed).expect("external edit to first hunk");

    block_on(stage_displayed_hunk(
        &driver,
        &repo,
        &displayed,
        &second_key,
        3,
    ))
    .expect("stage unchanged second hunk");
    assert_eq!(
        git(directory.path(), &["show", ":file.txt"]),
        base.replace("last", "other")
    );
    assert_eq!(
        std::fs::read_to_string(path).expect("read worktree"),
        changed
    );
}

#[test]
fn full_file_view_uses_its_displayed_context_when_checking_hunks() {
    let base = "first\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\nlast\n";
    let shown = base.replace("first", "shown").replace("last", "other");
    let (directory, driver, repo) = setup(base);
    let path = directory.path().join("file.txt");
    std::fs::write(&path, &shown).expect("write displayed change");
    let displayed = block_on(driver.diff_file_full_opts(
        &repo,
        "file.txt",
        DiffKind::WorkingTreeVsIndex,
        false,
        999_999,
    ))
    .expect("read full file diff");
    assert_eq!(displayed.hunks.len(), 1);
    let key = stable_hunk_key(&displayed, 0).expect("full file key");
    block_on(stage_displayed_hunk(
        &driver, &repo, &displayed, &key, 999_999,
    ))
    .expect("stage full file hunk");
    assert_eq!(git(directory.path(), &["show", ":file.txt"]), shown);
    assert_eq!(std::fs::read_to_string(path).expect("read worktree"), shown);
}
