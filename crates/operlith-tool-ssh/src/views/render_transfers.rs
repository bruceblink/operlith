//! 工作区底部有界传输任务列表。

use gpui_kit::component::{
    ActiveTheme, Disableable as _, Sizable as _, WindowExt as _, button::ButtonVariants as _,
    h_flex, v_flex,
};
use gpui_kit::{
    App, ClickEvent, ClipboardItem, Context, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px, relative,
};
use operlith_domain::entities::{
    OverwritePolicy, TransferDirection, TransferStatus, TransferTask, format_bytes,
};

use super::SshView;

impl SshView {
    pub(super) fn render_transfer_queue(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(workspace) = self.active_workspace() else {
            return div().h_0().into_any_element();
        };
        if !workspace.transfers_visible {
            return div().h_0().into_any_element();
        }
        let profile_id = workspace.profile_id();
        let tasks = self
            .service
            .transfer_tasks()
            .into_iter()
            .filter(|task| &task.profile_id == profile_id)
            .rev()
            .collect::<Vec<_>>();
        if tasks.is_empty() {
            return div().h_0().into_any_element();
        }
        let border = cx.theme().border;
        let completed = tasks
            .iter()
            .filter(|task| task.status == TransferStatus::Completed)
            .count();
        let write_available = workspace.remote_write_available();
        let mut rows = v_flex().w_full();
        for task in &tasks {
            let can_retry = task.direction != TransferDirection::Upload || write_available;
            rows = rows.child(transfer_row(task.clone(), can_retry, cx));
        }
        v_flex()
            .id("ssh-transfer-panel")
            .debug_selector(|| "ssh-transfer-panel".into())
            .absolute()
            .top(px(12.0))
            .right(px(12.0))
            .w(px(520.0))
            .max_w(relative(0.8))
            .max_h(px(360.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(border)
            .bg(cx.theme().background)
            .shadow_lg()
            .child(
                h_flex()
                    .w_full()
                    .h(px(36.0))
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .child(format!("完成 {completed}/{}", tasks.len())),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                operlith_ui::clickable_button("clear-ssh-transfers")
                                    .ghost()
                                    .xsmall()
                                    .label("清理")
                                    .disabled(!tasks.iter().any(|task| task.status.is_terminal()))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.clear_finished_transfers(cx);
                                    })),
                            )
                            .child(
                                operlith_ui::clickable_button("hide-ssh-transfers")
                                    .ghost()
                                    .xsmall()
                                    .icon(gpui_kit::component::IconName::Close)
                                    .tooltip("关闭")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.hide_transfer_panel(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("ssh-transfer-scroll")
                    .w_full()
                    .max_h(px(324.0))
                    .overflow_y_scroll()
                    .child(rows),
            )
            .into_any_element()
    }
}

fn transfer_row(
    task: TransferTask,
    can_retry: bool,
    cx: &mut Context<SshView>,
) -> impl IntoElement {
    let status = transfer_status(task.status);
    let status_color = match task.status {
        TransferStatus::Completed => cx.theme().success,
        TransferStatus::Failed => cx.theme().danger,
        TransferStatus::Cancelled => cx.theme().muted_foreground,
        TransferStatus::Waiting | TransferStatus::Running => cx.theme().accent,
    };
    let direction = match task.direction {
        TransferDirection::Upload => "上传",
        TransferDirection::Download | TransferDirection::DownloadArchive => "下载",
    };
    let progress = transfer_progress(&task);
    let id = task.id.clone();
    let id_for_cancel = id.clone();
    let error_details = transfer_error(&task).map(str::to_owned);
    h_flex()
        .debug_selector(|| "ssh-transfer-row".into())
        .w_full()
        .min_h(px(44.0))
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .w(px(54.0))
                .text_xs()
                .text_color(status_color)
                .child(status),
        )
        .child(div().w(px(36.0)).text_xs().child(direction))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(
                    div()
                        .text_xs()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(format!("{}  ↔  {}", task.local_path, task.remote_path)),
                )
                .when_some(transfer_error(&task).map(str::to_owned), |row, error| {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(error.lines().next().unwrap_or_default().to_owned()),
                    )
                })
                .when(!task.warnings.is_empty(), |row| {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().warning)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(format!("警告：{}", task.warnings.join("；"))),
                    )
                }),
        )
        .child(
            div()
                .w(px(150.0))
                .flex_none()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(progress),
        )
        .when_some(error_details, |row, error| {
            row.child(
                operlith_ui::clickable_button(SharedString::from(format!(
                    "ssh-transfer-details-{id}"
                )))
                .debug_selector(|| "ssh-transfer-error-details".into())
                .outline()
                .xsmall()
                .label("错误详情")
                .on_click(move |_: &ClickEvent, window, app| {
                    open_transfer_error_dialog(error.clone(), window, app);
                }),
            )
        })
        .when(!task.status.is_terminal(), |row| {
            row.child(
                operlith_ui::clickable_button(SharedString::from(format!(
                    "cancel-ssh-transfer-{id_for_cancel}"
                )))
                .danger()
                .xsmall()
                .label("取消")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.cancel_transfer(id_for_cancel.clone(), cx);
                })),
            )
        })
        .when(
            matches!(
                task.status,
                TransferStatus::Failed | TransferStatus::Cancelled
            ),
            |row| row.child(transfer_retry_buttons(id, can_retry, cx)),
        )
}

