//! Split diff 单元格：gutter（钉死，含 marker/lineno）+ content（横滚，仅代码 / hunk 头 / spacer）

use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, Styled, div, prelude::*, px,
};
use operlith_domain::entities::{DiffLine, DiffLineKind, FileDiff};

use super::diff_panel::{
    DIFF_ROW_H, SPLIT_MARKER_W, line_no_cell, line_no_cell_clickable, line_palette,
};
use super::helpers::stable_diff_line_element_id;
use super::vcs_view::VcsView;

/// gutter 单元格：左栏 `[marker][lineno]`；右栏 `[lineno][marker]`（blame 移至中间列）
#[allow(clippy::too_many_arguments)]
pub(super) fn render_gutter_cell(
    diff: &FileDiff,
    side: &'static str,
    line: Option<(usize, &DiffLine)>,
    hunk_idx: usize,
    is_left: bool,
    muted_fg: gpui_kit::Hsla,
    mono: SharedString,
    allow_blame: bool,
    cx: &mut Context<VcsView>,
) -> AnyElement {
    let Some((line_idx, line)) = line else {
        // 空行（对侧专属）：淡灰背景标识「此处无对应行」，避免被误读成渲染缺失
        let mut empty = h_flex()
            .h(px(DIFF_ROW_H))
            .bg(gpui_kit::hsla(0.0, 0.0, 0.5, 0.05));
        let marker_slot = div().flex_none().w(px(SPLIT_MARKER_W));
        if is_left {
            empty = empty
                .child(marker_slot)
                .child(line_no_cell(String::new(), muted_fg));
        } else {
            empty = empty
                .child(line_no_cell(String::new(), muted_fg))
                .child(marker_slot);
        }
        return empty.into_any_element();
    };

    let (_bg, _, marker_color) = line_palette(line.kind);
    let row_id = stable_diff_line_element_id("diff-gutter", diff, hunk_idx, line_idx);
    let lineno_id = stable_diff_line_element_id("diff-line-number", diff, hunk_idx, line_idx);
    let row_selector = format!("{side}-{}", row_id);
    let lineno_value = if is_left {
        line.old_lineno
    } else {
        line.new_lineno
    };
    let lineno_div = line_no_cell_clickable(
        lineno_value,
        is_left,
        lineno_id,
        muted_fg,
        allow_blame && !is_left,
        cx,
    );

    let marker_div = div()
        .flex_none()
        .w(px(SPLIT_MARKER_W))
        .text_color(marker_color)
        .font_family(mono)
        .child(match line.kind {
            DiffLineKind::Add => "+",
            DiffLineKind::Delete => "-",
            DiffLineKind::Context => " ",
        });

    let mut row = h_flex()
        .id(row_id)
        .debug_selector(move || row_selector.clone())
        .h(px(DIFF_ROW_H))
        .text_xs();
    if is_left {
        row = row.child(marker_div).child(lineno_div);
    } else {
        row = row.child(lineno_div).child(marker_div);
    }
    row.into_any_element()
}

/// content 单元格：渲染已准备好的代码行，宽度由外层 list `w(content_w)` 撑开。
#[allow(clippy::too_many_arguments)]
pub(super) fn render_content_cell(
    diff: &FileDiff,
    side: &'static str,
    line: Option<(usize, &DiffLine)>,
    hunk_idx: usize,
    code_line: Option<super::syntax::CodeLine>,
    fg: gpui_kit::Hsla,
    mono: SharedString,
    content_w: f32,
    cx: &mut Context<VcsView>,
) -> AnyElement {
    let Some((line_idx, line)) = line else {
        return h_flex()
            .h(px(DIFF_ROW_H))
            .min_w(px(content_w))
            .bg(gpui_kit::hsla(0.0, 0.0, 0.5, 0.05))
            .into_any_element();
    };
    let (bg, _, _) = line_palette(line.kind);
    let row_id = stable_diff_line_element_id("diff-content-row", diff, hunk_idx, line_idx);
    let text_id = stable_diff_line_element_id("diff-content-text", diff, hunk_idx, line_idx);
    let row_selector = format!("{side}-{}", row_id);
    let line_for_copy = line.text.clone();
    let code_line = code_line.unwrap_or_else(|| super::syntax::plain_code_line(&line.text));

    let text_div = div()
        .id(text_id)
        .flex_1()
        .min_w(px(content_w))
        .px(px(4.0))
        .on_click(cx.listener(move |_, event: &gpui_kit::ClickEvent, _, cx| {
            if operlith_ui::is_primary_modifier_double_click(event) {
                operlith_ui::copy_text(line_for_copy.clone(), cx);
            }
        }))
        .child(super::syntax::render_code_line(code_line, fg, mono));

    let mut row = h_flex()
        .id(row_id)
        .debug_selector(move || row_selector.clone())
        .h(px(DIFF_ROW_H))
        .min_w(px(content_w))
        .child(text_div);
    if let Some(c) = bg {
        row = row.bg(c);
    }
    row.into_any_element()
}

/// gutter hunk header：仅 muted_bg 占位行（回滚按钮已移至中间列）
pub(super) fn render_gutter_header(muted_bg: gpui_kit::Hsla) -> AnyElement {
    h_flex()
        .w_full()
        .h(px(DIFF_ROW_H))
        .flex_none()
        .bg(muted_bg)
        .into_any_element()
}

/// content hunk header：渲染 @@ 文本（hunk 位置信息），左右两栏各一份相同文本保持视觉对齐
pub(super) fn render_content_header(
    hunk: &operlith_domain::entities::Hunk,
    mono: SharedString,
    muted_fg: gpui_kit::Hsla,
    muted_bg: gpui_kit::Hsla,
) -> AnyElement {
    let header_text = format!(
        "@@ -{},{} +{},{} @@{}",
        hunk.old_start,
        hunk.old_lines,
        hunk.new_start,
        hunk.new_lines,
        match &hunk.heading {
            Some(h) => format!(" {h}"),
            None => String::new(),
        }
    );
    h_flex()
        .w_full()
        .h(px(DIFF_ROW_H))
        .flex_none()
        .bg(muted_bg)
        .px(px(8.0))
        .text_xs()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(muted_fg)
        .font_family(mono)
        .whitespace_nowrap()
        .overflow_hidden()
        .child(SharedString::from(header_text))
        .into_any_element()
}

/// gutter spacer：仅背景色（点击交互在 content 列承担）
pub(super) fn render_gutter_spacer(_side: &'static str, muted_bg: gpui_kit::Hsla) -> AnyElement {
    div()
        .h(px(DIFF_ROW_H))
        .w_full()
        .bg(muted_bg)
        .into_any_element()
}

/// content spacer：「跳过 X 行（点击展开）」整行可点击触发 expanded_diff_spacers 写入
pub(super) fn render_content_spacer(
    side: &'static str,
    stable_key: u64,
    skipped: usize,
    muted_fg: gpui_kit::Hsla,
    cx: &mut Context<VcsView>,
) -> AnyElement {
    let row_id = SharedString::from(format!("vcs-diff-spacer-{side}-{stable_key:016x}"));
    let row_selector = row_id.to_string();
    h_flex()
        .id(row_id)
        .debug_selector(move || row_selector.clone())
        .w_full()
        .h(px(DIFF_ROW_H))
        .flex_none()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(muted_fg)
        .cursor_pointer()
        .child(format!("───── 跳过 {skipped} 行未变更（点击展开） ─────"))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.expanded_diff_spacers.insert(stable_key);
            cx.notify();
        }))
        .into_any_element()
}
