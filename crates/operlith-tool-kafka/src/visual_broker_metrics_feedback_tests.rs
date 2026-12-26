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

struct PeriodicRetryBrokerDriver {
    calls: Arc<AtomicUsize>,
    retry_gate: std::sync::Mutex<Option<futures::channel::oneshot::Receiver<()>>>,
}

#[async_trait]
impl KafkaBrokerMetricsDriver for PeriodicRetryBrokerDriver {
    async fn broker_metrics_snapshot(
        &self,
        _config: &KafkaClusterConfig,
    ) -> Result<KafkaBrokerMetricsSnapshot> {
        match self.calls.fetch_add(1, Ordering::SeqCst) {
            0 => Err(operlith_domain::error::DomainError::Other(
                "synthetic first refresh failure".into(),
            )),
            1 => {
                let gate = self
                    .retry_gate
                    .lock()
                    .map_err(|_| {
                        operlith_domain::error::DomainError::Other(
                            "retry fixture lock poisoned".into(),
                        )
                    })?
                    .take()
                    .ok_or_else(|| {
                        operlith_domain::error::DomainError::Other(
                            "retry fixture gate missing".into(),
                        )
                    })?;
                gate.await.map_err(|_| {
                    operlith_domain::error::DomainError::Other("retry fixture dropped".into())
                })?;
                Ok(broker_metrics_snapshot())
            }
            _ => Err(operlith_domain::error::DomainError::Other(
                "unexpected retry after invalidation".into(),
            )),
        }
    }
}

#[gpui_kit::test]
fn periodic_broker_retry_marks_inflight_then_recovers_and_stops(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Periodic broker retry", vec!["127.0.0.1:19092".into()]);
    let calls = Arc::new(AtomicUsize::new(0));
    let (release_retry, retry_gate) = futures::channel::oneshot::channel();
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
        .with_broker_metrics_driver(Arc::new(PeriodicRetryBrokerDriver {
            calls: calls.clone(),
            retry_gate: std::sync::Mutex::new(Some(retry_gate)),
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
            view.selected_cluster_id = Some(cluster.id.clone());
            view.metadata = Some(KafkaClusterMetadata {
                cluster_id: Some("metrics-cluster".into()),
                controller_id: Some(1),
                brokers: vec![],
                kafka_version: None,
            });
            view.loading_clusters = false;
            view.loading_runtime = false;
            view.section = KafkaSection::Overview;
            view.start_metrics_refresh(cluster.clone(), window, cx);
            cx.notify();
        });
    });
    visual_cx.run_until_parked();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(view.read_with(visual_cx, |view, _| {
        !view.metrics_loading && view.broker_metrics_error.is_some()
    }));

    let interval = std::time::Duration::from_secs(u64::from(
        operlith_domain::entities::DEFAULT_KAFKA_METRICS_REFRESH_SECONDS,
    ));
    visual_cx.executor().advance_clock(interval);
    visual_cx.run_until_parked();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(view.read_with(visual_cx, |view, _| {
        view.metrics_loading
            && view.broker_metrics_error.is_some()
            && view.broker_metrics_snapshot.is_none()
    }));
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-loading")
            .is_some()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-broker-metrics-diagnostic-scroll")
            .is_none()
    );

    assert!(release_retry.send(()).is_ok(), "retry gate must be open");
    visual_cx.run_until_parked();
    assert!(view.read_with(visual_cx, |view, _| {
        !view.metrics_loading
            && view.broker_metrics_error.is_none()
            && view.broker_metrics_snapshot.is_some()
    }));

    view.update(visual_cx, |view, cx| {
        view.invalidate_metrics_refresh();
        cx.notify();
    });
    visual_cx.executor().advance_clock(interval);
    visual_cx.run_until_parked();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(view.read_with(visual_cx, |view, _| !view.metrics_loading));
}
