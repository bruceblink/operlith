//! 使用真实 GPUI 视图检查首页的布局、选择和键盘操作。

use gpui_kit::component::Root;
use gpui_kit::{
    AppContext as _, AssetSource as _, Bounds, ElementId, Entity, Focusable as _, KeyDownEvent,
    KeyUpEvent, Keystroke, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size,
};

use super::{
    Workbench,
    state::{Page, Resource},
};

fn open_home(cx: &mut TestAppContext) -> (Entity<Workbench>, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let mut workbench = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| Workbench::new(window, cx));
        workbench = Some(view.clone());
        Root::new(view, window, cx)
    });
    let Some(workbench) = workbench else {
        unreachable!("工作台应创建");
    };
    (workbench, visual)
}

fn bounds(visual: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    let result = visual.debug_bounds(selector);
    assert!(result.is_some(), "应渲染控件 {selector}");
    result.unwrap_or_default()
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let center = bounds(visual, selector).center();
    visual.simulate_click(center, Modifiers::default());
    visual.run_until_parked();
}

fn assert_in_window(
    visual: &mut VisualTestContext,
    selector: &'static str,
    width: f32,
    height: f32,
) {
    let rect = bounds(visual, selector);
    assert!(
        rect.left() >= px(0.0)
            && rect.top() >= px(0.0)
            && rect.right() <= px(width)
            && rect.bottom() <= px(height)
            && rect.size.width > px(0.0)
            && rect.size.height > px(0.0),
        "{selector} 应位于 {width}×{height} 窗口内，实际为 {rect:?}"
    );
}

fn accessible_name(visual: &mut VisualTestContext, selector: &'static str) -> String {
    visual.update(|window, _| {
        let node = gpui_kit::base::test_support::find(window, &[], &ElementId::from(selector));
        let Some(label) = node.and_then(|node| node.label().map(str::to_owned)) else {
            unreachable!("{selector} 应有辅助名称");
        };
        label
    })
}

fn is_focused(visual: &mut VisualTestContext, selector: &'static str) -> bool {
    visual.update(|window, _| {
        gpui_kit::base::test_support::find(window, &[], &ElementId::from(selector))
            .and_then(|node| node.focused())
            .unwrap_or(false)
    })
}

fn press_button_key(visual: &mut VisualTestContext, key: &'static str) {
    let Ok(keystroke) = Keystroke::parse(key) else {
        unreachable!("无效按键 {key}");
    };
    visual.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    visual.simulate_event(KeyUpEvent { keystroke });
    visual.run_until_parked();
}

/// 页面使用的图标应能从应用内嵌资源加载。
#[test]
fn home_icons_load_from_embedded_assets() {
    let paths = Page::ALL.into_iter().map(super::view::page_icon).chain([
        operlith_ui::icons::operlith_header_mark(),
        super::view::ACCESS_ICON,
    ]);
    for path in paths {
        let Ok(Some(data)) = operlith_ui::OperlithAssets.load(path) else {
            unreachable!("无法加载原生页面资源 {path}");
        };
        assert!(
            std::str::from_utf8(&data).is_ok_and(|svg| svg.contains("<svg")),
            "资源 {path} 应为非空 SVG"
        );
    }
}

fn disabled(visual: &mut VisualTestContext, selector: &'static str) -> Option<bool> {
    visual.update(|window, _| {
        gpui_kit::base::test_support::find(window, &[], &ElementId::from(selector))
            .and_then(|node| node.disabled())
    })
}

fn assert_text_fits_button(visual: &mut VisualTestContext, selector: &'static str, label: &str) {
    let button = bounds(visual, selector);
    let text_width = visual.update(|window, _| {
        let style = window.text_style();
        window
            .text_system()
            .layout_line(label, px(13.0), &[style.to_run(label.len())], None)
            .width
    });
    assert!(
        text_width + px(10.0) <= button.size.width,
        "{selector} 的文字 {label} 应完整位于按钮内，按钮 {button:?}，文字宽 {text_width:?}"
    );
    assert!(accessible_name(visual, selector).contains(label));
}

