//! 共享工作台表面与标题组件。
//!
//! 这些组件提供工具页面共用的层级、间距和主题令牌。性能监控页面继续使用
//! `pulse_ui` 中的专用组件，其他工具使用本模块保持一致的工作区外观。

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    Div, InteractiveElement as _, ParentElement as _, SharedString, Styled as _,
    prelude::FluentBuilder as _, px,
};

/// 创建可在窄窗口换行的通用工具栏。调用方可补充对齐方式和内边距。
pub fn responsive_toolbar() -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .min_h(px(crate::workbench::WORKBENCH_TOOLBAR_HEIGHT))
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
}

/// 创建工具页面的顶部标题和操作区域。
pub fn workbench_header(cx: &gpui_kit::App) -> Div {
    let theme = cx.theme();
    h_flex()
        .debug_selector(|| "workbench-header".into())
        .w_full()
        .min_w_0()
        .min_h(px(crate::workbench::WORKBENCH_TOOLBAR_HEIGHT))
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
        .px(px(18.0))
        .py(px(10.0))
        .border_b_1()
        .border_color(theme.border.opacity(0.72))
        .bg(theme.background)
}

/// 创建工具页面的标签和操作工具栏。
pub fn workbench_toolbar(cx: &gpui_kit::App) -> Div {
    let theme = cx.theme();
    h_flex()
        .debug_selector(|| "workbench-toolbar".into())
        .w_full()
        .min_w_0()
        .min_h(px(crate::workbench::WORKBENCH_TOOLBAR_HEIGHT))
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(theme.border.opacity(0.72))
        .bg(theme.background)
}

/// 创建统一的工作区面板表面。
pub fn workbench_panel(cx: &gpui_kit::App) -> Div {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .min_w_0()
        .min_h_0()
        .items_stretch()
        .p(px(14.0))
        .border_1()
        .border_color(theme.border.opacity(0.82))
        .rounded(theme.radius)
        .bg(theme.secondary)
        .shadow_sm()
}

/// 创建统一的面板标题，允许调用方继续添加右侧操作。
pub fn workbench_section_heading(
    title: impl Into<SharedString>,
    subtitle: Option<impl Into<SharedString>>,
    cx: &gpui_kit::App,
) -> Div {
    workbench_section_heading_with_theme(title, subtitle, cx.theme())
}

/// 使用已有主题令牌创建面板标题，适合已有渲染函数传入主题引用的页面。
pub fn workbench_section_heading_with_theme(
    title: impl Into<SharedString>,
    subtitle: Option<impl Into<SharedString>>,
    theme: &gpui_kit::component::Theme,
) -> Div {
    v_flex()
        .w_full()
        .min_w_0()
        .gap(px(3.0))
        .child(
            gpui_kit::div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(title.into()),
        )
        .when_some(subtitle, |heading, subtitle| {
            heading.child(
                gpui_kit::div()
                    .min_w_0()
                    .whitespace_normal()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(subtitle.into()),
            )
        })
}
