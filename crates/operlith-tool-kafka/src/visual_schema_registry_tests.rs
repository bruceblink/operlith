use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};

use async_trait::async_trait;
use operlith_domain::entities::KafkaSchemaRegistryVersion;
use operlith_domain::error::Result;
use operlith_domain::traits::KafkaSchemaRegistryDriver;

use super::*;
use crate::KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH;
use operlith_domain::entities::KafkaSchemaRegistrySubject;

struct KafkaSchemaRegistryTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

struct SchemaVersionDriver {
    calls: Arc<Mutex<Vec<String>>>,
    subject_state: Arc<AtomicU8>,
}

#[async_trait]
impl KafkaSchemaRegistryDriver for SchemaVersionDriver {
    async fn list_subjects(
        &self,
        _config: &KafkaClusterConfig,
    ) -> Result<Vec<KafkaSchemaRegistrySubject>> {
        match self.subject_state.load(Ordering::Acquire) {
            1 => Err(DomainError::InvalidConfig(
                "模拟 Schema Registry Subject 读取失败。".repeat(120),
            )),
            2 => Ok(Vec::new()),
            _ => Ok(vec![KafkaSchemaRegistrySubject {
                name: "orders-value".into(),
            }]),
        }
    }

    async fn list_versions(&self, _config: &KafkaClusterConfig, subject: &str) -> Result<Vec<i32>> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(format!("versions:{subject}"));
        Ok(vec![1, 3])
    }

    async fn get_version(
        &self,
        _config: &KafkaClusterConfig,
        subject: &str,
        version: i32,
    ) -> Result<KafkaSchemaRegistryVersion> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(format!("version:{subject}:{version}"));
        Ok(KafkaSchemaRegistryVersion {
            subject: subject.into(),
            version,
            id: i64::from(version) + 10,
            schema_type: Some("JSON".into()),
            schema: format!(r#"{{"type":"object","version":{version}}}"#),
        })
    }
}

impl Render for KafkaSchemaRegistryTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn schema_registry_subject_list_keeps_content_clear_of_vertical_scrollbar(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster =
        KafkaClusterConfig::new("Schema Registry 布局 Kafka", vec!["127.0.0.1:19092".into()]);
    cluster.schema_registry.endpoint = Some("http://127.0.0.1:8081".into());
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
        let host = cx.new(|_| KafkaSchemaRegistryTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    visual_cx.run_until_parked();
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.schema_subjects = (0..80)
            .map(|index| KafkaSchemaRegistrySubject {
                name: format!("orders-value-{index:02}"),
            })
            .collect();
        view.schema_subjects_loaded = true;
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.section = KafkaSection::SchemaRegistry;
        cx.notify();
    });
    visual_cx.simulate_resize(size(px(1200.0), px(780.0)));
    visual_cx.run_until_parked();

    let Some(table) = visual_cx.debug_bounds("kafka-schema-subject-table") else {
        return;
    };
    let Some(content) = visual_cx.debug_bounds("kafka-schema-subject-list-content") else {
        return;
    };
    let Some(scrollbar) = visual_cx.debug_bounds("kafka-schema-subject-v-scrollbar") else {
        return;
    };
    assert!(
        content.origin.x >= table.origin.x
            && content.right() <= scrollbar.origin.x
            && scrollbar.right() <= table.right()
            && scrollbar.size.width == px(KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH),
        "Schema Registry 列表内容不能被垂直滚动条覆盖: table={table:?}, content={content:?}, scrollbar={scrollbar:?}"
    );
    assert!(
        visual_cx
            .debug_bounds("kafka-schema-subject-row-0")
            .is_some(),
        "Schema Registry Subject 列表应渲染首行"
    );
}

