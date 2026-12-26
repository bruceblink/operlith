//! Redis Key 树交互测试：复制不能误触选择，子节点必须呈现明确层级引导。
#![allow(clippy::expect_used)]

use gpui_kit::{
    AppContext as _, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Point, ScrollDelta,
    ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, point, px, size,
};
use operlith_domain::entities::KeyMeta;

use super::{INDENT_PX, KeyTreePanel};
use crate::views::key_detail::render_test::{mock_config, mock_service};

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

fn simulate_click_count(
    cx: &mut VisualTestContext,
    position: Point<gpui_kit::Pixels>,
    modifiers: Modifiers,
    click_count: usize,
) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers,
        click_count,
    });
}

#[gpui_kit::test]
fn modifier_double_click_copies_full_key_without_selecting(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    cx.update(|cx| {
        operlith_ui::set_redis_tree_settings(
            operlith_ui::RedisTreeSettings {
                sink_same_name_keys: true,
            },
            cx,
        );
    });
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            let mut panel = KeyTreePanel::new(mock_service(), window, cx);
            panel.config = Some(mock_config());
            panel.keys = vec![KeyMeta::bare("17xxx27"), KeyMeta::bare("17xxx27:code")];
            panel.rebuild_tree();
            panel.expanded.insert("17xxx27".into());
            panel.expanded_revision = panel.expanded_revision.wrapping_add(1);
            panel
        });
        panel_entity = Some(panel.clone());
        gpui_kit::component::Root::new(panel, window, cx)
    });
    let panel = panel_entity.expect("KeyTreePanel should be initialized");
    cx.simulate_resize(size(px(420.0), px(480.0)));
    cx.run_until_parked();

    let child_row = cx
        .debug_bounds("redis-tree-row-1")
        .expect("子 Key 行应参与布局");
    let guides = cx
        .debug_bounds("redis-tree-guides-1")
        .expect("子 Key 行应包含层级引导");
    let stem = cx
        .debug_bounds("redis-tree-stem-0")
        .expect("展开的父命名空间应连接子 Key");
    let root_key_row = cx
        .debug_bounds("redis-tree-row-2")
        .expect("与命名空间同名的真实 Key 应单独显示");
    assert_eq!(guides.size.width, px(INDENT_PX));
    assert!(guides.size.height > px(0.0));
    assert!(stem.size.height > px(0.0));
    assert!(root_key_row.size.width > px(0.0));

    let modifiers = cx.read(Modifiers::secondary_key);
    let position = child_row.center();
    simulate_click_count(cx, position, modifiers, 1);
    assert!(panel.read_with(cx, |panel, _| panel.selected.is_none()));
    simulate_click_count(cx, position, modifiers, 2);

    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("17xxx27:code".into())
    );
    assert!(panel.read_with(cx, |panel, _| panel.selected.is_none()));

    cx.simulate_click(position, Modifiers::default());
    assert_eq!(
        panel.read_with(cx, |panel, _| panel.selected.clone()),
        Some("17xxx27:code".into())
    );

    let namespace_row = cx
        .debug_bounds("redis-tree-row-0")
        .expect("命名空间行应参与布局");
    simulate_click_count(cx, namespace_row.center(), modifiers, 1);
    simulate_click_count(cx, namespace_row.center(), modifiers, 2);
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("17xxx27".into())
    );
    assert!(panel.read_with(cx, |panel, _| panel.expanded.contains("17xxx27")));

    cx.simulate_click(root_key_row.center(), Modifiers::default());
    assert_eq!(
        panel.read_with(cx, |panel, _| panel.selected.clone()),
        Some("17xxx27".into())
    );
}

#[gpui_kit::test]
fn key_tree_toolbar_wraps_controls_inside_supported_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            let mut panel = KeyTreePanel::new(mock_service(), window, cx);
            panel.config = Some(mock_config());
            panel.keys = vec![KeyMeta::bare("orders:production:2026")];
            panel.rebuild_tree();
            panel
        });
        gpui_kit::component::Root::new(panel, window, cx)
    });

    for width in [180.0, 280.0, 600.0] {
        cx.simulate_resize(size(px(width), px(420.0)));
        cx.run_until_parked();

        let toolbar = cx
            .debug_bounds("redis-key-tree-toolbar")
            .expect("Redis Key 树工具栏应渲染");
        let search = cx
            .debug_bounds("redis-key-search")
            .expect("Redis Key 搜索框应渲染");
        assert_inside(toolbar, search, "Redis Key 搜索框");
        for selector in [
            "redis-key-refresh",
            "redis-key-toggle-all",
            "redis-open-console",
            "redis-key-more",
        ] {
            let button = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("{selector} 应渲染"));
            assert_inside(toolbar, button, selector);
        }

        if width == 180.0 {
            let more = cx.debug_bounds("redis-key-more").expect("更多按钮应渲染");
            assert!(
                more.origin.y > search.origin.y,
                "最小树宽度应让操作按钮换到搜索框下方：search={search:?}, more={more:?}"
            );
        }
    }
}

