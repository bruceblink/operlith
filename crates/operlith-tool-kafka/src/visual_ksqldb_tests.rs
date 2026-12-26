use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use async_trait::async_trait;
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px, size};
use operlith_domain::entities::{KafkaClusterConfig, KafkaKsqlDbQuery, KafkaKsqlDbQueryResult};
use operlith_domain::error::Result;
use operlith_domain::traits::KafkaKsqlDbDriver;

use super::*;

struct KafkaKsqlDbTestHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for KafkaKsqlDbTestHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

struct VisualKsqlDbDriver {
    calls: Arc<Mutex<Vec<String>>>,
}

#[async_trait]
impl KafkaKsqlDbDriver for VisualKsqlDbDriver {
    async fn execute_query(
        &self,
        _config: &KafkaClusterConfig,
        query: &KafkaKsqlDbQuery,
    ) -> Result<KafkaKsqlDbQueryResult> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(query.sql.clone());
        Ok(KafkaKsqlDbQueryResult {
            columns: vec!["EVENT".into(), "SEQUENCE".into(), "SOURCE".into()],
            rows: vec![vec!["created".into(), "1".into(), "visual".into()]],
            truncated: false,
            query_id: Some("visual-query-1".into()),
            final_message: Some("done".into()),
        })
    }
}

