use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme, WindowExt as _, h_flex,
    notification::Notification,
    resizable::{ResizableState, h_resizable, resizable_panel},
};
use gpui_kit::{
    Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    div, prelude::*, px,
};
use operlith_app::ConnectionService;
use operlith_domain::entities::{ConnectionConfig, DriverKind};
use parking_lot::RwLock;
use tracing::{info, warn};

use crate::sql_completion::{SchemaCache, is_system_schema};
use crate::views::connection_list::ConnectionListPanel;
use crate::views::is_compact_session_width;
use crate::views::query_panel::{QueryPanel, QueryPanelEvent};
use crate::views::schema_diagram::SchemaDiagramPanel;
use crate::views::table_properties::{TablePropertiesDialog, TablePropertiesEvent};
use crate::views::table_tree::{TableTreePanel, TreeEvent};

mod object_dialog;
#[cfg(test)]
#[path = "connection_session/object_dialog_tests.rs"]
mod object_dialog_tests;

/// 元数据缓存刷新间隔，用于同步外部结构变更。
const CACHE_TTL: Duration = Duration::from_secs(60);

pub struct ConnectionSession {
    config: ConnectionConfig,
    tree: Entity<TableTreePanel>,
    queries: Entity<QueryPanel>,
    table_properties_dialog: Option<Entity<TablePropertiesDialog>>,
    resize_state: Entity<ResizableState>,
    object_dialog_open: bool,
    /// 隐藏编辑器后承接焦点，保证快捷键仍在焦点链中。
    focus_handle: FocusHandle,
    /// 持有补全缓存，查询标签通过 `Arc` 共享。
    _schema_cache: Arc<RwLock<SchemaCache>>,
    _subscriptions: Vec<Subscription>,
    /// 当前表属性弹窗的事件订阅；关闭后立即释放，避免重复打开时累积订阅。
    table_properties_subscription: Option<Subscription>,
}