#[gpui_kit::test]
fn tree_feedback_distinguishes_incomplete_and_empty_results(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| KeyTreePanel::new(mock_service(), window, cx));
        panel_entity = Some(panel.clone());
        gpui_kit::component::Root::new(panel, window, cx)
    });
    let panel = panel_entity.expect("Key tree panel");
    for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(320.0), px(640.0)));
        for selector in [
            "redis-tree-disconnected",
            "redis-tree-not-loaded",
            "redis-tree-search-pending",
            "redis-tree-scanning",
            "redis-tree-resource-limited",
            "redis-tree-paused",
            "redis-tree-empty",
            "redis-tree-no-match",
        ] {
            let paused = selector == "redis-tree-paused";
            panel.update(cx, |panel, cx| {
                panel.config = (selector != "redis-tree-disconnected").then(mock_config);
                panel.has_loaded = matches!(
                    selector,
                    "redis-tree-resource-limited"
                        | "redis-tree-paused"
                        | "redis-tree-empty"
                        | "redis-tree-no-match"
                );
                panel.search_pending = selector == "redis-tree-search-pending";
                panel.loading = selector == "redis-tree-scanning";
                panel.resource_limited = selector == "redis-tree-resource-limited";
                panel.truncated = paused;
                panel.resume_cursor = paused.then_some(42);
                panel.query = if selector == "redis-tree-no-match" {
                    "test".into()
                } else {
                    String::new()
                };
                cx.notify();
            });
            cx.run_until_parked();
            let viewport = cx
                .debug_bounds("redis-tree-feedback-scroll")
                .expect("feedback");
            let notice = cx.debug_bounds(selector).expect("current notice");
            assert_inside(viewport, notice, selector);
            assert_eq!(
                cx.debug_bounds("redis-tree-empty").is_some(),
                selector == "redis-tree-empty"
            );
            assert_eq!(cx.debug_bounds("redis-key-load-more").is_some(), paused);
        }
    }
}

#[gpui_kit::test]
fn tree_scan_failure_keeps_rows_and_resume_action_visible(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            let mut panel = KeyTreePanel::new(mock_service(), window, cx);
            panel.config = Some(mock_config());
            panel.has_loaded = true;
            panel.keys = vec![KeyMeta::bare("retained")];
            panel.selected = Some("retained".into());
            panel.rebuild_tree();
            panel
        });
        panel_entity = Some(panel.clone());
        gpui_kit::component::Root::new(panel, window, cx)
    });
    let panel = panel_entity.expect("Key tree panel");
    let error = "模拟扫描失败，请检查当前连接与服务状态。\n".repeat(120);
    for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(320.0), px(640.0)));
        panel.update(cx, |panel, cx| {
            panel.error = Some(error.clone());
            panel.truncated = true;
            panel.resume_cursor = Some(42);
            cx.notify();
        });
        cx.run_until_parked();
        let viewport = cx
            .debug_bounds("redis-tree-feedback-scroll")
            .expect("error viewport");
        let notice = cx.debug_bounds("redis-tree-error").expect("error notice");
        let footer = cx.debug_bounds("redis-tree-status-bar").expect("footer");
        let resume = cx
            .debug_bounds("redis-key-load-more")
            .expect("resume button");
        let row = cx.debug_bounds("redis-tree-row-0").expect("retained row");
        assert!(notice.size.height > viewport.size.height);
        assert!(viewport.bottom() <= row.origin.y);
        assert_inside(footer, resume, "resume button");
        cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
        let scrolled = cx.debug_bounds("redis-tree-error").expect("scrolled error");
        assert!(scrolled.origin.y < notice.origin.y);
        assert_eq!(cx.debug_bounds("redis-key-load-more"), Some(resume));
        assert_eq!(cx.debug_bounds("redis-tree-row-0"), Some(row));
        panel.read_with(cx, |panel, _| {
            assert_eq!(panel.error.as_deref(), Some(error.as_str()));
        });

        // The mock SCAN fails; retry must still preserve the cursor and retained key.
        let generation = panel.read_with(cx, |panel, _| panel.scan_generation);
        cx.simulate_click(resume.center(), Modifiers::default());
        cx.run_until_parked();
        panel.read_with(cx, |panel, _| {
            assert_ne!(panel.scan_generation, generation);
            assert!(panel.error.is_some());
            assert_eq!(panel.resume_cursor, Some(42));
            assert_eq!(panel.keys.len(), 1);
            assert_eq!(panel.selected.as_deref(), Some("retained"));
        });
        assert!(cx.debug_bounds("redis-tree-row-0").is_some());
        assert!(cx.debug_bounds("redis-tree-error").is_some());
        panel.update(cx, |panel, cx| {
            panel.error = None;
            panel.truncated = false;
            panel.resume_cursor = None;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("redis-tree-error").is_none());
    }
}