/// 三种窗口宽度都能看到工作空间、搜索和对应导航入口。
#[gpui_kit::test]
fn home_layout_fits_supported_window_sizes(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
        visual.simulate_resize(size(px(width), px(height)));
        visual.run_until_parked();
        for selector in ["home-root", "home-header", "home-main", "home-search-frame"] {
            assert_in_window(visual, selector, width, height);
        }
        click(visual, "home-search-frame");
        let search_focus =
            workbench.read_with(visual, |view, cx| view.search.read(cx).focus_handle(cx));
        assert!(visual.update(|window, _| search_focus.is_focused(window)));
        assert!(!accessible_name(visual, "home-open").is_empty());
        assert!(!accessible_name(visual, "home-resource-repo").is_empty());
        if width > 900.0 {
            for selector in [
                "home-navigation",
                "home-nav-home",
                "home-inspector",
                "home-open",
            ] {
                assert_in_window(visual, selector, width, height);
            }
        }
    }
}

/// 搜索结果、详情与打开目标使用同一个资源，清空搜索恢复原来的选择。
#[gpui_kit::test]
fn home_search_and_open_keep_resource_identity(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    visual.simulate_resize(size(px(1440.0), px(900.0)));
    visual.run_until_parked();
    click(visual, "home-search-frame");
    visual.simulate_keystrokes("postgresql");
    visual.run_until_parked();
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.query.clone()),
        "postgresql"
    );
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.effective()),
        Some(Resource::Database)
    );
    assert!(visual.debug_bounds("home-resource-repo").is_none());
    assert!(accessible_name(visual, "home-resource-database").contains("selected"));
    assert!(accessible_name(visual, "home-open").contains("Data"));

    click(visual, "home-clear");
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.effective()),
        Some(Resource::Repo)
    );
    let search_focus =
        workbench.read_with(visual, |view, cx| view.search.read(cx).focus_handle(cx));
    assert!(visual.update(|window, _| search_focus.is_focused(window)));
    click(visual, "home-resource-connection");
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.effective()),
        Some(Resource::Connection)
    );
    click(visual, "home-search-frame");
    visual.simulate_keystrokes("postgresql");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.page),
        Page::Data
    );
    click(visual, "home-back");
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.page),
        Page::Home
    );
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.effective()),
        Some(Resource::Database)
    );
}

/// 无匹配时不能打开资源，清除筛选后导航和外观按钮仍可使用。
#[gpui_kit::test]
fn home_empty_search_and_preferences_remain_operable(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    visual.simulate_resize(size(px(1024.0), px(768.0)));
    visual.run_until_parked();
    click(visual, "home-search-frame");
    visual.simulate_keystrokes("unmatched");
    visual.run_until_parked();
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.effective()),
        None
    );
    assert_eq!(disabled(visual, "home-open"), Some(true));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.page),
        Page::Home
    );
    click(visual, "home-clear");
    let dark = workbench.read_with(visual, |view, _| view.state.dark);
    click(visual, "home-theme");
    assert_ne!(workbench.read_with(visual, |view, _| view.state.dark), dark);
    click(visual, "home-density");
    assert!(workbench.read_with(visual, |view, _| view.state.compact));
    click(visual, "home-refresh");
    click(visual, "home-nav-activity");
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.page),
        Page::Activity
    );
    assert!(!workbench.read_with(visual, |view, _| view.state.activity.is_empty()));
}

/// 窄窗口开启全部外观选项后，较长的按钮名称和导航仍可访问。
#[gpui_kit::test]
fn compact_header_controls_and_navigation_fit(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    visual.simulate_resize(size(px(360.0), px(640.0)));
    visual.run_until_parked();
    for selector in ["home-focus", "home-density", "home-theme"] {
        click(visual, selector);
    }
    assert!(workbench.read_with(visual, |view, _| {
        view.state.focus && view.state.compact && view.state.dark
    }));
    assert_eq!(accessible_name(visual, "home-focus"), "Exit focus");
    assert_eq!(accessible_name(visual, "home-density"), "Comfortable");
    assert_eq!(accessible_name(visual, "home-theme"), "Light");
    for selector in [
        "home-focus",
        "home-density",
        "home-theme",
        "home-refresh",
        "home-nav-home",
        "home-nav-develop",
        "home-nav-data",
        "home-nav-connect",
        "home-nav-observe",
        "home-nav-activity",
        "home-nav-settings",
    ] {
        assert_in_window(visual, selector, 360.0, 640.0);
    }
    for (selector, page) in [
        ("home-nav-home", Page::Home),
        ("home-nav-develop", Page::Develop),
        ("home-nav-data", Page::Data),
        ("home-nav-connect", Page::Connect),
        ("home-nav-observe", Page::Observe),
        ("home-nav-activity", Page::Activity),
        ("home-nav-settings", Page::Settings),
    ] {
        assert_text_fits_button(visual, selector, page.title());
    }
    click(visual, "home-nav-data");
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.page),
        Page::Data
    );
}

