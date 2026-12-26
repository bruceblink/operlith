//! AssetSource：优先 operlith-ui 内嵌 svg（assets/icons），未命中回退 `gpui_kit::assets::Assets`

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

/// 编译期内嵌 svg
#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/**/*.svg"]
struct LocalAssets;

// 首页列表、窄屏导航和工作台访问状态使用上游图标。
gpui_kit::assets::icon_assets!(CompactNavigationIcons, [LayoutGrid, Braces, List, Shield]);

#[derive(Default, Clone, Copy)]
pub struct OperlithAssets;

struct MonitorFontLoaded;
impl gpui_kit::Global for MonitorFontLoaded {}

/// Registers the small bundled monitor heading font once per app, including isolated previews.
/// Its OFL notice is embedded alongside the font so packaged builds retain the license.
pub(crate) fn register_monitor_font(cx: &mut gpui_kit::App) {
    if cx.try_global::<MonitorFontLoaded>().is_some() {
        return;
    }
    let result = cx
        .text_system()
        .add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../assets/Michroma-Regular.ttf"
        ))]);
    if let Err(error) = result {
        tracing::warn!(
            operation = "monitor_heading_font_register",
            error = %error,
            "monitor heading font could not be loaded"
        );
    }
    cx.set_global(MonitorFontLoaded);
}

impl AssetSource for OperlithAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        if path == "fonts/Michroma-OFL.txt" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/Michroma-OFL.txt"
            ))));
        }
        if path == crate::icons::operlith_brand_icon() {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../scripts/icons/operlith.svg"
            ))));
        }
        if path == crate::icons::operlith_header_mark() {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../scripts/icons/operlith-mark-dark.svg"
            ))));
        }
        if let Some(file) = LocalAssets::get(path) {
            return Ok(Some(file.data));
        }
        if let Some(icon) = CompactNavigationIcons.load(path)? {
            return Ok(Some(icon));
        }
        // Markdown 预览会把仓库内相对图片解析为绝对路径；GPUI 的 `img` 将其作为
        // Embedded 资源交给 AssetSource，因此这里补充本地文件回退。
        if std::path::Path::new(path).is_absolute()
            && let Ok(data) = std::fs::read(path)
        {
            return Ok(Some(Cow::Owned(data)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = LocalAssets::iter()
            .filter_map(|p| p.starts_with(path).then(|| p.into()))
            .collect();
        if crate::icons::operlith_brand_icon().starts_with(path) {
            out.push(crate::icons::operlith_brand_icon().into());
        }
        if crate::icons::operlith_header_mark().starts_with(path) {
            out.push(crate::icons::operlith_header_mark().into());
        }
        if let Ok(icons) = CompactNavigationIcons.list(path) {
            out.extend(icons);
        }
        if let Ok(upstream) = gpui_kit::assets::Assets.list(path) {
            out.extend(upstream);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_absolute_files_for_markdown_images() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/screenshots/v0.0.5/settings-system-tray-windows.png");
        let loaded = OperlithAssets
            .load(path.to_string_lossy().as_ref())
            .ok()
            .flatten();

        assert!(loaded.is_some());
    }

    #[test]
    fn embeds_result_pagination_icons_used_by_upstream_icon_names() {
        for path in ["icons/skip-back.svg", "icons/skip-forward.svg"] {
            let loaded = OperlithAssets.load(path).ok().flatten();
            assert!(
                loaded.is_some(),
                "pagination asset should be embedded: {path}"
            );
        }
    }

    /// 确认窄屏快捷导航的两枚原型图标可由统一资产源加载。
    #[test]
    fn embeds_home_and_compact_navigation_icons() {
        for path in [
            "icons/layout-grid.svg",
            "icons/braces.svg",
            "icons/list.svg",
        ] {
            assert!(
                OperlithAssets.load(path).ok().flatten().is_some(),
                "missing compact navigation icon: {path}"
            );
        }
    }

    #[test]
    fn embeds_settings_update_app_icon() {
        let loaded = OperlithAssets
            .load(crate::icons::operlith_brand_icon())
            .ok()
            .flatten();
        assert_eq!(
            loaded.as_deref(),
            Some(include_bytes!("../../../scripts/icons/operlith.svg").as_slice()),
            "settings should use the packaging icon"
        );
    }

    #[test]
    fn embeds_prototype_header_mark() {
        let loaded = OperlithAssets
            .load(crate::icons::operlith_header_mark())
            .ok()
            .flatten();
        assert_eq!(
            loaded.as_deref(),
            Some(include_bytes!("../../../scripts/icons/operlith-mark-dark.svg").as_slice()),
            "the workbench header should use the prototype mark"
        );
    }

    #[test]
    fn embeds_all_builtin_tool_icons() {
        for path in [
            "icons/database.svg",
            "icons/git-branch.svg",
            "icons/clipboard.svg",
            "icons/terminal.svg",
            "icons/gauge.svg",
            "icons/container.svg",
            "icons/kafka.svg",
            "icons/mqtt.svg",
            "icons/api.svg",
            "icons/json.svg",
            "icons/cloud.svg",
            "icons/users.svg",
            "icons/plugin.svg",
            "icons/globe.svg",
            "icons/hash.svg",
            "icons/toolbox.svg",
        ] {
            assert!(
                OperlithAssets.load(path).ok().flatten().is_some(),
                "missing asset: {path}"
            );
        }
    }
}
