//! 对象存储账号列表的窄窗口布局回归测试。

use std::sync::Arc;

use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, px, size};
use operlith_domain::entities::{CloudProvider, ManualBucket, ObjectStorageAccount};
use operlith_ui::Mode;

use super::super::account_sort::{AccountSort, AccountSortColumn};
use super::{add_form_window, add_workspace_window, service};

fn assert_inside(
    parent: gpui_kit::Bounds<gpui_kit::Pixels>,
    child: gpui_kit::Bounds<gpui_kit::Pixels>,
    label: &str,
) {
    assert!(
        child.origin.x >= parent.origin.x
            && child.origin.y >= parent.origin.y
            && child.right() <= parent.right()
            && child.bottom() <= parent.bottom(),
        "{label} 越出父容器：parent={parent:?}, child={child:?}"
    );
}

fn click_selector(visual: &mut VisualTestContext, selector: &'static str) {
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} 应可点击"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

fn selector(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

/// 账号行中的固定徽标和操作组在窄窗口内应换行，而不是推出列表内容区。
#[gpui_kit::test]
fn account_rows_stay_inside_supported_window_widths(cx: &mut TestAppContext) {
    let (view, cx) = add_workspace_window(cx, service());
    cx.run_until_parked();

    let mut account = ObjectStorageAccount::new(
        "production-account-with-a-long-name",
        CloudProvider::AliyunOss,
    );
    account.read_only = true;
    account.manual_buckets = vec![
        ManualBucket::new("logs-bucket", "cn-hangzhou"),
        ManualBucket::new("archive-bucket", "cn-hangzhou"),
    ];
    let account_key = account.id.to_string();
    let row_selector = selector(format!("object-account-row-{account_key}"));
    let name_selector = selector(format!("object-account-row-name-{account_key}"));
    let actions_selector = selector(format!("object-account-row-actions-{account_key}"));
    let edit_selector = selector(format!("object-account-row-edit-{account_key}"));
    let delete_selector = selector(format!("object-account-row-delete-{account_key}"));
    let primary_selector = selector(format!("object-account-row-primary-{account_key}"));
    let metadata_selector = selector(format!("object-account-row-metadata-{account_key}"));
    view.update(cx, |view, cx| {
        view.accounts = Arc::new(vec![account]);
        view.loading = false;
        view.management_visible = true;
        cx.notify();
    });

    for (width, manual_count_visible) in [
        (360.0, false),
        (640.0, false),
        (768.0, false),
        (1024.0, true),
        (1440.0, true),
    ] {
        cx.simulate_resize(size(px(width), px(720.0)));
        cx.run_until_parked();

        let row = cx.debug_bounds(row_selector).expect("对象存储账号行应渲染");
        assert!(
            row.origin.x >= px(0.0) && row.right() <= px(width),
            "对象存储账号行不能越出窗口：row={row:?}, width={width}"
        );

        let name = cx
            .debug_bounds(name_selector)
            .expect("账号名称应使用稳定选择器渲染");
        let actions = cx
            .debug_bounds(actions_selector)
            .expect("账号操作组应使用稳定选择器渲染");
        assert_inside(row, name, "对象存储账号名称");
        assert_inside(row, actions, "对象存储账号操作组");
        let edit = cx
            .debug_bounds(edit_selector)
            .expect("编辑账号操作必须参与命中布局");
        let delete = cx
            .debug_bounds(delete_selector)
            .expect("删除账号操作必须参与命中布局");
        assert_inside(actions, edit, "对象存储编辑操作");
        assert_inside(actions, delete, "对象存储删除操作");
        if width < 600.0 {
            assert_eq!(row.size.height, px(74.0), "窄行必须保留固定两行高度");
            let primary = cx.debug_bounds(primary_selector).expect("窄行第一行应渲染");
            let metadata = cx
                .debug_bounds(metadata_selector)
                .expect("窄行第二行应渲染");
            assert_inside(row, primary, "对象存储账号窄行主行");
            assert_inside(row, metadata, "对象存储账号窄行元数据行");
            assert!(
                primary.bottom() <= metadata.top(),
                "窄行主行必须位于元数据行上方：primary={primary:?}, metadata={metadata:?}"
            );
            assert!(
                name.right() <= actions.left(),
                "长账号名称不能覆盖窄行操作按钮：name={name:?}, actions={actions:?}"
            );
            assert!(
                cx.debug_bounds("object-account-provider-0")
                    .is_some_and(|provider| {
                        provider.right()
                            <= cx
                                .debug_bounds("object-account-read-only-0")
                                .expect("只读状态应位于服务商信息之后")
                                .left()
                    }),
                "窄行中的服务商和只读状态必须保持独立"
            );
        } else {
            assert_eq!(row.size.height, px(56.0), "宽行必须保持统一行高");
            assert!(
                cx.debug_bounds(primary_selector).is_none()
                    && cx.debug_bounds(metadata_selector).is_none(),
                "宽行不应渲染窄屏两行结构"
            );
            let provider = cx
                .debug_bounds("object-account-provider-0")
                .expect("宽行服务商列应渲染");
            let read_only = cx
                .debug_bounds("object-account-read-only-0")
                .expect("宽行状态列应渲染");
            assert!(
                name.right() <= provider.left() && provider.right() <= read_only.left(),
                "账号名称、服务商和状态列不能互相覆盖：name={name:?}, provider={provider:?}, status={read_only:?}"
            );
            if width < 900.0 {
                assert!(
                    read_only.right() <= actions.left(),
                    "中等宽度的状态列不能覆盖行操作：status={read_only:?}, actions={actions:?}"
                );
            }
        }

        for selector in [
            "object-account-provider-0",
            "object-account-provider-icon-0",
            "object-account-read-only-0",
        ] {
            let child = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("{selector} 应渲染"));
            assert_inside(row, child, selector);
        }
        assert_inside(
            row,
            cx.debug_bounds(actions_selector)
                .expect("稳定账号操作组应渲染"),
            "对象存储账号操作组",
        );
        if manual_count_visible {
            let count = cx
                .debug_bounds("object-account-bucket-count-0")
                .expect("Bucket 数量应在宽窗口显示");
            assert_inside(row, count, "对象存储 Bucket 数量");
            let read_only = cx
                .debug_bounds("object-account-read-only-0")
                .expect("只读状态列应渲染");
            assert!(
                read_only.right() <= count.left() && count.right() <= actions.left(),
                "Bucket 数量不得覆盖只读状态或行操作：status={read_only:?}, count={count:?}, actions={actions:?}"
            );
        } else {
            assert!(
                cx.debug_bounds("object-account-bucket-count-0").is_none(),
                "窄窗口不应强行显示 Bucket 数量列"
            );
        }
    }
}

