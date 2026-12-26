#![allow(clippy::expect_used)]

use super::*;
use crate::views::render_test::support::{add_ssh_window, profile, service};
use gpui_kit::{TestAppContext, px, size};
use operlith_domain::entities::{
    RemoteCapabilityState, RemoteOperatingSystem, SshRemoteCapabilities, SshWorkspacePreference,
    SshWorkspaceState,
};

#[gpui_kit::test]
fn sftp_editor_preserves_draft_until_write_capability_recovers(cx: &mut TestAppContext) {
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
    let service = service(vec![profile.clone()], Some(preference));
    let (owner, cx) = add_ssh_window(cx, service.clone());
    cx.simulate_resize(size(px(1200.0), px(800.0)));
    cx.run_until_parked();
    owner.update(cx, |owner, cx| {
        let workspace = owner.workspace_mut(&id).expect("工作区");
        assert!(workspace.directory_loaded && workspace.sftp_error.is_none());
        workspace.capabilities = Some(SshRemoteCapabilities {
            sftp: RemoteCapabilityState::Available,
            ..Default::default()
        });
        workspace.capability_loading = true;
        cx.notify();
    });
    let editor = cx.update(|window, app| {
        app.new(|cx| {
            RemoteFileEditor::new(
                service,
                owner.clone(),
                profile,
                RemoteFileEditorInput {
                    entry: RemoteEntry {
                        name: "readme.txt".into(),
                        path: "/home/alice/readme.txt".into(),
                        kind: RemoteEntryKind::File,
                        size: 6,
                        permissions: Some(0o100644),
                        modified_at: None,
                    },
                    preview: RemoteFileText {
                        text: "readme".into(),
                        total_bytes: 6,
                        offset: 0,
                        end_offset: 6,
                    },
                },
                window,
                cx,
            )
        })
    });
    cx.run_until_parked();

    // 使用真实编辑器状态更新草稿，单独验证保存方法的能力约束（不模拟鼠标输入）。
    cx.update(|window, app| {
        editor.update(app, |editor, cx| {
            editor.input.update(cx, |input, cx| {
                input.replace_all("draft", window, cx);
            });
        });
    });
    cx.run_until_parked();
    editor.read_with(cx, |editor, app| {
        assert!(editor.is_dirty());
        assert!(!editor.remote_write_available(app));
        assert_eq!(editor.input.read(app).value().as_ref(), "draft");
    });
    // 即使动作绕过按钮，真实保存方法也必须拒绝；原文本和草稿均保持。
    cx.update(|window, app| editor.update(app, |this, cx| this.save(window, cx)));
    cx.run_until_parked();
    editor.read_with(cx, |editor, app| {
        assert_eq!(editor.original_text, "readme");
        assert_eq!(editor.input.read(app).value().as_ref(), "draft");
        assert_eq!(editor.save_generation, 0);
        assert!(editor.is_dirty());
    });
    owner.update(cx, |owner, cx| {
        let workspace = owner.workspace_mut(&id).expect("工作区");
        workspace.capability_loading = false;
        workspace.capabilities = Some(SshRemoteCapabilities {
            operating_system: RemoteOperatingSystem::Linux,
            sftp: RemoteCapabilityState::Failed,
            ..Default::default()
        });
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, app| editor.update(app, |this, cx| this.save(window, cx)));
    cx.run_until_parked();
    editor.read_with(cx, |editor, app| {
        assert!(!editor.remote_write_available(app));
        assert_eq!(editor.original_text, "readme");
        assert_eq!(editor.input.read(app).value().as_ref(), "draft");
        assert_eq!(editor.save_generation, 0);
        assert!(editor.is_dirty());
    });

    owner.update(cx, |owner, cx| {
        let workspace = owner.workspace_mut(&id).expect("工作区");
        workspace.capability_loading = false;
        workspace.capabilities = Some(SshRemoteCapabilities {
            operating_system: RemoteOperatingSystem::Linux,
            sftp: RemoteCapabilityState::Available,
            ..Default::default()
        });
        cx.notify();
    });
    cx.run_until_parked();
    editor.read_with(cx, |editor, app| {
        assert!(editor.remote_write_available(app));
        assert!(editor.is_dirty());
        assert_eq!(editor.input.read(app).value().as_ref(), "draft");
    });
    cx.update(|window, app| editor.update(app, |this, cx| this.save(window, cx)));
    cx.run_until_parked();
    editor.read_with(cx, |editor, app| {
        assert_eq!(editor.original_text, "draft");
        assert_eq!(editor.input.read(app).value().as_ref(), "draft");
        assert_eq!(editor.save_generation, 1);
        assert!(!editor.is_dirty());
    });
}
