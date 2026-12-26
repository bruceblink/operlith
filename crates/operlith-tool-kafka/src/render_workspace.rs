use super::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};

impl KafkaView {
    /// Shared entry point for tabs and overview resource shortcuts.
    pub(super) fn navigate_to_section(
        &mut self,
        section: KafkaSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved_config = self.selected_config();
        let section = if !section.is_available_for(saved_config.as_ref())
            && matches!(
                section,
                KafkaSection::SchemaRegistry | KafkaSection::Connect
            ) {
            KafkaSection::Topics
        } else {
            section
        };
        let previous = self.section;
        self.section = section;
        let tabs = section.tabs(saved_config.as_ref());
        self.workspace_tabs_scroll
            .scroll_to_item(section.index_in(&tabs));
        if previous == KafkaSection::Overview && section != KafkaSection::Overview {
            self.invalidate_metrics_refresh();
        }
        if section == KafkaSection::Overview
            && !self.loading_runtime
            && self.metrics_refresh_cancelled.is_none()
            && let Some(config) = self.selected_config()
        {
            self.start_metrics_refresh(config, window, cx);
        }
        if section == KafkaSection::ConsumerGroups
            && !self.loading_runtime
            && let Some(config) = self.selected_config()
        {
            self.load_consumer_groups(config, window, cx);
        }
        if section == KafkaSection::SchemaRegistry
            && !self.loading_runtime
            && !self.schema_subjects_loaded
            && let Some(config) = self.selected_config()
        {
            self.load_schema_subjects(config, window, cx);
        }
        if section == KafkaSection::Connect
            && !self.loading_runtime
            && !self.connectors_loaded
            && let Some(config) = self.selected_config()
        {
            self.load_connectors(config, window, cx);
        }
        if section == KafkaSection::Acls
            && !self.loading_runtime
            && !self.acl_snapshot_current(cx)
            && let Some(config) = self.selected_config()
        {
            self.load_acls(config, window, cx);
        }
        cx.notify();
    }

