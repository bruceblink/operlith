use super::*;
impl KafkaView {
    pub(crate) fn render_acls(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let compact = kafka_main_content_width(window) < 900.0;
        let split_height = (f32::from(window.viewport_size().height) - 280.0).clamp(300.0, 650.0);
        let filter_matches = self.acl_filter_matches_snapshot(cx);
        let visible_acls = if filter_matches {
            self.acls.as_slice()
        } else {
            &[]
        };
        let stale = !visible_acls.is_empty() && !self.acl_snapshot_current(cx);
        let filter_panel = self
            .render_acl_query_panel(compact, &theme, cx)
            .into_any_element();
        let admin_panel = self
            .render_acl_admin_panel(compact, &theme, cx)
            .into_any_element();
        let list_body = if (self.loading_runtime || self.loading_acls) && visible_acls.is_empty() {
            let skeleton_columns = vec![Some(8.0), None, Some(110.0)];
            v_flex()
                .id("kafka-acl-loading")
                .debug_selector(|| "kafka-acl-loading".into())
                .flex_1()
                .min_h_0()
                .child(loading_transition(
                    skeleton_table(&theme, 6, &skeleton_columns),
                    "kafka-acl-loading-transition",
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("正在读取 ACL…"),
                )
                .into_any_element()
        } else if visible_acls.is_empty() {
            let (selector, title, message) = if self.acl_error.is_some() {
                (
                    "kafka-acl-unavailable",
                    "尚无可用规则",
                    "读取失败，请重试。",
                )
            } else if self.acls_loaded && filter_matches {
                (
                    "kafka-acl-empty",
                    "无匹配规则",
                    "本次 Broker 查询未返回规则。",
                )
            } else {
                (
                    "kafka-acl-unread",
                    "尚未读取",
                    "读取 ACL 获取当前筛选条件下的规则。",
                )
            };
            super::super::render_message_workspace::message_state_hint(
                selector,
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                title,
                message,
                cx,
            )
        } else {
            uniform_list(
                "kafka-acl-list",
                visible_acls.len(),
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    range
                        .filter_map(|index| {
                            let acl = this.acls.get(index)?.clone();
                            let selected = this.selected_acl.as_ref() == Some(&acl);
                            Some(
                                this.render_acl_row(index, acl, selected, cx)
                                    .into_any_element(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.acl_scroll)
            .flex_1()
            .min_h_0()
            .into_any_element()
        };
        let list_panel = v_flex()
            .id("kafka-acl-list-panel")
            .debug_selector(|| "kafka-acl-list-panel".into())
            .min_w_0()
            .min_h_0()
            .border_1()
            .border_color(theme.border)
            .rounded(px(6.0))
            .when(compact, |panel| panel.w_full().h(px(230.0)).flex_none())
            .when(!compact, |panel| panel.flex_1().h_full())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        v_flex()
                            .id("kafka-acl-list-content")
                            .debug_selector(|| "kafka-acl-list-content".into())
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(list_body),
                    )
                    .child(
                        div()
                            .id("kafka-acl-list-v-scrollbar")
                            .debug_selector(|| "kafka-acl-list-v-scrollbar".into())
                            .w(px(16.0))
                            .h_full()
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.acl_scroll).mode(ScrollbarMode::Always),
                            ),
                    ),
            );
        let detail = self
            .selected_acl
            .as_ref()
            .filter(|_| filter_matches)
            .map(|acl| self.render_acl_detail(acl, compact, cx).into_any_element())
            .unwrap_or_else(|| {
                v_flex()
                    .id("kafka-acl-detail-empty")
                    .debug_selector(|| "kafka-acl-detail-empty".into())
                    .min_w_0()
                    .min_h_0()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .when(compact, |panel| panel.w_full().h(px(300.0)).flex_none())
                    .when(!compact, |panel| panel.flex_1().h_full())
                    .child(Icon::new(IconName::Network).text_color(theme.muted_foreground))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("选择 ACL 查看完整规则"),
                    )
                    .into_any_element()
            });
        let split = h_flex()
            .id("kafka-acl-split")
            .debug_selector(|| "kafka-acl-split".into())
            .w_full()
            .min_w_0()
            .min_h_0()
            .gap(px(12.0))
            .when(compact, |layout| layout.flex_col().flex_none())
            .when(!compact, |layout| layout.flex_none().h(px(split_height)))
            .child(list_panel)
            .child(detail);

        v_flex()
            .id("kafka-acls")
            .debug_selector(|| "kafka-acls".into())
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(18.0))
            .gap(px(12.0))
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .max_w(px(1400.0))
                    .gap(px(12.0))
                    .child(h_flex().w_full().items_center().child(section_heading(
                        "Kafka ACL",
                        "规则读取来自 Broker；删除操作使用完整规则匹配",
                        &theme,
                    )))
                    .child(filter_panel)
                    .child(admin_panel)
                    .when_some(self.acl_error.as_ref(), |panel, error| {
                        panel.child(
                            div()
                                .id("kafka-acl-error")
                                .debug_selector(|| "kafka-acl-error".into())
                                .role(gpui_kit::Role::Alert)
                                .min_w_0()
                                .w_full()
                                .flex_none()
                                .max_h(px(92.0))
                                .overflow_y_scroll()
                                .child(
                                    operlith_ui::pulse_ui::pulse_status_notice_with_label(
                                        operlith_ui::pulse_ui::PulseStatus::Failed,
                                        "ACL 操作未成功",
                                        error.clone(),
                                        cx,
                                    )
                                    .whitespace_normal(),
                                ),
                        )
                    })
                    .when(stale, |panel| {
                        panel.child(
                            operlith_ui::pulse_ui::pulse_status_notice_with_label(
                                operlith_ui::pulse_ui::PulseStatus::Warming,
                                "已有快照",
                                "规则非最新，仅供浏览；成功读取前禁止删除。",
                                cx,
                            )
                            .id("kafka-acl-stale")
                            .debug_selector(|| "kafka-acl-stale".into())
                            .role(gpui_kit::Role::Status)
                            .flex_none()
                            .whitespace_normal(),
                        )
                    })
                    .child(split),
            )
    }

    fn render_acl_row(
        &self,
        index: usize,
        acl: KafkaAcl,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let selected_acl = acl.clone();
        let host = acl.host.clone();
        h_flex()
            .id(SharedString::from(format!("kafka-acl-row-{index}")))
            .debug_selector(move || format!("kafka-acl-row-{index}"))
            .w_full()
            .min_w_0()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(9.0))
            .border_b_1()
            .border_color(theme.border)
            .when(selected, |row| row.bg(theme.accent.opacity(0.1)))
            .when(!selected, |row| {
                row.hover(|row| row.bg(theme.muted.opacity(0.5)))
            })
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.select_acl(selected_acl.clone(), cx);
            }))
            .child(div().size(px(7.0)).rounded_full().bg(if selected {
                theme.accent
            } else {
                theme.muted_foreground
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(div().text_sm().truncate().child(acl.principal))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(format!(
                                "{} / {} · {} · {} · {}",
                                acl.resource_type.label(),
                                acl.resource_name,
                                acl.pattern_type.label(),
                                acl.operation.label(),
                                acl.permission.label()
                            )),
                    ),
            )
            .child(
                div()
                    .max_w(px(110.0))
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(host),
            )
    }

    fn render_acl_detail(
        &self,
        acl: &KafkaAcl,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let delete_disabled = !self.acl_delete_allowed(cx);
        v_flex()
            .id("kafka-acl-detail")
            .debug_selector(|| "kafka-acl-detail".into())
            .min_w_0()
            .min_h_0()
            .gap(px(10.0))
            .p(px(14.0))
            .border_1()
            .border_color(theme.border)
            .rounded(px(6.0))
            .when(compact, |panel| panel.w_full().h(px(300.0)).flex_none())
            .when(!compact, |panel| panel.flex_1().h_full())
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child("ACL 详情"),
                    )
                    .child(
                        operlith_ui::clickable_button("kafka-acl-delete")
                            .debug_selector(|| "kafka-acl-delete".into())
                            .danger()
                            .small()
                            .icon(IconName::Delete)
                            .label("删除")
                            .disabled(delete_disabled)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.begin_delete_acl(window, cx);
                            })),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        v_flex()
                            .id("kafka-acl-detail-scroll")
                            .debug_selector(|| "kafka-acl-detail-scroll".into())
                            .min_w_0()
                            .min_h_0()
                            .flex_1()
                            .overflow_y_scroll()
                            .track_scroll(&self.acl_detail_scroll)
                            .gap(px(8.0))
                            .child(acl_detail_row("Principal", &acl.principal, &theme))
                            .child(acl_detail_row("Host", &acl.host, &theme))
                            .child(acl_detail_row(
                                "Resource Type",
                                acl.resource_type.label(),
                                &theme,
                            ))
                            .child(acl_detail_row("Resource Name", &acl.resource_name, &theme))
                            .child(acl_detail_row("Pattern", acl.pattern_type.label(), &theme))
                            .child(acl_detail_row("Operation", acl.operation.label(), &theme))
                            .child(acl_detail_row("Permission", acl.permission.label(), &theme)),
                    )
                    .child(
                        div()
                            .id("kafka-acl-detail-v-scrollbar")
                            .debug_selector(|| "kafka-acl-detail-v-scrollbar".into())
                            .w(px(16.0))
                            .h_full()
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.acl_detail_scroll)
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            )
    }
}

fn acl_detail_row(
    label: &'static str,
    value: &str,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    v_flex()
        .w_full()
        .min_w_0()
        .flex_none()
        .gap(px(2.0))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .whitespace_normal()
                .child(value.to_owned()),
        )
}
