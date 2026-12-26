//! List 元素新增：复用 LinesEditor(List)，按 push_dir 发 LPUSH / RPUSH

use std::sync::Arc;

use gpui_kit::component::{ActiveTheme, scroll::ScrollableElement as _, v_flex};
use gpui_kit::{
    ClickEvent, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement,
    Render, Styled, Window, div, prelude::*, px,
};
use operlith_app::RedisService;
use operlith_domain::entities::ConnectionConfig;
use tracing::{error, info};

use crate::views::form_shell::{SubmitState, form_footer};
use crate::views::lines_editor::{LinesEditor, LinesKind, PushDir};

#[derive(Debug, Clone)]
pub enum ListElementFormEvent {
    Saved,
    Cancelled,
}

pub struct ListElementForm {
    service: Arc<RedisService>,
    config: ConnectionConfig,
    db: u8,
    key: String,
    editor: Entity<LinesEditor>,
    state: SubmitState,
}

impl EventEmitter<ListElementFormEvent> for ListElementForm {}

impl ListElementForm {
    pub fn is_submitting(&self) -> bool {
        self.state.is_submitting()
    }

    pub fn new(
        service: Arc<RedisService>,
        config: ConnectionConfig,
        db: u8,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| LinesEditor::new(LinesKind::List, window, cx));
        Self {
            service,
            config,
            db,
            key,
            editor,
            state: SubmitState::Idle,
        }
    }

    fn handle_save(&mut self, cx: &mut Context<Self>) {
        if self.state.is_submitting() {
            return;
        }
        let editor_ref = self.editor.read(cx);
        let elems = match editor_ref.collect(cx) {
            Ok(elements) => elements,
            Err(error) => {
                self.state = SubmitState::Failed(error);
                cx.notify();
                return;
            }
        };
        let cmd = match editor_ref.push_dir() {
            PushDir::Tail => "RPUSH",
            PushDir::Head => "LPUSH",
        };
        if elems.is_empty() {
            self.state = SubmitState::Failed("至少填写 1 个元素".into());
            cx.notify();
            return;
        }

        self.editor
            .update(cx, |editor, cx| editor.set_disabled(true, cx));
        self.state = SubmitState::Submitting;
        cx.notify();
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let key = self.key.clone();
        let key_bytes = key.len();
        let mut argv = vec![cmd.to_string(), key];
        let element_count = elems.len();
        argv.extend(elems);
        cx.spawn(async move |this, cx| {
            let result = svc.execute_command(&config, db, argv).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(_) => {
                    info!(
                        operation = "redis_list_push",
                        connection_id = %config.id,
                        db,
                        key_bytes,
                        command = cmd,
                        element_count,
                        "list elements added"
                    );
                    cx.emit(ListElementFormEvent::Saved);
                }
                Err(e) => {
                    this.editor
                        .update(cx, |editor, cx| editor.set_disabled(false, cx));
                    error!(
                        operation = "redis_list_push",
                        connection_id = %config.id,
                        db,
                        key_bytes,
                        command = cmd,
                        element_count,
                        error = %e,
                        "add list elements failed"
                    );
                    this.state = SubmitState::Failed(e.write_hint("写入失败"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn handle_cancel(&mut self, cx: &mut Context<Self>) {
        cx.emit(ListElementFormEvent::Cancelled);
    }
}

impl Render for ListElementForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted_fg = theme.muted_foreground;
        let border = theme.border;

        v_flex()
            .w_full()
            .h_full()
            .min_h_0()
            .child(
                div()
                    .debug_selector(|| "redis-list-fields-scroll".into())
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
                                .child(self.editor.clone()),
                        ),
                    ),
            )
            .child(div().h(px(1.0)).flex_none().bg(border).my(px(2.0)))
            .child(
                div()
                    .debug_selector(|| "redis-list-footer".into())
                    .flex_none()
                    .child(form_footer(
                        "le",
                        "保存",
                        &self.state,
                        |this, _: &ClickEvent, _, cx| this.handle_cancel(cx),
                        |this, _: &ClickEvent, _, cx| {
                            if !this.state.is_submitting() {
                                this.handle_save(cx);
                            }
                        },
                        cx,
                    )),
            )
    }
}
