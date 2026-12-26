use super::*;

impl KafkaView {
    pub(super) fn render_config_entry(
        &self,
        entry: KafkaConfigEntry,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = cx.theme().clone();
        let key = entry.key.clone();
        let entry_selector = format!("kafka-config-entry-{key}");
        let can_modify = entry.can_modify(self.config_resource_type);
        let selected = self.selected_config_key.as_deref() == Some(key.as_str());
        let select_key = key.clone();
        let status = if entry.is_sensitive {
            "敏感"
        } else if entry.is_read_only {
            "只读"
        } else if can_modify {
            "可修改"
        } else if entry.is_default {
            "默认"
        } else {
            "不可修改"
        };
        let value = entry.display_value();
        let source = entry.source.label();
        let disabled = !self.config_write_allowed(&key, cx);
        let set_key = key.clone();
        let delete_key = key.clone();
        let set_selector = set_key.clone();
        let delete_selector = delete_key.clone();
        let actions = h_flex()
            .gap(px(6.0))
            .when(compact, |row| row.w_full().min_w_0())
            .child(
                operlith_ui::clickable_button(SharedString::from(format!(
                    "kafka-config-set-{key}"
                )))
                .debug_selector(move || format!("kafka-config-set-{set_selector}"))
                .outline()
                .small()
                .label("设置")
                .when(compact, |button| button.flex_1())
                .disabled(disabled)
                .on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        this.begin_config_update(
                            KafkaConfigUpdateOperation::Set,
                            set_key.clone(),
                            window,
                            cx,
                        );
                    },
                )),
            )
            .child(
                operlith_ui::clickable_button(SharedString::from(format!(
                    "kafka-config-delete-{key}"
                )))
                .debug_selector(move || format!("kafka-config-delete-{delete_selector}"))
                .danger()
                .small()
                .label("删除覆盖")
                .when(compact, |button| button.flex_1())
                .disabled(disabled)
                .on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        this.begin_config_update(
                            KafkaConfigUpdateOperation::Delete,
                            delete_key.clone(),
                            window,
                            cx,
                        );
                    },
                )),
            );

        let row = if compact {
            v_flex()
                .w_full()
                .min_w_0()
                .gap(px(7.0))
                .px(px(12.0))
                .py(px(10.0))
                .border_b_1()
                .border_color(theme.border)
                .when(selected, |row| row.bg(theme.accent.opacity(0.08)))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            operlith_ui::clickable_button(SharedString::from(format!(
                                "kafka-config-select-{key}"
                            )))
                            .small()
                            .ghost()
                            .flex_1()
                            .min_w_0()
                            .label(key.clone())
                            .on_click(cx.listener({
                                let key = select_key.clone();
                                move |this, _: &ClickEvent, _, cx| {
                                    this.select_config_detail(key.clone(), cx)
                                }
                            })),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(if can_modify {
                                    theme.accent
                                } else {
                                    theme.muted_foreground
                                })
                                .child(source),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(value),
                )
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .justify_between()
                        .gap(px(8.0))
                        .when(compact, |row| row.flex_col().items_stretch())
                        .child(
                            div()
                                .flex_none()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(status),
                        )
                        .child(actions),
                )
        } else {
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap(px(10.0))
                .px(px(12.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(theme.border)
                .when(selected, |row| row.bg(theme.accent.opacity(0.08)))
                .child(
                    operlith_ui::clickable_button(SharedString::from(format!(
                        "kafka-config-select-{key}"
                    )))
                    .small()
                    .ghost()
                    .w(px(240.0))
                    .flex_none()
                    .min_w_0()
                    .label(key)
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.select_config_detail(select_key.clone(), cx)
                        },
                    )),
                )
                .child(div().flex_1().min_w_0().text_xs().truncate().child(value))
                .child(
                    div()
                        .w(px(130.0))
                        .flex_none()
                        .min_w_0()
                        .text_xs()
                        .text_color(if can_modify {
                            theme.accent
                        } else {
                            theme.muted_foreground
                        })
                        .truncate()
                        .child(source),
                )
                .child(
                    div()
                        .w(px(60.0))
                        .flex_none()
                        .text_xs()
                        .text_color(if can_modify {
                            theme.accent
                        } else {
                            theme.muted_foreground
                        })
                        .child(status),
                )
                .child(actions)
        };
        row.debug_selector(move || entry_selector.clone())
            .into_any_element()
    }

    pub(super) fn render_config_detail(
        &self,
        entry: &KafkaConfigEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        v_flex()
            .id("kafka-config-detail")
            .debug_selector(|| "kafka-config-detail".into())
            .w_full()
            .min_w_0()
            .h(px(220.0))
            .gap(px(8.0))
            .p(px(12.0))
            .border_1()
            .border_color(theme.border)
            .rounded(px(6.0))
            .child(div().text_sm().child("配置项详情"))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .items_stretch()
                    .child(
                        v_flex()
                            .id("kafka-config-detail-scroll")
                            .debug_selector(|| "kafka-config-detail-scroll".into())
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .gap(px(6.0))
                            .overflow_y_scroll()
                            .track_scroll(&self.config_detail_scroll)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("配置键"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .text_sm()
                                    .child(entry.key.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("当前有效值"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .text_sm()
                                    .child(entry.display_value()),
                            )
                            .child(div().text_xs().whitespace_normal().child(format!(
                                "来源：{} · {} · {}",
                                entry.source.label(),
                                if entry.is_sensitive {
                                    "敏感值已隐藏"
                                } else {
                                    "非敏感"
                                },
                                if entry.is_read_only {
                                    "Broker 只读"
                                } else {
                                    "Broker 未标记只读"
                                }
                            ))),
                    )
                    .child(
                        div()
                            .id("kafka-config-detail-v-scrollbar")
                            .debug_selector(|| "kafka-config-detail-v-scrollbar".into())
                            .w(px(16.0))
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.config_detail_scroll)
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            )
    }
}
