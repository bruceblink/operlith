//! API 请求编辑器状态；具体布局和异步操作拆分到同目录文件。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, h_flex,
    input::{Editor, EditorState, Input, InputEvent, InputState, Textarea, TextareaState},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Render, ScrollHandle, Subscription, Window, div,
    prelude::*, px,
};
use operlith_app::{ApiService, new_api_cancellation};
use operlith_domain::entities::{
    ApiAssertionResult, ApiBody, ApiBodyMode, ApiCancellation, ApiCollection,
    ApiCollectionRunResult, ApiEnvironment, ApiExtractedVariable, ApiGrpcDescriptor,
    ApiGrpcDiscoverySpec, ApiGrpcServiceSummary, ApiHistoryRecord, ApiMultipartPart,
    ApiMultipartValue, ApiParameter, ApiProtocol, ApiRequestId, ApiRequestSpec,
    ApiResponseSnapshot, ApiResponseStatus, ApiWorkspace, GrpcRequestSpec, HttpRequestSpec,
};
use operlith_domain::error::{DomainError, Result};

#[path = "auth.rs"]
mod auth;
#[path = "context.rs"]
mod context;
#[path = "grpc_proto.rs"]
mod grpc_proto;
#[path = "history_operations.rs"]
mod history_operations;
#[path = "lifecycle.rs"]
mod lifecycle;
#[path = "operations.rs"]
mod operations;
#[path = "render.rs"]
mod render;
#[path = "render_body.rs"]
mod render_body;
#[path = "render_grpc.rs"]
mod render_grpc;
#[path = "render_helpers.rs"]
mod render_helpers;
#[path = "render_page_heading.rs"]
mod render_page_heading;
#[path = "request_editor.rs"]
mod request_editor;
#[path = "workspace.rs"]
mod workspace;
#[path = "workspace_save.rs"]
mod workspace_save;

pub(crate) use request_editor::request_from_view;

const FIELD_BYTES: usize = 64 * 1024;
/// API 页面外边距；拖动宽度计算也扣除此尺寸。
const API_PAGE_INSET: f32 = 16.0;
/// 工作台边框内侧留白；宽度计算另加 1px 外框。
const API_WORKBENCH_INSET: f32 = 1.0;
/// 保留原型请求集合栏的紧凑宽度，同时给长名称留出可滚动空间。
const API_SIDEBAR_WIDTH: f32 = 180.0;
const API_SIDEBAR_MIN_WIDTH: f32 = 180.0;
const API_SIDEBAR_MAX_WIDTH: f32 = 360.0;
const API_SIDEBAR_DIVIDER_WIDTH: f32 = 8.0;
const API_SIDEBAR_DIVIDER_LINE_WIDTH: f32 = 2.0;
const API_EDITOR_MIN_WIDTH: f32 = 520.0;
const API_REQUEST_PANE_MIN_WIDTH: f32 = 240.0;
const API_RESPONSE_MIN_WIDTH: f32 = 220.0;
const API_REQUEST_RESPONSE_DIVIDER_WIDTH: f32 = 8.0;
const API_REQUEST_RESPONSE_DIVIDER_LINE_WIDTH: f32 = 2.0;
/// 可用宽度低于此值时，gRPC 目标字段改用窄屏最小宽度。
const API_REQUEST_TARGET_COMPACT_BREAKPOINT: f32 = 560.0;
/// 短视口让工作台可以纵向滚动。
const API_COMPACT_HEIGHT: f32 = 700.0;
const API_COMPACT_CONTENT_HEIGHT: f32 = 520.0;
const API_RESPONSE_PREVIEW_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ApiCompactPane {
    #[default]
    Request,
    Response,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ApiResponseTab {
    #[default]
    Body,
    Headers,
    Timing,
    Assertions,
}

impl ApiResponseTab {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Body => 0,
            Self::Headers => 1,
            Self::Timing => 2,
            Self::Assertions => 3,
        }
    }

    pub(crate) fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Headers,
            2 => Self::Timing,
            3 => Self::Assertions,
            _ => Self::Body,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ApiRequestTab {
    Params,
    Headers,
    Auth,
    #[default]
    Body,
    Metadata,
    Advanced,
}

