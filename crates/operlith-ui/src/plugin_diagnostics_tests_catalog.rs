use super::*;

use operlith_app::{
    PluginPackageCatalog, PluginPackageCatalogDocument, PluginPackageCatalogSignedEnvelope,
    PluginPackageCatalogTrustPolicy, PluginPackageCatalogTrustedKey,
};

const VERIFIED_SOURCE: &str = "https://plugins.example.test/catalog.json";

// Deterministic fixture signed offline with the public test seed [7; 32].
// The production verification path is used; no trusted state is fabricated.
fn signed_catalog_fixture() -> (
    PluginPackageCatalogDocument,
    PluginPackageCatalogTrustPolicy,
) {
    let mut entry = catalog_plugin();
    entry.archive_sha256 =
        "ee2cc4e912b2aa9fd37f005dfbaf1496ebdf36f093f63764d230e37775873898".into();
    let envelope = PluginPackageCatalogSignedEnvelope {
        format_version: 2,
        key_id: "test-key".into(),
        payload: PluginPackageCatalog {
            format_version: 1,
            entries: vec![entry],
        },
        signature: concat!(
            "2b5oC4iS5JOwfYhbthT0p-fWbvUDsX7O_LyAA3RzS1bJOHDxT7JoK0kwb7KLayCa",
            "n3P-vMe_B20i5rp3akmbCw",
        )
        .into(),
    };
    let key = PluginPackageCatalogTrustedKey::new(
        "test-key",
        [
            234, 74, 108, 99, 226, 156, 82, 10, 190, 245, 80, 123, 19, 46, 197, 249, 149, 71, 118,
            174, 190, 190, 123, 146, 66, 30, 234, 105, 20, 70, 210, 44,
        ],
        "https://plugins.example.test/",
    )
    .unwrap();
    let policy = PluginPackageCatalogTrustPolicy::new([key]).unwrap();
    let bytes = serde_json::to_vec(&envelope).unwrap();
    let document =
        PluginPackageCatalogDocument::parse_json(&bytes, VERIFIED_SOURCE, &policy).unwrap();
    (document, policy)
}

fn set_verified_catalog(
    view: &mut PluginDiagnosticsView,
    window: &mut Window,
    cx: &mut Context<PluginDiagnosticsView>,
) -> PluginPackageCatalogEntry {
    let (document, _) = signed_catalog_fixture();
    let entry = document.entries()[0].clone();
    view.set_catalog_source_url(Some(VERIFIED_SOURCE.into()), window, cx);
    view.set_catalog_document(Some(document), Some(VERIFIED_SOURCE.into()), None, cx);
    assert!(view.catalog_actions_allowed(cx));
    entry
}

#[gpui_kit::test]
fn catalog_source_controls_stay_inside_supported_widths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = diagnostic_host();
    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            view.set_catalog_source_url(None, window, view_cx);
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;

    for mode in [crate::Mode::Light, crate::Mode::Dark] {
        visual_cx.update(|_, app| crate::apply_theme(mode, app));
        for (width, height) in [(360.0, 520.0), (1024.0, 520.0), (1440.0, 520.0)] {
            visual_cx.simulate_resize(size(px(width), px(height)));
            visual_cx.run_until_parked();
            let host_bounds = visual_cx
                .debug_bounds("plugin-diagnostics-scroll")
                .expect("插件诊断测试容器应渲染");
            let source = visual_cx
                .debug_bounds("plugin-package-catalog-source")
                .expect("目录源控件应渲染");
            let refresh = visual_cx
                .debug_bounds("plugin-package-catalog-refresh")
                .expect("目录刷新按钮应渲染");
            assert!(source.origin.x >= host_bounds.origin.x);
            assert!(source.right() <= host_bounds.right());
            assert_inside(refresh, source);
        }
    }
}

