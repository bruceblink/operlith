use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Instant;

use gpui_kit::{Modifiers, TestAppContext, px, size};
use operlith_app::ConnectionService;
use operlith_domain::entities::{
    ConnectionConfig, ConnectionId, QueryRecord, QueryResult, Row, TransactionId, Value,
};
use operlith_domain::error::Result;
use operlith_domain::traits::Storage;

use super::{
    QueryResultTarget, QueryTab, ResultState, TransactionSavepoint, TransactionSession,
    metadata_refresh_schema,
};
use crate::sql_completion::SchemaCache;

struct NoopStorage;

#[path = "filter_layout_tests.rs"]
mod filter_layout_tests;

#[path = "toolbar_layout_tests.rs"]
mod toolbar_layout_tests;

#[path = "row_filter_reset_tests.rs"]
mod row_filter_reset_tests;

#[path = "error_feedback_tests.rs"]
mod error_feedback_tests;

#[cfg(unix)]
#[path = "sqlite_permission_feedback_tests.rs"]
mod sqlite_permission_feedback_tests;

#[test]
fn metadata_refresh_prefers_active_schema_and_ignores_empty_names() {
    assert_eq!(
        metadata_refresh_schema(Some("ship-db"), Some("fallback")),
        Some("ship-db".to_string())
    );
    assert_eq!(
        metadata_refresh_schema(Some("  "), Some("fallback")),
        Some("fallback".to_string())
    );
    assert_eq!(metadata_refresh_schema(None, Some("  ")), None);
}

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

    async fn delete_history(&self, _id: &operlith_domain::entities::QueryRecordId) -> Result<()> {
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

/// Context invalidation must release the UI wait state without deleting a completed result.
#[gpui_kit::test]
fn invalidating_query_context_discards_running_state_but_keeps_ready_result(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "查询 1",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    tab.update(cx, |tab, cx| {
        let result = QueryResult {
            columns: vec!["id".into()],
            column_types: vec!["BIGINT".into()],
            rows: vec![Row {
                values: vec![Value::Int(1)],
            }],
            affected_rows: 0,
            elapsed_ms: 1,
            warnings: Vec::new(),
            truncated: false,
        };
        tab.result.update(cx, |panel, cx| {
            panel.set_state(ResultState::Ok(Arc::new(result)), cx);
        });
        tab.plan_result.update(cx, |panel, cx| {
            panel.set_state(ResultState::Error("执行计划失败".into()), cx);
        });
        tab.set_plan_visible(true, cx);
        assert!(tab.show_plan);
        assert!(matches!(
            tab.active_result().read(cx).state(),
            ResultState::Error(_)
        ));
        tab.set_plan_visible(false, cx);
        assert!(!tab.show_plan);
    });

    tab.update(cx, |tab, cx| {
        tab.running = true;
        tab.run_seq = 7;
        tab.count_seq = 3;
        tab.count_cancel_handle = Some(Arc::new(AtomicU64::new(0)));
        tab.running_target = Some(QueryResultTarget::Data);
        tab.query_start = Some(Instant::now());
        tab.invalidate_query_context(cx);

        assert!(!tab.running);
        assert!(tab.current_task.is_none());
        assert!(tab.count_cancel_handle.is_none());
        assert!(tab.running_target.is_none());
        assert!(tab.query_start.is_none());
        assert!(tab.run_seq != 7 && tab.count_seq != 3);
        assert!(matches!(tab.result.read(cx).state(), ResultState::Ok(_)));

        tab.running = true;
        tab.result.update(cx, |panel, cx| {
            panel.set_state(ResultState::Running, cx);
        });
        tab.invalidate_query_context(cx);
        assert!(matches!(tab.result.read(cx).state(), ResultState::Empty));
    });
}

/// The plan tab must render independently even when the data result already exists.
#[gpui_kit::test]
fn plan_result_tabs_render_without_replacing_data_panel(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "查询 1",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    tab.update(cx, |tab, cx| {
        tab.result.update(cx, |panel, cx| {
            panel.set_state(ResultState::Error("数据结果".into()), cx)
        });
        tab.plan_result.update(cx, |panel, cx| {
            panel.set_state(ResultState::Error("执行计划".into()), cx);
        });
        tab.set_plan_visible(true, cx);
    });
    tab.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("sql-result-view-tabs").is_some(),
        "SQL query tab should expose data/plan result tabs"
    );
    tab.read_with(cx, |tab, cx| {
        assert!(tab.show_plan);
        assert!(matches!(tab.result.read(cx).state(), ResultState::Error(_)));
        assert!(matches!(
            tab.active_result().read(cx).state(),
            ResultState::Error(_)
        ));
    });
}

