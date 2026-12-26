use super::*;

/// 独立的采集状态。活动刷新优先，结束后失败不能被保留快照的旧状态覆盖。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrokerMetricsStatus {
    NotCollected,
    Loading,
    Refreshing,
    Snapshot(KafkaMetricsSnapshotState),
    Failed,
    Stale,
}

impl BrokerMetricsStatus {
    fn from_result(
        snapshot: Option<&KafkaBrokerMetricsSnapshot>,
        refresh_failed: bool,
        loading: bool,
    ) -> Self {
        match (snapshot, refresh_failed, loading) {
            (Some(_), _, true) => Self::Refreshing,
            (None, _, true) => Self::Loading,
            (Some(_), true, false) => Self::Stale,
            (None, true, false) => Self::Failed,
            (Some(snapshot), false, false) => Self::Snapshot(snapshot.state),
            (None, false, false) => Self::NotCollected,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::NotCollected => "尚未采集",
            Self::Loading => "正在采集 Broker 运行指标",
            Self::Refreshing => "正在采集，保留已有快照",
            Self::Snapshot(state) => state.label(),
            Self::Failed => "采集失败",
            Self::Stale => "采集失败，保留已有快照",
        }
    }

    fn color(self, theme: &gpui_kit::component::Theme) -> gpui_kit::Hsla {
        match self {
            Self::NotCollected => theme.muted_foreground,
            Self::Snapshot(KafkaMetricsSnapshotState::Ready) => theme.success,
            Self::Loading
            | Self::Refreshing
            | Self::Snapshot(
                KafkaMetricsSnapshotState::Partial
                | KafkaMetricsSnapshotState::NoData
                | KafkaMetricsSnapshotState::SourceNotConfigured,
            ) => theme.warning,
            Self::Failed
            | Self::Stale
            | Self::Snapshot(
                KafkaMetricsSnapshotState::PermissionDenied
                | KafkaMetricsSnapshotState::CollectionFailed,
            ) => theme.danger,
        }
    }

    fn diagnostic_status(self) -> operlith_ui::pulse_ui::PulseStatus {
        use operlith_ui::pulse_ui::PulseStatus;
        match self {
            Self::Failed
            | Self::Stale
            | Self::Snapshot(
                KafkaMetricsSnapshotState::PermissionDenied
                | KafkaMetricsSnapshotState::CollectionFailed,
            ) => PulseStatus::Failed,
            _ => PulseStatus::Unavailable,
        }
    }
}

