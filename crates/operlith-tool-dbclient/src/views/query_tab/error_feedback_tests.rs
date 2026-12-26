//! SQL error feedback uses a bounded scrolling detail region and fixed actions.

use super::*;
use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase, point};

#[gpui_kit::test]
fn long_sql_error_scrolls_without_moving_retry_or_copy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "SQL error feedback",
            None,
            SchemaCache::new_shared(),
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    let message = "数据库查询失败，请检查当前连接和查询上下文。\n".repeat(180);
    for (mode, width, height) in [
        (operlith_ui::Mode::Light, 1024.0, 768.0),
        (operlith_ui::Mode::Dark, 1440.0, 900.0),
    ] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(width), px(height)));
        tab.update(cx, |tab, cx| {
            tab.result.update(cx, |panel, cx| {
                panel.set_state(ResultState::Error(message.clone()), cx);
            });
            cx.notify();
        });
        cx.run_until_parked();

        let error = cx.debug_bounds("sql-result-error").unwrap();
        let actions = cx.debug_bounds("sql-result-error-actions").unwrap();
        let retry = cx.debug_bounds("sql-result-retry").unwrap();
        let copy = cx.debug_bounds("sql-result-copy-error").unwrap();
        let viewport = cx.debug_bounds("sql-result-error-scroll").unwrap();
        let notice = cx.debug_bounds("sql-result-error-notice").unwrap();
        assert!(viewport.size.height > px(0.0));
        assert!(viewport.bottom() <= error.bottom());
        assert!(viewport.right() <= error.right());
        assert!(actions.bottom() <= viewport.origin.y);
        assert!(retry.bottom() <= actions.bottom());
        assert!(copy.bottom() <= actions.bottom());
        assert!(
            notice.size.height > viewport.size.height,
            "long error must exceed the bounded viewport"
        );

        cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
        let scrolled = cx.debug_bounds("sql-result-error-notice").unwrap();
        assert!(
            scrolled.origin.y < notice.origin.y,
            "error details must scroll"
        );
        assert_eq!(cx.debug_bounds("sql-result-retry").unwrap(), retry);
        assert_eq!(cx.debug_bounds("sql-result-copy-error").unwrap(), copy);
        tab.read_with(cx, |tab, cx| {
            assert!(matches!(
                tab.result.read(cx).state(),
                ResultState::Error(current) if current == &message
            ));
        });

        // Unmount the error viewport before the next theme/state.
        tab.update(cx, |tab, cx| {
            tab.result.update(cx, |panel, cx| {
                panel.set_state(ResultState::Running, cx);
            });
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("sql-result-error").is_none());
    }
}

#[gpui_kit::test]
fn sql_result_status_transitions_preserve_editor_and_hide_previous_notices(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "SQL result states",
            None,
            SchemaCache::new_shared(),
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });
    tab.update_in(cx, |tab, window, cx| {
        tab.editor.update(cx, |editor, cx| {
            editor.set_value("SELECT 1".to_string(), window, cx);
        });
    });
    let selectors = [
        "sql-result-empty",
        "sql-result-running",
        "sql-result-released",
    ];
    let reason = "旧结果已按 LRU 释放，以保持全部标签结果不超过 512 MiB；查询文本仍保留";
    for (mode, width, height) in [
        (operlith_ui::Mode::Light, 1024.0, 768.0),
        (operlith_ui::Mode::Dark, 1440.0, 900.0),
    ] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(width), px(height)));
        for (state, expected) in [
            (ResultState::Empty, selectors[0]),
            (ResultState::Running, selectors[1]),
            (ResultState::Released(reason.into()), selectors[2]),
            (ResultState::Empty, selectors[0]),
        ] {
            tab.update(cx, |tab, cx| {
                tab.result.update(cx, |panel, cx| {
                    panel.set_state(state, cx);
                });
                cx.notify();
            });
            cx.run_until_parked();
            let viewport = cx.debug_bounds("sql-result-state-viewport").unwrap();
            let notice = cx.debug_bounds(expected).unwrap();
            assert!(notice.origin.x >= viewport.origin.x);
            assert!(notice.right() <= viewport.right());
            assert!(notice.bottom() <= viewport.bottom());
            for absent in selectors.into_iter().filter(|&id| id != expected) {
                assert!(cx.debug_bounds(absent).is_none());
            }
            assert!(cx.debug_bounds("sql-result-error").is_none());
            assert!(cx.debug_bounds("sql-result-retry").is_none());
            tab.read_with(cx, |tab, cx| {
                assert_eq!(tab.editor.read(cx).value().to_string(), "SELECT 1");
                if expected == selectors[2] {
                    assert!(matches!(
                        tab.result.read(cx).state(),
                        ResultState::Released(message) if message == reason
                    ));
                }
            });
        }
    }
}
