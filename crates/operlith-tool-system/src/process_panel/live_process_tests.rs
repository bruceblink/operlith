//! Exercises the real host collector through the headless GPUI process table.

use std::{
    fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};
use operlith_infra_system::{HostCollector, ProcessIdentity, Snapshot};

use super::MonitorPanel;
use crate::native_tests::{draw, process_harness};
use crate::panel::process_panel::InputEvent;
use crate::test_support::TestUnwrapExt;
use crate::workspace::WorkspaceView;

/// Owns only the test's executable links and children, including on assertion failure.
struct TestProcesses {
    directory: PathBuf,
    children: Vec<Child>,
    names: Vec<String>,
}

impl TestProcesses {
    fn start() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .test_unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("operlith-process-test-{nonce}"));
        fs::create_dir(&directory).test_unwrap();
        let mut processes = Self {
            directory,
            children: Vec::new(),
            names: Vec::new(),
        };
        for suffix in ["a", "b"] {
            let name = format!("olp{:x}{suffix}", std::process::id());
            let executable = processes.directory.join(&name);
            std::os::unix::fs::symlink("/bin/sleep", &executable).test_unwrap();
            let child = Command::new(executable)
                .arg("120")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .test_unwrap();
            processes.children.push(child);
            processes.names.push(name);
        }
        processes
    }

    fn stop(&mut self, index: usize) {
        self.children[index].kill().test_unwrap();
        self.children[index].wait().test_unwrap();
    }

    fn collect(&self) -> (HostCollector, Snapshot, [ProcessIdentity; 2]) {
        let mut collector = HostCollector::new();
        // Portable collectors verify identities across two consecutive observations.
        let _ = collector.collect();
        let snapshot = collector.collect();
        let identities = [self.children[0].id(), self.children[1].id()].map(|pid| {
            snapshot
                .processes
                .iter()
                .find(|row| row.identity.pid == pid)
                .test_unwrap()
                .identity
                .clone()
        });
        for (index, identity) in identities.iter().enumerate() {
            assert_ne!(identity.start_time_ticks, 0);
            let row = snapshot
                .processes
                .iter()
                .find(|row| row.identity == *identity)
                .test_unwrap();
            assert_eq!(row.name, self.names[index]);
        }
        (collector, snapshot, identities)
    }

    fn assert_running(&mut self) {
        for child in &mut self.children {
            assert!(child.try_wait().test_unwrap().is_none());
        }
    }
}

impl Drop for TestProcesses {
    fn drop(&mut self) {
        for child in &mut self.children {
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn deliver(workspace: &Entity<WorkspaceView>, snapshot: Snapshot, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.accept_snapshot(snapshot, window, cx);
        });
    });
    draw(cx);
}

fn search(panel: &Entity<MonitorPanel>, query: &str, cx: &mut VisualTestContext) {
    let input = cx.read(|cx| panel.read(cx).process_state.input.clone().test_unwrap());
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.set_value(query, window, cx);
            cx.emit(InputEvent::Change);
        });
    });
    draw(cx);
}

fn projected_identities(
    panel: &Entity<MonitorPanel>,
    cx: &VisualTestContext,
) -> Vec<ProcessIdentity> {
    cx.read(|cx| {
        let panel = panel.read(cx);
        let data = panel.shared.borrow();
        panel
            .process_projection()
            .into_iter()
            .map(|index| data.processes[index].identity.clone())
            .collect()
    })
}

fn select_process(
    panel: &Entity<MonitorPanel>,
    identity: &ProcessIdentity,
    cx: &mut VisualTestContext,
) {
    // Each test process has a unique executable name, so its name filter reveals the first row.
    let row = cx.debug_bounds("process-row:0").test_unwrap();
    cx.simulate_click(row.center(), Modifiers::default());
    draw(cx);
    assert_eq!(
        cx.read(|cx| panel.read(cx).selected.clone()),
        Some(identity.clone())
    );
    assert!(cx.debug_bounds("process-detail-field:6").is_some());
}

fn open_terminate_confirmation(cx: &mut VisualTestContext) {
    let id: gpui_kit::ElementId = "end-task".into();
    let button =
        cx.update(|window, _| gpui_kit::base::test_support::find(window, &[], &id).test_unwrap());
    assert!(button.visible());
    cx.simulate_click(button.bounds().center(), Modifiers::none());
    draw(cx);
}

