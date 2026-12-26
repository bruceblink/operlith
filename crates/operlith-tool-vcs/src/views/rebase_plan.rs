//! 交互式 Rebase 计划编辑器：todo 列表（action dropdown / 上移 / 下移）+ 取消 / 执行

use std::ops::Range;

use gpui_kit::component::{
    ActiveTheme, Disableable as _, Icon, IconName, Sizable as _, button::ButtonVariants as _,
    h_flex, menu::PopupMenu, v_flex,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, Window, div, px, uniform_list,
};
use operlith_domain::entities::RebaseAction;
use operlith_ui::PointerDropdownMenu as _;

use super::vcs_view::VcsView;

impl VcsView {
    /// 交互式 Rebase 计划编辑器主入口（IDE 布局 render_main_area 路由调用）
    pub(super) fn render_rebase_plan(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let muted_fg = theme.muted_foreground;
        let fg = theme.foreground;
        let bg = theme.background;
        let busy = self.busy;
        let onto = self.rebase_plan_onto.clone();

        if self.loading_rebase_plan {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted_fg)
                        .child("加载 rebase 计划…"),
                )
                .into_any_element();
        }

        let header = h_flex()
            .w_full()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(6.0))
            .border_b_1()
            .border_color(border)
            .bg(bg)
            .child(
                Icon::new(operlith_ui::icons::git_commit())
                    .small()
                    .text_color(theme.accent),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(format!("交互式 Rebase → {onto}")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted_fg)
                    .child(format!("{} 个 commit", self.rebase_todos.len())),
            )
            .child(
                operlith_ui::clickable_button("vcs-rb-cancel-top")
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .label("取消")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.show_rebase_plan = false;
                        this.rebase_todos.clear();
                        cx.notify();
                    })),
            );

        let col_header = h_flex()
            .w_full()
            .flex_none()
            .px(px(10.0))
            .py(px(4.0))
            .border_b_1()
            .border_color(border)
            .gap(px(8.0))
            .child(
                div()
                    .w(px(80.0))
                    .text_xs()
                    .text_color(muted_fg)
                    .child("操作"),
            )
            .child(
                div()
                    .w(px(64.0))
                    .text_xs()
                    .text_color(muted_fg)
                    .child("Hash"),
            )
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(muted_fg)
                    .child("提交说明"),
            )
            .child(
                div()
                    .w(px(44.0))
                    .text_xs()
                    .text_color(muted_fg)
                    .child("排序"),
            );

        let entity = cx.entity();
        let total = self.rebase_todos.len();
        let body = uniform_list(
            "vcs-rebase-todos",
            total,
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range
                    .filter_map(|idx| {
                        let (action, hash, subject, can_move_up, can_move_down) = {
                            let todo = this.rebase_todos.get(idx)?;
                            let can_move_up = idx > 0
                                && !(idx == 1
                                    && matches!(
                                        todo.action,
                                        RebaseAction::Squash | RebaseAction::Fixup
                                    ));
                            let can_move_down = idx + 1 < this.rebase_todos.len()
                                && !(idx == 0
                                    && this.rebase_todos.get(1).is_some_and(|next| {
                                        matches!(
                                            next.action,
                                            RebaseAction::Squash | RebaseAction::Fixup
                                        )
                                    }));
                            (
                                todo.action,
                                todo.hash.clone(),
                                todo.subject.clone(),
                                can_move_up,
                                can_move_down,
                            )
                        };
                        Some(rebase_todo_row(
                            idx,
                            &hash,
                            action,
                            &subject,
                            can_move_up,
                            can_move_down,
                            busy,
                            entity.clone(),
                            cx,
                        ))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.rebase_scroll)
        .flex_1()
        .min_h_0()
        .p(px(4.0));

        let footer = h_flex()
            .w_full()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(8.0))
            .border_t_1()
            .border_color(border)
            .bg(bg)
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(muted_fg)
                    .child("修改操作或顺序后，点击「执行」应用"),
            )
            .child(
                operlith_ui::clickable_button("vcs-rb-abort")
                    .ghost()
                    .small()
                    .label("取消")
                    .disabled(busy)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.show_rebase_plan = false;
                        this.rebase_todos.clear();
                        cx.notify();
                    })),
            )
            .child(
                operlith_ui::clickable_button("vcs-rb-execute")
                    .primary()
                    .small()
                    .icon(IconName::Play)
                    .label("执行")
                    .disabled(busy || self.rebase_todos.is_empty())
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.confirm_execute_rebase(window, cx);
                    })),
            );

        v_flex()
            .size_full()
            .min_h_0()
            .bg(bg)
            .child(header)
            .child(col_header)
            .child(body)
            .child(footer)
            .into_any_element()
    }

    /// 修改某个 todo 的 action（dropdown 回调调用）
    pub(super) fn change_rebase_action(
        &mut self,
        hash: String,
        action: RebaseAction,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = find_rebase_todo_index(&self.rebase_todos, &hash) else {
            self.error = Some("Rebase 计划已更新，请重新选择提交".into());
            cx.notify();
            return;
        };
        if let Some(todo) = self.rebase_todos.get_mut(idx) {
            if !is_rebase_action_valid(idx, action) {
                self.error =
                    Some("第一条 commit 不能使用 Squash / Fixup，因为前面没有可合并对象".into());
                cx.notify();
                return;
            }
            todo.action = action;
            cx.notify();
        }
    }

    /// 上移 / 下移 todo（up=true 往前挪）
    pub(super) fn move_rebase_todo(&mut self, hash: String, up: bool, cx: &mut Context<Self>) {
        let Some(idx) = find_rebase_todo_index(&self.rebase_todos, &hash) else {
            self.error = Some("Rebase 计划已更新，请重新选择提交".into());
            cx.notify();
            return;
        };
        let todos = &mut self.rebase_todos;
        let would_make_invalid_first = (up
            && idx == 1
            && todos.get(idx).is_some_and(|todo| {
                matches!(todo.action, RebaseAction::Squash | RebaseAction::Fixup)
            }))
            || (!up
                && idx == 0
                && todos.get(1).is_some_and(|todo| {
                    matches!(todo.action, RebaseAction::Squash | RebaseAction::Fixup)
                }));
        if would_make_invalid_first {
            self.error = Some("Squash / Fixup 前必须保留一条 commit 作为合并目标".into());
            cx.notify();
            return;
        }
        if up && idx > 0 {
            todos.swap(idx, idx - 1);
        } else if !up && idx + 1 < todos.len() {
            todos.swap(idx, idx + 1);
        }
        cx.notify();
    }
}

