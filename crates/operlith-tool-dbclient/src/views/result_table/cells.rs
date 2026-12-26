use gpui_kit::component::{
    IconName, Sizable as _, h_flex,
    input::{Escape, Input},
    menu::ContextMenuExt as _,
};
use gpui_kit::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, SharedString, Styled, div, prelude::*, px,
};
use operlith_domain::entities::Value;

use super::TableRowFrame;
use super::helpers::{OpacityExt as _, open_cell_editor, render_col_resize_handle};
use crate::actions::{
    CopyCellAsCsv, CopyCellAsJson, CopyCellAsSql, CopyCellValue, CopySelectedColumn,
    OpenCellValueViewer,
};
use crate::views::result_panel::{ResultPanel, SortDir};
use crate::views::result_value::display_cell_value;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_header_cell(
    ci: usize,
    columns: &[String],
    column_types: &[String],
    col_widths: &[gpui_kit::Pixels],
    current_sort: Option<(usize, SortDir)>,
    fg: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
    border: gpui_kit::Hsla,
    cx: &mut Context<ResultPanel>,
) -> AnyElement {
    let col = &columns[ci];
    let col_name = col.clone();
    let type_label: Option<SharedString> = column_types
        .get(ci)
        .filter(|s| !s.is_empty())
        .map(|s| SharedString::from(s.to_lowercase()));
    let title_text = type_label
        .as_ref()
        .map_or_else(|| col.clone(), |type_label| format!("{col} {type_label}"));
    let direction = match current_sort {
        Some((c, SortDir::Asc)) if c == ci => Some(operlith_ui::SortDirection::Ascending),
        Some((c, SortDir::Desc)) if c == ci => Some(operlith_ui::SortDirection::Descending),
        _ => None,
    };
    let cw = col_widths[ci];
    div()
        .id(SharedString::from(format!("hdr-{ci}")))
        .debug_selector(move || format!("result-header-col-{ci}"))
        .w(cw)
        .min_w(cw)
        .max_w(cw)
        .flex_none()
        .border_r_1()
        .border_color(border)
        .overflow_hidden()
        .cursor_pointer()
        .relative()
        .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
            if gpui_kit::base::TextSelection::has_selection(window, cx) {
                return;
            }
            if operlith_ui::has_primary_modifier(e) {
                if operlith_ui::is_primary_modifier_double_click(e) {
                    operlith_ui::copy_text_with_notification(col_name.to_string(), window, cx);
                }
                return;
            }
            this.toggle_sort(ci, cx);
        }))
        .child(
            h_flex()
                .w_full()
                .h_full()
                .px_3()
                .items_center()
                .overflow_hidden()
                .child(operlith_ui::sortable_header_content(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1p5()
                        .items_center()
                        .overflow_hidden()
                        .child(
                            operlith_ui::SelectableText::inline(
                                format!("result-header-title-{ci}"),
                                title_text,
                            )
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_color(fg),
                        )
                        .into_any_element(),
                    direction,
                    muted_fg,
                    fg,
                )),
        )
        .child(render_col_resize_handle(ci, cw, cx))
        .into_any_element()
}

