use super::*;

struct KafkaRuntimeTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaRuntimeTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_runtime_failure_can_recover_with_manual_retry(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Recovery Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaRuntimeTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };
    visual_cx.simulate_resize(size(px(1_000.0), px(700.0)));
    visual_cx.run_until_parked();

    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = None;
        view.topics.clear();
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.runtime_error = Some("读取消息失败：Kafka Broker 暂时不可达".into());
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-runtime-error").is_some());
    assert!(visual_cx.debug_bounds("kafka-runtime-retry").is_some());

    super::click(visual_cx, "kafka-runtime-retry");
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        !view.loading_runtime && view.runtime_error.is_none() && view.metadata.is_some()
    }));
    assert!(visual_cx.debug_bounds("kafka-runtime-error").is_none());
}

#[gpui_kit::test]
fn kafka_runtime_error_and_retry_fit_three_window_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("窄窗口恢复 Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaRuntimeTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };
    kafka_entity.update(visual_cx, |view, cx| {
        view.clusters = vec![cluster.clone()];
        view.selected_cluster_id = Some(cluster.id.clone());
        view.metadata = None;
        view.topics.clear();
        view.loading_clusters = false;
        view.loading_runtime = false;
        view.runtime_error = Some(
            "读取 Kafka 元数据失败：Broker 连接超时，地址为 192.168.100.25:19092，当前请求暂时无法完成；请检查网络、认证配置和服务状态后重试"
                .into(),
        );
        view.section = KafkaSection::Overview;
        cx.notify();
    });
    visual_cx.run_until_parked();

    for (width, height) in [(360.0, 900.0), (1024.0, 900.0), (1440.0, 900.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        let Some(error) = visual_cx.debug_bounds("kafka-runtime-error") else {
            return;
        };
        let Some(message) = visual_cx.debug_bounds("kafka-runtime-error-message") else {
            return;
        };
        let Some(retry) = visual_cx.debug_bounds("kafka-runtime-retry") else {
            return;
        };
        assert!(
            error.origin.x >= px(0.0)
                && error.right() <= px(width)
                && message.origin.x >= error.origin.x
                && message.right() <= error.right()
                && retry.origin.x >= error.origin.x
                && retry.right() <= error.right()
                && retry.origin.y >= error.origin.y
                && retry.bottom() <= error.bottom(),
            "连接失败提示或重试按钮越出容器: width={width}, error={error:?}, message={message:?}, retry={retry:?}"
        );
    }

    super::click(visual_cx, "kafka-runtime-retry");
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        !view.loading_runtime && view.runtime_error.is_none() && view.metadata.is_some()
    }));
}

#[gpui_kit::test]
fn kafka_long_runtime_error_scrolls_without_moving_retry(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase};

    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Long error Kafka", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| KafkaRuntimeTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "Kafka runtime fixture");
    let Some(view) = entity else {
        return;
    };
    cx.run_until_parked();
    let message = "模拟 Kafka 元数据同步失败，请检查网络和认证。\n".repeat(180);
    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        cx.simulate_resize(size(px(1024.0), px(768.0)));
        view.update(cx, |view, cx| {
            view.clusters = vec![cluster.clone()];
            view.selected_cluster_id = Some(cluster.id.clone());
            view.loading_clusters = false;
            view.loading_runtime = false;
            view.runtime_error = Some(message.clone());
            view.notice = None;
            view.metadata = None;
            view.section = KafkaSection::Overview;
            cx.notify();
        });
        cx.run_until_parked();
        let viewport = cx.debug_bounds("kafka-runtime-error-scroll");
        assert!(viewport.is_some(), "Missing kafka-runtime-error-scroll");
        let Some(viewport) = viewport else {
            return;
        };
        let notice = cx.debug_bounds("kafka-runtime-error-message");
        assert!(notice.is_some(), "Missing kafka-runtime-error-message");
        let Some(notice) = notice else {
            return;
        };
        let retry = cx.debug_bounds("kafka-runtime-retry");
        assert!(retry.is_some(), "Missing kafka-runtime-retry");
        let Some(retry) = retry else {
            return;
        };
        assert!(viewport.size.height > px(0.0));
        assert!(viewport.size.height <= px(112.0));
        assert!(notice.size.height > viewport.size.height);
        assert!(viewport.right() <= retry.origin.x);
        cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
        let scrolled = cx.debug_bounds("kafka-runtime-error-message");
        assert!(scrolled.is_some(), "Missing kafka-runtime-error-message");
        let Some(scrolled) = scrolled else {
            return;
        };
        assert!(scrolled.origin.y < notice.origin.y);
        assert_eq!(cx.debug_bounds("kafka-runtime-retry"), Some(retry));
        view.read_with(cx, |view, _| {
            assert_eq!(view.runtime_error.as_deref(), Some(message.as_str()));
        });
        super::click(cx, "kafka-runtime-retry");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| {
            !view.loading_runtime && view.runtime_error.is_none() && view.metadata.is_some()
        }));
        assert!(cx.debug_bounds("kafka-runtime-error").is_none());
    }
}
