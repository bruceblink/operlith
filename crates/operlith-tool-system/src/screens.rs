//! Fixed reference-based screens over the existing live workspace controller.
use crate::{
    controls::FocusEntry,
    panel::MonitorPanel,
    screen_data,
    screen_style::{self, palette},
    workspace::{Command, Shared, WorkspaceView},
};
use gpui_kit::base::{ElementExt, Scrollbar, ScrollbarMode, Tab};
use gpui_kit::component::{
    ActiveTheme, Disableable, Sizable,
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};
use gpui_kit::{prelude::FluentBuilder, *};
use std::collections::BTreeMap;
use system_pulse_model::Screen;

pub(crate) struct DevicePickerState {
    pub(crate) choices: Vec<screen_data::DeviceChoice>,
    pub(crate) selected: Option<String>,
    pub(crate) label: String,
    pub(crate) accessibility_label: String,
}

/// Keep a saved but missing Energy/Thermals identity visible while leaving available choices selectable.
pub(crate) fn device_picker_state(
    data: &crate::workspace::Data,
    screen: Screen,
) -> DevicePickerState {
    let choices = screen_data::devices(data, screen);
    let selected = screen_data::selected_device(data, screen);
    let selected_choice = choices
        .iter()
        .find(|choice| Some(&choice.id) == selected.as_ref());
    let unavailable = if matches!(screen, Screen::Energy | Screen::Thermals) {
        screen_data::selected_environmental_channel(data, screen)
            .filter(|channel| screen_data::unavailable_detail(channel, data).is_some())
    } else {
        None
    };
    let label = selected_choice
        .map(|choice| choice.label.clone())
        .or_else(|| {
            unavailable
                .as_ref()
                .map(|channel| format!("不可用 · {} · {}", channel.device, channel.label))
        })
        .or_else(|| selected.as_ref().map(|id| format!("不可用 · {id}")))
        .unwrap_or_else(|| {
            if matches!(screen, Screen::Energy | Screen::Thermals) {
                if choices.is_empty() {
                    "没有可用传感器".into()
                } else {
                    "选择传感器".into()
                }
            } else {
                "没有可用设备".into()
            }
        });
    let description = unavailable
        .as_ref()
        .and_then(|channel| screen_data::unavailable_detail(channel, data))
        .or_else(|| {
            selected
                .as_ref()
                .filter(|_| selected_choice.is_none())
                .map(|id| format!("已保存的传感器不可用：{id}"))
        })
        .unwrap_or_else(|| label.clone());
    DevicePickerState {
        choices,
        selected,
        accessibility_label: format!("{}设备：{label}。{description}", screen.title()),
        label,
    }
}

pub struct ApplicationView {
    // Own the sampler, persistence tasks and the legacy layout compatibility state.
    _workspace: Entity<WorkspaceView>,
    pub(crate) screens: Entity<ScreenView>,
}

impl ApplicationView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = cx.new(|cx| WorkspaceView::new(window, cx));
        Self::from_workspace(workspace, window, cx)
    }

    /// Preserve monitoring and saved preferences after the native window closes.
    pub fn detach_window(&mut self, cx: &mut Context<Self>) {
        self._workspace
            .update(cx, |workspace, cx| workspace.detach_window(cx));
    }

    /// Recreate controls against the new native window, retaining sampled history.
    pub fn attach_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._workspace
            .update(cx, |workspace, cx| workspace.attach_window(window, cx));
        let shared = self._workspace.read(cx).shared.clone();
        self.screens = cx.new(|cx| ScreenView::new(shared, window, cx));
        self._workspace.update(cx, |workspace, _| {
            workspace.screen_view = Some(self.screens.downgrade())
        });
        cx.notify();
    }

    pub fn cpu_samples(&self, cx: &App) -> Vec<system_pulse_model::Sample> {
        self._workspace
            .read(cx)
            .shared
            .borrow()
            .history
            .samples("cpu:host", "cpu:host/usage")
            .map(|samples| samples.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn from_workspace(
        workspace: Entity<WorkspaceView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shared = workspace.read(cx).shared.clone();
        let screens = cx.new(|cx| ScreenView::new(shared, window, cx));
        workspace.update(cx, |workspace, _| {
            workspace.screen_view = Some(screens.downgrade())
        });
        Self {
            _workspace: workspace,
            screens,
        }
    }

    #[cfg(test)]
    pub(crate) fn new_fixture(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = cx.new(|cx| WorkspaceView::new_fixture(window, cx));
        Self::from_workspace(workspace, window, cx)
    }
}

impl Render for ApplicationView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.screens.clone())
    }
}

