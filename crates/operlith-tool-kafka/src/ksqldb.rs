use super::*;

/// ksqlDB 查询页的独立状态；请求代次和取消信号不与 Kafka 消息读取共享。
pub(super) struct KafkaKsqlDbState {
    pub(super) endpoint: Entity<InputState>,
    pub(super) query: Entity<InputState>,
    pub(super) result: Option<KafkaKsqlDbQueryResult>,
    pub(super) error: Option<String>,
    pub(super) was_cancelled: bool,
    pub(super) submitted_sql: Option<String>,
    pub(super) result_page: usize,
    pub(super) loading: bool,
    pub(super) request_id: u64,
    pub(super) cancelled: Option<Arc<AtomicBool>>,
    pub(super) scroll: ScrollHandle,
}

impl KafkaKsqlDbState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<KafkaView>) -> Self {
        Self {
            endpoint: input(
                window,
                cx,
                MAX_KAFKA_KSQLDB_ENDPOINT_BYTES,
                "ksqlDB Server 地址（可选）",
                false,
                "",
            ),
            query: input(
                window,
                cx,
                MAX_KAFKA_KSQLDB_QUERY_BYTES,
                "SELECT ... EMIT CHANGES LIMIT 20",
                false,
                "SELECT * FROM OPERLITH_STREAM EMIT CHANGES LIMIT 20;",
            ),
            result: None,
            error: None,
            was_cancelled: false,
            submitted_sql: None,
            result_page: 0,
            loading: false,
            request_id: 0,
            cancelled: None,
            scroll: ScrollHandle::new(),
        }
    }
}

impl KafkaView {
    pub(super) fn invalidate_ksqldb_request(&mut self) {
        self.ksqldb.request_id = self.ksqldb.request_id.wrapping_add(1);
        self.ksqldb.loading = false;
        if let Some(cancelled) = self.ksqldb.cancelled.take() {
            cancelled.store(true, Ordering::Release);
        }
    }

    pub(super) fn reset_ksqldb_query(&mut self) {
        self.invalidate_ksqldb_request();
        self.ksqldb.result = None;
        self.ksqldb.error = None;
        self.ksqldb.was_cancelled = false;
        self.ksqldb.submitted_sql = None;
        self.ksqldb.result_page = 0;
        self.ksqldb
            .scroll
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
    }

    /// 执行当前保存集群上的只读 ksqlDB 查询；切换集群后拒绝迟到结果。
    pub(super) fn execute_ksqldb_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ksqldb.loading || self.loading_runtime || self.saving || self.deleting {
            return;
        }
        self.reset_ksqldb_query();
        let Some(config) = self.selected_config() else {
            self.ksqldb.error = Some("请先选择已保存的 Kafka 集群".into());
            cx.notify();
            return;
        };
        if config.ksqldb.endpoint.is_none() {
            self.ksqldb.error = Some("请先在配置页保存 ksqlDB Server 地址".into());
            cx.notify();
            return;
        }
        let query = KafkaKsqlDbQuery::new(value(&self.ksqldb.query, cx));
        if let Err(error) = query.validate() {
            self.ksqldb.error = Some(error);
            self.ksqldb.result = None;
            cx.notify();
            return;
        }
        self.ksqldb.submitted_sql = Some(query.sql.clone());
        let request_id = self.ksqldb.request_id;
        let context_cluster_id = self.selected_cluster_id.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.ksqldb.cancelled = Some(cancelled.clone());
        self.ksqldb.loading = true;
        self.ksqldb.error = None;
        self.ksqldb.result = None;
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = service
                .execute_ksqldb_query_with_cancel(&config, &query, cancelled)
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                if this.ksqldb.request_id != request_id
                    || this.selected_cluster_id.as_ref() != context_cluster_id.as_ref()
                {
                    return;
                }
                this.ksqldb.loading = false;
                this.ksqldb.cancelled = None;
                match result {
                    Ok(result) => {
                        this.ksqldb.error = None;
                        this.ksqldb.result = Some(result);
                    }
                    Err(error) => {
                        this.ksqldb.result = None;
                        this.ksqldb.error = Some(error.user_message());
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn cancel_ksqldb_query(&mut self, cx: &mut Context<Self>) {
        if !self.ksqldb.loading {
            return;
        }
        self.invalidate_ksqldb_request();
        self.ksqldb.error = None;
        self.ksqldb.was_cancelled = true;
        cx.notify();
    }
}
