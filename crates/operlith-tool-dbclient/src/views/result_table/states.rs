//! 结果表的空结果和搜索阻塞状态。

use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, ParentElement, Styled, div, prelude::*};

use super::super::result_panel::RowSearchBlocker;
use crate::views::result_feedback::render_result_notice;
use operlith_ui::pulse_ui::PulseStatus;

pub(super) fn render_affected_result(
    affected: u64,
    elapsed: u64,
    fg: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            div()
                .text_lg()
                .text_color(fg)
                .child(format!("✓ {affected} 行受影响")),
        )
        .child(
            div()
                .text_xs()
                .text_color(muted_fg)
                .child(format!("{elapsed} ms")),
        )
        .into_any_element()
}

pub(super) fn render_row_search_blocker(
    blocker: RowSearchBlocker,
    cx: &gpui_kit::App,
) -> AnyElement {
    match blocker {
        RowSearchBlocker::Converting => render_result_notice(
            "sql-result-id-converting",
            PulseStatus::Warming,
            "转换中",
            "正在转换 ID，完成后显示匹配结果。".into(),
            cx,
        ),
        RowSearchBlocker::Error(error) => render_result_notice(
            "sql-result-id-error",
            PulseStatus::Failed,
            "ID 转换失败",
            format!("{error}\n请修改搜索词，或检查设置中的转换方式。"),
            cx,
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use gpui_kit::{Context, Render, TestAppContext, Window, px, size};

    struct BlockerPreview {
        blocker: RowSearchBlocker,
    }

    impl Render for BlockerPreview {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            render_row_search_blocker(self.blocker.clone(), cx)
        }
    }

    #[gpui_kit::test]
    fn row_search_feedback_distinguishes_waiting_failure_and_recovery(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        let (preview, cx) = cx.add_window_view(|_, _| BlockerPreview {
            blocker: RowSearchBlocker::Converting,
        });
        for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
            cx.update(|_, app| operlith_ui::apply_theme(mode, app));
            cx.simulate_resize(size(px(1024.0), px(768.0)));
            for (blocker, expected, absent) in [
                (
                    RowSearchBlocker::Converting,
                    "sql-result-id-converting",
                    "sql-result-id-error",
                ),
                (
                    RowSearchBlocker::Error("测试转换失败".into()),
                    "sql-result-id-error",
                    "sql-result-id-converting",
                ),
                (
                    RowSearchBlocker::Converting,
                    "sql-result-id-converting",
                    "sql-result-id-error",
                ),
            ] {
                preview.update(cx, |preview, cx| {
                    preview.blocker = blocker;
                    cx.notify();
                });
                cx.run_until_parked();
                let viewport = cx
                    .debug_bounds("sql-result-state-viewport")
                    .expect("result status viewport");
                let notice = cx.debug_bounds(expected).expect("current state notice");
                assert!(notice.right() <= viewport.right());
                assert!(notice.bottom() <= viewport.bottom());
                assert!(cx.debug_bounds(absent).is_none());
            }
        }
    }
}