/// Exercises the read-only query lifecycle, bounded result scrolling, and the
/// compact layout without contacting a live ksqlDB service.
#[gpui_kit::test]
fn kafka_ksqldb_query_is_read_only_bounded_and_responsive(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("ksqlDB UI Kafka", vec!["127.0.0.1:19092".into()]);
    cluster.ksqldb.endpoint = Some("http://127.0.0.1:18088".into());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_ksqldb_driver(Arc::new(VisualKsqlDbDriver {
            calls: calls.clone(),
        })),
    );
    let mut kafka_entity = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let kafka = cx.new(|cx| KafkaView::new(service, window, cx));
        kafka_entity = Some(kafka.clone());
        let host = cx.new(|_| KafkaKsqlDbTestHost { view: kafka });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(kafka_entity) = kafka_entity else {
        return;
    };
    visual_cx.run_until_parked();

    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.clusters = vec![cluster.clone()];
            view.selected_cluster_id = Some(cluster.id.clone());
            view.loading_clusters = false;
            view.loading_runtime = false;
            view.section = KafkaSection::KsqlDb;
            view.set_form_from_config(&cluster, window, cx);
            view.ksqldb.query.update(cx, |input, cx| {
                input.set_value(
                    "SELECT * FROM OPERLITH_INTEGRATION_STREAM EMIT CHANGES LIMIT 20;",
                    window,
                    cx,
                )
            });
            cx.notify();
        });
    });
    visual_cx.simulate_resize(size(px(1200.0), px(900.0)));
    visual_cx.run_until_parked();

    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        view.read_only == KafkaReadOnlyState::ReadOnly
            && view.ksqldb.endpoint.read_with(visual_cx, |input, _| {
                input.value() == "http://127.0.0.1:18088"
            })
    }));
    for selector in [
        "kafka-ksqldb-query",
        "kafka-ksqldb-query-controls",
        "kafka-ksqldb-query-input",
        "kafka-ksqldb-query-run",
        "kafka-ksqldb-result-empty",
    ] {
        assert!(
            visual_cx.debug_bounds(selector).is_some(),
            "控件应参与布局: {selector}"
        );
        super::assert_within_width(visual_cx, selector, 1200.0);
    }

    super::click(visual_cx, "kafka-ksqldb-query-run");
    visual_cx.run_until_parked();
    assert_eq!(
        calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_slice(),
        &[String::from(
            "SELECT * FROM OPERLITH_INTEGRATION_STREAM EMIT CHANGES LIMIT 20;",
        )]
    );
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        view.ksqldb
            .result
            .as_ref()
            .is_some_and(|result| !result.rows.is_empty())
    }));

    visual_cx.update(|_, app| {
        kafka_entity.update(app, |view, cx| {
            view.ksqldb.result = Some(KafkaKsqlDbQueryResult {
                columns: vec!["EVENT".into(), "SEQUENCE".into(), "SOURCE".into()],
                rows: (0..80)
                    .map(|index| vec![format!("event-{index}"), index.to_string(), "visual".into()])
                    .collect(),
                truncated: false,
                query_id: Some("visual-query-2".into()),
                final_message: Some("bounded".into()),
            });
            cx.notify();
        });
    });
    visual_cx.run_until_parked();
    let max_result_offset =
        kafka_entity.read_with(visual_cx, |view, _| view.ksqldb.scroll.max_offset());
    assert!(
        max_result_offset.y > px(0.0),
        "有足够结果行时应提供 ksqlDB 结果滚动范围: {max_result_offset:?}"
    );
    kafka_entity.update(visual_cx, |view, cx| {
        view.ksqldb
            .scroll
            .set_offset(gpui_kit::point(px(0.0), -max_result_offset.y));
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        view.ksqldb.scroll.offset().y < px(0.0)
    }));

    super::click(visual_cx, "kafka-ksqldb-next-page");
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        view.ksqldb.result_page == 1 && view.ksqldb.scroll.offset().y == px(0.0)
    }));
    super::click(visual_cx, "kafka-ksqldb-prev-page");
    visual_cx.run_until_parked();
    assert_eq!(
        kafka_entity.read_with(visual_cx, |view, _| view.ksqldb.result_page),
        0
    );

    kafka_entity.update(visual_cx, |view, cx| {
        view.ksqldb.result = None;
        view.ksqldb.loading = true;
        cx.notify();
    });
    visual_cx.run_until_parked();
    let call_count_before_disabled_click = calls
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .len();
    assert!(
        visual_cx
            .debug_bounds("kafka-ksqldb-query-cancel")
            .is_some()
    );
    super::click(visual_cx, "kafka-ksqldb-query-run");
    visual_cx.run_until_parked();
    assert_eq!(
        calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len(),
        call_count_before_disabled_click,
        "执行中的 ksqlDB 查询不能重复提交"
    );
    super::click(visual_cx, "kafka-ksqldb-query-cancel");
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        !view.ksqldb.loading && view.ksqldb.was_cancelled && view.ksqldb.error.is_none()
    }));

    assert!(
        visual_cx
            .debug_bounds("kafka-ksqldb-result-cancelled")
            .is_some()
    );

    kafka_entity.update(visual_cx, |view, cx| {
        view.ksqldb.error = None;
        view.ksqldb.was_cancelled = false;
        view.ksqldb.result = Some(KafkaKsqlDbQueryResult {
            columns: vec!["EVENT".into(), "SEQUENCE".into(), "SOURCE".into()],
            rows: vec![vec!["created".into(), "1".into(), "visual".into()]],
            truncated: false,
            query_id: Some("visual-query-3".into()),
            final_message: None,
        });
        cx.notify();
    });
    visual_cx.simulate_resize(size(px(360.0), px(900.0)));
    visual_cx.run_until_parked();
    for selector in [
        "kafka-ksqldb-query",
        "kafka-ksqldb-query-controls",
        "kafka-ksqldb-query-input",
        "kafka-ksqldb-query-run",
        "kafka-ksqldb-result",
    ] {
        super::assert_within_width(visual_cx, selector, 360.0);
    }
    let horizontal_range =
        kafka_entity.read_with(visual_cx, |view, _| view.ksqldb.scroll.max_offset().x);
    assert!(horizontal_range > px(0.0), "窄窗口必须保留横向结果滚动");
    let viewport = visual_cx.debug_bounds("kafka-ksqldb-result-scroll");
    let gutter = visual_cx.debug_bounds("kafka-ksqldb-result-v-scrollbar");
    assert!(viewport.zip(gutter).is_some_and(|(viewport, gutter)| {
        viewport.right() <= gutter.origin.x && gutter.size.width == px(16.0)
    }));
    super::assert_within_width(visual_cx, "kafka-ksqldb-result-h-scrollbar", 360.0);
    kafka_entity.update(visual_cx, |view, cx| {
        view.ksqldb
            .scroll
            .set_offset(gpui_kit::point(-horizontal_range, px(0.0)));
        cx.notify();
    });
    visual_cx.run_until_parked();
    assert!(kafka_entity.read_with(visual_cx, |view, _| {
        view.ksqldb.scroll.offset().x < px(0.0)
    }));

    let input = visual_cx.debug_bounds("kafka-ksqldb-query-input");
    let run = visual_cx.debug_bounds("kafka-ksqldb-query-run");
    assert!(
        input
            .zip(run)
            .is_some_and(|(input, run)| run.origin.y >= input.bottom()),
        "窄窗口应将 ksqlDB 执行按钮放到查询输入下方: input={input:?}, run={run:?}"
    );
}

