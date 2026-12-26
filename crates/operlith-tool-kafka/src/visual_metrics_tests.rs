use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px, size};
use operlith_app::KafkaService;
use operlith_domain::entities::{
    KafkaBroker, KafkaBrokerMetricsSnapshot, KafkaBrokerRuntimeMetrics, KafkaClusterConfig,
    KafkaClusterMetadata, KafkaClusterMetrics, KafkaConsumerGroupMetrics, KafkaMetricsSnapshot,
    KafkaMetricsSnapshotState, KafkaMetricsSource, KafkaPartitionMetrics, KafkaTopicMetrics,
    KafkaTransportBackend, KafkaTransportCapabilities,
};
use operlith_domain::error::Result;
use operlith_domain::traits::{KafkaBrokerMetricsDriver, KafkaDriver, KafkaMonitoringDriver};

use super::*;

struct MetricsKafkaDriver;

#[async_trait]
impl KafkaDriver for MetricsKafkaDriver {
    fn transport_capabilities(&self) -> KafkaTransportCapabilities {
        KafkaTransportCapabilities {
            backend: KafkaTransportBackend::TestDouble,
            build_available: true,
            metadata: true,
            fetch: true,
            list_offsets: true,
            consumer_groups: true,
            topic_admin: false,
            config_admin: false,
            acl_admin: false,
            metrics_snapshot: true,
            tls: false,
            sasl: false,
        }
    }

    async fn test_connection(&self, _config: &KafkaClusterConfig) -> Result<()> {
        Ok(())
    }
}

struct MetricsBrowseKafkaDriver {
    read_calls: Arc<AtomicUsize>,
}

#[async_trait]
impl KafkaDriver for MetricsBrowseKafkaDriver {
    async fn test_connection(&self, _config: &KafkaClusterConfig) -> Result<()> {
        Ok(())
    }

    async fn read_messages(
        &self,
        _config: &KafkaClusterConfig,
        _query: &KafkaMessageQuery,
    ) -> Result<KafkaMessagePage> {
        self.read_calls.fetch_add(1, Ordering::Relaxed);
        Ok(KafkaMessagePage::empty())
    }
}

struct MetricsMonitoringDriver {
    snapshot: KafkaMetricsSnapshot,
}

#[async_trait]
impl KafkaMonitoringDriver for MetricsMonitoringDriver {
    async fn metrics_snapshot(&self, _config: &KafkaClusterConfig) -> Result<KafkaMetricsSnapshot> {
        Ok(self.snapshot.clone())
    }
}

struct MetricsBrokerDriver {
    snapshot: KafkaBrokerMetricsSnapshot,
}

#[async_trait]
impl KafkaBrokerMetricsDriver for MetricsBrokerDriver {
    async fn broker_metrics_snapshot(
        &self,
        _config: &KafkaClusterConfig,
    ) -> Result<KafkaBrokerMetricsSnapshot> {
        Ok(self.snapshot.clone())
    }
}

struct KafkaMetricsTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaMetricsTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

fn snapshot() -> KafkaMetricsSnapshot {
    // Keep the test data large enough to exercise the overview's virtual Partition list.
    let partitions = (0..182)
        .map(|partition| KafkaPartitionMetrics {
            topic: "metrics.events".into(),
            partition,
            leader: Some(1),
            replica_count: Some(2),
            isr_count: Some(if partition == 0 { 1 } else { 2 }),
            low_watermark: Some(10),
            high_watermark: Some(20),
            under_replicated: Some(partition == 0),
            offline: Some(false),
            message_rate_per_second: Some(2.5),
        })
        .collect::<Vec<_>>();
    KafkaMetricsSnapshot {
        cluster_id: Some("metrics-cluster".into()),
        sampled_at: Utc.with_ymd_and_hms(2026, 9, 7, 12, 0, 0).unwrap(),
        source: KafkaMetricsSource::KafkaProtocol,
        state: KafkaMetricsSnapshotState::Ready,
        error: None,
        cluster: KafkaClusterMetrics {
            broker_count: Some(3),
            topic_count: Some(2),
            partition_count: Some(182),
            total_lag: Some(12),
            max_lag: Some(8),
            message_rate_per_second: Some(2.5),
            under_replicated_partitions: Some(1),
            offline_partitions: Some(0),
        },
        topics: vec![KafkaTopicMetrics {
            name: "metrics.events".into(),
            partition_count: Some(182),
            low_watermark: Some(10),
            high_watermark: Some(20),
            message_rate_per_second: Some(2.5),
            under_replicated_partitions: Some(1),
            offline_partitions: Some(0),
            partitions,
        }],
        consumer_groups: vec![KafkaConsumerGroupMetrics {
            group_id: "metrics-workers".into(),
            state: Some("Stable".into()),
            member_count: Some(2),
            assigned_partition_count: Some(1),
            offset_count: Some(1),
            total_lag: Some(12),
            max_lag: Some(8),
        }],
    }
}

