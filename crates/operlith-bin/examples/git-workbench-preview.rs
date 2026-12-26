//! Git 工作台的独立原生验收入口。仅使用显式传入的临时仓库和新建的隔离状态目录。
//! 用法 cargo run --locked -p operlith-bin --example git-workbench-preview -- --repo /tmp/example-repo --state-dir /tmp/new-state

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::{
    Action, App, AppContext as _, Bounds, KeyBinding, Menu, MenuItem, TitlebarOptions,
    WindowBounds, WindowOptions, px, size,
};
use operlith_domain::{entities::RepoConfig, traits::Storage};
use operlith_infra_git::GitDriverImpl;
use operlith_infra_storage::RedbStorage;
use operlith_ui::{Mode, OperlithAssets};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, JsonSchema, Action)]
struct Quit;

fn preview_paths() -> anyhow::Result<(PathBuf, PathBuf)> {
    let mut args = std::env::args_os().skip(1);
    let mut repo = None;
    let mut state = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| anyhow::anyhow!("参数缺少路径"))?;
        match flag.to_str() {
            Some("--repo") if repo.is_none() => repo = Some(PathBuf::from(value)),
            Some("--state-dir") if state.is_none() => state = Some(PathBuf::from(value)),
            _ => anyhow::bail!("用法 --repo <绝对仓库路径> --state-dir <新隔离目录>"),
        }
    }
    let repo = repo.ok_or_else(|| anyhow::anyhow!("缺少 --repo"))?;
    let state = state.ok_or_else(|| anyhow::anyhow!("缺少 --state-dir"))?;
    anyhow::ensure!(
        repo.is_absolute() && repo.join(".git").exists(),
        "仓库须为含 .git 的绝对路径"
    );
    anyhow::ensure!(
        state.is_absolute() && !state.exists(),
        "状态目录须为尚不存在的绝对路径"
    );
    let repo = repo.canonicalize()?;
    let parent = state
        .parent()
        .ok_or_else(|| anyhow::anyhow!("状态目录缺少父目录"))?
        .canonicalize()?;
    anyhow::ensure!(!parent.starts_with(&repo), "状态目录须位于仓库外");
    Ok((repo, state))
}

fn main() -> anyhow::Result<()> {
    let (repo, state) = preview_paths()?;
    std::fs::create_dir(&state)?;
    let storage: Arc<dyn Storage> = Arc::new(RedbStorage::open_with_key(
        &state.join("preview.redb"),
        &[0x42; 32],
    )?);
    let path = repo
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("仓库路径须为 UTF-8"))?;
    let config = RepoConfig::from_path(path);
    futures::executor::block_on(storage.save_repo(&config))?;
    eprintln!("Git 验收仓库 {}", repo.display());
    eprintln!("隔离状态目录 {}", state.display());

    gpui_kit::platform::application()
        .with_assets(OperlithAssets)
        .run(move |cx: &mut App| {
            gpui_kit::component::init(cx);
            operlith_ui::apply_theme(Mode::Light, cx);
            cx.bind_keys([KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-q"
                } else {
                    "ctrl-q"
                },
                Quit,
                None,
            )]);
            cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
            cx.set_menus(vec![Menu {
                name: "Operlith".into(),
                items: vec![MenuItem::action("Quit Operlith", Quit)],
                disabled: false,
            }]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            let window = cx.open_window(
                WindowOptions {
                    app_id: Some("app.likanug.operlith".into()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Operlith Git Preview".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1008.0), px(672.0))),
                    ..Default::default()
                },
                move |window, cx| {
                    let view = operlith_tool_vcs::create_vcs_view(
                        Arc::new(GitDriverImpl::new()),
                        storage,
                        window,
                        cx,
                    );
                    cx.new(|cx| Root::new(view, window, cx))
                },
            );
            cx.spawn(async move |cx| match window.await {
                Ok(_) => cx.update(|cx| cx.activate(true)),
                Err(error) => {
                    eprintln!("Git 验收窗口启动失败：{error}");
                    std::process::exit(1);
                }
            })
            .detach();
        });
    Ok(())
}
