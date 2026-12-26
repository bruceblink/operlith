//! Operlith 原生工作台的布局和控件。窄窗口按顺序显示导航、内容和详情。

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, img, prelude::*, px, rgb,
};

use super::{FocusSearch, Page, Resource, Workbench};

mod content;

#[derive(Clone, Copy)]
struct Palette {
    canvas: Hsla,
    surface: Hsla,
    raised: Hsla,
    line: Hsla,
    ink: Hsla,
    muted: Hsla,
    selected: Hsla,
    accent: Hsla,
    nav: Hsla,
    nav_text: Hsla,
    nav_muted: Hsla,
    nav_selected: Hsla,
    mint: Hsla,
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Palette {
    fn new(dark: bool) -> Self {
        let (canvas, surface, raised, line, ink, muted, selected, accent) = if dark {
            (
                0x172a2b, 0x1b3031, 0x203738, 0x3b5351, 0xe7f0ec, 0xafc5be, 0x2d5348, 0x78d7b4,
            )
        } else {
            (
                0xeef2ef, 0xf8faf8, 0xffffff, 0xd5dfd9, 0x172b2d, 0x48625f, 0xd4eee4, 0x006b58,
            )
        };
        Self {
            canvas: color(canvas),
            surface: color(surface),
            raised: color(raised),
            line: color(line),
            ink: color(ink),
            muted: color(muted),
            selected: color(selected),
            accent: color(accent),
            nav: color(0x142c2e),
            nav_text: color(0xd0dfda),
            nav_muted: color(0x9bb5ac),
            nav_selected: color(0x2c514b),
            mint: color(0x65e4bf),
        }
    }
}

#[derive(Clone, Copy)]
enum UiAction {
    Navigate(Page),
    Select(Resource),
    Open,
    Clear,
    Theme,
    Density,
    Focus,
    Details,
    Refresh,
    Recent,
}

impl Workbench {
    fn dispatch(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::Navigate(page) => self.navigate(page, window, cx),
            UiAction::Select(resource) => self.select_resource(resource, cx),
            UiAction::Open => self.open_selected(window, cx),
            UiAction::Clear => self.clear_search(window, cx),
            UiAction::Theme => self.toggle_theme(cx),
            UiAction::Density => self.toggle_density(cx),
            UiAction::Focus => self.toggle_focus(cx),
            UiAction::Details => self.toggle_details(cx),
            UiAction::Refresh => self.refresh(cx),
            UiAction::Recent => self.toggle_recent(cx),
        }
    }
}

fn page_id(page: Page) -> &'static str {
    match page {
        Page::Home => "home-nav-home",
        Page::Develop => "home-nav-develop",
        Page::Data => "home-nav-data",
        Page::Connect => "home-nav-connect",
        Page::Observe => "home-nav-observe",
        Page::Activity => "home-nav-activity",
        Page::Settings => "home-nav-settings",
    }
}

fn resource_id(resource: Resource) -> &'static str {
    match resource {
        Resource::Repo => "home-resource-repo",
        Resource::Database => "home-resource-database",
        Resource::Connection => "home-resource-connection",
        Resource::Host => "home-resource-host",
    }
}

pub(super) const ACCESS_ICON: &str = "icons/shield.svg";

pub(super) fn page_icon(page: Page) -> &'static str {
    match page {
        Page::Home => "icons/home.svg",
        Page::Develop => "icons/git-branch.svg",
        Page::Data => "icons/database.svg",
        Page::Connect => "icons/api.svg",
        Page::Observe => "icons/gauge.svg",
        Page::Activity => "icons/list-filter.svg",
        Page::Settings => "icons/settings.svg",
    }
}

fn icon(path: &'static str, size: f32, tint: Hsla) -> Icon {
    Icon::default().path(path).size(px(size)).text_color(tint)
}

/// GPUI 按钮统一处理点击、键盘和可见焦点。
fn control(
    id: &'static str,
    label: impl Into<SharedString>,
    action: UiAction,
    palette: Palette,
    cx: &mut Context<Workbench>,
) -> Button {
    let label = label.into();
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(palette.surface)
                .foreground(palette.ink)
                .hover(palette.selected)
                .hover_foreground(palette.ink)
                .active(palette.selected),
        )
        .debug_selector(move || id.into())
        .accessibility_label(label.clone())
        .cursor_pointer()
        .rounded(px(6.0))
        .text_size(px(13.0))
        .focus_visible(move |style| style.border_color(palette.accent).border_2())
        .on_click(cx.listener(move |this, _, window, cx| this.dispatch(action, window, cx)))
}

fn navigation_style(p: Palette, cx: &gpui_kit::App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(p.nav)
        .foreground(p.nav_text)
        .hover(p.nav_selected)
        .hover_foreground(p.nav_text)
        .active(p.nav_selected)
}

