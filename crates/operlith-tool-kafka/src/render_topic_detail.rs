use super::*;
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_badge_with_label};

impl KafkaView {
    pub(super) fn render_topic_detail(
        &self,
        topic: &KafkaTopic,
        compact: bool,
        compact_height: f32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let admin_disabled = self.admin_write_blocked();
        let mut rows = operlith_ui::workbench_panel(cx).flex_none().p_0();
        if topic.partitions.is_empty() {
            rows = rows.child(
                operlith_ui::pulse_ui::pulse_status_notice_with_label(
                    PulseStatus::Unavailable,
                    "无 Partition 数据",
                    "当前 Topic 快照未提供 Partition。",
                    cx,
                )
                .id("kafka-topic-partitions-empty")
                .debug_selector(|| "kafka-topic-partitions-empty".into())
                .role(gpui_kit::Role::Status)
                .whitespace_normal(),
            );
        }
        for partition in topic.partitions.iter().take(MAX_VISIBLE_PARTITIONS) {
            let partition_id = partition.id;
            let topic_name = topic.name.clone();
            let selector = format!("kafka-topic-partition-browse-{partition_id}");
            let (status, label) = partition_metadata_status(partition);
            rows = rows.child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(partition_row(partition, &theme))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .items_center()
                            .flex_wrap()
                            .justify_between()
                            .gap(px(6.0))
                            .px(px(12.0))
                            .pb(px(8.0))
                            .child(pulse_status_badge_with_label(status, label, cx))
                            .child(
                                operlith_ui::clickable_button(SharedString::from(selector.clone()))
                                    .debug_selector(move || selector.clone())
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Search)
                                    .label("浏览此 Partition")
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            this.open_partition_messages(
                                                topic_name.clone(),
                                                partition_id,
                                                window,
                                                cx,
                                            );
                                        },
                                    )),
                            ),
                    ),
            );
        }
        if topic.partitions.len() > MAX_VISIBLE_PARTITIONS {
            rows = rows.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .text_xs()
                    .text_color(theme.warning)
                    .child(format!(
                        "Partition 数量过多，仅展示前 {} 个",
                        MAX_VISIBLE_PARTITIONS
                    )),
            );
        }
        v_flex()
            .debug_selector(|| "kafka-topic-detail".into())
            .when(compact, |panel| {
                panel.w_full().h(px(compact_height)).flex_none().min_w_0()
            })
            .when(!compact, |panel| panel.w(px(390.0)).flex_none().h_full())
            .min_h_0()
            .gap(px(8.0))
            .child(section_heading(
                "Topic 详情",
                format!(
                    "{} · {} 个 Partition（显示 {} 个）",
                    if topic.internal {
                        "内部 Topic"
                    } else {
                        "用户 Topic"
                    },
                    topic.partitions.len(),
                    topic.partitions.len().min(MAX_VISIBLE_PARTITIONS)
                ),
                &theme,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("kafka-topic-detail-name")
                            .debug_selector(|| "kafka-topic-detail-name".into())
                            .flex_1()
                            .min_w_0()
                            .child(
                                operlith_ui::SelectableText::new(
                                    "kafka-topic-detail-selectable-name",
                                    topic.name.clone(),
                                )
                                .w_full()
                                .text_sm(),
                            ),
                    )
                    .child(
                        operlith_ui::clickable_button("kafka-topic-detail-copy")
                            .debug_selector(|| "kafka-topic-detail-copy".into())
                            .ghost()
                            .xsmall()
                            .icon(IconName::Copy)
                            .tooltip("复制 Topic 名称")
                            .on_click(cx.listener({
                                let name = topic.name.clone();
                                move |_, _: &ClickEvent, window, cx| {
                                    operlith_ui::copy_text_with_notification(
                                        name.clone(),
                                        window,
                                        cx,
                                    );
                                }
                            })),
                    ),
            )
            .child(
                h_flex()
                    .id("kafka-partition-viewport")
                    .debug_selector(|| "kafka-partition-viewport".into())
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        div()
                            .id("kafka-partition-scroll")
                            .debug_selector(|| "kafka-partition-scroll".into())
                            .h_full()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.topic_partition_scroll)
                            .child(rows),
                    )
                    .child(
                        div()
                            .id("kafka-partition-v-scrollbar")
                            .debug_selector(|| "kafka-partition-v-scrollbar".into())
                            .h_full()
                            .w(px(KAFKA_TOPIC_SCROLLBAR_WIDTH))
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.topic_partition_scroll)
                                    .id("kafka-partition-v-scrollbar-control")
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(8.0))
                    .child(field(
                        "目标 Partition 总数",
                        Input::new(&self.topic_target_partitions).small(),
                        0.0,
                    ))
                    .child(
                        operlith_ui::responsive_toolbar()
                            .debug_selector(|| "kafka-topic-actions".into())
                            .child(
                                operlith_ui::clickable_button("kafka-topic-expand")
                                    .debug_selector(|| "kafka-topic-expand".into())
                                    .outline()
                                    .small()
                                    .icon(IconName::Plus)
                                    .label("扩容")
                                    .disabled(admin_disabled || topic.internal)
                                    .tooltip("增加 Partition")
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.begin_expand_topic(window, cx);
                                    })),
                            )
                            .child(
                                operlith_ui::clickable_button("kafka-topic-delete")
                                    .debug_selector(|| "kafka-topic-delete".into())
                                    .danger()
                                    .small()
                                    .icon(IconName::Delete)
                                    .label("删除")
                                    .disabled(admin_disabled || topic.internal)
                                    .tooltip("删除 Topic")
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.begin_delete_topic(window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                operlith_ui::responsive_toolbar()
                    .child(
                        operlith_ui::clickable_button("kafka-open-topic-messages")
                            .debug_selector(|| "kafka-open-topic-messages".into())
                            .outline()
                            .small()
                            .icon(IconName::Search)
                            .label("浏览消息")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_topic_messages(window, cx);
                            })),
                    )
                    .child(
                        operlith_ui::clickable_button("kafka-open-topic-config")
                            .debug_selector(|| "kafka-open-topic-config".into())
                            .outline()
                            .small()
                            .label("Topic 配置")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_topic_config(window, cx);
                            })),
                    ),
            )
    }
}

