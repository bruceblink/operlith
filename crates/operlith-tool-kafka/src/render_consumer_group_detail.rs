use super::render_consumer_group_helpers::{
    consumer_member_row, consumer_offset_page, consumer_offset_row, empty_group_message,
    group_metric, observed_group_topic_summary, summarize_lag,
};
use super::*;

impl KafkaView {
    pub(super) fn render_consumer_group_detail(
        &self,
        group: &KafkaConsumerGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let offset_count = group.offsets.len();
        let (offset_page, offset_pages, offset_range) =
            consumer_offset_page(offset_count, self.consumer_group_offset_page_index);
        let assignment_count = group
            .members
            .iter()
            .map(|member| member.assigned_partitions.len())
            .sum::<usize>();
        let snapshot_current = self.consumer_groups_loaded
            && self.consumer_group_error.is_none()
            && !self.loading_consumer_groups
            && !self.loading_runtime;
        let reset_disabled =
            self.admin_write_blocked() || !snapshot_current || group.offsets.is_empty();
        let (topic_count, topic_summary) = observed_group_topic_summary(group);
        let lag = summarize_lag(&group.offsets);
        let lag_total = if lag.known == 0 {
            "未知".to_owned()
        } else {
            lag.total.to_string()
        };
        let mut member_rows = operlith_ui::workbench_panel(cx)
            .id("kafka-consumer-group-members")
            .debug_selector(|| "kafka-consumer-group-members".into())
            .flex_none()
            .p_0();
        if group.members.is_empty() {
            member_rows = member_rows.child(empty_group_message("当前没有活跃成员", &theme));
        } else {
            for member in &group.members {
                member_rows = member_rows.child(consumer_member_row(member, &theme));
            }
        }
        let mut offset_rows = operlith_ui::workbench_panel(cx)
            .id("kafka-consumer-group-offset-rows")
            .debug_selector(|| "kafka-consumer-group-offset-rows".into())
            .flex_none()
            .p_0();
        for offset in &group.offsets[offset_range.clone()] {
            let browse_action = offset
                .committed_offset
                .filter(|value| *value >= 0 && offset.partition >= 0)
                .map(|committed_offset| {
                    let topic = offset.topic.clone();
                    let partition = offset.partition;
                    let selector = format!(
                        "kafka-consumer-group-browse-{}-{}-{}",
                        offset.topic,
                        partition,
                        committed_offset.max(0)
                    );
                    operlith_ui::clickable_button(SharedString::from(selector.clone()))
                        .debug_selector(move || selector.clone())
                        .ghost()
                        .xsmall()
                        .icon(IconName::Search)
                        .label("浏览")
                        .tooltip("从已提交 Offset 浏览消息")
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_consumer_group_offset_messages(
                                topic.clone(),
                                partition,
                                committed_offset,
                                window,
                                cx,
                            );
                        }))
                        .into_any_element()
                });
            offset_rows = offset_rows.child(consumer_offset_row(offset, &theme, browse_action));
        }
        if group.offsets.is_empty() {
            offset_rows = offset_rows.child(empty_group_message("当前没有已提交 Offset", &theme));
        }
        let header = h_flex()
            .id("kafka-consumer-group-detail-header")
            .debug_selector(|| "kafka-consumer-group-detail-header".into())
            .w_full()
            .min_w_0()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .child(
                operlith_ui::clickable_button("kafka-consumer-group-detail-copy")
                    .debug_selector(|| "kafka-consumer-group-detail-copy".into())
                    .ghost()
                    .xsmall()
                    .icon(IconName::Copy)
                    .tooltip("复制消费者组 ID")
                    .on_click(cx.listener({
                        let group_id = group.group_id.clone();
                        move |_, _: &ClickEvent, window, cx| {
                            operlith_ui::copy_text_with_notification(group_id.clone(), window, cx);
                        }
                    })),
            )
            .child(
                div()
                    .id("kafka-consumer-group-detail-name")
                    .debug_selector(|| "kafka-consumer-group-detail-name".into())
                    .flex_1()
                    .min_w_0()
                    .child(
                        operlith_ui::SelectableText::new(
                            "kafka-consumer-group-detail-selectable-name",
                            group.group_id.clone(),
                        )
                        .w_full()
                        .text_sm(),
                    ),
            );
        let content = v_flex()
            .id("kafka-consumer-group-detail-scroll")
            .debug_selector(|| "kafka-consumer-group-detail-scroll".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(px(10.0))
            .p(px(2.0))
            .overflow_y_scroll()
            .track_scroll(&self.consumer_group_detail_scroll)
            .when(!snapshot_current, |panel| {
                panel.child(
                    operlith_ui::pulse_ui::pulse_status_notice_with_label(
                        operlith_ui::pulse_ui::PulseStatus::Warming,
                        "已有快照",
                        "非最新读取结果，仅供浏览；成功刷新前禁止重置 Offset。",
                        cx,
                    )
                    .id("kafka-consumer-group-stale")
                    .debug_selector(|| "kafka-consumer-group-stale".into())
                    .role(gpui_kit::Role::Status)
                    .flex_none()
                    .whitespace_normal(),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(group_metric(
                        "状态",
                        group.state.as_deref().unwrap_or("未知"),
                        &theme,
                    ))
                    .child(group_metric(
                        "成员",
                        &group.members.len().to_string(),
                        &theme,
                    ))
                    .child(group_metric(
                        "已观测 Topic",
                        &topic_count.to_string(),
                        &theme,
                    )),
            )
            .child(
                v_flex()
                    .id("kafka-consumer-group-observed-topics")
                    .debug_selector(|| "kafka-consumer-group-observed-topics".into())
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .gap(px(3.0))
                    .child(section_heading(
                        "已观测 Topic",
                        "来自成员分配和位点快照，不代表完整的当前订阅。",
                        &theme,
                    ))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_xs()
                            .whitespace_normal()
                            .child(topic_summary),
                    ),
            )
            .child(section_heading(
                "已提交 Offset",
                "Lag = 末尾 Offset - 已提交 Offset；未知及负值不计入有效合计",
                &theme,
            ))
            .child(
                operlith_ui::workbench_panel(cx)
                    .id("kafka-consumer-group-lag-summary")
                    .debug_selector(|| "kafka-consumer-group-lag-summary".into())
                    .role(gpui_kit::Role::Status)
                    .flex_none()
                    .gap(px(4.0))
                    .p(px(10.0))
                    .child(
                        div()
                            .text_sm()
                            .whitespace_normal()
                            .child(format!("已知 Lag 合计：{lag_total}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .whitespace_normal()
                            .child(format!(
                                "有效 {} / {} · 未知 {} · 负值 {}",
                                lag.known, offset_count, lag.unknown, lag.negative
                            )),
                    ),
            )
            .when(self.read_only.allows_admin(), |panel| {
                panel.child(
                    v_flex()
                        .id("kafka-consumer-group-reset-section")
                        .debug_selector(|| "kafka-consumer-group-reset-section".into())
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .gap(px(6.0))
                        .child(
                            operlith_ui::clickable_button("kafka-consumer-group-reset-toggle")
                                .debug_selector(|| "kafka-consumer-group-reset-toggle".into())
                                .outline()
                                .small()
                                .label(if self.consumer_group_reset_expanded {
                                    "收起 Offset 重置"
                                } else {
                                    "Offset 重置…"
                                })
                                .disabled(reset_disabled && !self.consumer_group_reset_expanded)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.consumer_group_reset_expanded =
                                        !this.consumer_group_reset_expanded;
                                    cx.notify();
                                })),
                        )
                        .when(self.consumer_group_reset_expanded, |section| {
                            section
                                .child(section_heading(
                                    "Offset 重置",
                                    "先停止该组消费者；重置全部已读取 Offset 前必须确认。",
                                    &theme,
                                ))
                                .child(self.render_consumer_group_reset_actions(reset_disabled, cx))
                        }),
                )
            })
            .when(offset_pages > 1, |panel| {
                panel.child(self.render_consumer_offset_pagination(
                    offset_page,
                    offset_pages,
                    offset_range.clone(),
                    offset_count,
                    cx,
                ))
            })
            .child(offset_rows)
            .child(section_heading(
                "成员与分配",
                format!(
                    "{} 个分配 Partition · 协议：{}",
                    assignment_count,
                    group.protocol.as_deref().unwrap_or("未知")
                ),
                &theme,
            ))
            .child(member_rows);
        v_flex()
            .id("kafka-consumer-group-detail")
            .debug_selector(|| "kafka-consumer-group-detail".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(px(8.0))
            .child(header)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_stretch()
                    .child(content)
                    .child(
                        div()
                            .id("kafka-consumer-group-detail-v-scrollbar")
                            .debug_selector(|| "kafka-consumer-group-detail-v-scrollbar".into())
                            .w(px(16.0))
                            .h_full()
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.consumer_group_detail_scroll)
                                    .id("kafka-consumer-group-detail-v-scrollbar-control")
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            )
    }

    fn render_consumer_offset_pagination(
        &self,
        page: usize,
        pages: usize,
        range: Range<usize>,
        total: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let previous = page.saturating_sub(1);
        let next = page.saturating_add(1);
        operlith_ui::responsive_toolbar()
            .id("kafka-consumer-offset-pagination")
            .debug_selector(|| "kafka-consumer-offset-pagination".into())
            .flex_none()
            .child(
                operlith_ui::clickable_button("kafka-consumer-offset-previous")
                    .debug_selector(|| "kafka-consumer-offset-previous".into())
                    .ghost()
                    .small()
                    .icon(IconName::ChevronLeft)
                    .tooltip("上一页 Offset")
                    .disabled(page == 0)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_consumer_group_offset_page(previous, cx);
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "第 {} / {} 页 · {}–{} / {} 条",
                        page + 1,
                        pages,
                        range.start + 1,
                        range.end,
                        total
                    )),
            )
            .child(
                operlith_ui::clickable_button("kafka-consumer-offset-next")
                    .debug_selector(|| "kafka-consumer-offset-next".into())
                    .ghost()
                    .small()
                    .icon(IconName::ChevronRight)
                    .tooltip("下一页 Offset")
                    .disabled(next >= pages)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_consumer_group_offset_page(next, cx);
                    })),
            )
    }
}
