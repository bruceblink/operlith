mod compare;
mod ddl;
mod ddl_ops;
#[cfg(test)]
mod default_schema_tests;
mod group_row;
mod load;
mod locate;
mod menus;
mod metadata_ops;
mod metadata_sql;
mod navigation;
mod ops;
mod render;
#[cfg(test)]
pub(in crate::views) mod render_tests;
mod row;
mod rows;
mod section_icons;
mod server_objects;
#[cfg(test)]
mod server_objects_tests;
mod transfer_ops;
mod virtual_views;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::input::InputState;
use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, UniformListScrollHandle, Window};
use operlith_app::ConnectionService;
use operlith_domain::entities::{
    Column, ConnectionConfig, DriverKind, ForeignKey, Index, Schema, Trigger,
};
use operlith_ui::AsyncMutationGate;
use parking_lot::RwLock;
use tracing::error;

use self::{navigation::TableTreeFilter, row::TreeRowsCacheEntry};
use crate::sql_completion::{SchemaCache, is_system_schema};
use crate::views::connection_list::ConnectionListPanel;

const MAX_LOADED_SCHEMA_TABLES: usize = 64;
const MAX_EXPANDED_TABLE_COLUMNS: usize = 32;

pub(crate) fn jsonl_import_description(schema: &str, table: &str) -> String {
    format!(
        "选择 JSONL 写入 {schema}.{table}。缺列使用默认值，多余键忽略；仅导入数据，覆盖会清空表。"
    )
}

pub struct TableTreePanel {
    pub(super) service: Arc<ConnectionService>,
    pub(super) connection_list: Entity<ConnectionListPanel>,
    pub(super) connection: Option<ConnectionConfig>,
    pub(super) loading_schemas: bool,
    pub(super) schemas: Vec<Schema>,
    pub(super) error: Option<String>,
    /// 表缓存与展开状态分离。
    pub(super) expanded: HashMap<String, SchemaTables>,
    pub(super) open_schemas: HashSet<String>,
    /// 记录被用户收起的表/视图分组；未记录的分组默认展开。
    pub(super) collapsed_table_groups: HashSet<(String, bool)>,
    pub(super) full_search: Option<FullSearchProgress>,
    pub(super) full_search_generation: u64,
    /// 防止旧连接的异步结果回写。
    pub(super) metadata_generation: u64,
    pub(super) table_request_generation: u64,
    pub(super) column_request_generation: u64,
    pub(super) table_columns: HashMap<(String, String), TableColumns>,
    server_objects: server_objects::ServerObjectsState,
    virtual_views: virtual_views::VirtualViewsState,
    pub(super) selected: Option<(String, String)>,
    pub(super) show_system: bool,
    pub(super) search: gpui_kit::Entity<InputState>,
    /// 缓存小写搜索词。
    pub(super) search_query: String,
    pub(super) schema_cache: Arc<RwLock<SchemaCache>>,
    pub(super) editor_visible: bool,
    pub(super) active_schema: Option<String>,
    navigation_favorites: HashSet<navigation::TableNavigationRef>,
    recent_tables: Vec<navigation::TableNavigationRef>,
    pub(super) pending_navigation: Option<(String, String)>,
    table_filter: TableTreeFilter,
    pub(super) uniform_scroll: UniformListScrollHandle,
    tree_revision: u64,
    tree_rows_cache: RefCell<Option<TreeRowsCacheEntry>>,
    pub(super) pending_notification: Option<gpui_kit::component::notification::Notification>,
    /// 请求渲染层移除常驻 DDL 提示。
    pub(super) clear_ddl_notification: bool,
    /// 防止旧 DDL 回包解锁新连接。
    pub(super) ddl_gate: AsyncMutationGate,
    pub(super) transfer: operlith_ui::TransferState,
    pub(super) _subscriptions: Vec<gpui_kit::Subscription>,
}

#[derive(Default)]
pub(super) struct SchemaTables {
    pub(super) loading: bool,
    pub(super) tables: Vec<operlith_domain::entities::Table>,
    pub(super) error: Option<String>,
    pub(super) request_generation: u64,
}

#[derive(Clone, Copy)]
pub(super) struct FullSearchProgress {
    pub(super) completed: usize,
    pub(super) total: usize,
    pub(super) failed: usize,
    pub(super) generation: u64,
}

#[derive(Default)]
pub(super) struct TableColumns {
    pub(super) loading: bool,
    pub(super) columns: Vec<Column>,
    pub(super) indexes: Vec<Index>,
    pub(super) foreign_keys: Vec<ForeignKey>,
    pub(super) triggers: Vec<Trigger>,
    pub(super) sections: TableTreeSectionExpansion,
    pub(super) error: Option<String>,
    pub(super) request_generation: u64,
}

