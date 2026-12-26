//! 启动期可安装插件状态、目录和下载缓存的装配。

use super::*;

pub(super) fn load_plugin_installations() -> PluginInstallationLoad {
    let root = if let Some(path) = std::env::var_os("OPERLITH_PLUGIN_STATE_DIR") {
        let path = std::path::PathBuf::from(path);
        if !path.is_absolute() {
            warn!(
                operation = "plugin_installation_load",
                "插件状态目录必须是绝对路径，忽略环境变量"
            );
            return (None, None, Vec::new(), None, None);
        }
        path
    } else {
        let Some(dirs) = directories::ProjectDirs::from("app", "likanug", "operlith") else {
            warn!(
                operation = "plugin_installation_load",
                "无法定位插件状态目录"
            );
            return (None, None, Vec::new(), None, None);
        };
        dirs.data_dir().join("plugins")
    };
    let package_root = root.join("packages");
    let store = Arc::new(operlith_app::PluginInstallationStore::new(&root));
    let package_installer = Arc::new(operlith_app::PluginPackageInstaller::new(
        package_root,
        store.clone(),
    ));
    let package_downloader = match operlith_app::PluginPackageDownloader::new() {
        Ok(downloader) => Some(Arc::new(downloader)),
        Err(error) => {
            warn!(
                operation = "plugin_package_downloader_init",
                error = %error,
                "插件包下载器初始化失败"
            );
            None
        }
    };
    let package_download_root = root.join("downloads");
    match store.load() {
        Ok(installations) => {
            info!(
                operation = "plugin_installation_load",
                count = installations.len(),
                "installable plugin states loaded"
            );
            (
                Some(store),
                Some(package_installer),
                installations,
                package_downloader,
                Some(package_download_root),
            )
        }
        Err(error) => {
            warn!(
                operation = "plugin_installation_load",
                error = %error,
                "plugin installation state unavailable"
            );
            (
                Some(store),
                Some(package_installer),
                Vec::new(),
                package_downloader,
                Some(package_download_root),
            )
        }
    }
}
