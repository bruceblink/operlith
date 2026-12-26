//! 首页资源目录、详情和工作区摘要。

use gpui_kit::component::input::Input;

use super::*;

impl Workbench {
    pub(super) fn home_content(
        &self,
        narrow: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (resources, selected) = self.state.resolved();
        let count = resources.len();
        let search = self.resource_search(narrow, p, cx);
        let list = self.resource_list(resources, selected, narrow, p, cx);
        let selection = Self::resource_selection(selected, p, cx);
        let browser = v_flex()
            .w_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.surface)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .px(px(14.0))
                    .h(px(44.0))
                    .border_b_1()
                    .border_color(p.line)
                    .child(title("Workspace resources", 16.0, p.ink))
                    .child(text(
                        format!(
                            "{count} {}",
                            if count == 1 { "resource" } else { "resources" }
                        ),
                        13.0,
                        p.muted,
                    )),
            )
            .child(div().w_full().px(px(14.0)).py(px(12.0)).child(search))
            .child(div().w_full().px(px(12.0)).pb(px(10.0)).child(list))
            .child(
                div()
                    .debug_selector(|| "home-selection".into())
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(p.line)
                    .bg(p.canvas)
                    .child(selection),
            );
        v_flex()
            .w_full()
            .min_w_0()
            .flex_none()
            .gap(px(16.0))
            .child(
                v_flex()
                    .gap(px(3.0))
                    .child(section_label("HOME / ATLAS", p))
                    .child(
                        div()
                            .debug_selector(|| "home-page-heading".into())
                            .child(title("Workspace", 26.0, p.ink)),
                    )
                    .child(text("Atlas demo workspace", 13.0, p.muted)),
            )
            .child(browser)
            .child(self.recent_activity(p, cx))
    }

    fn resource_search(
        &self,
        narrow: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let search_controls = h_flex()
            .min_w_0()
            .flex_1()
            .gap(px(8.0))
            .items_center()
            .child(
                div()
                    .debug_selector(|| "home-search-frame".into())
                    .min_w_0()
                    .flex_1()
                    .child(
                        Input::new(&self.search)
                            .w_full()
                            .accessibility_id("home-search")
                            .aria_label("Search resources"),
                    ),
            )
            .child(
                control("home-clear", "Clear", UiAction::Clear, p, cx)
                    .disabled(self.state.query.is_empty())
                    .h(px(36.0))
                    .px(px(10.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.raised)
                    .text_color(if self.state.query.is_empty() {
                        p.muted
                    } else {
                        p.ink
                    })
                    .child("Clear"),
            );
        div()
            .flex()
            .w_full()
            .min_w_0()
            .gap(px(8.0))
            .when(narrow, |row| row.flex_col())
            .when(!narrow, |row| row.flex_row().items_center())
            .child(text("Search resources", 13.0, p.muted))
            .child(search_controls)
    }

    fn resource_list(
        &self,
        resources: Vec<Resource>,
        selected: Option<Resource>,
        narrow: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut list = v_flex()
            .debug_selector(|| "home-resource-list".into())
            .w_full()
            .gap(px(2.0));
        if resources.is_empty() {
            list = list.child(div().p(px(18.0)).child(text(
                "No matching resources. Clear the search to see all resources.",
                13.0,
                p.muted,
            )));
        }
        for resource in resources {
            let active = selected == Some(resource);
            let label = format!(
                "{}, {}{}",
                resource.title(),
                resource.kind(),
                if active { ", selected" } else { "" }
            );
            let row = h_flex()
                .w_full()
                .min_w_0()
                .gap(px(11.0))
                .items_center()
                .child(
                    div()
                        .size(px(34.0))
                        .flex_none()
                        .rounded(px(7.0))
                        .border_1()
                        .border_color(p.line)
                        .bg(p.surface)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(page_icon(resource.route()), 17.0, p.accent)),
                )
                .child(
                    v_flex()
                        .min_w_0()
                        .flex_1()
                        .gap(px(3.0))
                        .child(title(resource.title(), 15.0, p.ink))
                        .child(text(resource.description(), 12.0, p.muted)),
                )
                .when(!narrow, |row| {
                    row.child(text(resource.kind(), 12.0, p.muted))
                });
            list = list.child(
                control(
                    resource_id(resource),
                    label,
                    UiAction::Select(resource),
                    p,
                    cx,
                )
                .w_full()
                .min_h(px(if self.state.compact {
                    52.0
                } else if narrow {
                    70.0
                } else {
                    65.0
                }))
                .h_auto()
                .flex_none()
                .py(px(8.0))
                .px(px(10.0))
                .border_1()
                .border_color(if active { p.accent } else { p.line })
                .bg(if active { p.selected } else { p.surface })
                .justify_start()
                .child(row),
            );
        }
        list
    }

    fn resource_selection(
        selected: Option<Resource>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        match selected {
            Some(resource) => {
                let open_label = format!("Open {} →", resource.route().title());
                let accessible = format!("Open {}", resource.route().title());
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(10.0))
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .min_w_0()
                            .gap(px(4.0))
                            .child(section_label("SELECTED RESOURCE", p))
                            .child(title(resource.title(), 16.0, p.ink)),
                    )
                    .child(
                        control("home-open", accessible, UiAction::Open, p, cx)
                            .custom(primary_style(cx))
                            .h(px(40.0))
                            .px(px(12.0))
                            .bg(color(0x006b58))
                            .text_color(color(0xffffff))
                            .child(open_label),
                    )
            }
            None => h_flex()
                .w_full()
                .min_w_0()
                .gap(px(10.0))
                .items_center()
                .justify_between()
                .flex_wrap()
                .child(text("No resource selected", 14.0, p.muted))
                .child(
                    control("home-open", "Open resource", UiAction::Open, p, cx)
                        .disabled(true)
                        .flex_none()
                        .h(px(40.0))
                        .px(px(12.0))
                        .bg(p.line)
                        .text_color(p.muted)
                        .child("Open resource →"),
                ),
        }
    }

    fn recent_activity(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let recent = control(
            "home-activity-toggle",
            "Recent activity in this tab",
            UiAction::Recent,
            p,
            cx,
        )
        .w_full()
        .h(px(40.0))
        .px(px(12.0))
        .justify_start()
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .child(if self.state.recent_open {
            "▾  Recent activity in this tab"
        } else {
            "▸  Recent activity in this tab"
        });
        v_flex()
            .gap(px(8.0))
            .child(recent)
            .when(self.state.recent_open, |v| {
                let mut events = v_flex().gap(px(6.0));
                if self.state.activity.is_empty() {
                    events = events.child(text("No preview activity yet.", 13.0, p.muted));
                } else {
                    for event in self.state.activity.iter().take(3) {
                        events = events.child(text(event.clone(), 13.0, p.ink));
                    }
                }
                v.child(events).child(
                    control(
                        "home-view-activity",
                        "View activity",
                        UiAction::Navigate(Page::Activity),
                        p,
                        cx,
                    )
                    .h(px(36.0))
                    .px(px(10.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .text_color(p.ink)
                    .child("View activity →"),
                )
            })
    }

    pub(super) fn inspector(&self, p: Palette) -> impl IntoElement + use<> {
        let resource = if self.state.page == Page::Home {
            self.state.effective()
        } else {
            self.state
                .selected
                .filter(|resource| resource.route() == self.state.page)
        };
        let heading = if self.state.page == Page::Home {
            "RESOURCE DETAILS"
        } else {
            "INSPECTOR"
        };
        let mut panel = v_flex()
            .debug_selector(|| "home-inspector".into())
            .w_full()
            .flex_none()
            .gap(px(12.0))
            .p(px(14.0))
            .bg(p.canvas)
            .child(section_label(heading, p));
        if let Some(resource) = resource {
            panel = panel
                .child(title(resource.title(), 15.0, p.ink))
                .child(detail_line("Tool", resource.route().title(), p))
                .child(detail_line("Kind", resource.kind(), p))
                .child(detail_line("Access", "Preview only", p))
                .child(text(resource.description(), 13.0, p.muted));
        } else if self.state.page == Page::Home {
            panel = panel
                .child(title("No matching resource", 15.0, p.ink))
                .child(text(
                    "Clear or adjust the search to see available resources.",
                    13.0,
                    p.muted,
                ));
        } else {
            panel = panel.child(title("Atlas demo workspace", 15.0, p.ink));
        }
        panel.child(
            v_flex()
                .mt(px(8.0))
                .pt(px(13.0))
                .gap(px(9.0))
                .border_t_1()
                .border_color(p.line)
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(icon(ACCESS_ICON, 16.0, p.ink))
                        .child(title("Access", 15.0, p.ink)),
                )
                .child(detail_line("Local preview", "Read-only", p))
                .child(detail_line("AI access", "OFF", p))
                .child(
                    div()
                        .debug_selector(|| "home-inspector-last".into())
                        .text_size(px(13.0))
                        .text_color(p.muted)
                        .whitespace_normal()
                        .child("Synthetic data only. No real system operations or AI execution."),
                ),
        )
    }

    /// 显示当前窗口的活动记录，内容按自然高度滚动。
    fn activity_card(&self, p: Palette) -> impl IntoElement + use<> {
        let mut events = v_flex().w_full().flex_none().gap(px(8.0));
        if self.state.activity.is_empty() {
            events = events.child(text("No preview activity yet.", 13.0, p.muted));
        } else {
            for event in &self.state.activity {
                events = events.child(text(event.clone(), 14.0, p.ink));
            }
        }
        v_flex()
            .flex_none()
            .gap(px(10.0))
            .p(px(14.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.surface)
            .child(title("Preview activity", 16.0, p.ink))
            .child(events)
    }

    pub(super) fn secondary_content(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let page = self.state.page;
        let mut content = v_flex()
            .w_full()
            .min_w_0()
            .flex_none()
            .gap(px(15.0))
            .child(section_label(format_page_label(page), p))
            .child(
                div()
                    .debug_selector(|| "home-page-heading".into())
                    .child(title(page.title(), 26.0, p.ink)),
            );
        if page == Page::Activity {
            content = content.child(self.activity_card(p));
        } else if page == Page::Settings {
            let settings = v_flex()
                .gap(px(10.0))
                .p(px(14.0))
                .child(title("Appearance", 16.0, p.ink))
                .child(
                    control(
                        "home-settings-theme",
                        "Toggle theme",
                        UiAction::Theme,
                        p,
                        cx,
                    )
                    .h(px(38.0))
                    .px(px(10.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.raised)
                    .text_color(p.ink)
                    .child(if self.state.dark {
                        "Switch to Light"
                    } else {
                        "Switch to Dark"
                    }),
                )
                .child(
                    control(
                        "home-settings-density",
                        "Toggle density",
                        UiAction::Density,
                        p,
                        cx,
                    )
                    .h(px(38.0))
                    .px(px(10.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.raised)
                    .text_color(p.ink)
                    .child(if self.state.compact {
                        "Comfortable density"
                    } else {
                        "Compact density"
                    }),
                );
            content = content.child(
                settings
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface),
            );
        } else if let Some(resource) = self
            .state
            .selected
            .filter(|resource| resource.route() == page)
        {
            content = content.child(
                v_flex()
                    .gap(px(8.0))
                    .p(px(16.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .child(title(resource.title(), 18.0, p.ink))
                    .child(text(resource.description(), 14.0, p.muted))
                    .child(text("Read-only synthetic preview", 13.0, p.muted)),
            );
        }
        content.child(
            control(
                "home-back",
                "Back to Home",
                UiAction::Navigate(Page::Home),
                p,
                cx,
            )
            .h(px(38.0))
            .px(px(12.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .text_color(p.ink)
            .child("← Back to Home"),
        )
    }
}

fn format_page_label(page: Page) -> &'static str {
    match page {
        Page::Home => "HOME / ATLAS",
        Page::Develop => "DEVELOP / ATLAS",
        Page::Data => "DATA / ATLAS",
        Page::Connect => "CONNECT / ATLAS",
        Page::Observe => "OBSERVE / ATLAS",
        Page::Activity => "ACTIVITY / ATLAS",
        Page::Settings => "SETTINGS / ATLAS",
    }
}

fn detail_line(label: &'static str, value: &'static str, p: Palette) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .gap(px(6.0))
        .pb(px(7.0))
        .border_b_1()
        .border_color(p.line)
        .child(text(label, 12.0, p.muted))
        .child(title(value, 12.0, p.ink))
}
