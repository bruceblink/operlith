use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px, size,
};
use operlith_app::ConnectionService;
use operlith_domain::entities::{ConnectionConfig, ConnectionId, QueryRecord};
use operlith_domain::error::Result;
use operlith_domain::traits::Storage;

use super::{
    ClosedQueryDraft, MAX_CLOSED_QUERY_DRAFTS, QueryPanel, active_index_after_close,
    push_closed_draft,
};
use crate::sql_completion::SchemaCache;
use crate::views::result_panel::ResultState;

/// Test host that renders the query panel together with the component dialog layer.
struct HistoryDialogTestHost {
    panel: Entity<QueryPanel>,
}

impl Render for HistoryDialogTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().child(self.panel.clone())
    }
}

#[derive(Default)]
struct NoopStorage {
    history: Vec<QueryRecord>,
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
        connection_id: Option<&ConnectionId>,
        limit: usize,
    ) -> Result<Vec<QueryRecord>> {
        Ok(self
            .history
            .iter()
            .filter(|record| {
                connection_id
                    .map(|connection_id| record.connection_id == *connection_id)
                    .unwrap_or(true)
            })
            .take(limit)
            .cloned()
            .collect())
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

#[test]
fn closing_tab_left_of_active_preserves_the_same_logical_tab() {
    assert_eq!(active_index_after_close(1, 0, 2), 0);
}

#[test]
fn closing_active_last_tab_activates_new_last_tab() {
    assert_eq!(active_index_after_close(2, 2, 2), 1);
}

#[test]
fn closing_tab_right_of_active_keeps_index() {
    assert_eq!(active_index_after_close(0, 2, 2), 0);
}

#[test]
fn closed_draft_stack_is_bounded_and_reopens_newest_first() {
    let mut stack = Vec::new();
    for index in 0..=MAX_CLOSED_QUERY_DRAFTS {
        push_closed_draft(
            &mut stack,
            ClosedQueryDraft {
                title: format!("查询 {index}"),
                text: format!("SELECT {index}").into(),
                context: None,
            },
        );
    }

    assert_eq!(stack.len(), MAX_CLOSED_QUERY_DRAFTS);
    assert_eq!(
        stack.first().map(|draft| draft.title.as_str()),
        Some("查询 1")
    );
    assert_eq!(stack.pop().map(|draft| draft.title), Some("查询 10".into()));
}

/// 三种窗口下 SQL 查询工具栏都要保留标签区和操作区。
#[gpui_kit::test]
fn editor_toolbar_keeps_actions_visible_in_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage::default()),
    ));
    let schema_cache = SchemaCache::new_shared();
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            QueryPanel::new(
                service,
                schema_cache,
                operlith_ui::ResultMemoryBudget::default(),
                window,
                cx,
            )
        });
        panel_entity = Some(panel.clone());
        gpui_kit::component::Root::new(panel, window, cx)
    });
    let panel = panel_entity.expect("SQL 查询面板应创建");

    cx.update(|window, app| {
        panel.update(app, |panel, cx| {
            for _ in 0..6 {
                assert!(panel.add_tab(window, cx));
            }
            assert!(panel.toggle_editor(cx));
        });
    });

    for width in [360.0, 1024.0, 1440.0] {
        cx.simulate_resize(size(px(width), px(480.0)));
        panel.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let toolbar = cx
            .debug_bounds("sql-editor-toolbar")
            .expect("SQL 查询工具栏应渲染");
        let actions = cx
            .debug_bounds("sql-editor-actions")
            .expect("SQL 查询操作区应渲染");

        assert!(toolbar.right() <= px(width), "工具栏不能越出窗口");
        assert!(actions.size.width > px(0.0), "操作区不能被压缩为零宽");
        assert!(actions.right() <= toolbar.right(), "操作区不能越出工具栏");
        assert!(
            actions.bottom() <= toolbar.bottom(),
            "操作区不能被工具栏裁掉"
        );
    }
}

