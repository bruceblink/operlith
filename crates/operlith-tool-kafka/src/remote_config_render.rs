use super::*;

impl KafkaView {
    pub(super) fn render_topic_config(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let valid = self.topic_config_target_matches(cx);
        v_flex()
            .id("kafka-topic-config")
            .debug_selector(|| "kafka-topic-config".into())
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(14.0))
            .gap(px(8.0))
            .child(
                operlith_ui::clickable_button("kafka-config-back-to-topics")
                    .debug_selector(|| "kafka-config-back-to-topics".into())
                    .ghost()
                    .small()
                    .label("返回 Topics")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.navigate_to_section(KafkaSection::Topics, window, cx);
                    })),
            )
            .when(valid, |page| {
                page.child(self.render_remote_config(window, cx))
            })
            .when(!valid, |page| {
                page.child(super::render_message_workspace::message_state_hint(
                    "kafka-topic-config-no-target",
                    operlith_ui::pulse_ui::PulseStatus::Unavailable,
                    "未选中 Topic",
                    "请返回 Topics 并选择要查看配置的资源。",
                    cx,
                ))
            })
    }

    fn render_remote_config(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let compact = kafka_main_content_width(window) < 900.0;
        let read_disabled = self.config_read_blocked();
        let scope_matches = self.config_scope_matches(cx);
        let has_entries = scope_matches && !self.config_entries.is_empty();
        let stale = scope_matches && !self.config_snapshot_current;
        let controls = h_flex()
            .id("kafka-config-query")
            .debug_selector(|| "kafka-config-query".into())
            .w_full()
            .min_w_0()
            .gap(px(8.0))
            .items_center()
            .when(compact, |row| row.flex_col().items_stretch())
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Topic"),
                    )
                    .child(
                        operlith_ui::SelectableText::new(
                            "kafka-config-topic-name",
                            self.selected_topic.clone().unwrap_or_default(),
                        )
                        .w_full()
                        .text_sm(),
                    ),
            )
            .child(
                operlith_ui::clickable_button("kafka-config-read")
                    .debug_selector(|| "kafka-config-read".into())
                    .outline()
                    .small()
                    .icon(IconName::Search)
                    .label(if self.loading_configs {
                        "读取中"
                    } else {
                        "读取配置"
                    })
                    .flex_none()
                    .when(compact, |button| button.w_full())
                    .disabled(read_disabled)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.load_configs(window, cx);
                    })),
            );

        let editor = if let Some(key) = self
            .editing_config_key
            .clone()
            .filter(|_| scope_matches && self.read_only.allows_admin())
        {
            let can_modify = self.config_write_allowed(&key, cx);
            let submit_key = key.clone();
            v_flex()
                .id("kafka-config-editor")
                .debug_selector(|| "kafka-config-editor".into())
                .w_full()
                .min_w_0()
                .gap(px(8.0))
                .p(px(10.0))
                .border_1()
                .border_color(theme.accent.opacity(0.4))
                .rounded(px(6.0))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.accent)
                                .truncate()
                                .child(format!("准备设置：{key}")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("修改后提交确认"),
                        ),
                )
                .child(field(
                    "新值",
                    Input::new(&self.config_value).small().disabled(!can_modify),
                    0.0,
                ))
                .child(
                    operlith_ui::clickable_button("kafka-config-submit")
                        .debug_selector(|| "kafka-config-submit".into())
                        .small()
                        .primary()
                        .label("提交设置")
                        .disabled(!can_modify)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.begin_config_update(
                                KafkaConfigUpdateOperation::Set,
                                submit_key.clone(),
                                window,
                                cx,
                            );
                        })),
                )
                .when(!can_modify, |panel| {
                    panel.child(
                        div()
                            .text_xs()
                            .text_color(theme.warning)
                            .child("该配置项当前不可修改"),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let list_header = if compact {
            div().into_any_element()
        } else {
            h_flex()
                .id("kafka-config-list-header")
                .debug_selector(|| "kafka-config-list-header".into())
                .w_full()
                .items_center()
                .gap(px(10.0))
                .px(px(12.0))
                .py(px(8.0))
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(div().w(px(240.0)).flex_none().child("配置键"))
                .child(div().flex_1().min_w_0().child("当前值"))
                .child(div().w(px(130.0)).flex_none().child("来源"))
                .child(div().w(px(60.0)).flex_none().child("状态"))
                .child(div().w(px(150.0)).flex_none().child("操作"))
                .pr(px(28.0))
                .into_any_element()
        };

        let list = if self.loading_configs && !has_entries {
            let skeleton_columns = if compact {
                vec![Some(120.0), None, Some(72.0)]
            } else {
                vec![Some(240.0), None, Some(130.0), Some(60.0), Some(150.0)]
            };
            v_flex()
                .id("kafka-config-loading")
                .debug_selector(|| "kafka-config-loading".into())
                .w_full()
                .min_w_0()
                .h(px(if compact { 340.0 } else { 440.0 }))
                .border_1()
                .border_color(theme.border)
                .rounded(px(6.0))
                .overflow_hidden()
                .child(loading_transition(
                    skeleton_table(&theme, if compact { 4 } else { 6 }, &skeleton_columns),
                    "kafka-config-loading-transition",
                ))
                .into_any_element()
        } else if !has_entries {
            let (selector, title, description) = if self.config_error.is_some() {
                (
                    "kafka-config-unavailable",
                    "尚无可用配置",
                    "读取失败，请重试",
                )
            } else if scope_matches && self.config_snapshot_current {
                (
                    "kafka-config-empty",
                    "无配置项",
                    "本次 Broker 查询未返回配置项",
                )
            } else {
                (
                    "kafka-config-unread",
                    "尚未读取 Kafka 配置",
                    "选择 Topic 或 Broker，输入资源名称后读取",
                )
            };
            v_flex()
                .id(selector)
                .debug_selector(move || selector.into())
                .h(px(if compact { 340.0 } else { 440.0 }))
                .items_center()
                .justify_center()
                .gap(px(5.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(description),
                )
                .into_any_element()
        } else {
            uniform_list(
                "kafka-config-list",
                self.config_entries.len(),
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    range
                        .filter_map(|index| this.config_entries.get(index).cloned())
                        .map(|entry| this.render_config_entry(entry, compact, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.config_list_scroll)
            .id("kafka-config-list")
            .debug_selector(|| "kafka-config-list".into())
            .w_full()
            .min_w_0()
            .h(px(if compact { 340.0 } else { 440.0 }))
            .border_1()
            .border_color(theme.border)
            .rounded(px(6.0))
            .into_any_element()
        };

        let list_panel = h_flex()
            .id("kafka-config-list-panel")
            .debug_selector(|| "kafka-config-list-panel".into())
            .w_full()
            .min_w_0()
            .items_stretch()
            .child(div().flex_1().min_w_0().child(list))
            .when(has_entries, |panel| {
                panel.child(
                    div()
                        .id("kafka-config-list-v-scrollbar")
                        .debug_selector(|| "kafka-config-list-v-scrollbar".into())
                        .w(px(16.0))
                        .flex_none()
                        .bg(theme.scrollbar)
                        .child(
                            Scrollbar::vertical(&self.config_list_scroll)
                                .mode(ScrollbarMode::Always),
                        ),
                )
            });
        let detail = self
            .selected_config_key
            .as_ref()
            .filter(|_| scope_matches)
            .and_then(|key| self.config_entries.iter().find(|entry| &entry.key == key))
            .map(|entry| self.render_config_detail(entry, cx).into_any_element());
        v_flex()
            .id("kafka-remote-config")
            .debug_selector(|| "kafka-remote-config".into())
            .w_full()
            .min_w_0()
            .gap(px(10.0))
            .pt(px(10.0))
            .border_t_1()
            .border_color(theme.border)
            .child(section_heading(
                "Topic 配置",
                "配置来源由 Kafka Admin API 返回；只显示当前有效值，敏感值不会回显。",
                &theme,
            ))
            .child(controls)
            .when_some(self.config_error.as_ref(), |panel, error| {
                panel.child(
                    div()
                        .id("kafka-config-error")
                        .debug_selector(|| "kafka-config-error".into())
                        .role(gpui_kit::Role::Alert)
                        .w_full()
                        .min_w_0()
                        .max_h(px(92.0))
                        .overflow_y_scroll()
                        .child(
                            operlith_ui::pulse_ui::pulse_status_notice_with_label(
                                operlith_ui::pulse_ui::PulseStatus::Failed,
                                "配置操作未成功",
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
                        "配置非最新，仅供浏览；成功读取前禁止修改。",
                        cx,
                    )
                    .id("kafka-config-stale")
                    .debug_selector(|| "kafka-config-stale".into())
                    .role(gpui_kit::Role::Status),
                )
            })
            .when(has_entries || self.loading_configs, |panel| {
                panel.child(list_header)
            })
            .child(list_panel)
            .when_some(detail, |panel, detail| panel.child(detail))
            .child(editor)
            .child(div().text_xs().text_color(theme.muted_foreground).child(
                if self.read_only.allows_admin() {
                    "仅动态且非敏感配置可修改；每次设置或删除覆盖前都会再次确认。"
                } else {
                    "当前为只读保护；读取配置不会修改 Kafka，写入入口保持禁用。"
                },
            ))
    }
}

#[path = "remote_config_entries.rs"]
mod remote_config_entries;
