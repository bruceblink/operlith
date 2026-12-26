use super::*;

struct KafkaConfigTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaConfigTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_config_entries_fit_three_window_widths_with_long_values(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("配置布局 Kafka", vec!["127.0.0.1:19092".into()]);
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_admin_driver(Arc::new(FakeKafkaAdminDriver)),
    );
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaConfigTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    let config_key = "retention.ms".to_owned();
    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.clusters = vec![cluster.clone()];
            view.selected_cluster_id = Some(cluster.id.clone());
            view.metadata = Some(KafkaClusterMetadata {
                cluster_id: Some("config-layout-cluster".into()),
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
            view.section = KafkaSection::TopicConfig;
            view.selected_topic = Some("events".into());
            crate::set_value(&view.config_resource_name, "events", window, cx);
            view.loading_clusters = false;
            view.loading_runtime = false;
            view.loading_configs = false;
            view.read_only = KafkaReadOnlyState::ReadWrite;
            view.config_resource_type = KafkaConfigResourceType::Topic;
            view.config_snapshot_scope = Some((
                cluster.id.clone(),
                KafkaConfigResourceType::Topic,
                crate::value(&view.config_resource_name, cx),
            ));
            view.config_snapshot_current = true;
            view.selected_config_key = Some(config_key.clone());
            view.config_entries = vec![KafkaConfigEntry {
                key: config_key.clone(),
                value: Some("very-long-kafka-config-value-".repeat(24)),
                source: KafkaConfigSource::DynamicTopic,
                is_read_only: false,
                is_default: false,
                is_sensitive: false,
            }];
            cx.notify();
        });
    });
    visual_cx.run_until_parked();

    for (width, height) in [(360.0, 900.0), (1024.0, 900.0), (1440.0, 900.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        for selector in [
            "kafka-topic-config",
            "kafka-remote-config",
            "kafka-config-query",
            "kafka-config-list",
            "kafka-config-list-v-scrollbar",
            "kafka-config-detail",
            "kafka-config-detail-scroll",
            "kafka-config-detail-v-scrollbar",
            "kafka-config-entry-retention.ms",
            "kafka-config-set-retention.ms",
            "kafka-config-delete-retention.ms",
        ] {
            assert_within_width(visual_cx, selector, width);
        }
        let list = visual_cx.debug_bounds("kafka-config-list");
        let list_gutter = visual_cx.debug_bounds("kafka-config-list-v-scrollbar");
        let detail = visual_cx.debug_bounds("kafka-config-detail-scroll");
        let detail_gutter = visual_cx.debug_bounds("kafka-config-detail-v-scrollbar");
        assert!(
            list.zip(list_gutter)
                .is_some_and(|(view, gutter)| view.right() <= gutter.origin.x
                    && gutter.size.width == px(16.0))
        );
        assert!(
            detail
                .zip(detail_gutter)
                .is_some_and(|(view, gutter)| view.right() <= gutter.origin.x
                    && gutter.size.width == px(16.0))
        );
        let Some(entry) = visual_cx.debug_bounds("kafka-config-entry-retention.ms") else {
            return;
        };
        let Some(set_button) = visual_cx.debug_bounds("kafka-config-set-retention.ms") else {
            return;
        };
        let Some(delete_button) = visual_cx.debug_bounds("kafka-config-delete-retention.ms") else {
            return;
        };
        assert!(
            set_button.origin.x >= entry.origin.x
                && delete_button.origin.x >= entry.origin.x
                && set_button.right() <= entry.right()
                && delete_button.right() <= entry.right()
                && set_button.bottom() <= entry.bottom()
                && delete_button.bottom() <= entry.bottom(),
            "配置项操作组不应越出配置行: width={width}, entry={entry:?}, set={set_button:?}, delete={delete_button:?}"
        );
    }

    assert!(
        kafka_entity.read_with(visual_cx, |view, _| view.config_entries[0].key
            == config_key),
        "配置项长值布局检查不应修改配置状态"
    );
}

