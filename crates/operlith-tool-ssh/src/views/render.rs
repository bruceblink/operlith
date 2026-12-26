//! SSH 根布局、工作区标签与快捷键入口。

use gpui_kit::component::{
    ActiveTheme, IconName, Sizable as _, button::ButtonVariants as _, h_flex,
    notification::Notification, scroll::ScrollableElement as _, v_flex,
};
use gpui_kit::{
    ClickEvent, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*, px,
};
use operlith_ui::WORKBENCH_TAB_HEIGHT;

use super::SshView;
use super::model::{ViewMode, session_pulse_status, session_state_text};
use crate::{CloseSshTerminal, NewSshTerminal};

impl SshView {
    fn render_tabs(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let palette = operlith_ui::pulse_ui::pulse_palette(cx);
        let border = palette.border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let selected_bg = palette.selected;
        let hover_bg = palette.raised;
        let workspace_tab_max_width =
            px((f32::from(window.viewport_size().width) - 120.0).clamp(220.0, 420.0));
        let manager_selected = self.view_mode == ViewMode::Manager;
        let mut manager_tab = h_flex()
            .id("ssh-manager-tab")
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(WORKBENCH_TAB_HEIGHT))
            .px_3()
            .border_r_1()
            .border_color(border)
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_manager(cx);
            }))
            .child(
                gpui_kit::component::Icon::new(IconName::Network)
                    .small()
                    .text_color(if manager_selected { fg } else { muted }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if manager_selected { fg } else { muted })
                    .child(crate::TOOL_NAME),
            );
        if manager_selected {
            manager_tab = manager_tab.bg(selected_bg);
        } else {
            manager_tab = manager_tab.hover(move |tab| tab.bg(hover_bg));
        }

        let mut workspace_strip = h_flex()
            .id("ssh-workspace-tabs-scroll")
            .flex_1()
            .min_w_0()
            .overflow_x_scrollbar();
        for (index, workspace) in self.workspaces.iter().enumerate() {
            let id = workspace.profile.id.clone();
            let id_for_close = id.clone();
            let selected = self.view_mode == ViewMode::Workspace
                && self.active_workspace_id.as_ref() == Some(&id);
            let label = workspace.profile.name.clone();
            let status_label = session_state_text(workspace.session_state);
            let status = session_pulse_status(workspace.session_state);
            let name_selector = format!("ssh-workspace-tab-name-{index}");
            let status_selector = format!("ssh-workspace-tab-status-{index}");
            let status_id = SharedString::from(format!("ssh-workspace-tab-status-{id}"));
            let tab_selector = format!("ssh-workspace-tab-{index}");
            let mut tab = h_flex()
                .id(SharedString::from(format!("ssh-workspace-tab-{id}")))
                .debug_selector(move || tab_selector.clone())
                .flex_none()
                .min_w_0()
                .max_w(workspace_tab_max_width)
                .items_center()
                .gap_2()
                .px_3()
                .h(px(WORKBENCH_TAB_HEIGHT))
                .border_r_1()
                .border_color(border)
                .cursor_pointer()
                .child(
                    div()
                        .debug_selector(move || name_selector.clone())
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(if selected { fg } else { muted })
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(label),
                )
                .child(
                    div()
                        .id(status_id)
                        .debug_selector(move || status_selector.clone())
                        .flex_none()
                        .aria_label(status_label)
                        .child(operlith_ui::pulse_ui::pulse_status_badge_with_label(
                            status,
                            status_label,
                            cx,
                        )),
                )
                .when(workspace.profile.production, |tab| {
                    tab.child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(theme.danger)
                            .child(operlith_ui::PRODUCTION_BADGE_LABEL),
                    )
                })
                .child(
                    div()
                        .debug_selector(move || format!("ssh-workspace-tab-close-{index}"))
                        .flex_none()
                        .child(
                            operlith_ui::clickable_button(SharedString::from(format!(
                                "close-ssh-workspace-{id_for_close}"
                            )))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("关闭")
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.request_close_workspace(id_for_close.clone(), window, cx);
                                },
                            )),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.select_workspace(id.clone(), window, cx);
                }));
            if selected {
                tab = tab.bg(selected_bg);
            } else {
                tab = tab.hover(move |tab| tab.bg(hover_bg));
            }
            workspace_strip = workspace_strip.child(tab);
        }

        h_flex()
            .id("ssh-workspace-tabs")
            .debug_selector(|| "ssh-workspace-tabs".into())
            .w_full()
            .flex_none()
            .border_b_1()
            .border_color(border)
            .bg(palette.surface)
            .child(manager_tab)
            .child(workspace_strip)
    }
}

impl Render for SshView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(notice) = self.notice.take() {
            let notification = if notice.error {
                Notification::error(notice.message)
            } else {
                Notification::success(notice.message)
            };
            operlith_ui::push_responsive_notification(window, notification, cx);
        }
        let body = match self.view_mode {
            ViewMode::Manager => self.render_manager(window, cx).into_any_element(),
            ViewMode::Workspace => self.render_workspace(window, cx).into_any_element(),
        };
        v_flex()
            .key_context("SshWorkspace")
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &operlith_ui::OpenRecentItems, window, cx| {
                    if this.view_mode == ViewMode::Workspace {
                        let items = this
                            .profiles
                            .iter()
                            .map(|profile| {
                                let endpoint = format!(
                                    "{}@{}:{}",
                                    if profile.username.is_empty() {
                                        "默认用户"
                                    } else {
                                        profile.username.as_str()
                                    },
                                    profile.host,
                                    profile.port.unwrap_or(22)
                                );
                                let mut item = operlith_ui::recent_items_dialog::RecentItem::new(
                                    profile.id.to_string(),
                                    profile.name.clone(),
                                    endpoint,
                                    gpui_kit::component::IconName::Network,
                                )
                                .secondary(
                                    profile
                                        .initial_directory
                                        .clone()
                                        .unwrap_or_else(|| "默认目录".into()),
                                )
                                .current(this.active_workspace_id.as_ref() == Some(&profile.id));
                                if let Some(environment) = profile.environment.clone() {
                                    item = item.badge(environment);
                                }
                                item
                            })
                            .collect();
                        let view = cx.entity().clone();
                        operlith_ui::recent_items_dialog::open_recent_item_picker(
                            window,
                            cx,
                            "最近打开的 SSH 连接",
                            "搜索名称、地址、用户或环境",
                            "ssh_recent_picker_favorites",
                            items,
                            std::sync::Arc::new(move |id, window, app| {
                                let id = view
                                    .read(app)
                                    .profiles
                                    .iter()
                                    .find(|profile| profile.id.to_string() == id)
                                    .map(|profile| profile.id.clone());
                                if let Some(id) = id {
                                    view.update(app, |this, cx| {
                                        this.open_workspace(id, window, cx)
                                    });
                                }
                            }),
                        );
                        cx.stop_propagation();
                    } else {
                        cx.propagate();
                    }
                }),
            )
            .size_full()
            .bg(cx.theme().background)
            .on_action(cx.listener(|this, _: &NewSshTerminal, window, cx| {
                this.start_active_terminal(window, cx);
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|this, _: &CloseSshTerminal, window, cx| {
                this.close_active_terminal_or_workspace(window, cx);
                cx.stop_propagation();
            }))
            .child(self.render_tabs(window, cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}