/// 单行 todo 渲染：[action dropdown] [hash] [subject] [↑] [↓]
#[allow(clippy::too_many_arguments)]
fn rebase_todo_row(
    row_index: usize,
    todo_hash: &str,
    action: RebaseAction,
    subject: &str,
    can_move_up: bool,
    can_move_down: bool,
    busy: bool,
    entity: gpui_kit::Entity<VcsView>,
    cx: &mut Context<VcsView>,
) -> AnyElement {
    let theme = cx.theme();
    let muted_fg = theme.muted_foreground;
    let fg = theme.foreground;
    let hover_bg = theme.muted;
    let mono = theme.mono_font_family.clone();
    let short_hash: String = todo_hash.chars().take(7).collect();
    let subject_owned = super::inline_text_preview(subject, 240);
    let row_id = SharedString::from(format!("vcs-rb-row-{todo_hash}"));

    let action_label_color = match action {
        RebaseAction::Drop => theme.danger,
        RebaseAction::Squash | RebaseAction::Fixup => theme.accent,
        _ => fg,
    };

    let entity_a = entity.clone();
    let todo_hash_owned = todo_hash.to_string();
    let action_btn = operlith_ui::clickable_button(SharedString::from(format!(
        "vcs-rb-action-{todo_hash_owned}"
    )))
    .ghost()
    .xsmall()
    .label(action.label_zh())
    .w(px(72.0))
    .text_color(action_label_color)
    .pointer_dropdown_menu(move |mut menu: PopupMenu, _: &mut Window, _| {
        for a in all_rebase_actions() {
            let ent = entity_a.clone();
            let hash_for_action = todo_hash_owned.clone();
            menu = menu.item(
                operlith_ui::menu_item_with_disabled(
                    a.label_zh(),
                    !is_rebase_action_valid(row_index, a),
                )
                .on_click(move |_: &ClickEvent, _: &mut Window, app: &mut App| {
                    ent.update(app, |this, cx| {
                        this.change_rebase_action(hash_for_action.clone(), a, cx);
                    });
                }),
            );
        }
        menu
    });

    let entity_up = entity.clone();
    let entity_dn = entity.clone();
    let todo_hash_for_up = todo_hash.to_string();
    let todo_hash_for_down = todo_hash.to_string();

    div()
        .id(row_id)
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(3.0))
        .hover(move |this| this.bg(hover_bg))
        .child(action_btn)
        .child(
            div()
                .w(px(64.0))
                .flex_none()
                .text_xs()
                .font_family(mono)
                .text_color(muted_fg)
                .child(short_hash.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .text_color(fg)
                .overflow_hidden()
                .text_ellipsis()
                .child(subject_owned),
        )
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .child(
                    operlith_ui::clickable_button(SharedString::from(format!(
                        "vcs-rb-up-{todo_hash}"
                    )))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowUp)
                    .tooltip("上移")
                    .disabled(busy || !can_move_up)
                    .on_click(
                        move |_: &ClickEvent, _: &mut Window, app: &mut App| {
                            entity_up.update(app, |this, cx| {
                                this.move_rebase_todo(todo_hash_for_up.clone(), true, cx);
                            });
                        },
                    ),
                )
                .child(
                    operlith_ui::clickable_button(SharedString::from(format!(
                        "vcs-rb-dn-{todo_hash}"
                    )))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowDown)
                    .tooltip("下移")
                    .disabled(busy || !can_move_down)
                    .on_click(
                        move |_: &ClickEvent, _: &mut Window, app: &mut App| {
                            entity_dn.update(app, |this, cx| {
                                this.move_rebase_todo(todo_hash_for_down.clone(), false, cx);
                            });
                        },
                    ),
                ),
        )
        .into_any_element()
}