#[gpui_kit::test]
fn schema_registry_subject_selection_loads_versions_and_details_responsively(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let mut cluster =
        KafkaClusterConfig::new("Schema Registry 版本 Kafka", vec!["127.0.0.1:19092".into()]);
    cluster.schema_registry.endpoint = Some("http://127.0.0.1:18081".into());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_schema_registry_driver(Arc::new(SchemaVersionDriver {
            calls: calls.clone(),
            subject_state: Arc::new(AtomicU8::new(0)),
        })),
    );
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaSchemaRegistryTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.schema_subjects = vec![KafkaSchemaRegistrySubject {
            name: "orders-value".into(),
        }];
        view.schema_subjects_loaded = true;
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.section = KafkaSection::SchemaRegistry;
        cx.notify();
    });
    visual_cx.simulate_resize(size(px(1200.0), px(800.0)));
    visual_cx.run_until_parked();

    click(visual_cx, "kafka-schema-subject-row-0");
    visual_cx.run_until_parked();
    let selected = kafka_entity.read_with(visual_cx, |view, _| {
        (
            view.schema_selected_subject.clone(),
            view.schema_versions.clone(),
            view.schema_selected_version,
            view.schema_version_detail
                .as_ref()
                .map(|detail| detail.version),
        )
    });
    assert_eq!(selected.0.as_deref(), Some("orders-value"));
    assert_eq!(selected.1, vec![1, 3]);
    assert_eq!(selected.2, Some(3));
    assert_eq!(selected.3, Some(3));
    assert_eq!(
        calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_slice(),
        &["versions:orders-value", "version:orders-value:3"]
    );

    click(visual_cx, "kafka-schema-version-1");
    visual_cx.run_until_parked();
    assert_eq!(
        kafka_entity.read_with(visual_cx, |view, _| {
            view.schema_version_detail
                .as_ref()
                .map(|detail| detail.version)
        }),
        Some(1)
    );

    for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        for selector in [
            "kafka-schema-registry-content",
            "kafka-schema-registry-list-panel",
            "kafka-schema-registry-detail",
            "kafka-schema-version-workspace",
            "kafka-schema-version-content",
            "kafka-schema-version-schema-scroll",
            "kafka-schema-version-v-scrollbar",
        ] {
            super::assert_within_width(visual_cx, selector, width);
        }
        let panel = visual_cx.debug_bounds("kafka-schema-registry-detail");
        let workspace = visual_cx.debug_bounds("kafka-schema-version-workspace");
        assert!(panel.zip(workspace).is_some_and(|(panel, workspace)| {
            workspace.origin.x >= panel.origin.x && workspace.right() <= panel.right()
        }));
        let content = visual_cx.debug_bounds("kafka-schema-version-schema-scroll");
        let gutter = visual_cx.debug_bounds("kafka-schema-version-v-scrollbar");
        assert!(content.zip(gutter).is_some_and(|(content, gutter)| {
            content.right() <= gutter.origin.x
                && gutter.size.width == px(KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH)
        }));
    }
}

#[gpui_kit::test]
fn schema_registry_refresh_retains_snapshot_and_clears_removed_subject(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("Schema refresh", vec!["127.0.0.1:19092".into()]);
    cluster.schema_registry.endpoint = Some("http://127.0.0.1:18081".into());
    let subject_state = Arc::new(AtomicU8::new(0));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_schema_registry_driver(Arc::new(SchemaVersionDriver {
            calls: Arc::new(Mutex::new(Vec::new())),
            subject_state: subject_state.clone(),
        })),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaSchemaRegistryTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "Schema Registry fixture");
    let Some(view) = entity else {
        return;
    };
    cx.simulate_resize(size(px(1440.0), px(900.0)));
    cx.run_until_parked();

    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        subject_state.store(0, Ordering::Release);
        cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.clusters = vec![cluster.clone()];
                view.selected_cluster_id = Some(cluster.id.clone());
                view.section = KafkaSection::SchemaRegistry;
                view.loading_clusters = false;
                view.loading_runtime = false;
                view.clear_schema_registry_snapshot();
                view.notice = None;
                view.schema_subject_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-schema-registry-unread").is_some());
        click(cx, "kafka-schema-registry-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.schema_subjects_loaded && view.schema_subjects.len() == 1
        }));
        click(cx, "kafka-schema-subject-row-0");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.schema_selected_subject.as_deref() == Some("orders-value")
                && view.schema_version_detail.is_some()
        }));

        subject_state.store(1, Ordering::Release);
        click(cx, "kafka-schema-registry-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            !view.schema_subjects_loaded
                && view.schema_subject_error.is_some()
                && view.schema_subjects.len() == 1
                && view.schema_selected_subject.as_deref() == Some("orders-value")
                && view.schema_version_detail.is_some()
        }));
        assert!(cx.debug_bounds("kafka-schema-registry-stale").is_some());
        let error = cx.debug_bounds("kafka-schema-registry-error");
        assert!(error.is_some_and(|bounds| bounds.size.height <= px(92.0)));
        assert!(cx.debug_bounds("kafka-schema-subject-row-0").is_some());

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.schema_subject_search
                    .update(cx, |input, cx| input.set_value("no-match", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-schema-registry-no-match").is_some());
        assert!(
            cx.debug_bounds("kafka-schema-registry-selection-filtered")
                .is_some()
        );
        assert!(view.read_with(cx, |view, _| view.schema_version_detail.is_some()));
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.schema_subject_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                cx.notify();
            });
        });
        subject_state.store(0, Ordering::Release);
        click(cx, "kafka-schema-registry-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.schema_subjects_loaded
                && view.schema_subject_error.is_none()
                && view.schema_version_detail.is_some()
        }));
        assert!(cx.debug_bounds("kafka-schema-registry-stale").is_none());
        assert!(cx.debug_bounds("kafka-schema-registry-error").is_none());

        subject_state.store(2, Ordering::Release);
        click(cx, "kafka-schema-registry-refresh");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            view.schema_subjects_loaded
                && view.schema_subjects.is_empty()
                && view.schema_selected_subject.is_none()
                && view.schema_version_detail.is_none()
        }));
        assert!(cx.debug_bounds("kafka-schema-registry-empty").is_some());
    }
}