struct LifecycleKsqlDbDriver {
    calls: Arc<Mutex<Vec<Arc<AtomicBool>>>>,
    release: async_channel::Receiver<()>,
}

#[async_trait]
impl KafkaKsqlDbDriver for LifecycleKsqlDbDriver {
    async fn execute_query_with_cancel(
        &self,
        _config: &KafkaClusterConfig,
        query: &KafkaKsqlDbQuery,
        cancelled: Arc<AtomicBool>,
    ) -> Result<KafkaKsqlDbQueryResult> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(cancelled);
        if query.sql.contains("FAIL_TEST") {
            return Err(DomainError::InvalidConfig("模拟查询失败。".repeat(160)));
        }
        if query.sql.contains("WAIT_TEST") {
            // Deliberately return a late success even if the view cancelled.
            self.release
                .recv()
                .await
                .map_err(|_| DomainError::InvalidConfig("测试通道关闭".into()))?;
        }
        let empty = query.sql.contains("EMPTY_TEST");
        Ok(KafkaKsqlDbQueryResult {
            columns: Vec::new(),
            rows: if empty {
                Vec::new()
            } else {
                vec![vec!["a".into(), "b".into(), "c".into()]]
            },
            truncated: query.sql.contains("TRUNCATED_TEST"),
            query_id: None,
            final_message: None,
        })
    }
}

