use super::*;

#[gpui_kit::test]
fn protocol_metrics_panels_remain_aligned_through_loading_empty_and_ready(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Protocol panels", vec!["127.0.0.1:19092".into()]);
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
        view.section = KafkaSection::Overview;
        cx.notify();
    });

    let mut ready = snapshot();
    ready.topics[0].name = "long.topic.name.for.responsive.protocol.metrics".repeat(4);
    ready.consumer_groups[0].group_id = "long-consumer-group-name-".repeat(8);
    let topic = ready.topics[0].clone();
    let group = ready.consumer_groups[0].clone();
    // Preserve the existing table budgets even with larger snapshots.
    ready.topics.extend((1..51).map(|index| {
        let mut entry = topic.clone();
        entry.name = format!("topic-{index}");
        entry.partitions.clear();
        entry
    }));
    ready.consumer_groups.extend((1..51).map(|index| {
        let mut entry = group.clone();
        entry.group_id = format!("group-{index}");
        entry
    }));
    let mut empty = ready.clone();
    empty.topics.clear();
    empty.consumer_groups.clear();

    let panels = [
        "kafka-metrics-topics",
        "kafka-metrics-partition-health",
        "kafka-metrics-consumer-groups",
    ];
    for mode in [
        gpui_kit::component::ThemeMode::Light,
        gpui_kit::component::ThemeMode::Dark,
    ] {
        visual_cx.update(|window, app| {
            gpui_kit::component::Theme::change(mode, Some(window), app);
        });
        for width in [360.0, 900.0, 1200.0] {
            visual_cx.simulate_resize(size(px(width), px(900.0)));
            let mut previous_horizontal_bounds = None;
            for state in [None, Some(&empty), Some(&ready)] {
                view.update(visual_cx, |view, cx| {
                    view.metrics_snapshot = state.cloned();
                    view.metrics_loading = state.is_none();
                    cx.notify();
                });
                visual_cx.run_until_parked();
                let bounds = panels.map(|selector| visual_cx.debug_bounds(selector));
                assert!(
                    bounds.iter().all(Option::is_some),
                    "all states need stable panel IDs"
                );
                let horizontal_bounds =
                    bounds.map(|bound| bound.map(|b| (b.origin.x, b.size.width)));
                if let Some(previous) = previous_horizontal_bounds {
                    assert_eq!(
                        horizontal_bounds, previous,
                        "state changes must not shift panel widths: {width}"
                    );
                }
                previous_horizontal_bounds = Some(horizontal_bounds);
                for selector in panels {
                    super::super::assert_within_width(visual_cx, selector, width);
                }

                if state == Some(&empty) {
                    for selector in [
                        "kafka-metrics-empty-当前快照没有 Topic 数据",
                        "kafka-metrics-empty-当前快照没有消费者组数据",
                    ] {
                        super::super::assert_within_width(visual_cx, selector, width);
                    }
                } else if state == Some(&ready) {
                    for (name, row) in [
                        ("kafka-metrics-topic-name-0", "kafka-metrics-topic-row-0"),
                        ("kafka-metrics-group-name-0", "kafka-metrics-group-row-0"),
                    ] {
                        let name = visual_cx.debug_bounds(name);
                        let row = visual_cx.debug_bounds(row);
                        assert!(
                            name.zip(row).is_some_and(|(name, row)| {
                                name.origin.x >= row.origin.x
                                    && name.right() <= row.right()
                                    && name.size.width >= px(100.0)
                            }),
                            "metric name must remain readable: width={width}"
                        );
                    }
                    assert!(
                        visual_cx
                            .debug_bounds("kafka-metrics-topic-row-49")
                            .is_some()
                    );
                    assert!(
                        visual_cx
                            .debug_bounds("kafka-metrics-group-row-49")
                            .is_some()
                    );
                    assert!(
                        visual_cx
                            .debug_bounds("kafka-metrics-topic-row-50")
                            .is_none()
                    );
                    assert!(
                        visual_cx
                            .debug_bounds("kafka-metrics-group-row-50")
                            .is_none()
                    );
                    assert!(view.read_with(visual_cx, |view, _| {
                        view.metrics_snapshot.as_ref() == Some(&ready)
                    }));
                }
            }
        }
    }
}