impl ApiRequestTab {
    pub(crate) fn index(self, protocol: ApiProtocol) -> usize {
        match (protocol, self) {
            (ApiProtocol::Http, Self::Params) => 0,
            (ApiProtocol::Http, Self::Headers) => 1,
            (ApiProtocol::Http, Self::Auth) => 2,
            (ApiProtocol::Http, Self::Body) => 3,
            (ApiProtocol::Http, Self::Advanced) => 4,
            (ApiProtocol::Http, Self::Metadata) => 4,
            (ApiProtocol::Grpc, Self::Body) => 0,
            (ApiProtocol::Grpc, Self::Metadata) => 1,
            (ApiProtocol::Grpc, Self::Auth) => 2,
            (ApiProtocol::Grpc, Self::Advanced) => 3,
            (ApiProtocol::Grpc, Self::Params | Self::Headers) => 0,
        }
    }

    pub(crate) fn from_index(index: usize, protocol: ApiProtocol) -> Self {
        match (protocol, index) {
            (ApiProtocol::Http, 0) => Self::Params,
            (ApiProtocol::Http, 1) => Self::Headers,
            (ApiProtocol::Http, 2) => Self::Auth,
            (ApiProtocol::Http, 4) => Self::Advanced,
            (ApiProtocol::Grpc, 1) => Self::Metadata,
            (ApiProtocol::Grpc, 2) => Self::Auth,
            (ApiProtocol::Grpc, 3) => Self::Advanced,
            _ => Self::Body,
        }
    }
}

/// API 工作区首次读取状态；失败前不允许把默认空工作区写回 Storage。
///
/// `NotStarted` 仅供没有接入应用服务的 headless 视图使用；有服务的视图从
/// `Loading` 转为 `Empty`、`Loaded` 或 `Failed`。用户重试时重新进入 `Loading`，
/// 每次请求用 generation 隔离迟到结果，避免旧读取覆盖新状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ApiWorkspaceLoadState {
    NotStarted,
    Loading,
    Empty,
    Loaded,
    HistoryFailed,
    Failed,
}

