//! 验证 Project Files 编辑器的重复渲染与修改标记。

use super::*;

/// Project Files 直接查看走原生 Code Editor，重复渲染不 panic。
#[gpui_kit::test]
fn vcs_view_renders_project_file_content_without_panic(cx: &mut TestAppContext) {
    let (view, cx) = add_vcs_window(cx);
    view.update(cx, |v, cx| {
        inject_file_content_session(v);
        cx.notify();
    });
    cx.run_until_parked();

    view.read_with(cx, |v, _| {
        assert_eq!(
            v.current_file_content
                .as_ref()
                .map(|snapshot| snapshot.line_count),
            Some(200)
        );
        assert_eq!(v.pf_editor_loaded_path.as_deref(), Some("src/generated.rs"));
    });

    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    // 未修改标签不显示圆点；切成 dirty 后覆盖圆点渲染分支，二者都必须稳定绘制。
    view.update(cx, |v, cx| {
        assert!(
            v.file_tabs[0]
                .cached_content
                .as_mut()
                .is_some_and(|snapshot| {
                    snapshot.dirty = true;
                    true
                })
        );
        v.pf_editor_dirty = true;
        cx.notify();
    });
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert!(v.file_tabs[0].is_dirty()));
}
