use super::*;
use operlith_ui::pulse_ui::{PulseStatus, pulse_status_badge_with_label};

impl KafkaView {
    pub(super) fn topic_create_form_visible(&self) -> bool {
        self.topic_create_expanded && self.read_only.allows_admin()
    }

    /// Keep the create draft outside the browsing surface until explicitly expanded.
    pub(super) fn render_topic_admin(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let expanded = self.topic_create_form_visible();
        let admin_disabled = self.admin_write_blocked();
        let (status, label) = if self.topic_operation {
            (PulseStatus::Warming, "操作进行中")
        } else if self.read_only.allows_admin() {
            (PulseStatus::Warming, "管理模式")
        } else {
            (PulseStatus::Unavailable, "只读")
        };
        operlith_ui::workbench_panel(cx)
            .id("kafka-topic-admin")
            .debug_selector(|| "kafka-topic-admin".into())
            .flex_none()
            .gap(px(8.0))
            .p(px(10.0))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child("Topic 管理"),
                    )
                    .child(pulse_status_badge_with_label(status, label, cx))
                    .child(div().flex_1().min_w_0())
                    .child(
                        operlith_ui::clickable_button("kafka-topic-create-toggle")
                            .debug_selector(|| "kafka-topic-create-toggle".into())
                            .outline()
                            .small()
                            .icon(if expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::Plus
                            })
                            .label(if expanded {
                                "收起表单"
                            } else {
                                "新建 Topic"
                            })
                            .disabled(!expanded && admin_disabled)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.topic_create_expanded = !this.topic_create_form_visible();
                                cx.notify();
                            })),
                    ),
            )
            .when(expanded, |panel| {
                panel.child(
                    v_flex()
                        .id("kafka-topic-create-form")
                        .debug_selector(|| "kafka-topic-create-form".into())
                        .w_full()
                        .min_w_0()
                        .gap(px(8.0))
                        .child(field(
                            "新建 Topic",
                            Input::new(&self.topic_create_name).small(),
                            0.0,
                        ))
                        .child(
                            h_flex()
                                .w_full()
                                .min_w_0()
                                .when(compact, |row| row.flex_col().items_stretch())
                                .when(!compact, |row| row.items_end())
                                .gap(px(10.0))
                                .child(field(
                                    "初始 Partition 数量",
                                    Input::new(&self.topic_create_partitions).small(),
                                    if compact { 0.0 } else { 150.0 },
                                ))
                                .child(field(
                                    "副本因子",
                                    Input::new(&self.topic_create_replication_factor).small(),
                                    if compact { 0.0 } else { 120.0 },
                                ))
                                .child(
                                    operlith_ui::clickable_button("kafka-topic-create")
                                        .debug_selector(|| "kafka-topic-create".into())
                                        .primary()
                                        .small()
                                        .icon(IconName::Plus)
                                        .label("创建 Topic")
                                        .when(compact, |button| button.w_full())
                                        .disabled(admin_disabled)
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.begin_create_topic(window, cx);
                                            },
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .whitespace_normal()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "提交前必须确认；单次上限：{} 个 Partition、{} 个副本",
                                    MAX_KAFKA_PARTITIONS, MAX_KAFKA_REPLICAS
                                )),
                        ),
                )
            })
    }
}