#[gpui_kit::test]
fn kafka_ksqldb_distinguishes_cancelled_failed_empty_and_truncated_results(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("ksqlDB lifecycle", vec!["127.0.0.1:19092".into()]);
    cluster.ksqldb.endpoint = Some("http://127.0.0.1:18088".into());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (release, receiver) = async_channel::bounded(1);
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_ksqldb_driver(Arc::new(LifecycleKsqlDbDriver {
            calls: calls.clone(),
            release: receiver,
        })),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| KafkaKsqlDbTestHost { view });
        gpui_kit::component::Root::new(host, window, cx)
    });
    assert!(entity.is_some(), "ksqlDB fixture");
    let Some(view) = entity else {
        return;
    };
    cx.run_until_parked();
    for theme in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.simulate_resize(size(px(1440.0), px(900.0)));
        cx.update(|_, app| operlith_ui::apply_theme(theme, app));
        let mut unconfigured = cluster.clone();
        unconfigured.ksqldb.endpoint = None;
        view.update(cx, |view, cx| {
            view.clusters = vec![unconfigured.clone()];
            view.selected_cluster_id = Some(unconfigured.id.clone());
            view.section = KafkaSection::KsqlDb;
            view.loading_clusters = false;
            view.loading_runtime = false;
            view.reset_ksqldb_query();
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("kafka-ksqldb-result-unconfigured")
                .is_some()
        );
        let initial_calls = calls.lock().unwrap_or_else(|p| p.into_inner()).len();
        super::click(cx, "kafka-ksqldb-query-run");
        cx.run_until_parked();
        assert_eq!(
            calls.lock().unwrap_or_else(|p| p.into_inner()).len(),
            initial_calls
        );

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.clusters = vec![cluster.clone()];
                view.reset_ksqldb_query();
                view.ksqldb.query.update(cx, |input, cx| {
                    input.set_value("DROP STREAM TEST;", window, cx)
                });
                cx.notify();
            });
        });
        cx.run_until_parked();
        super::click(cx, "kafka-ksqldb-query-run");
        cx.run_until_parked();
        assert_eq!(
            calls.lock().unwrap_or_else(|p| p.into_inner()).len(),
            initial_calls
        );
        assert!(cx.debug_bounds("kafka-ksqldb-result-error").is_some());

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.ksqldb.query.update(cx, |input, cx| {
                    input.set_value("SELECT FAIL_TEST;", window, cx)
                });
            });
        });
        super::click(cx, "kafka-ksqldb-query-run");
        cx.run_until_parked();
        let error = cx.debug_bounds("kafka-ksqldb-result-error");
        assert!(error.is_some_and(|bounds| bounds.size.height <= px(92.0)));
        assert!(view.read_with(cx, |view, _| view.ksqldb.error.is_some()
            && !view.ksqldb.was_cancelled));

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.ksqldb.query.update(cx, |input, cx| {
                    input.set_value("SELECT WAIT_TEST;", window, cx)
                });
            });
        });
        super::click(cx, "kafka-ksqldb-query-run");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| view.ksqldb.loading));
        let signal = calls
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .last()
            .cloned();
        assert!(
            signal
                .as_ref()
                .is_some_and(|signal| !signal.load(Ordering::Acquire))
        );
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.ksqldb.query.update(cx, |input, cx| {
                    input.set_value("SELECT EMPTY_TEST;", window, cx)
                });
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-ksqldb-draft-changed").is_some());
        super::click(cx, "kafka-ksqldb-query-cancel");
        cx.run_until_parked();
        assert!(
            signal
                .as_ref()
                .is_some_and(|signal| signal.load(Ordering::Acquire))
        );
        assert!(cx.debug_bounds("kafka-ksqldb-result-cancelled").is_some());
        assert!(cx.debug_bounds("kafka-ksqldb-result-error").is_none());

        super::click(cx, "kafka-ksqldb-query-run");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-ksqldb-result-no-rows").is_some());
        assert!(cx.debug_bounds("kafka-ksqldb-draft-changed").is_none());
        assert!(release.try_send(()).is_ok());
        cx.run_until_parked();
        assert!(
            view.read_with(cx, |view, _| {
                !view.ksqldb.loading
                    && !view.ksqldb.was_cancelled
                    && view.ksqldb.error.is_none()
                    && view
                        .ksqldb
                        .result
                        .as_ref()
                        .is_some_and(|result| result.rows.is_empty())
            }),
            "迟到结果不得覆盖新请求"
        );

        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.ksqldb.query.update(cx, |input, cx| {
                    input.set_value("SELECT TRUNCATED_TEST;", window, cx)
                });
            });
        });
        super::click(cx, "kafka-ksqldb-query-run");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-ksqldb-result-truncated").is_some());
        assert!(cx.debug_bounds("kafka-ksqldb-result-no-rows").is_none());
        for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
            cx.simulate_resize(size(px(width), px(height)));
            cx.run_until_parked();
            for selector in [
                "kafka-ksqldb-editor",
                "kafka-ksqldb-result-panel",
                "kafka-ksqldb-result-scroll",
                "kafka-ksqldb-result-v-scrollbar",
                "kafka-ksqldb-result-h-scrollbar",
                "kafka-ksqldb-result-truncated",
            ] {
                super::assert_within_width(cx, selector, width);
            }
        }
    }
}