fn broker_metrics_snapshot() -> KafkaBrokerMetricsSnapshot {
    KafkaBrokerMetricsSnapshot {
        cluster_id: None,
        sampled_at: Utc.with_ymd_and_hms(2026, 9, 7, 12, 0, 0).unwrap(),
        source: KafkaMetricsSource::ExternalBrokerMetrics,
        state: KafkaMetricsSnapshotState::Ready,
        error: None,
        brokers: vec![KafkaBrokerRuntimeMetrics {
            broker_id: 1,
            cpu_usage_percent: Some(32.5),
            memory_used_bytes: Some(1024.0),
            disk_used_bytes: Some(4096.0),
            request_latency_ms: Some(2.5),
        }],
    }
}

#[gpui_kit::test]
fn kafka_metrics_snapshot_reflows_without_horizontal_overflow(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Metrics Kafka", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(
        KafkaService::new(
            Arc::new(MetricsKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_monitoring_driver(Arc::new(MetricsMonitoringDriver {
            snapshot: snapshot(),
        }))
        .with_broker_metrics_driver(Arc::new(MetricsBrokerDriver {
            snapshot: broker_metrics_snapshot(),
        })),
    );
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaMetricsTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = Some(KafkaClusterMetadata {
            cluster_id: Some("metrics-cluster".into()),
            controller_id: Some(1),
            brokers: vec![KafkaBroker {
                id: 1,
                host: "127.0.0.1".into(),
                port: 19092,
                rack: None,
                version: Some("4.0.0".into()),
                is_controller: true,
            }],
            kafka_version: Some("4.0.0".into()),
        });
        view.metrics_snapshot = Some(snapshot());
        view.broker_metrics_snapshot = Some(broker_metrics_snapshot());
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    visual_cx.run_until_parked();

    for (width, height) in [
        (360.0, 900.0),
        (900.0, 900.0),
        (1200.0, 900.0),
        (1440.0, 900.0),
    ] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        let snapshot_bounds = visual_cx.debug_bounds("kafka-overview-metrics-snapshot");
        let controls = visual_cx.debug_bounds("kafka-metrics-controls");
        let heading = visual_cx.debug_bounds("kafka-metrics-heading");
        let status = visual_cx.debug_bounds("kafka-metrics-status");
        let status_indicator = visual_cx.debug_bounds("kafka-metrics-status-indicator");
        let sample_info = visual_cx.debug_bounds("kafka-metrics-sample-info");
        let cluster_summary = visual_cx.debug_bounds("kafka-metrics-cluster");
        let topics = visual_cx.debug_bounds("kafka-metrics-topics");
        let partitions = visual_cx.debug_bounds("kafka-metrics-partition-health");
        let groups = visual_cx.debug_bounds("kafka-metrics-consumer-groups");
        let broker_health = visual_cx.debug_bounds("kafka-overview-broker-health");
        let broker_runtime = visual_cx.debug_bounds("kafka-overview-broker-runtime-metrics");
        let broker_runtime_status = visual_cx.debug_bounds("kafka-broker-metrics-status");
        let broker_runtime_sample_info = visual_cx.debug_bounds("kafka-broker-metrics-sample-info");
        let broker_runtime_rows = visual_cx.debug_bounds("kafka-broker-metrics-brokers");
        assert!(
            snapshot_bounds.is_some()
                && controls.is_some()
                && heading.is_some()
                && status.is_some()
                && status_indicator.is_some()
                && sample_info.is_some()
                && cluster_summary.is_some()
                && topics.is_some()
                && partitions.is_some()
                && groups.is_some()
                && broker_health.is_some()
                && broker_runtime.is_some()
                && broker_runtime_status.is_some()
                && broker_runtime_sample_info.is_some()
                && broker_runtime_rows.is_some(),
            "指标快照各区域都应参与布局: width={width}"
        );
        let (
            Some(snapshot_bounds),
            Some(controls),
            Some(heading),
            Some(status),
            Some(status_indicator),
            Some(sample_info),
            Some(cluster_summary),
            Some(topics),
            Some(partitions),
            Some(groups),
            Some(broker_health),
            Some(broker_runtime),
            Some(broker_runtime_status),
            Some(broker_runtime_sample_info),
            Some(broker_runtime_rows),
        ) = (
            snapshot_bounds,
            controls,
            heading,
            status,
            status_indicator,
            sample_info,
            cluster_summary,
            topics,
            partitions,
            groups,
            broker_health,
            broker_runtime,
            broker_runtime_status,
            broker_runtime_sample_info,
            broker_runtime_rows,
        )
        else {
            return;
        };

        for selector in [
            "kafka-overview-metrics-snapshot",
            "kafka-metrics-controls",
            "kafka-metrics-heading",
            "kafka-metrics-status",
            "kafka-metrics-status-indicator",
            "kafka-metrics-sample-info",
            "kafka-metrics-cluster",
            "kafka-metrics-topics",
            "kafka-metrics-partition-health",
            "kafka-metrics-consumer-groups",
            "kafka-overview-broker-health",
            "kafka-overview-broker-runtime-metrics",
            "kafka-broker-metrics-status",
            "kafka-broker-metrics-sample-info",
            "kafka-broker-metrics-brokers",
        ] {
            super::assert_within_width(visual_cx, selector, width);
        }
        assert!(
            controls.origin.x >= snapshot_bounds.origin.x
                && controls.right() <= snapshot_bounds.right()
                && heading.origin.x >= snapshot_bounds.origin.x
                && heading.right() <= snapshot_bounds.right()
                && status.origin.x >= snapshot_bounds.origin.x
                && status.right() <= snapshot_bounds.right()
                && status_indicator.right() <= status.right()
                && sample_info.right() <= status.right()
                && cluster_summary.right() <= snapshot_bounds.right()
                && topics.right() <= snapshot_bounds.right()
                && partitions.right() <= snapshot_bounds.right()
                && groups.right() <= snapshot_bounds.right()
                && broker_health.right() <= px(width)
                && broker_runtime.right() <= px(width)
                && broker_runtime_status.right() <= broker_runtime.right()
                && broker_runtime_sample_info.right() <= broker_runtime_status.right()
                && broker_runtime_rows.right() <= broker_runtime.right(),
            "指标快照和 Broker 运行内容不能横向越出容器: width={width}, snapshot={snapshot_bounds:?}, controls={controls:?}, status={status:?}, summary={cluster_summary:?}, topics={topics:?}, partitions={partitions:?}, groups={groups:?}, broker_health={broker_health:?}, broker_runtime={broker_runtime:?}"
        );
        let content_width = if width < 900.0 { width } else { width - 260.0 };
        if content_width >= 700.0 {
            assert!(
                heading.right() <= controls.origin.x,
                "桌面布局中指标标题不能被控件行压缩或覆盖: width={width}, heading={heading:?}, controls={controls:?}"
            );
            assert!(
                status_indicator.size.width >= px(80.0) && sample_info.size.width >= px(180.0),
                "桌面布局中指标状态和采样时间不能被压成窄列: width={width}, status_indicator={status_indicator:?}, sample_info={sample_info:?}"
            );
            assert!(
                broker_runtime_sample_info.size.width >= px(180.0),
                "桌面布局中 Broker 指标采样时间不能被压成逐字竖排: width={width}, sample_info={broker_runtime_sample_info:?}"
            );
        }
    }
}