/// The Query Console context row keeps the active connection and Schema visible without
/// displacing the scrollable query-tab strip at the supported workbench widths.
#[gpui_kit::test]
fn query_context_bar_keeps_schema_inside_supported_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage::default()),
    ));
    let schema_cache = SchemaCache::new_shared();
    schema_cache.write().all_schemas = vec!["analytics".into(), "public".into()];
    let connection = ConnectionConfig::new_mysql(
        "非常长的分析数据库连接名称，用于上下文条省略测试",
        "db.internal.example",
        3306,
        "operlith",
    );
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            QueryPanel::new(
                service,
                schema_cache,
                operlith_ui::ResultMemoryBudget::default(),
                window,
                cx,
            )
        });
        panel_entity = Some(panel.clone());
        gpui_kit::component::Root::new(panel, window, cx)
    });
    let panel = panel_entity.expect("查询面板应创建");

    cx.update(|window, app| {
        panel.update(app, |panel, cx| {
            panel.set_connection(Some(connection), window, cx);
            panel.set_active_schema(Some("analytics".into()), window, cx);
            panel.toggle_editor(cx);
        });
    });
    cx.run_until_parked();

    for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
        cx.simulate_resize(size(px(width), px(height)));
        panel.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let bar = cx
            .debug_bounds("query-context-bar")
            .expect("查询上下文条应渲染");
        let title = cx
            .debug_bounds("query-workspace-page-title")
            .expect("查询工作区页面标题应渲染");
        let schema_group = cx
            .debug_bounds("query-context-schema-group")
            .expect("Schema 上下文应渲染");
        let schema = cx
            .debug_bounds("query-context-schema")
            .expect("Schema 下拉入口应渲染");
        assert!(bar.right() <= px(width), "查询上下文条不能越出窗口");
        assert!(
            bar.bottom() - bar.origin.y <= px(operlith_ui::WORKBENCH_TOOLBAR_HEIGHT),
            "查询上下文条高度必须遵守共享工具栏令牌"
        );
        assert!(
            title.right() <= bar.right() && title.bottom() <= bar.bottom(),
            "查询工作区标题不能越出上下文条"
        );
        assert!(
            schema_group.right() <= bar.right(),
            "Schema 组不能越出父容器"
        );
        assert!(schema.right() <= bar.right(), "Schema 入口不能越出父容器");
        assert!(
            schema.bottom() <= bar.bottom(),
            "Schema 入口不能被上下文条裁掉"
        );
    }
}

/// Narrow sessions expose a tree toggle without taking horizontal space from the query surface.
#[gpui_kit::test]
fn compact_session_toolbar_only_appears_below_the_session_breakpoint(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage::default()),
    ));
    let schema_cache = SchemaCache::new_shared();
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            QueryPanel::new(
                service,
                schema_cache,
                operlith_ui::ResultMemoryBudget::default(),
                window,
                cx,
            )
        });
        panel_entity = Some(panel.clone());
        gpui_kit::component::Root::new(panel, window, cx)
    });
    let panel = panel_entity.expect("SQL 查询面板应创建");

    for (width, compact) in [(360.0, true), (1024.0, false)] {
        cx.simulate_resize(size(px(width), px(480.0)));
        panel.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        let toolbar = cx.debug_bounds("compact-session-toolbar");
        assert_eq!(toolbar.is_some(), compact, "窄窗口对象树切换栏状态不匹配");
        if let Some(toolbar) = toolbar {
            let button = cx
                .debug_bounds("open-table-tree")
                .expect("窄窗口应提供数据库对象入口");
            assert!(button.origin.x >= toolbar.origin.x);
            assert!(button.right() <= toolbar.right());
            assert!(button.bottom() <= toolbar.bottom());
        }
    }
}

