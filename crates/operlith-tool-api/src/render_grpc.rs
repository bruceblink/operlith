use super::*;

use gpui_kit::component::{
    Disableable as _, button::ButtonVariants as _, scroll::ScrollableElement as _,
};
use gpui_kit::{ClickEvent, FontWeight};

pub(super) fn render_editor(
    view: &ApiView,
    cx: &mut Context<ApiView>,
    theme: &gpui_kit::component::Theme,
) -> gpui_kit::AnyElement {
    let descriptor_label = match &view.grpc_descriptor {
        ApiGrpcDescriptor::Reflection => "Server Reflection".to_string(),
        ApiGrpcDescriptor::FileDescriptorSet { bytes } => {
            format!("FileDescriptorSet · {} bytes", bytes.len())
        }
    };
    let body = v_flex()
        .id("api-grpc-body")
        .debug_selector(|| "api-grpc-body".into())
        .flex_1()
        .min_h_0()
        .min_w_0()
        .gap(px(8.0))
        .child(
            row().child(field(
                "描述文件",
                h_flex()
                    .w_full()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().flex_1().min_w_0().text_sm().child(descriptor_label))
                    .child(
                        operlith_ui::clickable_button("api-grpc-import-proto")
                            .debug_selector(|| "api-grpc-import-proto".into())
                            .xsmall()
                            .ghost()
                            .label("导入 .proto")
                            .disabled(view.importing || view.grpc_discovering)
                            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                view.import_grpc_proto(window, cx);
                            })),
                    )
                    .child(
                        operlith_ui::clickable_button("api-grpc-import-descriptor")
                            .debug_selector(|| "api-grpc-import-descriptor".into())
                            .xsmall()
                            .ghost()
                            .label("导入 DescriptorSet")
                            .disabled(view.importing || view.grpc_discovering)
                            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                view.import_grpc_descriptor(window, cx);
                            })),
                    ),
            )),
        )
        .child(Editor::new(&view.grpc_message).flex_1().min_h(px(180.0)))
        .child(render_catalog(view, cx, theme))
        .into_any_element();
    let metadata = v_flex()
        .id("api-grpc-metadata")
        .debug_selector(|| "api-grpc-metadata".into())
        .w_full()
        .min_w_0()
        .gap(px(8.0))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("自定义 gRPC 元数据"),
        )
        .child(
            row()
                .child(field(
                    "元数据名称",
                    Input::new(&view.grpc_metadata_name).small(),
                ))
                .child(field(
                    "元数据值",
                    Input::new(&view.grpc_metadata_value).small(),
                )),
        )
        .when(
            matches!(&view.request_baseline, Some(ApiRequestSpec::Grpc(spec)) if spec.metadata.len() > 1),
            |metadata| {
                metadata.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("这里只编辑首项，其余元数据保持不变；清空两个输入框只删除首项。"),
                )
            },
        )
        .into_any_element();
    let content = match view.request_tab {
        ApiRequestTab::Body | ApiRequestTab::Params | ApiRequestTab::Headers => body,
        ApiRequestTab::Metadata => metadata,
        ApiRequestTab::Auth => view.auth_editor.render(cx, theme),
        ApiRequestTab::Advanced => super::render_helpers::render_context_editor(view, theme),
    };

    v_flex()
        .id("api-grpc-fields")
        .debug_selector(|| "api-grpc-fields".into())
        .w_full()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .gap(px(8.0))
        .child(super::render::render_request_tabs(view, cx))
        .child(content)
        .into_any_element()
}

fn render_catalog(
    view: &ApiView,
    cx: &mut Context<ApiView>,
    theme: &gpui_kit::component::Theme,
) -> gpui_kit::AnyElement {
    let selected_service = view.grpc_service.read(cx).value().to_string();
    let selected_method = view.grpc_method.read(cx).value().to_string();
    let mut catalog = v_flex()
        .id("api-grpc-catalog")
        .debug_selector(|| "api-grpc-catalog".into())
        .w_full()
        .min_w_0()
        .gap(px(6.0))
        .border_1()
        .border_color(theme.border.opacity(0.82))
        .rounded(theme.radius)
        .bg(theme.secondary)
        .shadow_sm()
        .p(px(8.0))
        .child(
            h_flex()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("服务 / 方法"),
                )
                .child(div().text_xs().text_color(theme.muted_foreground).child(
                    if view.grpc_discovering {
                        "发现中"
                    } else {
                        "Server Reflection"
                    },
                )),
        );

    if view.grpc_services.is_empty() {
        catalog = catalog.child(div().text_xs().text_color(theme.muted_foreground).child(
            if view.grpc_discovering {
                "正在读取 Service 目录"
            } else {
                "暂无 Service 目录"
            },
        ));
    } else {
        let mut catalog_list = v_flex()
            .id("api-grpc-catalog-list-content")
            .debug_selector(|| "api-grpc-catalog-list-content".into())
            .w_full()
            .min_w_0()
            .max_h(px(220.0))
            .overflow_y_scrollbar()
            .gap(px(6.0));
        for (service_index, service) in view.grpc_services.iter().take(32).enumerate() {
            let mut methods = h_flex().w_full().min_w_0().flex_wrap().gap(px(4.0));
            for (method_index, method) in service.methods.iter().take(64).enumerate() {
                let service_name = service.name.clone();
                let method_name = method.name.clone();
                let method_kind = match (method.client_streaming, method.server_streaming) {
                    (false, false) => "Unary",
                    (false, true) => "Server",
                    (true, false) => "Client",
                    (true, true) => "Bidi",
                };
                let selected = selected_service == service_name && selected_method == method_name;
                let selector = format!("api-grpc-method-{service_index}-{method_index}");
                let mut button =
                    operlith_ui::clickable_button(gpui_kit::SharedString::from(selector.clone()))
                        .debug_selector({
                            let selector = selector.clone();
                            move || selector.clone()
                        })
                        .xsmall()
                        .label(format!("{} · {method_kind}", method.name));
                button = if selected {
                    button.primary()
                } else {
                    button.ghost()
                };
                methods = methods.child(button.on_click(cx.listener(
                    move |view, _: &ClickEvent, window, cx| {
                        view.grpc_service.update(cx, |input, cx| {
                            input.set_value(service_name.clone(), window, cx)
                        });
                        view.grpc_method.update(cx, |input, cx| {
                            input.set_value(method_name.clone(), window, cx)
                        });
                        view.notice = Some(("已选择 gRPC Method".into(), false));
                        cx.notify();
                    },
                )));
            }
            catalog_list = catalog_list.child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(service.name.clone()),
                    )
                    .child(methods),
            );
        }
        // debug selector 标记滚动视口；GPUI 会把上面的原始 v_flex 作为可增长的滚动内容。
        catalog = catalog.child(
            div()
                .id("api-grpc-catalog-list-viewport")
                .debug_selector(|| "api-grpc-catalog-list-viewport".into())
                .w_full()
                .min_w_0()
                .max_h(px(220.0))
                .child(catalog_list),
        );
    }
    catalog.into_any_element()
}