fn find_rebase_todo_index(
    todos: &[operlith_domain::entities::RebaseTodo],
    hash: &str,
) -> Option<usize> {
    todos.iter().position(|todo| todo.hash == hash)
}

fn all_rebase_actions() -> [RebaseAction; 4] {
    [
        RebaseAction::Pick,
        RebaseAction::Squash,
        RebaseAction::Fixup,
        RebaseAction::Drop,
    ]
}

fn is_rebase_action_valid(idx: usize, action: RebaseAction) -> bool {
    idx > 0 || !matches!(action, RebaseAction::Squash | RebaseAction::Fixup)
}

#[cfg(test)]
mod tests {
    use super::{find_rebase_todo_index, is_rebase_action_valid};
    use operlith_domain::entities::{RebaseAction, RebaseTodo};

    fn todo(hash: &str, action: RebaseAction) -> RebaseTodo {
        RebaseTodo {
            action,
            hash: hash.into(),
            subject: format!("subject-{hash}"),
        }
    }

    #[test]
    fn first_rebase_item_cannot_merge_into_missing_parent() {
        assert!(!is_rebase_action_valid(0, RebaseAction::Squash));
        assert!(!is_rebase_action_valid(0, RebaseAction::Fixup));
        assert!(is_rebase_action_valid(0, RebaseAction::Pick));
        assert!(is_rebase_action_valid(1, RebaseAction::Squash));
    }

    #[test]
    fn rebase_target_follows_commit_after_plan_reorders() {
        let target = todo("bbb", RebaseAction::Pick);
        let reordered = vec![
            todo("aaa", RebaseAction::Pick),
            target,
            todo("ccc", RebaseAction::Pick),
        ];

        assert_eq!(find_rebase_todo_index(&reordered, "bbb"), Some(1));
    }

    #[test]
    fn missing_rebase_target_does_not_fall_back_to_another_index() {
        let todos = vec![
            todo("aaa", RebaseAction::Pick),
            todo("ccc", RebaseAction::Pick),
        ];

        assert_eq!(find_rebase_todo_index(&todos, "bbb"), None);
    }

    #[test]
    fn rebase_target_id_is_unique_for_distinct_commits() {
        let todos = vec![
            todo("aaa", RebaseAction::Pick),
            todo("bbb", RebaseAction::Pick),
        ];

        assert_ne!(todos[0].hash, todos[1].hash);
        assert_ne!(
            find_rebase_todo_index(&todos, "aaa"),
            find_rebase_todo_index(&todos, "bbb")
        );
    }
}