impl ApiWorkspaceLoadState {
    fn status_message(self) -> Option<&'static str> {
        match self {
            Self::NotStarted | Self::Loaded => None,
            Self::Loading => Some("正在读取 API 工作区…"),
            Self::Empty => Some("工作区尚为空；保存请求后会创建"),
            Self::HistoryFailed => Some("执行历史读取失败"),
            Self::Failed => Some("工作区读取失败；请重试"),
        }
    }

    fn save_block_message(self) -> Option<&'static str> {
        match self {
            Self::Loading => Some("本地 API 工作区仍在读取，请等待完成后再保存"),
            Self::Failed => Some("本地 API 工作区读取失败，请重试后再保存"),
            Self::NotStarted | Self::Empty | Self::Loaded | Self::HistoryFailed => None,
        }
    }

    /// Execution must wait for a trustworthy workspace identity. A history read failure is
    /// recoverable because the workspace itself has already been loaded and can own new history.
    fn execution_block_message(self) -> Option<&'static str> {
        match self {
            Self::Loading => Some("本地 API 工作区仍在读取，请等待完成后再执行请求"),
            Self::Failed => Some("本地 API 工作区读取失败，请重试后再执行请求"),
            Self::NotStarted | Self::Empty | Self::Loaded | Self::HistoryFailed => None,
        }
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ApiViewCallbackKind {
    Request,
    Collection,
    GrpcDiscovery,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ApiViewCallbackCompletion {
    pub(crate) kind: ApiViewCallbackKind,
    pub(crate) generation: u64,
    pub(crate) accepted: bool,
}

/// API 工作台编辑状态；输入值先保留在 GPUI 状态中，点击发送时才构造领域请求。
pub struct ApiView {
    pub(crate) service: Option<Arc<ApiService>>,
    pub(crate) protocol: ApiProtocol,
    pub(crate) request_tab: ApiRequestTab,
    pub(crate) active_request_id: Option<ApiRequestId>,
    /// 编辑器未覆盖的字段沿用打开时的请求；保存成功不移动此基线，避免重复删除隐藏项。
    pub(crate) request_baseline: Option<ApiRequestSpec>,
    pub(crate) request_search: Entity<InputState>,
    pub(crate) request_name: Entity<InputState>,
    pub(crate) http_method: Entity<InputState>,
    pub(crate) http_url: Entity<InputState>,
    pub(crate) http_query: Entity<TextareaState>,
    pub(crate) http_headers: Entity<TextareaState>,
    pub(crate) http_body: Entity<EditorState>,
    pub(crate) auth_editor: auth::ApiAuthEditor,
    pub(crate) http_body_mode: ApiBodyMode,
    pub(crate) http_body_content_type: String,
    pub(crate) tls_verify: Entity<InputState>,
    pub(crate) tls_ca_cert_path: Entity<InputState>,
    pub(crate) tls_client_cert_path: Entity<InputState>,
    pub(crate) tls_client_key_path: Entity<InputState>,
    pub(crate) proxy_url: Entity<InputState>,
    pub(crate) proxy_username: Entity<InputState>,
    pub(crate) proxy_password: Entity<InputState>,
    pub(crate) environment_variables: Entity<TextareaState>,
    pub(crate) environment_sensitive: Entity<TextareaState>,
    pub(crate) runtime_environment: ApiEnvironment,
    pub(crate) assertions: Entity<TextareaState>,
    pub(crate) response_variables: Entity<TextareaState>,
    pub(crate) grpc_endpoint: Entity<InputState>,
    pub(crate) grpc_service: Entity<InputState>,
    pub(crate) grpc_method: Entity<InputState>,
    pub(crate) grpc_metadata_name: Entity<InputState>,
    pub(crate) grpc_metadata_value: Entity<InputState>,
    pub(crate) grpc_message: Entity<EditorState>,
    pub(crate) grpc_descriptor: ApiGrpcDescriptor,
    pub(crate) grpc_services: Vec<ApiGrpcServiceSummary>,
    pub(crate) grpc_discovering: bool,
    pub(crate) grpc_discovery_generation: u64,
    pub(crate) grpc_discovery_cancelled: Option<ApiCancellation>,
    pub(crate) response: Option<ApiResponseSnapshot>,
    pub(crate) response_tab: ApiResponseTab,
    pub(crate) assertion_results: Vec<ApiAssertionResult>,
    pub(crate) extracted_variables: Vec<ApiExtractedVariable>,
    pub(crate) history: Vec<ApiHistoryRecord>,
    pub(crate) last_collection_run: Option<ApiCollectionRunResult>,
    pub(crate) workspace_load_state: ApiWorkspaceLoadState,
    pub(crate) workspace_load_generation: u64,
    pub(crate) loading: bool,
    pub(crate) saving: bool,
    pub(crate) clearing_history: bool,
    pub(crate) importing: bool,
    pub(crate) notice: Option<(String, bool)>,
    pub(crate) workspace: ApiWorkspace,
    pub(crate) request_generation: u64,
    pub(crate) cancelled: Option<Arc<AtomicBool>>,
    #[cfg(test)]
    pub(crate) callback_completion_sender: async_channel::Sender<ApiViewCallbackCompletion>,
    #[cfg(test)]
    pub(crate) callback_completion_receiver: async_channel::Receiver<ApiViewCallbackCompletion>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) layout_scroll: ScrollHandle,
    pub(crate) sidebar_scroll: ScrollHandle,
    pub(crate) sidebar_width: f32,
    compact_pane: ApiCompactPane,
    collection_dialog_open: bool,
    collection_button_focus: FocusHandle,
    pub(crate) sidebar_drag_start: Option<(Pixels, f32)>,
    pub(crate) request_pane_width: Option<f32>,
    pub(crate) request_response_drag_start: Option<(Pixels, f32)>,
    pub(crate) request_scroll: ScrollHandle,
    pub(crate) compact_height_layout: bool,
    pub(crate) response_scroll: ScrollHandle,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl ApiView {
    #[cfg(test)]
    pub(crate) fn notify_callback_completion(
        &self,
        kind: ApiViewCallbackKind,
        generation: u64,
        accepted: bool,
    ) {
        let _ = self
            .callback_completion_sender
            .try_send(ApiViewCallbackCompletion {
                kind,
                generation,
                accepted,
            });
    }

    fn request_execution_disabled(&self) -> bool {
        self.workspace_load_state
            .execution_block_message()
            .is_some()
            || self.loading
            || self.saving
            || self.importing
            || self.grpc_discovering
    }

    /// 创建没有运行时服务的视图，供 headless 布局和交互测试使用。
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::without_service(window, cx)
    }

    /// 创建接入应用服务的 API 工作台。
    pub fn with_service(
        service: Arc<ApiService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::without_service(window, cx);
        view.service = Some(service);
        view.load_saved_workspace(window, cx);
        view
    }

    pub(crate) fn without_service(window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(test)]
        let (callback_completion_sender, callback_completion_receiver) = async_channel::unbounded();
        let request_search = cx.new(|cx| {
            operlith_ui::bounded_search_input(window, cx).placeholder("搜索请求或 Collection")
        });
        cx.observe(&request_search, |_view, _, cx| cx.notify())
            .detach();
        Self {
            service: None,
            protocol: ApiProtocol::Http,
            request_tab: ApiRequestTab::Body,
            active_request_id: None,
            request_baseline: None,
            request_search,
            request_name: api_input(window, cx, "请求名称", "新请求"),
            http_method: api_input(window, cx, "GET / POST", "GET"),
            http_url: api_input(window, cx, "https://example.com", "{{base_url}}/json"),
            http_query: api_textarea_input(
                window,
                cx,
                "每行一个查询参数，例如 q=hello",
                "",
                None,
                3,
            ),
            http_headers: api_textarea_input(
                window,
                cx,
                "每行一个请求头，例如 Content-Type: application/json",
                "",
                None,
                5,
            ),
            http_body: api_editor_input(window, cx, "JSON 请求正文（可选）", "", Some("json"), 8),
            auth_editor: auth::ApiAuthEditor::new(window, cx),
            http_body_mode: ApiBodyMode::Text,
            http_body_content_type: "application/json".into(),
            tls_verify: api_input(window, cx, "full / ca / none", "full"),
            tls_ca_cert_path: api_input(window, cx, "CA 证书路径（可选）", ""),
            tls_client_cert_path: api_input(window, cx, "客户端证书路径（可选）", ""),
            tls_client_key_path: api_input(window, cx, "客户端密钥路径（可选）", ""),
            proxy_url: api_input(window, cx, "HTTP 代理 URL（可选）", ""),
            proxy_username: api_input(window, cx, "代理用户名（可选）", ""),
            proxy_password: api_input(window, cx, "代理密码（可选）", ""),
            environment_variables: api_textarea_input(
                window,
                cx,
                "每行一个变量，例如 base_url=http://127.0.0.1:18089",
                "base_url=http://127.0.0.1:18089",
                None,
                3,
            ),
            environment_sensitive: api_textarea_input(
                window,
                cx,
                "每行一个敏感变量名（可选）",
                "",
                None,
                2,
            ),
            runtime_environment: ApiEnvironment::new("local"),
            assertions: api_textarea_input(
                window,
                cx,
                "status=200、body=ok 或 json=$.ok:true",
                "",
                None,
                3,
            ),
            response_variables: api_textarea_input(
                window,
                cx,
                "name=json:$.token、name=header:X-Request-Id 或 secret name=...",
                "",
                None,
                4,
            ),
            grpc_endpoint: api_input(
                window,
                cx,
                "http://127.0.0.1:18090",
                "http://127.0.0.1:18090",
            ),
            grpc_service: api_input(window, cx, "package.Service", "api.docker.Echo"),
            grpc_method: api_input(window, cx, "Unary", "Unary"),
            grpc_metadata_name: api_input(window, cx, "Metadata name", "x-request"),
            grpc_metadata_value: api_input(window, cx, "Metadata value", "docker"),
            grpc_message: api_editor_input(
                window,
                cx,
                "Protobuf JSON；流式请求每行一个对象",
                r#"{"message":"hello"}"#,
                Some("json"),
                6,
            ),
            grpc_descriptor: ApiGrpcDescriptor::Reflection,
            grpc_services: Vec::new(),
            grpc_discovering: false,
            grpc_discovery_generation: 0,
            grpc_discovery_cancelled: None,
            response: None,
            response_tab: ApiResponseTab::Body,
            assertion_results: Vec::new(),
            extracted_variables: Vec::new(),
            history: Vec::new(),
            last_collection_run: None,
            workspace_load_state: ApiWorkspaceLoadState::NotStarted,
            workspace_load_generation: 0,
            loading: false,
            saving: false,
            clearing_history: false,
            importing: false,
            notice: None,
            workspace: ApiWorkspace::new("API Workspace"),
            request_generation: 0,
            cancelled: None,
            #[cfg(test)]
            callback_completion_sender,
            #[cfg(test)]
            callback_completion_receiver,
            focus_handle: cx.focus_handle(),
            layout_scroll: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            sidebar_width: API_SIDEBAR_WIDTH,
            compact_pane: ApiCompactPane::Request,
            collection_dialog_open: false,
            collection_button_focus: cx.focus_handle(),
            sidebar_drag_start: None,
            request_pane_width: None,
            request_response_drag_start: None,
            request_scroll: ScrollHandle::new(),
            compact_height_layout: false,
            response_scroll: ScrollHandle::new(),
            _subscriptions: Vec::new(),
        }
    }

    pub(crate) fn main_content_width(window: &Window) -> f32 {
        f32::from(window.viewport_size().width)
    }

    pub(crate) fn is_compact(window: &Window) -> bool {
        Self::main_content_width(window) <= operlith_ui::shell::SHELL_NARROW_BREAKPOINT
    }

    pub(crate) fn max_sidebar_width(window: &Window) -> f32 {
        let page_inset = 2.0 * (API_PAGE_INSET + API_WORKBENCH_INSET + 1.0);
        (Self::main_content_width(window)
            - page_inset
            - API_EDITOR_MIN_WIDTH
            - API_SIDEBAR_DIVIDER_WIDTH)
            .clamp(API_SIDEBAR_MIN_WIDTH, API_SIDEBAR_MAX_WIDTH)
    }

    pub(crate) fn workbench_width(&self, window: &Window) -> f32 {
        let page_inset = 2.0 * (API_PAGE_INSET + API_WORKBENCH_INSET + 1.0);
        (Self::main_content_width(window)
            - page_inset
            - self.sidebar_width
            - API_SIDEBAR_DIVIDER_WIDTH)
            .max(0.0)
    }

    pub(crate) fn max_request_pane_width(&self, window: &Window) -> f32 {
        (self.workbench_width(window) - API_REQUEST_RESPONSE_DIVIDER_WIDTH - API_RESPONSE_MIN_WIDTH)
            .max(API_REQUEST_PANE_MIN_WIDTH)
    }

    pub(crate) fn current_request_pane_width(&self, window: &Window) -> f32 {
        let available_width = self.workbench_width(window) - API_REQUEST_RESPONSE_DIVIDER_WIDTH;
        let default_width = (available_width * 0.45).clamp(
            API_REQUEST_PANE_MIN_WIDTH,
            self.max_request_pane_width(window),
        );
        self.request_pane_width.unwrap_or(default_width).clamp(
            API_REQUEST_PANE_MIN_WIDTH,
            self.max_request_pane_width(window),
        )
    }
}

