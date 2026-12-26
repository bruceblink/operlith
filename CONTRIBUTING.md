# 参与贡献

感谢你愿意改进 Operlith。Operlith 是基于[上游项目](https://api.github.com/repositories/1221331978)演进的独立、本地优先跨平台开发者桌面项目。欢迎 Bug 报告、功能建议、文档改进和代码贡献。

本仓库负责平台化架构、内置工具和独立产品方向。确认某项修改对上游也通用时，请从上游基线单独整理一个小范围 PR；不要把平台专属设计、未完成的插件 API 或下游产品决策混入上游贡献。

## 开始之前

- 提交 Bug 前，请搜索已有 Issue，避免重复报告。
- 涉及密码、连接串、服务器地址、数据库内容、SSH 私钥或令牌的问题，**不要**公开提交 Issue；请按 [SECURITY.md](SECURITY.md) 的流程报告。
- 大型功能、架构调整或兼容性变化，请先创建 Feature Request Issue 说明目标和使用场景，确认方向后再投入实现。

## 本地开发

开发环境需要 Git、rustup 和当前平台的构建工具。仓库通过 `rust-toolchain.toml` 统一使用 Rust stable；完整的首次运行说明见 [开发入门指南](docs/03-development-guide.md)。Windows 先执行 `scripts/windows/enable-msvc-toolchain.ps1`，脚本固定加载 Visual Studio 18 2026 的 MSVC host/target。

Windows、Linux 和 macOS 使用相同的 Cargo 命令：

```bash
cargo run -p operlith-bin
cargo build
cargo fmt-check
cargo check-all
cargo clippy-all
cargo test-all
```

仓库通过 `rust-toolchain.toml` 统一使用 Rust stable，通过 `.cargo/config.toml` 提供跨平台 Cargo aliases。`Makefile` 只负责打包、数据库测试和源码检查；日常应用运行与 Rust 质量检查不需要安装 Make。

首次克隆或切换到新的工作区后，启用提交前源码尺寸检查：

Linux/macOS：

```bash
./scripts/install-githooks.sh
```

Windows PowerShell：

```powershell
.\scripts\install-githooks.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows\check-source-size.ps1
```

安装了 Make 的环境可以执行 `make install-hooks`，该目标会根据当前系统调用对应脚本。安装后，hook 会在每次提交前检查 Rust 源文件是否超过 600 行，并运行 `cargo clippy --workspace --all-targets -- -D warnings`；任一检查失败，提交会被拒绝。

数据库基础设施改动需要真实环境验证时，运行 `make db-test`。该命令会启动专用 Docker 容器并写入测试数据；`make db-test-clean` 会删除这些测试容器、卷和凭据。

## 开发与提交

1. 默认在最新 `main` 开发。开始前检查工作树和远端状态，获取远端提交。有本地提交时，将其变基到最新上游提交。
2. 每个独立功能或修复单独验收、提交并正常推送。为核心逻辑补充测试，运行与改动范围匹配的验证命令。
3. 用户明确要求或分支保护要求 PR 时，从最新 `main` 创建聚焦分支。一个 PR 只解决一个明确问题，说明方案、验证结果和需要人工验证的平台，按分支保护要求合并。
4. 不要在提交、截图、日志或测试数据中包含真实凭据、用户数据或私有服务地址。

CI 会在 Linux、macOS 和 Windows 上检查格式、编译、Clippy、测试和桌面打包逻辑。维护者可能要求补充测试、拆分范围或调整实现后再合并。

## English summary

Contributions are welcome. This repository is an independent downstream project based on the [upstream project](https://api.github.com/repositories/1221331978). Develop on the latest `main` by default. Validate and push each independent change. Use a focused branch and pull request when requested or required by branch protection. Keep platform-specific work here and prepare general fixes as separate upstream pull requests when appropriate. Please use public issues for reproducible bugs and feature discussions, run the relevant checks, enable the repository pre-commit hook with `scripts/install-githooks.sh` or `scripts/install-githooks.ps1`, and never include credentials or private data. Report security-sensitive issues through [SECURITY.md](SECURITY.md).
