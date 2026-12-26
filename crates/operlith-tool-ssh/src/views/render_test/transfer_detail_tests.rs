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

fn assert_in_viewport(cx: &mut VisualTestContext, selector: &'static str, width: f32, height: f32) {
    let bounds = cx
        .debug_bounds(selector)
        .expect("control should be laid out");
    assert!(
        bounds.origin.x >= px(0.0)
            && bounds.origin.y >= px(0.0)
            && bounds.right() <= px(width)
            && bounds.bottom() <= px(height)
            && bounds.size.width > px(0.0)
            && bounds.size.height > px(0.0),
        "{selector} 越出 {width}x{height}：{bounds:?}"
    );
}

#[gpui_kit::test]
fn failed_transfer_details_fit_and_scroll_in_responsive_windows(cx: &mut TestAppContext) {
    let profile = profile();
    let preference = SshWorkspacePreference {
        workspaces: vec![SshWorkspaceState {
            profile_id: profile.id.clone(),
            last_remote_path: "/home/alice".into(),
        }],
        active_profile_id: Some(profile.id.clone()),
        path_favorites: Vec::new(),
    };
    let error = format!(
        "{}远程临时文件可能仍存在，请检查目标目录",
        "远程读取失败，连接已断开。\n".repeat(100)
    );
    let service = Arc::new(SshService::new(
        Arc::new(super::MockSshDriver {
            download_error: Some(error),
            ..Default::default()
        }),
        Arc::new(super::MockStorage {
            profiles: vec![profile.clone()],
            workspace_preference: Some(serde_json::to_string(&preference).expect("preference")),
            preferences: Default::default(),
        }),
    ));
    let failed = service
        .enqueue_download(
            &profile,
            "/home/alice/file",
            &std::env::temp_dir().join("operlith-transfer-detail-test"),
        )
        .expect("enqueue failed transfer");
    assert!(
        cx.foreground_executor()
            .block_test(
                service
                    .execute_transfer(&failed, operlith_domain::entities::OverwritePolicy::Refuse,)
            )
            .is_err()
    );
    let expected = service
        .transfer_tasks()
        .into_iter()
        .find(|task| task.id == failed)
        .and_then(|task| task.error)
        .expect("failed error");
    let (view, cx) = add_ssh_window(cx, service);
    cx.run_until_parked();
    view.update(cx, |view, cx| {
        view.workspace_mut(&profile.id)
            .expect("workspace")
            .transfers_visible = true;
        cx.notify();
    });
    for (width, height) in [
        (360.0, 640.0),
        (1024.0, 768.0),
        (1440.0, 900.0),
        (360.0, 240.0),
    ] {
        cx.simulate_resize(size(px(width), px(height)));
        cx.run_until_parked();
        assert_in_viewport(cx, "ssh-transfer-panel", width, height);
        assert_in_viewport(cx, "ssh-transfer-error-details", width, height);
        let details = cx
            .debug_bounds("ssh-transfer-error-details")
            .expect("details");
        cx.simulate_click(details.center(), Modifiers::default());
        cx.run_until_parked();
        assert_in_viewport(cx, "ssh-transfer-error-scroll", width, height);
        assert_in_viewport(cx, "ssh-transfer-error-copy", width, height);
        let scroll = cx
            .debug_bounds("ssh-transfer-error-scroll")
            .expect("scroll");
        let text = cx.debug_bounds("ssh-transfer-error-text").expect("text");
        assert!(
            text.size.height > scroll.size.height,
            "long error should scroll"
        );
        cx.simulate_event(gpui_kit::ScrollEvent {
            position: scroll.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-100_000.0))),
            modifiers: Modifiers::default(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        cx.run_until_parked();
        let scrolled = cx
            .debug_bounds("ssh-transfer-error-text")
            .expect("scrolled text");
        assert!(scrolled.origin.y < text.origin.y, "error should scroll");
        assert!(
            scrolled.bottom() <= scroll.bottom() + px(2.0),
            "error end should be reachable"
        );
        let copy = cx.debug_bounds("ssh-transfer-error-copy").expect("copy");
        cx.simulate_click(copy.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            cx.read_from_clipboard().and_then(|item| item.text()),
            Some(expected.clone())
        );
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!cx.update(|window, app| window.has_active_dialog(app)));
    }
}
