use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use async_trait::async_trait;
use operlith_domain::entities::{KafkaConnectConnector, KafkaConnectTask};
use operlith_domain::traits::KafkaConnectDriver;

use super::*;
use crate::KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH;

struct ConnectSnapshotDriver {
    state: Arc<AtomicU8>,
}

#[async_trait]
impl KafkaConnectDriver for ConnectSnapshotDriver {
    async fn list_connectors(
        &self,
        _config: &KafkaClusterConfig,
    ) -> Result<Vec<KafkaConnectConnector>> {
        match self.state.load(Ordering::Acquire) {
            1 => Err(DomainError::InvalidConfig(
                "模拟 Kafka Connect 读取失败。".repeat(120),
            )),
            2 => Ok(Vec::new()),
            _ => Ok(vec![KafkaConnectConnector {
                name: "orders-sink".into(),
                connector_type: Some("sink".into()),
                state: "RUNNING".into(),
                worker_id: Some("worker-1".into()),
                tasks: vec![KafkaConnectTask {
                    id: 0,
                    state: "FAILED".into(),
                    worker_id: Some("worker-1".into()),
                    trace: Some("模拟 Task 失败。".repeat(40)),
                }],
                error: None,
            }]),
        }
    }
}

struct ConnectTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for ConnectTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_connect_retains_snapshot_and_selected_task_details(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("Connect refresh", vec!["127.0.0.1:19092".into()]);
    cluster.connect.endpoint = Some("http://127.0.0.1:18083".into());
    let state = Arc::new(AtomicU8::new(0));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_connect_driver(Arc::new(ConnectSnapshotDriver {
            state: state.clone(),
        })),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| ConnectTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "Kafka Connect fixture");
    let Some(view) = entity else {
        return;
    };
    cx.simulate_resize(size(px(1440.0), px(900.0)));
    cx.run_until_parked();

    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        state.store(0, Ordering::Release);
        cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.clusters = vec![cluster.clone()];
                view.selected_cluster_id = Some(cluster.id.clone());
                view.section = KafkaSection::Connect;
                view.loading_clusters = false;
                view.loading_runtime = false;
                view.clear_connect_snapshot();
                view.notice = None;
                view.connect_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-connect-unread").is_some());
        click(cx, "kafka-connect-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.connectors_loaded && view.connect_connectors.len() == 1
        }));
        click(cx, "kafka-connect-row-0");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.connect_selected_connector.as_deref() == Some("orders-sink")
        }));
        assert!(cx.debug_bounds("kafka-connect-task-0").is_some());
        assert!(cx.debug_bounds("kafka-connect-task-trace-0").is_some());

        for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
            cx.simulate_resize(size(px(width), px(height)));
            cx.run_until_parked();
            for selector in [
                "kafka-connect-content",
                "kafka-connect-list-panel",
                "kafka-connect-list-content",
                "kafka-connect-v-scrollbar",
                "kafka-connect-detail",
                "kafka-connect-detail-scroll",
                "kafka-connect-detail-v-scrollbar",
                "kafka-connect-task-0",
                "kafka-connect-task-trace-0",
            ] {
                super::assert_within_width(cx, selector, width);
            }
            let content = cx.debug_bounds("kafka-connect-detail-scroll");
            let gutter = cx.debug_bounds("kafka-connect-detail-v-scrollbar");
            assert!(content.zip(gutter).is_some_and(|(content, gutter)| {
                content.right() <= gutter.origin.x
                    && gutter.size.width == px(KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH)
            }));
            assert!(
                content
                    .zip(cx.debug_bounds("kafka-connect-task-0"))
                    .is_some_and(|(content, task)| task.origin.x >= content.origin.x
                        && task.right() <= content.right())
            );
        }

        state.store(1, Ordering::Release);
        click(cx, "kafka-connect-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            !view.connectors_loaded
                && view.connect_error.is_some()
                && view.connect_connectors.len() == 1
                && view.connect_selected_connector.as_deref() == Some("orders-sink")
        }));
        assert!(cx.debug_bounds("kafka-connect-stale").is_some());
        let error = cx.debug_bounds("kafka-connect-error");
        assert!(error.is_some_and(|bounds| bounds.size.height <= px(92.0)));
        assert!(cx.debug_bounds("kafka-connect-row-0").is_some());

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.connect_search
                    .update(cx, |input, cx| input.set_value("no-match", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-connect-no-match").is_some());
        assert!(
            cx.debug_bounds("kafka-connect-selection-filtered")
                .is_some()
        );
        assert!(cx.debug_bounds("kafka-connect-detail-scroll").is_some());
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.connect_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                cx.notify();
            });
        });

        state.store(0, Ordering::Release);
        click(cx, "kafka-connect-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.connectors_loaded
                && view.connect_error.is_none()
                && view.connect_selected_connector.as_deref() == Some("orders-sink")
        }));
        assert!(cx.debug_bounds("kafka-connect-stale").is_none());
        assert!(cx.debug_bounds("kafka-connect-error").is_none());

        state.store(2, Ordering::Release);
        click(cx, "kafka-connect-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.connectors_loaded
                && view.connect_connectors.is_empty()
                && view.connect_selected_connector.is_none()
        }));
        assert!(cx.debug_bounds("kafka-connect-empty").is_some());
    }
}
