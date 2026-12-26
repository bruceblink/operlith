use super::*;

/// 只保存筛选结果的源索引；query 已转为小写，分页渲染时再读取 Topic 快照。
pub(super) fn matching_topic_indices(topics: &[KafkaTopic], query: &str) -> Vec<usize> {
    topics
        .iter()
        .enumerate()
        .filter_map(|(index, topic)| {
            (query.is_empty() || topic.name.to_lowercase().contains(query)).then_some(index)
        })
        .collect()
}

impl KafkaView {
    pub(super) fn render_topics(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let viewport = window.viewport_size();
        let width = kafka_main_content_width(window);
        // Keep the two-pane layout while the main pane can still hold the
        // detail column; stack only when the sidebar leaves less than 900px.
        let compact = width < 900.0;
        let narrow = width < 700.0;
        // Give the list the larger share of the available space; the outer page
        // can still scroll when the stacked detail and management form are tall.
        let reserved_height = if self.topic_create_form_visible() {
            360.0
        } else {
            250.0
        };
        let split_max_height = (f32::from(viewport.height) - reserved_height).max(320.0);
        let compact_list_height = (f32::from(viewport.height) * 0.55).clamp(300.0, 520.0);
        let compact_detail_height = (f32::from(viewport.height) * 0.32).clamp(280.0, 360.0);
        let compact_split_height = compact_list_height + compact_detail_height + 14.0;
        let query = value(&self.topic_search, cx).to_lowercase();
        let visible_indices = matching_topic_indices(&self.topics, &query);
        let visible_count = visible_indices.len();
        let page_count = visible_count.div_ceil(self.topic_page_size);
        let current_page = self.topic_page_index.min(page_count.saturating_sub(1));
        let page_start = current_page.saturating_mul(self.topic_page_size);
        let page_end = page_start
            .saturating_add(self.topic_page_size)
            .min(visible_count);
        let selected_topic = self
            .selected_topic
            .as_ref()
            .and_then(|name| self.topics.iter().find(|topic| &topic.name == name));
        let list_summary = if self.loading_runtime {
            "正在同步 Topic 列表".to_owned()
        } else if self.topics_loaded {
            format!(
                "已读取 {} 个 Topic · 匹配 {visible_count} 个",
                self.topics.len()
            )
        } else if !self.topics.is_empty() {
            format!(
                "已有 {} 个 Topic · 匹配 {visible_count} 个",
                self.topics.len()
            )
        } else {
            "尚未取得 Topic 列表".to_owned()
        };
        let selection_filtered = selected_topic
            .is_some_and(|topic| !query.is_empty() && !topic.name.to_lowercase().contains(&query));
        let list = if self.loading_runtime {
            let table = h_flex()
                .id("kafka-topic-table")
                .debug_selector(|| "kafka-topic-table".into())
                .size_full()
                .items_stretch()
                .child(
                    v_flex()
                        .id("kafka-topic-list-content")
                        .debug_selector(|| "kafka-topic-list-content".into())
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(loading_transition(
                            skeleton_table(&theme, 7, &[None, Some(76.0), Some(28.0)]),
                            "kafka-topic-loading-transition",
                        )),
                )
                .child(
                    div()
                        .id("kafka-topic-v-scrollbar")
                        .debug_selector(|| "kafka-topic-v-scrollbar".into())
                        .h_full()
                        .w(px(KAFKA_TOPIC_SCROLLBAR_WIDTH))
                        .flex_none()
                        .bg(theme.scrollbar)
                        .child(
                            Scrollbar::vertical(&self.topic_scroll)
                                .id("kafka-topic-v-scrollbar-control")
                                .mode(ScrollbarMode::Always),
                        ),
                );
            div()
                .id("kafka-topic-list-viewport")
                .debug_selector(|| "kafka-topic-list-viewport".into())
                .relative()
                .h_full()
                .flex_1()
                .min_h_0()
                .child(table)
                .into_any_element()
        } else if visible_indices.is_empty() {
            let (selector, label, message) = if self.topics.is_empty() {
                if self.topics_loaded {
                    ("kafka-topics-empty", "空列表", "本次读取未返回 Topic。")
                } else {
                    (
                        "kafka-topics-unavailable",
                        "尚无读取结果",
                        "请刷新集群元数据以取得 Topic 列表。",
                    )
                }
            } else {
                (
                    "kafka-topics-no-match",
                    "无匹配 Topic",
                    "当前筛选未匹配已有 Topic；清除筛选可恢复列表。",
                )
            };
            super::render_message_workspace::message_state_hint(
                selector,
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                label,
                message,
                cx,
            )
        } else {
            let rows = uniform_list(
                "kafka-topic-list",
                page_end.saturating_sub(page_start),
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    range
                        .filter_map(|index| {
                            let topic_index = *visible_indices.get(page_start + index)?;
                            let topic = this.topics.get(topic_index)?.clone();
                            let selected = this.selected_topic.as_ref() == Some(&topic.name);
                            Some(
                                this.render_topic_row(topic, selected, cx)
                                    .into_any_element(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .w_full()
            .min_w_0()
            .flex_1()
            .min_h_0()
            .track_scroll(&self.topic_scroll);
            let table = h_flex()
                .id("kafka-topic-table")
                .debug_selector(|| "kafka-topic-table".into())
                .size_full()
                .items_stretch()
                .child(
                    v_flex()
                        .id("kafka-topic-list-content")
                        .debug_selector(|| "kafka-topic-list-content".into())
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(rows),
                )
                .child(
                    div()
                        .id("kafka-topic-v-scrollbar")
                        .debug_selector(|| "kafka-topic-v-scrollbar".into())
                        .h_full()
                        .w(px(KAFKA_TOPIC_SCROLLBAR_WIDTH))
                        .flex_none()
                        .bg(theme.scrollbar)
                        .child(
                            Scrollbar::vertical(&self.topic_scroll)
                                .id("kafka-topic-v-scrollbar-control")
                                .mode(ScrollbarMode::Always),
                        ),
                );
            div()
                .debug_selector(|| "kafka-topic-list-viewport".into())
                .relative()
                .h_full()
                .flex_1()
                .min_h_0()
                .child(table)
                .into_any_element()
        };
        let detail = if self.loading_runtime {
            let skeleton =
                skeleton_detail_panel(&theme, 104.0, 196.0, 5, &[None, Some(96.0), Some(76.0)]);
            v_flex()
                .id("kafka-topic-detail-loading")
                .debug_selector(|| "kafka-topic-detail-loading".into())
                .when(compact, |panel| {
                    panel
                        .w_full()
                        .h(px(compact_detail_height))
                        .flex_none()
                        .min_w_0()
                })
                .when(!compact, |panel| panel.w(px(390.0)).flex_none())
                .min_h_0()
                .child(loading_transition(
                    skeleton,
                    "kafka-topic-detail-loading-transition",
                ))
                .into_any_element()
        } else {
            selected_topic
                .map(|topic| {
                    self.render_topic_detail(topic, compact, compact_detail_height, window, cx)
                        .into_any_element()
                })
                .unwrap_or_else(|| {
                    v_flex()
                        .when(compact, |panel| {
                            panel
                                .w_full()
                                .h(px(compact_detail_height))
                                .flex_none()
                                .min_w_0()
                        })
                        .when(!compact, |panel| panel.w(px(390.0)).flex_none())
                        .min_h_0()
                        .min_w_0()
                        .child(super::render_message_workspace::message_state_hint(
                            "kafka-topic-detail-empty",
                            operlith_ui::pulse_ui::PulseStatus::Unavailable,
                            "尚无 Topic 详情",
                            if self.selected_topic.is_some() {
                                "当前快照未包含已选 Topic。"
                            } else {
                                "选择 Topic 查看 Partition。"
                            },
                            cx,
                        ))
                        .into_any_element()
                })
        };
        v_flex()
            .id("kafka-topics")
            .debug_selector(|| "kafka-topics".into())
            .size_full()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(18.0))
            .gap(px(12.0))
            .child(
                h_flex()
                    .debug_selector(|| "kafka-topic-header".into())
                    .w_full()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .when(narrow, |row| row.flex_col().items_stretch().justify_start())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .when(!narrow, |copy| copy.h_full())
                            .when(narrow, |copy| copy.w_full().flex_none())
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child("Topics"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .whitespace_normal()
                                    .debug_selector(|| "kafka-topic-list-summary".into())
                                    .child(list_summary),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(|| "kafka-topic-search".into())
                            .min_w_0()
                            .when(compact, |input| input.flex_1())
                            .when(narrow, |input| input.w_full().flex_none())
                            .when(!compact, |input| input.w(px(260.0)).flex_none())
                            .child(
                                operlith_ui::cleanable_input(
                                    &self.topic_search,
                                    "kafka-topic-search-clear",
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
                    ),
            )
            .child(self.render_topic_admin(compact, cx))
            .when(!self.loading_runtime, |page| {
                page.when_some(self.runtime_error.as_ref(), |page, error| {
                    page.child(self.render_topic_runtime_error(error, cx))
                })
            })
            .child(
                h_flex()
                    .debug_selector(|| "kafka-topic-split".into())
                    .w_full()
                    .min_h_0()
                    .when(compact, |layout| {
                        layout.flex_col().flex_none().h(px(compact_split_height))
                    })
                    .when(!compact, |layout| {
                        layout
                            .flex_1()
                            .max_h(px(split_max_height))
                            .h(px(split_max_height))
                    })
                    .items_stretch()
                    .gap(px(14.0))
                    .child(
                        operlith_ui::workbench_panel(cx)
                            .debug_selector(|| "kafka-topic-list-panel".into())
                            .p_0()
                            .when(compact, |panel| {
                                panel.h(px(compact_list_height)).flex_none()
                            })
                            .when(!compact, |panel| panel.w_auto().h_full().flex_1())
                            .when(selection_filtered, |panel| {
                                panel.child(
                                    div()
                                        .id("kafka-topic-selection-filtered")
                                        .debug_selector(|| "kafka-topic-selection-filtered".into())
                                        .role(gpui_kit::Role::Status)
                                        .w_full()
                                        .min_w_0()
                                        .flex_none()
                                        .p(px(8.0))
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .whitespace_normal()
                                        .child("已选 Topic 不匹配筛选；保留右侧或下方详情。"),
                                )
                            })
                            .child(list)
                            .when(page_count > 0, |panel| {
                                panel.child(self.render_topic_pagination(
                                    visible_count,
                                    current_page,
                                    page_count,
                                    cx,
                                ))
                            }),
                    )
                    .child(detail),
            )
    }

    fn render_topic_runtime_error(&self, error: &str, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .id("kafka-topic-runtime-error")
            .debug_selector(|| "kafka-topic-runtime-error".into())
            .w_full()
            .min_w_0()
            .flex_none()
            .items_start()
            .gap(px(8.0))
            .child(
                v_flex()
                    .id("kafka-topic-runtime-error-scroll")
                    .debug_selector(|| "kafka-topic-runtime-error-scroll".into())
                    .flex_1()
                    .min_w_0()
                    .max_h(px(92.0))
                    .overflow_y_scroll()
                    .child(
                        operlith_ui::pulse_ui::pulse_status_notice_with_label(
                            operlith_ui::pulse_ui::PulseStatus::Failed,
                            "集群运行诊断",
                            error.to_owned(),
                            cx,
                        )
                        .id("kafka-topic-runtime-error-notice")
                        .role(gpui_kit::Role::Alert)
                        .aria_label(error.to_owned())
                        .flex_none()
                        .whitespace_normal(),
                    ),
            )
            .child(
                operlith_ui::clickable_button("kafka-topic-retry")
                    .debug_selector(|| "kafka-topic-retry".into())
                    .outline()
                    .small()
                    .label("刷新")
                    .disabled(
                        self.loading_runtime
                            || self.selected_cluster_id.is_none()
                            || self.profile_action_blocked(),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.retry_runtime(window, cx);
                    })),
            )
    }

    /// Reset Topic pagination and the list viewport when the cluster or filter changes.
    pub(super) fn reset_topic_paging(&mut self) {
        self.topic_page_index = 0;
        self.topic_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
    }

    /// Switch the already loaded Topic snapshot to a bounded page.
    fn set_topic_page(&mut self, page_index: usize, cx: &mut Context<Self>) {
        if page_index == self.topic_page_index {
            return;
        }
        self.topic_page_index = page_index;
        self.topic_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
        cx.notify();
    }

    /// Render pagination for the filtered Topic snapshot without changing Broker state.
    fn render_topic_pagination(
        &self,
        total_topics: usize,
        current_page: usize,
        page_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let previous_page = current_page.saturating_sub(1);
        let next_page = current_page.saturating_add(1);
        h_flex()
            .id("kafka-topic-pagination")
            .debug_selector(|| "kafka-topic-pagination".into())
            .w_full()
            .h(px(38.0))
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .px(px(10.0))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.background)
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(format!("共 {total_topics} 个 Topic"))
            .child(div().flex_1().min_w_0())
            .child(
                operlith_ui::clickable_button("kafka-topic-page-previous")
                    .debug_selector(|| "kafka-topic-page-previous".into())
                    .ghost()
                    .small()
                    .icon(IconName::ChevronLeft)
                    .tooltip("上一页")
                    .disabled(current_page == 0)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_topic_page(previous_page, cx);
                    })),
            )
            .child(
                div()
                    .id("kafka-topic-page-indicator")
                    .debug_selector(|| "kafka-topic-page-indicator".into())
                    .flex_none()
                    .child(format!("第 {} / {} 页", current_page + 1, page_count)),
            )
            .child(
                operlith_ui::clickable_button("kafka-topic-page-next")
                    .debug_selector(|| "kafka-topic-page-next".into())
                    .ghost()
                    .small()
                    .icon(IconName::ChevronRight)
                    .tooltip("下一页")
                    .disabled(current_page.saturating_add(1) >= page_count)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_topic_page(next_page, cx);
                    })),
            )
    }

    pub(super) fn render_topic_row(
        &self,
        topic: KafkaTopic,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let name = topic.name.clone();
        let debug_name = name.clone();
        let copy_debug_name = debug_name.clone();
        let name_for_copy = name.clone();
        h_flex()
            .id(SharedString::from(format!("kafka-topic-row-{name}")))
            .debug_selector(move || format!("kafka-topic-row-{debug_name}"))
            .w_full()
            .items_center()
            .justify_between()
            .px(px(14.0))
            .py(px(11.0))
            .border_b_1()
            .border_color(theme.border)
            .when(selected, |row| row.bg(theme.accent.opacity(0.1)))
            .when(!selected, |row| {
                row.hover(|row| row.bg(theme.muted.opacity(0.5)))
            })
            .cursor_pointer()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                // Ctrl/Command + double-click copies the stable Topic name without changing selection.
                if operlith_ui::has_primary_modifier(event) {
                    if operlith_ui::is_primary_modifier_double_click(event) {
                        operlith_ui::copy_text_with_notification(name.clone(), window, cx);
                    }
                    return;
                }
                this.select_topic(name.clone(), window, cx);
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(div().text_sm().truncate().child(topic.name))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(
                        if topic.internal {
                            "内部 Topic"
                        } else {
                            "用户 Topic"
                        },
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} P", topic.partitions.len())),
            )
            .child(
                operlith_ui::clickable_button(SharedString::from(format!(
                    "kafka-topic-copy-{copy_debug_name}"
                )))
                .debug_selector(move || format!("kafka-topic-copy-{copy_debug_name}"))
                .ghost()
                .xsmall()
                .icon(IconName::Copy)
                .tooltip("复制 Topic 名称")
                .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                    operlith_ui::copy_text_with_notification(name_for_copy.clone(), window, cx);
                })),
            )
    }
}