/// Narrow result toolbars must keep both filter inputs and the run action reachable.
#[gpui_kit::test]
fn result_toolbar_keeps_filters_and_run_action_inside_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "查询 1",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    for width in [360.0, 1024.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(480.0)));
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let toolbar = cx
            .debug_bounds("sql-result-toolbar")
            .expect("SQL 结果工具栏应渲染");
        let filters = cx
            .debug_bounds("sql-result-filter-group")
            .expect("SQL 结果筛选区应渲染");
        let order_by = cx
            .debug_bounds("sql-order-by")
            .expect("SQL ORDER BY 入口应渲染");
        let ddl = cx.debug_bounds("sql-ddl").expect("SQL DDL 入口应渲染");
        let export = cx
            .debug_bounds("export-btn")
            .expect("结果导出格式入口应渲染");
        let run = cx
            .debug_bounds("sql-run-query")
            .expect("SQL 运行按钮应渲染");

        assert!(
            filters.size.width >= px(180.0),
            "窄窗口下筛选区应保留可输入宽度：filters={filters:?}, toolbar={toolbar:?}"
        );
        assert!(filters.right() <= toolbar.right(), "筛选区不能越出工具栏");
        assert!(
            order_by.right() <= toolbar.right(),
            "ORDER BY 入口不能越出工具栏"
        );
        assert!(ddl.right() <= toolbar.right(), "DDL 入口不能越出工具栏");
        assert!(
            export.right() <= toolbar.right(),
            "结果导出格式入口不能越出工具栏"
        );
        assert!(run.right() <= toolbar.right(), "运行按钮不能越出工具栏");
    }
}

/// 活动事务的提交、回滚和保存点操作必须在窄结果工具栏内继续可见。
#[gpui_kit::test]
fn active_transaction_controls_wrap_inside_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "事务工具栏",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    tab.update(cx, |tab, cx| {
        tab.transaction = Some(TransactionSession {
            id: TransactionId::default(),
            dirty: true,
            savepoints: vec![TransactionSavepoint {
                name: "operlith_sp_1".into(),
                dirty: true,
            }],
            next_savepoint: 2,
        });
        cx.notify();
    });

    for width in [360.0, 1024.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(480.0)));
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let toolbar = cx
            .debug_bounds("sql-result-toolbar")
            .expect("SQL 结果工具栏应渲染");
        let group = cx
            .debug_bounds("sql-transaction-group")
            .expect("事务操作组应渲染");
        let controls = cx
            .debug_bounds("sql-transaction-controls")
            .expect("事务控制区应渲染");
        let mode = cx
            .debug_bounds("sql-transaction-mode")
            .expect("事务模式入口应渲染");
        let ddl = cx.debug_bounds("sql-ddl").expect("DDL 入口应渲染");
        if width < 720.0 {
            assert!(
                group.size.width >= toolbar.size.width - px(32.0),
                "窄窗口事务组应占满工具栏可用宽度：group={group:?}, toolbar={toolbar:?}"
            );
        } else {
            assert!(
                group.size.width < toolbar.size.width - px(32.0),
                "桌面窗口事务组不应强制占满整行：group={group:?}, toolbar={toolbar:?}"
            );
        }
        assert!(
            group.origin.x >= toolbar.origin.x
                && group.right() <= toolbar.right()
                && group.origin.y >= toolbar.origin.y
                && group.bottom() <= toolbar.bottom(),
            "事务操作组不能越出结果工具栏：group={group:?}, toolbar={toolbar:?}"
        );
        assert!(
            controls.origin.x >= group.origin.x
                && controls.right() <= group.right()
                && controls.origin.y >= group.origin.y
                && controls.bottom() <= group.bottom(),
            "事务控制区不能越出事务操作组：controls={controls:?}, group={group:?}"
        );
        assert!(
            mode.origin.x >= group.origin.x
                && mode.right() <= group.right()
                && mode.origin.y >= group.origin.y
                && mode.bottom() <= group.bottom(),
            "事务模式入口不能越出事务操作组：mode={mode:?}, group={group:?}"
        );
        assert!(
            ddl.origin.x >= group.origin.x
                && ddl.right() <= group.right()
                && ddl.origin.y >= group.origin.y
                && ddl.bottom() <= group.bottom(),
            "DDL 入口不能越出事务操作组：ddl={ddl:?}, group={group:?}"
        );
        for selector in [
            "transaction-commit",
            "transaction-rollback",
            "transaction-savepoint-create",
            "transaction-savepoint-rollback",
            "transaction-savepoint-release",
        ] {
            let button = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("应渲染事务按钮 {selector}"));
            assert!(
                button.origin.x >= controls.origin.x
                    // Flex allocation may round a shared edge by a sub-pixel on narrow layouts.
                    && button.right() <= controls.right() + px(1.0)
                    && button.origin.y >= controls.origin.y
                    && button.bottom() <= controls.bottom() + px(1.0),
                "事务按钮不能越出控制区：selector={selector}, button={button:?}, controls={controls:?}"
            );
        }
    }
}

