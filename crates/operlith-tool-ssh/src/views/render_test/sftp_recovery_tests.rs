//! 通过隔离 OpenSSH 服务和实际 GPUI 任务行验证断线后的主动恢复。

use std::future::Future;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use operlith_domain::entities::{
    OverwritePolicy, RemoteCapabilityState, RemoteEntryKind, RemoteOperatingSystem, SshAuthMode,
    TransferStatus, join_remote_path,
};
use operlith_infra_ssh::OpenSshDriver;

use super::*;

fn run_io<F: Future>(future: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("测试计时器");
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(90), future)
            .await
            .expect("测试 I/O 超时")
    })
}

struct RecoveryFixture {
    direct: SshProfile,
    relay: SshProfile,
    directory: String,
    control: PathBuf,
}

impl RecoveryFixture {
    fn from_env() -> Self {
        let required = |key: &str| std::env::var(key).unwrap_or_else(|_| panic!("缺少 {key}"));
        assert_eq!(required("OPERLITH_TEST_SSH_HOST"), "127.0.0.1");
        let root = required("OPERLITH_TEST_SSH_ROOT");
        operlith_domain::entities::validate_remote_path(&root).expect("测试根目录");
        assert!(root.starts_with('/') && root.to_ascii_lowercase().contains("operlith"));
        assert_ne!(root, "/");
        let mut direct = SshProfile::new("隔离恢复测试", "127.0.0.1");
        direct.port = Some(required("OPERLITH_TEST_SSH_PORT").parse().expect("端口"));
        direct.username = required("OPERLITH_TEST_SSH_USER");
        direct.auth_mode = SshAuthMode::KeyFile;
        direct.key_path = Some(required("OPERLITH_TEST_SSH_KEY_PATH"));
        direct.ssh_path = Some(required("OPERLITH_TEST_SSH_PATH"));
        let directory =
            join_remote_path(&root, &format!("ui-recovery-{}", direct.id)).expect("测试目录");
        direct.initial_directory = Some(root);
        direct.validate().expect("测试连接");
        let mut relay = direct.clone();
        relay.initial_directory = Some(directory.clone());
        relay.port = Some(
            required("OPERLITH_TEST_SSH_RELAY_PORT")
                .parse()
                .expect("中继端口"),
        );
        relay.ssh_path = Some(required("OPERLITH_TEST_SSH_RELAY_PATH"));
        relay.validate().expect("中继连接");
        Self {
            direct,
            relay,
            directory,
            control: PathBuf::from(required("OPERLITH_TEST_SSH_RELAY_CONTROL")),
        }
    }

    fn control(&self, action: &str) {
        let status = Command::new("python3")
            .arg(&self.control)
            .arg(action)
            .status()
            .expect("启动中继控制程序");
        assert!(status.success(), "中继控制操作失败");
    }

    fn watch(&self) -> Watcher {
        let child = Command::new("python3")
            .arg(&self.control)
            .arg("watch-offline")
            .arg(&self.directory)
            .stdout(Stdio::piped())
            .spawn()
            .expect("启动测试中继观察进程");
        let mut child = child;
        let stdout = child.stdout.take().expect("观察进程输出");
        let mut watcher = Watcher {
            child,
            output: BufReader::new(stdout),
        };
        let mut line = String::new();
        watcher.output.read_line(&mut line).expect("观察进程就绪");
        assert!(line.contains("watching"), "观察进程未就绪");
        watcher
    }
}