impl Focusable for ApiView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ApiView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render::render(self, window, cx)
    }
}

fn api_input(
    window: &mut Window,
    cx: &mut Context<ApiView>,
    placeholder: &'static str,
    default: &str,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .validate(|value, _| value.len() <= FIELD_BYTES)
            .placeholder(placeholder)
            .default_value(default.to_string())
    })
}

fn api_textarea_input(
    window: &mut Window,
    cx: &mut Context<ApiView>,
    placeholder: &'static str,
    default: &str,
    _language: Option<&'static str>,
    rows: usize,
) -> Entity<TextareaState> {
    let state = cx.new(|cx| {
        TextareaState::new(window, cx)
            .placeholder(placeholder)
            .default_value(default.to_string())
            .rows(rows)
    });
    let state_for_event = state.clone();
    cx.subscribe_in(
        &state,
        window,
        move |_, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                let _ = operlith_ui::clamp_textarea_input_value(
                    &state_for_event,
                    FIELD_BYTES,
                    window,
                    cx,
                );
            }
        },
    )
    .detach();
    state
}

fn api_editor_input(
    window: &mut Window,
    cx: &mut Context<ApiView>,
    placeholder: &'static str,
    default: &str,
    language: Option<&'static str>,
    _rows: usize,
) -> Entity<EditorState> {
    let state = cx.new(|cx| {
        let mut state = EditorState::new(window, cx)
            .placeholder(placeholder)
            .default_value(default.to_string());
        if let Some(language) = language {
            state = state.language(language);
        }
        state
    });
    let state_for_event = state.clone();
    cx.subscribe_in(
        &state,
        window,
        move |_, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                let _ = operlith_ui::clamp_editor_input_value(
                    &state_for_event,
                    FIELD_BYTES,
                    window,
                    cx,
                );
            }
        },
    )
    .detach();
    state
}