fn primary_style(cx: &gpui_kit::App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(color(0x006b58))
        .foreground(color(0xffffff))
        .hover(color(0x005747))
        .hover_foreground(color(0xffffff))
        .active(color(0x004438))
}

fn section_label(label: &'static str, palette: Palette) -> impl IntoElement {
    div()
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(palette.muted)
        .child(label)
}

fn text(label: impl Into<SharedString>, size: f32, color: Hsla) -> impl IntoElement {
    div()
        .min_w_0()
        .whitespace_normal()
        .text_size(px(size))
        .text_color(color)
        .child(label.into())
}

fn title(label: impl Into<SharedString>, size: f32, color: Hsla) -> impl IntoElement {
    div()
        .text_size(px(size))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(color)
        .child(label.into())
}

impl Workbench {
    fn header(&self, narrow: bool, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut controls = h_flex()
            .gap(px(5.0))
            .items_center()
            .when(narrow, |row| row.w_full().flex_wrap().justify_end());
        for (id, label, action) in [
            (
                "home-focus",
                if self.state.focus {
                    "Exit focus"
                } else {
                    "Focus"
                },
                UiAction::Focus,
            ),
            (
                "home-density",
                if self.state.compact {
                    "Comfortable"
                } else {
                    "Compact"
                },
                UiAction::Density,
            ),
            (
                "home-theme",
                if self.state.dark { "Light" } else { "Dark" },
                UiAction::Theme,
            ),
            ("home-refresh", "↻ Refresh", UiAction::Refresh),
        ] {
            controls = controls.child(
                control(id, label, action, p, cx)
                    .custom(navigation_style(p, cx))
                    .flex_none()
                    .h(px(30.0))
                    .px(px(9.0))
                    .bg(p.nav)
                    .border_1()
                    .border_color(p.nav_muted.opacity(0.55))
                    .text_color(p.nav_text)
                    .focus_visible(move |s| s.border_color(p.mint).border_2())
                    .child(label),
            );
        }
        let brand = h_flex()
            .gap(px(if narrow { 5.0 } else { 9.0 }))
            .items_center()
            .child(img(operlith_ui::icons::operlith_header_mark()).size(px(32.0)))
            .child(title("Operlith", 18.0, p.nav_text))
            .child(
                div()
                    .h(px(25.0))
                    .w(px(1.0))
                    .bg(p.nav_muted.opacity(0.5))
                    .mx(px(3.0)),
            )
            .child(
                v_flex()
                    .child(title("Atlas", 13.0, p.nav_text))
                    .when(!narrow, |v| {
                        v.child(text("Demo workspace", 11.0, p.nav_muted))
                    }),
            )
            .child(
                div()
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(p.mint.opacity(0.5))
                    .px(px(if narrow { 5.0 } else { 8.0 }))
                    .py(px(3.0))
                    .text_size(px(10.0))
                    .text_color(p.mint)
                    .child("●  SYNTHETIC · LOCAL PREVIEW"),
            );
        let row = h_flex()
            .debug_selector(|| "home-header".into())
            .w_full()
            .min_h(px(50.0))
            .px(px(if narrow { 10.0 } else { 18.0 }))
            .py(px(5.0))
            .items_center()
            .justify_between()
            .child(brand);
        let header = v_flex().w_full().flex_none().bg(p.nav);
        if narrow {
            header.child(row).child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .px(px(10.0))
                    .pb(px(6.0))
                    .child(controls),
            )
        } else {
            header.child(row.child(controls))
        }
    }

    fn navigation(
        &self,
        narrow: bool,
        slim: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut nav = if narrow {
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .w_full()
                .p(px(5.0))
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .h_full()
                .w(px(if slim { 72.0 } else { 148.0 }))
                .p(px(8.0))
        }
        .debug_selector(|| "home-navigation".into())
        .bg(p.nav);
        if !narrow && !slim {
            nav = nav.child(div().px(px(9.0)).py(px(12.0)).child(text(
                "Workspace",
                11.0,
                p.nav_muted,
            )));
        }
        for page in Page::ALL {
            let selected = self.state.page == page;
            if page == Page::Settings && !narrow && !slim {
                nav = nav.child(
                    div()
                        .mt(px(10.0))
                        .pt(px(12.0))
                        .border_t_1()
                        .border_color(p.nav_muted.opacity(0.4))
                        .px(px(9.0))
                        .child(text("Preferences", 11.0, p.nav_muted)),
                );
            }
            let content = h_flex()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .when(slim && !narrow, |row| {
                    row.flex_col().justify_center().gap(px(2.0))
                })
                .when(narrow, |row| row.justify_center())
                .when(!narrow, |row| {
                    row.child(icon(
                        page_icon(page),
                        17.0,
                        if selected { p.mint } else { p.nav_text },
                    ))
                })
                .child(text(
                    page.title(),
                    if slim && !narrow { 11.0 } else { 13.0 },
                    p.nav_text,
                ));
            let button = control(page_id(page), page.title(), UiAction::Navigate(page), p, cx)
                .custom(navigation_style(p, cx))
                .accessibility_label(if selected {
                    format!("{}, current page", page.title())
                } else {
                    page.title().to_owned()
                })
                .h(px(if narrow {
                    40.0
                } else if slim {
                    52.0
                } else {
                    39.0
                }))
                .px(px(if slim { 5.0 } else { 9.0 }))
                .when(narrow, |b| b.w(px(80.0)))
                .when(!narrow, |b| b.w_full())
                .bg(if selected { p.nav_selected } else { p.nav })
                .border_1()
                .border_color(if selected { p.mint.opacity(0.5) } else { p.nav })
                .focus_visible(move |s| s.border_color(p.mint).border_2())
                .child(content);
            nav = nav.child(button);
        }
        if !narrow && !slim {
            nav = nav.child(div().flex_1()).child(
                v_flex()
                    .px(px(8.0))
                    .py(px(12.0))
                    .gap(px(3.0))
                    .border_t_1()
                    .border_color(p.nav_muted.opacity(0.4))
                    .child(text("OPERLITH", 10.0, p.nav_muted))
                    .child(text("Independent local workstation", 11.0, p.nav_muted)),
            );
        }
        nav
    }
}

