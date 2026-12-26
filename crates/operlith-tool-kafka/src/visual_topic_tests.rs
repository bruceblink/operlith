use super::*;

struct KafkaTopicTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaTopicTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_topics_reflow_header_and_split_at_supported_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("主题布局 Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaTopicTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = Some(KafkaClusterMetadata {
            cluster_id: Some("topic-layout-cluster".into()),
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
        view.topics = (0..32)
            .map(|index| KafkaTopic {
                name: if index == 0 {
                    "operlith.integration.topic-with-a-long-name".into()
                } else {
                    format!("operlith.integration.topic-{index:02}")
                },
                internal: false,
                partitions: vec![KafkaPartition {
                    id: 0,
                    leader: Some(0),
                    replicas: vec![0],
                    isr: vec![0],
                    low_watermark: Some(0),
                    high_watermark: Some(1),
                }],
            })
            .collect();
        view.selected_topic = Some("operlith.integration.topic-with-a-long-name".into());
        view.section = KafkaSection::Topics;
        view.loading_clusters = false;
        view.loading_runtime = false;
        cx.notify();
    });
    visual_cx.run_until_parked();

    for (width, height) in [(360.0, 900.0), (900.0, 780.0), (1440.0, 900.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        let topics = visual_cx.debug_bounds("kafka-topics");
        let header = visual_cx.debug_bounds("kafka-topic-header");
        let search = visual_cx.debug_bounds("kafka-topic-search");
        let split = visual_cx.debug_bounds("kafka-topic-split");
        let list = visual_cx.debug_bounds("kafka-topic-list-panel");
        let list_content = visual_cx.debug_bounds("kafka-topic-list-content");
        let scrollbar = visual_cx.debug_bounds("kafka-topic-v-scrollbar");
        let detail = visual_cx.debug_bounds("kafka-topic-detail");
        let actions = visual_cx.debug_bounds("kafka-topic-actions");
        let partitions = visual_cx.debug_bounds("kafka-partition-scroll");
        let partition_scrollbar = visual_cx.debug_bounds("kafka-partition-v-scrollbar");
        assert!(
            partitions
                .zip(partition_scrollbar)
                .is_some_and(|(content, gutter)| {
                    content.size.height > px(0.0)
                        && content.right() <= gutter.origin.x
                        && gutter.size.width == px(crate::KAFKA_TOPIC_SCROLLBAR_WIDTH)
                }),
            "Partition 内容必须与滚动条独立布局"
        );
        assert!(
            topics.is_some()
                && header.is_some()
                && search.is_some()
                && split.is_some()
                && list.is_some()
                && list_content.is_some()
                && scrollbar.is_some()
                && detail.is_some(),
            "主题页的标题、搜索、列表和详情都应参与布局"
        );
        let (
            Some(topics),
            Some(header),
            Some(search),
            Some(split),
            Some(list),
            Some(list_content),
            Some(scrollbar),
            Some(detail),
        ) = (
            topics,
            header,
            search,
            split,
            list,
            list_content,
            scrollbar,
            detail,
        )
        else {
            return;
        };

        for selector in [
            "kafka-topic-header",
            "kafka-topic-search",
            "kafka-topic-split",
            "kafka-topic-list-panel",
            "kafka-topic-detail",
            "kafka-topic-actions",
            "kafka-topic-expand",
            "kafka-topic-delete",
            "kafka-open-topic-messages",
            "kafka-topic-partition-browse-0",
        ] {
            assert_within_width(visual_cx, selector, width);
        }
        assert!(
            header.origin.x >= topics.origin.x
                && header.right() <= topics.right()
                && search.origin.x >= header.origin.x
                && search.right() <= header.right(),
            "主题标题和搜索框不能越出页面: topics={topics:?}, header={header:?}, search={search:?}"
        );
        assert!(
            split.origin.x >= topics.origin.x
                && split.right() <= topics.right()
                && list.right() <= split.right()
                && detail.right() <= split.right(),
            "主题列表和详情不能横向越出分栏: split={split:?}, list={list:?}, detail={detail:?}"
        );
        assert!(
            list_content.origin.x >= list.origin.x
                && list_content.right() <= scrollbar.origin.x
                && scrollbar.right() <= list.right()
                && scrollbar.origin.x >= list.origin.x
                && scrollbar.size.width == px(16.0),
            "主题列表内容不能被滚动条覆盖，滚动条应使用完整交互宽度并贴合列表边缘: list={list:?}, list_content={list_content:?}, scrollbar={scrollbar:?}"
        );
        assert!(
            list.size.height >= px(300.0),
            "主题列表应保留足够的可用高度: width={width}, list={list:?}"
        );

        if width < 700.0 {
            assert!(
                header.origin.y + header.size.height > search.origin.y,
                "极窄窗口应将主题搜索框移到标题下方: header={header:?}, search={search:?}"
            );
        }
        if width < 1200.0 {
            assert!(
                list.bottom() <= detail.origin.y && detail.bottom() <= split.bottom(),
                "紧凑窗口中列表和详情应上下排列且留在分栏内: split={split:?}, list={list:?}, detail={detail:?}"
            );
        } else {
            assert!(
                list.right() <= detail.origin.x && detail.bottom() <= split.bottom(),
                "宽窗口中列表和详情应左右排列且留在分栏内: split={split:?}, list={list:?}, detail={detail:?}"
            );
        }
        assert!(
            actions.is_some_and(|actions| {
                actions.origin.x >= detail.origin.x
                    && actions.right() <= detail.right()
                    && actions.origin.y >= detail.origin.y
                    && actions.bottom() <= detail.bottom()
            }),
            "主题操作栏应留在详情面板内: actions={actions:?}, detail={detail:?}"
        );
    }
}