/// Metadata coverage is not a live health probe; never infer health from missing fields.
fn partition_metadata_status(
    partition: &operlith_domain::entities::KafkaPartition,
) -> (PulseStatus, &'static str) {
    if partition.leader.is_none_or(|leader| leader < 0) {
        (PulseStatus::Unavailable, "Leader 未知")
    } else if partition.replicas.is_empty() {
        (PulseStatus::Unavailable, "副本信息未知")
    } else if partition
        .replicas
        .iter()
        .all(|id| partition.isr.contains(id))
        && partition
            .isr
            .iter()
            .all(|id| partition.replicas.contains(id))
    {
        (PulseStatus::Current, "ISR 覆盖全部副本")
    } else {
        (PulseStatus::Warming, "ISR 与副本不一致")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use operlith_domain::entities::KafkaPartition;

    #[test]
    fn partition_metadata_status_distinguishes_missing_and_incomplete_isr() {
        let mut partition = KafkaPartition {
            id: 0,
            leader: None,
            replicas: vec![1, 2],
            isr: vec![1, 2],
            low_watermark: None,
            high_watermark: None,
        };
        assert_eq!(partition_metadata_status(&partition).1, "Leader 未知");
        partition.leader = Some(1);
        assert_eq!(partition_metadata_status(&partition).1, "ISR 覆盖全部副本");
        partition.isr = vec![1];
        assert_eq!(partition_metadata_status(&partition).1, "ISR 与副本不一致");
        partition.isr = vec![1, 3];
        assert_eq!(partition_metadata_status(&partition).1, "ISR 与副本不一致");
        partition.replicas.clear();
        assert_eq!(partition_metadata_status(&partition).1, "副本信息未知");
    }
}