#[gpui_kit::test]
fn account_table_sort_headers_toggle_and_preserve_selected_identity(cx: &mut TestAppContext) {
    let (view, visual) = add_workspace_window(cx, service());
    let mut selected_account = ObjectStorageAccount::new(
        "Production archive account with a long name",
        CloudProvider::TencentCos,
    );
    selected_account.manual_buckets = vec![operlith_domain::entities::ManualBucket::new(
        "logs-bucket",
        "us-east-1",
    )];
    let selected_id = selected_account.id.clone();
    let accounts = vec![
        selected_account,
        ObjectStorageAccount::new("Alpha", CloudProvider::AliyunOss),
    ];
    view.update(visual, |view, cx| {
        view.accounts = Arc::new(accounts);
        view.selected_account_id = Some(selected_id.clone());
        view.loading = false;
        view.management_visible = true;
        cx.notify();
    });
    visual.simulate_resize(size(px(1024.0), px(768.0)));
    visual.run_until_parked();

    for selector in [
        "object-account-table-sort-name",
        "object-account-table-sort-provider",
        "object-account-table-sort-status",
        "object-account-table-sort-buckets",
    ] {
        visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} 应显示为可操作的排序表头"));
    }

    click_selector(visual, "object-account-table-sort-name");
    assert_eq!(
        visual.update(|_, app| view.read(app).account_sort),
        Some(AccountSort {
            column: AccountSortColumn::Name,
            ascending: true,
        })
    );
    click_selector(visual, "object-account-table-sort-name");
    assert_eq!(
        visual.update(|_, app| view.read(app).account_sort),
        Some(AccountSort {
            column: AccountSortColumn::Name,
            ascending: false,
        })
    );
    click_selector(visual, "object-account-table-sort-provider");
    assert_eq!(
        visual.update(|_, app| {
            let view = view.read(app);
            (view.account_sort, view.selected_account_id.clone())
        }),
        (
            Some(AccountSort {
                column: AccountSortColumn::Provider,
                ascending: true,
            }),
            Some(selected_id.clone()),
        )
    );
    view.update(visual, |view, cx| {
        view.selected_account_id = None;
        cx.notify();
    });
    let edit_action = selector(format!("object-account-row-edit-{selected_id}"));
    click_selector(visual, edit_action);
    assert_eq!(
        visual.update(|_, app| view.read(app).selected_account_id.clone()),
        Some(selected_id.clone()),
        "排序后点击行操作必须选中该账号的稳定 ID"
    );
    assert!(
        visual.update(|_, app| view.read(app).account_form_subscription.is_some()),
        "排序后选中行的编辑操作应打开对应账号表单"
    );
    assert_eq!(
        visual.update(|_, app| view.read(app).selected_account_id.clone()),
        Some(selected_id),
        "编辑操作必须保留稳定账号 ID"
    );
}