use operlith_domain::entities::{KafkaConfigUpdateOperation, KafkaConfigUpdateRequest};
use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering},
};

type ConfigWrites = Arc<Mutex<Vec<(Vec<String>, KafkaConfigUpdateRequest)>>>;

struct ConfigSnapshotDriver {
    mode: Arc<AtomicU8>,
    writes: ConfigWrites,
}

#[async_trait]
impl KafkaAdminDriver for ConfigSnapshotDriver {
    async fn describe_configs(
        &self,
        _config: &KafkaClusterConfig,
        resource_type: KafkaConfigResourceType,
        resource_name: &str,
    ) -> Result<KafkaConfigResource> {
        let mode = self.mode.load(Ordering::Acquire);
        if mode == 1 {
            return Err(DomainError::InvalidConfig("模拟读取配置失败。".repeat(100)));
        }
        let entries = if mode == 2 {
            Vec::new()
        } else {
            vec![
                KafkaConfigEntry {
                    key: "retention.ms".into(),
                    value: Some("60000".into()),
                    source: KafkaConfigSource::DynamicTopic,
                    is_read_only: false,
                    is_default: false,
                    is_sensitive: false,
                },
                KafkaConfigEntry {
                    key: "ssl.keystore.password".into(),
                    value: None,
                    source: KafkaConfigSource::DynamicTopic,
                    is_read_only: false,
                    is_default: false,
                    is_sensitive: true,
                },
            ]
        };
        Ok(KafkaConfigResource {
            resource_type,
            resource_name: resource_name.into(),
            entries,
        })
    }

    async fn update_config(
        &self,
        config: &KafkaClusterConfig,
        request: &KafkaConfigUpdateRequest,
    ) -> Result<()> {
        self.writes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push((config.bootstrap_servers.clone(), request.clone()));
        if self.mode.load(Ordering::Acquire) == 3 {
            return Err(DomainError::InvalidConfig("模拟写入结果未知".into()));
        }
        Ok(())
    }
}

