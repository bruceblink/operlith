//! Redis 编辑弹窗与危险操作确认。

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{
    App, AppContext as _, Context, InteractiveElement as _, ParentElement, SharedString, Styled,
    Window, px,
};
use tracing::info;

use super::RedisSessionPanel;
use crate::views::hash_field_form::{HashFieldForm, HashFieldFormEvent, HashFieldFormMode};
use crate::views::inline_text_preview;
use crate::views::list_element_form::{ListElementForm, ListElementFormEvent};
use crate::views::set_element_form::{SetElementForm, SetElementFormEvent};
use crate::views::stream_entry_form::{StreamEntryForm, StreamEntryFormEvent};
use crate::views::ttl_edit::{TtlEditEvent, TtlEditForm};
use crate::views::value_edit::{ValueEditEvent, ValueEditForm};
use crate::views::zset_element_form::{ZSetElementForm, ZSetElementFormEvent, ZSetElementFormMode};

/// 二次确认弹窗的回调签名（避免 `Rc<dyn Fn(...)>` 长类型重复出现）
pub(super) type ConfirmCallback = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

impl RedisSessionPanel {
    /// 仅刷新仍在查看的 Key。
    pub(super) fn reload_detail_if_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let matches = self
            .detail
            .read(cx)
            .current_key()
            .map(|k| k == key)
            .unwrap_or(false);
        if matches {
            self.detail.update(cx, |p, cx| p.reload_current(cx));
        }
    }

    pub(super) fn open_ttl_dialog(
        &mut self,
        key: String,
        ttl_ms: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let key_for_form = key.clone();
        let form = cx.new(|cx| TtlEditForm::new(svc, config, db, key_for_form, ttl_ms, window, cx));
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &TtlEditEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    TtlEditEvent::Updated(_) => {
                        info!(
                            operation = "redis_ttl_update",
                            connection_id = %this.config.id,
                            db = this.db,
                            key_bytes = key_for_reload.len(),
                            "ttl updated"
                        );
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    TtlEditEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, _w, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            dialog
                .title(format!("编辑 TTL · {}", inline_text_preview(&key, 96)))
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(520.0))
                .p(px(24.0))
                .content(move |content, _, _| content.child(form.clone()))
        });
    }

    pub(super) fn open_value_dialog(
        &mut self,
        key: String,
        current_value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let key_for_form = key.clone();
        let form = cx
            .new(|cx| ValueEditForm::new(svc, config, db, key_for_form, current_value, window, cx));
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &ValueEditEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    ValueEditEvent::Saved => {
                        info!(
                            operation = "redis_value_save",
                            connection_id = %this.config.id,
                            db = this.db,
                            key_bytes = key_for_reload.len(),
                            "value saved"
                        );
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    ValueEditEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, window, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            dialog
                .title(format!("编辑值 · {}", inline_text_preview(&key, 96)))
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(640.0))
                .max_h(operlith_ui::responsive_dialog_max_height(window))
                .margin_top(operlith_ui::responsive_dialog_top(window))
                .p(px(24.0))
                .content(move |content, window, _| {
                    let body_height = (operlith_ui::responsive_dialog_max_height(window)
                        - px(96.0))
                    .clamp(px(32.0), px(540.0));
                    content.child(
                        gpui_kit::div()
                            .debug_selector(|| "redis-value-edit-dialog-body".into())
                            .w_full()
                            .h(body_height)
                            .max_h(body_height)
                            .min_h_0()
                            .flex_none()
                            .overflow_hidden()
                            .child(form.clone()),
                    )
                })
        });
    }

    pub(super) fn open_hash_field_dialog(
        &mut self,
        key: String,
        mode: HashFieldFormMode,
        initial_value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let key_for_form = key.clone();
        let mode_for_form = mode.clone();
        let form = cx.new(|cx| {
            HashFieldForm::new(
                svc,
                config,
                db,
                key_for_form,
                mode_for_form,
                initial_value,
                window,
                cx,
            )
        });
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &HashFieldFormEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    HashFieldFormEvent::Saved { field } => {
                        info!(
                            operation = "redis_hash_field_save",
                            connection_id = %this.config.id,
                            db = this.db,
                            key_bytes = key_for_reload.len(),
                            field_bytes = field.len(),
                            "hash field saved"
                        );
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    HashFieldFormEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let key_preview = inline_text_preview(&key, 64);
        let title = match &mode {
            HashFieldFormMode::Add => format!("新增字段 · {key_preview}"),
            HashFieldFormMode::Edit { field } => format!(
                "编辑字段 · {key_preview} · {}",
                inline_text_preview(field, 64)
            ),
        };
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, _w, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            let title = title.clone();
            dialog
                .title(title)
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(640.0))
                .p(px(24.0))
                .content(move |content, _, _| content.child(form.clone()))
        });
    }

    pub(super) fn open_list_element_dialog(
        &mut self,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let form = cx.new(|cx| ListElementForm::new(svc, config, db, key.clone(), window, cx));
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &ListElementFormEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    ListElementFormEvent::Saved => {
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    ListElementFormEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, _w, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            let title = format!("新增 List 元素 · {}", inline_text_preview(&key, 96));
            dialog
                .title(title)
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(640.0))
                .max_h(operlith_ui::responsive_dialog_max_height(_w))
                .margin_top(operlith_ui::responsive_dialog_top(_w))
                .p(px(24.0))
                .content(move |content, window, _| {
                    let body_height = (operlith_ui::responsive_dialog_max_height(window)
                        - px(96.0))
                    .clamp(px(32.0), px(540.0));
                    content.child(
                        gpui_kit::div()
                            .w_full()
                            .h(body_height)
                            .max_h(body_height)
                            .min_h_0()
                            .flex_none()
                            .overflow_hidden()
                            .child(form.clone()),
                    )
                })
        });
    }

    pub(super) fn open_set_element_dialog(
        &mut self,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let form = cx.new(|cx| SetElementForm::new(svc, config, db, key.clone(), window, cx));
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &SetElementFormEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    SetElementFormEvent::Saved => {
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    SetElementFormEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, _w, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            let title = format!("新增 Set 元素 · {}", inline_text_preview(&key, 96));
            dialog
                .title(title)
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(640.0))
                .max_h(operlith_ui::responsive_dialog_max_height(_w))
                .margin_top(operlith_ui::responsive_dialog_top(_w))
                .p(px(24.0))
                .content(move |content, window, _| {
                    let body_height = (operlith_ui::responsive_dialog_max_height(window)
                        - px(96.0))
                    .clamp(px(32.0), px(540.0));
                    content.child(
                        gpui_kit::div()
                            .w_full()
                            .h(body_height)
                            .max_h(body_height)
                            .min_h_0()
                            .flex_none()
                            .overflow_hidden()
                            .child(form.clone()),
                    )
                })
        });
    }

    pub(super) fn open_zset_element_dialog(
        &mut self,
        key: String,
        mode: ZSetElementFormMode,
        initial_score: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let key_for_form = key.clone();
        let mode_for_form = mode.clone();
        let form = cx.new(|cx| {
            ZSetElementForm::new(
                svc,
                config,
                db,
                key_for_form,
                mode_for_form,
                initial_score,
                window,
                cx,
            )
        });
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &ZSetElementFormEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    ZSetElementFormEvent::Saved => {
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    ZSetElementFormEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let key_preview = inline_text_preview(&key, 64);
        let title = match &mode {
            ZSetElementFormMode::Add => format!("新增 ZSet 成员 · {key_preview}"),
            ZSetElementFormMode::EditScore { member } => format!(
                "改 Score · {key_preview} · {}",
                inline_text_preview(member, 64)
            ),
        };
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, _w, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            let title = title.clone();
            dialog
                .title(title)
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(560.0))
                .p(px(24.0))
                .content(move |content, _, _| content.child(form.clone()))
        });
    }

    pub(super) fn open_stream_entry_dialog(
        &mut self,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let svc = self.service.clone();
        let config = self.config.clone();
        let db = self.db;
        let form = cx.new(|cx| StreamEntryForm::new(svc, config, db, key.clone(), window, cx));
        let key_for_reload = key.clone();
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this: &mut Self, _, ev: &StreamEntryFormEvent, window, cx| {
                this.clear_dialog_subscription();
                match ev {
                    StreamEntryFormEvent::Saved => {
                        window.close_dialog(cx);
                        this.reload_detail_if_key(&key_for_reload, cx);
                    }
                    StreamEntryFormEvent::Cancelled => window.close_dialog(cx),
                }
            },
        );
        self.set_dialog_subscription(sub);
        let form_for_dialog = form.clone();
        let session_for_close = cx.entity().clone();
        window.open_dialog(cx, move |dialog, window, _app| {
            let form = form_for_dialog.clone();
            let form_for_cancel = form_for_dialog.clone();
            let session_for_close = session_for_close.clone();
            let title = format!("新增 Stream 条目 · {}", inline_text_preview(&key, 96));
            dialog
                .title(title)
                .close_button(false)
                .on_cancel(move |_, _, app| !form_for_cancel.read(app).is_submitting())
                .on_close(move |_, _, app| {
                    session_for_close.update(app, |this, _| this.clear_dialog_subscription());
                })
                .w(px(640.0))
                .max_h(operlith_ui::responsive_dialog_max_height(window))
                .margin_top(operlith_ui::responsive_dialog_top(window))
                .p(px(24.0))
                .content(move |content, window, _| {
                    let body_height = (operlith_ui::responsive_dialog_max_height(window)
                        - px(96.0))
                    .clamp(px(32.0), px(540.0));
                    content.child(
                        gpui_kit::div()
                            .w_full()
                            .h(body_height)
                            .max_h(body_height)
                            .min_h_0()
                            .flex_none()
                            .overflow_hidden()
                            .child(form.clone()),
                    )
                })
        });
    }

    /// 委托 `operlith_ui::open_confirm`，danger=true、按钮文案固定「删除」
    pub(super) fn confirm_delete_op(
        &mut self,
        title: SharedString,
        desc: String,
        on_confirm: ConfirmCallback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = self;
        operlith_ui::open_confirm(
            title,
            desc,
            "删除",
            true,
            move |window, app| on_confirm(window, app),
            window,
            cx,
        );
    }
}

/// 截断弹窗中要展示的字符串到指定字符数（按 char 计，避免破坏 utf-8 边界）
/// 超长加省略号，便于在「删除 X」对话框里清晰展示目标
pub(super) fn truncate_for_dialog(s: &str, max_chars: usize) -> String {
    inline_text_preview(s, max_chars)
}

#[cfg(test)]
#[path = "dialogs_unit_test.rs"]
mod unit_test;

#[cfg(test)]
#[path = "dialogs_render_test.rs"]
mod render_test;

#[cfg(test)]
#[path = "dialogs_value_render_test.rs"]
mod value_render_test;
