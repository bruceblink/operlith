//! 使用隔离 OpenSSH 服务检查覆盖、取消、重试和临时文件清理。

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use operlith_domain::entities::{
    OverwritePolicy, RemoteEntryKind, SshProgressFn, TransferCancellation, join_remote_path,
};
use operlith_domain::error::{DomainError, Result};
use operlith_domain::traits::SshDriver;
use operlith_infra_ssh::OpenSshDriver;

use super::{Fixture, fixture_from_env, integration_driver};

fn check(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(DomainError::Other(message.into()))
    }
}

fn io_error(error: std::io::Error) -> DomainError {
    DomainError::Other(format!("本地测试文件操作失败：{error}"))
}

fn child_path(parent: &str, name: &str) -> Result<String> {
    join_remote_path(parent, name).map_err(DomainError::InvalidConfig)
}

fn no_progress() -> SshProgressFn {
    Arc::new(|_, _| {})
}

/// 在第一次收到部分数据后同步取消，记录实际传输量供调用方核验。
fn cancel_after_progress() -> (TransferCancellation, Arc<AtomicU64>, SshProgressFn) {
    let cancellation = TransferCancellation::default();
    let progress_cancellation = cancellation.clone();
    let transferred = Arc::new(AtomicU64::new(0));
    let progress_transferred = transferred.clone();
    let progress = Arc::new(move |bytes, _| {
        if bytes > 0 {
            let _ = progress_transferred.compare_exchange(
                0,
                bytes,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            progress_cancellation.cancel();
        }
    });
    (cancellation, transferred, progress)
}

fn check_cancelled<T>(
    result: Result<T>,
    cancellation: &TransferCancellation,
    transferred: &AtomicU64,
    total: usize,
) -> Result<()> {
    match result {
        Err(DomainError::Cancelled(message)) if message == "传输已取消" => {}
        Err(error) => return Err(DomainError::Other(format!("传输未返回取消类型：{error}"))),
        Ok(_) => return Err(DomainError::Other("取消后传输仍返回成功".into())),
    }
    let bytes = transferred.load(Ordering::Acquire);
    check(
        cancellation.is_cancelled() && bytes > 0 && bytes < total as u64,
        "取消应发生在部分传输完成后",
    )
}

async fn check_remote_files(
    driver: &OpenSshDriver,
    fixture: &Fixture,
    directory: &str,
    expected: &[&str],
) -> Result<()> {
    let listing = driver.list_directory(&fixture.profile, directory).await?;
    let mut names = listing
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    names.sort_unstable();
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    check(names == expected, "远端存在多余临时文件或缺少测试文件")
}

fn check_local_files(directory: &Path, expected: &[&str]) -> Result<()> {
    let mut names = std::fs::read_dir(directory)
        .map_err(io_error)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(io_error)?;
    names.sort_unstable();
    let mut expected = expected
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>();
    expected.sort_unstable();
    check(names == expected, "本地存在多余临时文件或缺少测试文件")
}

async fn finish_case(
    driver: &OpenSshDriver,
    fixture: &Fixture,
    directory: &str,
    result: Result<()>,
) -> Result<()> {
    let cleanup = driver
        .remove(&fixture.profile, directory, RemoteEntryKind::Directory)
        .await;
    let shutdown = driver.shutdown().await;
    result.and(cleanup).and(shutdown)
}

#[tokio::test]
async fn sftp_existing_targets_require_explicit_overwrite() -> Result<()> {
    let Some(fixture) = fixture_from_env()? else {
        return Ok(());
    };
    let driver = integration_driver();
    let directory = child_path(
        &fixture.root,
        &format!("overwrite-{}", uuid::Uuid::new_v4()),
    )?;
    let target = child_path(&directory, "target.bin")?;
    let local = tempfile::tempdir().map_err(io_error)?;
    let source = local.path().join("source.bin");
    let destination = local.path().join("destination.bin");
    let result = async {
        driver
            .create_directory(&fixture.profile, &directory)
            .await?;
        std::fs::write(&source, b"original").map_err(io_error)?;
        driver
            .upload(
                &fixture.profile,
                &source,
                &target,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                no_progress(),
            )
            .await?;
        std::fs::write(&source, b"replacement").map_err(io_error)?;
        let refused = driver
            .upload(
                &fixture.profile,
                &source,
                &target,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                no_progress(),
            )
            .await;
        check(
            matches!(refused, Err(DomainError::Forbidden(_))),
            "覆盖上传应要求确认",
        )?;
        let preview = driver.read_file_preview(&fixture.profile, &target).await?;
        check(preview.bytes == b"original", "拒绝覆盖后远程文件发生变化")?;
        let outcome = driver
            .upload(
                &fixture.profile,
                &source,
                &target,
                OverwritePolicy::Overwrite,
                TransferCancellation::default(),
                no_progress(),
            )
            .await?;
        check(outcome.warnings.is_empty(), "远程覆盖后有清理警告")?;
        let preview = driver.read_file_preview(&fixture.profile, &target).await?;
        check(preview.bytes == b"replacement", "远程覆盖回读不一致")?;

        std::fs::write(&destination, b"local original").map_err(io_error)?;
        let refused = driver
            .download(
                &fixture.profile,
                &target,
                &destination,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                no_progress(),
            )
            .await;
        check(
            matches!(refused, Err(DomainError::Forbidden(_))),
            "覆盖下载应要求确认",
        )?;
        check(
            std::fs::read(&destination).map_err(io_error)? == b"local original",
            "拒绝覆盖后本地文件发生变化",
        )?;
        driver
            .download(
                &fixture.profile,
                &target,
                &destination,
                OverwritePolicy::Overwrite,
                TransferCancellation::default(),
                no_progress(),
            )
            .await?;
        check(
            std::fs::read(&destination).map_err(io_error)? == b"replacement",
            "本地覆盖回读不一致",
        )?;
        check_remote_files(&driver, &fixture, &directory, &["target.bin"]).await?;
        check_local_files(local.path(), &["source.bin", "destination.bin"])
    }
    .await;
    finish_case(&driver, &fixture, &directory, result).await
}

#[tokio::test]
async fn sftp_cancelled_transfers_preserve_targets_and_allow_retry() -> Result<()> {
    let Some(fixture) = fixture_from_env()? else {
        return Ok(());
    };
    let driver = integration_driver();
    let directory = child_path(&fixture.root, &format!("cancel-{}", uuid::Uuid::new_v4()))?;
    let target = child_path(&directory, "target.bin")?;
    let local = tempfile::tempdir().map_err(io_error)?;
    let source = local.path().join("source.bin");
    let destination = local.path().join("destination.bin");
    let payload = (0..1024 * 1024)
        .map(|index| (index % 251) as u8)
        .collect::<Vec<_>>();
    let result = async {
        driver
            .create_directory(&fixture.profile, &directory)
            .await?;
        std::fs::write(&source, b"remote original").map_err(io_error)?;
        driver
            .upload(
                &fixture.profile,
                &source,
                &target,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                no_progress(),
            )
            .await?;
        std::fs::write(&source, &payload).map_err(io_error)?;
        let (cancel, transferred, progress) = cancel_after_progress();
        let result = driver
            .upload(
                &fixture.profile,
                &source,
                &target,
                OverwritePolicy::Overwrite,
                cancel.clone(),
                progress,
            )
            .await;
        check_cancelled(result, &cancel, &transferred, payload.len())?;
        let preview = driver.read_file_preview(&fixture.profile, &target).await?;
        check(
            preview.bytes == b"remote original",
            "取消上传后远程目标发生变化",
        )?;
        check_remote_files(&driver, &fixture, &directory, &["target.bin"]).await?;
        driver
            .upload(
                &fixture.profile,
                &source,
                &target,
                OverwritePolicy::Overwrite,
                TransferCancellation::default(),
                no_progress(),
            )
            .await?;

        let archive = local.path().join("archive.tar.gz");
        std::fs::write(&archive, b"archive original").map_err(io_error)?;
        let (cancel, transferred, progress) = cancel_after_progress();
        let result = driver
            .download_directory(
                &fixture.profile,
                &directory,
                &archive,
                OverwritePolicy::Overwrite,
                cancel.clone(),
                progress,
            )
            .await;
        check_cancelled(result, &cancel, &transferred, payload.len())?;
        check(
            std::fs::read(&archive).map_err(io_error)? == b"archive original",
            "取消目录下载后本地归档发生变化",
        )?;
        check_local_files(local.path(), &["source.bin", "archive.tar.gz"])?;
        std::fs::remove_file(archive).map_err(io_error)?;

        std::fs::write(&destination, b"local original").map_err(io_error)?;
        let (cancel, transferred, progress) = cancel_after_progress();
        let result = driver
            .download(
                &fixture.profile,
                &target,
                &destination,
                OverwritePolicy::Overwrite,
                cancel.clone(),
                progress,
            )
            .await;
        check_cancelled(result, &cancel, &transferred, payload.len())?;
        check(
            std::fs::read(&destination).map_err(io_error)? == b"local original",
            "取消下载后本地目标发生变化",
        )?;
        check_local_files(local.path(), &["source.bin", "destination.bin"])?;
        driver
            .download(
                &fixture.profile,
                &target,
                &destination,
                OverwritePolicy::Overwrite,
                TransferCancellation::default(),
                no_progress(),
            )
            .await?;
        check(
            std::fs::read(&destination).map_err(io_error)? == payload,
            "重试下载回读不一致",
        )?;
        check_remote_files(&driver, &fixture, &directory, &["target.bin"]).await?;
        check_local_files(local.path(), &["source.bin", "destination.bin"])
    }
    .await;
    finish_case(&driver, &fixture, &directory, result).await
}