/// 表节点下元数据分组的展开状态；列始终直接显示，分组只控制其详情行。
#[derive(Clone, Copy)]
pub(super) struct TableTreeSectionExpansion {
    pub(super) keys: bool,
    pub(super) indexes: bool,
    pub(super) foreign_keys: bool,
    pub(super) triggers: bool,
}

impl Default for TableTreeSectionExpansion {
    fn default() -> Self {
        Self {
            keys: true,
            indexes: true,
            foreign_keys: true,
            triggers: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TableTreeSection {
    Keys,
    Indexes,
    ForeignKeys,
    Triggers,
}

// 集中传递表树构建所需的导航条件，保持筛选规则与元数据参数的边界清晰。
pub(super) struct TableTreeNavigation<'a> {
    table_filter: TableTreeFilter,
    connection_id: Option<&'a operlith_domain::entities::ConnectionId>,
    navigation_favorites: &'a HashSet<navigation::TableNavigationRef>,
    recent_tables: &'a [navigation::TableNavigationRef],
    collapsed_table_groups: &'a HashSet<(String, bool)>,
    server_objects: Option<&'a server_objects::ServerObjectsState>,
    virtual_views: Option<&'a virtual_views::VirtualViewsState>,
}

#[derive(Debug, Clone)]
pub enum TreeEvent {
    TableSelected {
        schema: String,
        table: String,
    },
    SchemaActivated {
        schema: String,
    },
    ShowCreateTable {
        schema: String,
        table: String,
        is_view: bool,
    },
    ShowSchemaDiagram {
        schema: String,
    },
    ShowTableProperties {
        schema: String,
        table: String,
        is_view: bool,
    },
    ModifyTable {
        schema: String,
        table: String,
    },
    ToggleSqlEditor,
    VirtualViewSelected {
        name: String,
    },
}

impl EventEmitter<TreeEvent> for TableTreePanel {}

impl TableTreePanel {
    pub fn health(&self) -> (bool, bool) {
        (self.loading_schemas, self.error.is_some())
    }

    pub fn new(
        service: Arc<ConnectionService>,
        schema_cache: Arc<RwLock<SchemaCache>>,
        connection_list: Entity<ConnectionListPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            operlith_ui::bounded_search_input(window, cx)
                .placeholder("搜索 schema / table")
                .clean_on_escape()
        });
        let subs = vec![
            // InputState::set_value 不触发 Change 事件。
            cx.observe(&search, |this: &mut Self, _, cx| {
                let query = this.search.read(cx).value().trim().to_lowercase();
                if query == this.search_query {
                    return;
                }
                this.search_query = query;
                // 非空搜索覆盖全库。
                this.ensure_search_coverage(cx);
                this.invalidate_tree_rows();
                cx.notify();
            }),
        ];

        let mut this = Self {
            service,
            connection_list,
            connection: None,
            loading_schemas: false,
            schemas: Vec::new(),
            error: None,
            expanded: HashMap::new(),
            open_schemas: HashSet::new(),
            collapsed_table_groups: HashSet::new(),
            full_search: None,
            full_search_generation: 0,
            metadata_generation: 0,
            table_request_generation: 0,
            column_request_generation: 0,
            table_columns: HashMap::new(),
            server_objects: server_objects::ServerObjectsState::default(),
            virtual_views: virtual_views::VirtualViewsState::default(),
            selected: None,
            show_system: false,
            search,
            search_query: String::new(),
            schema_cache,
            editor_visible: false,
            active_schema: None,
            navigation_favorites: HashSet::new(),
            recent_tables: Vec::new(),
            pending_navigation: None,
            table_filter: TableTreeFilter::All,
            uniform_scroll: UniformListScrollHandle::new(),
            tree_revision: 0,
            tree_rows_cache: RefCell::new(None),
            pending_notification: None,
            clear_ddl_notification: false,
            ddl_gate: AsyncMutationGate::default(),
            transfer: operlith_ui::TransferState::default(),
            _subscriptions: subs,
        };
        this.load_navigation_state(cx);
        this
    }

    pub fn set_editor_visible(&mut self, v: bool, cx: &mut Context<Self>) {
        if self.editor_visible != v {
            self.editor_visible = v;
            cx.notify();
        }
    }

    pub(super) fn current_filter(&self, _cx: &gpui_kit::App) -> String {
        self.search_query.clone()
    }

    pub(super) fn invalidate_tree_rows(&mut self) {
        self.tree_revision = self.tree_revision.wrapping_add(1);
        self.tree_rows_cache.get_mut().take();
    }

    pub(super) fn toggle_show_system(&mut self, cx: &mut Context<Self>) {
        self.show_system = !self.show_system;
        self.schema_cache.write().show_system = self.show_system;
        self.invalidate_tree_rows();
        cx.notify();
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.connection.is_none() {
            return;
        }
        self.cancel_full_search(cx);
        self.load_schemas(cx);
        self.load_server_objects(cx);
        self.load_virtual_views(cx);
    }

