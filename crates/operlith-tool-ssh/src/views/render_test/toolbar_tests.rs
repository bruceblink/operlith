use super::*;
use gpui_kit::component::WindowExt as _;

fn assert_inside(
    parent: gpui_kit::Bounds<gpui_kit::Pixels>,
    child: gpui_kit::Bounds<gpui_kit::Pixels>,
    label: &str,
) {
    assert!(
        child.origin.x >= parent.origin.x
            && child.origin.y >= parent.origin.y
            && child.right() <= parent.right()
            && child.bottom() <= parent.bottom(),
        "{label} 越出父容器：parent={parent:?}, child={child:?}"
    );
}

#[gpui_kit::test]
fn directory_toolbar_wraps_controls_inside_supported_file_browser_widths(cx: &mut TestAppContext) {
    let profile = profile();
    let preference = SshWorkspacePreference {
        workspaces: vec![SshWorkspaceState {
            profile_id: profile.id.clone(),
            last_remote_path: "/home/alice".into(),
        }],
        active_profile_id: Some(profile.id.clone()),
        path_favorites: Vec::new(),
    };
    let (view, cx) = add_ssh_window(cx, service(vec![profile.clone()], Some(preference)));
    cx.run_until_parked();
    view.update(cx, |view, cx| {
        let workspace = view
            .workspace_mut(&profile.id)
            .expect("workspace should be restored");
        workspace.entries = Arc::new(vec![
            RemoteEntry {
                name: "readme.txt".into(),
                path: "/home/alice/readme.txt".into(),
                kind: RemoteEntryKind::File,
                size: 1536,
                permissions: Some(0o100644),
                modified_at: None,
            },
            RemoteEntry {
                name: "logs".into(),
                path: "/home/alice/logs".into(),
                kind: RemoteEntryKind::Directory,
                size: 0,
                permissions: Some(0o40755),
                modified_at: None,
            },
        ]);
        workspace.directory_loaded = true;
        workspace.sftp_loading = false;
        workspace.directory_loading_path = None;
        cx.notify();
    });

    for (viewport_width, browser_width) in [(360.0, 180.0), (800.0, 280.0), (1440.0, 600.0)] {
        cx.simulate_resize(size(px(viewport_width), px(720.0)));
        cx.run_until_parked();
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                let resize = view
                    .workspace_resizes
                    .get(&profile.id)
                    .cloned()
                    .expect("workspace should have a resize state");
                resize.update(cx, |state, cx| {
                    state.resize_panel(0, px(browser_width), window, cx);
                });
            });
        });
        cx.run_until_parked();

        let file_browser = cx
            .debug_bounds("ssh-file-browser")
            .expect("SSH 文件浏览器应渲染");
        let toolbar = cx
            .debug_bounds("ssh-directory-toolbar")
            .expect("SSH 目录工具栏应渲染");
        let table_header = cx
            .debug_bounds("ssh-directory-table-header")
            .expect("SSH 目录表头应渲染");
        let search = cx
            .debug_bounds("ssh-directory-search")
            .expect("SSH 目录搜索框应渲染");
        assert_inside(file_browser, toolbar, "SSH 目录工具栏");
        assert_inside(file_browser, table_header, "SSH 目录表头");
        assert_inside(toolbar, search, "SSH 目录搜索框");

        for selector in ["sftp-refresh", "sftp-upload", "sftp-mkdir"] {
            let button = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("{selector} 应渲染"));
            assert_inside(toolbar, button, selector);
        }

        if browser_width == 180.0 {
            let refresh = cx.debug_bounds("sftp-refresh").expect("刷新按钮应渲染");
            assert!(
                refresh.origin.y > search.origin.y,
                "最小文件栏宽度应让操作按钮换到搜索框下方：search={search:?}, refresh={refresh:?}"
            );
            assert!(
                cx.debug_bounds("ssh-directory-table-header-kind").is_none(),
                "窄文件栏只显示名称列，避免元数据列挤压文件名"
            );
        } else if browser_width >= 420.0 {
            for selector in [
                "ssh-directory-table-header-kind",
                "ssh-directory-table-header-size",
                "ssh-directory-table-header-modified",
                "ssh-directory-table-header-permissions",
                "sftp-entry-kind-0",
                "sftp-entry-size-0",
                "sftp-entry-modified-0",
                "sftp-entry-permissions-0",
            ] {
                assert_inside(
                    file_browser,
                    cx.debug_bounds(selector)
                        .unwrap_or_else(|| panic!("{selector} 应渲染")),
                    selector,
                );
            }
        } else {
            assert!(
                cx.debug_bounds("ssh-directory-table-header-kind").is_none(),
                "中等文件栏仍应隐藏元数据列，避免固定列挤压名称"
            );
        }
    }
}

