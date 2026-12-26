use super::*;

impl KafkaView {
    fn render_key_data_card(
        section: KafkaSection,
        value: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        status: operlith_ui::pulse_ui::PulseStatus,
        status_label: &'static str,
        theme: &gpui_kit::component::Theme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        operlith_ui::workbench_panel(cx)
            .w_auto()
            .flex_1()
            .min_w(px(148.0))
            .min_h(px(92.0))
            .gap(px(5.0))
            .p(px(12.0))
            .bg(theme.secondary.opacity(0.45))
            .child(
                div()
                    .min_w_0()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .whitespace_normal()
                    .child(section.label()),
            )
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .truncate()
                    .child(value.into()),
            )
            .child(
                div()
                    .min_w_0()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .whitespace_normal()
                    .child(detail.into()),
            )
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .child(
                        operlith_ui::pulse_ui::pulse_status_badge_with_label(
                            status,
                            status_label,
                            cx,
                        )
                        .flex_none(),
                    )
                    .child(
                        operlith_ui::clickable_button(SharedString::from(format!(
                            "kafka-overview-open-{section:?}"
                        )))
                        .debug_selector(move || format!("kafka-overview-open-{section:?}"))
                        .ghost()
                        .xsmall()
                        .label("打开")
                        .accessibility_label(format!("打开{}", section.label()))
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                this.navigate_to_section(section, window, cx);
                            },
                        )),
                    ),
            )
    }

    pub(super) fn render_key_data_summary(
        &self,
        theme: &gpui_kit::component::Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.selected_config();
        let schema_configured = KafkaSection::SchemaRegistry.is_available_for(config.as_ref());
        let connect_configured = KafkaSection::Connect.is_available_for(config.as_ref());
        let (topic_value, topic_detail, topic_status, topic_label) = if self.loading_runtime {
            (
                "读取中".to_owned(),
                "正在同步 Broker 元数据".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Warming,
                "同步中",
            )
        } else if self.topics_loaded && self.runtime_error.is_some() {
            (
                self.topics.len().to_string(),
                "已有 Topic 快照；集群同步未完整成功".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Warming,
                "部分同步",
            )
        } else if self.topics_loaded {
            (
                self.topics.len().to_string(),
                "Broker Topic 快照".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Current,
                "已读取",
            )
        } else {
            (
                "未读取".to_owned(),
                "请刷新元数据".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "未读取",
            )
        };

        let (group_value, group_detail, group_status, group_label) = if self.loading_consumer_groups
        {
            (
                "读取中".to_owned(),
                "正在读取消费者组".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Warming,
                "读取中",
            )
        } else if self.consumer_group_error.is_some() {
            (
                "读取失败".to_owned(),
                format!(
                    "保留 {} 个组；打开消费者组页签重试",
                    self.consumer_groups.len()
                ),
                operlith_ui::pulse_ui::PulseStatus::Failed,
                "失败",
            )
        } else if self.consumer_groups_loaded {
            (
                self.consumer_groups.len().to_string(),
                "Broker 消费者组快照".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Current,
                "已读取",
            )
        } else {
            (
                "未读取".to_owned(),
                "打开消费者组页签读取".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "未读取",
            )
        };

        let (schema_value, schema_detail, schema_status, schema_label) = if config
            .as_ref()
            .and_then(|config| config.schema_registry.endpoint.as_ref())
            .is_none()
        {
            (
                "未配置".to_owned(),
                "配置页未填写 Schema Registry".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "未配置",
            )
        } else if self.loading_schema_subjects {
            (
                "读取中".to_owned(),
                "正在读取 Schema Subject".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Warming,
                "读取中",
            )
        } else if self.schema_subject_error.is_some() {
            (
                "读取失败".to_owned(),
                "打开 Schema Registry 页签重试".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Failed,
                "失败",
            )
        } else if self.schema_subjects_loaded {
            (
                self.schema_subjects.len().to_string(),
                "Schema Subject 快照".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Current,
                "已读取",
            )
        } else {
            (
                "未读取".to_owned(),
                "打开 Schema Registry 页签读取".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "未读取",
            )
        };

        let (connect_value, connect_detail, connect_status, connect_label) = if config
            .as_ref()
            .and_then(|config| config.connect.endpoint.as_ref())
            .is_none()
        {
            (
                "未配置".to_owned(),
                "配置页未填写 Kafka Connect".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "未配置",
            )
        } else if self.loading_connectors {
            (
                "读取中".to_owned(),
                "正在读取连接器状态".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Warming,
                "读取中",
            )
        } else if self.connect_error.is_some() {
            (
                "读取失败".to_owned(),
                "打开 Kafka Connect 页签重试".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Failed,
                "失败",
            )
        } else if self.connectors_loaded {
            (
                self.connect_connectors.len().to_string(),
                "Kafka Connect 连接器快照".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Current,
                "已读取",
            )
        } else {
            (
                "未读取".to_owned(),
                "打开 Kafka Connect 页签读取".to_owned(),
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "未读取",
            )
        };

        operlith_ui::workbench_panel(cx)
            .id("kafka-overview-key-data")
            .debug_selector(|| "kafka-overview-key-data".into())
            .flex_none()
            .gap(px(10.0))
            .child(section_heading(
                "资源导航",
                "查看已启用资源的状态；可选资源保存连接设置后显示。",
                theme,
            ))
            .child(
                h_flex()
                    .id("kafka-overview-key-data-grid")
                    .debug_selector(|| "kafka-overview-key-data-grid".into())
                    .w_full()
                    .min_w_0()
                    .flex_wrap()
                    .items_stretch()
                    .gap(px(10.0))
                    .child(
                        Self::render_key_data_card(
                            KafkaSection::Topics,
                            topic_value,
                            topic_detail,
                            topic_status,
                            topic_label,
                            theme,
                            cx,
                        )
                        .debug_selector(|| "kafka-overview-key-data-topics".into()),
                    )
                    .child(
                        Self::render_key_data_card(
                            KafkaSection::ConsumerGroups,
                            group_value,
                            group_detail,
                            group_status,
                            group_label,
                            theme,
                            cx,
                        )
                        .debug_selector(|| "kafka-overview-key-data-consumer-groups".into()),
                    )
                    .when(schema_configured, |grid| {
                        grid.child(
                            Self::render_key_data_card(
                                KafkaSection::SchemaRegistry,
                                schema_value,
                                schema_detail,
                                schema_status,
                                schema_label,
                                theme,
                                cx,
                            )
                            .debug_selector(|| "kafka-overview-key-data-schema".into()),
                        )
                    })
                    .when(connect_configured, |grid| {
                        grid.child(
                            Self::render_key_data_card(
                                KafkaSection::Connect,
                                connect_value,
                                connect_detail,
                                connect_status,
                                connect_label,
                                theme,
                                cx,
                            )
                            .debug_selector(|| "kafka-overview-key-data-connect".into()),
                        )
                    }),
            )
    }
}