struct Watcher {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Watcher {
    fn wait_for_cut(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().expect("观察进程状态") {
                assert!(status.success(), "观察进程未能切断连接");
                let mut output = String::new();
                self.output.read_to_string(&mut output).expect("观察结果");
                assert!(output.contains("observed_bytes"), "未观察到上传字节");
                break;
            }
            assert!(Instant::now() < deadline, "观察进程未完成");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn wait_for_transfer(
    service: &SshService,
    previous_count: usize,
    expected: TransferStatus,
    cx: &mut VisualTestContext,
) {
    let deadline = Instant::now() + Duration::from_secs(90);
    let executor = cx.executor();
    loop {
        for _ in 0..100 {
            if !executor.tick() {
                break;
            }
        }
        let tasks = service.transfer_tasks();
        if tasks.len() > previous_count
            && tasks.last().is_some_and(|task| task.status.is_terminal())
        {
            let task = tasks.last().expect("最新任务");
            assert_eq!(task.status, expected, "{:?}", task.error);
            return;
        }
        assert!(Instant::now() < deadline, "传输未在期限内完成");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_workspace(
    view: &Entity<SshView>,
    fixture: &RecoveryFixture,
    cx: &mut VisualTestContext,
) {
    let deadline = Instant::now() + Duration::from_secs(90);
    let executor = cx.executor();
    loop {
        for _ in 0..100 {
            if !executor.tick() {
                break;
            }
        }
        let ready = view.read_with(cx, |view, _| {
            view.active_workspace().is_some_and(|workspace| {
                workspace.profile_id() == &fixture.relay.id
                    && workspace.path == fixture.directory
                    && workspace.directory_loaded
                    && !workspace.sftp_loading
                    && workspace.sftp_error.is_none()
                    && !workspace.capability_loading
                    && workspace.capabilities.as_ref().is_some_and(|capabilities| {
                        capabilities.operating_system == RemoteOperatingSystem::Linux
                            && capabilities.sftp == RemoteCapabilityState::Available
                    })
                    && workspace
                        .entries
                        .iter()
                        .any(|entry| entry.name == "target.bin")
            })
        });
        if ready {
            return;
        }
        assert!(Instant::now() < deadline, "隔离工作区未完成恢复");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn click_id(cx: &mut VisualTestContext, id: String) {
    let id: gpui_kit::ElementId = id.into();
    let bounds = cx
        .update(|window, _| gpui_kit::base::test_support::find(window, &[], &id))
        .expect("按钮应存在")
        .bounds();
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn check_remote_file(
    driver: &OpenSshDriver,
    profile: &SshProfile,
    path: &str,
    expected: &[u8],
    local: &std::path::Path,
) {
    run_io(driver.download(
        profile,
        path,
        local,
        OverwritePolicy::Overwrite,
        TransferCancellation::default(),
        Arc::new(|_, _| {}),
    ))
    .expect("独立回读");
    assert!(std::fs::read(local).expect("回读文件").as_slice() == expected);
}

fn recovery_service(fixture: &RecoveryFixture) -> Arc<SshService> {
    let preference = SshWorkspacePreference {
        workspaces: vec![SshWorkspaceState {
            profile_id: fixture.relay.id.clone(),
            last_remote_path: fixture.directory.clone(),
        }],
        active_profile_id: Some(fixture.relay.id.clone()),
        path_favorites: Vec::new(),
    };
    Arc::new(SshService::new(
        Arc::new(OpenSshDriver::default()),
        Arc::new(MockStorage {
            profiles: vec![fixture.relay.clone()],
            workspace_preference: Some(serde_json::to_string(&preference).expect("工作区")),
            preferences: Mutex::new(HashMap::new()),
        }),
    ))
}

#[ignore = "需要隔离 OpenSSH 和断线中继"]
#[gpui_kit::test]
fn real_sftp_error_details_and_confirmed_retry(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let fixture = RecoveryFixture::from_env();
    let local = tempfile::tempdir().expect("临时目录");
    let original = local.path().join("original.bin");
    let source = local.path().join("target.bin");
    std::fs::write(&original, b"original").expect("原始文件");
    let contents = vec![0x53; 16 * 1024 * 1024];
    std::fs::write(&source, &contents).expect("上传文件");
    let target = join_remote_path(&fixture.directory, "target.bin").expect("目标路径");
    let sentinel = join_remote_path(&fixture.directory, "sentinel.bin").expect("对照路径");
    let driver = OpenSshDriver::default();
    run_io(driver.create_directory(&fixture.direct, &fixture.directory)).expect("创建隔离测试目录");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_io(driver.upload(
            &fixture.direct,
            &original,
            &target,
            OverwritePolicy::Refuse,
            TransferCancellation::default(),
            Arc::new(|_, _| {}),
        ))
        .expect("创建原目标");
        std::fs::write(&original, b"sentinel").expect("对照文件");
        run_io(driver.upload(
            &fixture.direct,
            &original,
            &sentinel,
            OverwritePolicy::Refuse,
            TransferCancellation::default(),
            Arc::new(|_, _| {}),
        ))
        .expect("创建对照");
        let service = recovery_service(&fixture);
        let (view, visual) = add_ssh_window(cx, service.clone());
        wait_for_workspace(&view, &fixture, visual);
        let mut watcher = fixture.watch();
        let id = service
            .enqueue_upload(&fixture.relay, &source, &target)
            .expect("排队上传");
        run_io(service.execute_transfer(&id, OverwritePolicy::Overwrite))
            .expect_err("持续断线应返回失败");
        view.update(visual, |view, cx| {
            view.workspace_mut(&fixture.relay.id)
                .expect("工作区")
                .transfers_visible = true;
            cx.notify();
        });
        visual.run_until_parked();
        wait_for_transfer(&service, 0, TransferStatus::Failed, visual);
        let failed = service.transfer_tasks()[0].clone();
        let error = failed.error.clone().expect("失败提示");
        assert!(
            error.contains("远程临时文件可能仍存在，请检查目标目录"),
            "上传未到达预期断线阶段：{error}"
        );
        watcher.wait_for_cut();
        click_id(visual, format!("ssh-transfer-details-{}", failed.id));
        let copy = visual
            .debug_bounds("ssh-transfer-error-copy")
            .expect("复制按钮");
        visual.simulate_click(copy.center(), Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            visual.read_from_clipboard().and_then(|item| item.text()),
            Some(error)
        );
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();

        let readback = local.path().join("readback.bin");
        check_remote_file(&driver, &fixture.direct, &target, b"original", &readback);
        check_remote_file(&driver, &fixture.direct, &sentinel, b"sentinel", &readback);
        let listing = run_io(driver.list_directory(&fixture.direct, &fixture.directory))
            .expect("回读临时文件");
        assert!(listing.entries.iter().any(|entry| {
            entry.name.starts_with(".target.bin.operlith-upload-")
                && entry.kind == RemoteEntryKind::File
                && entry.size > 0
        }));
        fixture.control("online");
        assert_eq!(service.transfer_tasks().len(), 1);
        check_remote_file(&driver, &fixture.direct, &target, b"original", &readback);
        click_id(
            visual,
            format!("overwrite-retry-ssh-transfer-{}", failed.id),
        );
        let confirm = visual
            .debug_bounds("operlith-confirm-ok")
            .expect("覆盖确认");
        visual.simulate_click(confirm.center(), Modifiers::default());
        wait_for_transfer(&service, 1, TransferStatus::Completed, visual);
        check_remote_file(&driver, &fixture.direct, &target, &contents, &readback);
        check_remote_file(&driver, &fixture.direct, &sentinel, b"sentinel", &readback);
    }));
    fixture.control("online");
    let cleanup = run_io(driver.remove(
        &fixture.direct,
        &fixture.directory,
        operlith_domain::entities::RemoteEntryKind::Directory,
    ));
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
    cleanup.expect("清理隔离远程目录");
}