#[gpui_kit::test]
fn kafka_metrics_partition_browse_preserves_message_context(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Metrics 定位 Kafka", vec!["127.0.0.1:19092".into()]);
    let read_calls = Arc::new(AtomicUsize::new(0));
    let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(MetricsBrowseKafkaDriver {
                read_calls: read_calls.clone(),
            }),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_monitoring_driver(Arc::new(MetricsMonitoringDriver {
            snapshot: snapshot(),
        })),
    );
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaMetricsTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = Some(KafkaClusterMetadata {
            cluster_id: Some("metrics-cluster".into()),
            controller_id: Some(1),
            brokers: vec![KafkaBroker {
                id: 1,
                host: "127.0.0.1".into(),
                port: 19092,
                rack: None,
                version: Some("4.0.0".into()),
                is_controller: true,
            }],
            kafka_version: Some("4.0.0".into()),
        });
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.section = KafkaSection::Overview;
        view.metrics_snapshot = Some(snapshot());
        view.message_mode = crate::KafkaMessageMode::Produce;
        view.message_page = Some(KafkaMessagePage::empty());
        view.selected_message = Some(0);
        view.selected_topic = Some("previous.events".into());
        view.loading_messages = true;
        view.message_read_cancelled = Some(cancelled.clone());
        cx.notify();
    });

    // A diagnostic shortcut must not cancel an in-flight read or replace
    // its context. After explicit cancellation, the same shortcut is usable.
    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            let request_id = view.message_request_id;
            view.open_partition_messages("metrics.events".into(), 0, window, cx);
            assert_eq!(view.section, KafkaSection::Overview);
            assert_eq!(view.selected_topic.as_deref(), Some("previous.events"));
            assert_eq!(view.message_request_id, request_id);
            assert!(view.loading_messages);
            assert!(view.message_page.is_some());
            assert_eq!(view.selected_message, Some(0));
            assert!(!cancelled.load(Ordering::Acquire));
            assert!(view.notice.as_ref().is_some_and(|(_, error)| *error));

            view.cancel_message_read(cx);
            assert!(cancelled.load(Ordering::Acquire));
            assert!(!view.loading_messages);
            view.notice = None;
            cx.notify();
        });
    });
    assert_eq!(read_calls.load(Ordering::Relaxed), 0);

    // Finish at the narrowest width so the following real click exercises
    // the compact action rather than just measuring its outer bounds.
    for width in [1200.0, 900.0, 360.0] {
        visual_cx.simulate_resize(size(px(width), px(900.0)));
        visual_cx.run_until_parked();
        assert!(
            visual_cx
                .debug_bounds("kafka-metrics-partition-browse-0")
                .is_some(),
            "Partition 健康行应提供消息定位入口: width={width}"
        );
        super::assert_within_width(visual_cx, "kafka-metrics-partition-browse-0", width);
        let viewport = visual_cx.debug_bounds("kafka-metrics-partition-health-list-viewport");
        let content = visual_cx.debug_bounds("kafka-metrics-partition-health-list-content");
        let gutter = visual_cx.debug_bounds("kafka-metrics-partition-health-v-scrollbar");
        let browse = visual_cx.debug_bounds("kafka-metrics-partition-browse-0");
        assert!(
            viewport.zip(content).zip(gutter).zip(browse).is_some_and(
                |(((viewport, content), gutter), browse)| {
                    content.origin.x >= viewport.origin.x
                        && browse.origin.x >= content.origin.x
                        && browse.right() <= content.right()
                        && content.right() <= gutter.origin.x
                        && gutter.right() <= viewport.right()
                        && gutter.size.width == px(16.0)
                }
            ),
            "partition action must remain in the list, outside the scrollbar gutter: width={width}"
        );
    }
    // The resource navigation cards now precede metrics. Bring the actual
    // control into the outer scroll viewport before attempting a mouse click.
    kafka_entity.update(visual_cx, |view, cx| {
        view.overview_scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    });
    visual_cx.run_until_parked();
    let viewport = visual_cx.debug_bounds("kafka-overview-scroll");
    let target = visual_cx.debug_bounds("kafka-metrics-partition-browse-0");
    assert!(
        viewport.is_some() && target.is_some(),
        "overview scroll viewport and partition action must exist"
    );
    let (Some(viewport), Some(target)) = (viewport, target) else {
        return;
    };
    kafka_entity.update(visual_cx, |view, cx| {
        let max = view.overview_scroll.max_offset();
        let distance = f32::from(target.center().y - viewport.center().y);
        let offset = distance.clamp(0.0, f32::from(max.y));
        view.overview_scroll.set_offset(point(px(0.0), px(-offset)));
        cx.notify();
    });
    visual_cx.run_until_parked();
    let visible = visual_cx.debug_bounds("kafka-metrics-partition-browse-0");
    assert!(
        visible.is_some_and(|bounds| {
            bounds.origin.x >= viewport.origin.x
                && bounds.right() <= viewport.right()
                && bounds.origin.y >= viewport.origin.y
                && bounds.bottom() <= viewport.bottom()
        }),
        "partition action must be visible before clicking: {visible:?} in {viewport:?}"
    );
    click(visual_cx, "kafka-metrics-partition-browse-0");
    visual_cx.run_until_parked();

    let state = kafka_entity.read_with(visual_cx, |view, cx| {
        (
            view.section,
            view.topic_input.read(cx).value().to_string(),
            view.produce_topic_input.read(cx).value().to_string(),
            view.partition_input.read(cx).value().to_string(),
            view.message_page.is_none(),
            view.selected_message.is_none(),
            !view.loading_messages,
        )
    });
    assert_eq!(state.0, KafkaSection::Messages);
    assert_eq!(
        kafka_entity.read_with(visual_cx, |view, _| view.message_mode),
        crate::KafkaMessageMode::Browse
    );
    assert_eq!(state.1, "metrics.events");
    assert_eq!(state.2, "metrics.events");
    assert_eq!(state.3, "0");
    assert!(state.4, "指标定位应清理旧消息页");
    assert!(state.5, "指标定位应清理旧消息选择");
    assert!(state.6, "指标定位不应自动启动消息读取");
    assert_eq!(read_calls.load(Ordering::Relaxed), 0);
}

