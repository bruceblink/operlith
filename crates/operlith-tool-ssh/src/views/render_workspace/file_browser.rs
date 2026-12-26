use super::*;
use gpui_kit::Pixels;

impl SshView {
    pub(super) fn render_file_browser(
        &self,
        workspace_id: SshProfileId,
        browser_width: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(workspace) = self
            .workspaces
            .iter()
            .find(|workspace| workspace.profile_id() == &workspace_id)
        else {
            return div().into_any_element();
        };
        let path = workspace.path.clone();
        let entries = workspace.entries.clone();
        let filtered_indices = filtered_entry_indices(&entries, &workspace.directory_query);
        let visible_len = filtered_indices
            .as_ref()
            .map_or(entries.len(), |indices| indices.len());
        let selected_path = workspace.selected_path.clone();
        let loading = workspace.sftp_loading;
        let loading_path = workspace.directory_loading_path.clone();
        let error = workspace.sftp_error.clone();
        let empty_directory_message = empty_directory_message(workspace);
        let busy = workspace.operation_busy;
        let preview_loading = workspace.file_preview_loading;
        let sftp_locked = workspace.profile.production;
        let connection_available = self.profile_connection_available(&workspace.profile);
        let write_available = workspace.remote_write_available();
        let (total_directories, total_files) = directory_counts(&entries);
        let (visible_directories, visible_files) = filtered_indices
            .as_ref()
            .map_or((total_directories, total_files), |indices| {
                directory_counts_at(&entries, indices)
            });
        let mut summary = if filtered_indices.is_some() {
            format!(
                "目录 {visible_directories}/{total_directories} · 文件 {visible_files}/{total_files}"
            )
        } else {
            format!("目录 {total_directories} · 文件 {total_files}")
        };
        if let Some(transport) = workspace
            .capabilities
            .as_ref()
            .and_then(|capabilities| capabilities.sftp_transport)
        {
            summary.push_str(match transport {
                SftpTransportKind::StandardSubsystem => " · 标准 SFTP",
                SftpTransportKind::WindowsCompatibility => " · Windows 兼容 SFTP",
            });
        }
        if sftp_locked {
            summary.push_str(" · 只读");
        }
        let has_transfers = self
            .service
            .transfer_tasks()
            .iter()
            .any(|task| task.profile_id == workspace_id);
        let transfers_visible = workspace.transfers_visible;
        let border = cx.theme().border;
        let show_metadata_columns = f32::from(browser_width) >= 420.0;

        let show_transfers = has_transfers;
        let toolbar = operlith_ui::responsive_toolbar()
            .debug_selector(|| "ssh-directory-toolbar".into())
            .w_full()
            .flex_none()
            .items_center()
            .gap(px(4.0))
            .px(px(6.0))
            .py(px(6.0))
            .bg(cx.theme().secondary)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .id("ssh-directory-search")
                    .debug_selector(|| "ssh-directory-search".into())
                    .flex_1()
                    .min_w(px(96.0))
                    .child(
                        operlith_ui::cleanable_input(
                            &self.directory_search,
                            "ssh-directory-search-clear",
                            false,
                            cx,
                        )
                        .small()
                        .prefix(
                            Icon::new(IconName::Search)
                                .small()
                                .text_color(cx.theme().muted_foreground),
                        ),
                    ),
            )
            .child(
                operlith_ui::clickable_button("sftp-refresh")
                    .ghost()
                    .xsmall()
                    .flex_none()
                    .debug_selector(|| "sftp-refresh".into())
                    .icon(operlith_ui::icons::refresh_cw())
                    .tooltip("刷新")
                    .disabled(loading || !connection_available)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.refresh_active_directory(cx);
                    })),
            )
            .when(!sftp_locked, |toolbar| {
                toolbar
                    .child(
                        operlith_ui::clickable_button("sftp-upload")
                            .ghost()
                            .xsmall()
                            .flex_none()
                            .debug_selector(|| "sftp-upload".into())
                            .icon(operlith_ui::icons::upload())
                            .tooltip("上传")
                            .disabled(loading || busy || !connection_available || !write_available)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.pick_upload(window, cx);
                            })),
                    )
                    .child(
                        operlith_ui::clickable_button("sftp-mkdir")
                            .ghost()
                            .xsmall()
                            .flex_none()
                            .debug_selector(|| "sftp-mkdir".into())
                            .icon(operlith_ui::icons::folder_plus())
                            .tooltip("新建")
                            .disabled(loading || busy || !connection_available || !write_available)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.prompt_create_directory(window, cx);
                            })),
                    )
            })
            .when(show_transfers, |toolbar| {
                toolbar.child(
                    div()
                        .id("ssh-directory-transfers")
                        .debug_selector(|| "ssh-directory-transfers".into())
                        .child(
                            operlith_ui::clickable_button("ssh-directory-transfers-button")
                                .ghost()
                                .xsmall()
                                .icon(operlith_ui::icons::arrow_up_down())
                                .tooltip("传输")
                                .selected(transfers_visible)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.toggle_transfer_panel(cx);
                                })),
                        ),
                )
            });

        let body: AnyElement = if !connection_available && entries.is_empty() {
            centered_message("OpenSSH 不可用，请编辑连接", cx).into_any_element()
        } else if loading && entries.is_empty() {
            centered_message("加载中…", cx).into_any_element()
        } else if let Some(error) = error {
            let workspace_for_direct = workspace_id.clone();
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .px(px(14.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(format!("加载失败：{error}")),
                )
                .child(
                    h_flex()
                        .gap(px(8.0))
                        .child(
                            operlith_ui::clickable_button("retry-sftp")
                                .small()
                                .label("重试")
                                .disabled(!connection_available)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.refresh_active_directory(cx);
                                })),
                        )
                        .child(
                            div()
                                .id("ssh-directory-direct")
                                .debug_selector(|| "ssh-directory-direct".into())
                                .child(
                                    operlith_ui::clickable_button("open-sftp-path")
                                        .small()
                                        .label("直达")
                                        .disabled(!connection_available)
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, window, cx| {
                                                this.prompt_remote_path(
                                                    workspace_for_direct.clone(),
                                                    window,
                                                    cx,
                                                );
                                            },
                                        )),
                                ),
                        ),
                )
                .into_any_element()
        } else if entries.is_empty() {
            centered_message(empty_directory_message, cx).into_any_element()
        } else if visible_len == 0 {
            centered_message("暂无匹配", cx).into_any_element()
        } else {
            let menu_state = RemoteEntryMenuState {
                connection_available,
                allow_write: write_available,
                directory_loading: loading,
                operation_busy: busy,
                preview_loading,
            };
            let table_header = render_remote_table_header(show_metadata_columns, cx);
            let rows = uniform_list(
                SharedString::from(format!("sftp-directory-{workspace_id}")),
                visible_len,
                cx.processor({
                    let entries = entries.clone();
                    let filtered_indices = filtered_indices.clone();
                    let selected_path = selected_path.clone();
                    let loading_path = loading_path.clone();
                    let workspace_id = workspace_id.clone();
                    move |_this, range: Range<usize>, _window, cx| {
                        range
                            .map(|row_index| {
                                let index = filtered_indices
                                    .as_ref()
                                    .map_or(row_index, |indices| indices[row_index]);
                                remote_entry_row(
                                    entries[index].clone(),
                                    workspace_id.clone(),
                                    index,
                                    RemoteEntryRowState {
                                        selected_path: selected_path.as_ref(),
                                        loading: loading
                                            && loading_path.as_deref()
                                                == Some(entries[index].path.as_str()),
                                        menu_state,
                                        show_metadata_columns,
                                    },
                                    cx,
                                )
                            })
                            .collect::<Vec<_>>()
                    }
                }),
            )
            .size_full();
            v_flex()
                .size_full()
                .min_w_0()
                .child(table_header)
                .child(
                    div()
                        .id("ssh-directory-list-scroll")
                        .debug_selector(|| "ssh-directory-list-scroll".into())
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_y_scrollbar()
                        .child(rows),
                )
                .into_any_element()
        };

        v_flex()
            .id("ssh-file-browser")
            .debug_selector(|| "ssh-file-browser".into())
            .size_full()
            .border_r_1()
            .border_color(border)
            .child(self.render_directory_breadcrumb(workspace_id.clone(), &path, cx))
            .child(toolbar)
            .when(
                connection_available && !sftp_locked && !write_available,
                |browser| {
                    browser.child(
                        div()
                            .id("ssh-write-capability-status")
                            .debug_selector(|| "ssh-write-capability-status".into())
                            .w_full()
                            .flex_none()
                            .px(px(10.0))
                            .py(px(4.0))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if workspace.capability_loading {
                                "正在确认远端写入能力"
                            } else {
                                "远端写入能力未确认，请重新连接"
                            }),
                    )
                },
            )
            .child(div().flex_1().min_h_0().child(body))
            .child(
                h_flex()
                    .id("ssh-directory-summary")
                    .debug_selector(|| "ssh-directory-summary".into())
                    .w_full()
                    .h(px(32.0))
                    .flex_none()
                    .items_center()
                    .px(px(10.0))
                    .border_t_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(summary),
            )
            .into_any_element()
    }
}

