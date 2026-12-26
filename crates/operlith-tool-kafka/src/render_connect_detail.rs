use super::*;

// Bound rendering independently of the validated service snapshot.
const MAX_VISIBLE_CONNECT_TASKS: usize = 200;

impl KafkaView {
    pub(super) fn render_connect_detail(
        &self,
        selected_index: Option<usize>,
        theme: &gpui_kit::component::Theme,
        cx: &App,
    ) -> impl IntoElement {
        let panel = operlith_ui::workbench_panel(cx)
            .id("kafka-connect-detail")
            .debug_selector(|| "kafka-connect-detail".into())
            .w_auto()
            .flex_1()
            .p_0();
        let Some(connector) = selected_index.and_then(|index| self.connect_connectors.get(index))
        else {
            return panel.child(
                div()
                    .p(px(12.0))
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .whitespace_normal()
                    .child("选择连接器查看已读取的状态和 Task。"),
            );
        };
        let failed = connector
            .tasks
            .iter()
            .filter(|task| task.state == "FAILED")
            .count();
        let mut content = v_flex()
            .id("kafka-connect-detail-scroll")
            .debug_selector(|| "kafka-connect-detail-scroll".into())
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .track_scroll(&self.connect_detail_scroll)
            .p(px(12.0))
            .gap(px(10.0))
            .child(connect_detail_field("名称", &connector.name, theme))
            .child(connect_detail_field(
                "类型",
                connector.connector_type.as_deref().unwrap_or("未知"),
                theme,
            ))
            .child(connect_detail_field("连接器状态", &connector.state, theme))
            .child(connect_detail_field(
                "Worker",
                connector.worker_id.as_deref().unwrap_or("未知"),
                theme,
            ))
            .when_some(connector.error.as_ref(), |content, error| {
                content.child(
                    div()
                        .id("kafka-connect-connector-error")
                        .debug_selector(|| "kafka-connect-connector-error".into())
                        .role(gpui_kit::Role::Alert)
                        .min_w_0()
                        .flex_none()
                        .whitespace_normal()
                        .text_xs()
                        .text_color(theme.danger)
                        .child(error.clone()),
                )
            })
            .child(section_heading(
                "Task 状态",
                format!("已读取 {} 个 · FAILED {failed} 个", connector.tasks.len()),
                theme,
            ));
        if connector.tasks.is_empty() {
            content = content.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .whitespace_normal()
                    .child("本次快照未返回 Task；不能据此判断实际任务数量。"),
            );
        }
        if connector.tasks.len() > MAX_VISIBLE_CONNECT_TASKS {
            content = content.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .whitespace_normal()
                    .child(format!(
                        "仅展示前 {} 个 Task，统计覆盖全部已读取 Task。",
                        MAX_VISIBLE_CONNECT_TASKS
                    )),
            );
        }
        for (index, task) in connector
            .tasks
            .iter()
            .take(MAX_VISIBLE_CONNECT_TASKS)
            .enumerate()
        {
            content = content.child(
                operlith_ui::workbench_panel(cx)
                    .id(SharedString::from(format!("kafka-connect-task-{index}")))
                    .debug_selector(move || format!("kafka-connect-task-{index}"))
                    .flex_none()
                    .gap(px(4.0))
                    .p(px(8.0))
                    .child(div().text_sm().child(format!("Task {}", task.id)))
                    .child(connect_detail_field("状态", &task.state, theme))
                    .child(connect_detail_field(
                        "Worker",
                        task.worker_id.as_deref().unwrap_or("未知"),
                        theme,
                    ))
                    .when_some(task.trace.as_ref(), |row, trace| {
                        row.child(
                            div()
                                .id(SharedString::from(format!(
                                    "kafka-connect-task-trace-{index}"
                                )))
                                .debug_selector(move || format!("kafka-connect-task-trace-{index}"))
                                .min_w_0()
                                .whitespace_normal()
                                .text_xs()
                                .text_color(theme.danger)
                                .child(trace.clone()),
                        )
                    }),
            );
        }
        panel
            .child(
                div()
                    .flex_none()
                    .p(px(8.0))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(section_heading("连接器详情", "只读状态快照", theme)),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .items_stretch()
                    .child(content)
                    .child(
                        div()
                            .id("kafka-connect-detail-v-scrollbar")
                            .debug_selector(|| "kafka-connect-detail-v-scrollbar".into())
                            .h_full()
                            .w(px(KAFKA_SCHEMA_SUBJECT_SCROLLBAR_WIDTH))
                            .flex_none()
                            .bg(theme.scrollbar)
                            .child(
                                Scrollbar::vertical(&self.connect_detail_scroll)
                                    .id("kafka-connect-detail-v-scrollbar-control")
                                    .mode(ScrollbarMode::Always),
                            ),
                    ),
            )
    }
}

fn connect_detail_field(
    label: &'static str,
    value: &str,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    v_flex()
        .min_w_0()
        .flex_none()
        .gap(px(2.0))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(div().text_sm().whitespace_normal().child(value.to_owned()))
}