#[gpui_kit::test]
fn empty_plugin_diagnostics_shows_bounded_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = Arc::new(StaticPluginHost::new(Arc::new(ToolRegistry::new())));
    let host_for_view = host.clone();
    let (_, visual_cx) = cx.add_window_view(move |_, cx| PluginDiagnosticsTestHost {
        view: cx
            .new(|_| PluginDiagnosticsView::with_installations(host_for_view.clone(), Vec::new())),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;

    for (width, height) in [(360.0, 520.0), (640.0, 520.0), (1024.0, 520.0)] {
        visual_cx.simulate_resize(size(px(width), px(height)));
        visual_cx.run_until_parked();

        let root = visual_cx
            .debug_bounds("plugin-diagnostics")
            .expect("空插件诊断页应渲染");
        let scroll = visual_cx
            .debug_bounds("plugin-diagnostics-scroll")
            .expect("空插件诊断页应有滚动区");
        let catalog = visual_cx
            .debug_bounds("plugin-catalog")
            .expect("空第一方目录应渲染");
        let catalog_empty = visual_cx
            .debug_bounds("plugin-catalog-empty-state")
            .expect("空第一方目录应显示状态");
        let catalog_heading = visual_cx
            .debug_bounds("plugin-catalog-empty-heading")
            .expect("空第一方目录应显示标题");
        let catalog_guidance = visual_cx
            .debug_bounds("plugin-catalog-empty-guidance")
            .expect("空第一方目录应显示引导");
        let package_catalog = visual_cx
            .debug_bounds("plugin-package-catalog")
            .expect("空本地目录候选区域应渲染");
        let package_catalog_empty = visual_cx
            .debug_bounds("plugin-package-catalog-empty-state")
            .expect("空本地目录候选应显示状态");
        let package_catalog_heading = visual_cx
            .debug_bounds("plugin-package-catalog-empty-heading")
            .expect("空本地目录候选应显示标题");
        let package_catalog_guidance = visual_cx
            .debug_bounds("plugin-package-catalog-empty-guidance")
            .expect("空本地目录候选应显示引导");
        let available = visual_cx
            .debug_bounds("plugin-available")
            .expect("空入口列表应渲染");
        let available_empty = visual_cx
            .debug_bounds("plugin-available-empty-state")
            .expect("空入口列表应显示状态");
        let available_heading = visual_cx
            .debug_bounds("plugin-available-empty-heading")
            .expect("空入口列表应显示标题");
        let available_guidance = visual_cx
            .debug_bounds("plugin-available-empty-guidance")
            .expect("空入口列表应显示引导");
        let diagnostics = visual_cx
            .debug_bounds("plugin-state-list")
            .expect("空插件状态列表应渲染");
        let diagnostics_empty = visual_cx
            .debug_bounds("plugin-diagnostics-empty-state")
            .expect("空插件状态列表应显示状态");
        let diagnostics_heading = visual_cx
            .debug_bounds("plugin-diagnostics-empty-heading")
            .expect("空插件状态列表应显示标题");
        let diagnostics_guidance = visual_cx
            .debug_bounds("plugin-diagnostics-empty-guidance")
            .expect("空插件状态列表应显示引导");
        let installations = visual_cx
            .debug_bounds("plugin-installations")
            .expect("空已安装插件列表应渲染");
        let installations_empty = visual_cx
            .debug_bounds("plugin-installations-empty-state")
            .expect("空已安装插件列表应显示状态");
        let installations_heading = visual_cx
            .debug_bounds("plugin-installations-empty-heading")
            .expect("空已安装插件列表应显示标题");
        let installations_guidance = visual_cx
            .debug_bounds("plugin-installations-empty-guidance")
            .expect("空已安装插件列表应显示引导");

        assert_eq!(root.size.width, px(width));
        assert!(scroll.right() <= px(width));
        assert!(scroll.bottom() <= px(height));
        for (empty_state, heading, guidance, parent) in [
            (catalog_empty, catalog_heading, catalog_guidance, catalog),
            (
                package_catalog_empty,
                package_catalog_heading,
                package_catalog_guidance,
                package_catalog,
            ),
            (
                available_empty,
                available_heading,
                available_guidance,
                available,
            ),
            (
                diagnostics_empty,
                diagnostics_heading,
                diagnostics_guidance,
                diagnostics,
            ),
            (
                installations_empty,
                installations_heading,
                installations_guidance,
                installations,
            ),
        ] {
            assert_inside(empty_state, parent);
            assert_inside(heading, empty_state);
            assert_inside(guidance, empty_state);
            assert_inside(empty_state, root);
            assert!(guidance.origin.y > heading.origin.y);
        }
    }
}

#[gpui_kit::test]
fn catalog_download_without_service_shows_bounded_error(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = Arc::new(StaticPluginHost::new(Arc::new(ToolRegistry::new())));
    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            let entry = set_verified_catalog(&mut view, window, view_cx);
            view.download_package(entry, view_cx);
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.simulate_resize(size(px(640.0), px(520.0)));
    visual_cx.run_until_parked();

    let root = visual_cx
        .debug_bounds("plugin-diagnostics")
        .expect("插件诊断页应渲染");
    let catalog = visual_cx
        .debug_bounds("plugin-package-catalog")
        .expect("本地目录候选区域应渲染");
    let error = visual_cx
        .debug_bounds("plugin-package-catalog-error")
        .expect("下载器未初始化时应显示错误状态卡");
    assert_inside(error, catalog);
    assert_inside(error, root);
}

#[gpui_kit::test]
fn downloaded_catalog_entry_shows_install_action(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = Arc::new(StaticPluginHost::new(Arc::new(ToolRegistry::new())));
    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            let entry = set_verified_catalog(&mut view, window, view_cx);
            view.set_downloaded_packages(
                vec![PluginPackageCachedArchive {
                    plugin_id: entry.id.clone(),
                    version: entry.version.clone(),
                    path: std::path::PathBuf::from("/tmp/catalog.example.tar.gz"),
                }],
                view_cx,
            );
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.simulate_resize(size(px(640.0), px(520.0)));
    visual_cx.run_until_parked();

    let install = visual_cx
        .debug_bounds("plugin-package-catalog-install-catalog.example-1.0.0")
        .expect("已下载目录候选应显示安装按钮");
    let status = visual_cx
        .debug_bounds("plugin-package-catalog-status-catalog.example-1.0.0")
        .expect("已下载目录候选应显示状态");
    let catalog = visual_cx
        .debug_bounds("plugin-package-catalog")
        .expect("本地目录候选区域应渲染");
    assert_inside(install, catalog);
    assert_inside(status, catalog);
}

#[gpui_kit::test]
fn refreshed_catalog_restores_matching_download_cache(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = Arc::new(StaticPluginHost::new(Arc::new(ToolRegistry::new())));
    let mut entry = catalog_plugin();
    entry.archive_sha256 =
        "ee2cc4e912b2aa9fd37f005dfbaf1496ebdf36f093f63764d230e37775873898".into();
    let root = std::env::temp_dir().join(format!(
        "operlith-ui-plugin-cache-refresh-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("创建缓存测试目录");
    let archive = root.join("catalog.example-1.0.0-1.tar.gz");
    fs::write(&archive, b"cached archive").expect("写入缓存归档");
    let cache = PluginPackageCache::new(root.clone());
    cache
        .record_download(&entry, &archive)
        .expect("记录已下载归档");
    let restored = super::super::package_catalog::restore_catalog_cache(
        Some(cache.clone()),
        std::slice::from_ref(&entry),
    )
    .expect("恢复缓存归档");
    assert_eq!(restored.len(), 1);
    let mut changed_entry = entry.clone();
    changed_entry.archive_sha256 = "f".repeat(64);
    assert!(
        super::super::package_catalog::restore_catalog_cache(Some(cache), &[changed_entry])
            .expect("核验变更摘要")
            .is_empty()
    );

    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            let verified_entry = set_verified_catalog(&mut view, window, view_cx);
            assert_eq!(verified_entry, entry);
            view.set_downloaded_packages(restored, view_cx);
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.simulate_resize(size(px(640.0), px(520.0)));
    visual_cx.run_until_parked();
    visual_cx
        .debug_bounds("plugin-package-catalog-install-catalog.example-1.0.0")
        .expect("目录刷新后应保留缓存安装按钮");
    let _ = fs::remove_dir_all(root);
}

#[gpui_kit::test]
fn downloaded_catalog_entry_without_installer_shows_error(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = Arc::new(StaticPluginHost::new(Arc::new(ToolRegistry::new())));
    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            let entry = set_verified_catalog(&mut view, window, view_cx);
            view.downloaded_packages.insert(
                super::super::package_catalog::package_download_key(&entry),
                std::path::PathBuf::from("/tmp/catalog.example.tar.gz"),
            );
            view.install_downloaded_package(entry, view_cx);
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.simulate_resize(size(px(640.0), px(520.0)));
    visual_cx.run_until_parked();

    let error = visual_cx
        .debug_bounds("plugin-package-catalog-error")
        .expect("安装器未初始化时应显示错误状态卡");
    let catalog = visual_cx
        .debug_bounds("plugin-package-catalog")
        .expect("本地目录候选区域应渲染");
    assert_inside(error, catalog);
}

#[gpui_kit::test]
fn long_catalog_text_stays_inside_narrow_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = Arc::new(StaticPluginHost::new(Arc::new(ToolRegistry::new())));
    let mut entry = catalog_plugin();
    entry.name = "长插件名称".repeat(12);
    entry.package_url = format!(
        "https://plugins.example.test/{}",
        "very-long-path-segment-".repeat(70)
    );
    let (_, visual_cx) = cx.add_window_view(move |_, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            view.set_catalog_entries(vec![entry], view_cx);
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.simulate_resize(size(px(360.0), px(520.0)));
    visual_cx.run_until_parked();

    let root = visual_cx
        .debug_bounds("plugin-diagnostics")
        .expect("插件诊断页应渲染");
    let catalog = visual_cx
        .debug_bounds("plugin-package-catalog")
        .expect("目录候选区域应渲染");
    let row = visual_cx
        .debug_bounds("plugin-package-catalog-catalog.example-1.0.0")
        .expect("长文本候选行应渲染");
    let url = visual_cx
        .debug_bounds("plugin-package-catalog-url-catalog.example-1.0.0")
        .expect("下载地址应有稳定选择器");
    let status = visual_cx
        .debug_bounds("plugin-package-catalog-status-catalog.example-1.0.0")
        .expect("候选状态应渲染");
    let button = visual_cx
        .debug_bounds("plugin-package-catalog-download-catalog.example-1.0.0")
        .expect("下载按钮应渲染");
    for bounds in [row, url, status, button] {
        assert_inside(bounds, catalog);
        assert_inside(bounds, root);
    }
}

#[gpui_kit::test]
fn unsigned_catalog_cannot_restore_cache_or_execute_actions(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let host = diagnostic_host();
    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            let entry = catalog_plugin();
            let catalog = PluginPackageCatalog {
                format_version: 1,
                entries: vec![entry.clone()],
            };
            let document = PluginPackageCatalogDocument::parse_json(
                &serde_json::to_vec(&catalog).unwrap(),
                VERIFIED_SOURCE,
                &PluginPackageCatalogTrustPolicy::builtin(),
            )
            .unwrap();
            view.set_catalog_source_url(Some(VERIFIED_SOURCE.into()), window, view_cx);
            view.set_catalog_document(Some(document), Some(VERIFIED_SOURCE.into()), None, view_cx);
            view.set_downloaded_packages(
                vec![PluginPackageCachedArchive {
                    plugin_id: entry.id.clone(),
                    version: entry.version.clone(),
                    path: std::path::PathBuf::from("untrusted.tar.gz"),
                }],
                view_cx,
            );
            assert_eq!(view.catalog_entries, vec![entry.clone()]);
            assert!(view.downloaded_packages.is_empty());
            assert!(!view.catalog_actions_allowed(view_cx));
            view.download_package(entry.clone(), view_cx);
            view.install_downloaded_package(entry, view_cx);
            assert!(view.downloading_package.is_none());
            assert!(view.installing_package.is_none());
            assert!(view.download_error.is_some());
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.run_until_parked();
    visual_cx
        .debug_bounds("plugin-package-catalog-trust")
        .expect("未签名目录应显示信任状态");
}

#[gpui_kit::test]
fn signed_catalog_gate_rejects_stale_entries_changed_source_and_refresh_failure(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::component::init);
    let host = diagnostic_host();
    let (_, visual_cx) = cx.add_window_view(move |window, cx| PluginDiagnosticsTestHost {
        view: cx.new(|view_cx| {
            let mut view = PluginDiagnosticsView::with_installations(host, Vec::new());
            let entry = set_verified_catalog(&mut view, window, view_cx);
            assert!(view.authorize_catalog_entry(&entry, view_cx));
            let mut stale = entry.clone();
            stale.archive_sha256 = "f".repeat(64);
            assert!(!view.authorize_catalog_entry(&stale, view_cx));

            let input = view.catalog_source_url.clone().unwrap();
            input.update(view_cx, |state, cx| {
                state.set_value("https://other.example.test/catalog.json", window, cx);
            });
            assert!(!view.catalog_actions_allowed(view_cx));
            assert!(!view.authorize_catalog_entry(&entry, view_cx));
            input.update(view_cx, |state, cx| {
                state.set_value(VERIFIED_SOURCE, window, cx);
            });
            assert!(view.catalog_actions_allowed(view_cx));

            // No fetcher is configured in this isolated view. A refresh failure
            // preserves the previous entries but cannot authorize their actions.
            view.refresh_catalog(view_cx);
            assert!(view.catalog_refresh_error.is_some());
            assert_eq!(view.catalog_entries, vec![entry.clone()]);
            assert!(!view.authorize_catalog_entry(&entry, view_cx));
            view
        }),
    });
    let visual_cx: &mut VisualTestContext = visual_cx;
    visual_cx.run_until_parked();
}

#[test]
fn signed_catalog_is_revalidated_on_reopen_and_rejects_a_different_source() {
    let (document, policy) = signed_catalog_fixture();
    let root = std::env::temp_dir().join(format!(
        "operlith-ui-signed-catalog-reopen-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let store = operlith_app::PluginPackageCatalogStore::new(&root).unwrap();
    store.save_document(&document).unwrap();
    let restored = store
        .load_document(VERIFIED_SOURCE, &policy)
        .unwrap()
        .unwrap();
    assert_eq!(restored.entries(), document.entries());
    assert!(restored.trust().is_verified());
    assert!(
        store
            .load_document("https://other.example.test/catalog.json", &policy)
            .is_err()
    );
    assert_eq!(fs::read(store.path()).unwrap(), document.serialized_json());
    fs::remove_dir_all(root).unwrap();
}
