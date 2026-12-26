//! 进程外插件协议的跨平台测试辅助进程，不属于 Operlith 主程序入口。

use operlith_app::{PluginProcessMessage, PluginReady, PluginResponse, read_frame, write_frame};

#[tokio::main]
async fn main() {
    #[cfg(windows)]
    let fixture_mode = std::env::args().nth(1);
    #[cfg(windows)]
    match fixture_mode.as_deref() {
        Some("--test-tree-child") => {
            let _ = process_tree::run_child().await;
            return;
        }
        Some("--test-tree-leaf") => {
            tokio::time::sleep(std::time::Duration::from_secs(120)).await;
            return;
        }
        _ => {}
    }

    let mut reader = tokio::io::stdin();
    let mut writer = tokio::io::stdout();
    loop {
        let message = match read_frame(&mut reader).await {
            Ok(message) => message,
            Err(_) => return,
        };
        match message {
            PluginProcessMessage::Hello(hello) => {
                if write_frame(
                    &mut writer,
                    &PluginProcessMessage::Ready(PluginReady {
                        protocol_version: hello.protocol_version,
                        plugin_id: hello.plugin_id,
                        api_version: hello.api_version,
                        capabilities: hello.granted_capabilities,
                    }),
                )
                .await
                .is_err()
                {
                    return;
                }
            }
            PluginProcessMessage::Invoke(invoke) => {
                #[cfg(windows)]
                let output = match (fixture_mode.as_deref(), invoke.entry_id.as_str()) {
                    (Some("--test-tree" | "--test-tree-ignore-shutdown"), "spawn-tree") => {
                        match process_tree::spawn_tree().await {
                            Ok(output) => output,
                            Err(_) => return,
                        }
                    }
                    (Some("--test-tree" | "--test-tree-ignore-shutdown"), "stall") => {
                        std::future::pending::<Vec<u8>>().await
                    }
                    _ => invoke.input,
                };
                #[cfg(not(windows))]
                let output = invoke.input;

                if write_frame(
                    &mut writer,
                    &PluginProcessMessage::Response(PluginResponse {
                        request_id: invoke.request_id,
                        ok: true,
                        output,
                        error: None,
                    }),
                )
                .await
                .is_err()
                {
                    return;
                }
            }
            PluginProcessMessage::Shutdown(_) => {
                #[cfg(windows)]
                if fixture_mode.as_deref() == Some("--test-tree-ignore-shutdown") {
                    std::future::pending::<()>().await;
                }
                return;
            }
            _ => return,
        }
    }
}

#[cfg(windows)]
mod process_tree {
    use std::io::{self, Write};
    use std::process::Stdio;

    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::process::Command;

    // The tree is created only after the host's successful handshake. Descendants
    // must not inherit protocol pipes, and have a bounded lifetime if cleanup fails.
    pub(super) async fn spawn_tree() -> io::Result<Vec<u8>> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--test-tree-child")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(false)
            .spawn()?;
        let child_pid = child
            .id()
            .ok_or_else(|| io::Error::other("tree child already exited"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("tree child stdout missing"))?;
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line).await?;
        let leaf_pid: u32 = line.trim().parse().map_err(io::Error::other)?;
        // Dropping this handle intentionally does not terminate the child.
        // Only the host's Job Object should clean up the live descendants.
        Ok(format!("{} {child_pid} {leaf_pid}", std::process::id()).into_bytes())
    }

    pub(super) async fn run_child() -> io::Result<()> {
        let mut leaf = Command::new(std::env::current_exe()?)
            .arg("--test-tree-leaf")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(false)
            .spawn()?;
        let leaf_pid = leaf
            .id()
            .ok_or_else(|| io::Error::other("tree leaf already exited"))?;
        {
            let mut stdout = io::stdout().lock();
            writeln!(stdout, "{leaf_pid}")?;
            stdout.flush()?;
        }
        leaf.wait().await?;
        Ok(())
    }
}
