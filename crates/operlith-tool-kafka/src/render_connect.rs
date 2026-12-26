use super::*;

pub(super) fn matching_connectors(connectors: &[KafkaConnectConnector], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    connectors
        .iter()
        .enumerate()
        .filter_map(|(index, connector)| {
            let matches = query.is_empty()
                || connector.name.to_lowercase().contains(&query)
                || connector
                    .connector_type
                    .as_deref()
                    .is_some_and(|connector_type| connector_type.to_lowercase().contains(&query))
                || connector.state.to_lowercase().contains(&query);
            matches.then_some(index)
        })
        .collect()
}

impl KafkaView {
    pub(super) fn invalidate_connect_request(&mut self) {
        self.connect_request_id = self.connect_request_id.wrapping_add(1);
        self.loading_connectors = false;
        if let Some(cancelled) = self.connect_cancelled.take() {
            cancelled.store(true, Ordering::Release);
        }
    }

    pub(super) fn clear_connect_snapshot(&mut self) {
        self.invalidate_connect_request();
        self.connect_connectors.clear();
        self.connect_selected_connector = None;
        self.connect_detail_scroll
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.connectors_loaded = false;
        self.connect_error = None;
        self.connect_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
    }

    /// 读取 Kafka Connect 的只读状态；未配置端点时不发起网络请求。
    pub(super) fn load_connectors(
        &mut self,
        config: KafkaClusterConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.loading_connectors
            || self.loading_runtime
            || self.saving
            || self.deleting
            || self.selected_cluster_id.as_ref() != Some(&config.id)
        {
            return;
        }
        if !KafkaSection::Connect.is_available_for(Some(&config)) {
            self.clear_connect_snapshot();
            self.connectors_loaded = true;
            cx.notify();
            return;
        }

        self.connect_request_id = self.connect_request_id.wrapping_add(1);
        let request_id = self.connect_request_id;
        let cluster_id = config.id.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let service = self.service.clone();
        self.connect_cancelled = Some(cancelled.clone());
        self.loading_connectors = true;
        self.connectors_loaded = false;
        self.connect_error = None;
        self.notice = Some(("正在读取 Kafka Connect 连接器状态…".into(), false));
        cx.spawn_in(window, async move |this, cx| {
            let result = service
                .list_connectors_with_cancel(&config, cancelled)
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                if this.connect_request_id != request_id
                    || this.selected_cluster_id.as_ref() != Some(&cluster_id)
                {
                    return;
                }
                this.loading_connectors = false;
                this.connect_cancelled = None;
                match result {
                    Ok(connectors) => {
                        let count = connectors.len();
                        let selection_removed = this
                            .connect_selected_connector
                            .as_ref()
                            .is_some_and(|selected| {
                                !connectors
                                    .iter()
                                    .any(|connector| &connector.name == selected)
                            });
                        if selection_removed {
                            this.connect_selected_connector = None;
                            this.connect_detail_scroll
                                .set_offset(gpui_kit::point(px(0.0), px(0.0)));
                        }
                        this.connect_connectors = connectors;
                        this.connectors_loaded = true;
                        this.connect_error = None;
                        this.notice =
                            Some((format!("已读取 {count} 个 Kafka Connect 连接器"), false));
                    }
                    Err(error) => {
                        // Retain the last successful snapshot of the current cluster.
                        this.connectors_loaded = false;
                        this.connect_error = Some(error.user_message());
                        this.notice = Some((
                            format!("读取 Kafka Connect 失败：{}", error.user_message()),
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

    pub(super) fn render_connect(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let compact = kafka_main_content_width(window) < 900.0;
        let config = self.selected_config();
        let configured = KafkaSection::Connect.is_available_for(config.as_ref());
        let query = value(&self.connect_search, cx);
        let visible_indices = matching_connectors(&self.connect_connectors, &query);
        let visible_count = visible_indices.len();
        let loading = self.loading_runtime || self.loading_connectors;
        let stale = !self.connect_connectors.is_empty()
            && (loading || !self.connectors_loaded || self.connect_error.is_some());
        let selected_index = self.connect_connectors.iter().position(|connector| {
            self.connect_selected_connector.as_ref() == Some(&connector.name)
        });
        let selection_filtered = selected_index.is_some_and(|i| !visible_indices.contains(&i));
        let list_height = (f32::from(window.viewport_size().height) - 480.0).clamp(120.0, 220.0);
        let summary = if !configured {
            "未配置端点".into()
        } else if loading {
            format!("读取中 · 保留 {} 个连接器", self.connect_connectors.len())
        } else if self.connect_error.is_some() {
            format!("读取失败 · 保留 {} 个连接器", self.connect_connectors.len())
        } else if self.connectors_loaded {
            format!(
                "已读取 {} 个 · 匹配 {visible_count} 个",
                self.connect_connectors.len()
            )
        } else {
            "尚未读取连接器".into()
        };
        let list_body = if !configured {
            connector_empty_state(
                "kafka-connect-unconfigured",
                "未配置 Kafka Connect",
                "请在配置页填写 Kafka Connect 地址并保存",
                &theme,
            )
            .into_any_element()
        } else if loading && self.connect_connectors.is_empty() {
            loading_transition(
                skeleton_table(&theme, 7, &[None]),
                "kafka-connect-loading-transition",
            )
            .into_any_element()
        } else if visible_indices.is_empty() {
            let (selector, title, message) = if !self.connect_connectors.is_empty() {
                (
                    "kafka-connect-no-match",
                    "无匹配连接器",
                    "清除筛选可恢复已有列表",
                )
            } else if self.connect_error.is_some() {
                (
                    "kafka-connect-unavailable",
                    "尚无可用列表",
                    "读取失败，请刷新重试",
                )
            } else if self.connectors_loaded {
                ("kafka-connect-empty", "空列表", "本次读取未返回连接器")
            } else {
                (
                    "kafka-connect-unread",
                    "尚未读取连接器",
                    "刷新以读取 Kafka Connect",
                )
            };
            connector_empty_state(selector, title, message, &theme).into_any_element()
        } else {
            let visible_indices = Arc::new(visible_indices);
            let row_theme = theme.clone();
            let rows = uniform_list(
                "kafka-connect-list",
                visible_count,
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    range
                        .filter_map(|index| {
                            let connector_index = *visible_indices.get(index)?;
                            let connector = this.connect_connectors.get(connector_index)?;
                            let selected =
                                this.connect_selected_connector.as_ref() == Some(&connector.name);
                            Some(connector_row(index, connector, selected, &row_theme, cx))
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.connect_scroll)
            .flex_1()
            .min_h_0()
            .min_w_0();
            rows.into_any_element()
        };
        let list = h_flex()
            .id("kafka-connect-table")
            .debug_selector(|| "kafka-connect-table".into())
            .w_full()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .items_stretch()
            .child(
                v_flex()
                    .id("kafka-connect-list-content")
                    .debug_selector(|| "kafka-connect-list-content".into())
                    .h_full()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(list_body),
            )
            .child(
                div()
                    .id("kafka-connect-v-scrollbar")
                    .debug_selector(|| "kafka-connect-v-scrollbar".into())
                    .h_full()
                    .w(px(KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH))
                    .flex_none()
                    .bg(theme.scrollbar)
                    .child(
                        Scrollbar::vertical(&self.connect_scroll)
                            .id("kafka-connect-v-scrollbar-control")
                            .mode(ScrollbarMode::Always),
                    ),
            );
        v_flex()
            .id("kafka-connect")
            .debug_selector(|| "kafka-connect".into())
            .size_full()
            .min_w_0()
            .min_h_0()
            .p(px(18.0))
            .gap(px(12.0))
            .child(
                h_flex()
                    .id("kafka-connect-header")
                    .debug_selector(|| "kafka-connect-header".into())
                    .w_full()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col().items_stretch())
                    .child(section_heading(
                        "Kafka Connect",
                        "只读取连接器和 Task 状态；不执行写操作",
                        &theme,
                    ))
                    .child(
                        h_flex()
                            .id("kafka-connect-actions")
                            .debug_selector(|| "kafka-connect-actions".into())
                            .flex_none()
                            .items_center()
                            .gap(px(8.0))
                            .when(compact, |row| row.w_full())
                            .child(
                                div().min_w_0().when(compact, |label| label.flex_1()).child(
                                    operlith_ui::cleanable_input(
                                        &self.connect_search,
                                        "kafka-connect-search-clear",
                                        false,
                                        cx,
                                    )
                                    .small()
                                    .prefix(
                                        Icon::new(IconName::Search)
                                            .small()
                                            .text_color(theme.muted_foreground),
                                    ),
                                ),
                            )
                            .when(configured, |row| {
                                row.child(
                                    operlith_ui::clickable_button("kafka-connect-refresh")
                                        .debug_selector(|| "kafka-connect-refresh".into())
                                        .outline()
                                        .small()
                                        .icon(IconName::Search)
                                        .label("刷新")
                                        .loading(self.loading_connectors)
                                        .disabled(
                                            self.loading_connectors
                                                || self.loading_runtime
                                                || self.saving
                                                || self.deleting,
                                        )
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                if let Some(config) = this.selected_config() {
                                                    this.load_connectors(config, window, cx);
                                                }
                                            },
                                        )),
                                )
                            }),
                    ),
            )
            .when_some(self.connect_error.as_ref(), |page, error| {
                page.child(
                    v_flex()
                        .id("kafka-connect-error")
                        .debug_selector(|| "kafka-connect-error".into())
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .max_h(px(92.0))
                        .overflow_y_scroll()
                        .child(
                            operlith_ui::pulse_ui::pulse_status_notice_with_label(
                                operlith_ui::pulse_ui::PulseStatus::Failed,
                                "连接器读取失败",
                                error.clone(),
                                cx,
                            )
                            .id("kafka-connect-error-notice")
                            .role(gpui_kit::Role::Alert)
                            .aria_label(error.clone())
                            .flex_none()
                            .whitespace_normal(),
                        ),
                )
            })
            .when(stale, |page| {
                page.child(
                    operlith_ui::pulse_ui::pulse_status_notice_with_label(
                        operlith_ui::pulse_ui::PulseStatus::Warming,
                        "已有快照",
                        "连接器列表非最新；已有状态仅供浏览。",
                        cx,
                    )
                    .id("kafka-connect-stale")
                    .debug_selector(|| "kafka-connect-stale".into())
                    .role(gpui_kit::Role::Status)
                    .flex_none()
                    .whitespace_normal(),
                )
            })
            .child(
                h_flex()
                    .id("kafka-connect-content")
                    .debug_selector(|| "kafka-connect-content".into())
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .items_stretch()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col())
                    .child(
                        operlith_ui::workbench_panel(cx)
                            .id("kafka-connect-list-panel")
                            .debug_selector(|| "kafka-connect-list-panel".into())
                            .p_0()
                            .when(compact, |panel| {
                                panel.w_full().h(px(list_height)).flex_none()
                            })
                            .when(!compact, |panel| panel.w(px(300.0)).flex_none())
                            .child(
                                v_flex()
                                    .flex_none()
                                    .min_w_0()
                                    .p(px(8.0))
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .child(section_heading("连接器", summary, &theme)),
                            )
                            .when(selection_filtered, |panel| {
                                panel.child(
                                    div()
                                        .id("kafka-connect-selection-filtered")
                                        .debug_selector(|| {
                                            "kafka-connect-selection-filtered".into()
                                        })
                                        .role(gpui_kit::Role::Status)
                                        .w_full()
                                        .min_w_0()
                                        .flex_none()
                                        .p(px(8.0))
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .whitespace_normal()
                                        .child("已选连接器 不匹配筛选；保留详情。"),
                                )
                            })
                            .child(list),
                    )
                    .child(self.render_connect_detail(selected_index, &theme, cx)),
            )
    }
}

fn connector_empty_state(
    selector: &'static str,
    title: &'static str,
    detail: &'static str,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    v_flex()
        .id(selector)
        .debug_selector(move || selector.into())
        .role(gpui_kit::Role::Status)
        .flex_1()
        .min_h_0()
        .min_w_0()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .overflow_y_scroll()
        .whitespace_normal()
        .child(
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(detail),
        )
}

fn connector_row(
    index: usize,
    connector: &KafkaConnectConnector,
    selected: bool,
    theme: &gpui_kit::component::Theme,
    cx: &mut Context<KafkaView>,
) -> gpui_kit::AnyElement {
    let name = connector.name.clone();
    let state_color = match connector.state.as_str() {
        "RUNNING" => theme.success,
        "PAUSED" => theme.warning,
        "FAILED" => theme.danger,
        _ => theme.muted_foreground,
    };
    h_flex()
        .id(SharedString::from(format!("kafka-connect-row-{index}")))
        .debug_selector(move || format!("kafka-connect-row-{index}"))
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(10.0))
        .border_b_1()
        .border_color(theme.border)
        .when(selected, |row| row.bg(theme.accent.opacity(0.1)))
        .when(!selected, |row| {
            row.hover(|row| row.bg(theme.muted.opacity(0.5)))
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if this
                .connect_connectors
                .iter()
                .any(|connector| connector.name == name)
                && this.connect_selected_connector.as_ref() != Some(&name)
            {
                this.connect_selected_connector = Some(name.clone());
                this.connect_detail_scroll
                    .set_offset(gpui_kit::point(px(0.0), px(0.0)));
            }
            cx.notify();
        }))
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap(px(2.0))
                .child(div().text_sm().truncate().child(connector.name.clone()))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(format!(
                            "{} · {} 个 Task",
                            connector.connector_type.as_deref().unwrap_or("类型未知"),
                            connector.tasks.len()
                        )),
                ),
        )
        .child(
            div()
                .max_w(px(96.0))
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(state_color)
                .child(connector.state.clone()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connector_search_matches_name_type_and_state() {
        let connectors = vec![KafkaConnectConnector {
            name: "orders-sink".into(),
            connector_type: Some("sink".into()),
            state: "FAILED".into(),
            worker_id: None,
            tasks: Vec::new(),
            error: None,
        }];
        assert_eq!(matching_connectors(&connectors, "ORDERS"), vec![0]);
        assert_eq!(matching_connectors(&connectors, "sink"), vec![0]);
        assert_eq!(matching_connectors(&connectors, "failed"), vec![0]);
    }
}
