//! Separate the read, live-consume and produce surfaces without changing their tasks.

use super::*;
use gpui_kit::{AnyElement, Role};
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_notice_with_label};

impl KafkaView {
    pub(super) fn render_messages(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let border = cx.theme().border;
        let secondary = cx.theme().secondary;
        let context = h_flex()
            .id("kafka-topic-message-context")
            .debug_selector(|| "kafka-topic-message-context".into())
            .w_full()
            .min_w_0()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(6.0))
            .child(
                operlith_ui::clickable_button("kafka-back-to-topics")
                    .debug_selector(|| "kafka-back-to-topics".into())
                    .ghost()
                    .small()
                    .label("返回 Topics")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.navigate_to_section(KafkaSection::Topics, window, cx);
                    })),
            )
            .when_some(self.selected_topic.clone(), |row, topic| {
                row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .whitespace_normal()
                        .child(topic),
                )
            });
        let modes = h_flex()
            .id("kafka-message-mode-bar")
            .debug_selector(|| "kafka-message-mode-bar".into())
            .w_full()
            .min_w_0()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .px(px(12.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(border)
            .bg(secondary)
            .children(KafkaMessageMode::ALL.into_iter().map(|mode| {
                let selected = self.message_mode == mode;
                let active = match mode {
                    KafkaMessageMode::Browse => self.loading_messages,
                    KafkaMessageMode::Live => self.message_tail_running,
                    KafkaMessageMode::Produce => self.producing,
                };
                let label = if active {
                    format!("{} · 进行中", mode.label())
                } else {
                    mode.label().to_string()
                };
                operlith_ui::clickable_button(mode.selector())
                    .debug_selector(move || mode.selector().into())
                    .small()
                    .label(label)
                    .when(selected, |button| button.primary())
                    .when(!selected, |button| button.ghost())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.message_mode = mode;
                        cx.notify();
                    }))
            }))
            .when(
                self.loading_messages && self.message_mode != KafkaMessageMode::Browse,
                |bar| {
                    bar.child(
                        operlith_ui::clickable_button("kafka-mode-cancel-read")
                            .debug_selector(|| "kafka-mode-cancel-read".into())
                            .outline()
                            .small()
                            .label("取消读取")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.cancel_message_read(cx);
                            })),
                    )
                },
            )
            .when(
                self.message_tail_running && self.message_mode != KafkaMessageMode::Live,
                |bar| {
                    bar.child(
                        operlith_ui::clickable_button("kafka-mode-stop-tail")
                            .debug_selector(|| "kafka-mode-stop-tail".into())
                            .outline()
                            .small()
                            .label("停止实时")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.stop_message_tail(cx);
                            })),
                    )
                },
            );
        let body = match self.message_mode {
            KafkaMessageMode::Browse => self.render_message_history(window, cx).into_any_element(),
            KafkaMessageMode::Live => self.render_live_workspace(window, cx).into_any_element(),
            KafkaMessageMode::Produce => v_flex()
                .id("kafka-produce-workspace")
                .debug_selector(|| "kafka-produce-workspace".into())
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(14.0))
                .child(self.render_message_producer(window, cx))
                .into_any_element(),
        };
        v_flex()
            .id("kafka-messages")
            .debug_selector(|| "kafka-messages".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(context)
            .child(modes)
            .child(body)
    }

    fn render_live_workspace(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let compact = kafka_main_content_width(window) < 760.0;
        v_flex()
            .id("kafka-live-workspace")
            .debug_selector(|| "kafka-live-workspace".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(14.0))
            .gap(px(10.0))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .flex_wrap()
                    .items_end()
                    .gap(px(8.0))
                    .when(compact, |row| row.flex_col().items_stretch())
                    .child(
                        field(
                            "Topic",
                            Input::new(&self.topic_input)
                                .small()
                                .disabled(self.selected_topic.is_some()),
                            if compact { 0.0 } else { 280.0 },
                        )
                        .debug_selector(|| "kafka-live-topic-field".into()),
                    )
                    .child(
                        field(
                            "Partition",
                            Input::new(&self.partition_input).small(),
                            if compact { 0.0 } else { 180.0 },
                        )
                        .debug_selector(|| "kafka-live-partition-field".into()),
                    ),
            )
            .child(self.render_message_tail_controls(window, cx))
            .child(self.render_message_tail_panel(window, cx))
    }
}

/// State notices never claim a bounded or not-yet-run read is a complete scan.
pub(super) fn message_state_hint(
    selector: &'static str,
    status: PulseStatus,
    label: &'static str,
    message: &'static str,
    cx: &App,
) -> AnyElement {
    v_flex()
        .id(selector)
        .debug_selector(move || selector.into())
        .flex_1()
        .min_w_0()
        .min_h_0()
        .p(px(8.0))
        .overflow_y_scroll()
        .child(
            pulse_status_notice_with_label(status, label, message, cx)
                .id("kafka-message-state-notice")
                .role(Role::Status)
                .aria_label(format!("{label}：{message}"))
                .flex_none()
                .whitespace_normal(),
        )
        .into_any_element()
}