pub(super) fn render_data_row(
    panel: &mut ResultPanel,
    frame: &TableRowFrame,
    idx: usize,
    cx: &mut Context<ResultPanel>,
) -> AnyElement {
    let source_idx = frame.display_indices[idx];
    let Some(_) = frame.result.rows.get(source_idx) else {
        return div().into_any_element();
    };
    let bg = if idx.is_multiple_of(2) {
        frame.muted_bg.opacity(0.0)
    } else {
        frame.muted_bg.opacity(0.35)
    };
    let selected = panel.selected_cell();
    let panel_entity = cx.entity();

    let cells: Vec<AnyElement> = frame
        .visible_col_indices
        .iter()
        .map(|&ci| {
            let value = panel.cell_value(source_idx, ci);
            let display = display_cell_value(value, 60, frame.display_binary_16_as_uuid);
            let is_null = value.is_none_or(|value| matches!(value, Value::Null));
            let is_empty_text = matches!(value, Some(Value::Text(text)) if text.is_empty());
            let is_structured_or_binary = matches!(value, Some(Value::Json(_) | Value::Bytes(_)));
            let value_color = if is_null || is_empty_text {
                frame.muted_fg
            } else if is_structured_or_binary {
                frame.accent
            } else {
                frame.fg
            };
            // 选择状态使用源行下标，不能使用排序后的可见下标。
            let is_selected = selected == Some((source_idx, ci));
            let is_right = *frame.right_align.get(ci).unwrap_or(&false);
            let cw = frame.col_widths[ci];
            let row_idx = source_idx;
            let mono_font = frame.mono_font.clone();
            let border = frame.border;
            let accent = frame.accent;
            let is_editing = panel.editing_cell == Some((source_idx, ci));
            let is_pending = panel.has_pending_cell_edit(source_idx, ci);
            let inline_input = is_editing.then(|| panel.cell_edit_input.clone()).flatten();
            let cell_value_selector = format!("result-cell-value-{idx}-{ci}");
            let cell_content: AnyElement = match inline_input {
                Some(state) => div()
                    .w_full()
                    .h_full()
                    .px_1()
                    .child(
                        Input::new(&state)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )
                    .into_any_element(),
                None => div()
                    .debug_selector(move || cell_value_selector.clone())
                    .w_full()
                    .px_3()
                    .text_xs()
                    .font_family(mono_font)
                    .text_color(value_color)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .when(is_right, |this| this.text_right())
                    .child(SharedString::from(display))
                    .into_any_element(),
            };
            // 稳定标记供 headless 几何验收检查单元格文字是否仍位于行内。
            let cell = div()
                .id(SharedString::from(format!("cell-{idx}-{ci}")))
                .debug_selector(move || format!("result-cell-{idx}-{ci}"))
                .w(cw)
                .min_w(cw)
                .max_w(cw)
                .flex_none()
                .border_r_1()
                .border_color(border)
                .overflow_hidden()
                .cursor_pointer()
                .when(is_selected, |this| this.bg(accent.opacity(0.22)))
                .when(is_pending && !is_selected, |this| {
                    this.bg(accent.opacity(0.10))
                })
                .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    this.set_selected_cell(Some((row_idx, ci)));
                    if this.editing_cell == Some((row_idx, ci)) {
                        return;
                    }
                    if operlith_ui::is_primary_modifier_double_click(e) {
                        this.copy_selected_cell(cx);
                        return;
                    }
                    if e.click_count() >= 2 {
                        open_cell_editor(this, row_idx, ci, window, cx);
                    }
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, _, cx| {
                        this.set_selected_cell(Some((row_idx, ci)));
                        cx.notify();
                    }),
                )
                .when(is_editing, |this| {
                    this.on_action(cx.listener(|this, _: &Escape, _, cx| {
                        this.cancel_inline_cell_edit(cx);
                    }))
                })
                .context_menu(|menu, _, _| {
                    menu.item(
                        operlith_ui::menu_item("复制为文本")
                            .icon(IconName::Copy)
                            .action(Box::new(CopyCellValue)),
                    )
                    .item(
                        operlith_ui::menu_item("复制为 CSV")
                            .icon(IconName::Copy)
                            .action(Box::new(CopyCellAsCsv)),
                    )
                    .item(
                        operlith_ui::menu_item("复制为 JSON")
                            .icon(IconName::Copy)
                            .action(Box::new(CopyCellAsJson)),
                    )
                    .item(
                        operlith_ui::menu_item("复制为 SQL 值")
                            .icon(IconName::Copy)
                            .action(Box::new(CopyCellAsSql)),
                    )
                    .separator()
                    .item(
                        operlith_ui::menu_item("查看值")
                            .icon(IconName::Eye)
                            .action(Box::new(OpenCellValueViewer)),
                    )
                    .item(
                        operlith_ui::menu_item("复制列名")
                            .icon(IconName::Copy)
                            .action(Box::new(CopySelectedColumn)),
                    )
                })
                .child(cell_content);
            cell.into_any_element()
        })
        .collect();

    let row_num_cell = div()
        .w(frame.row_num_width)
        .flex_none()
        .px_2()
        .text_xs()
        .font_family(frame.mono_font.clone())
        .text_color(frame.muted_fg)
        .text_right()
        .border_r_1()
        .border_color(frame.border)
        .child(SharedString::from(
            frame
                .row_number_offset
                .saturating_add(idx)
                .saturating_add(1)
                .to_string(),
        ))
        .into_any_element();

    // 多选同样保存源行下标，供 DML 定位。
    let row_checkbox_cell = {
        let row_idx = source_idx;
        let is_row_selected = panel.selected_rows().contains(&source_idx);
        let panel = panel_entity.clone();
        let checkbox_selector = format!("result-row-checkbox-{idx}");
        div()
            .w(frame.checkbox_col_width)
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(frame.border)
            .child(
                h_flex()
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .child(
                        operlith_ui::clickable_checkbox(SharedString::from(format!(
                            "row-cb-{idx}"
                        )))
                        .debug_selector(move || checkbox_selector.clone())
                        .checked(is_row_selected)
                        .on_click(move |_: &bool, _, app| {
                            panel.update(app, |this, cx| {
                                this.toggle_row_selected(row_idx, cx);
                            });
                        }),
                    ),
            )
            .into_any_element()
    };

    h_flex()
        .id(SharedString::from(format!("row-{idx}")))
        .debug_selector(move || format!("result-row-{idx}"))
        .w(frame.total_content_width)
        .h(px(frame.row_height))
        .flex_none()
        .items_center()
        .bg(bg)
        .border_b_1()
        .border_color(frame.border)
        .child(row_checkbox_cell)
        .child(row_num_cell)
        .children(cells)
        .into_any_element()
}

