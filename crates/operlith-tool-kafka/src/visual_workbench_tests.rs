use super::*;
use operlith_domain::{
    entities::{KafkaMessageProduceRequest, KafkaMessageProduceResult},
    traits::KafkaProducerDriver,
};
use std::sync::Mutex;

struct WorkbenchHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for WorkbenchHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div().size_full().child(self.view.clone())
    }
}

/// A submitted write cannot be cancelled by changing the selected profile.
struct PendingProducer {
    endpoints: Arc<Mutex<Vec<Vec<String>>>>,
    release: async_channel::Receiver<()>,
}

#[async_trait]
impl KafkaProducerDriver for PendingProducer {
    async fn produce_message(
        &self,
        config: &KafkaClusterConfig,
        request: &KafkaMessageProduceRequest,
    ) -> Result<KafkaMessageProduceResult> {
        self.endpoints
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(config.bootstrap_servers.clone());
        self.release
            .recv()
            .await
            .map_err(|_| DomainError::InvalidConfig("producer fixture closed".into()))?;
        Ok(KafkaMessageProduceResult::new(
            request.topic.clone(),
            request.partition.unwrap_or(0),
            42,
            None,
        ))
    }
}

#[gpui_kit::test]
fn kafka_workbench_preserves_saved_context_and_serializes_remote_writes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let first = KafkaClusterConfig::new("Saved Kafka", vec!["127.0.0.1:19092".into()]);
    let second = KafkaClusterConfig::new("Other Kafka", vec!["127.0.0.1:29092".into()]);
    let endpoints = Arc::new(Mutex::new(Vec::new()));
    let (release, receiver) = async_channel::bounded(1);
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: first.clone(),
            }),
        )
        .with_admin_driver(Arc::new(FakeKafkaAdminDriver))
        .with_producer_driver(Arc::new(PendingProducer {
            endpoints: endpoints.clone(),
            release: receiver,
        })),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| WorkbenchHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some());
    let Some(view) = entity else { return };
    cx.simulate_resize(size(px(1440.0), px(900.0)));
    cx.run_until_parked();
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.clusters = vec![first.clone(), second.clone()];
            view.select_cluster(first.id.clone(), window, cx);
        });
    });
    cx.run_until_parked();

    // The connection-test form may target a draft. It must not overwrite the
    // metadata or generation of the saved cluster until the draft is saved.
    let runtime = view.read_with(cx, |view, _| view.runtime_request_id);
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            crate::set_value(&view.bootstrap_servers, "127.0.0.1:39092", window, cx);
            view.test_connection(window, cx);
        });
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| {
        view.runtime_request_id == runtime
            && view
                .notice
                .as_ref()
                .is_some_and(|(message, error)| !error && message.contains("草稿连接测试成功"))
    }));

    // An existing modal cannot authorize a write after a profile switch, even
    // if the user returns to the original profile before confirming.
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.read_only = KafkaReadOnlyState::ReadWrite;
            view.section = KafkaSection::Messages;
            view.message_mode = super::super::KafkaMessageMode::Produce;
            crate::set_value(&view.produce_topic_input, "events", window, cx);
            crate::set_value(&view.produce_value_input, "stale", window, cx);
            view.begin_message_produce(window, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("operlith-confirm-ok").is_some());
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.select_cluster(second.id.clone(), window, cx);
            view.select_cluster(first.id.clone(), window, cx);
            view.read_only = KafkaReadOnlyState::ReadWrite;
            cx.notify();
        });
    });
    cx.run_until_parked();
    click_confirm_button_and_wait_for_exit(cx, "operlith-confirm-ok");
    assert!(
        endpoints
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty()
    );

    // The real asynchronous fixture holds the producer pending across a tab
    // change. It records the target passed by the production service layer.
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            crate::set_value(&view.bootstrap_servers, "127.0.0.1:39092", window, cx);
            crate::set_value(&view.produce_topic_input, "events", window, cx);
            crate::set_value(&view.produce_value_input, "confirmed", window, cx);
            view.navigate_to_section(KafkaSection::Messages, window, cx);
            view.message_mode = super::super::KafkaMessageMode::Produce;
            view.begin_message_produce(window, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("operlith-confirm-ok").is_some());
    click_confirm_button_and_wait_for_exit(cx, "operlith-confirm-ok");
    cx.run_until_parked();
    assert_eq!(
        endpoints
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_slice(),
        std::slice::from_ref(&first.bootstrap_servers)
    );
    let generations = view.read_with(cx, |view, _| {
        (
            view.profile_operation_id,
            view.runtime_request_id,
            view.produce_operation_id,
        )
    });
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.navigate_to_section(KafkaSection::Config, window, cx);
            view.new_profile(window, cx);
            view.select_cluster(second.id.clone(), window, cx);
            view.save_profile(window, cx);
            view.confirm_delete(first.id.clone(), window, cx);
            view.test_connection(window, cx);
            view.retry_runtime(window, cx);
            view.begin_create_topic(window, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("kafka-config").is_some());
    assert!(cx.debug_bounds("operlith-confirm-ok").is_none());
    assert!(view.read_with(cx, |view, _| {
        view.producing
            && view.remote_write_active()
            && view.admin_write_blocked()
            && view.selected_cluster_id.as_ref() == Some(&first.id)
            && (
                view.profile_operation_id,
                view.runtime_request_id,
                view.produce_operation_id,
            ) == generations
            && !view.saving
            && !view.deleting
            && !view.testing
    }));
    assert!(release.try_send(()).is_ok());
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| !view.remote_write_active()));
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.select_cluster(second.id.clone(), window, cx)
        });
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| {
        view.selected_cluster_id.as_ref() == Some(&second.id)
            && !view.read_only.allows_admin()
            && !view.remote_write_active()
            && view.config_entries.is_empty()
            && view.acls.is_empty()
    }));
}

