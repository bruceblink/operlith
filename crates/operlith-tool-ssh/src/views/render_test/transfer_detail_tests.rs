use super::*;
use gpui_kit::component::WindowExt as _;
use operlith_domain::entities::TransferStatus;

#[gpui_kit::test]
fn failed_transfer_details_are_available_from_the_row(cx: &mut TestAppContext) {
    let profile = profile();
    let preference = SshWorkspacePreference {
        workspaces: vec![SshWorkspaceState {
            profile_id: profile.id.clone(),
            last_remote_path: "/home/alice".into(),
        }],
        active_profile_id: Some(profile.id.clone()),
        path_favorites: Vec::new(),
    };
    let service = service(vec![profile.clone()], Some(preference));
    let local_path = std::env::temp_dir().join("operlith-transfer-detail-test");
    let failed = service
        .enqueue_download(&profile, "/home/alice/file", &local_path)
        .expect("enqueue failed transfer");
    let result = cx.foreground_executor().block_test(
        service.execute_transfer(&failed, operlith_domain::entities::OverwritePolicy::Refuse),
    );
    assert!(result.is_err());
    let cancelled = service
        .enqueue_download(&profile, "/home/alice/other", &local_path)
        .expect("enqueue cancelled transfer");
    assert!(service.cancel_transfer(&cancelled));
    let tasks = service.transfer_tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == failed)
        .expect("failed task");
    assert_eq!(task.status, TransferStatus::Failed);
    let error = task.error.clone().expect("error");
    assert!(error.ends_with("远程临时文件可能仍存在，请检查目标目录"));

    let service_for_assert = service.clone();
    let (view, cx) = add_ssh_window(cx, service);
    cx.run_until_parked();
    view.update(cx, |view, cx| {
        view.workspace_mut(&profile.id)
            .expect("workspace")
            .transfers_visible = true;
        cx.notify();
    });
    cx.run_until_parked();
    let detail = cx
        .debug_bounds("ssh-transfer-error-details")
        .expect("failed row must expose error details");
    assert!(detail.size.width > px(0.0));
    let button_id: gpui_kit::ElementId = format!("ssh-transfer-details-{failed}").into();
    assert!(
        cx.update(|window, _| {
            gpui_kit::base::test_support::find(window, &[], &button_id).is_some()
        }),
        "详情按钮应注册可访问元素"
    );
    let mut focused = false;
    for _ in 0..100 {
        cx.update(|window, app| window.focus_next(app));
        cx.run_until_parked();
        focused = cx.update(|window, _| {
            gpui_kit::base::test_support::find(window, &[], &button_id)
                .is_some_and(|button| button.focused() == Some(true))
        });
        if focused {
            break;
        }
    }
    assert!(focused, "错误详情应可通过 Tab 获取焦点");
    let keystroke = gpui_kit::Keystroke::parse("enter").expect("enter key");
    cx.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    cx.run_until_parked();
    assert!(cx.debug_bounds("ssh-transfer-error-text").is_some());
    let copy = cx
        .debug_bounds("ssh-transfer-error-copy")
        .expect("copy error");
    cx.simulate_click(copy.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some(error)
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(|window, app| window.has_active_dialog(app)));
    service_for_assert.clear_finished_transfers();
    let cancelled = service_for_assert
        .enqueue_download(&profile, "/home/alice/other", &local_path)
        .expect("enqueue cancelled transfer");
    assert!(service_for_assert.cancel_transfer(&cancelled));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("ssh-transfer-error-details").is_none());
}