impl Workbench {
    fn footer(&self, narrow: bool, p: Palette) -> impl IntoElement + use<> {
        h_flex()
            .debug_selector(|| "home-footer".into())
            .w_full()
            .flex_none()
            .min_h(px(27.0))
            .px(px(12.0))
            .justify_between()
            .items_center()
            .gap(px(8.0))
            .border_t_1()
            .border_color(p.line)
            .bg(p.canvas)
            .child(
                div()
                    .id("operlith-home-status")
                    .role(gpui_kit::Role::Status)
                    .text_size(px(11.0))
                    .text_color(p.muted)
                    .child(self.state.status.clone().unwrap_or_else(|| {
                        format!(
                            "{} workspace · Synthetic preview only",
                            self.state.page.title()
                        )
                    })),
            )
            .when(!narrow, |row| {
                row.child(text(
                    "Local only · AI access off · Native preview",
                    11.0,
                    p.muted,
                ))
            })
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width);
        let narrow = width <= 650.0;
        let slim = width <= 1150.0;
        let stacked_inspector = width <= 900.0;
        let p = Palette::new(self.state.dark);
        let header = self.header(width <= 800.0, p, cx);
        let nav = self.navigation(narrow, slim, p, cx);
        let mut main = v_flex()
            .id("operlith-home-main")
            .debug_selector(|| "home-main".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.main_scroll)
            .px(px(if narrow { 12.0 } else { 20.0 }))
            .py(px(if narrow { 12.0 } else { 20.0 }))
            .gap(px(12.0));
        if stacked_inspector && !self.state.focus {
            main = main.child(
                control(
                    "home-details",
                    if self.state.details {
                        "Hide details"
                    } else {
                        "Details"
                    },
                    UiAction::Details,
                    p,
                    cx,
                )
                .flex_none()
                .h(px(36.0))
                .px(px(10.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.line)
                .text_color(p.ink)
                .child(if self.state.details {
                    "Hide details"
                } else {
                    "Details"
                }),
            );
            if self.state.details {
                main = main.child(self.inspector(p));
            }
        }
        if self.state.page == Page::Home {
            main = main.child(self.home_content(narrow, p, cx));
        } else {
            main = main.child(self.secondary_content(p, cx));
        }
        let mut body = div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(narrow, |body| body.flex_col())
            .when(!narrow, |body| body.flex_row())
            .child(nav)
            .child(
                gpui_kit::base::ScrollBounce::new("operlith-home-scroll", &self.main_scroll, main)
                    .enabled(false)
                    .scroll_wheel(false),
            );
        if !stacked_inspector && !self.state.focus {
            body = body.child(
                div()
                    .id("operlith-home-inspector-panel")
                    .w(px(if slim { 190.0 } else { 238.0 }))
                    .flex_none()
                    .border_l_1()
                    .border_color(p.line)
                    .bg(p.canvas)
                    .overflow_y_scroll()
                    .child(self.inspector(p)),
            );
        }
        div()
            .debug_selector(|| "home-root".into())
            .id("operlith-home")
            .key_context("OperlithHome")
            .track_focus(&self.workspace_focus)
            .on_action(
                cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(p.canvas)
            .text_color(p.ink)
            .child(header)
            .child(body)
            .child(self.footer(narrow, p))
    }
}
