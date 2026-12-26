use super::*;
use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use operlith_domain::entities::{ColumnKind, ColumnType};

#[path = "../table_designer_attribute_tests.rs"]
mod table_designer_attribute_tests;
#[path = "../table_designer_sqlite_tests.rs"]
mod table_designer_sqlite_tests;

fn column(name: &str, raw_type: &str, nullable: bool) -> Column {
    Column {
        name: name.into(),
        data_type: ColumnType {
            kind: ColumnKind::Other,
            raw_type: raw_type.into(),
        },
        nullable,
        default_value: None,
        is_primary_key: false,
        comment: None,
        ordinal_position: None,
        is_auto_increment: false,
        generation_expression: None,
        generated_storage: None,
        identity_generation: None,
    }
}

struct DesignerDialogTestHost {
    designer: Entity<TableDesigner>,
}

impl gpui_kit::Render for DesignerDialogTestHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        div().relative().size_full().child(self.designer.clone())
    }
}

fn designer(
    driver: DriverKind,
    columns: Vec<Column>,
    cx: &mut TestAppContext,
) -> (Entity<TableDesigner>, &mut gpui_kit::VisualTestContext) {
    designer_with_table_state(driver, columns, None, cx)
}

fn designer_with_table_state(
    driver: DriverKind,
    columns: Vec<Column>,
    table_has_rows: Option<bool>,
    cx: &mut TestAppContext,
) -> (Entity<TableDesigner>, &mut gpui_kit::VisualTestContext) {
    let mut designer = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            TableDesigner::new(
                TableDesignerConfig {
                    driver,
                    schema: "public".into(),
                    table: "users".into(),
                    columns,
                    table_has_rows,
                    loading: false,
                    ddl_loading: false,
                    on_execute: Rc::new(|_, _, _, _| true),
                    on_rename: Rc::new(|_, _, _, _, _, _| true),
                },
                window,
                cx,
            )
        });
        designer = Some(view.clone());
        gpui_kit::component::Root::new(view, window, cx)
    });
    let Some(designer) = designer else {
        unreachable!("测试窗口应创建表设计器")
    };
    (designer, visual_cx)
}

#[gpui_kit::test]
fn designer_toolbars_and_field_scroll_stay_inside_narrow_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx): (Entity<TableDesigner>, &mut VisualTestContext) =
        designer(DriverKind::Mysql, vec![column("id", "int", false)], cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            designer.table_name.update(cx, |input, cx| {
                input.set_value("a_narrow_table_name", window, cx)
            });
            designer.add_field(window, cx);
        });
    });
    cx.simulate_resize(size(px(360.0), px(620.0)));
    designer.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    let content = cx
        .debug_bounds("table-designer-content")
        .expect("表设计器内容应渲染");
    let top_toolbar = cx
        .debug_bounds("table-designer-top-toolbar")
        .expect("表设计器顶部工具栏应渲染");
    let save = cx
        .debug_bounds("table-designer-save-name")
        .expect("表名保存按钮应渲染");
    let show_ddl = cx
        .debug_bounds("table-designer-show-ddl")
        .expect("DDL 切换按钮应渲染");
    let field_scroll = cx
        .debug_bounds("table-designer-fields-h-scroll")
        .expect("字段横向滚动区域应渲染");
    let field_content = cx
        .debug_bounds("table-designer-fields-content")
        .expect("字段内容应渲染");

    for bounds in [top_toolbar, field_scroll] {
        assert!(
            bounds.origin.x >= content.origin.x,
            "{bounds:?} / {content:?}"
        );
        assert!(
            bounds.right() <= content.right(),
            "{bounds:?} / {content:?}"
        );
    }
    for button in [save, show_ddl] {
        assert!(button.origin.x >= top_toolbar.origin.x);
        assert!(button.right() <= top_toolbar.right());
        assert!(button.origin.y >= top_toolbar.origin.y);
        assert!(button.bottom() <= top_toolbar.bottom());
    }
    assert!(save.right() <= show_ddl.origin.x || show_ddl.right() <= save.origin.x);
    assert!(field_content.right() > field_scroll.right());
}

#[path = "scroll_tests.rs"]
mod scroll_tests;

