mod environmental;

use crate::{
    screen_charts::{ChartSeries, history_chart, segmented_meter},
    screen_data::{self as data, Channel},
    screen_style::{accent, empty, heading, palette, section},
    workspace::Data,
};
use gpui_kit::component::{ActiveTheme, tooltip::Tooltip};
use gpui_kit::{prelude::FluentBuilder, *};
use system_pulse_model::{PhysicalUnit, Quantity, Screen};

pub(crate) fn metric(
    id: String,
    label: String,
    value: String,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    div()
        .id(SharedString::from(id.clone()))
        .role(Role::Group)
        .aria_label(label.clone())
        .flex()
        .flex_col()
        .gap_1()
        .min_w(px(135.))
        .flex_1()
        .child(
            div()
                .text_size(px(12.))
                .text_color(palette(cx).muted)
                .child(label),
        )
        .child(
            crate::meters::metric_label(id, value)
                .text_size(px(19.))
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(color),
        )
        .into_any_element()
}

pub(crate) fn stat(channel: &Channel, state: &Data, cx: &App) -> AnyElement {
    let detail = format!(
        "{}\n{}",
        crate::meters::value(channel.latest(state)),
        channel.scope
    );
    let id = format!("screen-stat:{}", channel.sensor);
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .min_w(px(155.))
        .flex_1()
        .tooltip(move |window, cx| Tooltip::new(detail.clone()).build(window, cx))
        .child(metric(
            format!("screen-stat-value:{}", channel.sensor),
            channel.label.clone(),
            channel.value(state),
            palette(cx).text,
            cx,
        ))
        .into_any_element()
}

pub(crate) fn series(channel: &Channel, state: &Data, color: Hsla) -> ChartSeries {
    ChartSeries {
        label: channel.label.clone(),
        samples: channel.samples(state),
        color,
    }
}

pub(crate) fn chart(
    channel: &Channel,
    state: &Data,
    color: Hsla,
    height: f32,
    cx: &App,
) -> AnyElement {
    let range = match channel.quantity {
        Quantity::Percentage => Some((0., 100.)),
        Quantity::Capacity => channel
            .latest(state)
            .and_then(|sample| sample.total)
            .filter(|total| *total > 0.)
            .map(|total| (0., total)),
        _ => None,
    };
    history_chart(
        format!("history:{}", channel.sensor),
        vec![series(channel, state, color)],
        height,
        range,
        cx,
    )
}