pub(crate) fn input_value(field: &Entity<InputState>, cx: &App) -> String {
    field.read(cx).value().trim().to_string()
}

pub(crate) fn textarea_value(field: &Entity<TextareaState>, cx: &App) -> String {
    field.read(cx).value().trim().to_string()
}

pub(crate) fn editor_value(field: &Entity<EditorState>, cx: &App) -> String {
    field.read(cx).value().trim().to_string()
}

pub(crate) fn field<E: IntoElement>(label: &'static str, input: E) -> gpui_kit::Div {
    v_flex()
        .flex_1()
        .min_w(px(180.0))
        .gap(px(5.0))
        .child(
            div()
                .text_xs()
                .text_color(gpui_kit::hsla(0.0, 0.0, 0.5, 1.0))
                .child(label),
        )
        .child(div().w_full().min_w_0().child(input))
}

pub(crate) fn row() -> gpui_kit::Div {
    h_flex()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .items_end()
        .gap(px(10.0))
}

pub(crate) fn status_text(snapshot: &ApiResponseSnapshot) -> String {
    let status = match &snapshot.status {
        ApiResponseStatus::Http { code } => format!("HTTP {code}"),
        ApiResponseStatus::Grpc { code } => format!("gRPC {code}"),
        ApiResponseStatus::TransportError => "传输错误".into(),
    };
    format!(
        "{status} · {} ms · {} bytes",
        snapshot.elapsed_millis, snapshot.size_bytes
    )
}

