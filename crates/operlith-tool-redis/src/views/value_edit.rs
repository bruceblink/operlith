//! String key 的值全量替换弹窗（SET key value）

use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme, Disableable as _, Sizable as _,
    button::ButtonVariants as _,
    h_flex,
    input::{Textarea, TextareaState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    ClickEvent, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement,
    Render, Styled, Window, div, prelude::*, px,
};
use operlith_app::RedisService;
use operlith_domain::entities::{ConnectionConfig, MAX_REDIS_COMMAND_ARG_BYTES};
use tracing::{error, info};

#[derive(Debug, Clone)]
pub enum ValueEditEvent {
    /// 保存成功
    Saved,
    Cancelled,
}

#[derive(Debug, Clone)]
enum SubmitState {
    Idle,
    Submitting,
    Failed(String),
}

pub struct ValueEditForm {
    service: Arc<RedisService>,
    config: ConnectionConfig,
    db: u8,
    key: String,
    value_input: Entity<TextareaState>,
    state: SubmitState,
}

impl EventEmitter<ValueEditEvent> for ValueEditForm {}

impl ValueEditForm {
    pub fn is_submitting(&self) -> bool {
        matches!(self.state, SubmitState::Submitting)
    }

    pub fn new(
        service: Arc<RedisService>,
        config: ConnectionConfig,
        db: u8,
        key: String,
        initial_value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value_input = cx.new(|cx| TextareaState::new(window, cx).default_value(initial_value));
        operlith_ui::enforce_textarea_input_byte_limit(
            &value_input,
            MAX_REDIS_COMMAND_ARG_BYTES,
            window,
            cx,
            |this, _, cx| {
                this.state = SubmitState::Failed(format!(
                    "字符串值最多保留 {} MiB，超出部分已截断",
                    MAX_REDIS_COMMAND_ARG_BYTES / 1024 / 1024
                ));
                cx.notify();
            },
        )
        .detach();
        Self {
            service,
            config,
            db,
            key,
            value_input,
            state: SubmitState::Idle,
        }
    }

    fn handle_save(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, SubmitState::Submitting) {
            return;
        }
        let value = self.value_input.read(cx).value().to_string();
        self.state = SubmitState::Submitting;
        cx.notify();

        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let key = self.key.clone();
        let argv = vec!["SET".to_string(), key.clone(), value];
        cx.spawn(async move |this, cx| {
            let result = svc.execute_command(&config, db, argv).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(_) => {
                    info!(
                        operation = "redis_string_value_save",
                        connection_id = %config.id,
                        db,
                        key_bytes = key.len(),
                        "string value saved"
                    );
                    cx.emit(ValueEditEvent::Saved);
                }
                Err(e) => {
                    error!(
                        operation = "redis_string_value_save",
                        connection_id = %config.id,
                        db,
                        key_bytes = key.len(),
                        error = %e,
                        "save string value failed"
                    );
                    this.state = SubmitState::Failed(e.write_hint("保存失败"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn handle_cancel(&mut self, cx: &mut Context<Self>) {
        cx.emit(ValueEditEvent::Cancelled);
    }
}

impl Render for ValueEditForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted_fg = theme.muted_foreground;
        let border = theme.border;
        let danger = theme.danger;
        let input_height = (window.viewport_size().height - px(220.0)).clamp(px(72.0), px(420.0));

        let err = match &self.state {
            SubmitState::Idle | SubmitState::Submitting => None,
            SubmitState::Failed(s) => Some(s.clone()),
        };
        let submitting = matches!(self.state, SubmitState::Submitting);

        v_flex()
            .w_full()
            .h_full()
            .min_h_0()
            .child(
                div()
                    .debug_selector(|| "redis-value-edit-fields-scroll".into())
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex().size_full().overflow_y_scrollbar().child(
                            v_flex()
                                .w_full()
                                .gap(px(14.0))
                                .pt(px(4.0))
                                .pb(px(4.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted_fg)
                                        .child(format!("Key: {}", self.key)),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(muted_fg)
                                                .child("新值"),
                                        )
                                        .child(
                                            div()
                                                .debug_selector(|| {
                                                    "redis-value-edit-textarea".into()
                                                })
                                                .w_full()
                                                .child(
                                                    Textarea::new(&self.value_input)
                                                        .h(input_height)
                                                        .disabled(submitting),
                                                ),
                                        ),
                                ),
                        ),
                    ),
            )
            .child(div().h(px(1.0)).flex_none().bg(border).my(px(2.0)))
            .child(
                h_flex()
                    .debug_selector(|| "redis-value-edit-footer".into())
                    .w_full()
                    .flex_none()
                    .gap(px(8.0))
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(danger)
                            .child(err.unwrap_or_default()),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.0))
                            .flex_none()
                            .child(
                                operlith_ui::clickable_button("ve-cancel")
                                    .ghost()
                                    .small()
                                    .label("取消")
                                    .disabled(submitting)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.handle_cancel(cx);
                                    })),
                            )
                            .child(
                                operlith_ui::clickable_button("ve-save")
                                    .primary()
                                    .small()
                                    .label(if submitting { "保存中…" } else { "保存" })
                                    .disabled(submitting)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        if !matches!(this.state, SubmitState::Submitting) {
                                            this.handle_save(cx);
                                        }
                                    })),
                            ),
                    ),
            )
    }
}