/// 查询历史弹框应在三种窗口宽度内保留搜索、标题和列表区域。
#[gpui_kit::test]
fn history_dialog_stays_inside_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let connection = ConnectionConfig::new_mysql("历史测试连接", "127.0.0.1", 3306, "root");
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage {
            history: (0..=200)
                .map(|index| {
                    QueryRecord::new_failed(
                        connection.id.clone(),
                        "历史测试连接",
                        format!(
                            "SELECT * FROM a_very_long_history_table WHERE payload LIKE '%narrow-window-{index}%'"
                        ),
                        "模拟失败：历史记录详情用于窄窗口布局验证",
                    )
                })
                .collect(),
        }),
    ));
    let schema_cache = SchemaCache::new_shared();
    let mut panel_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| {
            QueryPanel::new(
                service,
                schema_cache,
                operlith_ui::ResultMemoryBudget::default(),
                window,
                cx,
            )
        });
        panel_entity = Some(panel.clone());
        let host = cx.new(|_| HistoryDialogTestHost {
            panel: panel.clone(),
        });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let panel = panel_entity.expect("SQL 查询面板应创建");

    cx.update(|window, app| {
        panel.update(app, |panel, cx| {
            panel.set_connection(Some(connection), window, cx);
        });
    });
    cx.run_until_parked();

    for (width, height) in [(360.0, 620.0), (1024.0, 620.0), (1440.0, 620.0)] {
        cx.simulate_resize(size(px(width), px(height)));
        panel.update_in(cx, |panel, window, cx| {
            panel.open_history_dialog(window, cx);
        });
        cx.run_until_parked();

        let list = cx
            .debug_bounds("sql-history-list")
            .expect("SQL 查询历史列表应渲染");
        let toolbar = cx
            .debug_bounds("sql-history-toolbar")
            .expect("SQL 查询历史工具栏应渲染");
        let title = cx
            .debug_bounds("sql-history-dialog-title")
            .expect("SQL 查询历史标题应渲染");
        let row = cx
            .debug_bounds("sql-history-row-0")
            .expect("SQL 查询历史记录行应渲染");
        let actions = cx
            .debug_bounds("sql-history-actions-0")
            .expect("SQL 查询历史操作组应渲染");
        let toolbar_children = [
            (
                "搜索区",
                cx.debug_bounds("sql-history-search")
                    .expect("SQL 查询历史搜索区应渲染"),
            ),
            (
                "数量",
                cx.debug_bounds("sql-history-count")
                    .expect("SQL 查询历史数量提示应渲染"),
            ),
            (
                "状态提示",
                cx.debug_bounds("sql-history-warning")
                    .expect("SQL 查询历史状态提示应渲染"),
            ),
            (
                "清空按钮",
                cx.debug_bounds("sql-history-clear-all")
                    .expect("SQL 查询历史清空按钮应渲染"),
            ),
        ];
        assert!(list.size.width > px(0.0), "SQL 查询历史列表不能为零宽");
        assert!(list.right() <= px(width), "SQL 查询历史列表不能越出窗口");
        assert!(
            toolbar.right() <= list.right(),
            "SQL 查询历史工具栏不能越出列表"
        );
        assert!(title.right() <= px(width), "SQL 查询历史标题不能越出窗口");
        assert!(
            row.right() <= list.right(),
            "SQL 查询历史记录行不能越出列表"
        );
        assert!(actions.size.width > px(0.0), "SQL 查询历史操作组不能为零宽");
        assert!(
            actions.right() <= row.right(),
            "SQL 查询历史操作组不能越出记录行"
        );
        for (name, bounds) in &toolbar_children {
            assert!(bounds.size.width > px(0.0), "SQL 查询历史{name}不能为零宽");
            assert!(
                bounds.origin.x >= toolbar.origin.x,
                "SQL 查询历史{name}不能越出工具栏左侧"
            );
            assert!(
                bounds.right() <= toolbar.right(),
                "SQL 查询历史{name}不能越出工具栏右侧"
            );
            assert!(
                bounds.origin.y >= toolbar.origin.y,
                "SQL 查询历史{name}不能越出工具栏上侧"
            );
            assert!(
                bounds.bottom() <= toolbar.bottom(),
                "SQL 查询历史{name}不能被工具栏裁切"
            );
        }
        for (index, (left_name, left)) in toolbar_children.iter().enumerate() {
            for (right_name, right) in toolbar_children.iter().skip(index + 1) {
                let separated = left.right() <= right.origin.x
                    || right.right() <= left.origin.x
                    || left.bottom() <= right.origin.y
                    || right.bottom() <= left.origin.y;
                assert!(
                    separated,
                    "SQL 查询历史工具栏子项不能重叠：{left_name} / {right_name}"
                );
            }
        }
        assert!(
            list.bottom() <= px(height),
            "SQL 查询历史列表不能越出窗口底部"
        );

        cx.update(|window, app| window.close_dialog(app));
        cx.run_until_parked();
    }
}

/// Session disposal must invalidate every SQL tab independently without clearing terminal results.
#[gpui_kit::test]
fn cancel_pending_queries_invalidates_all_tabs_without_clearing_terminal_results(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(ConnectionService::new(
        HashMap::new(),
        Arc::new(NoopStorage::default()),
    ));
    let schema_cache = SchemaCache::new_shared();
    let (panel, cx) = cx.add_window_view(|window, cx| {
        QueryPanel::new(
            service,
            schema_cache,
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });

    cx.update(|window, app| {
        panel.update(app, |panel, cx| {
            assert!(panel.add_tab(window, cx));
            for (index, tab) in panel.tabs.iter().enumerate() {
                tab.update(cx, |tab, cx| {
                    tab.result.update(cx, |result, cx| {
                        result.set_state(ResultState::Error(format!("ready-{index}")), cx);
                    });
                    tab.running = true;
                    tab.run_seq = index as u64 + 1;
                });
            }
            panel.cancel_pending_queries(cx);
        });
    });
    let states = cx.update(|_, app| {
        panel
            .read(app)
            .tabs
            .iter()
            .map(|tab| {
                let tab = tab.read(app);
                (
                    tab.running,
                    tab.run_seq,
                    matches!(tab.result.read(app).state(), ResultState::Error(_)),
                )
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(states, vec![(false, 2, true), (false, 3, true)]);
}
