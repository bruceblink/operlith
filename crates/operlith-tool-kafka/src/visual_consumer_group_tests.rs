use super::*;

use crate::KafkaRangeMode;

struct KafkaConsumerGroupTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaConsumerGroupTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_consumer_groups_fit_three_window_widths_with_long_fields(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("消费者组布局 Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaConsumerGroupTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    let group_id = "operlith.integration.consumer".to_owned();
    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = Some(KafkaClusterMetadata {
            cluster_id: Some("consumer-group-layout-cluster".into()),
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
        view.section = KafkaSection::ConsumerGroups;
        view.read_only = KafkaReadOnlyState::ReadWrite;
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.loading_consumer_groups = false;
        view.consumer_groups_loaded = true;
        view.consumer_groups = vec![KafkaConsumerGroup {
            group_id: group_id.clone(),
            state: Some("Stable".into()),
            protocol: Some("range".into()),
            members: vec![KafkaConsumerMember {
                member_id: "member-with-a-deliberately-long-identifier-for-narrow-window-layout"
                    .into(),
                client_id: "consumer-client-with-a-long-name".into(),
                client_host: Some(
                    "/192.168.100.25-with-an-extra-long-host-description-for-layout".into(),
                ),
                assigned_partitions: vec![KafkaConsumerPartitionAssignment {
                    topic: "operlith.integration.messages.with-a-long-topic-name".into(),
                    partition: 123,
                }],
            }],
            offsets: vec![KafkaConsumerGroupOffset {
                topic: "operlith.integration.messages.with-a-long-topic-name".into(),
                partition: 123,
                committed_offset: Some(1000),
                end_offset: Some(1250),
                lag: Some(250),
            }],
        }];
        view.selected_consumer_group = Some(group_id.clone());
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(!kafka_entity.read_with(visual_cx, |view, _| view.consumer_group_reset_expanded));
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-reset-earliest")
            .is_none()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-reset-latest")
            .is_none()
    );
    kafka_entity.update(visual_cx, |view, cx| {
        view.consumer_group_reset_expanded = true;
        cx.notify();
    });

    for (width, height) in [
        (360.0, 900.0),
        (1024.0, 900.0),
        (1120.0, 900.0),
        (1440.0, 900.0),
    ] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();

        for selector in [
            "kafka-consumer-groups",
            "kafka-consumer-group-list",
            "kafka-consumer-group-list-scroll",
            "kafka-consumer-group-row-operlith.integration.consumer",
            "kafka-consumer-group-detail",
            "kafka-consumer-group-detail-name",
            "kafka-consumer-group-members",
            "kafka-consumer-group-offset-rows",
            "kafka-consumer-group-lag-summary",
            "kafka-consumer-group-observed-topics",
            "kafka-consumer-group-reset-toggle",
            "kafka-consumer-group-detail-scroll",
            "kafka-consumer-group-detail-v-scrollbar",
            "kafka-consumer-group-reset-earliest",
            "kafka-consumer-group-reset-latest",
        ] {
            assert_within_width(visual_cx, selector, width);
        }

        let Some(workspace) = visual_cx.debug_bounds("kafka-consumer-groups") else {
            return;
        };
        let Some(list) = visual_cx.debug_bounds("kafka-consumer-group-list") else {
            return;
        };
        let Some(detail) = visual_cx.debug_bounds("kafka-consumer-group-detail") else {
            return;
        };
        assert!(
            list.origin.x >= workspace.origin.x
                && list.origin.x + list.size.width <= workspace.origin.x + workspace.size.width
                && detail.origin.x >= workspace.origin.x
                && detail.origin.x + detail.size.width <= workspace.origin.x + workspace.size.width,
            "消费者组列表和详情不应横向超出工作区: list={list:?}, detail={detail:?}, workspace={workspace:?}"
        );
        let content = visual_cx.debug_bounds("kafka-consumer-group-detail-scroll");
        let gutter = visual_cx.debug_bounds("kafka-consumer-group-detail-v-scrollbar");
        assert!(
            content.zip(gutter).is_some_and(|(content, gutter)| {
                content.right() <= gutter.origin.x && gutter.size.width == px(16.0)
            }),
            "detail scrollbar must not cover offset rows"
        );
        if let Some(content) = content {
            for selector in [
                "kafka-consumer-group-members",
                "kafka-consumer-group-offset-rows",
                "kafka-consumer-group-lag-summary",
            ] {
                assert!(
                    visual_cx.debug_bounds(selector).is_some_and(|panel| {
                        panel.origin.x >= content.origin.x && panel.right() <= content.right()
                    }),
                    "detail panel must fit its scroll viewport: {selector}, width={width}"
                );
            }
        }
        let usable_width = if width <= operlith_ui::shell::SHELL_NARROW_BREAKPOINT {
            width
        } else {
            width - crate::KAFKA_SIDEBAR_WIDTH
        };
        let row = visual_cx.debug_bounds("kafka-consumer-group-row-operlith.integration.consumer");
        let gutter = visual_cx.debug_bounds("kafka-consumer-group-v-scrollbar");
        assert!(
            row.zip(gutter).is_some_and(|(row, gutter)| {
                row.right() <= gutter.origin.x && gutter.size.width == px(16.0)
            }),
            "list scrollbar must not cover consumer group rows"
        );
        if usable_width < 900.0 {
            assert!(
                list.origin.y + list.size.height <= detail.origin.y,
                "紧凑窗口中列表和详情不应重叠: list={list:?}, detail={detail:?}"
            );
        } else {
            assert!(
                list.origin.x + list.size.width <= detail.origin.x,
                "宽窗口中列表和详情不应重叠: list={list:?}, detail={detail:?}"
            );
        }
    }

    click(visual_cx, "kafka-consumer-group-detail-copy");
    let copied_group = visual_cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default();
    assert_eq!(copied_group, group_id, "消费者组复制按钮应保留完整 ID");

    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.set_form_from_config(&cluster, window, cx);
            view.read_only = KafkaReadOnlyState::ReadWrite;
            cx.notify();
        });
    });
    visual_cx.run_until_parked();

    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-reset-earliest")
            .is_none()
    );
    click(visual_cx, "kafka-consumer-group-reset-toggle");
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-reset-earliest")
            .is_some()
    );
    assert!(visual_cx.debug_bounds("operlith-confirm-ok").is_none());

    click(visual_cx, "kafka-consumer-group-reset-earliest");
    visual_cx.run_until_parked();
    assert!(
        visual_cx.debug_bounds("operlith-confirm-ok").is_some(),
        "重置消费者组 Offset 前必须显示确认对话框"
    );
    click_confirm_button_and_wait_for_exit(visual_cx, "operlith-confirm-cancel");

    click(visual_cx, "kafka-consumer-group-reset-latest");
    visual_cx.run_until_parked();
    assert!(
        visual_cx.debug_bounds("operlith-confirm-ok").is_some(),
        "重置到末尾前必须显示确认对话框"
    );
    click_confirm_button_and_wait_for_exit(visual_cx, "operlith-confirm-cancel");

    kafka_entity.update(visual_cx, |view, cx| {
        let mut other = view.consumer_groups[0].clone();
        other.group_id = "other-group".into();
        view.consumer_groups.push(other);
        view.select_consumer_group("other-group".into(), cx);
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-reset-earliest")
            .is_none()
    );
    kafka_entity.update(visual_cx, |view, cx| {
        view.toggle_admin_mode(cx);
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-reset-toggle")
            .is_none()
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-offset-rows")
            .is_some()
    );
}

#[gpui_kit::test]
fn kafka_consumer_group_offset_browse_preserves_message_context(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("消费者组定位 Kafka", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(KafkaService::new(
        Arc::new(FakeKafkaDriver),
        Arc::new(FakeStorage {
            cluster: cluster.clone(),
        }),
    ));
    let group = KafkaConsumerGroup {
        group_id: "consumer-browse-group".into(),
        state: Some("Stable".into()),
        protocol: Some("range".into()),
        members: Vec::new(),
        offsets: (0..crate::CONSUMER_GROUP_OFFSET_PAGE_SIZE)
            .map(|index| KafkaConsumerGroupOffset {
                topic: format!("earlier-{index}"),
                partition: 0,
                committed_offset: Some(1),
                end_offset: Some(1),
                lag: Some(0),
            })
            .chain([KafkaConsumerGroupOffset {
                topic: "events".into(),
                partition: 2,
                committed_offset: Some(18),
                end_offset: Some(24),
                lag: Some(6),
            }])
            .collect(),
    };
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaConsumerGroupTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.consumer_groups = vec![group.clone()];
        view.selected_consumer_group = Some(group.group_id.clone());
        view.section = KafkaSection::ConsumerGroups;
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.loading_consumer_groups = false;
        view.consumer_groups_loaded = true;
        view.message_mode = crate::KafkaMessageMode::Produce;
        view.message_page = Some(KafkaMessagePage::empty());
        view.selected_message = Some(0);
        cx.notify();
    });
    visual_cx.simulate_resize(size(px(1200.0), px(800.0)));
    visual_cx.run_until_parked();

    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-browse-events-2-18")
            .is_none()
    );
    let group_request = kafka_entity.read_with(visual_cx, |view, _| view.consumer_group_request_id);
    click(visual_cx, "kafka-consumer-offset-next");
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        view.consumer_group_offset_page_index == 1
            && view.consumer_group_request_id == group_request
    }));
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-browse-earlier-0-0-1")
            .is_none()
    );
    click(visual_cx, "kafka-consumer-offset-previous");
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-browse-events-2-18")
            .is_none()
    );
    click(visual_cx, "kafka-consumer-offset-next");
    visual_cx.run_until_parked();

    let viewport = visual_cx.debug_bounds("kafka-consumer-group-detail-scroll");
    let target = visual_cx.debug_bounds("kafka-consumer-group-browse-events-2-18");
    assert!(viewport.is_some() && target.is_some());
    let (Some(viewport), Some(target)) = (viewport, target) else {
        return;
    };
    kafka_entity.update(visual_cx, |view, cx| {
        let max = view.consumer_group_detail_scroll.max_offset();
        let distance = f32::from(target.center().y - viewport.center().y);
        let offset = distance.clamp(0.0, f32::from(max.y));
        view.consumer_group_detail_scroll
            .set_offset(point(px(0.0), px(-offset)));
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(
        visual_cx
            .debug_bounds("kafka-consumer-group-browse-events-2-18")
            .is_some_and(|bounds| {
                bounds.origin.y >= viewport.origin.y && bounds.bottom() <= viewport.bottom()
            }),
        "committed-offset action must be visible before clicking"
    );
    click(visual_cx, "kafka-consumer-group-browse-events-2-18");
    visual_cx.run_until_parked();

    let state = kafka_entity.read_with(visual_cx, |view, cx| {
        (
            view.section,
            view.topic_input.read(cx).value().to_string(),
            view.partition_input.read(cx).value().to_string(),
            view.start_offset_input.read(cx).value().to_string(),
            view.end_offset_input.read(cx).value().to_string(),
            view.range_mode,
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
    assert_eq!(state.2, "2");
    assert_eq!(state.3, "18");
    assert!(state.4.is_empty());
    assert_eq!(state.5, KafkaRangeMode::Offset);
    assert!(state.6, "切换消费者组定位后应清理旧消息页");
    assert!(state.7, "切换消费者组定位后应清理旧消息选择");
    assert!(state.8, "切换消费者组定位时不应自动启动消息读取");
}

struct RefreshableGroupDriver {
    fail: Arc<std::sync::atomic::AtomicBool>,
}

#[async_trait]
impl KafkaDriver for RefreshableGroupDriver {
    async fn test_connection(&self, _config: &KafkaClusterConfig) -> Result<()> {
        Ok(())
    }

    async fn list_consumer_groups(
        &self,
        config: &KafkaClusterConfig,
    ) -> Result<Vec<KafkaConsumerGroup>> {
        if self.fail.load(std::sync::atomic::Ordering::Acquire) {
            return Err(DomainError::InvalidConfig(
                "模拟消费者组读取失败。".repeat(120),
            ));
        }
        FakeKafkaDriver.list_consumer_groups(config).await
    }
}

#[gpui_kit::test]
fn consumer_group_failed_refresh_retains_snapshot_and_blocks_offset_reset(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering};

    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Group recovery", vec!["127.0.0.1:19092".into()]);
    let fail = Arc::new(AtomicBool::new(false));
    let service = Arc::new(KafkaService::new(
        Arc::new(RefreshableGroupDriver { fail: fail.clone() }),
        Arc::new(FakeStorage {
            cluster: cluster.clone(),
        }),
    ));
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaConsumerGroupTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "consumer group fixture");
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
                view.section = KafkaSection::ConsumerGroups;
                view.loading_clusters = false;
                view.loading_runtime = false;
                view.loading_consumer_groups = false;
                view.consumer_groups.clear();
                view.consumer_groups_loaded = false;
                view.consumer_group_error = None;
                view.selected_consumer_group = None;
                view.notice = None;
                view.read_only = KafkaReadOnlyState::ReadWrite;
                view.consumer_group_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                cx.notify();
            });
        });
        fail.store(false, Ordering::Release);
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("kafka-consumer-group-unavailable")
                .is_some()
        );
        click(cx, "kafka-consumer-groups-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.consumer_groups_loaded
                && view.selected_consumer_group.as_deref() == Some("operlith.integration.consumer")
        }));
        assert!(
            cx.debug_bounds("kafka-consumer-group-lag-summary")
                .is_some()
        );

        fail.store(true, Ordering::Release);
        click(cx, "kafka-consumer-groups-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            !view.consumer_groups_loaded
                && view.consumer_group_error.is_some()
                && view.consumer_groups.len() == 1
                && view.selected_consumer_group.as_deref() == Some("operlith.integration.consumer")
        }));
        assert!(cx.debug_bounds("kafka-consumer-group-error").is_some());
        assert!(cx.debug_bounds("kafka-consumer-group-stale").is_some());
        assert!(
            cx.debug_bounds("kafka-consumer-group-row-operlith.integration.consumer")
                .is_some()
        );
        let error = cx.debug_bounds("kafka-consumer-group-error");
        assert!(error.is_some_and(|bounds| bounds.size.height <= px(92.0)));

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.begin_reset_consumer_group_offsets(
                    crate::consumer_group_admin::ConsumerGroupOffsetResetTarget::Earliest,
                    window,
                    cx,
                );
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_none());
        fail.store(false, Ordering::Release);
        click(cx, "kafka-consumer-groups-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.consumer_groups_loaded
                && view.consumer_group_error.is_none()
                && view.consumer_groups.len() == 1
        }));
        assert!(cx.debug_bounds("kafka-consumer-group-error").is_none());
        assert!(cx.debug_bounds("kafka-consumer-group-stale").is_none());

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.consumer_group_search
                    .update(cx, |input, cx| input.set_value("no-match", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-consumer-group-no-match").is_some());
        assert!(
            cx.debug_bounds("kafka-consumer-group-selection-filtered")
                .is_some()
        );
        assert!(cx.debug_bounds("kafka-consumer-group-detail").is_some());
    }
}