/// 紧邻窄屏、详情和侧栏切换宽度时，导航与顶栏按钮应在窗口内。
#[gpui_kit::test]
fn layout_controls_fit_at_responsive_breakpoints(cx: &mut TestAppContext) {
    let (_, visual) = open_home(cx);
    for width in [650.0, 651.0, 900.0, 901.0, 1150.0, 1151.0] {
        visual.simulate_resize(size(px(width), px(768.0)));
        visual.run_until_parked();
        for selector in [
            "home-focus",
            "home-density",
            "home-theme",
            "home-refresh",
            "home-nav-home",
            "home-nav-settings",
            "home-navigation",
        ] {
            assert_in_window(visual, selector, width, 768.0);
        }
    }
}

/// 展开详情时，最后一条提示必须位于正文标题之前。
fn assert_inspector_precedes_content(visual: &mut VisualTestContext) {
    let last_hint = bounds(visual, "home-inspector-last");
    let heading = bounds(visual, "home-page-heading");
    assert!(
        last_hint.bottom() <= heading.top(),
        "详情提示与正文重叠，提示 {last_hint:?}，标题 {heading:?}"
    );
}

/// 首页、连接和长活动列表都应在详情面板之后显示正文。
#[gpui_kit::test]
fn compact_details_never_overlap_workspace_content(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    visual.simulate_resize(size(px(360.0), px(640.0)));
    visual.run_until_parked();
    for _ in 0..50 {
        click(visual, "home-refresh");
    }
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.activity.len()),
        50
    );
    for (page, selector) in [
        (Page::Home, "home-nav-home"),
        (Page::Connect, "home-nav-connect"),
        (Page::Activity, "home-nav-activity"),
    ] {
        click(visual, selector);
        assert_eq!(workbench.read_with(visual, |view, _| view.state.page), page);
        click(visual, "home-details");
        assert!(workbench.read_with(visual, |view, _| view.state.details));
        assert_inspector_precedes_content(visual);
    }
}

/// 窄窗口通过详情入口查看当前资源，再返回首页。
#[gpui_kit::test]
fn compact_home_details_can_be_opened_and_closed(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    visual.simulate_resize(size(px(360.0), px(640.0)));
    visual.run_until_parked();
    click(visual, "home-details");
    assert!(workbench.read_with(visual, |view, _| view.state.details));
    assert!(visual.debug_bounds("home-inspector").is_some());
    click(visual, "home-details");
    assert!(!workbench.read_with(visual, |view, _| view.state.details));
}

/// 窄窗口中用 Tab 到达打开按钮，焦点应滚入可见区域。
#[gpui_kit::test]
fn compact_home_keyboard_reaches_open_action(cx: &mut TestAppContext) {
    let (workbench, visual) = open_home(cx);
    visual.simulate_resize(size(px(360.0), px(640.0)));
    visual.run_until_parked();
    click(visual, "home-search-frame");
    let mut reached_open = false;
    for _ in 0..40 {
        visual.simulate_keystrokes("tab");
        visual.run_until_parked();
        if is_focused(visual, "home-open") {
            reached_open = true;
            break;
        }
    }
    assert!(reached_open, "Tab 应到达首页打开按钮");
    assert_in_window(visual, "home-open", 360.0, 640.0);
    press_button_key(visual, "enter");
    assert_eq!(
        workbench.read_with(visual, |view, _| view.state.page),
        Page::Develop
    );
}