/// 未开启事务时的开始事务入口也必须留在窄结果工具栏内。
#[gpui_kit::test]
fn inactive_transaction_control_wraps_inside_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "未开启事务工具栏",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    for width in [360.0, 1024.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(480.0)));
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let toolbar = cx
            .debug_bounds("sql-result-toolbar")
            .expect("SQL 结果工具栏应渲染");
        let group = cx
            .debug_bounds("sql-transaction-group")
            .expect("事务操作组应渲染");
        let controls = cx
            .debug_bounds("sql-transaction-controls")
            .expect("事务控制区应渲染");
        let begin = cx
            .debug_bounds("transaction-begin")
            .expect("应渲染开始事务按钮");
        let mode = cx
            .debug_bounds("sql-transaction-mode")
            .expect("事务模式入口应渲染");
        let ddl = cx.debug_bounds("sql-ddl").expect("DDL 入口应渲染");

        assert!(
            group.origin.x >= toolbar.origin.x
                && group.right() <= toolbar.right()
                && group.origin.y >= toolbar.origin.y
                && group.bottom() <= toolbar.bottom(),
            "事务操作组不能越出结果工具栏：group={group:?}, toolbar={toolbar:?}"
        );
        assert!(
            controls.origin.x >= group.origin.x
                && controls.right() <= group.right()
                && controls.origin.y >= group.origin.y
                && controls.bottom() <= group.bottom(),
            "事务控制区不能越出事务操作组：controls={controls:?}, group={group:?}"
        );
        assert!(
            mode.origin.x >= group.origin.x
                && mode.right() <= group.right()
                && mode.origin.y >= group.origin.y
                && mode.bottom() <= group.bottom(),
            "事务模式入口不能越出事务操作组：mode={mode:?}, group={group:?}"
        );
        assert!(
            ddl.origin.x >= group.origin.x
                && ddl.right() <= group.right()
                && ddl.origin.y >= group.origin.y
                && ddl.bottom() <= group.bottom(),
            "DDL 入口不能越出事务操作组：ddl={ddl:?}, group={group:?}"
        );
        assert!(
            begin.origin.x >= controls.origin.x
                && begin.right() <= controls.right()
                && begin.origin.y >= controls.origin.y
                && begin.bottom() <= controls.bottom(),
            "开始事务按钮不能越出控制区：begin={begin:?}, controls={controls:?}"
        );
    }
}

/// 查询失败时，重试按钮和长错误文本在窄窗口内保持可见，并重新走当前编辑器内容。
#[gpui_kit::test]
fn sql_failure_retry_stays_inside_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "查询失败重试",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    tab.update_in(cx, |tab, window, cx| {
        tab.editor.update(cx, |editor, cx| {
            editor.set_value("SELECT 1".to_string(), window, cx);
        });
        tab.result.update(cx, |result, cx| {
            result.set_state(
                ResultState::Error(
                    "数据库连接暂时不可用，请检查网络、凭据和当前连接上下文后重试".into(),
                ),
                cx,
            );
        });
        cx.notify();
    });

    for width in [360.0, 1024.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(480.0)));
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let error = cx
            .debug_bounds("sql-result-error")
            .expect("SQL 错误区域应渲染");
        let retry = cx
            .debug_bounds("sql-result-retry")
            .expect("SQL 错误区域应提供重试按钮");
        assert!(error.right() <= px(width), "错误区域不能越出窗口");
        assert!(retry.right() <= error.right(), "重试按钮不能越出错误区域");
        assert!(
            retry.bottom() <= error.bottom(),
            "重试按钮不能被错误区域裁掉"
        );
    }

    let retry = cx
        .debug_bounds("sql-result-retry")
        .expect("SQL 错误区域应提供重试按钮");
    cx.simulate_click(retry.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(matches!(
        tab.read_with(cx, |tab, cx| tab.result.read(cx).state().clone()),
        ResultState::Error(message) if message == "尚未选择连接"
    ));
}

/// A failed transaction operation must have a distinct status from normal auto-commit mode.
#[gpui_kit::test]
fn transaction_failure_status_is_explicit(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "查询 1",
            None,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    tab.update(cx, |tab, _cx| {
        assert_eq!(tab.transaction_label(), "Tx: Auto");
        tab.transaction_error = Some("事务语句失败".into());
        assert_eq!(tab.transaction_label(), "Tx: Error");
        tab.transaction_busy = true;
        assert_eq!(tab.transaction_label(), "Tx: Processing");
    });
}

/// A plan request owns only the plan panel; normal requests own the data panel.
#[test]
fn query_result_target_matches_request_kind() {
    assert_eq!(
        QueryResultTarget::from_plan_request(None),
        QueryResultTarget::Data
    );
    assert_eq!(
        QueryResultTarget::from_plan_request(Some(1)),
        QueryResultTarget::Plan
    );
}