#[gpui_kit::test]
fn ddl_preview_stays_inside_compact_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut designer_entity = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let designer = cx.new(|cx| {
            TableDesigner::new(
                TableDesignerConfig {
                    driver: DriverKind::Mysql,
                    schema: "public".into(),
                    table: "users".into(),
                    columns: vec![column("id", "int", false)],
                    table_has_rows: None,
                    loading: false,
                    ddl_loading: false,
                    on_execute: Rc::new(|_, _, _, _| true),
                    on_rename: Rc::new(|_, _, _, _, _, _| true),
                },
                window,
                cx,
            )
        });
        designer_entity = Some(designer.clone());
        let host = cx.new(|_| DesignerDialogTestHost { designer });
        gpui_kit::component::Root::new(host, window, cx)
    });
    let Some(designer) = designer_entity else {
        unreachable!("测试窗口应创建表设计器")
    };
    designer.update(cx, |designer, cx| {
        designer.show_ddl = true;
        designer.set_ddl("CREATE TABLE users (id INT);".into(), cx);
    });
    cx.update(|window, app| {
        let content = designer.clone();
        window.open_dialog(app, move |dialog, window, _| {
            let content = content.clone();
            dialog
                .title(
                    div()
                        .debug_selector(|| "table-designer-dialog-title".into())
                        .child("修改表 · public.users"),
                )
                .close_button(false)
                .width(operlith_ui::responsive_dialog_width(window, 1080.0))
                .max_h(operlith_ui::responsive_dialog_max_height(window))
                .margin_top(operlith_ui::responsive_dialog_top(window))
                .content(move |body, _, _| body.child(content.clone()))
        });
    });
    cx.run_until_parked();

    for (width, height) in [(360.0, 240.0), (360.0, 620.0), (1024.0, 620.0)] {
        cx.simulate_resize(size(px(width), px(height)));
        cx.run_until_parked();

        let title = cx
            .debug_bounds("table-designer-dialog-title")
            .expect("表设计器弹框标题应渲染");
        let ddl_scroll = cx
            .debug_bounds("table-designer-ddl-scroll")
            .expect("DDL 预览滚动区域应渲染");
        let actions = cx
            .debug_bounds("table-designer-bottom-toolbar")
            .expect("表设计器底部操作区应渲染");
        assert!(title.origin.y >= px(0.0));
        assert!(title.bottom() <= px(height));
        assert!(ddl_scroll.origin.y >= title.bottom());
        assert!(
            ddl_scroll.bottom() <= px(height),
            "DDL 预览滚动区域不能越出窗口：ddl={ddl_scroll:?}, actions={actions:?}"
        );
        assert!(
            actions.origin.y >= ddl_scroll.bottom(),
            "底部操作区不能覆盖 DDL 预览：ddl={ddl_scroll:?}, actions={actions:?}"
        );
        assert!(
            actions.bottom() <= px(height),
            "表设计器底部操作区不能越出窗口：{actions:?}"
        );
    }
}

#[gpui_kit::test]
fn unchanged_columns_do_not_generate_sql(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Mysql, vec![column("id", "int", false)], cx);

    let result = cx.update(|_, app| designer.read(app).change_sql(app));

    assert_eq!(result, Err(NO_CHANGES.into()));
    assert!(!cx.update(|_, app| designer.read(app).has_changes(app)));
}

#[gpui_kit::test]
fn closing_changed_designer_requires_confirmation(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Mysql, Vec::new(), cx);

    let unchanged_can_close =
        cx.update(|_, app| designer.update(app, |designer, cx| designer.allow_dialog_close(cx)));
    assert!(unchanged_can_close);

    cx.update(|window, app| {
        designer.update(app, |designer, cx| designer.add_field(window, cx));
    });
    let changed_can_close =
        cx.update(|_, app| designer.update(app, |designer, cx| designer.allow_dialog_close(cx)));

    assert!(!changed_can_close);
    assert!(cx.update(|_, app| designer.read(app).discard_confirming));
}

#[gpui_kit::test]
fn added_fields_receive_unique_names(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(
        DriverKind::Mysql,
        vec![column("new_column", "varchar(255)", true)],
        cx,
    );
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            designer.add_field(window, cx);
            designer.add_field(window, cx);
        });
    });

    let names = cx.update(|_, app| {
        designer
            .read(app)
            .fields
            .iter()
            .map(|field| field.name.read(app).value().to_string())
            .collect::<Vec<_>>()
    });

    assert_eq!(names, ["new_column", "new_column_2", "new_column_3"]);
}

#[gpui_kit::test]
fn duplicate_field_names_are_rejected(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(
        DriverKind::Mysql,
        vec![
            column("first_name", "varchar(255)", true),
            column("last_name", "varchar(255)", true),
        ],
        cx,
    );
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            designer.fields[1]
                .name
                .update(cx, |input, cx| input.set_value("first_name", window, cx));
        });
    });

    let error = cx
        .update(|_, app| designer.read(app).change_sql(app))
        .expect_err("重复字段名必须阻止 SQL 生成");

    assert!(error.contains("字段名 first_name 重复"));
}

