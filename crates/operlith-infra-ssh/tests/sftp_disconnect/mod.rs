//! 使用仅绑定回环地址的中继中断本次测试的 SFTP 连接。

#![cfg(unix)]

use std::net::{Ipv4Addr, SocketAddr};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use operlith_domain::entities::{
    OverwritePolicy, RemoteEntryKind, SshProfile, SshProgressFn, SshTransferOutcome,
    TransferCancellation, join_remote_path,
};
use operlith_domain::error::{DomainError, Result};
use operlith_domain::traits::SshDriver as _;
use operlith_infra_ssh::OpenSshDriver;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};

use super::{fixture_from_env, integration_driver};

struct Relay {
    port: u16,
    cut: watch::Sender<bool>,
    blocked: Arc<AtomicBool>,
    stopped: Arc<Mutex<mpsc::Receiver<()>>>,
    task: JoinHandle<()>,
}

impl Relay {
    async fn start(port: u16) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(test_io_error)?;
        let port_local = listener.local_addr().map_err(test_io_error)?.port();
        let upstream = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let (cut, _) = watch::channel(false);
        let (stopped_tx, stopped_rx) = mpsc::channel();
        let cut_for_task = cut.clone();
        let blocked = Arc::new(AtomicBool::new(false));
        let blocked_for_task = blocked.clone();
        let task = tokio::spawn(async move {
            let mut connections = JoinSet::new();
            loop {
                tokio::select! {
                    accepted = listener.accept() => {
                        let Ok((mut client, _)) = accepted else { break };
                        if blocked_for_task.load(Ordering::Acquire) {
                            continue;
                        }
                        let mut cut = cut_for_task.subscribe();
                        let stopped = stopped_tx.clone();
                        connections.spawn(async move {
                            let Ok(mut server) = TcpStream::connect(upstream).await else { return };
                            tokio::select! {
                                _ = tokio::io::copy_bidirectional(&mut client, &mut server) => {}
                                _ = cut.changed() => {
                                    drop(client);
                                    drop(server);
                                    let _ = stopped.send(());
                                }
                            }
                        });
                    }
                    _ = connections.join_next(), if !connections.is_empty() => {}
                }
            }
        });
        Ok(Self {
            port: port_local,
            cut,
            blocked,
            stopped: Arc::new(Mutex::new(stopped_rx)),
            task,
        })
    }

    fn interrupt_on_progress(&self, acknowledged: Arc<AtomicBool>, offline: bool) -> SshProgressFn {
        let cut = self.cut.clone();
        let blocked = self.blocked.clone();
        let stopped = self.stopped.clone();
        let triggered = AtomicBool::new(false);
        Arc::new(move |transferred, total| {
            if transferred > 0 && transferred < total && !triggered.swap(true, Ordering::AcqRel) {
                blocked.store(offline, Ordering::Release);
                cut.send_replace(true);
                if stopped
                    .lock()
                    .is_ok_and(|receiver| receiver.recv_timeout(Duration::from_secs(5)).is_ok())
                {
                    acknowledged.store(true, Ordering::Release);
                }
            }
        })
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn test_io_error(error: std::io::Error) -> DomainError {
    DomainError::Other(format!("测试 I/O 失败：{error}"))
}

// 保留原服务的主机密钥身份。OpenSSH 仍使用驱动传入的严格校验参数。
fn proxy_ssh_wrapper(path: &Path, original: &str, port: u16) -> Result<()> {
    let quoted = original.replace('\'', "'\\''");
    let script =
        format!("#!/bin/sh\nexec '{quoted}' -o 'HostKeyAlias=[127.0.0.1]:{port}' \"$@\"\n");
    std::fs::write(path, script).map_err(test_io_error)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).map_err(test_io_error)
}

#[tokio::test]
async fn interrupted_upload_cleans_temporary_and_can_retry() -> Result<()> {
    run_interrupted_upload(false).await
}

#[tokio::test]
async fn offline_recovery_preserves_failure_and_warns_about_residue() -> Result<()> {
    run_interrupted_upload(true).await
}