impl ConnectionSession {
    pub fn new(
        config: ConnectionConfig,
        service: Arc<ConnectionService>,
        result_memory: operlith_ui::ResultMemoryBudget,
        connection_list: Entity<ConnectionListPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let schema_cache = SchemaCache::new_shared();
        schema_cache.write().default_schema = config.database.clone();

        let tree_connection_list = connection_list.clone();
        let tree = cx.new(|cx| {
            TableTreePanel::new(
                service.clone(),
                schema_cache.clone(),
                tree_connection_list,
                window,
                cx,
            )
        });
        let queries = cx.new(|cx| {
            QueryPanel::new(
                service.clone(),
                schema_cache.clone(),
                result_memory,
                window,
                cx,
            )
        });
        queries.update(cx, |queries, query_cx| {
            queries.set_connection_list(Some(connection_list), query_cx);
        });

        let conn_for_tree = config.clone();
        tree.update(cx, |t, cx| t.set_connection(Some(conn_for_tree), cx));
        let conn_for_q = config.clone();
        queries.update(cx, |q, cx| q.set_connection(Some(conn_for_q), window, cx));

        Self::warm_schema_cache(service.clone(), config.clone(), schema_cache.clone(), cx);
        Self::start_cache_ttl(service.clone(), config.clone(), schema_cache.clone(), cx);

        let mut subs = Vec::new();

        let queries_clone = queries.clone();
        let service_for_virtual_view = service.clone();
        let config_for_virtual_view = config.clone();
        let driver_kind = config.driver;
        let connection_id = config.id.clone();
        subs.push(cx.subscribe_in(
            &tree,
            window,
            move |this: &mut Self, _, e: &TreeEvent, window, cx| match e {
                TreeEvent::TableSelected { schema, table } => {
                    this.close_object_dialog(window, cx);
                    info!(
                        operation = "sql_table_query_open",
                        connection_id = %connection_id,
                        driver = ?driver_kind,
                        schema = %schema,
                        table = %table,
                        "table query opened"
                    );
                    // LIMIT 交给查询层注入，保留裸查询的分页资格。
                    let qschema = driver_kind.quote_identifier(schema);
                    let qtable = driver_kind.quote_identifier(table);
                    let sql = format!("SELECT * FROM {qschema}.{qtable};");
                    let target = Some((schema.clone(), table.clone()));
                    queries_clone.update(cx, |q, cx| {
                        q.set_active_schema_with_callback(
                            Some(schema.clone()),
                            window,
                            cx,
                            move |q, window, cx| {
                                q.prefill_active_sql_and_run_with_target(sql, target, window, cx);
                            },
                        );
                    });
                }
                TreeEvent::SchemaActivated { schema } => {
                    info!(
                        operation = "sql_schema_activate",
                        connection_id = %connection_id,
                        driver = ?driver_kind,
                        schema = %schema,
                        "schema activated"
                    );
                    let _ = queries_clone.update(cx, |q, cx| {
                        q.set_active_schema(Some(schema.clone()), window, cx)
                    });
                }
                TreeEvent::ShowCreateTable {
                    schema,
                    table,
                    is_view,
                } => {
                    this.close_object_dialog(window, cx);
                    info!(
                        operation = "sql_show_create",
                        connection_id = %connection_id,
                        driver = ?driver_kind,
                        schema = %schema,
                        table = %table,
                        is_view,
                        "show create"
                    );
                    let sql = operlith_domain::entities::build_ddl_query(
                        driver_kind,
                        schema,
                        table,
                        *is_view,
                    );
                    queries_clone.update(cx, |q, cx| {
                        q.open_in_new_tab_and_run(sql, window, cx);
                    });
                }
                TreeEvent::ShowSchemaDiagram { schema } => {
                    this.open_schema_diagram(schema.clone(), window, cx);
                }
                TreeEvent::ShowTableProperties {
                    schema,
                    table,
                    is_view,
                } => {
                    this.close_object_dialog(window, cx);
                    this.open_table_properties(schema.clone(), table.clone(), *is_view, window, cx);
                }
                TreeEvent::ModifyTable { schema, table } => {
                    this.tree.update(cx, |tree, cx| {
                        tree.open_modify_table_dialog(schema.clone(), table.clone(), window, cx);
                    });
                }
                TreeEvent::ToggleSqlEditor => {
                    this.close_object_dialog(window, cx);
                    this.toggle_sql_editor(window, cx);
                }
                TreeEvent::VirtualViewSelected { name } => {
                    let result =
                        service_for_virtual_view.virtual_view_query(&config_for_virtual_view, name);
                    match result {
                        Ok(query) => {
                            this.close_object_dialog(window, cx);
                            queries_clone.update(cx, |q, cx| {
                                q.open_in_new_tab_and_run(query.sql, window, cx);
                            });
                        }
                        Err(error) => {
                            operlith_ui::push_responsive_notification(
                                window,
                                Notification::error(format!("无法打开虚拟视图：{error}"))
                                    .autohide(true),
                                cx,
                            );
                        }
                    }
                }
            },
        ));

        let resize_state = cx.new(|_| ResizableState::default());
        let tree_for_import = tree.clone();
        let tree_for_metadata = tree.clone();
        subs.push(cx.subscribe_in(
            &queries,
            window,
            move |this: &mut Self, _, e: &QueryPanelEvent, window, cx| match e {
                QueryPanelEvent::OpenTableTree => {
                    this.open_object_dialog(window, cx);
                }
                QueryPanelEvent::TableMetadataChanged { schema } => {
                    tree_for_metadata.update(cx, |tree, cx| {
                        tree.refresh_loaded_tables_for(schema, cx);
                    });
                }
                QueryPanelEvent::ShowTableDdl {
                    schema,
                    table,
                    is_view,
                } => {
                    this.open_table_properties(schema.clone(), table.clone(), *is_view, window, cx);
                }
                QueryPanelEvent::LocateTableRequested { schema, table } => {
                    info!(
                        operation = "sql_table_navigation",
                        connection_id = %this.config.id,
                        driver = ?this.config.driver,
                        schema = %schema,
                        table = %table,
                        "table navigation requested"
                    );
                    this.open_object_dialog(window, cx);
                    this.tree.update(cx, |tree, cx| {
                        tree.locate_table(schema.clone(), table.clone(), window, cx);
                    });
                }
                QueryPanelEvent::TableImportRequested {
                    schema,
                    table,
                    policy,
                    files,
                } => {
                    tree_for_import.update(cx, |tree, cx| {
                        tree.import_table_from_files(
                            schema.clone(),
                            table.clone(),
                            *policy,
                            files.clone(),
                            cx,
                        );
                    });
                }
            },
        ));

        let focus_handle = cx.focus_handle();

        Self {
            config,
            tree,
            queries,
            table_properties_dialog: None,
            resize_state,
            object_dialog_open: false,
            focus_handle,
            _schema_cache: schema_cache,
            _subscriptions: subs,
            table_properties_subscription: None,
        }
    }

