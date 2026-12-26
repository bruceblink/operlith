//! Exercise SQLite permission failures through the query tab's retry action.

use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{Entity, VisualTestContext};
use operlith_domain::entities::{DriverKind, Query};
use operlith_domain::traits::Driver;
use operlith_infra_sqlite::SqliteDriver;

use super::*;

/// Restores the original permissions before the temporary directory is removed.
struct RestorePermissions(Vec<(PathBuf, Permissions)>);

impl RestorePermissions {
    fn new(paths: &[&Path]) -> std::io::Result<Self> {
        paths
            .iter()
            .map(|path| Ok((path.to_path_buf(), fs::metadata(path)?.permissions())))
            .collect::<std::io::Result<Vec<_>>>()
            .map(Self)
    }
}

impl Drop for RestorePermissions {
    fn drop(&mut self) {
        for (path, permissions) in &self.0 {
            let _ = fs::set_permissions(path, permissions.clone());
        }
    }
}

fn wait_for_query(tab: &Entity<QueryTab>, cx: &mut VisualTestContext) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        cx.run_until_parked();
        if !tab.read_with(cx, |tab, _| tab.running) {
            return;
        }
        assert!(Instant::now() < deadline, "查询未在期限内完成");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui_kit::test]
fn sqlite_readonly_error_can_be_retried_without_replaying_writes(cx: &mut TestAppContext) {
    // SQLite and the SQL runtime wake the GPUI task from external threads.
    cx.executor().allow_parking();
    let temporary = tempfile::tempdir().expect("临时目录");
    let directory = temporary.path().join("database");
    fs::create_dir(&directory).expect("数据库目录");
    let file = directory.join("feedback.sqlite3");
    let config = ConnectionConfig::new_sqlite("测试连接", file.to_string_lossy());
    let driver = Arc::new(SqliteDriver::new());
    futures::executor::block_on(driver.execute(
        &config,
        &Query::new("CREATE TABLE items (id INTEGER PRIMARY KEY, value INTEGER); INSERT INTO items VALUES (1, 7);"),
    ))
    .expect("初始化数据库");
    driver.evict_pool(&config.id);

    let permissions = RestorePermissions::new(&[&file, &directory]).expect("保存权限");
    fs::set_permissions(&file, Permissions::from_mode(0o444)).expect("设置只读文件");
    fs::set_permissions(&directory, Permissions::from_mode(0o555)).expect("设置只读目录");
    if OpenOptions::new().write(true).open(&file).is_ok() {
        eprintln!("当前用户可以绕过文件权限，无法验证拒写");
        return;
    }

    cx.update(gpui_kit::component::init);
    let mut drivers: HashMap<DriverKind, Arc<dyn Driver>> = HashMap::new();
    drivers.insert(DriverKind::Sqlite, driver.clone());
    let service = Arc::new(ConnectionService::new(drivers, Arc::new(NoopStorage)));
    let (tab, cx) = cx.add_window_view(|window, cx| {
        QueryTab::new(
            service,
            "权限恢复",
            Some(config.clone()),
            SchemaCache::new_shared(),
            operlith_ui::ResultMemoryBudget::default(),
            window,
            cx,
        )
    });
    let sql = "UPDATE items SET value = value + 1 WHERE id = 1";
    tab.update_in(cx, |tab, window, cx| {
        tab.editor.update(cx, |editor, cx| {
            editor.set_value(sql.to_string(), window, cx);
        });
        tab.handle_run(window, cx);
    });
    wait_for_query(&tab, cx);
    tab.read_with(cx, |tab, cx| {
        assert!(matches!(
            tab.result.read(cx).state(),
            ResultState::Error(message) if message.contains("readonly") || message.contains("只读")
        ));
        assert_eq!(tab.editor.read(cx).value().to_string(), sql);
    });
    let retry = cx.debug_bounds("sql-result-retry").expect("重试按钮");
    assert!(cx.debug_bounds("sql-result-error-scroll").is_some());
    let observer = SqliteDriver::new();
    let select = Query::new("SELECT value FROM items WHERE id = 1");
    let unchanged = futures::executor::block_on(observer.execute(&config, &select)).expect("回读");
    assert!(matches!(unchanged.rows[0].values[0], Value::Int(7)));
    observer.evict_pool(&config.id);

    drop(permissions);
    cx.simulate_click(retry.center(), Modifiers::default());
    wait_for_query(&tab, cx);
    tab.read_with(cx, |tab, cx| {
        assert!(matches!(tab.result.read(cx).state(), ResultState::Ok(_)));
        assert_eq!(tab.editor.read(cx).value().to_string(), sql);
    });
    let recovered = futures::executor::block_on(observer.execute(&config, &select)).expect("回读");
    assert!(matches!(recovered.rows[0].values[0], Value::Int(8)));
    observer.evict_pool(&config.id);
    driver.evict_pool(&config.id);
}
