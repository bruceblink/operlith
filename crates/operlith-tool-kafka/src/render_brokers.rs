use super::*;

impl KafkaView {
    pub(super) fn render_broker_table(
        &self,
        metadata: &KafkaClusterMetadata,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let mut rows = operlith_ui::workbench_panel(cx).p_0();
        for broker in metadata.brokers.iter().take(100) {
            rows = rows.child(broker_row(broker, &theme));
        }
        if metadata.brokers.len() > 100 {
            rows = rows.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .text_xs()
                    .text_color(theme.warning)
                    .child("Broker 数量过多，仅展示前 100 个"),
            );
        }
        rows
    }

    pub(super) fn render_broker_health(
        &self,
        metadata: &KafkaClusterMetadata,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (status, status_color) = if self.loading_runtime {
            ("正在刷新 Metadata", theme.warning)
        } else if self.runtime_error.is_some() {
            ("同步未完整成功，展示已有元数据", theme.warning)
        } else {
            ("Metadata API 已读取", theme.success)
        };
        let snapshot_broker_status = match self
            .metrics_snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.cluster.broker_count)
        {
            Some(count) if count == metadata.brokers.len() => {
                format!("{} 个 · 与元数据一致", count)
            }
            Some(count) => format!(
                "{} 个 · 与元数据不一致（元数据 {} 个）",
                count,
                metadata.brokers.len()
            ),
            None => "未知 · 快照未提供".into(),
        };

        v_flex()
            .id("kafka-overview-broker-health")
            .debug_selector(|| "kafka-overview-broker-health".into())
            .w_full()
            .min_w_0()
            .gap(px(8.0))
            .child(
                h_flex()
                    .id("kafka-overview-broker-health-status")
                    .debug_selector(|| "kafka-overview-broker-health-status".into())
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .size(px(8.0))
                            .flex_none()
                            .rounded_full()
                            .bg(status_color),
                    )
                    .child(
                        div()
                            .debug_selector(|| "kafka-overview-broker-health-status-label".into())
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(status_color)
                            .truncate()
                            .whitespace_nowrap()
                            .child(status),
                    ),
            )
            .child(
                h_flex()
                    .id("kafka-overview-broker-health-details")
                    .debug_selector(|| "kafka-overview-broker-health-details".into())
                    .w_full()
                    .min_w_0()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(broker_health_value(
                        "元数据 Broker",
                        format!("{} 个", metadata.brokers.len()),
                        &theme,
                    ))
                    .child(broker_health_value(
                        "指标快照 Broker",
                        snapshot_broker_status,
                        &theme,
                    ))
                    .child(broker_health_value(
                        "Broker 运行指标",
                        "见独立运行指标区；未采集值不代表零".into(),
                        &theme,
                    )),
            )
    }

    pub(super) fn render_cluster_summary(
        &self,
        metadata: &KafkaClusterMetadata,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        operlith_ui::workbench_panel(cx)
            .w_full()
            .gap(px(10.0))
            .child(summary_row(
                "Cluster ID",
                metadata.cluster_id.as_deref().unwrap_or("未知"),
                &theme,
            ))
            .child(summary_row(
                "Controller",
                &display_option_i32(metadata.controller_id),
                &theme,
            ))
            .child(summary_row(
                "Kafka 版本",
                metadata.kafka_version.as_deref().unwrap_or("未知"),
                &theme,
            ))
            .child(summary_row(
                "读取模式",
                "只读，不提交 Consumer Offset",
                &theme,
            ))
    }

    pub(super) fn render_topic_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        if self.topics.is_empty() {
            return operlith_ui::workbench_panel(cx)
                .w_full()
                .items_center()
                .p(px(18.0))
                .child(div().text_xs().text_color(theme.muted_foreground).child(
                    if self.topics_loaded {
                        "本次已读取列表没有 Topic"
                    } else {
                        "尚未取得 Topic 列表，请刷新元数据"
                    },
                ));
        }
        let mut rows = operlith_ui::workbench_panel(cx).p_0();
        for (index, topic) in self.topics.iter().take(8).enumerate() {
            let name_selector = format!("kafka-overview-topic-preview-name-{index}");
            let partition_selector = format!("kafka-overview-topic-preview-partitions-{index}");
            rows = rows.child(
                h_flex()
                    .debug_selector(move || format!("kafka-overview-topic-preview-row-{index}"))
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(12.0))
                    .py(px(9.0))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .debug_selector(move || name_selector.clone())
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_sm()
                            .child(topic.name.clone()),
                    )
                    .child(
                        div()
                            .debug_selector(move || partition_selector.clone())
                            .flex_none()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!("{} partitions", topic.partitions.len())),
                    ),
            );
        }
        rows
    }
}

fn broker_health_value(
    label: &'static str,
    value: String,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w(px(132.0))
        .gap(px(2.0))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(div().min_w_0().text_xs().whitespace_normal().child(value))
}
