use std::sync::Arc;

use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px, size};
use operlith_app::KafkaService;
use operlith_domain::entities::{KafkaBroker, KafkaClusterConfig, KafkaClusterMetadata};

use super::*;

struct KafkaLoadingTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaLoadingTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

fn assert_present(cx: &mut gpui_kit::VisualTestContext, selectors: &[&'static str]) {
    for selector in selectors {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "加载态控件应参与布局: {selector}"
        );
    }
}

#[gpui_kit::test]
fn kafka_loading_tables_keep_stable_geometry(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("Loading Kafka", vec!["127.0.0.1:19092".into()]);
    cluster.schema_registry.endpoint = Some("http://127.0.0.1:8081".into());
    cluster.connect.endpoint = Some("http://127.0.0.1:8083".into());
    let service = Arc::new(KafkaService::new(
        Arc::new(FakeKafkaDriver),
        Arc::new(FakeStorage {
            cluster: cluster.clone(),
        }),
    ));
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaLoadingTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };
    let runtime_cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let runtime_cancelled_for_test = runtime_cancelled.clone();
    visual_cx.simulate_resize(size(px(1440.0), px(900.0)));

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = None;
        view.topics.clear();
        view.loading_clusters = false;
        view.loading_runtime = true;
        view.runtime_request_id = 7;
        view.runtime_cancelled = Some(runtime_cancelled);
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-overview-scroll-viewport",
            "kafka-overview-scroll",
            "kafka-overview-v-scrollbar",
            "kafka-overview-loading-metrics",
            "kafka-overview-metrics-snapshot",
            "kafka-overview-loading-status",
            "kafka-runtime-cancel",
            "kafka-overview-loading-broker",
            "kafka-overview-loading-topic",
            "kafka-overview-loading-cluster",
        ],
    );
    assert!(
        visual_cx.debug_bounds("kafka-overview-broker").is_none()
            && visual_cx.debug_bounds("kafka-overview-topic").is_none(),
        "概览加载期间不应先显示没有数据的正式内容"
    );
    for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        for selector in [
            "kafka-overview-scroll-viewport",
            "kafka-overview-scroll",
            "kafka-overview-loading-metrics",
            "kafka-overview-metrics-snapshot",
            "kafka-overview-loading-sections",
            "kafka-runtime-cancel",
        ] {
            super::assert_within_width(visual_cx, selector, width);
        }
    }
    let Some(viewport) = visual_cx.debug_bounds("kafka-overview-scroll-viewport") else {
        return;
    };
    let Some(scrollbar) = visual_cx.debug_bounds("kafka-overview-v-scrollbar") else {
        return;
    };
    assert!(
        scrollbar.origin.x >= viewport.origin.x
            && scrollbar.right() <= viewport.right()
            && scrollbar.size.width == px(16.0),
        "概览加载态滚动条应保留在独立轨道中: viewport={viewport:?}, scrollbar={scrollbar:?}"
    );
    super::click(visual_cx, "kafka-runtime-cancel");
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        !view.loading_runtime
            && view.runtime_request_id == 8
            && view.runtime_cancelled.is_none()
            && view
                .notice
                .as_ref()
                .is_some_and(|(message, is_error)| !is_error && message.contains("集群同步已取消"))
    }));
    assert!(runtime_cancelled_for_test.load(std::sync::atomic::Ordering::Acquire));
    assert!(visual_cx.debug_bounds("kafka-runtime-cancel").is_none());
    let partial = visual_cx.debug_bounds("kafka-overview-partial");
    let gutter = visual_cx.debug_bounds("kafka-overview-v-scrollbar");
    assert!(partial.zip(gutter).is_some_and(|(partial, gutter)| {
        partial.right() <= gutter.origin.x && gutter.size.width == px(16.0)
    }));
    visual_cx.simulate_resize(size(px(1200.0), px(780.0)));
    visual_cx.run_until_parked();

    kafka_entity.update(visual_cx, |view, cx| {
        view.metadata = Some(KafkaClusterMetadata {
            cluster_id: Some("loading-metrics-cluster".into()),
            controller_id: Some(0),
            brokers: vec![KafkaBroker {
                id: 0,
                host: "127.0.0.1".into(),
                port: 19092,
                rack: None,
                version: Some("4.0.0".into()),
                is_controller: true,
            }],
            kafka_version: Some("4.0.0".into()),
        });
        view.loading_runtime = false;
        view.metrics_loading = true;
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    for (width, height) in [(360.0, 900.0), (1200.0, 780.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        assert_present(
            visual_cx,
            &[
                "kafka-metrics-loading-summary",
                "kafka-metrics-topics",
                "kafka-metrics-partition-health",
                "kafka-metrics-consumer-groups",
                "kafka-broker-metrics-loading",
            ],
        );
        for selector in [
            "kafka-overview-metrics-snapshot",
            "kafka-metrics-loading-summary",
            "kafka-metrics-topics",
            "kafka-metrics-partition-health",
            "kafka-metrics-consumer-groups",
            "kafka-broker-metrics-loading",
        ] {
            super::assert_within_width(visual_cx, selector, width);
        }
    }
    visual_cx.simulate_resize(size(px(1200.0), px(780.0)));
    visual_cx.run_until_parked();

    kafka_entity.update(visual_cx, |view, cx| {
        view.section = KafkaSection::Topics;
        view.loading_runtime = true;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-topic-list-viewport",
            "kafka-topic-table",
            "kafka-topic-list-content",
            "kafka-topic-v-scrollbar",
        ],
    );
    for selector in [
        "kafka-topic-list-viewport",
        "kafka-topic-table",
        "kafka-topic-list-content",
        "kafka-topic-v-scrollbar",
    ] {
        super::assert_within_width(visual_cx, selector, 1200.0);
    }

    kafka_entity.update(visual_cx, |view, cx| {
        view.section = KafkaSection::Messages;
        view.loading_runtime = false;
        view.loading_messages = true;
        view.message_page = None;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-message-loading",
            "kafka-message-table",
            "kafka-message-h-scroll",
            "kafka-message-v-scrollbar",
            "kafka-message-h-scrollbar",
        ],
    );
    for selector in [
        "kafka-message-loading",
        "kafka-message-table",
        "kafka-message-v-scrollbar",
        "kafka-message-h-scrollbar",
    ] {
        super::assert_within_width(visual_cx, selector, 1200.0);
    }

    kafka_entity.update(visual_cx, |view, cx| {
        view.section = KafkaSection::ConsumerGroups;
        view.loading_messages = false;
        view.loading_consumer_groups = true;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-consumer-group-list",
            "kafka-consumer-group-loading",
            "kafka-consumer-group-v-scrollbar",
        ],
    );

    kafka_entity.update(visual_cx, |view, cx| {
        view.section = KafkaSection::SchemaRegistry;
        view.loading_consumer_groups = false;
        view.loading_schema_subjects = true;
        view.schema_subjects_loaded = false;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-schema-registry-list-panel",
            "kafka-schema-subject-table",
            "kafka-schema-subject-list-content",
            "kafka-schema-subject-v-scrollbar",
        ],
    );

    kafka_entity.update(visual_cx, |view, cx| {
        view.section = KafkaSection::Acls;
        view.loading_schema_subjects = false;
        view.connectors_loaded = false;
        view.loading_connectors = false;
        view.loading_acls = true;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(visual_cx, &["kafka-acl-list-panel", "kafka-acl-loading"]);

    kafka_entity.update(visual_cx, |view, cx| {
        view.section = KafkaSection::Connect;
        view.loading_acls = false;
        view.loading_connectors = true;
        view.connectors_loaded = false;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-connect-list-panel",
            "kafka-connect-table",
            "kafka-connect-list-content",
            "kafka-connect-v-scrollbar",
        ],
    );

    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.section = KafkaSection::TopicConfig;
            view.selected_topic = Some("events".into());
            crate::set_value(&view.config_resource_name, "events", window, cx);
            view.loading_connectors = false;
            view.loading_configs = true;
            cx.notify();
        });
    });
    visual_cx.run_until_parked();
    assert_present(
        visual_cx,
        &[
            "kafka-remote-config",
            "kafka-config-list-header",
            "kafka-config-loading",
        ],
    );
}