    /// 切换编辑器并保持快捷键焦点链。
    fn toggle_sql_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.queries.update(cx, |q, cx| q.toggle_editor(cx));
        info!(
            operation = "sql_editor_toggle",
            connection_id = %self.config.id,
            driver = ?self.config.driver,
            visible,
            "toggle sql editor"
        );
        self.tree
            .update(cx, |t, cx| t.set_editor_visible(visible, cx));
        if visible {
            self.queries
                .update(cx, |q, cx| q.focus_active_editor(window, cx));
        } else {
            window.focus(&self.focus_handle, cx);
        }
    }

    fn warm_schema_cache(
        service: Arc<ConnectionService>,
        config: ConnectionConfig,
        cache: Arc<RwLock<SchemaCache>>,
        cx: &mut Context<Self>,
    ) {
        cx.background_spawn(async move {
            warm_once(&service, &config, &cache).await;
        })
        .detach();
    }

    /// 会话销毁后停止周期刷新。
    fn start_cache_ttl(
        service: Arc<ConnectionService>,
        config: ConnectionConfig,
        cache: Arc<RwLock<SchemaCache>>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CACHE_TTL).await;
                if this.update(cx, |_, _| ()).is_err() {
                    break;
                }
                warm_once(&service, &config, &cache).await;
            }
        })
        .detach();
    }

    pub fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    pub fn health(&self, cx: &gpui_kit::App) -> (bool, bool) {
        self.tree.read(cx).health()
    }

    pub fn title(&self) -> &str {
        &self.config.name
    }

    pub fn kind_label(&self) -> &'static str {
        match self.config.driver {
            DriverKind::Mysql => "MySQL",
            DriverKind::Postgres => "PostgreSQL",
            DriverKind::Sqlite => "SQLite",
            DriverKind::Redis => "Redis",
            DriverKind::Mongodb => "MongoDB",
        }
    }

    pub fn ensure_loaded(&self, cx: &mut Context<Self>) {
        self.tree.update(cx, |t, cx| t.ensure_loaded(cx));
    }

    pub fn set_result_active(&self, active: bool, cx: &mut Context<Self>) {
        self.queries
            .update(cx, |queries, cx| queries.set_session_active(active, cx));
    }

    /// Invalidates pending SQL requests before the session entity is replaced or dropped.
    pub(crate) fn cancel_pending_queries(&self, cx: &mut Context<Self>) {
        self.queries
            .update(cx, |queries, cx| queries.cancel_pending_queries(cx));
    }

    /// 激活标签时把焦点放回当前可交互区域。
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.queries.read(cx).is_editor_visible() {
            self.queries
                .update(cx, |q, cx| q.focus_active_editor(window, cx));
        } else {
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    /// Opens a read-only relationship preview built from the current SQL metadata.
    fn open_schema_diagram(&mut self, schema: String, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.tree.read(cx).service.clone();
        let panel = cx.new(|cx| {
            SchemaDiagramPanel::new(service, self.config.clone(), schema.clone(), window, cx)
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let panel = panel.clone();
            dialog
                .title(format!("Schema Diagram · {schema}"))
                .width(operlith_ui::responsive_dialog_width(window, 1240.0))
                .max_h(operlith_ui::responsive_dialog_max_height(window))
                .margin_top(operlith_ui::responsive_dialog_top(window))
                .content(move |content, _, _| content.child(panel.clone()))
        });
    }

    fn open_table_properties(
        &mut self,
        schema: String,
        table: String,
        is_view: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let service = self.tree.read(cx).service.clone();
        let panel = cx.new(|cx| {
            TablePropertiesDialog::new(
                service,
                self.config.clone(),
                schema.clone(),
                table.clone(),
                is_view,
                cx,
            )
        });
        let subscription = cx.subscribe_in(
            &panel,
            window,
            move |this: &mut Self, _, event: &TablePropertiesEvent, window, cx| {
                if matches!(event, TablePropertiesEvent::CloseRequested) {
                    this.table_properties_dialog = None;
                    this.table_properties_subscription = None;
                    this.focus(window, cx);
                    cx.notify();
                }
            },
        );
        self.table_properties_subscription = Some(subscription);
        self.table_properties_dialog = Some(panel.clone());
        panel.update(cx, |panel, cx| panel.focus(window, cx));
        cx.notify();
    }
}

