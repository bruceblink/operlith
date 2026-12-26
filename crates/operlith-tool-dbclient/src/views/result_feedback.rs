//! Bounded SQL result notices shared by the panel and table states.

use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Role, prelude::*, px};
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_notice_with_label};

/// Keep diagnostic text scrollable without changing the query or result state.
pub(super) fn render_result_notice(
    selector: &'static str,
    status: PulseStatus,
    label: &'static str,
    message: String,
    cx: &gpui_kit::App,
) -> AnyElement {
    let role = if status == PulseStatus::Failed {
        Role::Alert
    } else {
        Role::Status
    };
    v_flex()
        .id("sql-result-state-viewport")
        .debug_selector(|| "sql-result-state-viewport".into())
        .size_full()
        .min_w_0()
        .min_h_0()
        .p(px(12.0))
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