    /// 首次加载失败后重新激活会重试。
    pub fn ensure_loaded(&mut self, cx: &mut Context<Self>) {
        if self.connection.is_some() && self.schemas.is_empty() && !self.loading_schemas {
            self.load_schemas(cx);
        }
    }

    /// 重新读取已经加载的 schema，更新表空间等元数据并保留树状态。
    pub(crate) fn refresh_loaded_tables_for(&mut self, schema: &str, cx: &mut Context<Self>) {
        if self.expanded.contains_key(schema) {
            self.load_tables_for(schema.to_string(), cx);
        }
    }

    pub fn set_connection(&mut self, conn: Option<ConnectionConfig>, cx: &mut Context<Self>) {
        self.ddl_gate.reset();
        self.connection = conn;
        self.schemas.clear();
        self.expanded.clear();
        self.open_schemas.clear();
        self.collapsed_table_groups.clear();
        self.active_schema = None;
        self.cancel_full_search(cx);
        self.table_columns.clear();
        self.server_objects.reset_for_connection();
        self.virtual_views.reset_for_connection();
        self.selected = None;
        self.pending_navigation = None;
        self.error = None;
        self.invalidate_tree_rows();
        if self.connection.is_some() {
            self.load_schemas(cx);
            self.load_server_objects(cx);
            self.load_virtual_views(cx);
        } else {
            self.metadata_generation = self.metadata_generation.wrapping_add(1);
            self.loading_schemas = false;
            cx.notify();
        }
    }

