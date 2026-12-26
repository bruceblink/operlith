#![allow(clippy::expect_used)]

use super::{add_vcs_window, inject_diff_session};
use gpui_kit::{Bounds, Pixels, TestAppContext, px, size};

#[path = "diff_hunk_render_test.rs"]
mod diff_hunk_render_test;
#[path = "remote_dialog_render_test.rs"]
mod remote_dialog_render_test;
#[path = "render_repo_list_test.rs"]
mod render_repo_list_test;

fn assert_inside(parent: &Bounds<Pixels>, child: &Bounds<Pixels>, label: &str) {
    assert!(
        child.origin.x >= parent.origin.x
            && child.origin.y >= parent.origin.y
            && child.right() <= parent.right()
            && child.bottom() <= parent.bottom(),
        "{label} 越出父容器：parent={parent:?}, child={child:?}"
    );
}

/// 模式导航与分支选择在常规宽度同排，在窄侧栏自动换行。
#[gpui_kit::test]
fn vcs_files_toolbar_compact_navigation_wraps_at_supported_widths(cx: &mut TestAppContext) {
    let (view, cx) = add_vcs_window(cx);
    view.update(cx, |view, cx| {
        inject_diff_session(view);
        let status = view.status.as_mut().expect("测试仓库应有状态");
        status.ahead = Some(1);
        status.behind = Some(2);
        cx.notify();
    });
    cx.simulate_resize(size(px(1440.0), px(720.0)));
    cx.run_until_parked();

    for width in [180.0, 280.0, 600.0] {
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.ide_left_resize.update(cx, |state, cx| {
                    state.resize_panel(0, px(width), window, cx);
                });
            });
        });
        cx.run_until_parked();

        let files_column = cx
            .debug_bounds("vcs-files-column")
            .expect("VCS 文件栏应渲染");
        let toolbar = cx
            .debug_bounds("vcs-files-toolbar")
            .expect("VCS 文件栏工具栏应渲染");
        let navigation_toolbar = cx
            .debug_bounds("vcs-files-navigation-toolbar")
            .expect("VCS 导航工具栏应渲染");
        let mode_toolbar = cx
            .debug_bounds("vcs-files-mode-toolbar")
            .expect("VCS 模式工具栏应渲染");
        let branch_toolbar = cx
            .debug_bounds("vcs-files-branch-toolbar")
            .expect("VCS 分支工具栏应渲染");
        let search_toolbar = cx
            .debug_bounds("vcs-files-search-toolbar")
            .expect("VCS 搜索工具栏应渲染");
        let search = cx
            .debug_bounds("vcs-files-search")
            .expect("VCS 文件搜索框应渲染");
        assert_inside(&files_column, &toolbar, "VCS 文件栏工具栏");
        assert_inside(&toolbar, &navigation_toolbar, "VCS 导航工具栏");
        assert_inside(&toolbar, &mode_toolbar, "VCS 模式工具栏");
        assert_inside(&toolbar, &branch_toolbar, "VCS 分支工具栏");
        assert_inside(&toolbar, &search_toolbar, "VCS 搜索工具栏");
        assert_inside(&search_toolbar, &search, "VCS 文件搜索框");

        for selector in [
            "vcs-files-tab-project",
            "vcs-files-tab-changes",
            "vcs-files-tab-stash",
        ] {
            let control = cx.debug_bounds(selector).expect("VCS 模式标签应渲染");
            assert_inside(&mode_toolbar, &control, selector);
        }
        for selector in [
            "vcs-refresh",
            "vcs-pf-toggle-all",
            "vcs-history-pane-toggle",
            "vcs-files-quick-action",
            "vcs-files-remote-actions",
        ] {
            let control = cx.debug_bounds(selector).expect("VCS 文件栏控件应渲染");
            assert_inside(&search_toolbar, &control, selector);
        }
        assert!(
            cx.debug_bounds("vcs-history-remote-actions").is_none(),
            "History 未打开时不应渲染重复远程操作入口"
        );

        let project_tab = cx
            .debug_bounds("vcs-files-tab-project")
            .expect("项目文件模式应渲染");
        let changes_tab = cx
            .debug_bounds("vcs-files-tab-changes")
            .expect("变更模式应渲染");
        let stash_tab = cx
            .debug_bounds("vcs-files-tab-stash")
            .expect("储藏模式应渲染");
        let branch_picker = cx
            .debug_bounds("vcs-branch-picker")
            .expect("分支选择器应渲染");
        assert_eq!(
            project_tab.origin.y, changes_tab.origin.y,
            "项目与变更模式应保持在同一导航行"
        );
        assert_eq!(
            changes_tab.origin.y, stash_tab.origin.y,
            "变更与储藏模式应保持在同一导航行"
        );
        if width == 180.0 {
            assert!(
                branch_toolbar.origin.y >= mode_toolbar.bottom(),
                "最窄侧栏应将分支选择器换到模式行下方：modes={mode_toolbar:?}, branch={branch_toolbar:?}"
            );
            assert!(
                branch_picker.size.width >= px(width - 40.0),
                "换行后的分支选择器应填充侧栏：width={width}, picker={branch_picker:?}"
            );
        } else {
            assert_eq!(
                branch_toolbar.origin.y, mode_toolbar.origin.y,
                "常规侧栏应将分支选择器与模式导航保持同排：width={width}, modes={mode_toolbar:?}, branch={branch_toolbar:?}"
            );
        }
        assert_inside(&branch_toolbar, &branch_picker, "分支选择器");
        assert!(
            search_toolbar.origin.y >= navigation_toolbar.bottom(),
            "搜索工具栏应位于导航组下方：navigation={navigation_toolbar:?}, search={search_toolbar:?}"
        );

        let tab_widths = [
            f32::from(project_tab.size.width),
            f32::from(changes_tab.size.width),
            f32::from(stash_tab.size.width),
        ];
        assert!(
            tab_widths
                .iter()
                .all(|tab_width| (*tab_width - tab_widths[0]).abs() <= 1.0),
            "三种模式应使用等宽标签：width={width}, tabs={tab_widths:?}"
        );
        assert!(
            tab_widths[0] >= 40.0 && tab_widths[0] <= 72.0,
            "模式标签应保持紧凑并可读：width={width}, tabs={tab_widths:?}"
        );
        if width == 600.0 {
            assert!(
                branch_picker.size.width <= px(320.0),
                "宽侧栏下分支选择器应有宽度上限：picker={branch_picker:?}"
            );
        }

        if width == 180.0 {
            let history = cx
                .debug_bounds("vcs-history-pane-toggle")
                .expect("历史按钮应渲染");
            assert!(
                history.origin.y > search.origin.y,
                "最小文件栏宽度应让部分搜索操作换行：search={search:?}, history={history:?}"
            );
        }
    }
}