#[gpui_kit::test]
fn account_form_stays_inside_compact_window_and_keeps_actions_visible(cx: &mut TestAppContext) {
    let (_, cx) = add_form_window(cx, service());

    for height in [240.0, 640.0] {
        cx.simulate_resize(size(px(360.0), px(height)));
        cx.run_until_parked();

        let viewport = size(px(360.0), px(height));
        let body = cx
            .debug_bounds("object-account-form-body")
            .expect("紧凑窗口应保留可滚动账号表单主体");
        let footer = cx
            .debug_bounds("object-account-form-footer")
            .expect("紧凑窗口应保留账号表单底部操作区");
        assert!(body.origin.x >= px(0.0) && body.right() <= viewport.width);
        assert!(
            footer.origin.x >= px(0.0)
                && footer.right() <= viewport.width
                && footer.origin.y >= px(0.0)
                && footer.bottom() <= viewport.height,
            "底部操作区必须留在 {height}px 视口内：{footer:?}"
        );

        for selector in [
            "object-provider-tencent-cos",
            "object-provider-aliyun-oss",
            "object-provider-s3-compatible",
            "object-account-name-field",
            "object-access-key-id-field",
            "object-manual-bucket-field",
        ] {
            let bounds = cx
                .debug_bounds(selector)
                .expect("账号表单控件应在紧凑窗口中参与布局");
            assert!(
                bounds.origin.x >= px(0.0) && bounds.right() <= viewport.width,
                "{selector} 越出窗口：{bounds:?}"
            );
        }
    }
}

