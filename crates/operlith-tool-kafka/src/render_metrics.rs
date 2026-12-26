use super::render_broker_metrics::render_broker_runtime_metrics;
use super::render_metrics_partition::render_partition_health;
use super::*;
impl KafkaView {
    /// 展示 Kafka 协议指标快照；外部 Broker 运行指标由独立数据源接入，不在此处猜测。
    pub(super) fn render_metrics_snapshot(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = cx.theme().clone();
        if std::env::var_os("OPERLITH_DEBUG_KAFKA_METRICS_MODE").is_some_and(|mode| mode == "shell")
        {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child("Kafka metrics shell loaded")
                .into_any_element();
        }
        let capabilities = self.service.transport_capabilities();
        let external_metrics_configured = self
            .selected_config()
            .is_some_and(|config| config.broker_metrics.endpoint.is_some());
        let compact = kafka_main_content_width(window) < 700.0;
        let controls = h_flex()
            .id("kafka-metrics-controls")
            .debug_selector(|| "kafka-metrics-controls".into())
            .min_w_0()
            .items_end()
            .gap(px(8.0))
            .when(compact, |row| row.w_full().flex_col().items_stretch())
            .when(!compact, |row| row.flex_none())
            .child(
                field(
                    "刷新间隔（秒）",
                    Input::new(&self.metrics_refresh_seconds_input).small(),
                    if compact { 0.0 } else { 100.0 },
                )
                .debug_selector(|| "kafka-metrics-refresh-interval".into()),
            )
            .child(
                operlith_ui::clickable_button("kafka-metrics-refresh")
                    .debug_selector(|| "kafka-metrics-refresh".into())
                    .outline()
                    .small()
                    .icon(IconName::Search)
                    .label("刷新指标")
                    .loading(self.metrics_loading)
                    .disabled(
                        !(capabilities.metrics_snapshot || external_metrics_configured)
                            || self.metrics_loading
                            || self.selected_cluster_id.is_none()
                            || self.loading_runtime
                            || self.testing
                            || self.saving
                            || self.deleting,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.refresh_metrics(window, cx);
                    })),
            );

        let status = if !capabilities.metrics_snapshot {
            ("当前构建未提供 Kafka 指标快照", theme.warning)
        } else if self.metrics_loading {
            ("正在采集 Kafka 指标快照", theme.warning)
        } else if self.metrics_error.is_some() {
            ("指标采集失败", theme.danger)
        } else if let Some(snapshot) = &self.metrics_snapshot {
            let color = match snapshot.state {
                KafkaMetricsSnapshotState::Ready => theme.success,
                KafkaMetricsSnapshotState::Partial
                | KafkaMetricsSnapshotState::NoData
                | KafkaMetricsSnapshotState::SourceNotConfigured => theme.warning,
                KafkaMetricsSnapshotState::PermissionDenied
                | KafkaMetricsSnapshotState::CollectionFailed => theme.danger,
            };
            (snapshot.state.label(), color)
        } else {
            ("尚未采集", theme.muted_foreground)
        };
        let diagnostic = self.metrics_error.clone().or_else(|| {
            self.metrics_snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.error.clone())
        });
        let status_text = if self.metrics_error.is_some() && self.metrics_snapshot.is_some() {
            "采集失败，保留已有快照".to_owned()
        } else {
            status.0.to_string()
        };
        let sample_time_label = if self.metrics_error.is_some() {
            "最近成功采集时间"
        } else {
            "采集时间"
        };
        let sample_info = self.metrics_snapshot.as_ref().map_or_else(
            || "采集时间：未知 · 来源：未采集".into(),
            |snapshot| {
                format!(
                    "{sample_time_label}：{} · 来源：{}",
                    snapshot.sampled_at.to_rfc3339(),
                    snapshot.source.label()
                )
            },
        );
        let status_indicator = h_flex()
            .debug_selector(|| "kafka-metrics-status-indicator".into())
            .min_w_0()
            .min_w(px(180.0))
            .items_center()
            .gap(px(8.0))
            .when(compact, |row| row.w_full())
            .when(!compact, |row| row.flex_1())
            .child(div().size(px(8.0)).rounded_full().bg(status.1))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .truncate()
                    .text_xs()
                    .text_color(status.1)
                    .child(status_text),
            );
        let status_row = h_flex()
            .id("kafka-metrics-status")
            .debug_selector(|| "kafka-metrics-status".into())
            .w_full()
            .min_w_0()
            .items_start()
            .flex_wrap()
            .gap(px(8.0))
            .when(compact, |row| row.flex_col().items_start())
            .child(status_indicator)
            .when(!compact, |row| row.child(div().flex_1().min_w_0()))
            .child(
                div()
                    .debug_selector(|| "kafka-metrics-sample-info".into())
                    .min_w_0()
                    .max_w(px(560.0))
                    .when(compact, |info| info.w_full())
                    .when(!compact, |info| info.w(px(480.0)).flex_none())
                    .when(compact, |info| info.whitespace_normal())
                    .when(!compact, |info| info.whitespace_nowrap().truncate())
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(sample_info),
            );

        let body = if std::env::var_os("OPERLITH_DEBUG_KAFKA_METRICS_MODE")
            .is_some_and(|mode| mode == "no-body")
        {
            v_flex().into_any_element()
        } else if self.metrics_loading && self.metrics_snapshot.is_none() {
            self.render_metrics_loading_body(&theme, compact, cx)
        } else {
            match self.metrics_snapshot.as_ref() {
                Some(snapshot) => self.render_metrics_snapshot_body(snapshot, &theme, compact, cx),
                None => v_flex()
                    .id("kafka-metrics-empty")
                    .debug_selector(|| "kafka-metrics-empty".into())
                    .w_full()
                    .items_center()
                    .py(px(18.0))
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(if capabilities.metrics_snapshot {
                        "选择集群后将显示 Broker、Partition、Lag 和速率快照"
                    } else {
                        "当前 Transport 未实现协议指标快照"
                    })
                    .into_any_element(),
            }
        };

        let broker_runtime = if std::env::var_os("OPERLITH_DEBUG_KAFKA_METRICS_MODE")
            .is_some_and(|mode| mode == "no-runtime")
        {
            v_flex().into_any_element()
        } else {
            render_broker_runtime_metrics(self, &theme, compact, cx)
        };

        operlith_ui::workbench_panel(cx)
            .id("kafka-overview-metrics-snapshot")
            .debug_selector(|| "kafka-overview-metrics-snapshot".into())
            .flex_none()
            .gap(px(10.0))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col().items_stretch())
                    .child(
                        v_flex()
                            .debug_selector(|| "kafka-metrics-heading".into())
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .child("Kafka 指标快照"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("协议 API 读取的可比较状态；缺失字段保留为未知"),
                            ),
                    )
                    .child(controls),
            )
            .child(status_row)
            .when_some(diagnostic, |view, message| {
                view.child(
                    v_flex()
                        .id("kafka-metrics-diagnostic-scroll")
                        .debug_selector(|| "kafka-metrics-diagnostic-scroll".into())
                        .w_full()
                        .min_w_0()
                        .max_h(px(112.0))
                        .flex_none()
                        .overflow_y_scroll()
                        .child(
                            operlith_ui::pulse_ui::pulse_status_notice_with_label(
                                operlith_ui::pulse_ui::PulseStatus::Failed,
                                "采集诊断",
                                message.clone(),
                                cx,
                            )
                            .id("kafka-metrics-diagnostic")
                            .role(gpui_kit::Role::Alert)
                            .aria_label(message)
                            .flex_none()
                            .whitespace_normal(),
                        ),
                )
            })
            .child(body)
            .child(broker_runtime)
            .into_any_element()
    }

    /// 首次采集尚未返回快照时，先用与正式明细相同的区块结构占位。
    fn render_metrics_loading_body(
        &self,
        theme: &gpui_kit::component::Theme,
        compact: bool,
        cx: &App,
    ) -> gpui_kit::AnyElement {
        let topic_columns = if compact {
            vec![None, Some(60.0), Some(64.0), Some(70.0)]
        } else {
            vec![None, Some(84.0), Some(84.0), Some(92.0)]
        };
        let partition_columns = if compact {
            vec![None, Some(66.0), Some(64.0), Some(64.0)]
        } else {
            vec![None, Some(92.0), Some(82.0), Some(76.0)]
        };
        let group_columns = if compact {
            vec![None, Some(62.0), Some(68.0), Some(68.0)]
        } else {
            vec![None, Some(76.0), Some(84.0), Some(84.0)]
        };
        let summary = h_flex()
            .id("kafka-metrics-loading-summary")
            .debug_selector(|| "kafka-metrics-loading-summary".into())
            .w_full()
            .min_w_0()
            .flex_wrap()
            .gap(px(8.0))
            .when(compact, |row| row.flex_col().items_stretch())
            .child(skeleton_metric_card(theme))
            .child(skeleton_metric_card(theme))
            .child(skeleton_metric_card(theme))
            .child(skeleton_metric_card(theme));
        let topics = operlith_ui::workbench_panel(cx)
            .id("kafka-metrics-topics")
            .debug_selector(|| "kafka-metrics-topics".into())
            .p_0()
            .child(skeleton_table(theme, 4, &topic_columns));
        let partitions = operlith_ui::workbench_panel(cx)
            .id("kafka-metrics-partition-health")
            .debug_selector(|| "kafka-metrics-partition-health".into())
            .p_0()
            .child(skeleton_table(theme, 4, &partition_columns));
        let groups = operlith_ui::workbench_panel(cx)
            .id("kafka-metrics-consumer-groups")
            .debug_selector(|| "kafka-metrics-consumer-groups".into())
            .p_0()
            .child(skeleton_table(theme, 3, &group_columns));
        let body = v_flex()
            .w_full()
            .min_w_0()
            .gap(px(12.0))
            .child(summary)
            .child(skeleton_section_heading(theme, 96.0, 228.0))
            .child(topics)
            .child(skeleton_section_heading(theme, 116.0, 220.0))
            .child(partitions)
            .child(skeleton_section_heading(theme, 106.0, 222.0))
            .child(groups);
        loading_transition(body, "kafka-metrics-loading-transition")
    }

    fn render_metrics_snapshot_body(
        &self,
        snapshot: &KafkaMetricsSnapshot,
        theme: &gpui_kit::component::Theme,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let cluster = &snapshot.cluster;
        let summary = h_flex()
            .id("kafka-metrics-cluster")
            .debug_selector(|| "kafka-metrics-cluster".into())
            .w_full()
            .min_w_0()
            .flex_wrap()
            .gap(px(8.0))
            .child(metric_value(
                "Broker",
                format_count(cluster.broker_count),
                theme,
            ))
            .child(metric_value(
                "Topic",
                format_count(cluster.topic_count),
                theme,
            ))
            .child(metric_value(
                "Partition",
                format_count(cluster.partition_count),
                theme,
            ))
            .child(metric_value("总 Lag", format_i64(cluster.total_lag), theme))
            .child(metric_value("最大 Lag", format_i64(cluster.max_lag), theme))
            .child(metric_value(
                "估算消息速率",
                format_rate(cluster.message_rate_per_second),
                theme,
            ))
            .child(metric_value(
                "异常副本",
                format_count(cluster.under_replicated_partitions),
                theme,
            ))
            .child(metric_value(
                "离线分区",
                format_count(cluster.offline_partitions),
                theme,
            ));
        let debug_mode = std::env::var("OPERLITH_DEBUG_KAFKA_METRICS_MODE").ok();
        if debug_mode.as_deref() == Some("summary") {
            return v_flex().w_full().child(summary).into_any_element();
        }

        let topic_panel = operlith_ui::workbench_panel(cx)
            .id("kafka-metrics-topics")
            .debug_selector(|| "kafka-metrics-topics".into())
            .p_0();
        let topic_rows = if snapshot.topics.is_empty() {
            topic_panel
                .child(empty_metrics_row("当前快照没有 Topic 数据", theme))
                .into_any_element()
        } else {
            let mut rows = topic_panel;
            for (index, topic) in snapshot.topics.iter().take(50).enumerate() {
                rows = rows.child(
                    h_flex()
                        .debug_selector(move || format!("kafka-metrics-topic-row-{index}"))
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .px(px(10.0))
                        .py(px(7.0))
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .debug_selector(move || format!("kafka-metrics-topic-name-{index}"))
                                .flex_1()
                                .min_w_0()
                                .when(compact, |name| name.flex_none().w_full())
                                .text_xs()
                                .truncate()
                                .child(topic.name.clone()),
                        )
                        .child(metric_cell(format_count(topic.partition_count), theme))
                        .child(metric_cell(format_i64(topic.high_watermark), theme))
                        .child(metric_cell(
                            format_rate(topic.message_rate_per_second),
                            theme,
                        ))
                        .child(metric_cell(
                            format!(
                                "异常 {} / 离线 {}",
                                format_count(topic.under_replicated_partitions),
                                format_count(topic.offline_partitions)
                            ),
                            theme,
                        )),
                );
            }
            if snapshot.topics.len() > 50 {
                rows = rows.child(
                    div()
                        .px(px(10.0))
                        .py(px(7.0))
                        .text_xs()
                        .text_color(theme.warning)
                        .child(format!(
                            "Topic 数量过多，仅展示前 50 个；完整快照仍保留 {} 个",
                            snapshot.topics.len()
                        )),
                );
            }
            rows.into_any_element()
        };
        if debug_mode.as_deref() == Some("topics") {
            return v_flex().w_full().child(topic_rows).into_any_element();
        }

        let group_panel = operlith_ui::workbench_panel(cx)
            .id("kafka-metrics-consumer-groups")
            .debug_selector(|| "kafka-metrics-consumer-groups".into())
            .p_0();
        let group_rows = if snapshot.consumer_groups.is_empty() {
            group_panel
                .child(empty_metrics_row("当前快照没有消费者组数据", theme))
                .into_any_element()
        } else {
            let mut rows = group_panel;
            for (index, group) in snapshot.consumer_groups.iter().take(50).enumerate() {
                rows = rows.child(
                    h_flex()
                        .debug_selector(move || format!("kafka-metrics-group-row-{index}"))
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .px(px(10.0))
                        .py(px(7.0))
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .debug_selector(move || format!("kafka-metrics-group-name-{index}"))
                                .flex_1()
                                .min_w_0()
                                .when(compact, |name| name.flex_none().w_full())
                                .text_xs()
                                .truncate()
                                .child(group.group_id.clone()),
                        )
                        .child(metric_cell(group.state.as_deref().unwrap_or("未知"), theme))
                        .child(metric_cell(
                            format!("成员 {}", format_count(group.member_count)),
                            theme,
                        ))
                        .child(metric_cell(
                            format!("Lag {}", format_i64(group.total_lag)),
                            theme,
                        ))
                        .child(metric_cell(
                            format!("最大 {}", format_i64(group.max_lag)),
                            theme,
                        )),
                );
            }
            if snapshot.consumer_groups.len() > 50 {
                rows = rows.child(
                    div()
                        .px(px(10.0))
                        .py(px(7.0))
                        .text_xs()
                        .text_color(theme.warning)
                        .child(format!(
                            "消费者组数量过多，仅展示前 50 个；完整快照仍保留 {} 个",
                            snapshot.consumer_groups.len()
                        )),
                );
            }
            rows.into_any_element()
        };
        if debug_mode.as_deref() == Some("groups") {
            return v_flex().w_full().child(group_rows).into_any_element();
        }

        let partition_rows =
            render_partition_health(snapshot, theme, compact, &self.partition_health_scroll, cx);
        if debug_mode.as_deref() == Some("partitions") {
            return v_flex().w_full().child(partition_rows).into_any_element();
        }

        v_flex()
            .w_full()
            .min_w_0()
            .gap(px(12.0))
            .child(summary)
            .child(section_heading(
                "Topic 状态",
                "Partition 数、末尾 Offset、估算速率和副本健康",
                theme,
            ))
            .child(topic_rows)
            .child(section_heading(
                "Partition 健康",
                "仅展示有限明细；缺失字段保持未知",
                theme,
            ))
            .child(partition_rows)
            .child(section_heading(
                "消费者组 Lag",
                "已提交 Offset 与末尾 Offset 的差值汇总",
                theme,
            ))
            .child(group_rows)
            .into_any_element()
    }
}
fn metric_value(
    label: &'static str,
    value: String,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    v_flex()
        .min_w(px(92.0))
        .flex_1()
        .gap(px(2.0))
        .p(px(9.0))
        .border_1()
        .border_color(theme.border)
        .rounded(px(4.0))
        .bg(theme.secondary.opacity(0.3))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(div().text_sm().truncate().child(value))
}
pub(super) fn metric_cell(
    value: impl Into<SharedString>,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    div()
        .max_w(px(150.0))
        .min_w(px(64.0))
        .text_xs()
        .text_color(theme.muted_foreground)
        .truncate()
        .child(value.into())
}
fn empty_metrics_row(
    message: &'static str,
    theme: &gpui_kit::component::Theme,
) -> gpui_kit::AnyElement {
    v_flex()
        .id(SharedString::from(format!("kafka-metrics-empty-{message}")))
        .debug_selector(move || format!("kafka-metrics-empty-{message}"))
        .w_full()
        .min_w_0()
        .items_center()
        .py(px(14.0))
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(message)
        .into_any_element()
}
pub(super) fn format_count(value: Option<usize>) -> String {
    value.map_or_else(|| "未知".into(), |value| value.to_string())
}
fn format_i64(value: Option<i64>) -> String {
    value.map_or_else(|| "未知".into(), |value| value.to_string())
}
pub(super) fn format_rate(value: Option<f64>) -> String {
    value.map_or_else(|| "未知".into(), |value| format!("{value:.2}/s"))
}