#[gpui_kit::test]
fn real_process_search_and_exit_reconcile_details(cx: &mut TestAppContext) {
    let mut children = TestProcesses::start();
    let pids = [children.children[0].id(), children.children[1].id()];
    let (mut collector, snapshot, identities) = children.collect();

    let (workspace, panel, cx) = process_harness(cx);
    deliver(&workspace, snapshot, cx);
    search(&panel, &children.names[0], cx);
    let by_name = projected_identities(&panel, cx);
    assert!(by_name.contains(&identities[0]));
    assert!(!by_name.contains(&identities[1]));
    search(&panel, &pids[1].to_string(), cx);
    let by_pid = projected_identities(&panel, cx);
    assert!(by_pid.contains(&identities[1]));
    assert!(!by_pid.contains(&identities[0]));
    search(&panel, &children.names[0], cx);
    select_process(&panel, &identities[0], cx);

    children.stop(0);
    let next = collector.collect();
    assert!(
        !next
            .processes
            .iter()
            .any(|row| row.identity == identities[0])
    );
    assert!(
        next.processes
            .iter()
            .any(|row| row.identity == identities[1])
    );
    deliver(&workspace, next, cx);
    assert!(!projected_identities(&panel, cx).contains(&identities[0]));
    assert!(cx.read(|cx| panel.read(cx).selected.is_none()));
    assert!(cx.debug_bounds("process-detail-field:6").is_none());
    search(&panel, &children.names[1], cx);
    assert!(projected_identities(&panel, cx).contains(&identities[1]));
    select_process(&panel, &identities[1], cx);
    children.stop(1);
    let final_snapshot = collector.collect();
    assert!(
        !final_snapshot
            .processes
            .iter()
            .any(|row| row.identity == identities[1])
    );
    deliver(&workspace, final_snapshot, cx);
    assert!(cx.read(|cx| panel.read(cx).selected.is_none()));
    assert!(cx.debug_bounds("process-detail-field:6").is_none());
    let directory = children.directory.clone();
    drop(children);
    assert!(!directory.exists());
}

#[gpui_kit::test]
fn confirmed_action_ends_only_the_selected_owned_process(cx: &mut TestAppContext) {
    let executor = cx.executor();
    let mut children = TestProcesses::start();
    let (mut collector, snapshot, identities) = children.collect();

    let (workspace, panel, cx) = process_harness(cx);
    deliver(&workspace, snapshot, cx);
    search(&panel, &children.names[0], cx);
    select_process(&panel, &identities[0], cx);
    cx.update(|_, cx| {
        panel.update(cx, |panel, _| {
            // The fixture normally disables actions. Enable only after verifying
            // the exact identity of the test-owned child above.
            panel.shared.borrow_mut().allow_process_actions = true;
        });
    });
    open_terminate_confirmation(cx);
    let cancel = cx.debug_bounds("process-action:cancel").test_unwrap();
    cx.simulate_click(cancel.center(), Modifiers::none());
    draw(cx);
    cx.run_until_parked();
    assert!(cx.read(|cx| {
        let panel = panel.read(cx);
        panel.process_state.confirmation.is_none() && !panel.shared.borrow().process_action.busy
    }));
    children.assert_running();

    open_terminate_confirmation(cx);
    let confirmed_identity = cx.read(|cx| {
        panel
            .read(cx)
            .process_state
            .confirmation
            .as_ref()
            .test_unwrap()
            .0
            .clone()
    });
    assert_eq!(confirmed_identity, identities[0]);
    children.assert_running();
    let confirm = cx.debug_bounds("process-action:confirm").test_unwrap();
    // Production uses a blocking worker for the native signal.
    executor.allow_parking();
    cx.simulate_click(confirm.center(), Modifiers::none());
    draw(cx);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut exit_status = None;
    loop {
        for _ in 0..100 {
            if !executor.tick() {
                break;
            }
        }
        if exit_status.is_none() {
            exit_status = children.children[0].try_wait().test_unwrap();
        }
        let finished = cx.read(|cx| !panel.read(cx).shared.borrow().process_action.busy);
        if exit_status.is_some() && finished {
            break;
        }
        assert!(Instant::now() < deadline, "owned process did not exit");
        std::thread::sleep(Duration::from_millis(10));
    }
    executor.forbid_parking();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(exit_status.test_unwrap().signal(), Some(15));
    assert!(cx.read(|cx| {
        panel
            .read(cx)
            .shared
            .borrow()
            .process_action
            .notice
            .contains("正在等待进程列表更新")
    }));
    assert!(children.children[1].try_wait().test_unwrap().is_none());
    cx.update(|_, cx| {
        panel.update(cx, |panel, _| {
            panel.shared.borrow_mut().allow_process_actions = false;
        });
    });
    let next = collector.collect();
    assert!(
        !next
            .processes
            .iter()
            .any(|row| row.identity == identities[0])
    );
    assert!(
        next.processes
            .iter()
            .any(|row| row.identity == identities[1])
    );
    deliver(&workspace, next, cx);
    assert!(cx.read(|cx| panel.read(cx).selected.is_none()));
    assert!(cx.debug_bounds("process-detail-field:6").is_none());
    let directory = children.directory.clone();
    drop(children);
    assert!(!directory.exists());
}