pub(crate) fn hero_meter(channel: &Channel, state: &Data, screen: Screen, cx: &App) -> AnyElement {
    let color = accent(screen, cx);
    let value = channel.value(state);
    let ratio = data::current_ratio(channel, state);
    let scale_note = if matches!(channel.quantity, Quantity::Percentage | Quantity::Capacity) {
        channel.label.clone()
    } else {
        format!("{} · 仪表按当前图表范围缩放", channel.label)
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(div().flex_1().min_w_0().child(segmented_meter(
                    format!("level:{}", channel.sensor),
                    ratio,
                    color,
                    false,
                    cx,
                )))
                .child(
                    crate::meters::metric_label(format!("hero:{}", channel.sensor), value)
                        .text_size(px(if channel.quantity == Quantity::Capacity {
                            22.
                        } else {
                            30.
                        }))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(color),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(palette(cx).muted)
                .child(scale_note),
        )
        .into_any_element()
}

pub(crate) fn render(screen: Screen, state: &Data, width: f32, cx: &App) -> AnyElement {
    match screen {
        Screen::Cpu => cpu(state, width, cx),
        Screen::Memory => memory(state, cx),
        Screen::Gpu => gpu(state, width, cx),
        Screen::Disks | Screen::Network => device(screen, state, cx),
        Screen::Energy | Screen::Thermals => environmental::render(screen, state, width, cx),
        _ => Empty.into_any_element(),
    }
}

fn cpu(state: &Data, width: f32, cx: &App) -> AnyElement {
    let color = accent(Screen::Cpu, cx);
    let cores = data::cpu_cores(state);
    let overall = data::find(state, "cpu:host", "usage");
    let columns = ((width + 8.) / 148.).floor().clamp(1., 10.) as usize;
    let cell_width = (width - (columns - 1) as f32 * 8.) / columns as f32;
    let grid = div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .children(cores.iter().map(|core| {
            let index = crate::dashboard::core_number(&core.sensor).unwrap_or(0);
            let clock = data::find(state, "cpu:host", &format!("core-{index}-frequency"));
            div()
                .w(px(cell_width))
                .flex_none()
                .min_w_0()
                .border_1()
                .border_color(color.opacity(0.55))
                .rounded(px(4.))
                .bg(color.opacity(0.025))
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .pt_1()
                        .gap_1()
                        .text_size(px(11.))
                        .child(format!("CPU {index}"))
                        .child(
                            crate::meters::metric_label(
                                format!("core-value:{index}"),
                                core.value(state),
                            )
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(color),
                        ),
                )
                .child(chart(core, state, color, 85., cx))
                .when_some(clock, |view, clock| {
                    view.child(
                        div()
                            .px_2()
                            .pb_1()
                            .text_size(px(10.))
                            .text_color(palette(cx).muted)
                            .child(clock.value(state)),
                    )
                })
        }));
    let stats: Vec<_> = data::monitor_channels(state, "cpu:host")
        .into_iter()
        .filter(|channel| !channel.sensor.contains("/core-"))
        .collect();
    div()
        .flex()
        .flex_col()
        .gap_4()
        .when_some(overall, |view, overall| {
            view.child(hero_meter(&overall, state, Screen::Cpu, cx))
        })
        .child(
            div()
                .text_sm()
                .text_color(palette(cx).muted)
                .child(format!("按逻辑处理器显示使用率 · {} 个趋势图", cores.len())),
        )
        .when(cores.is_empty(), |view| {
            view.child(empty(
                "暂无处理器数据",
                "主机完成首次采样后会显示处理器趋势图。",
                cx,
            ))
        })
        .child(grid)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_4()
                .children(stats.iter().map(|channel| stat(channel, state, cx))),
        )
        .into_any_element()
}

fn memory(state: &Data, cx: &App) -> AnyElement {
    let used = data::find(state, "memory:host", "used");
    let rows = data::monitor_channels(state, "memory:host");
    if rows.is_empty() {
        return empty("内存数据不可用", "主机提供内存读数后会显示趋势图。", cx);
    }
    let color = accent(Screen::Memory, cx);
    div()
        .flex()
        .flex_col()
        .gap_4()
        .when(used.is_none(), |view| {
            view.child(empty(
                "内存使用量已隐藏或不可用",
                "下方会显示其他可用读数。可在 Operlith 系统设置中调整传感器显示状态。",
                cx,
            ))
        })
        .when_some(used, |view, used| {
            view.child(hero_meter(&used, state, Screen::Memory, cx))
                .child(
                    section(cx)
                        .child(heading("内存使用率", 19., cx))
                        .child(chart(&used, state, color, 350., cx)),
                )
        })
        .when_some(
            crate::dashboard::memory_segments(&state.history),
            |view, parts| {
                view.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette(cx).muted)
                                .child("物理内存构成"),
                        )
                        .child(
                            div().flex().gap_4().children(
                                ["其他", "缓存", "缓冲区", "可用"]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(index, label)| {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(12.))
                                            .child(
                                                div()
                                                    .size(px(8.))
                                                    .bg(color
                                                        .opacity([0.95, 0.65, 0.4, 0.16][index])),
                                            )
                                            .child(label)
                                    }),
                            ),
                        )
                        .child(
                            div()
                                .h(px(26.))
                                .w_full()
                                .flex()
                                .rounded(px(4.))
                                .overflow_hidden()
                                .children(parts.into_iter().enumerate().map(|(index, part)| {
                                    div()
                                        .h_full()
                                        .w(relative(part as f32))
                                        .flex_none()
                                        .bg(color.opacity([0.95, 0.65, 0.4, 0.16][index]))
                                })),
                        ),
                )
            },
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_4()
                .children(rows.iter().map(|channel| stat(channel, state, cx))),
        )
        .into_any_element()
}

