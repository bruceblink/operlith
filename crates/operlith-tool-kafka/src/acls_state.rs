use super::*;
use operlith_domain::entities::KafkaAclFilter;

impl KafkaView {
    pub(crate) fn invalidate_acl_request(&mut self) {
        self.acl_request_id = self.acl_request_id.wrapping_add(1);
        self.loading_acls = false;
        if let Some(cancelled) = self.acl_cancelled.take() {
            cancelled.store(true, Ordering::Release);
        }
    }

    pub(crate) fn invalidate_acl_operation(&mut self) {
        self.acl_operation_id = self.acl_operation_id.wrapping_add(1);
        self.acl_operation = false;
    }

    pub(crate) fn clear_acl_snapshot(&mut self) {
        self.invalidate_acl_request();
        self.acls.clear();
        self.selected_acl = None;
        self.acls_loaded = false;
        self.acl_snapshot_filter = None;
        self.acl_error = None;
        self.acl_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.acl_detail_scroll
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
    }

    /// 清空当前集群的 ACL 快照和表单，避免切换集群时短暂展示旧规则。
    pub(crate) fn reset_acl_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_acl_snapshot();
        self.invalidate_acl_operation();
        self.acl_filter_expanded = false;
        self.acl_create_expanded = false;
        self.acl_filter_resource_type = None;
        self.acl_filter_pattern_type = None;
        self.acl_filter_operation = None;
        self.acl_filter_permission = None;
        self.acl_resource_type = KafkaAclResourceType::Topic;
        self.acl_pattern_type = KafkaAclPatternType::Literal;
        self.acl_operation_kind = KafkaAclOperation::Read;
        self.acl_permission = KafkaAclPermission::Allow;
        set_value(&self.acl_principal_filter, "", window, cx);
        set_value(&self.acl_host_filter, "", window, cx);
        set_value(&self.acl_resource_name_filter, "", window, cx);
        set_value(&self.acl_principal, "", window, cx);
        set_value(&self.acl_host, "*", window, cx);
        set_value(&self.acl_resource_name, "", window, cx);
    }

    pub(crate) fn acl_read_blocked(&self) -> bool {
        self.selected_cluster_id.is_none()
            || self.loading_runtime
            || self.loading_acls
            || self.acl_operation
            || self.saving
            || self.deleting
    }

    pub(crate) fn acl_admin_blocked(&self) -> bool {
        self.acl_read_blocked() || self.admin_write_blocked()
    }

    pub(crate) fn acl_filter_matches_snapshot(&self, cx: &App) -> bool {
        self.acl_snapshot_filter.as_ref() == Some(&self.current_acl_filter(cx))
    }

    pub(crate) fn acl_filter_count(&self, cx: &App) -> usize {
        let filter = self.current_acl_filter(cx);
        [
            filter.principal.is_some(),
            filter.host.is_some(),
            filter.resource_type.is_some(),
            filter.resource_name.is_some(),
            filter.pattern_type.is_some(),
            filter.operation.is_some(),
            filter.permission.is_some(),
        ]
        .into_iter()
        .filter(|active| *active)
        .count()
    }

    pub(crate) fn acl_snapshot_current(&self, cx: &App) -> bool {
        self.acls_loaded
            && self.acl_error.is_none()
            && !self.loading_acls
            && !self.loading_runtime
            && self.acl_filter_matches_snapshot(cx)
    }

    pub(crate) fn acl_delete_allowed(&self, cx: &App) -> bool {
        !self.acl_admin_blocked()
            && self.acl_snapshot_current(cx)
            && self
                .selected_acl
                .as_ref()
                .is_some_and(|selected| self.acls.contains(selected))
    }

    fn current_acl_filter(&self, cx: &App) -> KafkaAclFilter {
        KafkaAclFilter {
            principal: optional_value(&self.acl_principal_filter, cx),
            host: optional_value(&self.acl_host_filter, cx),
            resource_type: self.acl_filter_resource_type,
            resource_name: optional_value(&self.acl_resource_name_filter, cx),
            pattern_type: self.acl_filter_pattern_type,
            operation: self.acl_filter_operation,
            permission: self.acl_filter_permission,
        }
    }

    fn current_acl(&self, cx: &App) -> Result<KafkaAcl, String> {
        let principal = optional_value(&self.acl_principal, cx)
            .ok_or_else(|| "ACL Principal 不能为空".to_string())?;
        let host = optional_value(&self.acl_host, cx).unwrap_or_else(|| "*".into());
        let resource_name = optional_value(&self.acl_resource_name, cx)
            .ok_or_else(|| "ACL Resource Name 不能为空".to_string())?;
        let mut acl = KafkaAcl::new(
            principal,
            self.acl_resource_type,
            resource_name,
            self.acl_pattern_type,
            self.acl_operation_kind,
            self.acl_permission,
        );
        acl.host = host;
        acl.validate()?;
        Ok(acl)
    }

    pub(crate) fn load_acls(
        &mut self,
        config: KafkaClusterConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.loading_acls
            || self.acl_operation
            || self.loading_runtime
            || self.saving
            || self.deleting
            || self.selected_cluster_id.as_ref() != Some(&config.id)
        {
            return;
        }
        let filter = self.current_acl_filter(cx);
        if let Err(error) = filter.validate() {
            self.notice = Some((error, true));
            cx.notify();
            return;
        }
        if self.acl_snapshot_filter.as_ref() != Some(&filter) {
            self.clear_acl_snapshot();
        }
        self.acl_request_id = self.acl_request_id.wrapping_add(1);
        let request_id = self.acl_request_id;
        let cluster_id = config.id.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let service = self.service.clone();
        self.acl_cancelled = Some(cancelled.clone());
        self.loading_acls = true;
        self.acls_loaded = false;
        self.acl_error = None;
        self.notice = Some(("正在读取 Kafka ACL…".into(), false));
        cx.spawn_in(window, async move |this, cx| {
            let result = service
                .list_acls_with_cancel(&config, &filter, cancelled)
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                if this.acl_request_id != request_id
                    || this.selected_cluster_id.as_ref() != Some(&cluster_id)
                {
                    return;
                }
                this.loading_acls = false;
                this.acl_cancelled = None;
                if this.current_acl_filter(cx) != filter {
                    // Some programmatic input changes do not emit Change events.
                    // A late response must not restore a previous filter's snapshot.
                    this.clear_acl_snapshot();
                    this.notice = Some(("ACL 筛选条件已改变，请重新读取".into(), false));
                    cx.notify();
                    return;
                }
                match result {
                    Ok(acls) => {
                        let selected = this
                            .selected_acl
                            .clone()
                            .filter(|selected| acls.iter().any(|acl| acl == selected));
                        let count = acls.len();
                        this.acls = acls;
                        this.selected_acl = selected.or_else(|| this.acls.first().cloned());
                        this.acls_loaded = true;
                        this.acl_snapshot_filter = Some(filter);
                        this.acl_error = None;
                        this.notice = Some((format!("已读取 {count} 条 Kafka ACL"), false));
                    }
                    Err(error) => {
                        // Same-filter snapshots remain inspectable, but never writable.
                        this.acls_loaded = false;
                        this.acl_error = Some(error.user_message());
                        this.mark_runtime_failure("读取 Kafka ACL", &error);
                        this.notice = Some((
                            format!("读取 Kafka ACL 失败：{}", error.user_message()),
                            true,
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn select_acl(&mut self, acl: KafkaAcl, cx: &mut Context<Self>) {
        if self.acls.iter().any(|candidate| candidate == &acl) {
            if self.selected_acl.as_ref() != Some(&acl) {
                self.acl_detail_scroll
                    .set_offset(gpui_kit::point(px(0.0), px(0.0)));
            }
            self.selected_acl = Some(acl);
            cx.notify();
        }
    }

    pub(crate) fn begin_create_acl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.acl_admin_blocked() {
            return;
        }
        let Some(config) = self.saved_admin_config() else {
            return;
        };
        let acl = match self.current_acl(cx) {
            Ok(acl) => acl,
            Err(error) => {
                self.notice = Some((error, true));
                cx.notify();
                return;
            }
        };
        let description = format_acl_confirmation("创建", &config.name, &acl);
        let request_id = self.acl_request_id;
        let operation_id = self.acl_operation_id;
        let view = cx.entity();
        operlith_ui::open_confirm(
            "创建 Kafka ACL？",
            description,
            "创建",
            false,
            move |window, app| {
                view.update(app, |this, cx| {
                    if this.acl_request_id == request_id && this.acl_operation_id == operation_id {
                        this.execute_acl_operation(config, acl, true, window, cx);
                    }
                });
            },
            window,
            cx,
        );
    }

    pub(crate) fn begin_delete_acl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.acl_delete_allowed(cx) {
            return;
        }
        let Some(config) = self.saved_admin_config() else {
            return;
        };
        let Some(acl) = self.selected_acl.clone() else {
            return;
        };
        let description = format_acl_confirmation("删除", &config.name, &acl);
        let request_id = self.acl_request_id;
        let operation_id = self.acl_operation_id;
        let view = cx.entity();
        operlith_ui::open_confirm(
            "删除 Kafka ACL？",
            description,
            "删除",
            true,
            move |window, app| {
                view.update(app, |this, cx| {
                    if this.acl_request_id == request_id
                        && this.acl_operation_id == operation_id
                        && this.selected_acl.as_ref() == Some(&acl)
                    {
                        this.execute_acl_operation(config, acl, false, window, cx);
                    }
                });
            },
            window,
            cx,
        );
    }

    fn execute_acl_operation(
        &mut self,
        config: KafkaClusterConfig,
        acl: KafkaAcl,
        create: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.acl_admin_blocked()
            || !self.admin_config_matches(&config)
            || (!create
                && (!self.acl_delete_allowed(cx) || self.selected_acl.as_ref() != Some(&acl)))
        {
            return;
        }
        self.acl_operation_id = self.acl_operation_id.wrapping_add(1);
        let operation_id = self.acl_operation_id;
        let cluster_id = config.id.clone();
        let service = self.service.clone();
        self.acl_operation = true;
        self.notice = Some((
            if create {
                "正在创建 Kafka ACL…".into()
            } else {
                "正在删除 Kafka ACL…".into()
            },
            false,
        ));
        cx.spawn_in(window, async move |this, cx| {
            let result = if create {
                service.create_acl(&config, &acl).await
            } else {
                service.delete_acl(&config, &acl).await
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if this.acl_operation_id != operation_id
                    || this.selected_cluster_id.as_ref() != Some(&cluster_id)
                {
                    return;
                }
                this.acl_operation = false;
                match result {
                    Ok(()) => {
                        // A successful write invalidates the prior snapshot; only the
                        // broker's next successful read can establish current rules.
                        this.clear_acl_snapshot();
                        this.notice = Some((
                            if create {
                                "Kafka ACL 已创建，正在刷新列表".into()
                            } else {
                                "Kafka ACL 已删除，正在刷新列表".into()
                            },
                            false,
                        ));
                        if let Some(saved) = this.selected_config() {
                            this.load_acls(saved, window, cx);
                        }
                    }
                    Err(error) => {
                        // A failed transport may have applied the operation remotely.
                        this.acls_loaded = false;
                        this.acl_error = Some(error.user_message());
                        this.mark_runtime_failure(
                            if create {
                                "创建 Kafka ACL"
                            } else {
                                "删除 Kafka ACL"
                            },
                            &error,
                        );
                        this.notice = Some((
                            if create {
                                format!("创建 Kafka ACL 失败：{}", error.user_message())
                            } else {
                                format!("删除 Kafka ACL 失败：{}", error.user_message())
                            },
                            true,
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

fn format_acl_confirmation(action: &str, cluster: &str, acl: &KafkaAcl) -> String {
    format!(
        "将在集群「{cluster}」{action}规则：Principal={}，Host={}，Resource={}/{}，Pattern={}，Operation={}，Permission={}。请求会直接发送到当前 Kafka 集群。",
        acl.principal,
        acl.host,
        acl.resource_type.label(),
        acl.resource_name,
        acl.pattern_type.label(),
        acl.operation.label(),
        acl.permission.label(),
    )
}
