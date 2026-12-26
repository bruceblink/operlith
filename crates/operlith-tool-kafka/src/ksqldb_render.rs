use super::*;
use operlith_domain::entities::MAX_KAFKA_KSQLDB_RESULT_COLUMNS;

const KSQLDB_RESULT_PAGE_SIZE: usize = 50;
const KSQLDB_CELL_WIDTH: f32 = 176.0;
const KSQLDB_SCROLLBAR_WIDTH: f32 = 16.0;

/// Keep headerless responses visible without inventing Schema field names.
fn result_columns(result: &KafkaKsqlDbQueryResult) -> (Vec<String>, bool) {
    if !result.columns.is_empty() {
        return (result.columns.clone(), false);
    }
    let observed = result.rows.iter().map(Vec::len).max().unwrap_or(0);
    let count = observed.min(MAX_KAFKA_KSQLDB_RESULT_COLUMNS);
    (
        (1..=count).map(|index| format!("字段 {index}")).collect(),
        observed > count,
    )
}

impl KafkaView {
    fn change_ksqldb_result_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let page_count = self.ksqldb.result.as_ref().map_or(1, |result| {
            result.rows.len().div_ceil(KSQLDB_RESULT_PAGE_SIZE).max(1)
        });
        self.ksqldb.result_page = page.min(page_count - 1);
        self.ksqldb
            .scroll
            .set_offset(gpui_kit::point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub(super) fn render_ksqldb_query(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        use super::render_message_workspace::message_state_hint;
        use operlith_ui::pulse_ui::PulseStatus;

        let theme = cx.theme().clone();
        let compact = kafka_main_content_width(window) < 900.0;
        let configured = self
            .selected_config()
            .is_some_and(|config| config.ksqldb.endpoint.is_some());
        let draft_changed = self
            .ksqldb
            .submitted_sql
            .as_ref()
            .is_some_and(|sql| sql != &value(&self.ksqldb.query, cx));
        let result = if self.ksqldb.loading {
            message_state_hint(
                "kafka-ksqldb-result-loading",
                PulseStatus::Warming,
                "正在执行",
                "正在读取有界查询结果；可以取消本次查询。",
                cx,
            )
        } else if self.ksqldb.was_cancelled {
            message_state_hint(
                "kafka-ksqldb-result-cancelled",
                PulseStatus::Unavailable,
                "已取消",
                "本次查询已停止等待结果，SQL 输入已保留。",
                cx,
            )
        } else if let Some(error) = &self.ksqldb.error {
            v_flex()
                .id("kafka-ksqldb-result-error")
                .debug_selector(|| "kafka-ksqldb-result-error".into())
                .role(gpui_kit::Role::Alert)
                .w_full()
                .min_w_0()
                .min_h_0()
                .flex_none()
                .max_h(px(92.0))
                .overflow_y_scroll()
                .p(px(8.0))
                .child(
                    operlith_ui::pulse_ui::pulse_status_notice_with_label(
                        PulseStatus::Failed,
                        "查询失败",
                        error.clone(),
                        cx,
                    )
                    .flex_none()
                    .whitespace_normal(),
                )
                .into_any_element()
        } else if !configured {
            message_state_hint(
                "kafka-ksqldb-result-unconfigured",
                PulseStatus::Unavailable,
                "未配置 ksqlDB",
                "请在集群配置中保存 ksqlDB Server 地址。",
                cx,
            )
        } else if let Some(snapshot) = &self.ksqldb.result {
            self.render_ksqldb_result(snapshot, &theme, cx)
                .into_any_element()
        } else {
            message_state_hint(
                "kafka-ksqldb-result-empty",
                PulseStatus::Unavailable,
                "尚未执行查询",
                "输入 SELECT 语句后执行只读查询。",
                cx,
            )
        };
        v_flex()
            .id("kafka-ksqldb-query")
            .debug_selector(|| "kafka-ksqldb-query".into())
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .gap(px(12.0))
            .p(px(18.0))
            .child(
                v_flex()
                    .id("kafka-ksqldb-editor")
                    .debug_selector(|| "kafka-ksqldb-editor".into())
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .gap(px(10.0))
                    .child(section_heading(
                        "ksqlDB 只读查询",
                        "只接受 SELECT；行数、字段和响应正文均受限",
                        &theme,
                    ))
                    .child(
                        h_flex()
                            .id("kafka-ksqldb-query-controls")
                            .debug_selector(|| "kafka-ksqldb-query-controls".into())
                            .w_full()
                            .min_w_0()
                            .items_end()
                            .gap(px(8.0))
                            .when(compact, |row| row.flex_col().items_stretch())
                            .child(
                                field("SQL", Input::new(&self.ksqldb.query).small(), 0.0)
                                    .flex_1()
                                    .min_w_0()
                                    .debug_selector(|| "kafka-ksqldb-query-input".into()),
                            )
                            .child(
                                operlith_ui::clickable_button("kafka-ksqldb-query-run")
                                    .debug_selector(|| "kafka-ksqldb-query-run".into())
                                    .primary()
                                    .small()
                                    .icon(IconName::Search)
                                    .label("执行")
                                    .loading(self.ksqldb.loading)
                                    .disabled(
                                        !configured
                                            || self.ksqldb.loading
                                            || self.loading_runtime
                                            || self.saving
                                            || self.deleting,
                                    )
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.execute_ksqldb_query(window, cx);
                                    })),
                            )
                            .when(self.ksqldb.loading, |row| {
                                row.child(
                                    operlith_ui::clickable_button("kafka-ksqldb-query-cancel")
                                        .debug_selector(|| "kafka-ksqldb-query-cancel".into())
                                        .outline()
                                        .small()
                                        .icon(IconName::Close)
                                        .label("取消")
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.cancel_ksqldb_query(cx);
                                        })),
                                )
                            }),
                    ),
            )
            .when(draft_changed, |page| {
                page.child(
                    div()
                        .id("kafka-ksqldb-draft-changed")
                        .debug_selector(|| "kafka-ksqldb-draft-changed".into())
                        .role(gpui_kit::Role::Status)
                        .flex_none()
                        .min_w_0()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .whitespace_normal()
                        .child("SQL 已编辑；下方状态属于上一次提交的查询。"),
                )
            })
            .child(
                v_flex()
                    .id("kafka-ksqldb-result-panel")
                    .debug_selector(|| "kafka-ksqldb-result-panel".into())
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .flex_1()
                    .gap(px(8.0))
                    .border_1()
                    .border_color(theme.border)
                    .rounded(px(6.0))
                    .p(px(8.0))
                    .child(result),
            )
    }

    fn render_ksqldb_result(
        &self,
        result: &KafkaKsqlDbQueryResult,
        theme: &gpui_kit::component::Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (columns, columns_limited) = result_columns(result);
        let page_count = result.rows.len().div_ceil(KSQLDB_RESULT_PAGE_SIZE).max(1);
        let page = self.ksqldb.result_page.min(page_count - 1);
        let start = page * KSQLDB_RESULT_PAGE_SIZE;
        let end = (start + KSQLDB_RESULT_PAGE_SIZE).min(result.rows.len());
        let table_width = KSQLDB_CELL_WIDTH * columns.len() as f32 + 16.0;
        let cell = |value: String| {
            div()
                .w(px(KSQLDB_CELL_WIDTH))
                .flex_none()
                .px(px(6.0))
                .text_xs()
                .whitespace_normal()
                .child(value)
        };
        let header = h_flex()
            .w_full()
            .flex_none()
            .items_start()
            .px(px(8.0))
            .py(px(6.0))
            .bg(theme.secondary)
            .children(
                columns
                    .iter()
                    .cloned()
                    .map(|name| cell(name).text_color(theme.muted_foreground)),
            );
        let table = v_flex()
            .id("kafka-ksqldb-result-table")
            .debug_selector(|| "kafka-ksqldb-result-table".into())
            .w_full()
            .min_w(px(table_width))
            .flex_none()
            .child(header)
            .children(result.rows[start..end].iter().map(|row| {
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .items_start()
                    .px(px(8.0))
                    .py(px(6.0))
                    .border_b_1()
                    .border_color(theme.border)
                    .children((0..columns.len()).map(|index| {
                        cell(row.get(index).cloned().unwrap_or_else(|| "未返回".into()))
                    }))
            }));
        let viewport = v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        div()
                            .id("kafka-ksqldb-result-scroll")
                            .debug_selector(|| "kafka-ksqldb-result-scroll".into())
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_scroll()
                            .track_scroll(&self.ksqldb.scroll)
                            .child(table),
                    )
                    .child(
                        div()
                            .id("kafka-ksqldb-result-v-scrollbar")
                            .debug_selector(|| "kafka-ksqldb-result-v-scrollbar".into())
                            .h_full()
                            .w(px(KSQLDB_SCROLLBAR_WIDTH))
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.ksqldb.scroll)
                                    .id("kafka-ksqldb-result-v-scrollbar-control")
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            )
            .child(
                div()
                    .id("kafka-ksqldb-result-h-scrollbar")
                    .debug_selector(|| "kafka-ksqldb-result-h-scrollbar".into())
                    .w_full()
                    .h(px(KSQLDB_SCROLLBAR_WIDTH))
                    .flex_none()
                    .bg(theme.scrollbar)
                    .child(
                        Scrollbar::horizontal(&self.ksqldb.scroll)
                            .id("kafka-ksqldb-result-h-scrollbar-control")
                            .mode(ScrollbarMode::Always),
                    ),
            );

        v_flex()
            .id("kafka-ksqldb-result")
            .debug_selector(|| "kafka-ksqldb-result".into())
            .w_full()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .gap(px(6.0))
            .child(
                div()
                    .flex_none()
                    .min_w_0()
                    .text_sm()
                    .whitespace_normal()
                    .child(format!(
                        "已读取 {} 行 · {} 个字段",
                        result.rows.len(),
                        columns.len()
                    )),
            )
            .when(result.truncated || columns_limited, |panel| {
                panel.child(
                    div()
                        .id("kafka-ksqldb-result-truncated")
                        .debug_selector(|| "kafka-ksqldb-result-truncated".into())
                        .role(gpui_kit::Role::Status)
                        .flex_none()
                        .min_w_0()
                        .text_xs()
                        .text_color(theme.warning)
                        .whitespace_normal()
                        .child(if columns_limited {
                            "字段达到展示上限；当前结果不完整。"
                        } else {
                            "结果已截断；行数仅表示本次已读取数据。"
                        }),
                )
            })
            .when(
                result.query_id.is_some() || result.final_message.is_some(),
                |panel| {
                    panel.child(
                        v_flex()
                            .id("kafka-ksqldb-result-metadata")
                            .debug_selector(|| "kafka-ksqldb-result-metadata".into())
                            .flex_none()
                            .min_w_0()
                            .max_h(px(48.0))
                            .overflow_y_scroll()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .whitespace_normal()
                            .when_some(result.query_id.as_ref(), |metadata, id| {
                                metadata.child(format!("Query ID：{id}"))
                            })
                            .when_some(result.final_message.as_ref(), |metadata, message| {
                                metadata.child(message.clone())
                            }),
                    )
                },
            )
            .when(result.rows.is_empty(), |panel| {
                panel.child(
                    div()
                        .id("kafka-ksqldb-result-no-rows")
                        .debug_selector(|| "kafka-ksqldb-result-no-rows".into())
                        .role(gpui_kit::Role::Status)
                        .flex_none()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .whitespace_normal()
                        .child("本次查询未返回数据行。"),
                )
            })
            .child(viewport)
            .when(page_count > 1, |panel| {
                panel.child(
                    h_flex()
                        .id("kafka-ksqldb-result-pagination")
                        .debug_selector(|| "kafka-ksqldb-result-pagination".into())
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            operlith_ui::clickable_button("kafka-ksqldb-prev-page")
                                .debug_selector(|| "kafka-ksqldb-prev-page".into())
                                .outline()
                                .small()
                                .label("上一页")
                                .disabled(page == 0)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.change_ksqldb_result_page(page.saturating_sub(1), cx);
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .child(format!("第 {} / {page_count} 页", page + 1)),
                        )
                        .child(
                            operlith_ui::clickable_button("kafka-ksqldb-next-page")
                                .debug_selector(|| "kafka-ksqldb-next-page".into())
                                .outline()
                                .small()
                                .label("下一页")
                                .disabled(page + 1 >= page_count)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.change_ksqldb_result_page(page + 1, cx);
                                })),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headerless_results_preserve_every_observed_field_within_budget() {
        let mut result = KafkaKsqlDbQueryResult {
            columns: Vec::new(),
            rows: vec![vec!["a".into()], vec!["b".into(), "c".into(), "d".into()]],
            truncated: false,
            query_id: None,
            final_message: None,
        };
        assert_eq!(
            result_columns(&result),
            (
                vec!["字段 1".into(), "字段 2".into(), "字段 3".into()],
                false
            )
        );
        result.rows = vec![vec![String::new(); MAX_KAFKA_KSQLDB_RESULT_COLUMNS + 1]];
        let (columns, limited) = result_columns(&result);
        assert_eq!(columns.len(), MAX_KAFKA_KSQLDB_RESULT_COLUMNS);
        assert!(limited);
        result.columns = vec!["真实字段".into()];
        assert_eq!(result_columns(&result), (vec!["真实字段".into()], false));
    }
}