pub(crate) struct ScreenView {
    pub(crate) shared: Shared,
    pub(crate) processes: Entity<MonitorPanel>,
    settings: Entity<crate::settings::SettingsPanel>,
    pub(crate) focus: BTreeMap<Screen, FocusEntry>,
    scrolls: BTreeMap<Screen, ScrollHandle>,
    tab_scroll: ScrollHandle,
    rendered_screen: Screen,
    // The Operlith shell occupies part of the native window; breakpoints use this
    // measured tool width instead of the entire window's viewport.
    content_width: Option<f32>,
}

impl ScreenView {
    fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let monitor = crate::live::presentations()
            .into_iter()
            .find(|monitor| monitor.id == "processes")
            .unwrap_or_else(|| system_pulse_model::MonitorDescriptor {
                id: "processes".into(),
                title: "Processes".into(),
                summary: "count".into(),
                sensors: Vec::new(),
            });
        let processes = cx.new(|cx| MonitorPanel::new_standalone(monitor, shared.clone(), cx));
        let settings = cx.new(|cx| crate::settings::SettingsPanel::new(shared.clone(), cx));
        let active = shared.borrow().session.workspace.screens.active;
        let mut focus: BTreeMap<_, _> = Screen::ALL
            .into_iter()
            .map(|screen| (screen, FocusEntry::new(cx)))
            .collect();
        // Keep the removed Settings screen addressable for old tests and
        // programmatic migration paths, while never exposing it in navigation.
        focus.insert(Screen::Settings, FocusEntry::new(cx));
        focus[&active].handle.focus(window, cx);
        let mut scrolls: BTreeMap<_, _> = Screen::ALL
            .into_iter()
            .map(|screen| (screen, ScrollHandle::default()))
            .collect();
        scrolls.insert(Screen::Settings, ScrollHandle::default());
        Self {
            shared,
            processes,
            settings,
            focus,
            rendered_screen: active,
            content_width: None,
            scrolls,
            tab_scroll: ScrollHandle::default(),
        }
    }

    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        let identities = self.shared.borrow().process_identities();
        let active = self.shared.borrow().session.workspace.screens.active;
        self.processes.update(cx, |panel, cx| {
            crate::live::reconcile_selection(&mut panel.selected, &identities);
            if active == Screen::Processes {
                cx.notify();
            }
        });
        if active == Screen::Settings {
            self.settings
                .update(cx, |settings, cx| settings.refresh(cx));
        }
        cx.notify();
    }

    pub(crate) fn select(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        let owner = self.shared.borrow().owner.clone();
        if let Some(owner) = owner {
            let _ = owner.update(cx, |owner, cx| {
                owner.command(Command::Screen(screen), window, cx)
            });
        }
        cx.notify();
    }

    fn navigation(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.shared.borrow().session.workspace.screens.active;
        let colors = palette(cx);
        let tabs = Screen::ALL.into_iter().enumerate().map(|(index, screen)| {
            let focused = self.focus[&screen].clone();
            // 仅选中页进入 Tab 顺序；隐藏的 Settings 状态回退到 Summary。
            let tab_stop =
                screen == active || (active == Screen::Settings && screen == Screen::Summary);
            let focus_handle = focused.handle.clone().tab_stop(tab_stop);
            let scroll = self.tab_scroll.clone();
            let color = screen_style::accent(screen, cx);
            Tab::new(SharedString::from(format!("screen-tab:{}", screen.id())))
                .accessibility_id(format!("screen-tab:{}", screen.id()))
                .accessibility_label(screen.title())
                .selected(screen == active)
                .set_position(index + 1, Screen::ALL.len())
                .track_focus(&focus_handle)
                .h(px(40.))
                .px_3()
                .flex_none()
                .text_sm()
                .border_b_2()
                .border_color(if screen == active {
                    color
                } else {
                    colors.border
                })
                .bg(if screen == active {
                    colors.selected
                } else {
                    colors.surface
                })
                .text_color(if screen == active {
                    colors.text
                } else {
                    colors.muted
                })
                .hover(move |style| style.bg(colors.raised).text_color(colors.text))
                .focus_visible(move |style| style.bg(colors.selected).border_color(color))
                .debug_selector(move || format!("screen-tab:{}", screen.id()))
                .child(screen.title())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus[&screen].handle.focus(window, cx);
                    this.select(screen, window, cx);
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.control
                        || event.keystroke.modifiers.alt
                        || event.keystroke.modifiers.platform
                    {
                        return;
                    }
                    let next = match event.keystroke.key.as_str() {
                        "left" => screen.adjacent(false),
                        "right" => screen.adjacent(true),
                        "home" => Screen::Summary,
                        "end" => Screen::Processes,
                        "enter" | "space" => screen,
                        _ => return,
                    };
                    this.focus[&next].handle.focus(window, cx);
                    this.select(next, window, cx);
                    cx.stop_propagation();
                }))
                .on_prepaint(move |bounds, window, _| {
                    if focused.entered(window) {
                        crate::controls::reveal(bounds, &scroll);
                        window.refresh();
                    }
                })
        });
        div()
            .h(px(40.))
            .flex_none()
            .bg(colors.surface)
            .child(
                // 使用应用自己的焦点句柄，避免基础 Tabs 的内部 roving-focus 与页面状态分离。
                div()
                    .id("screen-tabs")
                    .accessibility_id("screen-tabs")
                    .role(Role::TabList)
                    .aria_label("系统监控页面")
                    .aria_orientation(Orientation::Horizontal)
                    .flex()
                    .h_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.tab_scroll)
                    .children(tabs),
            )
            .into_any_element()
    }

    fn device_picker(&self, screen: Screen) -> AnyElement {
        let data = self.shared.borrow();
        let DevicePickerState {
            choices,
            selected,
            label,
            accessibility_label,
        } = device_picker_state(&data, screen);
        let owner = data.owner.clone();
        drop(data);
        Button::new(SharedString::from(format!("screen-device:{}", screen.id())))
            .accessibility_id(format!("screen-device:{}", screen.id()))
            .accessibility_label(accessibility_label)
            .small()
            .max_w(px(640.))
            .label(label)
            .disabled(choices.is_empty())
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.scrollable(true).max_h(px(320.));
                for choice in &choices {
                    let id = choice.id.clone();
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(choice.label.clone())
                            .checked(selected.as_ref() == Some(&id))
                            .on_click(move |_, window, cx| {
                                if let Some(owner) = &owner {
                                    let _ = owner.update(cx, |owner, cx| {
                                        owner.command(
                                            Command::ScreenDevice(screen, id.clone()),
                                            window,
                                            cx,
                                        );
                                    });
                                }
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    fn notice(&self, cx: &App) -> Option<String> {
        self.shared
            .borrow()
            .owner
            .as_ref()
            .and_then(|owner| owner.upgrade())
            .map(|owner| owner.read(cx).screen_notice())
            .filter(|notice| !notice.is_empty())
    }
}

impl Render for ScreenView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        let active = self.shared.borrow().session.workspace.screens.active;
        if self.rendered_screen != active {
            // Preset restoration can remove the input that currently owns focus.
            // Move it into the newly visible screen once, without stealing it on ticks.
            self.rendered_screen = active;
            self.focus[&active].handle.focus(window, cx);
        }

        let navigation = self.navigation(cx);
        let picker = active
            .has_device_selection()
            .then(|| self.device_picker(active));
        let notice = self.notice(cx);
        if active == Screen::Summary {
            // Summary displays the top CPU rows as well as the process count.
            self.shared.borrow_mut().prepare_processes();
        }
        let data = self.shared.borrow();
        let width = (self
            .content_width
            .unwrap_or_else(|| window.viewport_size().width.as_f32())
            - 32.)
            .max(320.);
        let interval = match operlith_ui::monitor_settings(cx).refresh_rate {
            operlith_ui::MonitorRefreshRate::HalfSecond => 0.5,
            operlith_ui::MonitorRefreshRate::OneSecond => 1.0,
            operlith_ui::MonitorRefreshRate::TwoSeconds => 2.0,
            operlith_ui::MonitorRefreshRate::FiveSeconds => 5.0,
        };
        let current = data
            .history
            .latest("cpu:host", "cpu:host/usage")
            .is_some_and(|sample| sample.status == system_pulse_model::ReadingStatus::Current);
        let status = if data.snapshot.is_none() {
            "等待系统数据"
        } else if current {
            "实时系统数据"
        } else {
            "数据准备中或更新延迟"
        };
        let status_text = format!(
            "{status} · {} 个可读取进程 · 每 {interval} 秒更新",
            data.process_count()
        );
        let ui_font = cx.theme().font_family.clone();
        let page = match active {
            Screen::Summary => crate::screen_summary::render(&data, width, cx),
            Screen::Processes => self.processes.clone().into_any_element(),
            Screen::Settings => self.settings.clone().into_any_element(),
            _ => crate::screen_pages::render(active, &data, width, cx),
        };
        let rejected = data.session.rejected.is_some();
        let owner = data.owner.clone();
        drop(data);
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_4()
            .py_3()
            .flex_none()
            .child(screen_style::heading(active.title(), 32., cx))
            .when_some(picker, |view, picker| view.child(picker));
        #[cfg(target_os = "windows")]
        let temperatures_enabled = owner
            .as_ref()
            .and_then(|owner| owner.upgrade())
            .is_some_and(|owner| owner.read(cx).cpu_temperatures_enabled());
        #[cfg(target_os = "windows")]
        let header = header.when(active == Screen::Thermals, |view| {
            view.child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("enable-cpu-temperatures")
                            .label("启用 CPU 温度读取…")
                            .disabled(temperatures_enabled)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let owner = this.shared.borrow().owner.clone();
                                if let Some(owner) = owner {
                                    let _ = owner.update(cx, |owner, cx| {
                                        owner.command(Command::EnableCpuTemperatures, window, cx)
                                    });
                                }
                            })),
                    )
                    .child(
                        Button::new("disable-cpu-temperatures")
                            .label("停用 CPU 温度读取")
                            .disabled(!temperatures_enabled)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let owner = this.shared.borrow().owner.clone();
                                if let Some(owner) = owner {
                                    let _ = owner.update(cx, |owner, cx| {
                                        owner.command(Command::DisableCpuTemperatures, window, cx)
                                    });
                                }
                            })),
                    ),
            )
        });
        let scroll = self.scrolls[&active].clone();
        let content = if matches!(active, Screen::Processes | Screen::Settings) {
            div()
                .size_full()
                .px_4()
                .pb_3()
                .child(page)
                .into_any_element()
        } else {
            div()
                .size_full()
                .relative()
                .child(
                    crate::workspace::scroll_viewport(
                        "screen-scroll",
                        format!("screen:{}:viewport", active.id()),
                    )
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(div().px_4().pb_4().child(page)),
                )
                .child(Scrollbar::vertical(&scroll).mode(ScrollbarMode::Always))
                .into_any_element()
        };
        let screen_owner = cx.weak_entity();
        div()
            .id("system-pulse-screens")
            .size_full()
            .flex()
            .flex_col()
            .font_family(ui_font)
            .text_size(px(14.))
            .bg(colors.background)
            .text_color(colors.text)
            .on_prepaint(move |bounds, _, cx| {
                let _ = screen_owner.update(cx, |screen, cx| {
                    let width = bounds.size.width.as_f32();
                    if screen
                        .content_width
                        .is_none_or(|previous| (previous - width).abs() > 0.5)
                    {
                        screen.content_width = Some(width);
                        cx.notify();
                    }
                });
            })
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if event.keystroke.modifiers.control && matches!(key, "tab" | "pageup" | "pagedown")
                {
                    let active = this.shared.borrow().session.workspace.screens.active;
                    let next = active.adjacent(key != "pageup" && !event.keystroke.modifiers.shift);
                    this.focus[&next].handle.focus(window, cx);
                    this.select(next, window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(navigation)
            .child(header)
            .when_some(notice, |view, notice| {
                view.child(div().px_4().pb_2().text_sm().child(notice))
            })
            .when(rejected, |view| {
                view.child(
                    Button::new("accept-screen-recovery")
                        .accessibility_id("accept-screen-recovery")
                        .debug_selector(|| "accept-screen-recovery".into())
                        .label("应用已恢复的设置")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(owner) = &owner {
                                let _ = owner.update(cx, |owner, cx| {
                                    owner.command(Command::Recover, window, cx)
                                });
                            }
                            this.focus[&active].handle.focus(window, cx);
                        })),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!("screen:{}", active.id())))
                    .role(Role::TabPanel)
                    .aria_label(active.title())
                    .accessibility_id(format!("screen:{}", active.id()))
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(content),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(27.))
                    .px_4()
                    .flex_none()
                    .border_t_1()
                    .border_color(colors.border)
                    .bg(colors.surface)
                    .child(div().size(px(6.)).rounded_full().bg(if current {
                        screen_style::accent(Screen::Cpu, cx)
                    } else {
                        colors.muted
                    }))
                    .child(
                        div()
                            .id("screen-status")
                            .role(Role::Status)
                            .aria_label(status_text.clone())
                            .text_xs()
                            .text_color(colors.muted)
                            .child(status_text),
                    ),
            )
    }
}