/// 草稿行与数据行等高，作为虚拟列表最后一项。
pub(super) fn render_pending_row(
    panel: &mut ResultPanel,
    frame: &TableRowFrame,
    _cx: &mut Context<ResultPanel>,
) -> AnyElement {
    let Some(pending) = panel.pending_insert() else {
        return div().into_any_element();
    };
    let cb_cell = div()
        .w(frame.checkbox_col_width)
        .h_full()
        .flex_none()
        .border_r_1()
        .border_color(frame.border)
        .into_any_element();
    let num_cell = div()
        .w(frame.row_num_width)
        .flex_none()
        .px_2()
        .text_xs()
        .font_family(frame.mono_font.clone())
        .text_color(frame.accent)
        .text_right()
        .border_r_1()
        .border_color(frame.border)
        .child(SharedString::from("+"))
        .into_any_element();
    let mut input_cells: Vec<AnyElement> = Vec::with_capacity(frame.visible_col_indices.len());
    for &ci in frame.visible_col_indices.iter() {
        let col_name_at = &frame.result.columns[ci];
        let cw = frame.col_widths[ci];
        let input = pending
            .columns
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(col_name_at))
            .and_then(|p| pending.inputs.get(p).cloned());
        let cell = div()
            .w(cw)
            .min_w(cw)
            .max_w(cw)
            .flex_none()
            .border_r_1()
            .border_color(frame.border)
            .px_1()
            .when_some(input, |this, state| {
                this.child(
                    div()
                        .debug_selector(move || format!("result-pending-input-{ci}"))
                        .w_full()
                        .min_w_0()
                        .child(Input::new(&state).small().bordered(false)),
                )
            })
            .into_any_element();
        input_cells.push(cell);
    }
    h_flex()
        .id("row-pending")
        .debug_selector(|| "result-row-pending".into())
        .w(frame.total_content_width)
        .h(px(frame.row_height))
        .flex_none()
        .items_center()
        .bg(frame.accent.opacity(0.08))
        .border_b_1()
        .border_color(frame.border)
        .child(cb_cell)
        .child(num_cell)
        .children(input_cells)
        .into_any_element()
}