fn render_remote_table_header(
    show_metadata_columns: bool,
    cx: &mut Context<SshView>,
) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .id("ssh-directory-table-header")
        .debug_selector(|| "ssh-directory-table-header".into())
        .w_full()
        .h(px(30.0))
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(
            div()
                .id("ssh-directory-table-header-name")
                .debug_selector(|| "ssh-directory-table-header-name".into())
                .flex_1()
                .min_w_0()
                .child("名称"),
        )
        .when(show_metadata_columns, |header| {
            header
                .child(
                    div()
                        .id("ssh-directory-table-header-kind")
                        .debug_selector(|| "ssh-directory-table-header-kind".into())
                        .w(px(64.0))
                        .flex_none()
                        .child("类型"),
                )
                .child(
                    div()
                        .id("ssh-directory-table-header-size")
                        .debug_selector(|| "ssh-directory-table-header-size".into())
                        .w(px(88.0))
                        .flex_none()
                        .text_right()
                        .child("大小"),
                )
                .child(
                    div()
                        .id("ssh-directory-table-header-modified")
                        .debug_selector(|| "ssh-directory-table-header-modified".into())
                        .w(px(136.0))
                        .flex_none()
                        .child("修改时间"),
                )
                .child(
                    div()
                        .id("ssh-directory-table-header-permissions")
                        .debug_selector(|| "ssh-directory-table-header-permissions".into())
                        .w(px(72.0))
                        .flex_none()
                        .text_right()
                        .child("权限"),
                )
        })
        .into_any_element()
}
