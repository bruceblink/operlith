use super::*;

struct KafkaRetryTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaRetryTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_cluster_load_failure_has_retry_path(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Retry Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaRetryTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };
    visual_cx.simulate_resize(size(px(900.0), px(700.0)));
    visual_cx.run_until_parked();

    // 失败状态必须保留错误原因，并提供一条可恢复的本地配置重试路径。
    kafka_entity.update(visual_cx, |view, cx| {
        view.loading_clusters = false;
        view.clusters.clear();
        view.cluster_load_error = Some("模拟本地存储不可用".into());
        view.selected_cluster_id = None;
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-retry-clusters").is_some());
    super::click(visual_cx, "kafka-retry-clusters");
    visual_cx.run_until_parked();
    assert!(
        kafka_entity.read_with(visual_cx, |view, _| {
            !view.loading_clusters && view.cluster_load_error.is_none() && view.clusters.len() == 1
        }),
        "重试后应恢复本地配置列表并清除错误状态"
    );
}

#[gpui_kit::test]
fn kafka_welcome_action_stays_reachable_in_a_short_compact_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("Compact Kafka", vec!["127.0.0.1:19092".into()]);
    cluster.schema_registry.endpoint = Some("http://127.0.0.1:18081".into());
    cluster.connect.endpoint = Some("http://127.0.0.1:18083".into());
    cluster.security_protocol = operlith_domain::entities::KafkaSecurityProtocol::SaslSsl;
    cluster.sasl_mechanism = Some(operlith_domain::entities::KafkaSaslMechanism::ScramSha256);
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
        let host = cx.new(|_| KafkaRetryTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };

    visual_cx.simulate_resize(size(px(360.0), px(240.0)));
    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters.clear();
        view.cluster_load_error = None;
        view.loading_clusters = false;
        view.selected_cluster_id = None;
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    visual_cx.run_until_parked();

    let main = visual_cx.debug_bounds("kafka-main");
    let add = visual_cx.debug_bounds("kafka-welcome-add");
    assert!(main.is_some(), "Kafka 主区应渲染");
    assert!(add.is_some(), "紧凑欢迎页应保留新建入口");
    let Some(main) = main else {
        return;
    };
    let Some(add) = add else {
        return;
    };
    assert!(add.origin.x >= main.origin.x);
    assert!(add.right() <= main.right());
    assert!(add.origin.y >= main.origin.y);
    assert!(add.bottom() <= main.bottom());

    super::click(visual_cx, "kafka-welcome-add");
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-config").is_some());
    assert!(
        visual_cx.debug_bounds("kafka-connect-username").is_none()
            && visual_cx
                .debug_bounds("kafka-schema-registry-username")
                .is_none(),
        "未填写可选资源地址时不应显示认证字段"
    );

    let main = visual_cx.debug_bounds("kafka-main");
    let workspace = visual_cx.debug_bounds("kafka-workspace-tabs");
    let config_tab = visual_cx.debug_bounds("kafka-section-Config");
    let save = visual_cx.debug_bounds("kafka-save-profile");
    assert!(workspace.is_some(), "配置页应渲染工作区标签栏");
    assert!(config_tab.is_some(), "紧凑标签栏应保留配置标签");
    assert!(save.is_some(), "配置页应保留保存入口");
    let Some(main) = main else {
        return;
    };
    let Some(workspace) = workspace else {
        return;
    };
    let Some(config_tab) = config_tab else {
        return;
    };
    let Some(save) = save else {
        return;
    };
    assert!(config_tab.origin.x >= workspace.origin.x);
    assert!(config_tab.right() <= workspace.right());
    assert!(config_tab.origin.y >= workspace.origin.y);
    assert!(config_tab.bottom() <= workspace.bottom());
    assert!(save.origin.x >= main.origin.x);
    assert!(save.right() <= main.right());
    assert!(save.origin.y >= main.origin.y);
    assert!(save.bottom() <= main.bottom());

    // Start from a saved connection. Auxiliary pages are not permanent
    // resource tabs; the connection form must remain reachable explicitly.
    visual_cx.simulate_resize(size(px(360.0), px(640.0)));
    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.clusters = vec![cluster.clone()];
            view.select_cluster(cluster.id.clone(), window, cx);
        });
    });
    visual_cx.run_until_parked();
    assert_eq!(
        kafka_entity.read_with(visual_cx, |view, _| view.section),
        KafkaSection::Topics
    );
    assert!(visual_cx.debug_bounds("kafka-section-Acls").is_none());
    assert!(visual_cx.debug_bounds("kafka-section-Messages").is_none());
    assert!(visual_cx.debug_bounds("kafka-section-KsqlDb").is_none());
    assert!(visual_cx.debug_bounds("kafka-section-Overview").is_none());
    assert!(visual_cx.debug_bounds("kafka-section-Config").is_none());
    assert!(visual_cx.debug_bounds("kafka-open-cluster-info").is_some());
    assert!(
        visual_cx
            .debug_bounds("kafka-open-connection-settings")
            .is_some()
    );
    for (section, selector) in [
        (KafkaSection::Topics, "kafka-section-Topics"),
        (KafkaSection::ConsumerGroups, "kafka-section-ConsumerGroups"),
        (KafkaSection::SchemaRegistry, "kafka-section-SchemaRegistry"),
        (KafkaSection::Connect, "kafka-section-Connect"),
    ] {
        visual_cx.update(|window, app| {
            kafka_entity.update(app, |view, cx| {
                view.navigate_to_section(section, window, cx);
            });
        });
        visual_cx.run_until_parked();
        let tab = visual_cx.debug_bounds(selector);
        let tab_scroll = visual_cx.debug_bounds("kafka-workspace-tabs-scroll");
        assert!(tab.is_some(), "primary tab: {section:?}");
        let (Some(tab), Some(tab_scroll)) = (tab, tab_scroll) else {
            return;
        };
        assert!(
            tab.origin.x >= tab_scroll.origin.x
                && tab.right() <= tab_scroll.right()
                && tab.origin.y >= tab_scroll.origin.y
                && tab.bottom() <= tab_scroll.bottom(),
            "selected tab should be visible: {section:?}, tab={tab:?}, scroll={tab_scroll:?}"
        );
    }
    super::click(visual_cx, "kafka-open-connection-settings");
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-config").is_some());
    assert!(
        visual_cx.debug_bounds("kafka-connect-username").is_some()
            && visual_cx
                .debug_bounds("kafka-schema-registry-username")
                .is_some(),
        "已配置可选资源地址时应显示认证字段"
    );
    assert!(visual_cx.debug_bounds("kafka-ksqldb-config").is_none());
    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        visual_cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        for (width, height) in [(360.0, 640.0), (1024.0, 720.0), (1440.0, 900.0)] {
            visual_cx.simulate_resize(size(px(width), px(height)));
            visual_cx.run_until_parked();
            for selector in [
                "kafka-connect-config",
                "kafka-sasl-config",
                "kafka-tls-config",
                "kafka-broker-metrics-auth",
                "kafka-schema-registry-config",
            ] {
                assert_within_width(visual_cx, selector, width);
            }
        }
    }
    kafka_entity.update(visual_cx, |view, cx| {
        view.security_protocol = operlith_domain::entities::KafkaSecurityProtocol::Plaintext;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-sasl-config").is_none());
    assert!(visual_cx.debug_bounds("kafka-tls-config").is_none());
    kafka_entity.update(visual_cx, |view, cx| {
        view.security_protocol = operlith_domain::entities::KafkaSecurityProtocol::SaslSsl;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-sasl-config").is_some());
    assert!(visual_cx.debug_bounds("kafka-tls-config").is_some());

    visual_cx.simulate_resize(size(px(1024.0), px(720.0)));
    visual_cx.run_until_parked();
    let Some(main) = visual_cx.debug_bounds("kafka-main") else {
        return;
    };
    let Some(actions) = visual_cx.debug_bounds("kafka-config-actions") else {
        return;
    };
    let Some(save) = visual_cx.debug_bounds("kafka-save-profile") else {
        return;
    };
    assert!(actions.origin.x >= main.origin.x);
    assert!(actions.right() <= main.right());
    assert!(save.origin.x >= main.origin.x);
    assert!(save.right() <= main.right());
    assert!(save.origin.y >= main.origin.y);
    assert!(save.bottom() <= main.bottom());
}

#[gpui_kit::test]
fn kafka_cluster_refresh_error_preserves_local_rows_and_retry(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase};

    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Retained Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaRetryTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "Kafka sidebar fixture");
    let Some(view) = entity else {
        return;
    };
    cx.simulate_resize(size(px(1440.0), px(900.0)));
    cx.run_until_parked();
    let error = "模拟本地配置读取失败。\n".repeat(120);
    view.update(cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.loading_clusters = false;
        view.cluster_load_error = Some(error.clone());
        view.notice = None;
        cx.notify();
    });
    cx.run_until_parked();
    let viewport = cx.debug_bounds("kafka-cluster-error-scroll");
    assert!(viewport.is_some(), "Missing kafka-cluster-error-scroll");
    let Some(viewport) = viewport else {
        return;
    };
    let notice = cx.debug_bounds("kafka-cluster-error-notice");
    assert!(notice.is_some(), "Missing kafka-cluster-error-notice");
    let Some(notice) = notice else {
        return;
    };
    let row = cx.debug_bounds("kafka-cluster-row");
    assert!(row.is_some(), "Missing kafka-cluster-row");
    let Some(row) = row else {
        return;
    };
    let retry = cx.debug_bounds("kafka-retry-clusters");
    assert!(retry.is_some(), "Missing kafka-retry-clusters");
    let Some(retry) = retry else {
        return;
    };
    assert!(notice.size.height > viewport.size.height);
    assert!(viewport.bottom() <= row.origin.y);
    assert!(retry.bottom() <= viewport.origin.y);
    cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_event(ScrollEvent {
        position: viewport.center(),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    cx.run_until_parked();
    let scrolled = cx.debug_bounds("kafka-cluster-error-notice");
    assert!(scrolled.is_some(), "Missing kafka-cluster-error-notice");
    let Some(scrolled) = scrolled else {
        return;
    };
    assert!(scrolled.origin.y < notice.origin.y);
    assert_eq!(cx.debug_bounds("kafka-cluster-row"), Some(row));
    assert_eq!(cx.debug_bounds("kafka-retry-clusters"), Some(retry));
    assert!(view.read_with(cx, |view, _| {
        view.cluster_load_error.as_deref() == Some(error.as_str()) && view.clusters.len() == 1
    }));
    super::click(cx, "kafka-retry-clusters");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| {
        !view.loading_clusters && view.cluster_load_error.is_none() && view.clusters.len() == 1
    }));
}
