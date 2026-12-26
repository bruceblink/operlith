#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::Path;
#[cfg(unix)]
use std::process::Command;

use operlith_app::{PluginProcessConfig, PluginProcessHost};
use operlith_domain::{
    MAX_PLUGIN_PACKAGE_SHA256_BYTES, PluginCapability, PluginId, PluginPackageManifest,
};
use sha2::{Digest, Sha256};
use tempfile::{TempDir, tempdir};

fn manifest(entrypoint: &str) -> PluginPackageManifest {
    PluginPackageManifest::new(
        PluginId::new("example.process").unwrap(),
        "Example process",
        "1.0.0",
        entrypoint,
        "a".repeat(MAX_PLUGIN_PACKAGE_SHA256_BYTES),
    )
    .with_capabilities([PluginCapability::new("ui.entry")])
}

/// 去除测试辅助进程的调试段，避免 Debug 构建体积掩盖插件包上限验收。
#[cfg(unix)]
fn strip_fixture_debug_symbols(path: &Path) {
    let status = Command::new("strip")
        .arg("-S")
        .arg(path)
        .status()
        .expect("strip test helper binary");
    assert!(status.success(), "strip test helper binary failed");
}

fn prepare_fixture() -> (TempDir, PluginProcessConfig) {
    let helper = Path::new(env!("CARGO_BIN_EXE_operlith-plugin-helper"));
    let package = tempdir().unwrap();
    let entrypoint = if cfg!(windows) {
        "helper.exe"
    } else {
        "helper"
    };
    let entrypoint_path = package.path().join(entrypoint);
    fs::copy(helper, &entrypoint_path).unwrap();
    #[cfg(unix)]
    strip_fixture_debug_symbols(&entrypoint_path);
    let helper_bytes = fs::read(&entrypoint_path).unwrap();
    let mut hasher = Sha256::new();
    hasher.update(entrypoint.as_bytes());
    hasher.update([0]);
    hasher.update(helper_bytes);
    hasher.update([0]);
    let mut descriptor = manifest(entrypoint);
    descriptor.package_sha256 = hex::encode(hasher.finalize());
    let config = PluginProcessConfig::new(package.path(), descriptor)
        .with_granted_capabilities([PluginCapability::new("ui.entry")]);
    (package, config)
}

#[tokio::test]
async fn host_starts_real_helper_process_invokes_and_closes() {
    let (_package, config) = prepare_fixture();
    let host = PluginProcessHost::start(config).await.unwrap();

    let result = host
        .invoke("echo", b"hello process".to_vec())
        .await
        .unwrap();
    assert_eq!(result, b"hello process");
    assert!(host.stderr_tail().is_empty());
    host.shutdown().await.unwrap();
}

#[cfg(windows)]
mod windows_tree {
    use std::time::Duration;

    use operlith_app::PluginProcessError;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    use super::*;

    // Keep kernel handles open from before cleanup until after verification.
    // Checking a PID after cleanup alone would allow PID reuse to skew the result.
    struct LiveProcess {
        pid: u32,
        handle: HANDLE,
    }

    impl LiveProcess {
        fn open(pid: u32) -> Self {
            let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }
                .expect("open fixture process for synchronization");
            let process = Self { pid, handle };
            assert!(
                unsafe { WaitForSingleObject(process.handle, 0) } == WAIT_TIMEOUT,
                "fixture process {pid} was not alive before cleanup"
            );
            process
        }

        fn assert_exited(&self) {
            assert!(
                unsafe { WaitForSingleObject(self.handle, 5_000) } == WAIT_OBJECT_0,
                "fixture process {} did not exit after host cleanup",
                self.pid
            );
        }
    }

    impl Drop for LiveProcess {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }

    async fn start_tree(mode: &str) -> (TempDir, PluginProcessHost, Vec<LiveProcess>) {
        let (package, mut config) = prepare_fixture();
        config = config.with_args([mode]);
        config.handshake_timeout = Duration::from_secs(15);
        config.invoke_timeout = Duration::from_secs(15);
        let host = PluginProcessHost::start(config).await.unwrap();
        let response = host.invoke("spawn-tree", Vec::new()).await.unwrap();
        let response = String::from_utf8(response).unwrap();
        let pids: Vec<u32> = response
            .split_whitespace()
            .map(|pid| pid.parse().unwrap())
            .collect();
        assert_eq!(pids.len(), 3, "expected entry, child and grandchild");
        assert!(
            pids.iter()
                .all(|&pid| pid != 0 && pid != std::process::id())
        );
        assert!(pids[0] != pids[1] && pids[0] != pids[2] && pids[1] != pids[2]);
        let processes = pids.into_iter().map(LiveProcess::open).collect();
        (package, host, processes)
    }

    #[tokio::test]
    async fn windows_job_reaps_tree_on_graceful_shutdown() {
        let (_package, host, processes) = start_tree("--test-tree").await;
        host.shutdown().await.unwrap();
        for process in &processes {
            process.assert_exited();
        }
    }

    #[tokio::test]
    async fn windows_job_reaps_tree_on_invoke_timeout() {
        let (_package, host, processes) = start_tree("--test-tree").await;
        assert!(matches!(
            host.invoke("stall", Vec::new()).await,
            Err(PluginProcessError::InvokeTimeout)
        ));
        assert!(matches!(
            host.invoke("echo", Vec::new()).await,
            Err(PluginProcessError::Closed)
        ));
        for process in &processes {
            process.assert_exited();
        }
    }

    #[tokio::test]
    async fn windows_job_reaps_tree_on_shutdown_timeout() {
        let (_package, host, processes) = start_tree("--test-tree-ignore-shutdown").await;
        assert!(matches!(
            host.shutdown().await,
            Err(PluginProcessError::ShutdownTimeout)
        ));
        for process in &processes {
            process.assert_exited();
        }
    }

    #[tokio::test]
    async fn windows_job_reaps_tree_on_host_drop() {
        let (_package, host, processes) = start_tree("--test-tree").await;
        drop(host);
        for process in &processes {
            process.assert_exited();
        }
    }
}
