//! Bounded feedback for the Redis key tree without changing the SCAN lifecycle.

use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Role, prelude::*, px};
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_notice_with_label};

use super::KeyTreePanel;

pub(super) fn visible_error(panel: &KeyTreePanel) -> Option<&str> {
    if panel.config.is_none() || panel.search_pending || panel.loading {
        None
    } else {
        panel.error.as_deref()
    }
}

pub(super) fn render_empty_tree(panel: &KeyTreePanel, cx: &gpui_kit::App) -> AnyElement {
    let (selector, status, label, message) = if panel.config.is_none() {
        (
            "redis-tree-disconnected",
            PulseStatus::Unavailable,
            "未连接",
            "请先连接 Redis。".into(),
        )
    } else if panel.search_pending {
        (
            "redis-tree-search-pending",
            PulseStatus::Warming,
            "准备搜索",
            "正在准备服务端 MATCH 搜索。".into(),
        )
    } else if panel.loading {
        (
            "redis-tree-scanning",
            PulseStatus::Warming,
            "扫描中",
            "正在读取 Key；可通过工具栏停止扫描。".into(),
        )
    } else if let Some(error) = visible_error(panel) {
        return render_error(error, false, cx);
    } else if panel.resource_limited {
        (
            "redis-tree-resource-limited",
            PulseStatus::Unavailable,
            "已达上限",
            "当前结果不完整，请用 MATCH 缩小扫描范围。".into(),
        )
    } else if panel.truncated || panel.resume_cursor.is_some() {
        (
            "redis-tree-paused",
            PulseStatus::Unavailable,
            "扫描暂停",
            "当前结果不完整；可继续扫描或刷新。".into(),
        )
    } else if !panel.has_loaded {
        (
            "redis-tree-not-loaded",
            PulseStatus::Unavailable,
            "尚未加载",
            "尚未取得扫描结果，请刷新。".into(),
        )
    } else if !panel.query.is_empty() || panel.match_pattern.is_some() {
        (
            "redis-tree-no-match",
            PulseStatus::Unavailable,
            "无匹配",
            "当前已加载结果中没有匹配的 Key。".into(),
        )
    } else {
        (
            "redis-tree-empty",
            PulseStatus::Unavailable,
            "无 Key",
            "当前已加载结果中没有 Key。".into(),
        )
    };
    notice_viewport(selector, status, label, message, false, cx)
}

/// Keep the error visible even when a failed scan retained usable tree rows.
pub(super) fn render_error(error: &str, keep_rows: bool, cx: &gpui_kit::App) -> AnyElement {
    notice_viewport(
        "redis-tree-error",
        PulseStatus::Failed,
        "扫描失败",
        error.to_string(),
        keep_rows,
        cx,
    )
}

fn notice_viewport(
    selector: &'static str,
    status: PulseStatus,
    label: &'static str,
    message: String,
    keep_rows: bool,
    cx: &gpui_kit::App,
) -> AnyElement {
    let role = if status == PulseStatus::Failed {
        Role::Alert
    } else {
        Role::Status
    };
    v_flex()
        .id("redis-tree-feedback-scroll")
        .debug_selector(|| "redis-tree-feedback-scroll".into())
        .w_full()
        .min_w_0()
        .min_h_0()
        .when(keep_rows, |view| view.h(px(112.0)).flex_none())
        .when(!keep_rows, |view| view.flex_1())
        .p(px(8.0))
        .overflow_y_scroll()
        .child(
            pulse_status_notice_with_label(status, label, message.clone(), cx)
                .id(selector)
                .debug_selector(move || selector.into())
                .role(role)
                .aria_label(format!("{label}：{message}"))
                .flex_none()
                .whitespace_normal(),
        )
        .into_any_element()
}
