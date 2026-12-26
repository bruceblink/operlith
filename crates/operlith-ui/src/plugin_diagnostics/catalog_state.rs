//! 签名目录的信任状态、来源绑定、刷新和缓存恢复。

use super::*;

impl PluginDiagnosticsView {
    /// 初始化或替换目录源输入；仅更新控件，不发起网络请求。
    pub(crate) fn set_catalog_source_url(
        &mut self,
        source_url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source_input = cx.new(|cx| {
            InputState::new(window, cx)
                .validate(|value, _| value.len() <= operlith_app::MAX_PLUGIN_CATALOG_URL_BYTES)
                .placeholder("https://example.com/operlith/catalog.json")
                .default_value(source_url.unwrap_or_default())
        });
        cx.subscribe_in(
            &source_input,
            window,
            |_, _, _: &gpui_kit::component::input::InputEvent, _, cx| cx.notify(),
        )
        .detach();
        self.catalog_source_url = Some(source_input);
        self.catalog_refresh_error = None;
        cx.notify();
    }

    /// 裸目录候选仅用于兼容展示；没有签名文档时一律不授权。
    pub(crate) fn set_catalog_entries(
        &mut self,
        entries: Vec<PluginPackageCatalogEntry>,
        cx: &mut Context<Self>,
    ) {
        self.catalog_entries = entries;
        self.catalog_trust = Some(PluginPackageCatalogTrust::LegacyUnsigned);
        self.catalog_document_source = None;
        self.downloading_package = None;
        self.installing_package = None;
        self.downloaded_packages.clear();
        self.download_error = None;
        self.catalog_refresh_error = None;
        cx.notify();
    }

    /// 将目录文档与实际验证来源一起传递，不从目录内容建立信任策略。
    pub(crate) fn set_catalog_document(
        &mut self,
        document: Option<PluginPackageCatalogDocument>,
        source_url: Option<String>,
        error: Option<String>,
        cx: &mut Context<Self>,
    ) {
        match document {
            Some(document) => {
                self.set_catalog_entries(document.entries().to_vec(), cx);
                self.catalog_trust = Some(document.trust().clone());
                self.catalog_document_source = source_url;
            }
            None => {
                self.set_catalog_entries(Vec::new(), cx);
                self.catalog_trust = None;
            }
        }
        self.catalog_refresh_error = error;
        cx.notify();
    }

    /// 源输入改变、刷新中或刷新失败时，保留展示但禁止目录操作。
    pub(super) fn catalog_actions_allowed(&self, cx: &Context<Self>) -> bool {
        !self.catalog_refreshing
            && self.catalog_refresh_error.is_none()
            && self
                .catalog_trust
                .as_ref()
                .is_some_and(PluginPackageCatalogTrust::is_verified)
            && self
                .catalog_source_url
                .as_ref()
                .zip(self.catalog_document_source.as_deref())
                .is_some_and(|(input, source)| input.read(cx).value().trim() == source)
    }

    /// 检查实际操作入口，不能只依靠按钮的禁用状态。
    pub(super) fn authorize_catalog_entry(
        &mut self,
        entry: &PluginPackageCatalogEntry,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.catalog_actions_allowed(cx) && self.catalog_entries.contains(entry) {
            return true;
        }
        self.download_error = Some("目录未通过当前来源的签名验证，禁止下载和安装".into());
        cx.notify();
        false
    }

    pub(super) fn catalog_trust_message(&self, cx: &Context<Self>) -> String {
        match &self.catalog_trust {
            Some(PluginPackageCatalogTrust::Verified { key_id }) => {
                let source = self.catalog_document_source.as_deref().unwrap_or_default();
                if self.catalog_actions_allowed(cx) {
                    format!("签名已验证 · Key：{key_id} · 来源：{source}")
                } else {
                    format!("上次验证 Key：{key_id} · 来源：{source} · 当前操作不可用")
                }
            }
            Some(PluginPackageCatalogTrust::LegacyUnsigned) => {
                "旧版无签名目录 · 仅供查看，禁止下载和安装".into()
            }
            None => "没有已验证的目录 · 请刷新可信 HTTPS 来源".into(),
        }
    }