    /// Keeps the first Kafka action reachable when the real window has only a short viewport.
    pub(super) fn render_welcome(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let compact = kafka_main_content_width(window) < 700.0;
        let icon = Icon::new(IconName::Network).text_color(theme.accent);
        let title = div()
            .text_lg()
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .child("开始浏览 Kafka");
        let description = div()
            .text_sm()
            .text_color(theme.muted_foreground)
            .child("新建一个本地集群配置，连接后读取真实的 Broker、Topic 和消息");
        let add_button = operlith_ui::clickable_button("kafka-welcome-add")
            .debug_selector(|| "kafka-welcome-add".into())
            .primary()
            .small()
            .icon(IconName::Plus)
            .label("新建集群配置")
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.new_profile(window, cx);
            }));

        if compact {
            v_flex()
                .id("kafka-welcome")
                .size_full()
                .overflow_y_scrollbar()
                .items_center()
                .justify_start()
                .p(px(8.0))
                .child(
                    v_flex()
                        .w_full()
                        .max_w(px(620.0))
                        .items_center()
                        .gap(px(6.0))
                        .child(icon)
                        .child(title)
                        .child(add_button)
                        .child(description),
                )
                .into_any_element()
        } else {
            v_flex()
                .id("kafka-welcome")
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(12.0))
                .child(icon)
                .child(title)
                .child(description)
                .child(add_button)
                .into_any_element()
        }
    }

    pub(super) fn render_workspace(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let compact = kafka_main_content_width(window) < 700.0;
        let saved_config = self.selected_config();
        let sections = if self.selected_cluster_id.is_none() && self.section == KafkaSection::Config
        {
            // A new connection has no resources to browse yet. Do not
            // squeeze unrelated tabs into the short connection form.
            vec![KafkaSection::Config]
        } else {
            self.section.tabs(saved_config.as_ref())
        };
        let selected_index = self.section.index_in(&sections);
        let tabs = TabBar::new("kafka-workspace-tabs-scroll")
            .underline()
            .menu(true)
            .track_scroll(&self.workspace_tabs_scroll)
            .min_w_0()
            .when(compact, |tabs| tabs.w_full())
            .when(!compact, |tabs| tabs.flex_1())
            .selected_index(selected_index)
            .children(sections.iter().copied().map(|section| {
                Tab::new()
                    .label(section.label())
                    .debug_selector(move || format!("kafka-section-{section:?}"))
            }))
            .on_click(cx.listener(move |this, index: &usize, window, cx| {
                if let Some(&section) = sections.get(*index) {
                    this.navigate_to_section(section, window, cx);
                }
            }));
        let actions = h_flex()
            .debug_selector(|| "kafka-config-actions".into())
            .flex_none()
            .gap(px(8.0))
            .when(compact, |row| row.w_full().justify_end())
            .child(
                operlith_ui::clickable_button("kafka-save-profile")
                    .debug_selector(|| "kafka-save-profile".into())
                    .primary()
                    .small()
                    .icon(IconName::Check)
                    .label("保存")
                    .disabled(self.profile_action_blocked())
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.save_profile(window, cx);
                    })),
            )
            .when(self.selected_cluster_id.is_some(), |row| {
                row.child(
                    operlith_ui::clickable_button("kafka-delete-profile")
                        .ghost()
                        .small()
                        .icon(IconName::Delete)
                        .tooltip("删除本地配置")
                        .disabled(self.profile_action_blocked())
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.delete_profile(window, cx);
                        })),
                )
            });
        let utility_actions = h_flex()
            .debug_selector(|| "kafka-workspace-utilities".into())
            .flex_none()
            .flex_wrap()
            .gap(px(4.0))
            .when(compact, |row| row.w_full().justify_end())
            .when(self.selected_cluster_id.is_some(), |row| {
                row.child(
                    operlith_ui::clickable_button("kafka-open-cluster-info")
                        .debug_selector(|| "kafka-open-cluster-info".into())
                        .ghost()
                        .small()
                        .label("集群信息")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.navigate_to_section(KafkaSection::Overview, window, cx);
                        })),
                )
                .child(
                    operlith_ui::clickable_button("kafka-open-connection-settings")
                        .debug_selector(|| "kafka-open-connection-settings".into())
                        .ghost()
                        .small()
                        .label("连接设置")
                        .disabled(self.profile_action_blocked())
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.navigate_to_section(KafkaSection::Config, window, cx);
                        })),
                )
            })
            .when(
                self.section != KafkaSection::Messages && self.message_task_active(),
                |row| {
                    row.child(
                        operlith_ui::clickable_button("kafka-return-message-task")
                            .debug_selector(|| "kafka-return-message-task".into())
                            .outline()
                            .small()
                            .label("消息任务")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.navigate_to_section(KafkaSection::Messages, window, cx);
                            })),
                    )
                },
            )
            .when(self.section == KafkaSection::Config, |row| {
                row.child(actions)
            });
        // 窄窗口让标签横向滚动，辅助操作在下一行。
        let workspace_header = if compact {
            operlith_ui::workbench_toolbar(cx)
                .debug_selector(|| "kafka-workspace-tabs".into())
                .id("kafka-workspace-tabs")
                .w_full()
                .min_w_0()
                .flex_none()
                .flex_col()
                .items_stretch()
                .gap(px(8.0))
                .child(tabs)
                .child(utility_actions)
                .into_any_element()
        } else {
            operlith_ui::workbench_toolbar(cx)
                .debug_selector(|| "kafka-workspace-tabs".into())
                .id("kafka-workspace-tabs")
                .w_full()
                .flex_none()
                .justify_between()
                .child(tabs)
                .child(utility_actions)
                .into_any_element()
        };
        let panel = match self.section {
            KafkaSection::Overview => self.render_overview(window, cx).into_any_element(),
            KafkaSection::Topics => self.render_topics(window, cx).into_any_element(),
            KafkaSection::Messages => self.render_messages(window, cx).into_any_element(),
            KafkaSection::TopicConfig => self.render_topic_config(window, cx).into_any_element(),
            KafkaSection::ConsumerGroups => {
                self.render_consumer_groups(window, cx).into_any_element()
            }
            KafkaSection::SchemaRegistry => {
                self.render_schema_registry(window, cx).into_any_element()
            }
            KafkaSection::Connect => self.render_connect(window, cx).into_any_element(),
            KafkaSection::KsqlDb => self.render_ksqldb_query(window, cx).into_any_element(),
            KafkaSection::Acls => self.render_acls(window, cx).into_any_element(),
            KafkaSection::Config => self.render_config(window, cx).into_any_element(),
        };
        v_flex()
            .id("kafka-workspace")
            .flex_1()
            .min_h_0()
            .child(workspace_header)
            .child(panel)
    }
}
