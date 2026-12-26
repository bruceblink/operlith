//! 侧栏远程配置行与操作菜单。

use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable as _,
    button::ButtonVariants as _,
    h_flex,
    menu::{ContextMenuExt as _, PopupMenu},
};
use gpui_kit::{Context, Entity, InteractiveElement, IntoElement, ParentElement, Styled, div, px};
use operlith_domain::entities::Remote;
use operlith_ui::PointerDropdownMenu as _;

use super::helpers::{GitStatusColors, stable_path_element_id, stable_remote_element_id};
use super::sidebar::LEFT_ROW_H;
use super::vcs_view::VcsView;

pub(super) fn remote_row(r: &Remote, busy: bool, cx: &mut Context<VcsView>) -> impl IntoElement {
    let theme = cx.theme();
    let fg = theme.foreground;
    let muted_fg = theme.muted_foreground;
    let mono = theme.mono_font_family.clone();
    let hover_bg = theme.muted;
    let remote_color = GitStatusColors::from_theme(theme).remote();

    let name = r.name.clone();
    let url = r.fetch_url.clone();
    let row_id = stable_remote_element_id(&name);
    let row_selector = row_id.to_string();
    let name_selector = row_selector.clone();

    let entity = cx.entity();
    let mut row = h_flex()
        .id(row_id)
        .debug_selector(move || row_selector.clone())
        .h(px(LEFT_ROW_H))
        .flex_none()
        .gap(px(6.0))
        .items_center()
        .px(px(4.0))
        .rounded(px(3.0))
        .hover(move |this| this.bg(hover_bg))
        .child(
            div()
                .flex_none()
                .w(px(14.0))
                .child(Icon::new(IconName::Globe).xsmall().text_color(remote_color)),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(6.0))
                .items_baseline()
                .child(
                    div()
                        .min_w_0()
                        .debug_selector(move || name_selector.clone())
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(super::inline_text_preview(&name, 120)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_xs()
                        .font_family(mono)
                        .text_color(muted_fg)
                        .child(super::inline_text_preview(&url, 240)),
                ),
        )
        .cursor_pointer();
    let menu_entity = entity.clone();
    let menu_name = name.clone();
    let menu_url = url.clone();
    row = row.child({
        let more_id = stable_path_element_id("side-remote-more", &name);
        let more_selector = more_id.to_string();
        operlith_ui::clickable_button(more_id)
            .debug_selector(move || more_selector.clone())
            .ghost()
            .xsmall()
            .icon(operlith_ui::icons::ellipsis())
            .tooltip("远程")
            .pointer_dropdown_menu_with_anchor(gpui_kit::Anchor::BottomRight, move |menu, _, _| {
                remote_actions_menu(
                    menu,
                    menu_entity.clone(),
                    menu_name.clone(),
                    menu_url.clone(),
                    busy,
                )
            })
    });
    row.context_menu(move |menu: PopupMenu, _, _| {
        remote_actions_menu(menu, entity.clone(), name.clone(), url.clone(), busy)
    })
}

fn remote_actions_menu(
    mut menu: PopupMenu,
    entity: Entity<VcsView>,
    name: String,
    url: String,
    busy: bool,
) -> PopupMenu {
    let url_entity = entity.clone();
    let url_name = name.clone();
    menu = menu.item(
        operlith_ui::menu_item_with_disabled("修改地址", busy).on_click(move |_, window, app| {
            url_entity.update(app, |this, cx| {
                this.prompt_remote_set_url(url_name.clone(), url.clone(), window, cx);
            });
        }),
    );
    let rename_entity = entity.clone();
    let rename_name = name.clone();
    menu = menu.item(
        operlith_ui::menu_item_with_disabled("重命名", busy).on_click(move |_, window, app| {
            rename_entity.update(app, |this, cx| {
                this.prompt_remote_rename(rename_name.clone(), window, cx);
            });
        }),
    );
    menu.item(
        operlith_ui::menu_item_with_disabled("删除", busy).on_click(move |_, window, app| {
            entity.update(app, |this, cx| {
                this.confirm_remote_delete(name.clone(), window, cx);
            });
        }),
    )
}