    /// 注入受限远程目录获取器；设置页不会在注入时发起请求。
    pub(crate) fn set_catalog_fetcher(
        &mut self,
        catalog_fetcher: Arc<PluginPackageCatalogFetcher>,
        cx: &mut Context<Self>,
    ) {
        self.catalog_fetcher = Some(catalog_fetcher);
        cx.notify();
    }

    /// 注入目录本地存储；保存失败时获取器保留旧清单文件。
    pub(crate) fn set_catalog_store(
        &mut self,
        catalog_store: Arc<PluginPackageCatalogStore>,
        cx: &mut Context<Self>,
    ) {
        self.catalog_store = Some(catalog_store);
        cx.notify();
    }

    /// 按用户输入手动获取目录；成功后才保存 URL 偏好并刷新候选。
    pub(super) fn refresh_catalog(&mut self, cx: &mut Context<Self>) {
        if self.catalog_refreshing
            || self.installing_archive
            || self.downloading_package.is_some()
            || self.installing_package.is_some()
        {
            return;
        }
        let Some(source_input) = self.catalog_source_url.as_ref() else {
            self.catalog_refresh_error = Some("目录源输入尚未初始化".into());
            cx.notify();
            return;
        };
        let source_url = source_input.read(cx).value().trim().to_owned();
        if source_url.is_empty() {
            self.catalog_refresh_error = Some("请输入 HTTPS 目录源地址".into());
            cx.notify();
            return;
        }
        let Some(fetcher) = self.catalog_fetcher.clone() else {
            self.catalog_refresh_error = Some("远程目录获取器尚未初始化".into());
            cx.notify();
            return;
        };
        let Some(store) = self.catalog_store.clone() else {
            self.catalog_refresh_error = Some("远程目录存储尚未初始化".into());
            cx.notify();
            return;
        };
        let cache = self.package_cache.clone();
        self.catalog_refreshing = true;
        self.catalog_refresh_error = None;
        cx.notify();
        let task = cx.background_executor().spawn({
            let source_url = source_url.clone();
            async move {
                let document = fetcher.fetch_and_store_document_on_managed_runtime(
                    &source_url,
                    &store,
                    &PluginPackageCatalogTrustPolicy::builtin(),
                )?;
                let cache = cache.filter(|_| document.trust().is_verified());
                let downloaded_packages = match restore_catalog_cache(cache, document.entries()) {
                    Ok(packages) => packages,
                    Err(error) => {
                        tracing::warn!(
                            operation = "plugin_package_cache_restore",
                            error = %error,
                            "目录刷新后的插件包缓存恢复失败"
                        );
                        Vec::new()
                    }
                };
                Ok::<_, operlith_app::PluginPackageCatalogFetchError>((
                    document,
                    downloaded_packages,
                ))
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                view.catalog_refreshing = false;
                match result {
                    Ok((document, downloaded_packages)) => {
                        view.set_catalog_document(
                            Some(document),
                            Some(source_url.clone()),
                            None,
                            cx,
                        );
                        view.set_downloaded_packages(downloaded_packages, cx);
                        view.catalog_refresh_error = None;
                        crate::preferences::persist_preference_latest(
                            crate::PLUGIN_CATALOG_SOURCE_URL_PREF_KEY,
                            source_url,
                            cx,
                        );
                    }
                    Err(error) => {
                        view.catalog_refresh_error = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 注入启动时已经核验的缓存归档，恢复目录候选的“已下载”状态。
    pub(crate) fn set_downloaded_packages(
        &mut self,
        packages: Vec<PluginPackageCachedArchive>,
        cx: &mut Context<Self>,
    ) {
        if !self
            .catalog_trust
            .as_ref()
            .is_some_and(PluginPackageCatalogTrust::is_verified)
        {
            self.downloaded_packages.clear();
            cx.notify();
            return;
        }
        self.downloaded_packages = packages
            .into_iter()
            .map(|package| (package.key(), package.path))
            .collect();
        cx.notify();
    }
}
