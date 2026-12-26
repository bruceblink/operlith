#![cfg(unix)]

use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use operlith_domain::entities::{ConnectionConfig, Query, Value};
use operlith_domain::traits::Driver;
use operlith_infra_sqlite::SqliteDriver;

struct RestorePermissions {
    files: Vec<(PathBuf, Permissions)>,
}

impl RestorePermissions {
    fn new(paths: &[&Path]) -> std::io::Result<Self> {
        let files = paths
            .iter()
            .map(|path| Ok((path.to_path_buf(), fs::metadata(path)?.permissions())))
            .collect::<std::io::Result<Vec<_>>>()?;
        Ok(Self { files })
    }
}

impl Drop for RestorePermissions {
    fn drop(&mut self) {
        for (path, permissions) in &self.files {
            let _ = fs::set_permissions(path, permissions.clone());
        }
    }
}

async fn check_recovery(query: Query, read_again: bool) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let directory = temporary.path().join("database");
    fs::create_dir(&directory)?;
    let file = directory.join("permissions.sqlite3");
    let config = ConnectionConfig::new_sqlite("local", file.to_string_lossy());
    let driver = SqliteDriver::new();
    driver
        .execute(
            &config,
            &Query::new("CREATE TABLE items (id INTEGER PRIMARY KEY, value INTEGER); INSERT INTO items VALUES (1, 7);"),
        )
        .await?;
    driver.evict_pool(&config.id);

    let restore = RestorePermissions::new(&[&file, &directory])?;
    fs::set_permissions(&file, Permissions::from_mode(0o444))?;
    fs::set_permissions(&directory, Permissions::from_mode(0o555))?;
    if OpenOptions::new().write(true).open(&file).is_ok() {
        eprintln!("当前用户可以绕过文件权限，无法验证权限拒绝");
        return Ok(());
    }

    let select = Query::new("SELECT value FROM items WHERE id = 1");
    let initial = driver.execute(&config, &select).await?;
    assert!(matches!(initial.rows[0].values[0], Value::Int(7)));
    assert!(driver.execute(&config, &query).await.is_err());

    if read_again {
        // 只读期间再次查询会打开另一个只读连接。
        let unchanged = driver.execute(&config, &select).await?;
        assert!(matches!(unchanged.rows[0].values[0], Value::Int(7)));
    }

    // 使用独立驱动回读，避免改变待重试连接的状态。
    let observer = SqliteDriver::new();
    let unchanged = observer.execute(&config, &select).await?;
    assert!(matches!(unchanged.rows[0].values[0], Value::Int(7)));
    observer.evict_pool(&config.id);

    drop(restore);
    if read_again {
        // 此时已缓存的连接仍可能只读。失败后再次主动重试可取得新连接。
        assert!(driver.execute(&config, &query).await.is_err());
        let unchanged = observer.execute(&config, &select).await?;
        assert!(matches!(unchanged.rows[0].values[0], Value::Int(7)));
        observer.evict_pool(&config.id);
    }
    driver.execute(&config, &query).await?;
    let recovered = driver.execute(&config, &select).await?;
    assert!(matches!(recovered.rows[0].values[0], Value::Int(8)));
    driver.evict_pool(&config.id);
    Ok(())
}

#[tokio::test]
async fn sqlite_recovers_after_file_permissions_are_restored()
-> Result<(), Box<dyn std::error::Error>> {
    check_recovery(
        Query::new("UPDATE items SET value = value + 1 WHERE id = 1"),
        false,
    )
    .await?;
    check_recovery(
        Query::new("UPDATE items SET value = value + 1 WHERE id = 1 RETURNING value"),
        false,
    )
    .await?;
    check_recovery(
        Query::new("UPDATE items SET value = value + 1 WHERE id = 1").transactional(),
        false,
    )
    .await?;
    check_recovery(
        Query::new("UPDATE items SET value = value + 1 WHERE id = 1"),
        true,
    )
    .await?;
    Ok(())
}

#[tokio::test]
async fn readonly_error_keeps_manual_transaction_open() -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let directory = temporary.path().join("database");
    fs::create_dir(&directory)?;
    let file = directory.join("transaction.sqlite3");
    let config = ConnectionConfig::new_sqlite("local", file.to_string_lossy());
    let driver = SqliteDriver::new();
    driver
        .execute(
            &config,
            &Query::new("CREATE TABLE items (value INTEGER); INSERT INTO items VALUES (7);"),
        )
        .await?;
    driver.evict_pool(&config.id);

    let restore = RestorePermissions::new(&[&file, &directory])?;
    fs::set_permissions(&file, Permissions::from_mode(0o444))?;
    fs::set_permissions(&directory, Permissions::from_mode(0o555))?;
    if OpenOptions::new().write(true).open(&file).is_ok() {
        eprintln!("当前用户可以绕过文件权限，无法验证权限拒绝");
        return Ok(());
    }

    let transaction = driver.begin_transaction(&config).await?;
    let update = Query::new("UPDATE items SET value = value + 1");
    assert!(
        driver
            .execute_in_transaction(&config, &transaction, &update)
            .await
            .is_err()
    );
    let select = Query::new("SELECT value FROM items");
    let unchanged = driver
        .execute_in_transaction(&config, &transaction, &select)
        .await?;
    assert!(matches!(unchanged.rows[0].values[0], Value::Int(7)));
    driver.rollback_transaction(&config, &transaction).await?;
    drop(restore);
    driver.evict_pool(&config.id);
    driver.execute(&config, &update).await?;
    let recovered = driver.execute(&config, &select).await?;
    assert!(matches!(recovered.rows[0].values[0], Value::Int(8)));
    driver.evict_pool(&config.id);
    Ok(())
}