/// 历史搜索栏在紧凑工作区中允许搜索和远程操作分行，所有控件都留在历史内容区内。
#[gpui_kit::test]
fn vcs_history_toolbar_wraps_controls_inside_supported_window_widths(cx: &mut TestAppContext) {
    let (view, cx) = add_vcs_window(cx);
    view.update(cx, |view, cx| {
        inject_diff_session(view);
        view.history_pane_visible = true;
        let status = view.status.as_mut().expect("测试仓库应有状态");
        status.ahead = Some(3);
        status.behind = Some(2);
        cx.notify();
    });

    for width in [360.0, 800.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(720.0)));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.ide_left_resize.update(cx, |state, cx| {
                    state.resize_panel(0, px(180.0), window, cx);
                });
            });
        });
        cx.run_until_parked();

        let history_content = cx
            .debug_bounds("vcs-history-content")
            .expect("历史右侧内容区应渲染");
        let toolbar = cx
            .debug_bounds("vcs-history-search-toolbar")
            .expect("历史搜索工具栏应渲染");
        let search = cx
            .debug_bounds("vcs-history-search-input")
            .expect("历史搜索框应渲染");
        assert_inside(&history_content, &toolbar, "历史搜索工具栏");
        assert_inside(&toolbar, &search, "历史搜索框");

        for selector in ["vcs-history-reflog-toggle", "vcs-history-search-action"] {
            let control = cx.debug_bounds(selector).expect("历史工具栏控件应渲染");
            assert_inside(&toolbar, &control, selector);
        }

        for selector in ["vcs-files-quick-action", "vcs-files-remote-actions"] {
            let control = cx.debug_bounds(selector).expect("文件工具栏远程控件应渲染");
            assert_inside(
                &cx.debug_bounds("vcs-files-search-toolbar")
                    .expect("VCS 搜索工具栏应渲染"),
                &control,
                selector,
            );
            assert!(
                cx.debug_bounds(if selector == "vcs-files-quick-action" {
                    "vcs-history-quick-action"
                } else {
                    "vcs-history-remote-actions"
                })
                .is_none(),
                "History 工具栏不应重复渲染远程控件"
            );
        }

        if width == 360.0 {
            let search_action = cx
                .debug_bounds("vcs-history-search-action")
                .expect("历史搜索操作应渲染");
            assert!(
                search_action.origin.y > search.origin.y,
                "紧凑窗口应让固定搜索操作换行：search={search:?}, action={search_action:?}"
            );
        }
    }
}

/// 没有选中文件时，Diff 提示必须留在右侧主面板内，不能覆盖左侧文件栏。
#[gpui_kit::test]
fn vcs_empty_diff_status_stays_inside_main_panel_at_narrow_width(cx: &mut TestAppContext) {
    let (view, cx) = add_vcs_window(cx);
    view.update(cx, |view, cx| {
        inject_diff_session(view);
        view.active_file_tab_idx = None;
        view.current_diff = None;
        view.current_diff_syntax = None;
        view.selected_file = None;
        cx.notify();
    });
    cx.simulate_resize(size(px(360.0), px(720.0)));
    cx.run_until_parked();

    let files_column = cx
        .debug_bounds("vcs-files-column")
        .expect("VCS 文件栏应渲染");
    let status = cx
        .debug_bounds("operlith-centered-status-message")
        .expect("Diff 空状态提示应渲染");
    let panel = cx
        .debug_bounds("vcs-empty-diff-panel")
        .expect("Diff 空状态应渲染为 Pulse 面板");
    let description = cx
        .debug_bounds("vcs-empty-diff-description")
        .expect("Diff 空状态应说明文件选择方式");

    assert!(
        status.origin.x >= files_column.right(),
        "Diff 空状态提示不能覆盖文件栏：files={files_column:?}, status={status:?}"
    );
    assert_inside(&panel, &status, "Diff 空状态标题");
    assert_inside(&panel, &description, "Diff 空状态说明");
    assert!(
        panel.right() <= px(360.0),
        "Diff 空状态面板不能越出窄窗口右侧：panel={panel:?}"
    );
}
