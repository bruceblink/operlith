use super::*;

impl KafkaView {
    /// 使旧资源的配置快照失效，防止切换集群或 Topic 后继续显示上一份结果。
    pub(super) fn invalidate_config_request(&mut self) {
        self.config_request_id = self.config_request_id.wrapping_add(1);
        self.loading_configs = false;
        self.updating_config = false;
        if let Some(cancelled) = self.config_cancelled.take() {
            cancelled.store(true, Ordering::Release);
        }
        self.config_entries.clear();
        self.config_snapshot_scope = None;
        self.config_snapshot_current = false;
        self.config_error = None;
        self.selected_config_key = None;
        self.editing_config_key = None;
        self.config_list_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.config_detail_scroll
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
    }

    pub(super) fn config_read_blocked(&self) -> bool {
        self.selected_cluster_id.is_none()
            || self.loading_clusters
            || self.loading_runtime
            || self.loading_configs
            || self.updating_config
            || self.saving
            || self.deleting
            || self.testing
            || self.topic_operation
    }

    pub(super) fn config_scope_matches(&self, cx: &App) -> bool {
        self.topic_config_target_matches(cx)
            && self
                .config_snapshot_scope
                .as_ref()
                .is_some_and(|(id, kind, name)| {
                    self.selected_cluster_id.as_ref() == Some(id)
                        && self.config_resource_type == *kind
                        && value(&self.config_resource_name, cx) == *name
                })
    }

    pub(super) fn config_write_allowed(&self, key: &str, cx: &App) -> bool {
        !self.config_read_blocked()
            && !self.admin_write_blocked()
            && self.config_snapshot_current
            && self.config_error.is_none()
            && self.config_scope_matches(cx)
            && self
                .config_entries
                .iter()
                .any(|entry| entry.key == key && entry.can_modify(self.config_resource_type))
    }

    pub(super) fn select_config_detail(&mut self, key: String, cx: &mut Context<Self>) {
        if self.config_scope_matches(cx)
            && self.config_entries.iter().any(|entry| entry.key == key)
            && self.selected_config_key.as_ref() != Some(&key)
        {
            self.selected_config_key = Some(key);
            self.config_detail_scroll
                .set_offset(gpui_kit::point(px(0.0), px(0.0)));
            cx.notify();
        }
    }

    /// Resource configuration is bound to the selected Topic, never a free-form
    /// cluster-wide administration target. The existing protocol stays intact.
    pub(super) fn topic_config_target_matches(&self, cx: &App) -> bool {
        self.config_resource_type == KafkaConfigResourceType::Topic
            && self.selected_topic.as_ref().is_some_and(|topic| {
                !topic.is_empty() && value(&self.config_resource_name, cx) == *topic
            })
    }