#[gpui_kit::test]
fn kafka_diagnostic_refresh_is_scoped_to_cluster_information(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Kafka", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(
        KafkaService::new(
            Arc::new(MetricsKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_monitoring_driver(Arc::new(MetricsMonitoringDriver {
            snapshot: snapshot(),
        })),
    );
    let mut entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaMetricsTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "Kafka view must exist");
    let Some(view) = entity else { return };
    visual_cx.run_until_parked();
    visual_cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.clusters = vec![cluster.clone()];
            view.select_cluster(cluster.id.clone(), window, cx);
        });
    });
    visual_cx.run_until_parked();
    assert!(view.read_with(visual_cx, |view, _| {
        view.section == KafkaSection::Topics && view.metrics_refresh_cancelled.is_none()
    }));
    visual_cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.navigate_to_section(KafkaSection::Overview, window, cx);
            let cancelled = view.metrics_refresh_cancelled.clone();
            assert!(
                cancelled.is_some(),
                "diagnostic page starts its own refresh"
            );
            view.navigate_to_section(KafkaSection::Topics, window, cx);
            assert!(view.metrics_refresh_cancelled.is_none());
            assert!(cancelled.is_some_and(|flag| flag.load(Ordering::Acquire)));
        });
    });
}

#[path = "visual_broker_metrics_feedback_tests.rs"]
mod broker_feedback;

#[path = "visual_protocol_metrics_panels_tests.rs"]
mod protocol_panels;