#[gpui_kit::test]
fn kafka_topic_partition_browse_preserves_message_context(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Topic 定位 Kafka", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(KafkaService::new(
        Arc::new(FakeKafkaDriver),
        Arc::new(FakeStorage {
            cluster: cluster.clone(),
        }),
    ));
    let topic = KafkaTopic {
        name: "events".into(),
        internal: false,
        partitions: vec![KafkaPartition {
            id: 2,
            leader: Some(0),
            replicas: vec![0],
            isr: vec![0],
            low_watermark: Some(2),
            high_watermark: Some(12),
        }],
    };
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaTopicTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.topics = vec![topic.clone()];
        view.selected_topic = Some(topic.name.clone());
        view.section = KafkaSection::Topics;
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.message_mode = crate::KafkaMessageMode::Live;
        view.message_page = Some(KafkaMessagePage::empty());
        view.selected_message = Some(0);
        cx.notify();
    });
    visual_cx.simulate_resize(size(px(1200.0), px(800.0)));
    visual_cx.run_until_parked();

    click(visual_cx, "kafka-topic-partition-browse-2");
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
    assert_eq!(state.1, "events");
    assert_eq!(state.2, "events");
    assert_eq!(state.3, "2");
    assert!(state.4, "切换 Partition 后应清理旧消息页");
    assert!(state.5, "切换 Partition 后应清理旧消息选择");
    assert!(state.6, "切换 Partition 时不应自动启动消息读取");
}

#[gpui_kit::test]
fn kafka_topic_browsing_preserves_draft_and_selection_across_feedback(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Topic browsing", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(KafkaService::new(
        Arc::new(FakeKafkaDriver),
        Arc::new(FakeStorage {
            cluster: cluster.clone(),
        }),
    ));
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaTopicTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "Kafka Topic fixture");
    let Some(view) = entity else {
        return;
    };
    cx.simulate_resize(size(px(1440.0), px(900.0)));
    cx.run_until_parked();
    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.clusters = vec![cluster.clone()];
                view.selected_cluster_id = Some(cluster.id.clone());
                view.section = KafkaSection::Topics;
                view.loading_clusters = false;
                view.loading_runtime = false;
                view.topics.clear();
                view.topics_loaded = false;
                view.selected_topic = None;
                view.runtime_error = None;
                view.notice = None;
                view.topic_create_expanded = false;
                view.read_only = KafkaReadOnlyState::ReadOnly;
                view.topic_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                view.topic_create_name.update(cx, |input, cx| {
                    input.set_value("retained-draft", window, cx)
                });
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topics-unavailable").is_some());
        click(cx, "kafka-topic-create-toggle");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topic-create-form").is_none());

        view.update(cx, |view, cx| {
            view.topics_loaded = true;
            view.read_only = KafkaReadOnlyState::ReadWrite;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topics-empty").is_some());
        click(cx, "kafka-topic-create-toggle");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topic-create-form").is_some());
        click(cx, "kafka-topic-create-toggle");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topic-create-form").is_none());
        assert!(view.read_with(cx, |view, cx| {
            view.topic_create_name.read(cx).value() == "retained-draft"
        }));

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.topics = vec![KafkaTopic {
                    name: "events".into(),
                    internal: false,
                    partitions: Vec::new(),
                }];
                view.selected_topic = Some("events".into());
                view.topic_search
                    .update(cx, |input, cx| input.set_value("different", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topics-no-match").is_some());
        assert!(cx.debug_bounds("kafka-topic-selection-filtered").is_some());
        assert!(cx.debug_bounds("kafka-topic-partitions-empty").is_some());
        assert!(view.read_with(cx, |view, _| {
            view.selected_topic.as_deref() == Some("events")
        }));

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.topic_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                view.runtime_error = Some("模拟元数据同步失败".into());
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topic-row-events").is_some());
        assert!(cx.debug_bounds("kafka-topic-retry").is_some());
        assert!(
            cx.debug_bounds("kafka-topic-runtime-error-scroll")
                .is_some()
        );
        assert!(cx.debug_bounds("kafka-topic-selection-filtered").is_none());
    }
}
