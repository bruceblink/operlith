//! Collection-tree feedback outside fixed-height virtual rows.

use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Role, prelude::*, px};
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_notice_with_label};

use super::{CollectionTreePanel, is_system_db};

/// Search may omit collections from unopened, failed or still-loading databases.
pub(super) fn search_coverage_incomplete(panel: &CollectionTreePanel, filter: &str) -> bool {
    !filter.is_empty()
        && (!panel.has_loaded_databases
            || panel.loading
            || panel.search_loading
            || panel.error.is_some()
            || panel.databases.iter().any(|database| {
                (panel.show_system || !is_system_db(&database.name))
                    && panel
                        .expanded
                        .get(&database.name)
                        .is_none_or(|state| state.loading || state.error.is_some())
            }))
}

/// Preserve full diagnostics, including failed databases hidden by the search filter.
fn diagnostic_message(panel: &CollectionTreePanel, filter: &str) -> Option<String> {
    let mut message = String::new();
    if let Some(error) = &panel.error {
        message.push_str("数据库列表加载失败：");
        message.push_str(error);
    }
    for database in &panel.databases {
        if (!panel.show_system && is_system_db(&database.name))
            || (filter.is_empty() && !panel.open_databases.contains(&database.name))
        {
            continue;
        }
        if let Some(error) = panel
            .expanded
            .get(&database.name)
            .and_then(|state| state.error.as_deref())
        {
            if !message.is_empty() {
                message.push('\n');
            }
            message.push_str(&database.name);
            message.push('：');
            message.push_str(error);
        }
    }
    (!message.is_empty()).then_some(message)
}

pub(super) fn render_feedback(
    panel: &CollectionTreePanel,
    filter: &str,
    keep_rows: bool,
    cx: &gpui_kit::App,
) -> Option<AnyElement> {
    let (selector, status, label, message) = if panel.connection.is_none() {
        (
            "mongo-tree-disconnected",
            PulseStatus::Unavailable,
            "未连接",
            "请先连接 MongoDB。".into(),
        )
    } else if let Some(error) = diagnostic_message(panel, filter) {
        ("mongo-tree-error", PulseStatus::Failed, "加载失败", error)
    } else if keep_rows {
        // Loading/search progress remains visible in the footer and per-database rows.
        return None;
    } else if panel.loading {
        (
            "mongo-tree-loading",
            PulseStatus::Warming,
            "加载中",
            "正在读取数据库列表。".into(),
        )
    } else if panel.search_loading {
        (
            "mongo-tree-searching",
            PulseStatus::Warming,
            "搜索中",
            "正在补齐搜索所需的集合列表。".into(),
        )
    } else if !panel.has_loaded_databases {
        (
            "mongo-tree-not-loaded",
            PulseStatus::Unavailable,
            "尚未加载",
            "尚未取得数据库列表，请刷新。".into(),
        )
    } else if search_coverage_incomplete(panel, filter) {
        (
            "mongo-tree-partial-search",
            PulseStatus::Unavailable,
            "搜索不完整",
            "当前仅搜索已加载的集合；请展开相关数据库后重试。".into(),
        )
    } else if !filter.is_empty() {
        (
            "mongo-tree-no-match",
            PulseStatus::Unavailable,
            "无匹配",
            "当前已加载的可见元数据中没有匹配项。".into(),
        )
    } else if !panel.databases.is_empty() {
        (
            "mongo-tree-hidden",
            PulseStatus::Unavailable,
            "无可见库",
            "系统库已隐藏，可使用工具栏切换显示。".into(),
        )
    } else {
        (
            "mongo-tree-empty",
            PulseStatus::Unavailable,
            "无数据库",
            "当前已加载列表中没有数据库。".into(),
        )
    };
    let role = if status == PulseStatus::Failed {
        Role::Alert
    } else {
        Role::Status
    };
    Some(
        v_flex()
            .id("mongo-tree-feedback-scroll")
            .debug_selector(|| "mongo-tree-feedback-scroll".into())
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
            .into_any_element(),
    )
}
