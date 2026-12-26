use std::sync::Arc;

use gpui_kit::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, point, px, size};
use operlith_app::MongoService;
use operlith_domain::entities::{ConnectionConfig, ConnectionId, QueryRecord, QueryRecordId};
use operlith_domain::error::Result;
use operlith_domain::traits::Storage;

use super::{MongoQueryTab, find_command_template};

#[derive(Default)]
pub(in crate::views) struct NoopStorage;

#[async_trait::async_trait]
impl Storage for NoopStorage {
    async fn list_connections(&self) -> Result<Vec<ConnectionConfig>> {
        Ok(Vec::new())
    }

    async fn get_connection(&self, _id: &ConnectionId) -> Result<Option<ConnectionConfig>> {
        Ok(None)
    }

    async fn save_connection(&self, _config: &ConnectionConfig) -> Result<()> {
        Ok(())
    }

    async fn delete_connection(&self, _id: &ConnectionId) -> Result<()> {
        Ok(())
    }

    async fn append_history(&self, _record: &QueryRecord) -> Result<()> {
        Ok(())
    }

    async fn list_history(
        &self,
        _connection_id: Option<&ConnectionId>,
        _limit: usize,
    ) -> Result<Vec<QueryRecord>> {
        Ok(Vec::new())
    }

    async fn delete_history(&self, _id: &QueryRecordId) -> Result<()> {
        Ok(())
    }

    async fn clear_history(&self, _connection_id: Option<&ConnectionId>) -> Result<()> {
        Ok(())
    }

    async fn get_preference(&self, _key: &str) -> Result<Option<String>> {
        Ok(None)
    }

    async fn set_preference(&self, _key: &str, _value: &str) -> Result<()> {
        Ok(())
    }
}

#[test]
fn collection_template_escapes_json_string_characters() {
    let template = find_command_template("quotes\"and\\slashes");
    let parsed: serde_json::Value = serde_json::from_str(&template).unwrap();
    assert_eq!(parsed["find"], "quotes\"and\\slashes");
    assert_eq!(parsed["sort"]["_id"], 1);
    assert!(parsed.get("limit").is_none());
}

/// 命令失败时，重试按钮和错误文本在窄窗口内保持可见，并重新走编辑器解析流程。
#[gpui_kit::test]
fn mongo_failure_retry_stays_inside_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(MongoService::new(
        Arc::new(operlith_infra_mongodb::MongoDriver::new()),
        Arc::new(NoopStorage),
    ));
    let config = ConnectionConfig::new_mongodb("失败重试连接", "127.0.0.1", 27017);
    let (tab, cx) = cx.add_window_view(|window, cx| {
        MongoQueryTab::new(
            service,
            config,
            Some("admin".to_string()),
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    tab.update_in(cx, |tab, window, cx| {
        tab.editor.update(cx, |editor, cx| {
            editor.set_value("{".to_string(), window, cx);
        });
        tab.result.update(cx, |result, cx| {
            result.set_error("MongoDB 连接暂时不可用，请检查连接后重试".into(), cx);
        });
    });

    for width in [360.0, 1024.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(480.0)));
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let error = cx
            .debug_bounds("mongo-result-error")
            .expect("MongoDB 错误区域应渲染");
        let retry = cx
            .debug_bounds("mongo-result-retry")
            .expect("MongoDB 错误区域应提供重试按钮");
        assert!(error.right() <= px(width), "错误区域不能越出窗口");
        assert!(retry.right() <= error.right(), "重试按钮不能越出错误区域");
        assert!(
            retry.bottom() <= error.bottom(),
            "重试按钮不能被错误区域裁掉"
        );
    }

    let retry = cx
        .debug_bounds("mongo-result-retry")
        .expect("MongoDB 错误区域应提供重试按钮");
    cx.simulate_click(retry.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(tab.read_with(cx, |tab, cx| {
        tab.result
            .read(cx)
            .error
            .as_deref()
            .is_some_and(|message| message.starts_with("JSON 解析失败："))
    }));
}

#[gpui_kit::test]
fn mongo_result_feedback_scrolls_and_keeps_retry_visible(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(MongoService::new(
        Arc::new(operlith_infra_mongodb::MongoDriver::new()),
        Arc::new(NoopStorage),
    ));
    let config = ConnectionConfig::new_mongodb("状态反馈", "127.0.0.1", 27017);
    let (tab, cx) = cx.add_window_view(|window, cx| {
        MongoQueryTab::new(
            service,
            config,
            Some("admin".to_string()),
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });
    let message = "模拟 MongoDB 查询失败，请检查当前连接与命令。\n".repeat(180);
    for (mode, width, height) in [
        (operlith_ui::Mode::Light, 1024.0, 768.0),
        (operlith_ui::Mode::Dark, 1440.0, 900.0),
    ] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(width), px(height)));
        tab.update_in(cx, |tab, window, cx| {
            tab.editor.update(cx, |editor, cx| {
                editor.set_value("{".to_string(), window, cx);
            });
            tab.result.update(cx, |result, cx| {
                result.set_running(cx);
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("mongo-result-running").is_some());
        assert!(cx.debug_bounds("mongo-result-error").is_none());

        tab.update(cx, |tab, cx| {
            tab.result.update(cx, |result, cx| {
                result.set_error(message.clone(), cx);
            });
            cx.notify();
        });
        cx.run_until_parked();
        let error = cx.debug_bounds("mongo-result-error").unwrap();
        let retry = cx.debug_bounds("mongo-result-retry").unwrap();
        let viewport = cx.debug_bounds("mongo-result-error-scroll").unwrap();
        let notice = cx.debug_bounds("mongo-result-error-notice").unwrap();
        assert!(viewport.size.height > px(0.0));
        assert!(viewport.bottom() <= error.bottom());
        assert!(viewport.right() <= error.right());
        assert!(retry.bottom() <= viewport.origin.y);
        assert!(notice.size.height > viewport.size.height);
        assert!(cx.debug_bounds("mongo-result-running").is_none());

        cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
        let scrolled = cx.debug_bounds("mongo-result-error-notice").unwrap();
        assert!(scrolled.origin.y < notice.origin.y);
        assert_eq!(cx.debug_bounds("mongo-result-retry").unwrap(), retry);
        tab.read_with(cx, |tab, cx| {
            assert_eq!(tab.result.read(cx).error.as_deref(), Some(message.as_str()));
            assert_eq!(tab.editor.read(cx).value().to_string(), "{");
        });

        // Invalid JSON must take the real retry/parse path without a server connection.
        cx.simulate_click(retry.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(tab.read_with(cx, |tab, cx| {
            tab.result
                .read(cx)
                .error
                .as_deref()
                .is_some_and(|message| message.starts_with("JSON 解析失败："))
        }));

        tab.update(cx, |tab, cx| {
            tab.result.update(cx, |result, cx| {
                result.restore_idle(None, cx);
            });
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("mongo-result-empty").is_some());
        assert!(cx.debug_bounds("mongo-result-error").is_none());
    }
}
