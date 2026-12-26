use gpui_kit::component::{
    ActiveTheme, Disableable as _, Icon, IconName, Sizable as _, button::ButtonVariants as _,
    h_flex, scroll::ScrollableElement as _, v_flex,
};
use gpui_kit::{
    ClickEvent, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, img,
    prelude::*, px,
};
use operlith_domain::entities::{SshAuthMode, SshProfile};

use super::SshView;
use super::model::{session_pulse_status, session_state_text};
pub(super) use super::render_manager_helpers::{
    EnvironmentBadgePalette, centered_message, environment_badge, is_jumpserver_profile,
    platform_badge, profile_matches_query, secondary_column,
};

const CONTENT_MAX_W: f32 = 1080.0;

fn session_status_label(state: operlith_domain::entities::SshSessionState) -> &'static str {
    session_state_text(state)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowDensity {
    Full,
    Medium,
    Narrow,
}

impl SshView {
    pub(super) fn render_manager(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if !self.focused_search_once {
            self.focused_search_once = true;
            self.search.update(cx, |state, cx| state.focus(window, cx));
        }

        let width = f32::from(window.viewport_size().width);
        let density = if width < 900.0 {
            RowDensity::Narrow
        } else if width < 1120.0 {
            RowDensity::Medium
        } else {
            RowDensity::Full
        };
        let visible = self.filtered_profiles();
        let total = self.profiles.len();
        let visible_count = visible.len();
        let muted = cx.theme().muted_foreground;

        let toolbar = operlith_ui::pulse_ui::pulse_home_toolbar(cx)
            .debug_selector(|| "ssh-profile-toolbar".into())
            .child(
                div()
                    .id("ssh-profile-search")
                    .debug_selector(|| "ssh-profile-search".into())
                    .flex_1()
                    .min_w_0()
                    .child(
                        div().max_w(px(360.0)).child(
                            operlith_ui::cleanable_input(
                                &self.search,
                                "ssh-profile-search-clear",
                                false,
                                cx,
                            )
                            .small()
                            .prefix(Icon::new(IconName::Search).small().text_color(muted)),
                        ),
                    ),
            )
            .child(
                div()
                    .id("open-remote-sessions")
                    .debug_selector(|| "open-remote-sessions".into())
                    .child(
                        operlith_ui::clickable_button("open-remote-sessions-button")
                            .outline()
                            .small()
                            .icon(operlith_ui::icons::remote_desktop())
                            .tooltip("远程会话")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_remote_sessions(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id("import-jumpserver-profile")
                    .debug_selector(|| "import-jumpserver-profile".into())
                    .child(
                        operlith_ui::clickable_button("import-jumpserver-profile-button")
                            .outline()
                            .small()
                            .icon(operlith_ui::icons::folder_plus())
                            .tooltip("导入连接")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_jumpserver_assets(window, cx);
                            })),
                    ),
            )
            .child(
                operlith_ui::clickable_button("new-ssh-profile")
                    .primary()
                    .small()
                    .icon(IconName::Plus)
                    .label("新建连接")
                    .tooltip("新建")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_profile_create(window, cx);
                    })),
            );

        let header = operlith_ui::pulse_ui::pulse_page_title(
            "SSH 管理",
            Some(format!("{total} 个连接 · 终端与 SFTP")),
            cx,
        )
        .max_w(px(CONTENT_MAX_W))
        .id("ssh-manager-page-title")
        .debug_selector(|| "ssh-manager-page-title".into());

        let body = if self.loading_profiles {
            centered_message("加载中…", muted).into_any_element()
        } else if let Some(error) = &self.load_error {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(error.clone()),
                )
                .child(
                    operlith_ui::clickable_button("retry-ssh-profiles")
                        .small()
                        .label("重试")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.loading_profiles = true;
                            this.load_initial_state(window, cx);
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else if total == 0 {
            v_flex()
                .id("ssh-empty-state")
                .debug_selector(|| "ssh-empty-state".into())
                .size_full()
                .min_w_0()
                .px(px(24.0))
                .text_center()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(
                    operlith_ui::icons::terminal()
                        .small()
                        .text_color(cx.theme().accent),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child("还没有 SSH 连接"),
                )
                .child(
                    div()
                        .text_xs()
                        .w_full()
                        .min_w_0()
                        .max_w(px(320.0))
                        .text_color(muted)
                        .child("创建一个连接后，可在这里打开终端、文件和传输任务"),
                )
                .child(
                    operlith_ui::clickable_button("empty-add-ssh-profile")
                        .primary()
                        .icon(IconName::Plus)
                        .label("新建")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_profile_create(window, cx);
                        })),
                )
                .into_any_element()
        } else if visible_count == 0 {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(div().text_sm().child("暂无匹配"))
                .into_any_element()
        } else {
            let mut rows = v_flex().w_full();
            for (index, profile) in visible.into_iter().enumerate() {
                rows = rows.child(self.profile_row(index, profile, density, cx));
            }
            div()
                .id("ssh-profile-list-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(rows)
                .into_any_element()
        };

        operlith_ui::pulse_ui::pulse_home_frame(cx)
            .child(header)
            .child(
                operlith_ui::pulse_ui::pulse_home_panel(cx)
                    .debug_selector(|| "ssh-manager-list-panel".into())
                    .child(toolbar)
                    .child(div().flex_1().min_h_0().overflow_hidden().child(body)),
            )
    }

    fn filtered_profiles(&self) -> Vec<SshProfile> {
        self.profiles
            .iter()
            .filter(|profile| profile_matches_query(profile, &self.query))
            .cloned()
            .collect()
    }

    fn profile_row(
        &self,
        index: usize,
        profile: SshProfile,
        density: RowDensity,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = profile.id.clone();
        let id_for_edit = id.clone();
        let id_for_delete = id.clone();
        let endpoint = profile.port.map_or_else(
            || profile.host.clone(),
            |port| format!("{}:{port}", profile.host),
        );
        let auth_label = match profile.auth_mode {
            SshAuthMode::System => "系统",
            SshAuthMode::Password => "密码",
            SshAuthMode::KeyFile => "密钥",
        };
        let username = profile.username.clone();
        let environment = profile.environment.clone().unwrap_or_default();
        let production = profile.production;
        let remote_platform = profile.remote_platform;
        let rdp_session = profile.jumpserver_rdp_session.clone();
        let name = profile.name.clone();
        let jumpserver = is_jumpserver_profile(&profile);
        let selected = self.active_workspace_id.as_ref() == Some(&id);
        let session_state = self
            .workspaces
            .iter()
            .find(|workspace| workspace.profile_id() == &id)
            .map(|workspace| workspace.session_state)
            .unwrap_or(operlith_domain::entities::SshSessionState::Disconnected);
        let session_status = session_pulse_status(session_state);
        let session_status_label = session_status_label(session_state);
        let connection_available = self.profile_connection_available(&profile);
        let rdp_busy = self.creating_rdp_web_session_profile.is_some();
        let id_for_rdp = id.clone();
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let accent = cx.theme().accent;
        let selected_surface = operlith_ui::pulse_ui::pulse_palette(cx).selected;
        let danger = cx.theme().danger;
        let environment_palette =
            EnvironmentBadgePalette::new(cx.theme().success, cx.theme().warning, danger, muted);
        let mut badge_bg = accent;
        badge_bg.a = 0.12;
        let mut production_bg = danger;
        production_bg.a = 0.12;

        h_flex()
            .id(SharedString::from(format!("ssh-profile-row-{index}-{id}")))
            .debug_selector(move || format!("ssh-profile-row-{index}"))
            .w_full()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(border)
            .cursor_pointer()
            .when(selected, |row| row.bg(selected_surface))
            .when(!connection_available, |row| row.opacity(0.65))
            .hover(|row| row.bg(cx.theme().muted))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_workspace(id.clone(), window, cx);
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(24.0))
                    .flex()
                    .justify_center()
                    .child(if jumpserver {
                        div()
                            .id(("ssh-profile-jumpserver-icon", index))
                            .debug_selector(move || format!("ssh-profile-jumpserver-icon-{index}"))
                            .child(
                                img(operlith_ui::icons::jumpserver_brand_icon())
                                    .size(px(18.0))
                                    .flex_none(),
                            )
                            .into_any_element()
                    } else {
                        Icon::new(IconName::Network)
                            .small()
                            .text_color(muted)
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(name),
            )
            .child(
                div()
                    .debug_selector(move || format!("ssh-profile-status-{index}"))
                    .flex_none()
                    .child(operlith_ui::pulse_ui::pulse_status_badge_with_label(
                        session_status,
                        session_status_label,
                        cx,
                    )),
            )
            .child(environment_badge(index, environment, environment_palette))
            .child(platform_badge(index, remote_platform, accent))
            .child({
                let slot = div()
                    .debug_selector(move || format!("ssh-profile-rdp-slot-{index}"))
                    .flex_none()
                    .w(px(40.0))
                    .flex()
                    .justify_center();
                if let Some(session) = rdp_session {
                    slot.child(
                        div()
                            .id(SharedString::from(format!("ssh-profile-rdp-{index}")))
                            .debug_selector(move || format!("ssh-profile-rdp-{index}"))
                            .child(
                                operlith_ui::clickable_button(SharedString::from(format!(
                                    "open-ssh-profile-rdp-{id_for_rdp}"
                                )))
                                .ghost()
                                .small()
                                .icon(operlith_ui::icons::remote_desktop())
                                .tooltip("远程桌面")
                                .disabled(rdp_busy)
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.open_profile_rdp(
                                            id_for_rdp.clone(),
                                            session.clone(),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    )
                } else {
                    slot
                }
            })
            .child(
                div()
                    .debug_selector(move || format!("ssh-profile-auth-{index}"))
                    .flex_none()
                    .w(px(92.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w_full()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .text_xs()
                            .text_color(accent)
                            .bg(badge_bg)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(auth_label),
                    ),
            )
            .child(
                div()
                    .debug_selector(move || format!("ssh-profile-production-{index}"))
                    .flex_none()
                    .w(px(44.0))
                    .flex()
                    .justify_center()
                    .when(production, |slot| {
                        slot.child(
                            div()
                                .px(px(6.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .text_xs()
                                .text_color(danger)
                                .bg(production_bg)
                                .child(operlith_ui::PRODUCTION_BADGE_LABEL),
                        )
                    }),
            )
            .when(density != RowDensity::Narrow, |row| {
                row.child(secondary_column(220.0, endpoint, muted))
            })
            .when(density == RowDensity::Full, |row| {
                row.child(secondary_column(150.0, username, muted))
            })
            .child(
                h_flex()
                    .debug_selector(move || format!("ssh-profile-actions-{index}"))
                    .flex_none()
                    .w(px(72.0))
                    .justify_end()
                    .gap(px(4.0))
                    .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        operlith_ui::clickable_button(SharedString::from(format!(
                            "edit-ssh-profile-{id_for_edit}"
                        )))
                        .ghost()
                        .small()
                        .icon(operlith_ui::icons::pencil())
                        .tooltip("编辑")
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_profile_edit(id_for_edit.clone(), window, cx);
                            },
                        )),
                    )
                    .child(
                        operlith_ui::clickable_button(SharedString::from(format!(
                            "delete-ssh-profile-{id_for_delete}"
                        )))
                        .ghost()
                        .small()
                        .icon(operlith_ui::icons::trash())
                        .tooltip("删除")
                        .disabled(self.deleting_profile)
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.request_delete_profile(id_for_delete.clone(), window, cx);
                            },
                        )),
                    ),
            )
    }
}

#[cfg(test)]
mod tests;
