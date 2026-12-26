//! 验证同一状态下的文件内容变化会在全量刷新后显示。

use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use gpui_kit::TestAppContext;
use operlith_domain::entities::{
    Branch, BranchKind, Commit, DiffKind, DiffLine, DiffLineKind, FileChangeKind, FileDiff,
    FileStatus, Hunk, LogOptions, RepoConfig, RepoId, WorkingTreeStatus,
};
use operlith_domain::error::{DomainError, Result};
use operlith_domain::traits::GitDriver;

use super::super::vcs_view::render_test::add_vcs_window;
use super::{FileTabSource, GroupKind};
use crate::views::helpers::FileTab;

struct ChangingGit {
    revision: AtomicUsize,
    read_revision: AtomicUsize,
    response: Mutex<Option<futures::channel::oneshot::Receiver<()>>>,
}

impl ChangingGit {
    fn status_snapshot() -> WorkingTreeStatus {
        WorkingTreeStatus {
            files: ["active.rs", "other.rs"]
                .map(|path| FileStatus {
                    path: path.into(),
                    old_path: None,
                    staged: None,
                    unstaged: Some(FileChangeKind::Modified),
                })
                .into(),
            ..Default::default()
        }
    }

    fn diff(&self, path: &str) -> FileDiff {
        FileDiff {
            path: path.into(),
            old_path: None,
            change_kind: FileChangeKind::Modified,
            binary: false,
            old_mode: None,
            new_mode: None,
            hunks: vec![Hunk {
                old_start: 1,
                old_lines: 1,
                new_start: 1,
                new_lines: 1,
                heading: None,
                lines: vec![DiffLine {
                    kind: DiffLineKind::Add,
                    old_lineno: None,
                    new_lineno: Some(1),
                    text: format!("revision {}", self.revision.load(Ordering::SeqCst)),
                    no_newline: false,
                }],
            }],
        }
    }
}

#[async_trait]
impl GitDriver for ChangingGit {
    fn name(&self) -> &'static str {
        "changing-test-git"
    }

    async fn open_repo(&self, _: &Path) -> Result<RepoConfig> {
        Err(DomainError::NotImplemented("open_repo".into()))
    }

    async fn close_repo(&self, _: &RepoId) -> Result<()> {
        Ok(())
    }

    async fn status(&self, _: &RepoId) -> Result<WorkingTreeStatus> {
        Ok(Self::status_snapshot())
    }

    async fn list_branches(&self, _: &RepoId, _: BranchKind) -> Result<Vec<Branch>> {
        Ok(vec![])
    }

    async fn log(&self, _: &RepoId, _: LogOptions) -> Result<Vec<Commit>> {
        Ok(vec![])
    }

    async fn diff_file(&self, _: &RepoId, _: &str, _: DiffKind) -> Result<FileDiff> {
        self.read_revision
            .store(self.revision.load(Ordering::SeqCst), Ordering::SeqCst);
        let response = self
            .response
            .lock()
            .map_err(|_| DomainError::Other("test response lock poisoned".into()))?
            .take();
        // 由测试决定何时返回错误，模拟旧仓库的迟到响应。
        if let Some(response) = response {
            let _ = response.await;
        }
        Err(DomainError::QueryFailed("late response".into()))
    }
}

#[gpui_kit::test]
fn full_refresh_reloads_diffs_when_modified_status_is_unchanged(cx: &mut TestAppContext) {
    let (view, cx) = add_vcs_window(cx);
    let (_release, response) = futures::channel::oneshot::channel();
    let driver = Arc::new(ChangingGit {
        revision: AtomicUsize::new(1),
        read_revision: AtomicUsize::new(0),
        response: Mutex::new(Some(response)),
    });
    let repo = RepoConfig {
        id: RepoId::new(),
        name: "test".into(),
        path: "/tmp/operlith-refresh-test".into(),
        last_opened_at: None,
    };
    view.update(cx, |view, cx| {
        view.driver = driver.clone();
        view.repo = Some(repo);
        view.status = Some(ChangingGit::status_snapshot());
        view.file_tabs = ["other.rs", "active.rs"]
            .map(|path| FileTab {
                path: path.into(),
                source: FileTabSource::Changes(GroupKind::Unstaged),
                cached_diff: Some(Rc::new(driver.diff(path))),
                cached_diff_syntax: None,
                cached_content: None,
            })
            .into();
        view.select_file("active.rs".into(), GroupKind::Unstaged, cx);
    });
    driver.revision.store(2, Ordering::SeqCst);
    view.update(cx, |view, cx| view.refresh_workspace_silent(cx));
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert!(view.current_diff.is_none());
        assert!(view.loading_diff);
        assert_eq!(
            view.selected_file,
            Some(("active.rs".into(), GroupKind::Unstaged))
        );
        assert!(view.file_tabs.iter().any(|tab| {
            tab.path == "other.rs"
                && tab.source == FileTabSource::Changes(GroupKind::Unstaged)
                && tab.cached_diff.is_none()
        }));
    });
    assert_eq!(driver.read_revision.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn late_diff_error_does_not_replace_the_new_repository_state(cx: &mut TestAppContext) {
    let (view, cx) = add_vcs_window(cx);
    let (release, response) = futures::channel::oneshot::channel();
    let driver = Arc::new(ChangingGit {
        revision: AtomicUsize::new(1),
        read_revision: AtomicUsize::new(0),
        response: Mutex::new(Some(response)),
    });
    let first = RepoConfig {
        id: RepoId::new(),
        name: "first".into(),
        path: "/tmp/first-test-repo".into(),
        last_opened_at: None,
    };
    let second = RepoConfig {
        id: RepoId::new(),
        name: "second".into(),
        path: "/tmp/second-test-repo".into(),
        last_opened_at: None,
    };
    view.update(cx, |view, cx| {
        view.driver = driver.clone();
        view.repo = Some(first);
        view.select_file("active.rs".into(), GroupKind::Unstaged, cx);
    });
    cx.run_until_parked();
    assert_eq!(driver.read_revision.load(Ordering::SeqCst), 1);
    view.update(cx, |view, _| {
        view.clear_session_data();
        view.repo = Some(second);
        view.error = Some("new repository state".into());
    });
    assert!(release.send(()).is_ok());
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.error.as_deref(), Some("new repository state"));
        assert!(view.current_diff.is_none());
        assert!(!view.loading_diff);
    });
}
