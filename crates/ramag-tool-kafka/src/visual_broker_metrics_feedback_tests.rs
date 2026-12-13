use super::*;

#[gpui_kit::test]
fn broker_metrics_failure_keeps_previous_snapshot_and_shows_bounded_diagnostic(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Broker feedback", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(KafkaService::new(
        Arc::new(MetricsKafkaDriver),
        Arc::new(FakeStorage {
            cluster: cluster.clone(),
        }),
    ));
    let mut entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaMetricsTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some());
    let Some(view) = entity else { return };
    visual_cx.run_until_parked();

    let previous = broker_metrics_snapshot();
    let long_error = "Exporter 采集失败，无法读取本次运行指标。".repeat(160);
    view.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = Some(KafkaClusterMetadata {
            cluster_id: Some("metrics-cluster".into()),
            controller_id: Some(1),
            brokers: vec![],
            kafka_version: None,
        });
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.metrics_loading = false;
        view.metrics_snapshot = Some(snapshot());
        view.broker_metrics_snapshot = Some(previous.clone());
        view.broker_metrics_error = Some(long_error.clone());
        view.section = KafkaSection::Overview;
        cx.notify();
    });

    for mode in [
        gpui_kit::component::ThemeMode::Light,
        gpui_kit::component::ThemeMode::Dark,
    ] {
        visual_cx.update(|window, app| {
            gpui_kit::component::Theme::change(mode, Some(window), app);
        });
        for width in [360.0, 900.0, 1200.0] {
            visual_cx.simulate_resize(size(px(width), px(900.0)));
            visual_cx.run_until_parked();
            assert!(view.read_with(visual_cx, |view, _| {
                view.broker_metrics_snapshot.as_ref() == Some(&previous)
                    && view.broker_metrics_error.as_ref() == Some(&long_error)
            }));
            for selector in [
                "kafka-broker-metrics-status-indicator",
                "kafka-broker-metrics-sample-info",
                "kafka-broker-metrics-diagnostic-scroll",
                "kafka-broker-metrics-brokers",
            ] {
                super::super::assert_within_width(visual_cx, selector, width);
            }
            let diagnostic = visual_cx.debug_bounds("kafka-broker-metrics-diagnostic-scroll");
            let panel = visual_cx.debug_bounds("kafka-overview-broker-runtime-metrics");
            assert!(
                diagnostic.zip(panel).is_some_and(|(diagnostic, panel)| {
                    diagnostic.size.height <= px(112.0)
                        && diagnostic.origin.x >= panel.origin.x
                        && diagnostic.right() <= panel.right()
                }),
                "long diagnostic must remain bounded: width={width}"
            );
        }
    }

    // An active retry with an old snapshot keeps rows, not the old failure notice.
    view.update(visual_cx, |view, cx| {
        view.metrics_loading = true;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(view.read_with(visual_cx, |view, _| {
        view.broker_metrics_snapshot.as_ref() == Some(&previous)
            && view.broker_metrics_error.as_ref() == Some(&long_error)
    }));
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-brokers")
            .is_some()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_none()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-loading")
            .is_none()
    );

    // If the retry fails, the failure and preserved snapshot become visible again.
    view.update(visual_cx, |view, cx| {
        view.metrics_loading = false;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_some()
    );

    // Recovery removes only the error notice and preserves the newly read rows.
    view.update(visual_cx, |view, cx| {
        view.broker_metrics_error = None;
        view.broker_metrics_snapshot = Some(previous.clone());
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_none()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-brokers")
            .is_some()
    );

    // A failure before any snapshot must show a diagnostic, not stale rows.
    view.update(visual_cx, |view, cx| {
        view.broker_metrics_snapshot = None;
        view.broker_metrics_error = Some("Exporter connection failed".into());
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_some()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-brokers")
            .is_none()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-empty")
            .is_some()
    );

    // A retry before the first successful snapshot shows loading, not failure.
    view.update(visual_cx, |view, cx| {
        view.metrics_loading = true;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-loading")
            .is_some()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-empty")
            .is_none()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_none()
    );
    assert!(view.read_with(visual_cx, |view, _| {
        view.broker_metrics_snapshot.is_none() && view.broker_metrics_error.is_some()
    }));

    view.update(visual_cx, |view, cx| {
        view.metrics_loading = false;
        view.broker_metrics_error = None;
        view.broker_metrics_snapshot = Some(previous.clone());
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-brokers")
            .is_some()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_none()
    );
}
