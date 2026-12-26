use super::*;
use operlith_domain::entities::{
    KafkaAclFilter, KafkaAclOperation, KafkaAclPatternType, KafkaAclPermission,
    KafkaAclResourceType,
};
use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering},
};

pub(super) fn exercise_acl_workspace(
    visual_cx: &mut VisualTestContext,
    kafka_entity: &gpui_kit::Entity<KafkaView>,
) {
    // The retired ACL panel has no product navigation entry. Continue to
    // exercise its existing operation safety while the adapter is retained.
    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.navigate_to_section(KafkaSection::Acls, window, cx);
        });
    });
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-acls").is_some());
    assert!(visual_cx.debug_bounds("kafka-acl-filter").is_some());
    assert!(visual_cx.debug_bounds("kafka-acl-filter-header").is_some());
    assert!(visual_cx.debug_bounds("kafka-acl-admin").is_some());
    assert!(visual_cx.debug_bounds("kafka-acl-admin-header").is_some());
    assert!(
        visual_cx.debug_bounds("kafka-acl-row-0").is_some(),
        "ACL 列表应显示真实驱动返回的规则"
    );
    assert!(visual_cx.debug_bounds("kafka-acl-detail").is_some());
    assert!(visual_cx.debug_bounds("kafka-acl-delete").is_some());
    assert_within_width(visual_cx, "kafka-acl-filter", 1200.0);
    assert_within_width(visual_cx, "kafka-acl-admin", 1200.0);
    assert_within_width(visual_cx, "kafka-acl-detail", 1200.0);

    visual_cx.update(|window, app| {
        kafka_entity.update(app, |view, cx| {
            view.read_only = KafkaReadOnlyState::ReadWrite;
            view.acl_principal
                .update(cx, |input, cx| input.set_value("User:operlith", window, cx));
            view.acl_host
                .update(cx, |input, cx| input.set_value("*", window, cx));
            view.acl_resource_name.update(cx, |input, cx| {
                input.set_value("operlith.integration.messages", window, cx)
            });
            cx.notify();
        });
    });
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-acl-create").is_none());
    click(visual_cx, "kafka-acl-create-toggle");
    visual_cx.run_until_parked();
    click(visual_cx, "kafka-acl-create");
    visual_cx.run_until_parked();
    assert!(
        visual_cx.debug_bounds("operlith-confirm-ok").is_some(),
        "创建 ACL 前必须显示确认对话框"
    );
    click_confirm_button_and_wait_for_exit(visual_cx, "operlith-confirm-cancel");
    click(visual_cx, "kafka-acl-create-toggle");
    visual_cx.run_until_parked();
    assert!(visual_cx.debug_bounds("kafka-acl-create").is_none());
    assert!(kafka_entity.read_with(visual_cx, |view, app| {
        view.acl_principal.read(app).value() == "User:operlith"
    }));
    click(visual_cx, "kafka-acl-delete");
    visual_cx.run_until_parked();
    assert!(
        visual_cx.debug_bounds("operlith-confirm-ok").is_some(),
        "删除 ACL 前必须显示确认对话框"
    );
    click_confirm_button_and_wait_for_exit(visual_cx, "operlith-confirm-cancel");

    for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();
        for selector in [
            "kafka-acls",
            "kafka-acl-filter",
            "kafka-acl-filter-header",
            "kafka-acl-admin",
            "kafka-acl-admin-header",
            "kafka-acl-list-panel",
            "kafka-acl-detail",
            "kafka-acl-list-v-scrollbar",
            "kafka-acl-detail-v-scrollbar",
        ] {
            assert_within_width(visual_cx, selector, width);
        }
        let Some(list) = visual_cx.debug_bounds("kafka-acl-list-panel") else {
            return;
        };
        let Some(detail) = visual_cx.debug_bounds("kafka-acl-detail") else {
            return;
        };
        if width < 1160.0 {
            assert!(
                list.origin.y + list.size.height <= detail.origin.y,
                "紧凑窗口中 ACL 列表和详情不应重叠: list={list:?}, detail={detail:?}"
            );
        } else {
            assert!(
                list.origin.x + list.size.width <= detail.origin.x,
                "宽窗口中 ACL 列表和详情不应重叠: list={list:?}, detail={detail:?}"
            );
        }
    }
    visual_cx.simulate_resize(size(px(1200.0), px(780.0)));
    visual_cx.run_until_parked();
}

