use super::*;

impl KafkaView {
    pub(super) fn render_acl_query_panel(
        &self,
        compact: bool,
        theme: &gpui_kit::component::Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let filter_disabled = self.acl_read_blocked();
        let acl_summary =
            if self.acl_snapshot_filter.is_some() && !self.acl_filter_matches_snapshot(cx) {
                "筛选条件已改变，请重新读取".into()
            } else if self.loading_acls {
                format!("读取中 · 保留 {} 条规则", self.acls.len())
            } else if self.acl_error.is_some() {
                format!("操作未成功 · 保留 {} 条规则", self.acls.len())
            } else if self.acl_snapshot_current(cx) {
                format!("已读取 {} 条规则", self.acls.len())
            } else {
                "尚无当前筛选条件的读取结果".into()
            };
        let filter_count = self.acl_filter_count(cx);
        let scope = if filter_count == 0 {
            "全部规则（无筛选）".into()
        } else {
            format!("{filter_count} 项筛选条件")
        };
        let acl_summary = format!("{scope} · {acl_summary}");
        let filter_text = h_flex()
            .w_full()
            .gap(px(10.0))
            .when(compact, |row| row.flex_col().items_stretch())
            .child(
                flexible_field(
                    "Principal",
                    Input::new(&self.acl_principal_filter)
                        .small()
                        .disabled(filter_disabled),
                )
                .when(compact, |field| field.flex_initial().w_full()),
            )
            .child(
                flexible_field(
                    "Host",
                    Input::new(&self.acl_host_filter)
                        .small()
                        .disabled(filter_disabled),
                )
                .when(compact, |field| field.flex_initial().w_full()),
            )
            .child(
                flexible_field(
                    "资源名称",
                    Input::new(&self.acl_resource_name_filter)
                        .small()
                        .disabled(filter_disabled),
                )
                .when(compact, |field| field.flex_initial().w_full()),
            );
        let filter_selectors = h_flex()
            .w_full()
            .gap(px(10.0))
            .when(compact, |row| row.flex_col().items_stretch())
            .child(field(
                "Resource Type",
                self.render_acl_filter_resource_types(cx),
                if compact { 0.0 } else { 170.0 },
            ))
            .child(field(
                "Pattern",
                self.render_acl_filter_pattern_types(cx),
                if compact { 0.0 } else { 150.0 },
            ))
            .child(field(
                "Operation",
                self.render_acl_filter_operations(cx),
                if compact { 0.0 } else { 190.0 },
            ))
            .child(field(
                "Permission",
                self.render_acl_filter_permissions(cx),
                if compact { 0.0 } else { 130.0 },
            ));
        v_flex()
            .id("kafka-acl-filter")
            .debug_selector(|| "kafka-acl-filter".into())
            .w_full()
            .flex_none()
            .gap(px(10.0))
            .p(px(12.0))
            .border_1()
            .border_color(theme.border)
            .rounded(px(6.0))
            .child(
                h_flex()
                    .debug_selector(|| "kafka-acl-filter-header".into())
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col().items_stretch())
                    .child(section_heading("ACL 查询", acl_summary, theme))
                    .child(
                        h_flex()
                            .when(compact, |row| row.w_full().justify_between())
                            .gap(px(8.0))
                            .child(
                                operlith_ui::clickable_button("kafka-acl-read")
                                    .debug_selector(|| "kafka-acl-read".into())
                                    .outline()
                                    .small()
                                    .icon(IconName::Search)
                                    .label(if self.loading_acls {
                                        "读取中"
                                    } else {
                                        "读取 ACL"
                                    })
                                    .loading(self.loading_acls)
                                    .disabled(filter_disabled)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        if let Some(config) = this.selected_config() {
                                            this.load_acls(config, window, cx);
                                        }
                                    })),
                            )
                            .child(
                                operlith_ui::clickable_button("kafka-acl-filter-toggle")
                                    .debug_selector(|| "kafka-acl-filter-toggle".into())
                                    .ghost()
                                    .small()
                                    .label(if self.acl_filter_expanded {
                                        "收起筛选"
                                    } else {
                                        "筛选"
                                    })
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.acl_filter_expanded = !this.acl_filter_expanded;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(self.acl_filter_expanded, |panel| {
                panel.child(filter_text).child(filter_selectors)
            })
    }

    pub(super) fn render_acl_admin_panel(
        &self,
        compact: bool,
        theme: &gpui_kit::component::Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let admin_disabled = self.acl_admin_blocked();
        v_flex()
            .id("kafka-acl-admin")
            .debug_selector(|| "kafka-acl-admin".into())
            .w_full()
            .flex_none()
            .gap(px(10.0))
            .p(px(12.0))
            .border_1()
            .border_color(if self.read_only.allows_admin() {
                theme.warning.opacity(0.45)
            } else {
                theme.border
            })
            .rounded(px(6.0))
            .child(
                h_flex()
                    .debug_selector(|| "kafka-acl-admin-header".into())
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .when(compact, |row| row.flex_col().items_stretch())
                    .child(section_heading(
                        "ACL 管理",
                        "创建和删除都需要二次确认",
                        theme,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(if self.read_only.allows_admin() {
                                theme.warning
                            } else {
                                theme.muted_foreground
                            })
                            .child(if self.read_only.allows_admin() {
                                "管理已启用"
                            } else {
                                "只读保护"
                            }),
                    ),
            )
            .when(self.read_only.allows_admin(), |panel| {
                panel.child(
                    operlith_ui::clickable_button("kafka-acl-create-toggle")
                        .debug_selector(|| "kafka-acl-create-toggle".into())
                        .outline()
                        .small()
                        .label(if self.acl_create_expanded {
                            "收起创建表单"
                        } else {
                            "新建规则"
                        })
                        .disabled(admin_disabled)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.acl_create_expanded = !this.acl_create_expanded;
                            cx.notify();
                        })),
                )
            })
            .when(
                self.read_only.allows_admin() && self.acl_create_expanded,
                |panel| {
                    panel
                        .child(
                            h_flex()
                                .w_full()
                                .gap(px(10.0))
                                .when(compact, |row| row.flex_col().items_stretch())
                                .child(
                                    flexible_field(
                                        "Principal",
                                        Input::new(&self.acl_principal)
                                            .small()
                                            .disabled(admin_disabled),
                                    )
                                    .when(compact, |field| field.flex_initial().w_full()),
                                )
                                .child(
                                    flexible_field(
                                        "Host",
                                        Input::new(&self.acl_host).small().disabled(admin_disabled),
                                    )
                                    .when(compact, |field| field.flex_initial().w_full()),
                                )
                                .child(
                                    flexible_field(
                                        "资源名称",
                                        Input::new(&self.acl_resource_name)
                                            .small()
                                            .disabled(admin_disabled),
                                    )
                                    .when(compact, |field| field.flex_initial().w_full()),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .gap(px(10.0))
                                .when(compact, |row| row.flex_col().items_stretch())
                                .child(field(
                                    "Resource Type",
                                    self.render_acl_resource_types(cx),
                                    if compact { 0.0 } else { 170.0 },
                                ))
                                .child(field(
                                    "Pattern",
                                    self.render_acl_pattern_types(cx),
                                    if compact { 0.0 } else { 150.0 },
                                ))
                                .child(field(
                                    "Operation",
                                    self.render_acl_operations(cx),
                                    if compact { 0.0 } else { 190.0 },
                                ))
                                .child(field(
                                    "Permission",
                                    self.render_acl_permissions(cx),
                                    if compact { 0.0 } else { 130.0 },
                                ))
                                .child(
                                    operlith_ui::clickable_button("kafka-acl-create")
                                        .debug_selector(|| "kafka-acl-create".into())
                                        .primary()
                                        .small()
                                        .icon(IconName::Plus)
                                        .label(if self.acl_operation {
                                            "提交中"
                                        } else {
                                            "创建 ACL"
                                        })
                                        .when(compact, |button| button.w_full())
                                        .disabled(admin_disabled)
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.begin_create_acl(window, cx);
                                            },
                                        )),
                                ),
                        )
                },
            )
    }
}