pub(crate) fn body_preview(snapshot: &ApiResponseSnapshot) -> String {
    let (text, _) = response_body_text(snapshot);
    let mut preview = text
        .chars()
        .take(API_RESPONSE_PREVIEW_BYTES)
        .collect::<String>();
    if text.chars().count() > API_RESPONSE_PREVIEW_BYTES || snapshot.truncated {
        preview.push_str("\n…响应正文已限制显示");
    }
    preview
}

/// 将 JSON 正文格式化为可读文本；解析失败时返回原文，避免隐藏服务端实际响应。
fn response_body_text(snapshot: &ApiResponseSnapshot) -> (String, &'static str) {
    let raw = String::from_utf8_lossy(&snapshot.body);
    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(value) => serde_json::to_string_pretty(&value)
            .map(|text| (text, "JSON"))
            .unwrap_or_else(|_| (raw.into_owned(), "原文")),
        Err(_) => (raw.into_owned(), "原文"),
    }
}

pub(crate) fn body_format_label(snapshot: &ApiResponseSnapshot) -> &'static str {
    response_body_text(snapshot).1
}

/// 把用户输入的逐行 `Name: Value` 文本转换成领域层请求头。
pub(crate) fn parse_http_headers(value: &str) -> Result<Vec<ApiParameter>> {
    let mut headers = Vec::new();
    for (index, line) in value.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, header_value)) = line.split_once(':') else {
            return Err(DomainError::InvalidConfig(format!(
                "请求头第 {} 行必须使用 Name: Value 格式",
                index + 1
            )));
        };
        let name = name.trim();
        let header_value = header_value.trim();
        if name.is_empty() || header_value.is_empty() {
            return Err(DomainError::InvalidConfig(format!(
                "请求头第 {} 行的名称和值都不能为空",
                index + 1
            )));
        }
        headers.push(ApiParameter::new(name, header_value, false));
    }
    Ok(headers)
}