#[gpui_kit::test]
fn table_rename_uses_database_dialect(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    for (driver, expected) in [
        (
            DriverKind::Mysql,
            "RENAME TABLE `public`.`users` TO `public`.`members`;",
        ),
        (
            DriverKind::Postgres,
            "ALTER TABLE \"public\".\"users\" RENAME TO \"members\";",
        ),
        (
            DriverKind::Sqlite,
            "ALTER TABLE \"public\".\"users\" RENAME TO \"members\";",
        ),
    ] {
        let (designer, visual_cx) = designer(driver, Vec::new(), cx);
        visual_cx.update(|window, app| {
            designer.update(app, |designer, cx| {
                designer
                    .table_name
                    .update(cx, |input, cx| input.set_value("members", window, cx));
            });
        });

        let sql = visual_cx
            .update(|_, app| designer.read(app).rename_sql(app))
            .expect("改表名应生成 SQL");
        assert_eq!(sql, expected);
    }
}

#[gpui_kit::test]
fn table_name_change_is_not_included_in_field_sql(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Mysql, Vec::new(), cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            designer
                .table_name
                .update(cx, |input, cx| input.set_value("members", window, cx));
        });
    });

    let (field_sql, table_changed, fields_changed) = cx.update(|_, app| {
        let designer = designer.read(app);
        (
            designer.change_sql(app),
            designer.has_table_name_change(app),
            designer.has_field_changes(app),
        )
    });

    assert_eq!(field_sql, Err(NO_CHANGES.into()));
    assert!(table_changed);
    assert!(!fields_changed);
}

#[gpui_kit::test]
fn mysql_add_column_uses_mysql_dialect(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Mysql, Vec::new(), cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| designer.add_field(window, cx));
    });

    let sql = cx
        .update(|_, app| designer.read(app).change_sql(app))
        .expect("新增字段应生成 SQL");

    assert_eq!(
        sql,
        "ALTER TABLE `public`.`users` ADD COLUMN `new_column` VARCHAR(255) NULL;"
    );
}

#[gpui_kit::test]
fn sqlite_add_column_uses_sqlite_dialect(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Sqlite, Vec::new(), cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| designer.add_field(window, cx));
    });

    let sql = cx
        .update(|_, app| designer.read(app).change_sql(app))
        .expect("SQLite 新增字段应生成 SQL");

    assert_eq!(
        sql,
        "ALTER TABLE \"public\".\"users\" ADD COLUMN \"new_column\" VARCHAR(255) NULL;"
    );
}

#[gpui_kit::test]
fn sqlite_rejects_in_place_type_changes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Sqlite, vec![column("name", "TEXT", true)], cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            designer.fields[0]
                .data_type
                .update(cx, |input, cx| input.set_value("INTEGER", window, cx));
        });
    });

    let error = cx
        .update(|_, app| designer.read(app).change_sql(app))
        .expect_err("SQLite 类型变化必须要求重建表");
    assert!(error.contains("SQLite 字段 name 只支持重命名"));
}

#[gpui_kit::test]
fn mysql_batches_multiple_column_changes_into_one_alter(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Mysql, Vec::new(), cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            designer.add_field(window, cx);
            designer.add_field(window, cx);
        });
    });

    let sql = cx
        .update(|_, app| designer.read(app).change_sql(app))
        .expect("多个字段应生成 SQL");

    assert_eq!(sql.matches("ALTER TABLE").count(), 1);
    assert_eq!(sql.matches("ADD COLUMN").count(), 2);
    assert!(sql.contains(",\n    ADD COLUMN"));
}

#[gpui_kit::test]
fn postgres_changes_emit_separate_alter_statements(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (designer, cx) = designer(DriverKind::Postgres, vec![column("name", "text", true)], cx);
    cx.update(|window, app| {
        designer.update(app, |designer, cx| {
            let field = &mut designer.fields[0];
            field.nullable = false;
            field
                .comment
                .update(cx, |input, cx| input.set_value("显示名称", window, cx));
        });
    });

    let sql = cx
        .update(|_, app| designer.read(app).change_sql(app))
        .expect("修改字段应生成 SQL");

    assert_eq!(
        sql,
        "ALTER TABLE \"public\".\"users\" ALTER COLUMN \"name\" SET NOT NULL;\n\
             COMMENT ON COLUMN \"public\".\"users\".\"name\" IS '显示名称';"
    );
}

#[test]
fn default_value_semantics_choose_expected_colors() {
    let keyword = gpui_kit::red();
    let number = gpui_kit::green();
    let string = gpui_kit::blue();
    let constant = gpui_kit::white();

    assert_eq!(
        default_value_color("CURRENT_TIMESTAMP", keyword, number, string, constant),
        keyword
    );
    assert_eq!(
        default_value_color("42.5", keyword, number, string, constant),
        number
    );
    assert_eq!(
        default_value_color("'draft'", keyword, number, string, constant),
        string
    );
}

#[test]
fn many_fields_use_fixed_visible_row_count() {
    assert_eq!(visible_field_rows(14, false), MAX_VISIBLE_FIELD_ROWS);
    assert_eq!(visible_field_rows(14, true), 5);
    assert_eq!(visible_field_rows(0, false), 1);
}
