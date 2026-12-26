use std::sync::Arc;

use chrono::Utc;
use gpui_kit::component::{
    ActiveTheme, Icon, Sizable as _, button::ButtonVariants as _, h_flex, v_flex,
};
use gpui_kit::{
    ClickEvent, Context, Hsla, IntoElement, ParentElement, SharedString, Styled, div, img,
    prelude::*, px,
};
use operlith_domain::entities::{ClipItem, ClipKind, parse_hex_color};
use operlith_ui::icons;

use super::ClipboardView;
use crate::views::helpers::relative_time;

impl ClipboardView {
    pub(super) fn render_card(
        &self,
        item: Arc<ClipItem>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // 先复制主题颜色，释放主题借用。
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let surface = operlith_ui::pulse_ui::pulse_palette(cx);
        let kind_badge = {
            let theme = cx.theme();
            kind_badge(item.kind, theme).into_any_element()
        };

        let is_selected = self.selected.as_ref() == Some(&item.id);
        let id = item.id.clone();
        let row_id = SharedString::from(format!("clip-card-{}", item.id));

        let preview = self.card_preview(item.clone(), cx);
        let source = item
            .source
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let time = relative_time(item.last_used_at, Utc::now());

        let item_copy = item.clone();
        let item_dbl = item.clone();
        let item_del = item.clone();

        let mut card = v_flex()
            .id(row_id)
            .w_full()
            .h(px(72.0))
            .flex_none()
            .px(px(12.0))
            .py(px(8.0))
            .gap(px(5.0))
            .justify_center()
            .border_b_1()
            .border_color(border)
            .cursor_pointer()
            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                if ev.click_count() >= 2 {
                    this.copy_clip(item_dbl.clone(), cx);
                } else {
                    this.select_id(id.clone(), cx);
                }
            }))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_xs()
                    .text_color(muted)
                    .child(kind_badge)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(source),
                    )
                    .child(div().flex_none().child(time)),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(preview),
                    )
                    .child(card_action_btn(
                        SharedString::from(format!("copy-{}", item.id)),
                        icons::copy(),
                        "复制",
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.copy_clip(item_copy.clone(), cx);
                        }),
                    ))
                    .child(card_action_btn(
                        SharedString::from(format!("del-{}", item.id)),
                        icons::trash(),
                        "删除",
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.delete_clip(item_del.clone(), cx);
                        }),
                    )),
            );

        if is_selected {
            // 选中状态使用共享抬升表面，蓝色只保留给焦点和链接强调。
            card = card.bg(surface.raised);
        } else {
            card = card.hover(move |this| this.bg(surface.raised));
        }
        card
    }

    fn card_preview(&self, item: Arc<ClipItem>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        match item.kind {
            ClipKind::Color => {
                let swatch = item
                    .text
                    .as_deref()
                    .and_then(parse_hex_color)
                    .map(|(r, g, b)| {
                        Hsla::from(gpui_kit::rgb(
                            (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
                        ))
                    });
                h_flex()
                    .items_center()
                    .gap(px(8.0))
                    .when_some(swatch, |this, color| {
                        this.child(div().size(px(16.0)).rounded(px(3.0)).bg(color))
                    })
                    .child(item.preview.clone())
                    .into_any_element()
            }
            ClipKind::Image => match self.image_for(item.clone(), true, cx) {
                Some(image) => img(image).max_h(px(28.0)).into_any_element(),
                None => div().child(item.preview.clone()).into_any_element(),
            },
            _ => div().child(item.preview.clone()).into_any_element(),
        }
    }
}

fn kind_badge(kind: ClipKind, theme: &gpui_kit::component::Theme) -> impl IntoElement {
    let bg = kind_color(kind, theme);
    div()
        .px(px(5.0))
        .py(px(1.0))
        .rounded(px(3.0))
        .text_xs()
        .bg(bg)
        .text_color(theme.background)
        .child(kind.label())
}

fn kind_color(kind: ClipKind, theme: &gpui_kit::component::Theme) -> Hsla {
    use gpui_kit::hsla;
    match kind {
        ClipKind::Text => theme.muted_foreground,
        ClipKind::Link => hsla(210.0 / 360.0, 0.65, 0.55, 1.0),
        ClipKind::Color => hsla(280.0 / 360.0, 0.55, 0.55, 1.0),
        ClipKind::Image => hsla(140.0 / 360.0, 0.55, 0.45, 1.0),
        ClipKind::Files => hsla(35.0 / 360.0, 0.8, 0.5, 1.0),
    }
}

fn card_action_btn(
    id: SharedString,
    icon: Icon,
    tooltip: &'static str,
    on_click: impl Fn(&ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    operlith_ui::clickable_button(id)
        .ghost()
        .xsmall()
        .icon(icon.size_3())
        .tooltip(tooltip)
        .on_click(on_click)
}