/// 把用户输入的逐行 `name=value` 文本转换成领域层查询参数。
pub(crate) fn parse_http_query(value: &str) -> Result<Vec<ApiParameter>> {
    let mut query = Vec::new();
    for (index, line) in value.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, query_value)) = line.split_once('=') else {
            return Err(DomainError::InvalidConfig(format!(
                "查询参数第 {} 行必须使用 name=value 格式",
                index + 1
            )));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err(DomainError::InvalidConfig(format!(
                "查询参数第 {} 行的名称不能为空",
                index + 1
            )));
        }
        query.push(ApiParameter::new(name, query_value.trim(), false));
    }
    Ok(query)
}

/// 解析 Multipart 编辑器的逐行格式：`text|字段|值[|secret]` 或
/// `file|字段|路径[|文件名|Content-Type]`。
pub(crate) fn parse_multipart_body(value: &str) -> Result<Vec<ApiMultipartPart>> {
    let mut parts = Vec::new();
    for (index, line) in value.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let fields = line.splitn(5, '|').collect::<Vec<_>>();
        let kind = fields.first().copied().unwrap_or_default().trim();
        let name = fields.get(1).copied().unwrap_or_default().trim();
        let value = fields.get(2).copied().unwrap_or_default().trim();
        if name.is_empty() || value.is_empty() {
            return Err(DomainError::InvalidConfig(format!(
                "Multipart 第 {line_number} 行必须包含类型、字段名称和值"
            )));
        }
        let part = match kind.to_ascii_lowercase().as_str() {
            "text" => {
                let sensitive = fields
                    .get(3)
                    .is_some_and(|flag| flag.trim().eq_ignore_ascii_case("secret"));
                ApiMultipartPart::text(name, value, sensitive)
            }
            "file" => {
                let file_name = fields
                    .get(3)
                    .map(|file_name| file_name.trim().to_string())
                    .filter(|file_name| !file_name.is_empty());
                let content_type = fields
                    .get(4)
                    .map(|content_type| content_type.trim().to_string())
                    .filter(|content_type| !content_type.is_empty());
                ApiMultipartPart::file(name, value, file_name, content_type)
            }
            _ => {
                return Err(DomainError::InvalidConfig(format!(
                    "Multipart 第 {line_number} 行类型必须是 text 或 file"
                )));
            }
        };
        parts.push(part);
    }
    if parts.is_empty() {
        return Err(DomainError::InvalidConfig(
            "Multipart 至少需要一个字段".into(),
        ));
    }
    Ok(parts)
}

pub(crate) fn format_multipart_body(parts: &[ApiMultipartPart]) -> String {
    parts
        .iter()
        .map(|part| match &part.value {
            ApiMultipartValue::Text { value } => format!(
                "text|{}|{}{}",
                part.name,
                value,
                if part.sensitive { "|secret" } else { "" }
            ),
            ApiMultipartValue::File { path, file_name } => format!(
                "file|{}|{}|{}|{}",
                part.name,
                path,
                file_name.as_deref().unwrap_or_default(),
                part.content_type.as_deref().unwrap_or_default()
            ),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
trait GrpcRequestMessage {
    fn with_message(self, message: String) -> Self;
}

#[cfg(test)]
impl GrpcRequestMessage for GrpcRequestSpec {
    fn with_message(mut self, message: String) -> Self {
        self.message = message;
        self
    }
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod body_tests;
#[cfg(test)]
#[path = "compact_workspace_tests.rs"]
mod compact_workspace_tests;
#[cfg(test)]
#[path = "view_docker_tests.rs"]
mod docker_tests;
#[cfg(test)]
#[path = "grpc_catalog_tests.rs"]
mod grpc_catalog_tests;
#[cfg(test)]
#[path = "layout_tests.rs"]
mod layout_tests;
#[cfg(test)]
#[path = "request_switch_tests.rs"]
mod request_switch_tests;
#[cfg(test)]
#[path = "response_tabs_tests.rs"]
mod response_tabs_tests;
#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "workspace_load_tests.rs"]
mod workspace_load_tests;