fn gpu(state: &Data, width: f32, cx: &App) -> AnyElement {
    let Some(id) = data::selected_device(state, Screen::Gpu) else {
        return empty(
            "没有可用的 GPU 数据",
            "系统检测到受支持的 GPU 后，会在此处显示读数。",
            cx,
        );
    };
    let rows = data::gpu_channels(state, &id);
    if rows.is_empty() {
        return empty(
            "GPU 数据不可用",
            "所选 GPU 当前没有可用读数。请在上方选择其他设备。",
            cx,
        );
    }
    let color = accent(Screen::Gpu, cx);
    let usage = rows
        .iter()
        .find(|channel| {
            channel.quantity == Quantity::Percentage && channel.sensor.ends_with("/usage")
        })
        .or_else(|| {
            rows.iter()
                .find(|channel| channel.quantity == Quantity::Percentage)
        });
    let capacity = rows
        .iter()
        .find(|channel| channel.quantity == Quantity::Capacity);
    let others: Vec<_> = rows
        .iter()
        .filter(|channel| {
            usage.is_none_or(|usage| usage.sensor != channel.sensor)
                && capacity.is_none_or(|capacity| capacity.sensor != channel.sensor)
        })
        .collect();
    let cell_width = if width >= 1100. {
        (width - 24.) / 3.
    } else {
        (width - 12.) / 2.
    };
    div()
        .flex()
        .flex_col()
        .gap_4()
        .when_some(usage, |view, usage| {
            view.child(hero_meter(usage, state, Screen::Gpu, cx)).child(
                section(cx)
                    .child(heading("GPU 使用率", 19., cx))
                    .child(chart(usage, state, color, 260., cx)),
            )
        })
        .when_some(capacity, |view, capacity| {
            view.child(
                section(cx)
                    .id(SharedString::from(format!(
                        "gpu-capacity:{}",
                        capacity.sensor
                    )))
                    .role(Role::Group)
                    .aria_label(capacity.label.clone())
                    .child(hero_meter(capacity, state, Screen::Gpu, cx)),
            )
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .children(others.into_iter().map(|channel| {
                    section(cx)
                        .w(px(cell_width))
                        .flex_none()
                        .child(stat(channel, state, cx))
                        .child(chart(channel, state, color, 80., cx))
                })),
        )
        .into_any_element()
}

fn device(screen: Screen, state: &Data, cx: &App) -> AnyElement {
    let Some(id) = data::selected_device(state, screen) else {
        return empty(
            &format!("没有可用的{}数据", screen.title()),
            "检测到设备后，会在上方的选择器中显示。",
            cx,
        );
    };
    let rows = data::monitor_channels(state, &id);
    if rows.is_empty() {
        return empty(
            "所选设备不可用",
            "已保留该设备的选择记录。请在上方选择可用设备。",
            cx,
        );
    }
    let color = accent(screen, cx);
    let rate_rows: Vec<_> = rows
        .iter()
        .filter(|channel| channel.unit == PhysicalUnit::BytesPerSecond)
        .collect();
    let capacity = rows.iter().find(|channel| {
        channel.quantity == Quantity::Capacity
            && channel
                .latest(state)
                .is_some_and(|sample| sample.total.is_some())
    });
    match screen {
        Screen::Disks => {
            crate::screen_device_pages::disk(&rows, capacity, &rate_rows, state, color, cx)
        }
        Screen::Network => crate::screen_device_pages::network(&rows, &rate_rows, state, color, cx),
        _ => unreachable!("device() only renders disk and network screens"),
    }
}