fn button_can_receive_keyboard_focus(cx: &mut VisualTestContext, id: &str) -> bool {
    let id = gpui_kit::ElementId::from(id.to_owned());
    for _ in 0..100 {
        cx.update(|window, app| window.focus_next(app));
        cx.run_until_parked();
        let focused = cx.update(|window, _| {
            gpui_kit::base::test_support::find(window, &[], &id)
                .expect("按钮应存在")
                .focused()
                .unwrap_or(false)
        });
        if focused {
            return true;
        }
    }
    false
}

fn click_create_directory(cx: &mut VisualTestContext) -> bool {
    let button = cx.debug_bounds("sftp-mkdir").expect("新建按钮");
    cx.simulate_click(button.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|window, app| window.has_active_dialog(app))
}

#[gpui_kit::test]
fn sftp_writes_wait_for_confirmed_platform_and_channel(cx: &mut TestAppContext) {
    let profile = profile();
    // 默认 MockSshDriver 已提供可用的 OpenSSH 探测结果；不设置平台专用的本地路径。
    profile.validate().expect("工作区测试配置应在当前平台有效");
    let preference = SshWorkspacePreference {
        workspaces: vec![SshWorkspaceState {
            profile_id: profile.id.clone(),
            last_remote_path: "/home/alice".into(),
        }],
        active_profile_id: Some(profile.id.clone()),
        path_favorites: Vec::new(),
    };
    let (view, cx) = add_ssh_window(cx, service(vec![profile.clone()], Some(preference)));
    cx.run_until_parked();
    view.update(cx, |view, cx| {
        let workspace = view.workspace_mut(&profile.id).expect("工作区");
        assert!(workspace.directory_loaded, "模拟 SFTP 首次目录加载应已完成");
        assert!(
            workspace.sftp_error.is_none(),
            "模拟 SFTP 首次目录加载不应失败：{:?}",
            workspace.sftp_error
        );
        workspace.entries = Arc::new(vec![RemoteEntry {
            name: "readme.txt".into(),
            path: "/home/alice/readme.txt".into(),
            kind: RemoteEntryKind::File,
            size: 10,
            permissions: Some(0o100644),
            modified_at: None,
        }]);
        workspace.directory_loaded = true;
        workspace.sftp_loading = false;
        workspace.directory_loading_path = None;
        workspace.capability_loading = true;
        workspace.capabilities = Some(SshRemoteCapabilities {
            sftp: RemoteCapabilityState::Available,
            ..Default::default()
        });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(button_can_receive_keyboard_focus(cx, "sftp-refresh"));
    assert!(cx.debug_bounds("sftp-entry-0").is_some());
    assert!(cx.debug_bounds("ssh-write-capability-status").is_some());
    assert!(
        !button_can_receive_keyboard_focus(cx, "sftp-upload"),
        "平台未确认时不能上传"
    );
    assert!(
        !button_can_receive_keyboard_focus(cx, "sftp-mkdir"),
        "平台未确认时不能新建目录"
    );
    assert!(
        !click_create_directory(cx),
        "平台未确认时不应打开新建目录对话框"
    );

    view.update(cx, |view, cx| {
        let workspace = view.workspace_mut(&profile.id).expect("工作区");
        workspace.capability_loading = false;
        workspace.capabilities = Some(SshRemoteCapabilities {
            operating_system: RemoteOperatingSystem::Linux,
            sftp: RemoteCapabilityState::Available,
            ..Default::default()
        });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("ssh-write-capability-status").is_none());
    assert!(button_can_receive_keyboard_focus(cx, "sftp-upload"));
    assert!(button_can_receive_keyboard_focus(cx, "sftp-mkdir"));
    assert!(click_create_directory(cx), "确认后应打开新建目录对话框");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(|window, app| window.has_active_dialog(app)));

    view.update(cx, |view, cx| {
        let workspace = view.workspace_mut(&profile.id).expect("工作区");
        workspace.capabilities.as_mut().expect("能力").sftp = RemoteCapabilityState::Failed;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("ssh-write-capability-status").is_some());
    assert!(!button_can_receive_keyboard_focus(cx, "sftp-upload"));
    assert!(!button_can_receive_keyboard_focus(cx, "sftp-mkdir"));
    assert!(
        !click_create_directory(cx),
        "SFTP 失败时不应打开新建目录对话框"
    );
    assert!(button_can_receive_keyboard_focus(cx, "sftp-refresh"));

    view.update(cx, |view, cx| {
        let workspace = view.workspace_mut(&profile.id).expect("工作区");
        workspace.profile.production = true;
        workspace.capabilities.as_mut().expect("能力").sftp = RemoteCapabilityState::Available;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("sftp-upload").is_none());
    assert!(cx.debug_bounds("sftp-mkdir").is_none());
    assert!(button_can_receive_keyboard_focus(cx, "sftp-refresh"));
}

#[gpui_kit::test]
fn stale_sftp_menu_write_actions_do_not_open_dialogs_after_capability_loss(
    cx: &mut TestAppContext,
) {
    let profile = profile();
    let id = profile.id.clone();
    let preference = SshWorkspacePreference {
        workspaces: vec![SshWorkspaceState {
            profile_id: id.clone(),
            last_remote_path: "/home/alice".into(),
        }],
        active_profile_id: Some(id.clone()),
        path_favorites: Vec::new(),
    };
    let (view, cx) = add_ssh_window(cx, service(vec![profile], Some(preference)));
    cx.run_until_parked();
    let entry = RemoteEntry {
        name: "readme.txt".into(),
        path: "/home/alice/readme.txt".into(),
        kind: RemoteEntryKind::File,
        size: 10,
        permissions: Some(0o100644),
        modified_at: None,
    };
    view.update(cx, |view, cx| {
        let workspace = view.workspace_mut(&id).expect("工作区");
        assert!(workspace.directory_loaded && workspace.sftp_error.is_none());
        workspace.entries = Arc::new(vec![entry.clone()]);
        workspace.capabilities = Some(SshRemoteCapabilities {
            operating_system: RemoteOperatingSystem::Linux,
            sftp: RemoteCapabilityState::Available,
            ..Default::default()
        });
        cx.notify();
    });
    cx.run_until_parked();

    for delete in [false, true] {
        let invoke = |cx: &mut VisualTestContext, expect_notice: bool| {
            cx.update(|window, app| {
                view.update(app, |view, cx| {
                    if delete {
                        view.request_delete_entry(id.clone(), entry.clone(), window, cx);
                    } else {
                        view.prompt_rename_entry(id.clone(), entry.clone(), window, cx);
                    }
                    if expect_notice {
                        let notice = view.notice.as_ref().expect("应说明写入未就绪");
                        assert!(notice.error);
                        assert!(notice.message.contains("远端写入能力尚未确认"));
                    }
                });
            });
            cx.run_until_parked();
        };
        invoke(cx, false);
        assert!(cx.update(|window, app| window.has_active_dialog(app)));
        cx.update(|window, app| window.close_dialog(app));
        cx.run_until_parked();

        // 已渲染的菜单可能保留旧动作。触发其保存的回调时能力已失效。
        view.update(cx, |view, cx| {
            let workspace = view.workspace_mut(&id).expect("工作区");
            workspace.capabilities.as_mut().expect("能力").sftp = RemoteCapabilityState::Failed;
            cx.notify();
        });
        cx.run_until_parked();
        invoke(cx, true);
        assert!(
            !cx.update(|window, app| window.has_active_dialog(app)),
            "能力失效后旧写入动作不应打开确认或者改名弹窗"
        );
        view.read_with(cx, |view, _| {
            assert!(!view.workspaces[0].operation_busy);
        });
        view.update(cx, |view, cx| {
            let workspace = view.workspace_mut(&id).expect("工作区");
            workspace.capabilities.as_mut().expect("能力").sftp = RemoteCapabilityState::Available;
            cx.notify();
        });
        cx.run_until_parked();
    }
}