/// 单独展示 exporter 提供的 Broker 运行指标，避免与 Kafka Protocol API 数值混在一组。
pub(super) fn render_broker_runtime_metrics(
    view: &KafkaView,
    theme: &gpui_kit::component::Theme,
    compact: bool,
    cx: &App,
) -> gpui_kit::AnyElement {
    let snapshot = view.broker_metrics_snapshot.as_ref();
    let status = BrokerMetricsStatus::from_result(
        snapshot,
        view.broker_metrics_error.is_some(),
        view.metrics_loading,
    );
    // A previous failure remains in the view state until refresh completion,
    // but it must not be presented as the result of the active attempt.
    let diagnostic = if view.metrics_loading {
        None
    } else {
        view.broker_metrics_error
            .as_ref()
            .or_else(|| snapshot.and_then(|snapshot| snapshot.error.as_ref()))
    };
    let sample_time_label = if matches!(
        status,
        BrokerMetricsStatus::Stale | BrokerMetricsStatus::Refreshing
    ) {
        "保留快照时间"
    } else {
        "采集时间"
    };
    let sample_info = snapshot.map_or_else(
        || "采集时间：未知 · 来源：未采集".into(),
        |snapshot| {
            format!(
                "{sample_time_label}：{} · 来源：{}",
                snapshot.sampled_at.to_rfc3339(),
                snapshot.source.label()
            )
        },
    );
    let brokers = snapshot.map(|snapshot| snapshot.brokers.as_slice());
    let status_color = status.color(theme);
    let body = if status == BrokerMetricsStatus::Loading {
        let columns = if compact {
            vec![Some(78.0), None, Some(68.0), Some(68.0)]
        } else {
            vec![None, Some(112.0), Some(112.0), Some(112.0), Some(112.0)]
        };
        operlith_ui::workbench_panel(cx)
            .p_0()
            .id("kafka-broker-metrics-loading")
            .debug_selector(|| "kafka-broker-metrics-loading".into())
            .w_full()
            .child(loading_transition(
                skeleton_table(theme, 4, &columns),
                "kafka-broker-metrics-loading-transition",
            ))
            .into_any_element()
    } else {
        match brokers {
            Some(brokers) if !brokers.is_empty() => {
                let mut rows = operlith_ui::workbench_panel(cx)
                    .id("kafka-broker-metrics-brokers")
                    .debug_selector(|| "kafka-broker-metrics-brokers".into())
                    .p_0();
                for broker in brokers.iter().take(100) {
                    rows = rows.child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(7.0))
                            .border_b_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .child(format!("Broker {}", broker.broker_id)),
                            )
                            .child(runtime_metric_cell(
                                "CPU",
                                format_percent(broker.cpu_usage_percent),
                                theme,
                            ))
                            .child(runtime_metric_cell(
                                "内存",
                                format_bytes(broker.memory_used_bytes),
                                theme,
                            ))
                            .child(runtime_metric_cell(
                                "磁盘",
                                format_bytes(broker.disk_used_bytes),
                                theme,
                            ))
                            .child(runtime_metric_cell(
                                "请求延迟",
                                format_millis(broker.request_latency_ms),
                                theme,
                            )),
                    );
                }
                if brokers.len() > 100 {
                    rows = rows.child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .text_xs()
                            .text_color(theme.warning)
                            .child(format!(
                                "Broker 运行指标数量过多，仅展示前 100 个；完整快照仍保留 {} 个",
                                brokers.len()
                            )),
                    );
                }
                rows.into_any_element()
            }
            _ => operlith_ui::workbench_panel(cx)
                .p_0()
                .id("kafka-broker-metrics-empty")
                .debug_selector(|| "kafka-broker-metrics-empty".into())
                .w_full()
                .items_center()
                .py(px(14.0))
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("当前没有可展示的外部 Broker 运行指标")
                .into_any_element(),
        }
    };

    let status_indicator = h_flex()
        .id("kafka-broker-metrics-status-indicator")
        .debug_selector(|| "kafka-broker-metrics-status-indicator".into())
        .aria_label(status.label())
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .when(compact, |row| row.w_full())
        .when(!compact, |row| row.flex_1().min_w(px(180.0)))
        .child(div().size(px(8.0)).rounded_full().bg(status_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .truncate()
                .text_xs()
                .text_color(status_color)
                .child(status.label()),
        );

    v_flex()
        .id("kafka-overview-broker-runtime-metrics")
        .debug_selector(|| "kafka-overview-broker-runtime-metrics".into())
        .w_full()
        .min_w_0()
        .gap(px(10.0))
        .child(section_heading(
            "Broker 运行指标",
            "来自 Prometheus/OpenMetrics exporter；不与 Kafka Protocol API 快照合并",
            theme,
        ))
        .child(
            h_flex()
                .id("kafka-broker-metrics-status")
                .debug_selector(|| "kafka-broker-metrics-status".into())
                .w_full()
                .min_w_0()
                .when(compact, |row| row.flex_col().items_stretch())
                .when(!compact, |row| row.items_center())
                .gap(px(8.0))
                .child(status_indicator)
                .child(
                    div()
                        .debug_selector(|| "kafka-broker-metrics-sample-info".into())
                        .min_w_0()
                        .when(compact, |info| {
                            info.w_full().flex_none().whitespace_normal()
                        })
                        .when(!compact, |info| {
                            info.w(px(480.0)).flex_none().whitespace_nowrap().truncate()
                        })
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(sample_info),
                ),
        )
        .when_some(diagnostic, |panel, message| {
            panel.child(
                v_flex()
                    .id("kafka-broker-metrics-diagnostic-scroll")
                    .debug_selector(|| "kafka-broker-metrics-diagnostic-scroll".into())
                    .w_full()
                    .min_w_0()
                    .max_h(px(112.0))
                    .flex_none()
                    .overflow_y_scroll()
                    .child(
                        operlith_ui::pulse_ui::pulse_status_notice_with_label(
                            status.diagnostic_status(),
                            "Broker 采集诊断",
                            message.clone(),
                            cx,
                        )
                        .id("kafka-broker-metrics-diagnostic")
                        .debug_selector(|| "kafka-broker-metrics-diagnostic".into())
                        .role(gpui_kit::Role::Alert)
                        .aria_label(message.clone())
                        .flex_none()
                        .whitespace_normal(),
                    ),
            )
        })
        .child(body)
        .into_any_element()
}

fn runtime_metric_cell(
    label: &'static str,
    value: String,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    div()
        .min_w(px(112.0))
        .max_w(px(150.0))
        .text_xs()
        .text_color(theme.muted_foreground)
        .truncate()
        .child(format!("{label} {value}"))
}

fn format_percent(value: Option<f64>) -> String {
    value.map_or_else(|| "未知".into(), |value| format!("{value:.2}%"))
}

fn format_bytes(value: Option<f64>) -> String {
    value.map_or_else(|| "未知".into(), |value| format!("{value:.0} B"))
}

fn format_millis(value: Option<f64>) -> String {
    value.map_or_else(|| "未知".into(), |value| format!("{value:.2} ms"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broker_metrics_status_prioritizes_active_refresh_then_failure() {
        use BrokerMetricsStatus::*;
        use KafkaMetricsSnapshotState as State;
        let mut snapshot =
            KafkaBrokerMetricsSnapshot::unavailable(None, Utc::now(), State::Ready, None);
        assert_eq!(
            BrokerMetricsStatus::from_result(None, false, false),
            NotCollected
        );
        assert_eq!(BrokerMetricsStatus::from_result(None, false, true), Loading);
        assert_eq!(BrokerMetricsStatus::from_result(None, true, false), Failed);
        assert_eq!(BrokerMetricsStatus::from_result(None, true, true), Loading);
        for state in [
            State::Ready,
            State::Partial,
            State::NoData,
            State::PermissionDenied,
            State::SourceNotConfigured,
            State::CollectionFailed,
        ] {
            snapshot.state = state;
            assert_eq!(
                BrokerMetricsStatus::from_result(Some(&snapshot), false, false),
                Snapshot(state)
            );
            assert_eq!(
                BrokerMetricsStatus::from_result(Some(&snapshot), true, false),
                Stale
            );
            for refresh_failed in [false, true] {
                assert_eq!(
                    BrokerMetricsStatus::from_result(Some(&snapshot), refresh_failed, true),
                    Refreshing
                );
            }
        }
        snapshot.state = State::Ready;
        assert_eq!(
            BrokerMetricsStatus::from_result(Some(&snapshot), false, false).label(),
            "已更新"
        );
        assert_eq!(Stale.label(), "采集失败，保留已有快照");
        assert_eq!(Refreshing.label(), "正在采集，保留已有快照");
    }
}
