//! Verify the new message workspace navigation, retained data and bounded feedback.
#![allow(clippy::expect_used)]

use super::*;
use crate::KafkaMessageMode;
use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase};
use operlith_domain::entities::KafkaMessageSearchMode;
use std::sync::atomic::{AtomicBool, Ordering};

struct WorkspaceHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for WorkspaceHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div().size_full().child(self.view.clone())
    }
}

#[gpui_kit::test]
fn message_modes_preserve_drafts_and_running_tasks(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let cluster = KafkaClusterConfig::new("Kafka workspace", vec!["127.0.0.1:19092".into()]);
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
        let host = cx.new(|_| WorkspaceHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let view = entity.expect("Kafka workspace");
    cx.run_until_parked();
    cx.update(|window, app| {
        view.update(app, |view, cx| {
            view.clusters = vec![cluster.clone()];
            view.selected_cluster_id = Some(cluster.id.clone());
            view.section = KafkaSection::Messages;
            view.loading_clusters = false;
            view.loading_runtime = false;
            view.message_mode = KafkaMessageMode::Browse;
            view.selected_topic = Some("events".into());
            view.message_page = None;
            view.notice = None;
            view.topic_input
                .update(cx, |input, cx| input.set_value("events", window, cx));
            view.partition_input
                .update(cx, |input, cx| input.set_value("0", window, cx));
            view.produce_value_input
                .update(cx, |input, cx| input.set_value("draft", window, cx));
            cx.notify();
        });
    });
    for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(1440.0), px(900.0)));
        view.update(cx, |view, cx| {
            view.message_mode = KafkaMessageMode::Browse;
            view.message_search_options_expanded = false;
            view.search_fields = [true, true, true];
            view.search_mode = KafkaMessageSearchMode::Literal;
            view.message_page = None;
            view.notice = None;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-history-not-read").is_some());
        assert!(cx.debug_bounds("kafka-message-producer").is_none());
        assert!(cx.debug_bounds("kafka-message-tail-controls").is_none());

        view.update(cx, |view, cx| {
            view.message_page = Some(KafkaMessagePage::empty());
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-history-empty").is_some());
        assert!(cx.debug_bounds("kafka-history-not-read").is_none());

        // Advanced search is opt-in, but its effective scope is always visible.
        assert!(cx.debug_bounds("kafka-message-search-options").is_none());
        assert!(cx.debug_bounds("kafka-message-search-note").is_some());
        let request_id = view.read_with(cx, |view, _| view.message_request_id);
        click(cx, "kafka-message-search-options-toggle");
        cx.run_until_parked();
        click(cx, "kafka-search-field-0");
        click(cx, "kafka-search-mode-regex");
        cx.run_until_parked();
        click(cx, "kafka-message-search-options-toggle");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-message-search-options").is_none());
        view.read_with(cx, |view, _| {
            assert_eq!(view.search_fields, [false, true, true]);
            assert_eq!(view.search_mode, KafkaMessageSearchMode::Regex);
            assert_eq!(view.message_request_id, request_id);
            assert!(view.message_page.is_some());
            assert!(!view.loading_messages);
        });

        click(cx, "kafka-message-mode-live");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-live-topic-field").is_some());
        assert!(cx.debug_bounds("kafka-live-partition-field").is_some());
        assert!(cx.debug_bounds("kafka-live-idle").is_some());
        assert!(cx.debug_bounds("kafka-message-query-row").is_none());

        let cancelled = Arc::new(AtomicBool::new(false));
        view.update(cx, |view, cx| {
            view.message_tail_running = true;
            view.message_tail_connected = false;
            view.message_tail_paused = false;
            view.message_tail_cancelled = Some(cancelled.clone());
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-live-reconnecting").is_some());
        view.update(cx, |view, cx| {
            view.message_tail_connected = true;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-live-waiting").is_some());

        click(cx, "kafka-message-mode-produce");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-message-producer").is_some());
        assert!(cx.debug_bounds("kafka-mode-stop-tail").is_some());
        assert!(cx.debug_bounds("kafka-message-tail").is_none());
        view.read_with(cx, |view, cx| {
            assert!(view.message_tail_running);
            assert!(view.message_page.is_some());
            assert_eq!(view.topic_input.read(cx).value(), "events");
            assert_eq!(view.produce_value_input.read(cx).value(), "draft");
        });
        assert!(!cancelled.load(Ordering::Acquire));

        // Returning to the Topic list and attempting another resource must
        // neither cancel the live task nor replace its bound Topic.
        click(cx, "kafka-back-to-topics");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topics").is_some());
        assert!(cx.debug_bounds("kafka-section-Messages").is_none());
        assert!(cx.debug_bounds("kafka-return-message-task").is_some());
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                assert!(!view.select_topic("other".into(), window, cx));
                assert_eq!(view.selected_topic.as_deref(), Some("events"));
                assert!(view.message_tail_running);
            });
        });
        assert!(!cancelled.load(Ordering::Acquire));
        click(cx, "kafka-return-message-task");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-topic-message-context").is_some());
        assert!(cx.debug_bounds("kafka-message-producer").is_some());
        assert!(cx.debug_bounds("kafka-mode-stop-tail").is_some());
        assert!(!cancelled.load(Ordering::Acquire));

        // Both read modes can be active. Cancelling one must leave the other
        // task and its generation unchanged, even from the Produce page.
        let history_cancelled = Arc::new(AtomicBool::new(false));
        let (history_request, tail_request) = view.update(cx, |view, cx| {
            view.loading_messages = true;
            view.message_read_cancelled = Some(history_cancelled.clone());
            cx.notify();
            (view.message_request_id, view.message_tail_request_id)
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-mode-cancel-read").is_some());
        click(cx, "kafka-mode-cancel-read");
        cx.run_until_parked();
        assert!(history_cancelled.load(Ordering::Acquire));
        assert!(!cancelled.load(Ordering::Acquire));
        view.read_with(cx, |view, _| {
            assert!(!view.loading_messages);
            assert_eq!(view.message_request_id, history_request.wrapping_add(1));
            assert!(view.message_tail_running);
            assert_eq!(view.message_tail_request_id, tail_request);
        });

        let next_history_cancelled = Arc::new(AtomicBool::new(false));
        let history_request = view.update(cx, |view, cx| {
            view.loading_messages = true;
            view.message_read_cancelled = Some(next_history_cancelled.clone());
            cx.notify();
            view.message_request_id
        });
        cx.run_until_parked();
        click(cx, "kafka-mode-stop-tail");
        cx.run_until_parked();
        assert!(cancelled.load(Ordering::Acquire));
        assert!(!next_history_cancelled.load(Ordering::Acquire));
        view.read_with(cx, |view, _| {
            assert!(!view.message_tail_running);
            assert_eq!(view.message_tail_request_id, tail_request.wrapping_add(1));
            assert!(view.loading_messages);
            assert_eq!(view.message_request_id, history_request);
        });
        click(cx, "kafka-mode-cancel-read");
        cx.run_until_parked();
        assert!(next_history_cancelled.load(Ordering::Acquire));

        click(cx, "kafka-message-mode-browse");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-history-empty").is_some());
        assert!(cx.debug_bounds("kafka-message-producer").is_none());
        assert!(cx.debug_bounds("kafka-message-search-options").is_none());
        view.read_with(cx, |view, _| {
            assert_eq!(view.search_fields, [false, true, true]);
            assert_eq!(view.search_mode, KafkaMessageSearchMode::Regex);
        });
    }

    let error = "模拟 Kafka 读取失败，请检查连接。\n".repeat(180);
    view.update(cx, |view, cx| {
        view.notice = Some((error.clone(), true));
        cx.notify();
    });
    cx.run_until_parked();
    let viewport = cx
        .debug_bounds("kafka-notice-scroll")
        .expect("notice viewport");
    let notice = cx.debug_bounds("kafka-notice").expect("complete notice");
    let modes = cx.debug_bounds("kafka-message-mode-bar").expect("mode bar");
    assert!(viewport.size.height > px(0.0));
    assert!(viewport.size.height <= px(112.0));
    assert!(notice.size.height > viewport.size.height);
    cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_event(ScrollEvent {
        position: viewport.center(),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    cx.run_until_parked();
    let scrolled = cx.debug_bounds("kafka-notice").expect("scrolled notice");
    assert!(scrolled.origin.y < notice.origin.y);
    assert_eq!(cx.debug_bounds("kafka-message-mode-bar"), Some(modes));
    view.read_with(cx, |view, _| {
        assert_eq!(view.notice.as_ref(), Some(&(error, true)));
    });
}