fn transfer_retry_buttons(
    id: operlith_domain::entities::TransferId,
    can_retry: bool,
    cx: &mut Context<SshView>,
) -> impl IntoElement {
    let id_for_retry = id.clone();
    h_flex()
        .gap(px(10.0))
        .child(
            operlith_ui::clickable_button(SharedString::from(format!("retry-ssh-transfer-{id}")))
                .outline()
                .xsmall()
                .label("重试")
                .disabled(!can_retry)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.retry_transfer(id_for_retry.clone(), OverwritePolicy::Refuse, cx);
                })),
        )
        .child(
            operlith_ui::clickable_button(SharedString::from(format!(
                "overwrite-retry-ssh-transfer-{id}"
            )))
            .danger()
            .xsmall()
            .label("覆盖")
            .disabled(!can_retry)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.confirm_overwrite_retry(id.clone(), window, cx);
            })),
        )
}

fn open_transfer_error_dialog(error: String, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, window, _| {
        let message = error.clone();
        let copy = error.clone();
        let height = (operlith_ui::responsive_dialog_max_height(window) - px(120.0))
            .max(px(96.0))
            .min(px(480.0));
        dialog
            .title("传输错误详情")
            .width(operlith_ui::responsive_dialog_width(window, 640.0))
            .max_h(operlith_ui::responsive_dialog_max_height(window))
            .margin_top(operlith_ui::responsive_dialog_top(window))
            .content(move |content, _, _| {
                content.child(
                    div()
                        .id("ssh-transfer-error-scroll")
                        .debug_selector(|| "ssh-transfer-error-scroll".into())
                        .max_h(height)
                        .overflow_y_scroll()
                        .whitespace_normal()
                        .child(
                            div()
                                .debug_selector(|| "ssh-transfer-error-text".into())
                                .child(message.clone()),
                        ),
                )
            })
            .footer(
                h_flex().w_full().justify_end().child(
                    operlith_ui::clickable_button("ssh-transfer-error-copy")
                        .debug_selector(|| "ssh-transfer-error-copy".into())
                        .outline()
                        .small()
                        .label("复制错误信息")
                        .on_click(move |_: &ClickEvent, _, app| {
                            app.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        }),
                ),
            )
    });
}

fn transfer_error(task: &TransferTask) -> Option<&str> {
    if task.status == TransferStatus::Failed {
        task.error.as_deref()
    } else {
        None
    }
}

fn transfer_progress(task: &TransferTask) -> String {
    if task.total_bytes == 0 {
        if task.transferred_bytes == 0 {
            "—".to_string()
        } else {
            format_bytes(task.transferred_bytes)
        }
    } else {
        format!(
            "{:.0}% ({}/{})",
            task.transferred_bytes as f64 * 100.0 / task.total_bytes as f64,
            format_bytes(task.transferred_bytes),
            format_bytes(task.total_bytes)
        )
    }
}

fn transfer_status(status: TransferStatus) -> &'static str {
    match status {
        TransferStatus::Waiting => "等待",
        TransferStatus::Running => "传输中",
        TransferStatus::Completed => "完成",
        TransferStatus::Failed => "失败",
        TransferStatus::Cancelled => "已取消",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use operlith_domain::entities::SshProfileId;

    #[test]
    fn cancelled_transfer_hides_error_while_failure_keeps_it() {
        let mut task = TransferTask::new(
            SshProfileId::new(),
            TransferDirection::Download,
            "/tmp/file",
            "/remote/file",
        );
        task.finish(Err("传输已取消".into()), true);
        assert_eq!(transfer_error(&task), None);

        task.status = TransferStatus::Completed;
        assert_eq!(transfer_error(&task), None);

        task.status = TransferStatus::Failed;
        task.error = Some("连接中断".into());
        assert_eq!(transfer_error(&task), Some("连接中断"));
    }

    #[test]
    fn transfer_progress_uses_readable_sizes() {
        let mut task = TransferTask::new(
            SshProfileId::new(),
            TransferDirection::Download,
            "/tmp/file",
            "/remote/file",
        );
        task.mark_running();
        task.update_progress(2_975_097, 2_975_097);

        assert_eq!(transfer_progress(&task), "100% (2.8 MiB/2.8 MiB)");
    }
}
