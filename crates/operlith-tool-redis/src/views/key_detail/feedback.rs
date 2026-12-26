//! Redis Key detail state notices and fixed retry action.

use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::{AnyElement, Context, Role, prelude::*};
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_notice_with_label};

use super::KeyDetailPanel;

pub(super) fn notice(
    selector: &'static str,
    status: PulseStatus,
    label: &'static str,
    message: String,
    cx: &gpui_kit::App,
) -> impl IntoElement + use<> {
    let role = if status == PulseStatus::Failed {
        Role::Alert
    } else {
        Role::Status
    };
    pulse_status_notice_with_label(status, label, message.clone(), cx)
        .id(selector)
        .debug_selector(move || selector.into())
        .role(role)
        .aria_label(format!("{label}：{message}"))
        .flex_none()
        .whitespace_normal()
}

/// The retry button stays outside the diagnostic scroll viewport.
pub(super) fn render_failure(
    key: String,
    error: String,
    cx: &mut Context<KeyDetailPanel>,
) -> AnyElement {
    v_flex()
        .id("redis-key-load-failure")
        .debug_selector(|| "redis-key-load-failure".into())
        .size_full()
        .min_w_0()
        .min_h_0()
        .gap_2()
        .child(
            v_flex().flex_none().items_start().child(
                operlith_ui::clickable_button("redis-key-load-retry")
                    .debug_selector(|| "redis-key-load-retry".into())
                    .outline()
                    .small()
                    .label("重试")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.load_key(key.clone(), cx);
                    })),
            ),
        )
        .child(
            v_flex()
                .id("redis-key-error-scroll")
                .debug_selector(|| "redis-key-error-scroll".into())
                .w_full()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .child(notice(
                    "redis-key-error-notice",
                    PulseStatus::Failed,
                    "加载失败",
                    error,
                    cx,
                )),
        )
        .into_any_element()
}