async fn run_interrupted_upload(offline: bool) -> Result<()> {
    let Some(fixture) = fixture_from_env()? else {
        return Ok(());
    };
    if fixture.profile.host != "127.0.0.1" {
        return Ok(());
    }
    let Some(port) = fixture.profile.port.filter(|port| *port != 0) else {
        return Ok(());
    };
    let local = tempfile::tempdir().map_err(test_io_error)?;
    let wrapper = local.path().join("ssh-relay");
    proxy_ssh_wrapper(
        &wrapper,
        fixture
            .profile
            .ssh_path
            .as_deref()
            .unwrap_or("/usr/bin/ssh"),
        port,
    )?;
    let relay = Relay::start(port).await?;
    let mut profile = fixture.profile.clone();
    profile.port = Some(relay.port);
    profile.ssh_path = Some(wrapper.to_string_lossy().into_owned());
    let case_name = format!("disconnect-{}", uuid::Uuid::new_v4());
    let directory =
        join_remote_path(&fixture.root, &case_name).map_err(DomainError::InvalidConfig)?;
    let target = join_remote_path(&directory, "target.bin").map_err(DomainError::InvalidConfig)?;
    let sentinel =
        join_remote_path(&directory, "sentinel.bin").map_err(DomainError::InvalidConfig)?;
    let old = local.path().join("old.bin");
    let source = local.path().join("source.bin");
    let contents = vec![0x53; 8 * 1024 * 1024];
    std::fs::write(&old, b"original").map_err(test_io_error)?;
    std::fs::write(&source, &contents).map_err(test_io_error)?;
    let direct = integration_driver();
    let driver = integration_driver();
    direct
        .create_directory(&fixture.profile, &directory)
        .await?;
    let result: Result<()> = async {
        direct
            .upload(
                &fixture.profile,
                &old,
                &target,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                Arc::new(|_, _| {}),
            )
            .await?;
        direct
            .upload(
                &fixture.profile,
                &old,
                &sentinel,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                Arc::new(|_, _| {}),
            )
            .await?;
        let acknowledged = Arc::new(AtomicBool::new(false));
        let interrupted = driver
            .upload(
                &profile,
                &source,
                &target,
                OverwritePolicy::Overwrite,
                TransferCancellation::default(),
                relay.interrupt_on_progress(acknowledged.clone(), offline),
            )
            .await;
        if !acknowledged.load(Ordering::Acquire) {
            return Err(DomainError::Other("上传期间未关闭测试中继".into()));
        }
        verify_interruption(
            &direct,
            &fixture.profile,
            &directory,
            &target,
            &sentinel,
            offline,
            interrupted,
        )
        .await?;
        relay.blocked.store(false, Ordering::Release);
        driver
            .upload(
                &profile,
                &source,
                &target,
                OverwritePolicy::Overwrite,
                TransferCancellation::default(),
                Arc::new(|_, _| {}),
            )
            .await?;
        let download = local.path().join("retrieved.bin");
        direct
            .download(
                &fixture.profile,
                &target,
                &download,
                OverwritePolicy::Refuse,
                TransferCancellation::default(),
                Arc::new(|_, _| {}),
            )
            .await?;
        if std::fs::read(download).map_err(test_io_error)? != contents {
            return Err(DomainError::Other("重连后的文件回读与上传源不一致".into()));
        }
        Ok(())
    }
    .await;
    let cleanup = direct
        .remove(&fixture.profile, &directory, RemoteEntryKind::Directory)
        .await;
    let shutdown = driver.shutdown().await;
    let direct_shutdown = direct.shutdown().await;
    result?;
    cleanup?;
    shutdown?;
    direct_shutdown?;
    Ok(())
}

async fn verify_interruption(
    direct: &OpenSshDriver,
    profile: &SshProfile,
    directory: &str,
    target: &str,
    sentinel: &str,
    offline: bool,
    interrupted: Result<SshTransferOutcome>,
) -> Result<()> {
    let Err(DomainError::ConnectionFailed(message)) = interrupted else {
        return Err(DomainError::Other("中断上传未返回连接错误".into()));
    };
    if offline != message.contains("远程临时文件可能仍存在，请检查目标目录") {
        return Err(DomainError::Other(
            "中断上传的残留提示与恢复状态不符".into(),
        ));
    }
    for path in [target, sentinel] {
        let contents = direct.read_file_preview(profile, path).await?;
        if contents.truncated || contents.bytes != b"original" {
            return Err(DomainError::Other("中断后文件内容发生变化".into()));
        }
    }
    let entries = direct.list_directory(profile, directory).await?;
    let residue = entries
        .entries
        .iter()
        .filter(|entry| entry.path != target && entry.path != sentinel)
        .count();
    if (offline && residue == 0) || (!offline && residue != 0) {
        return Err(DomainError::Other(
            "中断上传后的临时文件状态不符合预期".into(),
        ));
    }
    Ok(())
}