struct AclSnapshotDriver {
    state: Arc<AtomicU8>,
    rules: Arc<Mutex<Vec<KafkaAcl>>>,
    deletes: Arc<Mutex<Vec<KafkaAcl>>>,
    creates: Arc<Mutex<Vec<KafkaAcl>>>,
}

#[async_trait]
impl KafkaAdminDriver for AclSnapshotDriver {
    async fn list_acls(
        &self,
        _config: &KafkaClusterConfig,
        filter: &KafkaAclFilter,
    ) -> Result<Vec<KafkaAcl>> {
        match self.state.load(Ordering::Acquire) {
            1 => Err(DomainError::InvalidConfig(
                "模拟 ACL 读取失败。".repeat(150),
            )),
            2 => Ok(Vec::new()),
            _ => Ok(self
                .rules
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .filter(|acl| {
                    filter
                        .principal
                        .as_ref()
                        .is_none_or(|principal| &acl.principal == principal)
                })
                .cloned()
                .collect()),
        }
    }

    async fn delete_acl(&self, _config: &KafkaClusterConfig, acl: &KafkaAcl) -> Result<()> {
        self.deletes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(acl.clone());
        self.rules
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|rule| rule != acl);
        Ok(())
    }

    async fn create_acl(&self, _config: &KafkaClusterConfig, acl: &KafkaAcl) -> Result<()> {
        self.creates
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(acl.clone());
        self.rules
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(acl.clone());
        Ok(())
    }
}

struct AclWorkspaceHost {
    view: gpui_kit::Entity<KafkaView>,
}

impl Render for AclWorkspaceHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .relative()
            .size_full()
            .child(self.view.clone())
    }
}

