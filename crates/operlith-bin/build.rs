//! 构建脚本：Windows 下嵌入 operlith.ico 并设置 GUI 主线程栈空间。
//! 其它平台（macOS 走 .icns bundle）不应用 Windows 专属资源和链接参数。

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../../scripts/icons/operlith.ico");
    println!("cargo:rerun-if-env-changed=OPERLITH_PACKAGE_PUBLISHER");
    // build.rs 的 cfg 反映宿主，判目标平台须用 CARGO_CFG_TARGET_OS 环境变量
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // GPUI 部分视图的布局和绘制调用链会超过默认主线程栈；预览程序也加载这些视图。
        match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => {
                println!("cargo:rustc-link-arg-bin=operlith=/STACK:4194304");
                println!("cargo:rustc-link-arg-examples=/STACK:4194304");
            }
            Ok("gnu") => {
                println!("cargo:rustc-link-arg-bin=operlith=-Wl,--stack,4194304");
                println!("cargo:rustc-link-arg-examples=-Wl,--stack,4194304");
            }
            _ => {}
        }

        // CI supplies the repository owner; local builds fall back to Cargo package metadata.
        let publisher = std::env::var("OPERLITH_PACKAGE_PUBLISHER")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| std::env::var("CARGO_PKG_AUTHORS").ok())
            .unwrap_or_else(|| "Operlith contributors".into());
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../scripts/icons/operlith.ico")
            .set("ProductName", "Operlith")
            .set("FileDescription", "Operlith Developer Toolbox")
            .set("InternalName", "operlith")
            .set("OriginalFilename", "operlith.exe")
            .set("CompanyName", &publisher)
            .set("LegalCopyright", "Copyright (c) Operlith contributors");
        res.compile()?;
    }
    Ok(())
}
