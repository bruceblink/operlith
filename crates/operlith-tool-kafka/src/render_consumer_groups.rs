pub(super) use super::render_consumer_group_helpers::matching_consumer_group_indices;
use super::*;

impl KafkaView {
    pub(super) fn render_consumer_groups(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let compact = kafka_main_content_width(window) < 900.0;
        let query = value(&self.consumer_group_search, cx).to_lowercase();
        let visible_indices = matching_consumer_group_indices(&self.consumer_groups, &query);
        let selected_group = self.selected_consumer_group.as_ref().and_then(|group_id| {
            self.consumer_groups
                .iter()
                .find(|group| &group.group_id == group_id)
        });
        let loading = self.loading_runtime || self.loading_consumer_groups;
        let initial_loading = loading && self.consumer_groups.is_empty();
        let visible_count = visible_indices.len();
        let selection_filtered = selected_group.is_some_and(|group| {
            !query.is_empty() && !group.group_id.to_lowercase().contains(&query)
        });
        let list_body = if initial_loading {
            v_flex()
                .id("kafka-consumer-group-loading")
                .debug_selector(|| "kafka-consumer-group-loading".into())
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(loading_transition(
                    skeleton_table(&theme, 6, &[Some(8.0), None, Some(88.0), Some(28.0)]),
                    "kafka-consumer-group-loading-transition",
                ))
                .into_any_element()
        } else if visible_indices.is_empty() {
            let (selector, label, message) = if !self.consumer_groups.is_empty() {
                (
                    "kafka-consumer-group-no-match",
                    "无匹配消费者组",
                    "清除筛选可恢复已有列表。",
                )
            } else if self.consumer_groups_loaded {
                (
                    "kafka-consumer-group-empty",
                    "空列表",
                    "本次读取未返回消费者组。",
                )
            } else {
                (
                    "kafka-consumer-group-unavailable",
                    "尚无读取结果",
                    "刷新消费者组以取得数据。",
                )
            };
            super::render_message_workspace::message_state_hint(
                selector,
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                label,
                message,
                cx,
            )
        } else {
            uniform_list(
                "kafka-consumer-group-rows",
                visible_indices.len(),
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    range
                        .filter_map(|index| {
                            let group_index = *visible_indices.get(index)?;
                            let group = this.consumer_groups.get(group_index)?.clone();
                            let selected =
                                this.selected_consumer_group.as_ref() == Some(&group.group_id);
                            Some(
                                this.render_consumer_group_row(group, selected, cx)
                                    .into_any_element(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.consumer_group_scroll)
            .w_full()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .into_any_element()
        };
        let list_height = (f32::from(window.viewport_size().height) - 360.0).clamp(150.0, 230.0);
        let group_summary = if initial_loading {
            "正在读取消费者组…".into()
        } else if loading {
            "正在刷新；已有快照仅供浏览".into()
        } else if self.consumer_group_error.is_some() {
            format!("读取失败 · 保留 {} 个组", self.consumer_groups.len())
        } else if self.consumer_groups_loaded {
            format!(
                "已读取 {} 个组 · 匹配 {visible_count} 个",
                self.consumer_groups.len()
            )
        } else if !self.consumer_groups.is_empty() {
            format!("已有 {} 个组 · 非最新快照", self.consumer_groups.len())
        } else {
            "尚未读取消费者组".into()
        };
        let list_panel = operlith_ui::workbench_panel(cx)
            .id("kafka-consumer-group-list")
            .debug_selector(|| "kafka-consumer-group-list".into())
            .p_0()
            .when(compact, |panel| {
                panel.w_full().h(px(list_height)).flex_none()
            })
            .when(!compact, |panel| panel.w(px(330.0)).h_full().flex_none())
            .child(
                v_flex()
                    .flex_none()
                    .gap(px(8.0))
                    .p(px(12.0))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_heading("消费者组", group_summary, &theme)),
                    )
                    .child(
                        operlith_ui::cleanable_input(
                            &self.consumer_group_search,
                            "kafka-consumer-group-search-clear",
                            false,
                            cx,
                        )
                        .small()
                        .prefix(
                            Icon::new(IconName::Search)
                                .small()
                                .text_color(theme.muted_foreground),
                        ),
                    ),
            )
            .when(selection_filtered, |panel| {
                panel.child(
                    div()
                        .id("kafka-consumer-group-selection-filtered")
                        .debug_selector(|| "kafka-consumer-group-selection-filtered".into())
                        .role(gpui_kit::Role::Status)
                        .w_full()
                        .min_w_0()
                        .p(px(8.0))
                        .flex_none()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .whitespace_normal()
                        .child("已选消费者组不匹配筛选；保留详情。"),
                )
            })
            .child(
                h_flex()
                    .id("kafka-consumer-group-list-scroll")
                    .debug_selector(|| "kafka-consumer-group-list-scroll".into())
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .flex_1()
                    .items_stretch()
                    .child(list_body)
                    .child(
                        div()
                            .id("kafka-consumer-group-v-scrollbar")
                            .debug_selector(|| "kafka-consumer-group-v-scrollbar".into())
                            .w(px(16.0))
                            .h_full()
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.consumer_group_scroll)
                                    .id("kafka-consumer-group-v-scrollbar-control")
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            );
        let detail = if initial_loading {
            v_flex()
                .id("kafka-consumer-group-detail-loading")
                .debug_selector(|| "kafka-consumer-group-detail-loading".into())
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(loading_transition(
                    skeleton_detail_panel(
                        &theme,
                        138.0,
                        236.0,
                        6,
                        &[None, Some(96.0), Some(96.0), Some(88.0)],
                    ),
                    "kafka-consumer-group-detail-loading-transition",
                ))
                .into_any_element()
        } else {
            selected_group
                .map(|group| {
                    self.render_consumer_group_detail(group, cx)
                        .into_any_element()
                })
                .unwrap_or_else(|| {
                    super::render_message_workspace::message_state_hint(
                        "kafka-consumer-group-detail-empty",
                        operlith_ui::pulse_ui::PulseStatus::Unavailable,
                        "尚无消费者组详情",
                        "选择消费者组查看成员、分配和 Offset。",
                        cx,
                    )
                })
        };
        v_flex()
            .id("kafka-consumer-groups")
            .debug_selector(|| "kafka-consumer-groups".into())
            .size_full()
            .min_w_0()
            .min_h_0()
            .p(px(18.0))
            .gap(px(12.0))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col().items_stretch())
                    .child(
                        v_flex()
                            .min_w_0()
                            .flex_1()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .child("消费者组"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("浏览成员及 Lag 不提交消费位点；重置 Offset 需单独确认"),
                            ),
                    )
                    .child(
                        operlith_ui::clickable_button("kafka-consumer-groups-refresh")
                            .debug_selector(|| "kafka-consumer-groups-refresh".into())
                            .outline()
                            .small()
                            .icon(IconName::Search)
                            .label("刷新")
                            .when(compact, |button| button.w_full())
                            .loading(self.loading_consumer_groups)
                            .disabled(
                                loading
                                    || self.consumer_group_operation
                                    || self.selected_cluster_id.is_none(),
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                if let Some(config) = this.selected_config() {
                                    this.load_consumer_groups(config, window, cx);
                                }
                            })),
                    ),
            )
            .when_some(self.consumer_group_error.as_ref(), |page, error| {
                page.child(
                    v_flex()
                        .id("kafka-consumer-group-error")
                        .debug_selector(|| "kafka-consumer-group-error".into())
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .max_h(px(92.0))
                        .overflow_y_scroll()
                        .child(
                            operlith_ui::pulse_ui::pulse_status_notice_with_label(
                                operlith_ui::pulse_ui::PulseStatus::Failed,
                                "读取失败",
                                error.clone(),
                                cx,
                            )
                            .id("kafka-consumer-group-error-notice")
                            .role(gpui_kit::Role::Alert)
                            .aria_label(error.clone())
                            .flex_none()
                            .whitespace_normal(),
                        ),
                )
            })
            .child(
                h_flex()
                    .debug_selector(|| "kafka-consumer-group-split".into())
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_stretch()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col())
                    .child(list_panel)
                    .child(detail),
            )
    }

    fn render_consumer_group_row(
        &self,
        group: KafkaConsumerGroup,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let group_id = group.group_id.clone();
        let debug_id = group_id.clone();
        let copy_id = group_id.clone();
        h_flex()
            .id(SharedString::from(format!(
                "kafka-consumer-group-row-{group_id}"
            )))
            .debug_selector(move || format!("kafka-consumer-group-row-{debug_id}"))
            .w_full()
            .min_w_0()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(10.0))
            .border_b_1()
            .border_color(theme.border)
            .when(selected, |row| row.bg(theme.accent.opacity(0.1)))
            .when(!selected, |row| {
                row.hover(|row| row.bg(theme.muted.opacity(0.5)))
            })
            .cursor_pointer()
            .on_click(cx.listener({
                let group_id = group_id.clone();
                move |this, _: &ClickEvent, _, cx| {
                    this.select_consumer_group(group_id.clone(), cx);
                }
            }))
            .child(div().size(px(7.0)).rounded_full().bg(if selected {
                theme.accent
            } else {
                theme.muted_foreground
            }))
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .gap(px(2.0))
                    .child(div().text_sm().truncate().child(group.group_id))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .min_w_0()
                            .truncate()
                            .child(format!(
                                "{} 成员 · {} Offset",
                                group.members.len(),
                                group.offsets.len()
                            )),
                    ),
            )
            .child(
                div()
                    .max_w(px(96.0))
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(group.state.unwrap_or_else(|| "未知".into())),
            )
            .child(
                operlith_ui::clickable_button(SharedString::from(format!(
                    "kafka-consumer-group-copy-{copy_id}"
                )))
                .debug_selector(move || format!("kafka-consumer-group-copy-{copy_id}"))
                .ghost()
                .xsmall()
                .icon(IconName::Copy)
                .tooltip("复制消费者组 ID")
                .on_click(cx.listener({
                    let group_id = group_id.clone();
                    move |_, _: &ClickEvent, window, cx| {
                        operlith_ui::copy_text_with_notification(group_id.clone(), window, cx);
                    }
                })),
            )
    }
}