    pub(super) fn open_topic_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(topic) = self.selected_topic.clone() else {
            return;
        };
        if self.selected_cluster_id.is_none() {
            return;
        }
        if !self.topic_config_target_matches(cx) {
            if self.config_read_blocked() {
                self.notice = Some(("请先完成当前配置操作，再打开 Topic 配置。".into(), true));
                cx.notify();
                return;
            }
            self.invalidate_config_request();
            self.config_resource_type = KafkaConfigResourceType::Topic;
            set_value(&self.config_resource_name, topic, window, cx);
            set_value(&self.config_value, "", window, cx);
        }
        self.navigate_to_section(KafkaSection::TopicConfig, window, cx);
    }

    /// 读取当前选中 Topic 的有效配置；显式读取或已确认写入后的刷新才触发请求。
    pub(super) fn load_configs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.config_read_blocked() {
            return;
        }
        if !self.topic_config_target_matches(cx) {
            self.notice = Some(("请先选择 Topic 并打开其配置。".into(), true));
            cx.notify();
            return;
        }
        let Some(cluster_id) = self.selected_cluster_id.clone() else {
            self.notice = Some(("请先选择已保存的 Kafka 集群".into(), true));
            cx.notify();
            return;
        };
        if self.saving || self.deleting {
            return;
        }
        let Some(config) = self.selected_config() else {
            self.notice = Some(("请先选择已保存的 Kafka 集群".into(), true));
            cx.notify();
            return;
        };
        let resource_type = self.config_resource_type;
        let resource_name = value(&self.config_resource_name, cx);
        if let Err(error) = resource_type.validate_resource_name(&resource_name) {
            self.notice = Some((error, true));
            cx.notify();
            return;
        }

        if !self.config_scope_matches(cx) {
            self.invalidate_config_request();
            set_value(&self.config_value, "", window, cx);
        }
        self.config_request_id = self.config_request_id.wrapping_add(1);
        let request_id = self.config_request_id;
        let cancelled = Arc::new(AtomicBool::new(false));
        self.config_cancelled = Some(cancelled.clone());
        self.loading_configs = true;
        self.config_snapshot_current = false;
        self.config_error = None;
        self.notice = Some((
            format!(
                "正在读取 {}「{}」的 Kafka 配置…",
                resource_type.label(),
                resource_name
            ),
            false,
        ));
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = service
                .describe_configs_with_cancel(&config, resource_type, &resource_name, cancelled)
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.config_request_id != request_id
                    || this.selected_cluster_id.as_ref() != Some(&cluster_id)
                {
                    return;
                }
                this.loading_configs = false;
                this.config_cancelled = None;
                if this.config_resource_type != resource_type
                    || value(&this.config_resource_name, cx) != resource_name
                    || this.selected_config().as_ref() != Some(&config)
                {
                    this.invalidate_config_request();
                    cx.notify();
                    return;
                }
                match result {
                    Ok(resource) => {
                        this.config_entries = resource.entries;
                        this.config_snapshot_scope =
                            Some((cluster_id.clone(), resource_type, resource_name.clone()));
                        this.config_snapshot_current = true;
                        this.config_error = None;
                        if !this.selected_config_key.as_ref().is_some_and(|key| {
                            this.config_entries.iter().any(|entry| &entry.key == key)
                        }) {
                            this.selected_config_key =
                                this.config_entries.first().map(|entry| entry.key.clone());
                            this.config_detail_scroll
                                .set_offset(gpui_kit::point(px(0.0), px(0.0)));
                        }
                        if !this.editing_config_key.as_ref().is_some_and(|key| {
                            this.config_entries
                                .iter()
                                .any(|entry| &entry.key == key && entry.can_modify(resource_type))
                        }) {
                            this.editing_config_key = None;
                            set_value(&this.config_value, "", window, cx);
                        }
                        this.notice = Some((
                            format!(
                                "已读取 {}「{}」的 {} 个配置项；敏感值不会显示",
                                resource_type.label(),
                                resource_name,
                                this.config_entries.len()
                            ),
                            false,
                        ));
                    }
                    Err(error) => {
                        this.config_error = Some(error.user_message());
                        this.mark_runtime_failure("读取 Kafka 配置", &error);
                        this.notice = Some((
                            format!("读取 Kafka 配置失败：{}", error.user_message()),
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

    /// 为设置操作选择配置项；再次点击同一行的“设置”才会提交确认请求。
    fn select_config_entry(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.config_entries.iter().find(|entry| entry.key == key) else {
            return;
        };
        self.selected_config_key = Some(key.clone());
        self.config_detail_scroll
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.editing_config_key = Some(key);
        set_value(
            &self.config_value,
            entry.raw_value_for_update().unwrap_or_default(),
            window,
            cx,
        );
    }

    pub(super) fn begin_config_update(
        &mut self,
        operation: KafkaConfigUpdateOperation,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.config_write_allowed(&key, cx) {
            return;
        }
        let Some(config) = self.selected_config() else {
            return;
        };
        let cluster_id = config.id.clone();
        let resource_type = self.config_resource_type;
        let resource_name = value(&self.config_resource_name, cx);
        if operation == KafkaConfigUpdateOperation::Set
            && self.editing_config_key.as_deref() != Some(key.as_str())
        {
            self.select_config_entry(key.clone(), window, cx);
            self.notice = Some((
                format!("已选中「{}」，修改值后再次点击该行的“设置”", key),
                false,
            ));
            cx.notify();
            return;
        }

        let request = match operation {
            KafkaConfigUpdateOperation::Set => KafkaConfigUpdateRequest::set(
                resource_type,
                resource_name.clone(),
                key.clone(),
                value(&self.config_value, cx),
            ),
            KafkaConfigUpdateOperation::Delete => {
                KafkaConfigUpdateRequest::delete(resource_type, resource_name.clone(), key.clone())
            }
        };
        if let Err(error) = request.validate() {
            self.notice = Some((error, true));
            cx.notify();
            return;
        }
        let request_id = self.config_request_id;
        let view = cx.entity();
        let description = match operation {
            KafkaConfigUpdateOperation::Set => format!(
                "将在集群「{}」的 {}「{}」上设置配置「{}」。确认后才会调用 Kafka Admin API；新值不会显示在确认对话框中。",
                config.name,
                resource_type.label(),
                resource_name,
                key
            ),
            KafkaConfigUpdateOperation::Delete => format!(
                "将在集群「{}」的 {}「{}」上删除配置「{}」的动态覆盖，使其恢复继承或默认值。确认后才会调用 Kafka Admin API。",
                config.name,
                resource_type.label(),
                resource_name,
                key
            ),
        };
        operlith_ui::open_confirm(
            match operation {
                KafkaConfigUpdateOperation::Set => "设置 Kafka 配置？",
                KafkaConfigUpdateOperation::Delete => "删除 Kafka 配置覆盖？",
            },
            description,
            match operation {
                KafkaConfigUpdateOperation::Set => "设置",
                KafkaConfigUpdateOperation::Delete => "删除覆盖",
            },
            operation == KafkaConfigUpdateOperation::Delete,
            move |window, app| {
                view.update(app, |this, cx| {
                    if this.config_request_id == request_id
                        && this.selected_config().as_ref() == Some(&config)
                    {
                        this.execute_config_update(cluster_id, request, window, cx);
                    }
                });
            },
            window,
            cx,
        );
    }

    fn execute_config_update(
        &mut self,
        cluster_id: KafkaClusterId,
        request: KafkaConfigUpdateRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_cluster_id.as_ref() != Some(&cluster_id)
            || !self.config_write_allowed(&request.key, cx)
            || self.config_resource_type != request.resource_type
            || value(&self.config_resource_name, cx) != request.resource_name
            || (request.operation == KafkaConfigUpdateOperation::Set
                && (self.editing_config_key.as_deref() != Some(request.key.as_str())
                    || request.value.as_deref() != Some(value(&self.config_value, cx).as_str())))
        {
            return;
        }
        // Read and write use the same saved connection. Unsaved form edits
        // must never redirect a confirmed operation to another Broker.
        let Some(mut config) = self.selected_config() else {
            return;
        };
        config.read_only = self.read_only;
        self.config_snapshot_current = false;
        self.updating_config = true;
        self.config_request_id = self.config_request_id.wrapping_add(1);
        let request_id = self.config_request_id;
        self.notice = Some((
            format!(
                "正在{} Kafka 配置「{}」…",
                request.operation.label(),
                request.key
            ),
            false,
        ));
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = service.update_config(&config, &request).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.config_request_id != request_id
                    || this.selected_cluster_id.as_ref() != Some(&cluster_id)
                {
                    return;
                }
                this.updating_config = false;
                if this.config_resource_type != request.resource_type
                    || value(&this.config_resource_name, cx) != request.resource_name
                {
                    this.invalidate_config_request();
                    cx.notify();
                    return;
                }
                match result {
                    Ok(()) => {
                        this.invalidate_config_request();
                        set_value(&this.config_value, "", window, cx);
                        this.notice = Some((
                            format!("Kafka 配置「{}」已修改，正在重新读取…", request.key),
                            false,
                        ));
                        this.load_configs(window, cx);
                    }
                    Err(error) => {
                        this.config_error = Some(error.user_message());
                        this.mark_runtime_failure("修改 Kafka 配置", &error);
                        this.notice = Some((
                            format!("修改 Kafka 配置失败：{}", error.user_message()),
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
