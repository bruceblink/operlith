impl KafkaView {
    pub(super) fn render_message_history(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let compact = f32::from(window.viewport_size().width) < 1280.0;
        // Stacked results and short desktop windows need an outer scroll
        // surface so expanded filters cannot consume the entire result height.
        let stacked_root = compact || f32::from(window.viewport_size().height) < 720.0;
        let page = self.message_page.as_ref();
        let page_count = self.message_page_count();
        let current_page = self.message_page_index.min(page_count.saturating_sub(1));
        let selected_record = page.and_then(|page| {
            self.selected_message
                .and_then(|index| page.records.get(index))
        });
        let rows = if self.loading_messages {
            let table_content = v_flex()
                .w_full()
                .min_w(px(MESSAGE_TABLE_MIN_WIDTH))
                .h_full()
                .child(message_table_header(&theme))
                .child(skeleton_table(
                    &theme,
                    8,
                    &[
                        Some(56.0),
                        Some(90.0),
                        Some(150.0),
                        Some(100.0),
                        None,
                        Some(70.0),
                    ],
                ));
            let table = div()
                .id("kafka-message-table")
                .debug_selector(|| "kafka-message-table".into())
                .relative()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(
                    div()
                        .id("kafka-message-h-scroll")
                        .debug_selector(|| "kafka-message-h-scroll".into())
                        .size_full()
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .track_scroll(&self.message_horizontal_scroll)
                        .child(loading_transition(
                            table_content,
                            "kafka-message-loading-transition",
                        )),
                )
                .child(
                    div()
                        .id("kafka-message-v-scrollbar")
                        .debug_selector(|| "kafka-message-v-scrollbar".into())
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(px(16.0))
                        .bg(theme.scrollbar)
                        .child(
                            Scrollbar::vertical(&self.message_scroll)
                                .id("kafka-message-v-scrollbar-control")
                                .mode(ScrollbarMode::Always),
                        ),
                );
            let horizontal_scrollbar = div()
                .id("kafka-message-h-scrollbar")
                .debug_selector(|| "kafka-message-h-scrollbar".into())
                .flex_none()
                .w_full()
                .h(px(16.0))
                .relative()
                .bg(theme.scrollbar)
                .child(
                    Scrollbar::horizontal(&self.message_horizontal_scroll)
                        .id("kafka-message-h-scrollbar-control")
                        .scroll_size(gpui_kit::size(px(MESSAGE_TABLE_MIN_WIDTH), px(16.0)))
                        .mode(ScrollbarMode::Always),
                );
            v_flex()
                .id("kafka-message-loading")
                .debug_selector(|| "kafka-message-loading".into())
                .role(gpui_kit::Role::Status)
                .aria_label("正在读取历史消息")
                .flex_1()
                .min_h_0()
                .child(table)
                .child(horizontal_scrollbar)
                .into_any_element()
        } else if let Some(page) = page {
            if page.records.is_empty() {
                super::render_message_workspace::message_state_hint(
                    "kafka-history-empty",
                    operlith_ui::pulse_ui::PulseStatus::Unavailable,
                    "无匹配消息",
                    if page.truncated {
                        "已达到扫描预算，当前扫描未返回匹配消息。"
                    } else {
                        "本次扫描未返回匹配消息。"
                    },
                    cx,
                )
            } else {
                let page_start = current_page.saturating_mul(self.message_page_size);
                let page_end = page_start
                    .saturating_add(self.message_page_size)
                    .min(page.records.len());
                let page_len = page_end.saturating_sub(page_start);
                let header = message_table_header(&theme);
                let body = uniform_list(
                    "kafka-message-list",
                    page_len,
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        range
                            .filter_map(|index| {
                                let record_index = page_start.saturating_add(index);
                                let record = this
                                    .message_page
                                    .as_ref()?
                                    .records
                                    .get(record_index)?
                                    .clone();
                                let selected = this.selected_message == Some(record_index);
                                Some(
                                    this.render_message_row(record_index, record, selected, cx)
                                        .into_any_element(),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.message_scroll)
                .w_full()
                .h_full()
                .min_w(px(MESSAGE_TABLE_MIN_WIDTH))
                .flex_1();
                let table_content = v_flex()
                    .w_full()
                    .min_w(px(MESSAGE_TABLE_MIN_WIDTH))
                    .h_full()
                    .child(header)
                    .child(body);
                let table = div()
                    .id("kafka-message-table")
                    .debug_selector(|| "kafka-message-table".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        div()
                            .id("kafka-message-h-scroll")
                            .debug_selector(|| "kafka-message-h-scroll".into())
                            .size_full()
                            .overflow_x_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(&self.message_horizontal_scroll)
                            .child(table_content),
                    )
                    .child(
                        div()
                            .id("kafka-message-v-scrollbar")
                            .debug_selector(|| "kafka-message-v-scrollbar".into())
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(px(16.0))
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.message_scroll)
                                    .id("kafka-message-v-scrollbar-control")
                                    .mode(ScrollbarMode::Always),
                            ),
                    );
                let horizontal_scrollbar = div()
                    .id("kafka-message-h-scrollbar")
                    .debug_selector(|| "kafka-message-h-scrollbar".into())
                    .flex_none()
                    .w_full()
                    .h(px(16.0))
                    .relative()
                    .bg(theme.scrollbar)
                    .child(
                        Scrollbar::horizontal(&self.message_horizontal_scroll)
                            .id("kafka-message-h-scrollbar-control")
                            .scroll_size(gpui_kit::size(px(MESSAGE_TABLE_MIN_WIDTH), px(16.0)))
                            .mode(ScrollbarMode::Always),
                    );
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .child(table)
                    .child(horizontal_scrollbar)
                    .into_any_element()
            }
        } else {
            super::render_message_workspace::message_state_hint(
                "kafka-history-not-read",
                operlith_ui::pulse_ui::PulseStatus::Unavailable,
                "尚无读取结果",
                "设置 Topic、Partition 和范围后读取消息。",
                cx,
            )
        };
        let detail = if self.loading_messages {
            let skeleton = skeleton_detail_panel(&theme, 118.0, 210.0, 6, &[None, Some(128.0)]);
            v_flex()
                .id("kafka-message-detail-loading")
                .debug_selector(|| "kafka-message-detail-loading".into())
                .when(compact, |view| view.w_full().flex_1().min_w_0())
                .when(!compact, |view| view.w(px(360.0)).flex_none())
                .min_h_0()
                .child(loading_transition(
                    skeleton,
                    "kafka-message-detail-loading-transition",
                ))
                .into_any_element()
        } else {
            selected_record
                .map(|record| {
                    self.render_message_detail(record, compact, cx)
                        .into_any_element()
                })
                .unwrap_or_else(|| {
                    v_flex()
                        .when(compact, |view| view.w_full().flex_1().min_w_0())
                        .when(!compact, |view| view.w(px(360.0)).flex_none())
                        .min_h_0()
                        .min_w_0()
                        .child(super::render_message_workspace::message_state_hint(
                            "kafka-history-detail-empty",
                            operlith_ui::pulse_ui::PulseStatus::Unavailable,
                            "尚未选择",
                            "选择一条消息查看完整预览。",
                            cx,
                        ))
                        .into_any_element()
                })
        };
        let pagination = page.map(|page| {
            self.render_message_pagination(page.records.len(), current_page, page_count, cx)
        });
        v_flex()
            .id("kafka-message-history")
            .debug_selector(|| "kafka-message-history".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .when(stacked_root, |page| {
                page.overflow_y_scroll()
                    .track_scroll(&self.message_page_scroll)
            })
            .p(px(14.0))
            .gap(px(10.0))
            .child(self.render_message_controls(window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .when(compact, |row| row.flex_col())
                    .when(stacked_root, |row| {
                        row.flex_none().h(px(COMPACT_MESSAGE_RESULTS_HEIGHT))
                    })
                    .gap(px(14.0))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .border_1()
                            .border_color(theme.border.opacity(0.82))
                            .rounded(theme.radius)
                            .bg(theme.secondary)
                            .shadow_sm()
                            .when(stacked_root, |panel| panel.min_h(px(260.0)))
                            .child(rows)
                            .when_some(pagination, |panel, pagination| panel.child(pagination)),
                    )
                    .child(detail),
            )
    }
}
