use super::*;

#[test]
fn collection_cache_estimate_counts_reserved_structs_and_strings() {
    let mut collections = Vec::with_capacity(8);
    collections.push(MongoCollection {
        name: "users".to_string(),
        database: "app".to_string(),
        is_view: false,
    });

    let bytes = collection_list_retained_bytes("app", &collections, collections.capacity());

    assert!(bytes >= 8 * std::mem::size_of::<MongoCollection>() + "users".len() + 2 * 3);
}

#[test]
fn replacement_budget_subtracts_previous_entry_before_checking_limit() {
    assert_eq!(prospective_collection_bytes(100, 40, 60), 120);
    assert_eq!(prospective_collection_bytes(10, 20, 5), 5);
    assert_eq!(prospective_collection_bytes(usize::MAX, 0, 1), usize::MAX);
}

#[test]
fn configured_database_is_inserted_once_without_resorting() {
    let mut databases = vec![
        MongoDatabase {
            name: "admin".into(),
            size_on_disk: None,
            empty: false,
        },
        MongoDatabase {
            name: "users".into(),
            size_on_disk: None,
            empty: false,
        },
    ];

    insert_configured_database(&mut databases, Some("app".into()));
    insert_configured_database(&mut databases, Some("users".into()));

    assert_eq!(
        databases
            .iter()
            .map(|database| database.name.as_str())
            .collect::<Vec<_>>(),
        ["admin", "app", "users"]
    );
    assert!(databases[1].empty);
}

#[gpui_kit::test]
fn collection_tree_feedback_distinguishes_empty_and_partial_search(
    cx: &mut gpui_kit::TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let service = Arc::new(MongoService::new(
        Arc::new(operlith_infra_mongodb::MongoDriver::new()),
        Arc::new(crate::views::query_tab::tests::NoopStorage),
    ));
    let (panel, cx) =
        cx.add_window_view(|window, cx| CollectionTreePanel::new(service, window, cx));
    for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(gpui_kit::size(px(320.0), px(640.0)));
        for selector in [
            "mongo-tree-disconnected",
            "mongo-tree-not-loaded",
            "mongo-tree-loading",
            "mongo-tree-searching",
            "mongo-tree-empty",
            "mongo-tree-hidden",
            "mongo-tree-partial-search",
            "mongo-tree-no-match",
        ] {
            panel.update(cx, |panel, cx| {
                panel.connection = (selector != "mongo-tree-disconnected")
                    .then(|| ConnectionConfig::new_mongodb("test", "127.0.0.1", 27017));
                panel.has_loaded_databases = matches!(
                    selector,
                    "mongo-tree-empty"
                        | "mongo-tree-hidden"
                        | "mongo-tree-partial-search"
                        | "mongo-tree-no-match"
                        | "mongo-tree-searching"
                );
                panel.loading = selector == "mongo-tree-loading";
                panel.search_loading = selector == "mongo-tree-searching";
                panel.databases.clear();
                panel.expanded.clear();
                panel.search_query = String::new();
                if selector == "mongo-tree-hidden" {
                    panel.databases.push(MongoDatabase {
                        name: "admin".into(),
                        size_on_disk: None,
                        empty: false,
                    });
                }
                if matches!(
                    selector,
                    "mongo-tree-partial-search" | "mongo-tree-no-match"
                ) {
                    panel.search_query = "missing".into();
                    panel.databases.push(MongoDatabase {
                        name: "app".into(),
                        size_on_disk: None,
                        empty: false,
                    });
                    if selector == "mongo-tree-no-match" {
                        panel
                            .expanded
                            .insert("app".into(), ExpandedState::default());
                    }
                }
                panel.invalidate_tree_rows();
                cx.notify();
            });
            cx.run_until_parked();
            let viewport = cx.debug_bounds("mongo-tree-feedback-scroll").unwrap();
            let notice = cx.debug_bounds(selector).unwrap();
            assert!(notice.right() <= viewport.right());
            assert!(notice.bottom() <= viewport.bottom());
            assert_eq!(
                cx.debug_bounds("mongo-tree-empty").is_some(),
                selector == "mongo-tree-empty"
            );
        }
    }
}

#[gpui_kit::test]
fn collection_tree_errors_scroll_without_hiding_retained_rows(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{Modifiers, ScrollDelta, ScrollEvent, TouchPhase, point, size};

    cx.update(gpui_kit::component::init);
    let service = Arc::new(MongoService::new(
        Arc::new(operlith_infra_mongodb::MongoDriver::new()),
        Arc::new(crate::views::query_tab::tests::NoopStorage),
    ));
    let (panel, cx) = cx.add_window_view(|window, cx| {
        let mut panel = CollectionTreePanel::new(service, window, cx);
        panel.connection = Some(ConnectionConfig::new_mongodb("test", "127.0.0.1", 27017));
        panel.has_loaded_databases = true;
        panel.databases.push(MongoDatabase {
            name: "app".into(),
            size_on_disk: None,
            empty: false,
        });
        panel.open_databases.insert("app".into());
        panel.expanded.insert(
            "app".into(),
            ExpandedState {
                collections: vec![MongoCollection {
                    name: "users".into(),
                    database: "app".into(),
                    is_view: false,
                }],
                ..Default::default()
            },
        );
        panel.selected = Some(("app".into(), "users".into()));
        panel
    });
    let error = "模拟集合加载失败，请检查连接与权限。\n".repeat(120);
    for mode in [operlith_ui::Mode::Light, operlith_ui::Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        cx.simulate_resize(size(px(320.0), px(640.0)));
        panel.update(cx, |panel, cx| {
            panel.error = Some("模拟数据库列表刷新失败".into());
            if let Some(state) = panel.expanded.get_mut("app") {
                state.error = Some(error.clone());
            }
            panel.invalidate_tree_rows();
            cx.notify();
        });
        cx.run_until_parked();
        let viewport = cx.debug_bounds("mongo-tree-feedback-scroll").unwrap();
        let notice = cx.debug_bounds("mongo-tree-error").unwrap();
        let refresh = cx.debug_bounds("mongo-tree-refresh").unwrap();
        let row = cx.debug_bounds("mongo-coll-row-0-0").unwrap();
        let status = cx.debug_bounds("mongo-db-state-0").unwrap();
        assert!(notice.size.height > viewport.size.height);
        assert!(refresh.bottom() <= viewport.origin.y);
        assert!(viewport.bottom() <= status.origin.y);
        assert!(status.bottom() <= row.origin.y);
        cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-240.0))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
        let scrolled = cx.debug_bounds("mongo-tree-error").unwrap();
        assert!(scrolled.origin.y < notice.origin.y);
        assert_eq!(cx.debug_bounds("mongo-tree-refresh"), Some(refresh));
        assert_eq!(cx.debug_bounds("mongo-coll-row-0-0"), Some(row));
        panel.read_with(cx, |panel, _| {
            assert_eq!(
                panel
                    .expanded
                    .get("app")
                    .and_then(|state| state.error.as_deref()),
                Some(error.as_str())
            );
            assert_eq!(panel.databases.len(), 1);
            assert!(
                panel
                    .selected
                    .as_ref()
                    .is_some_and(|(db, collection)| { db == "app" && collection == "users" })
            );
        });
        panel.update(cx, |panel, cx| {
            panel.error = None;
            if let Some(state) = panel.expanded.get_mut("app") {
                state.error = None;
            }
            panel.invalidate_tree_rows();
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("mongo-tree-error").is_none());
        assert!(cx.debug_bounds("mongo-coll-row-0-0").is_some());
    }
}
