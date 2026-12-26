//! Exercise sampling freshness and recovery through the production screen controller.

use std::time::{Duration, Instant};

use gpui_kit::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use system_pulse_model::{ReadingStatus, Screen};

use super::{Command, WorkspaceView};
use crate::{
    native_tests::draw, screen_tests::fixture, screens::ApplicationView,
    test_support::TestUnwrapExt,
};

fn harness(
    cx: &mut TestAppContext,
) -> (
    Entity<WorkspaceView>,
    Entity<crate::screens::ScreenView>,
    &mut VisualTestContext,
) {
    cx.update(gpui_kit::component::init);
    let mut screens = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let app = cx.new(|cx| ApplicationView::new_fixture(window, cx));
        screens = Some(app.read(cx).screens.clone());
        gpui_kit::component::Root::new(app, window, cx)
    });
    let screens = screens.test_unwrap();
    let workspace = cx.read(|cx| {
        screens
            .read(cx)
            .shared
            .borrow()
            .owner
            .clone()
            .test_unwrap()
            .upgrade()
            .test_unwrap()
    });
    draw(cx);
    (workspace, screens, cx)
}

fn accept(
    workspace: &Entity<WorkspaceView>,
    snapshot: operlith_infra_system::Snapshot,
    cx: &mut VisualTestContext,
) {
    cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.accept_snapshot(snapshot, window, cx)
        });
    });
    cx.run_until_parked();
    draw(cx);
}

fn cpu_status(
    workspace: &Entity<WorkspaceView>,
    cx: &VisualTestContext,
) -> (ReadingStatus, u64, usize) {
    cx.read(|cx| {
        let data = workspace.read(cx).shared.borrow();
        let series = data
            .history
            .samples("cpu:host", "cpu:host/usage")
            .test_unwrap();
        let sample = series.back().test_unwrap();
        (sample.status, sample.at_ms, series.len())
    })
}

fn cpu_label(workspace: &Entity<WorkspaceView>, cx: &VisualTestContext) -> String {
    cx.read(|cx| {
        let data = workspace.read(cx).shared.borrow();
        let sample = data.history.latest("cpu:host", "cpu:host/usage");
        crate::meters::value(sample)
    })
}

#[gpui_kit::test]
fn process_screen_recovers_after_stale_and_missing_samples(cx: &mut TestAppContext) {
    let (workspace, screens, cx) = harness(cx);
    cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.shared.borrow_mut().session.workspace.interval_ms = 1000;
            workspace.command(Command::Screen(Screen::Processes), window, cx);
        });
    });
    accept(&workspace, fixture::snapshot(10), cx);
    assert_eq!(
        cpu_status(&workspace, cx),
        (ReadingStatus::Current, 10_000, 1)
    );
    assert!(!cpu_label(&workspace, cx).contains("数据过期"));
    let row = cx.debug_bounds("process-row:0").test_unwrap();
    cx.simulate_click(row.center(), Modifiers::default());
    draw(cx);
    let panel = cx.read(|cx| screens.read(cx).processes.clone());
    let selected = cx.read(|cx| panel.read(cx).selected.clone()).test_unwrap();
    assert!(cx.debug_bounds("process-detail-field:2").is_some());

    // Advance the delivery clock without accepting another collection.
    cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.shared.borrow_mut().accepted_clock =
                Some((Instant::now() - Duration::from_secs(3), 10_000));
            workspace.deliver(window, cx);
        });
    });
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        cpu_status(&workspace, cx),
        (ReadingStatus::Stale, 10_000, 1)
    );
    assert!(cpu_label(&workspace, cx).contains("数据过期"));
    assert_eq!(
        cx.read(|cx| panel.read(cx).selected.clone()),
        Some(selected.clone())
    );
    cx.read(|cx| {
        let data = workspace.read(cx).shared.borrow();
        assert!(
            data.processes
                .iter()
                .any(|row| row.identity == selected && row.cells[2].contains("数据过期"))
        );
    });
    assert!(cx.debug_bounds("process-detail-field:2").is_some());

    let mut missing = fixture::snapshot(14);
    let reading = missing
        .readings
        .iter_mut()
        .find(|reading| reading.sensor_id == "cpu:host/usage")
        .test_unwrap();
    reading.value = None;
    reading.availability = operlith_infra_system::Availability::Unavailable;
    reading.reason = Some("Controlled source unavailable".into());
    accept(&workspace, missing, cx);
    assert_eq!(
        cpu_status(&workspace, cx),
        (ReadingStatus::Unavailable, 14_000, 2)
    );
    let missing_label = cpu_label(&workspace, cx);
    assert!(missing_label.contains("不可用"));
    assert!(missing_label.contains("Controlled source unavailable"));
    assert_eq!(
        cx.read(|cx| panel.read(cx).selected.clone()),
        Some(selected.clone())
    );

    accept(&workspace, fixture::snapshot(15), cx);
    assert_eq!(
        cpu_status(&workspace, cx),
        (ReadingStatus::Current, 15_000, 3)
    );
    assert_eq!(
        cx.read(|cx| panel.read(cx).selected.clone()),
        Some(selected.clone())
    );
    cx.read(|cx| {
        let data = workspace.read(cx).shared.borrow();
        let row = data
            .processes
            .iter()
            .find(|row| row.identity == selected)
            .test_unwrap();
        assert!(!row.cells[2].contains("数据过期"));
        assert!(row.numeric[0].is_some());
        let series = data
            .history
            .samples("cpu:host", "cpu:host/usage")
            .test_unwrap();
        assert!(series.iter().all(|sample| sample.at_ms <= 15_000));
        assert!(series[0].chart_value().is_none());
        assert!(series[1].chart_value().is_none());
        assert!(series[2].chart_value().is_some());
    });
    assert!(cx.debug_bounds("process-detail-field:2").is_some());
    assert!(!cpu_label(&workspace, cx).contains("数据过期"));
}