#[gpui_kit::test]
fn kafka_acl_retains_same_filter_snapshot_and_rejects_stale_delete(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut cluster = KafkaClusterConfig::new("ACL safety", vec!["127.0.0.1:19092".into()]);
    cluster.read_only = KafkaReadOnlyState::ReadWrite;
    let first = KafkaAcl::new(
        "User:operlith",
        KafkaAclResourceType::Topic,
        "long-topic-".repeat(80),
        KafkaAclPatternType::Literal,
        KafkaAclOperation::Read,
        KafkaAclPermission::Allow,
    );
    let mut second = first.clone();
    second.host = "127.0.0.1".into();
    second.pattern_type = KafkaAclPatternType::Prefixed;
    let state = Arc::new(AtomicU8::new(0));
    let rules = Arc::new(Mutex::new(vec![first.clone(), second.clone()]));
    let deletes = Arc::new(Mutex::new(Vec::new()));
    let creates = Arc::new(Mutex::new(Vec::new()));
    let service = Arc::new(
        KafkaService::new(
            Arc::new(FakeKafkaDriver),
            Arc::new(FakeStorage {
                cluster: cluster.clone(),
            }),
        )
        .with_admin_driver(Arc::new(AclSnapshotDriver {
            state: state.clone(),
            rules: rules.clone(),
            deletes: deletes.clone(),
            creates: creates.clone(),
        })),
    );
    let mut entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| KafkaView::new(service, window, cx));
        entity = Some(view.clone());
        let host = cx.new(|_| AclWorkspaceHost { view });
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
        *rules.lock().unwrap_or_else(|p| p.into_inner()) = vec![first.clone(), second.clone()];
        deletes.lock().unwrap_or_else(|p| p.into_inner()).clear();
        creates.lock().unwrap_or_else(|p| p.into_inner()).clear();
        state.store(0, Ordering::Release);
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.clusters = vec![cluster.clone()];
                view.selected_cluster_id = Some(cluster.id.clone());
                view.loading_clusters = false;
                view.loading_runtime = false;
                view.section = KafkaSection::Acls;
                view.set_form_from_config(&cluster, window, cx);
                view.notice = None;
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-acl-unread").is_some());
        click(cx, "kafka-acl-read");
        cx.run_until_parked();
        assert!(
            view.read_with(cx, |view, app| view.acl_snapshot_current(app)
                && view.acls.len() == 2)
        );

        // Two complete ACLs may differ only by Host or Pattern. They must
        // occupy distinct rows and preserve the selected rule identity.
        assert!(cx.debug_bounds("kafka-acl-row-0").is_some());
        assert!(cx.debug_bounds("kafka-acl-row-1").is_some());
        click(cx, "kafka-acl-row-1");
        cx.run_until_parked();
        assert!(
            view.read_with(cx, |view, app| view.selected_acl.as_ref() == Some(&second)
                && view.acl_delete_allowed(app))
        );

        state.store(1, Ordering::Release);
        click(cx, "kafka-acl-read");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, app| {
            view.acls == vec![first.clone(), second.clone()]
                && view.selected_acl.as_ref() == Some(&second)
                && view.acl_error.is_some()
                && !view.acl_snapshot_current(app)
                && !view.acl_delete_allowed(app)
        }));
        assert!(cx.debug_bounds("kafka-acl-stale").is_some());
        assert!(
            cx.debug_bounds("kafka-acl-error")
                .is_some_and(|bounds| bounds.size.height <= px(92.0))
        );
        click(cx, "kafka-acl-delete");
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_none());
        assert!(deletes.lock().unwrap_or_else(|p| p.into_inner()).is_empty());

        state.store(0, Ordering::Release);
        click(cx, "kafka-acl-read");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, app| view.acl_delete_allowed(app)));
        assert!(cx.debug_bounds("kafka-acl-stale").is_none());

        // Change a filter while a destructive confirmation is open. The old
        // request generation must be rejected even after the user confirms.
        click(cx, "kafka-acl-delete");
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_some());
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.acl_principal_filter
                    .update(cx, |input, cx| input.set_value("User:other", window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(
            view.read_with(cx, |view, app| !view.acl_filter_matches_snapshot(app)
                && !view.acl_delete_allowed(app))
        );
        assert!(cx.debug_bounds("kafka-acl-row-0").is_none());
        assert!(cx.debug_bounds("kafka-acl-detail").is_none());
        click_confirm_button_and_wait_for_exit(cx, "operlith-confirm-ok");
        assert!(deletes.lock().unwrap_or_else(|p| p.into_inner()).is_empty());
        click(cx, "kafka-acl-read");
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-acl-empty").is_some());
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.acl_principal_filter
                    .update(cx, |input, cx| input.set_value("", window, cx));
            });
        });
        cx.run_until_parked();
        click(cx, "kafka-acl-read");
        cx.run_until_parked();
        click(cx, "kafka-acl-row-1");
        cx.run_until_parked();

        for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
            cx.simulate_resize(size(px(width), px(height)));
            cx.run_until_parked();
            for selector in [
                "kafka-acl-list-panel",
                "kafka-acl-detail",
                "kafka-acl-detail-scroll",
                "kafka-acl-list-v-scrollbar",
                "kafka-acl-detail-v-scrollbar",
            ] {
                assert_within_width(cx, selector, width);
            }
            let viewport = cx.debug_bounds("kafka-acl-detail-scroll");
            let gutter = cx.debug_bounds("kafka-acl-detail-v-scrollbar");
            assert!(
                viewport
                    .zip(gutter)
                    .is_some_and(|(viewport, gutter)| viewport.right() <= gutter.origin.x
                        && gutter.size.width == px(16.0))
            );
        }
        assert!(view.read_with(cx, |view, app| view.acl_delete_allowed(app)));
        click(cx, "kafka-acl-delete");
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_some());
        click_confirm_button_and_wait_for_exit(cx, "operlith-confirm-ok");
        cx.run_until_parked();
        assert_eq!(
            deletes.lock().unwrap_or_else(|p| p.into_inner()).as_slice(),
            &[second.clone()]
        );
        assert!(
            view.read_with(cx, |view, app| view.acl_snapshot_current(app)
                && view.acls == vec![first.clone()])
        );

        view.update(cx, |view, cx| {
            view.read_only = KafkaReadOnlyState::ReadOnly;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("kafka-acl-create-toggle").is_none());
        click(cx, "kafka-acl-delete");
        cx.run_until_parked();
        assert!(cx.debug_bounds("operlith-confirm-ok").is_none());
        assert_eq!(deletes.lock().unwrap_or_else(|p| p.into_inner()).len(), 1);
        assert!(creates.lock().unwrap_or_else(|p| p.into_inner()).is_empty());
    }
}