#[gpui_kit::test]
fn kafka_config_snapshot_rejects_stale_confirmation_and_unsaved_connection(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("Config safety", vec!["127.0.0.1:19092".into()]);
    cluster.read_only = KafkaReadOnlyState::ReadWrite;
    let mode = Arc::new(AtomicU8::new(0));
    let writes = Arc::new(Mutex::new(Vec::new()));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_admin_driver(Arc::new(ConfigSnapshotDriver {
            mode: mode.clone(),
            writes: writes.clone(),
        })),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaConfigTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some());
    let Some(view) = entity else {
        return;
    };
    cx.run_until_parked();
    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.simulate_resize(size(px(1440.0), px(900.0)));
        cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        mode.store(0, Ordering::Release);
        writes.lock().unwrap_or_else(|p| p.into_inner()).clear();
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.clusters = vec![cluster.clone()];
                view.selected_cluster_id = Some(cluster.id.clone());
                view.loading_clusters = false;
                view.loading_runtime = false;
                view.selected_topic = Some("events".into());
                view.set_form_from_config(&cluster, window, cx);
                view.open_topic_config(window, cx);
                cx.notify();
            })
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-config-unread").is_some());
        assert!(cx.debug_bounds("kafka-section-TopicConfig").is_none());
        assert!(cx.debug_bounds("kafka-config-resource-broker").is_none());
        assert!(cx.debug_bounds("kafka-config-resource-topic").is_none());

        cx.update(|window, app| view.update(app, |view, cx| view.load_configs(window, cx)));
        cx.run_until_parked();
        assert!(view.read_with(
            cx,
            |view, app| view.config_write_allowed("retention.ms", app)
                && !view.config_write_allowed("ssl.keystore.password", app)
                && view.config_scope_matches(app)
        ));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.begin_config_update(
                    KafkaConfigUpdateOperation::Set,
                    "retention.ms".into(),
                    window,
                    cx,
                );
                crate::set_value(&view.config_value, "120000", window, cx);
                cx.notify();
            })
        });
        // A presentation-only round trip must preserve the current Topic
        // snapshot and its edit draft, without issuing another Admin read.
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                let request_id = view.config_request_id;
                view.navigate_to_section(KafkaSection::Topics, window, cx);
                view.open_topic_config(window, cx);
                assert_eq!(view.section, KafkaSection::TopicConfig);
                assert_eq!(view.config_request_id, request_id);
                assert!(view.config_scope_matches(cx));
                assert_eq!(view.config_entries.len(), 2);
                assert_eq!(crate::value(&view.config_value, cx), "120000");
                assert_eq!(view.editing_config_key.as_deref(), Some("retention.ms"));
            })
        });
        mode.store(1, Ordering::Release);
        cx.update(|window, app| view.update(app, |view, cx| view.load_configs(window, cx)));
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, app| {
            view.config_entries.len() == 2
                && view.config_error.is_some()
                && !view.config_write_allowed("retention.ms", app)
                && crate::value(&view.config_value, app) == "120000"
                && view.selected_config_key.as_deref() == Some("retention.ms")
        }));
        assert!(cx.debug_bounds("kafka-config-stale").is_some());
        assert!(
            cx.debug_bounds("kafka-config-error")
                .is_some_and(|b| b.size.height <= px(92.0))
        );

        mode.store(0, Ordering::Release);
        cx.update(|window, app| view.update(app, |view, cx| view.load_configs(window, cx)));
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, app| {
            view.config_write_allowed("retention.ms", app)
        }));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.begin_config_update(
                    KafkaConfigUpdateOperation::Delete,
                    "retention.ms".into(),
                    window,
                    cx,
                );
            })
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_some());
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                assert!(view.select_topic("other".into(), window, cx));
                view.open_topic_config(window, cx);
            })
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-config-entry-retention.ms").is_none());
        click_confirm_button_and_wait_for_exit(cx, "operlith-confirm-ok");
        assert!(writes.lock().unwrap_or_else(|p| p.into_inner()).is_empty());

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                assert!(view.select_topic("events".into(), window, cx));
                view.open_topic_config(window, cx);
                view.load_configs(window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                // A change to the unsaved profile must not redirect an Admin request.
                crate::set_value(&view.bootstrap_servers, "127.0.0.1:29092", window, cx);
                view.begin_config_update(
                    KafkaConfigUpdateOperation::Delete,
                    "retention.ms".into(),
                    window,
                    cx,
                );
            })
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_some());
        mode.store(3, Ordering::Release);
        click_confirm_button_and_wait_for_exit(cx, "operlith-confirm-ok");
        cx.run_until_parked();
        {
            let writes = writes.lock().unwrap_or_else(|p| p.into_inner());
            assert_eq!(writes.len(), 1);
            assert_eq!(writes[0].0, cluster.bootstrap_servers);
            assert_eq!(writes[0].1.resource_name, "events");
            assert_eq!(writes[0].1.operation, KafkaConfigUpdateOperation::Delete);
        }
        assert!(view.read_with(cx, |view, app| view.config_error.is_some()
            && !view.config_write_allowed("retention.ms", app)));
        mode.store(2, Ordering::Release);
        cx.update(|window, app| view.update(app, |view, cx| view.load_configs(window, cx)));
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-config-empty").is_some());
        assert!(
            view.read_with(cx, |view, app| view.config_scope_matches(app)
                && view.config_snapshot_current
                && view.config_entries.is_empty()
                && view.selected_config_key.is_none())
        );
        mode.store(0, Ordering::Release);
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.read_only = KafkaReadOnlyState::ReadOnly;
                view.load_configs(window, cx);
            })
        });
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, app| {
            !view.config_write_allowed("retention.ms", app)
        }));
        assert!(cx.debug_bounds("kafka-config-editor").is_none());
    }
}