impl Render for ConnectionSession {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let viewport_width = f32::from(window.viewport_size().width);
        let query_workbench = div()
            .debug_selector(|| "database-workbench-query-workbench".into())
            .size_full()
            .min_w_0()
            .child(self.queries.clone());
        // 放大窗口时保留已打开的对话框，关闭后再恢复桌面对象树。
        // 同一个对象树实体不能同时挂载在两个位置。
        let session_content = if is_compact_session_width(viewport_width) || self.object_dialog_open
        {
            query_workbench.into_any_element()
        } else {
            div()
                .debug_selector(|| "database-workbench".into())
                .size_full()
                .min_w_0()
                .child(
                    h_resizable("session-resize")
                        .with_state(&self.resize_state)
                        .child(
                            resizable_panel()
                                .size(px(operlith_ui::initial_navigation_width(viewport_width)))
                                .size_range(
                                    px(operlith_ui::WORKBENCH_NAV_MIN_WIDTH)
                                        ..px(operlith_ui::WORKBENCH_NAV_MAX_WIDTH),
                                )
                                .child(
                                    div()
                                        .debug_selector(|| {
                                            "database-workbench-object-explorer".into()
                                        })
                                        .size_full()
                                        .border_r_1()
                                        .border_color(theme.border)
                                        .child(self.tree.clone()),
                                ),
                        )
                        .child(resizable_panel().child(query_workbench)),
                )
                .into_any_element()
        };

        h_flex()
            .size_full()
            .relative()
            .track_focus(&self.focus_handle)
            .bg(theme.background)
            .on_action(
                cx.listener(|this, _: &crate::actions::ToggleSqlEditor, window, cx| {
                    this.toggle_sql_editor(window, cx);
                }),
            )
            .child(session_content)
            .when_some(self.table_properties_dialog.clone(), |view, dialog| {
                view.child(dialog)
            })
    }
}

async fn warm_once(
    service: &ConnectionService,
    config: &ConnectionConfig,
    cache: &Arc<RwLock<SchemaCache>>,
) {
    let target_schema = if let Some(db) = &config.database {
        Some(db.clone())
    } else {
        match service.list_schemas(config).await {
            Ok(schemas) => {
                let preferred = (config.driver == DriverKind::Postgres)
                    .then(|| {
                        schemas
                            .iter()
                            .find(|schema| schema.name == "public")
                            .map(|schema| schema.name.clone())
                    })
                    .flatten();
                preferred.or_else(|| {
                    schemas
                        .into_iter()
                        .find(|schema| !is_system_schema(&schema.name))
                        .map(|schema| schema.name)
                })
            }
            Err(e) => {
                warn!(
                    operation = "sql_metadata_cache_warmup",
                    connection_id = %config.id,
                    driver = ?config.driver,
                    stage = "schemas",
                    error = %e,
                    "metadata cache warmup failed"
                );
                return;
            }
        }
    };
    let Some(schema) = target_schema else {
        return;
    };
    let generation = cache.write().begin_table_refresh(&schema);
    match service.list_tables(config, &schema).await {
        Ok(tables) => {
            let names = tables.iter().map(|table| table.name.clone()).collect();
            let views = tables
                .into_iter()
                .filter(|table| table.is_view)
                .map(|table| table.name)
                .collect();
            let refreshed =
                cache
                    .write()
                    .finish_table_refresh(schema.clone(), generation, names, views);
            if !refreshed {
                warn!(
                    operation = "sql_metadata_cache_warmup",
                    connection_id = %config.id,
                    driver = ?config.driver,
                    schema = %schema,
                    reason = "superseded_or_budget",
                    "metadata cache warmup discarded"
                );
                return;
            }
        }
        Err(e) => {
            cache.write().cancel_table_refresh(&schema, generation);
            warn!(
                operation = "sql_metadata_cache_warmup",
                connection_id = %config.id,
                driver = ?config.driver,
                schema = %schema,
                stage = "tables",
                error = %e,
                "metadata cache warmup failed"
            );
        }
    }
    info!(
        operation = "sql_metadata_cache_warmup",
        connection_id = %config.id,
        driver = ?config.driver,
        schema = %schema,
        schemas = cache.read().tables.len(),
        "schema cache refreshed"
    );
}