#[gpui_kit::test]
fn kafka_workbench_all_sections_share_responsive_shell(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("Workbench Kafka", vec!["127.0.0.1:19092".into()]);
    cluster.schema_registry.endpoint = Some("http://127.0.0.1:18081".into());
    cluster.connect.endpoint = Some("http://127.0.0.1:18083".into());
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_admin_driver(Arc::new(FakeKafkaAdminDriver)),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| WorkbenchHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some());
    let Some(view) = entity else { return };
    cx.run_until_parked();
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.select_cluster(cluster.id.clone(), window, cx)
        });
    });
    cx.run_until_parked();
    let sections = [
        (KafkaSection::Overview, "kafka-overview"),
        (KafkaSection::Topics, "kafka-topics"),
        (KafkaSection::Messages, "kafka-messages"),
        (KafkaSection::ConsumerGroups, "kafka-consumer-groups"),
        (KafkaSection::SchemaRegistry, "kafka-schema-registry"),
        (KafkaSection::Connect, "kafka-connect"),
        (KafkaSection::KsqlDb, "kafka-ksqldb-query"),
        (KafkaSection::Acls, "kafka-acls"),
        (KafkaSection::Config, "kafka-config"),
    ];
    for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
            cx.simulate_resize(size(px(width), px(height)));
            for (section, selector) in sections {
                cx.update(|window, app| {
                    view.update(app, |view, cx| {
                        view.navigate_to_section(section, window, cx)
                    });
                });
                cx.run_until_parked();
                assert_within_width(cx, "kafka-root", width);
                assert_within_width(cx, "kafka-main", width);
                assert_within_width(cx, "kafka-workspace-tabs", width);
                assert_within_width(cx, selector, width);
                assert!(view.read_with(cx, |view, _| {
                    view.section == section
                        && view.selected_cluster_id.as_ref() == Some(&cluster.id)
                }));
            }
        }
    }
}