    pub(super) fn load_schemas(&mut self, cx: &mut Context<Self>) {
        let Some(conn) = self.connection.clone() else {
            return;
        };
        self.metadata_generation = self.metadata_generation.wrapping_add(1);
        let metadata_generation = self.metadata_generation;
        self.loading_schemas = true;
        self.error = None;
        self.invalidate_tree_rows();
        cx.notify();

        let svc = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = svc.list_schemas(&conn).await;
            if let Err(error) = &result {
                error!(
                    operation = "sql_metadata_schemas",
                    connection_id = %conn.id,
                    driver = ?conn.driver,
                    connection = %conn.name,
                    error = %error,
                    "load schemas failed"
                );
            }
            let _ = this.update(cx, |this, cx| {
                let is_current = this.metadata_generation == metadata_generation
                    && this.connection.as_ref().map(|current| &current.id) == Some(&conn.id);
                if !is_current {
                    return;
                }
                this.loading_schemas = false;
                match result {
                    Ok(schemas) => {
                        // Re-read expanded schemas after replacing the top-level list while the
                        // old rows remain visible until each metadata request completes.
                        let mut schemas_to_refresh: Vec<String> = this
                            .open_schemas
                            .iter()
                            .filter(|name| schemas.iter().any(|schema| &schema.name == *name))
                            .cloned()
                            .collect();
                        retain_schema_tree_state(
                            &schemas,
                            &mut this.expanded,
                            &mut this.open_schemas,
                            &mut this.collapsed_table_groups,
                            &mut this.table_columns,
                            &mut this.selected,
                            &mut this.active_schema,
                        );
                        let names: Vec<String> = schemas.iter().map(|s| s.name.clone()).collect();
                        this.schema_cache.write().all_schemas = names;
                        this.schemas = schemas;
                        this.ensure_navigation_coverage(cx);
                        this.invalidate_tree_rows();
                        if let Some(default_name) = open_default_schema_if_needed(
                            &conn,
                            &this.schemas,
                            &mut this.active_schema,
                            &mut this.open_schemas,
                        ) {
                            if !schemas_to_refresh.iter().any(|name| name == &default_name) {
                                schemas_to_refresh.push(default_name.clone());
                            }
                            cx.emit(TreeEvent::SchemaActivated {
                                schema: default_name,
                            });
                        }
                        for schema in schemas_to_refresh {
                            this.load_tables_for(schema, cx);
                        }
                        this.start_pending_navigation(cx);
                    }
                    Err(e) => {
                        this.error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

// 刷新 schema 时只移除已经不存在的对象，保留展开、表结构和当前选择。
fn retain_schema_tree_state(
    schemas: &[Schema],
    expanded: &mut HashMap<String, SchemaTables>,
    open_schemas: &mut HashSet<String>,
    collapsed_table_groups: &mut HashSet<(String, bool)>,
    table_columns: &mut HashMap<(String, String), TableColumns>,
    selected: &mut Option<(String, String)>,
    active_schema: &mut Option<String>,
) {
    let available: HashSet<&str> = schemas.iter().map(|schema| schema.name.as_str()).collect();
    expanded.retain(|schema, _| available.contains(schema.as_str()));
    open_schemas.retain(|schema| available.contains(schema.as_str()));
    collapsed_table_groups.retain(|(schema, _)| available.contains(schema.as_str()));
    table_columns.retain(|(schema, _), _| available.contains(schema.as_str()));
    if selected
        .as_ref()
        .is_some_and(|(schema, _)| !available.contains(schema.as_str()))
    {
        *selected = None;
    }
    if active_schema
        .as_ref()
        .is_some_and(|schema| !available.contains(schema.as_str()))
    {
        *active_schema = None;
    }
}

fn show_fullscreen_schema_loading(schemas: &[Schema], loading: bool) -> bool {
    loading && schemas.is_empty()
}

fn show_fullscreen_schema_error(schemas: &[Schema], error: Option<&str>) -> bool {
    error.is_some() && schemas.is_empty()
}

/// PG：`public` > 首个非系统；MySQL：config.database > 首个非系统；Redis：None
fn pick_default_schema(conn: &ConnectionConfig, schemas: &[Schema]) -> Option<String> {
    let first_user_schema = || {
        schemas
            .iter()
            .find(|s| !is_system_schema(&s.name))
            .map(|s| s.name.clone())
    };
    match conn.driver {
        DriverKind::Postgres => {
            if schemas.iter().any(|s| s.name == "public") {
                Some("public".to_string())
            } else {
                first_user_schema()
            }
        }
        DriverKind::Mysql => {
            if let Some(db) = conn.database.as_deref().filter(|s| !s.is_empty())
                && schemas.iter().any(|s| s.name == db)
            {
                Some(db.to_string())
            } else {
                first_user_schema()
            }
        }
        DriverKind::Sqlite => first_user_schema(),
        DriverKind::Redis | DriverKind::Mongodb => None,
    }
}

/// 为新连接选择并展开一个默认数据库/Schema，返回需要首次加载表元数据的名称。
/// 已存在当前 Schema 时保留用户状态；只有连接切换后的空状态才会触发默认展开。
fn open_default_schema_if_needed(
    conn: &ConnectionConfig,
    schemas: &[Schema],
    active_schema: &mut Option<String>,
    open_schemas: &mut HashSet<String>,
) -> Option<String> {
    if active_schema.is_some() {
        return None;
    }
    let default_name = pick_default_schema(conn, schemas)?;
    *active_schema = Some(default_name.clone());
    open_schemas.insert(default_name.clone());
    Some(default_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use operlith_domain::entities::Table;

    fn schema(name: &str) -> Schema {
        Schema {
            name: name.to_string(),
            charset: None,
            collation: None,
        }
    }

    #[test]
    fn schema_refresh_preserves_existing_tree_state_and_selection() {
        let mut expanded = HashMap::from([
            (
                "public".to_string(),
                SchemaTables {
                    tables: vec![Table {
                        name: "users".to_string(),
                        schema: "public".to_string(),
                        comment: None,
                        is_view: false,
                        size_bytes: None,
                    }],
                    ..Default::default()
                },
            ),
            ("removed".to_string(), SchemaTables::default()),
        ]);
        let mut open_schemas = HashSet::from(["public".to_string(), "removed".to_string()]);
        let mut table_columns = HashMap::from([
            (
                ("public".to_string(), "users".to_string()),
                TableColumns::default(),
            ),
            (
                ("removed".to_string(), "stale".to_string()),
                TableColumns::default(),
            ),
        ]);
        let mut selected = Some(("public".to_string(), "users".to_string()));
        let mut active_schema = Some("public".to_string());

        retain_schema_tree_state(
            &[schema("public"), schema("archive")],
            &mut expanded,
            &mut open_schemas,
            &mut HashSet::new(),
            &mut table_columns,
            &mut selected,
            &mut active_schema,
        );

        assert!(expanded.contains_key("public"));
        assert!(!expanded.contains_key("removed"));
        assert_eq!(open_schemas, HashSet::from(["public".to_string()]));
        assert!(table_columns.contains_key(&("public".to_string(), "users".to_string())));
        assert_eq!(selected, Some(("public".to_string(), "users".to_string())));
        assert_eq!(active_schema.as_deref(), Some("public"));
    }

    #[test]
    fn schema_refresh_clears_selection_only_when_schema_disappears() {
        let mut selected = Some(("removed".to_string(), "users".to_string()));
        let mut active_schema = Some("removed".to_string());
        retain_schema_tree_state(
            &[schema("public")],
            &mut HashMap::new(),
            &mut HashSet::new(),
            &mut HashSet::new(),
            &mut HashMap::new(),
            &mut selected,
            &mut active_schema,
        );

        assert_eq!(selected, None);
        assert_eq!(active_schema, None);
    }
}