/// 验证账号管理的 Pulse 标题、响应式工具栏和轻量列表面板不越出客户区。
#[gpui_kit::test]
fn account_manager_uses_shared_page_hierarchy_at_supported_widths(cx: &mut TestAppContext) {
    let (view, cx) = add_workspace_window(cx, service());
    let accounts: Vec<_> = (0..32)
        .map(|index| {
            let provider = if index % 2 == 0 {
                CloudProvider::AliyunOss
            } else {
                CloudProvider::TencentCos
            };
            ObjectStorageAccount::new(format!("account-{index:02}"), provider)
        })
        .collect();
    let last_account_key = accounts[31].id.to_string();
    let last_row_selector = selector(format!("object-account-row-{last_account_key}"));
    view.update(cx, |view, cx| {
        view.accounts = Arc::new(accounts);
        view.loading = false;
        view.management_visible = true;
        cx.notify();
    });

    for mode in [Mode::Light, Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        for (width, height) in [
            (360.0, 640.0),
            (640.0, 768.0),
            (768.0, 768.0),
            (1024.0, 768.0),
            (1440.0, 900.0),
        ] {
            cx.simulate_resize(size(px(width), px(height)));
            cx.run_until_parked();

            let title = cx
                .debug_bounds("object-account-page-title")
                .expect("账号管理页标题应显示");
            let toolbar = cx
                .debug_bounds("object-account-toolbar")
                .expect("账号管理工具栏应显示");
            let search = cx
                .debug_bounds("object-account-search-input")
                .expect("账号搜索框应显示");
            let create = cx
                .debug_bounds("object-new-account")
                .expect("新建账号入口应显示");
            let list = cx
                .debug_bounds("object-account-list-body")
                .expect("账号列表主体应显示");
            let table_header = if width >= 900.0 {
                Some(
                    cx.debug_bounds("object-account-table-header")
                        .expect("宽窗口账号列表应显示表头"),
                )
            } else {
                None
            };
            if width >= 900.0 {
                for selector in [
                    "object-account-table-sort-name",
                    "object-account-table-sort-provider",
                    "object-account-table-sort-status",
                    "object-account-table-sort-buckets",
                ] {
                    cx.debug_bounds(selector)
                        .unwrap_or_else(|| panic!("{selector} 应在宽窗口显示"));
                }
            }
            let scroll = cx
                .debug_bounds("object-account-list-scroll")
                .expect("账号行应保留面板内的滚动区域");
            let last_row = cx
                .debug_bounds(last_row_selector)
                .expect("长账号列表末行应参与布局");

            for (name, bounds) in [
                ("title", title),
                ("toolbar", toolbar),
                ("search", search),
                ("create", create),
                ("list", list),
            ] {
                assert!(
                    bounds.left() >= px(0.0),
                    "{name} exceeds left edge: {bounds:?}"
                );
                assert!(
                    bounds.right() <= px(width),
                    "{name} exceeds right edge: {bounds:?}"
                );
                assert!(
                    bounds.bottom() <= px(height),
                    "{name} exceeds bottom edge: {bounds:?}"
                );
            }
            assert!(
                scroll.origin.x >= list.origin.x
                    && scroll.origin.y >= list.origin.y
                    && scroll.right() <= list.right()
                    && scroll.bottom() > list.bottom(),
                "长列表的滚动内容应在面板内部延伸并由视口裁切：list={list:?}, scroll={scroll:?}"
            );
            assert!(
                list.size.height >= px(400.0) && scroll.size.height >= px(380.0),
                "账号列表和内部滚动区域应填充剩余工作区：list={list:?}, scroll={scroll:?}"
            );
            assert!(
                last_row.origin.y >= scroll.origin.y && last_row.bottom() > list.bottom(),
                "长列表末行应位于可滚动视口之后：last_row={last_row:?}, scroll={scroll:?}"
            );
            assert!(title.bottom() <= toolbar.top(), "标题应位于工具栏上方");
            assert!(toolbar.bottom() <= list.top(), "工具栏应位于账号列表上方");
            assert!(search.right() <= create.left(), "新建入口不得覆盖搜索框");
            assert!(
                list.size.height >= px(400.0),
                "账号列表面板应填充标题区下方的剩余空间：{list:?} at {width}x{height}"
            );
            if let Some(table_header) = table_header {
                assert_inside(list, table_header, "对象存储账号表头");
                for selector in [
                    "object-account-table-sort-name",
                    "object-account-table-sort-provider",
                    "object-account-table-sort-status",
                    "object-account-table-sort-buckets",
                    "object-account-table-header-actions",
                ] {
                    let column = cx
                        .debug_bounds(selector)
                        .unwrap_or_else(|| panic!("{selector} 应作为表头控件渲染"));
                    assert_inside(table_header, column, selector);
                }
            }
        }
    }
}

/// Empty accounts should keep the Pulse panel and setup action inside supported layouts.
#[gpui_kit::test]
fn empty_account_state_stays_inside_supported_window_sizes_and_themes(cx: &mut TestAppContext) {
    let (view, cx) = add_workspace_window(cx, service());
    view.update(cx, |view, cx| {
        view.accounts = Arc::new(Vec::new());
        view.loading = false;
        view.management_visible = true;
        cx.notify();
    });

    for mode in [Mode::Light, Mode::Dark] {
        cx.update(|_, app| operlith_ui::apply_theme(mode, app));
        for (width, height) in [(360.0, 640.0), (1024.0, 768.0), (1440.0, 900.0)] {
            cx.simulate_resize(size(px(width), px(height)));
            cx.run_until_parked();

            let body = cx
                .debug_bounds("object-account-empty-body")
                .expect("账号空状态主体应渲染");
            let panel = cx
                .debug_bounds("object-account-empty-state")
                .expect("账号空状态应使用 Pulse 面板");
            let title = cx
                .debug_bounds("object-account-empty-title")
                .expect("账号空状态标题应渲染");
            let description = cx
                .debug_bounds("object-account-empty-description")
                .expect("账号空状态说明应渲染");
            let action = cx
                .debug_bounds("object-account-empty-cta")
                .expect("新建账号操作应渲染");

            assert_inside(body, panel, "对象存储账号空状态面板");
            assert_inside(panel, title, "对象存储账号空状态标题");
            assert_inside(panel, description, "对象存储账号空状态说明");
            assert_inside(panel, action, "对象存储账号空状态操作");
            assert!(
                panel.size.width <= px(480.0) && panel.size.height >= px(220.0),
                "空状态面板应保持有界尺寸：panel={panel:?}"
            );
            assert!(
                title.bottom() <= description.top() && description.bottom() <= action.top(),
                "空状态应保留标题、说明、操作顺序：title={title:?}, description={description:?}, action={action:?}"
            );
        }
    }
}
