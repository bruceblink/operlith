# 桌面端构建与发布（Linux + macOS + Windows）

> 状态：Linux x86_64、Windows x64、macOS ARM64 安装包已通过 GitHub Actions 发布；后续版本继续由同一工作流构建和校验。
>
> 更新日期：2026-12-13。
>
> 版本记录：[CHANGELOG.md](../CHANGELOG.md)；开发与验收缺口统一见[主线开发计划](01-development-plan.md)。
>
> 本地负责开发与复现。Desktop CI 生成并验证安装包，Desktop Release 复用这些安装包并发布。

## 结论

构建与发布入口分工如下：

| 入口 | 用途 | 是否发布 |
|---|---|---:|
| `cargo dev-release` | 本地运行当前平台的优化构建 | 否 |
| `cargo build` / `cargo run -p ramag-bin` | 三个平台统一的本地编译与运行入口 | 否 |
| `scripts/build-windows.ps1` | Windows MSVC 本机 debug / Release 构建校验 | 否 |
| `scripts/package-windows.ps1` | Windows 本机复现完整 Release 打包 | 否 |
| `make dmg-*` | macOS 本机生成指定架构的开发 DMG | 否 |
| `make mac-package` | macOS 本机复现 ARM64 Release 打包 | 否 |
| `make linux-package` | Linux x86_64 本机生成 deb 与 AppImage | 否 |
| `Desktop CI` | PR 和 main 执行质量门禁；手动选择 `build_packages` 在 main 构建三平台正式安装包 | 否 |
| `Desktop Release` | 通过 `v*` 标签或手动指定标签发布该提交已通过 CI 的安装包 | 是 |

`cargo dev-release` 不创建安装包，也不代表对外发布。

最终 GitHub Release 固定包含：

```text
Ramag-<version>-windows-x64-setup.exe
Ramag-<version>-macos-arm64.dmg
Ramag-<version>-linux-amd64.deb
Ramag-<version>-linux-x86_64.AppImage
SHA256SUMS.txt
update-manifest.json
```

当上一稳定版的同平台安装包可以生成更小的补丁时，还会附加
`Ramag-<version>-<platform>.<ext>.from-<previous-version>.bsdiff`。
这些补丁为可选下载优化，四个完整安装包始终保留。

- Windows 安装包提供当前用户安装、快捷方式、覆盖升级和卸载。
- macOS ARM64 包用于 Apple Silicon。
- Linux x86_64 提供 Debian 安装包与可直接运行的 AppImage。
- 校验文件用于发现下载损坏；不能替代代码签名与公证。

## 更新检测与下载

本节描述当前源码中的更新行为；已经发布的旧版本不会因此自动获得新界面。
正式构建在启动 `3s` 后检查自动检测设置。设置默认开启，保存在本地加密存储中。
关闭后停止后台网络检查，手动检查仍可用。调试构建只通过关于页手动检查。

成功检查后 `24h` 内复用已有结果。程序每 `60s` 读取开关和检查条件；失败可在下一轮重试。
缓存只有版本号、缺少新版本的安装包信息时，会重新读取清单。
关于页提供手动检查、安装包下载、进度、取消和打开已校验文件所在目录。
手动检查完成且没有新版本时，在按钮下方显示“当前已是最新版本”。
下载并通过 SHA-256 校验后，“下载安装包”切换为“安装安装包”。
用户点击后，Windows 启动安装器，macOS 打开 DMG，Linux 通过系统关联程序打开安装包。
启动失败时保留按钮并显示具体原因。安装步骤由用户确认，程序不会自行退出。
这一按钮切换和检查结果提示已随 `v0.9.1` 正式发布；`v0.9.0` 安装包仍使用原界面。

### 差分下载条件

差分包采用 BSDIFF40 格式，表示两个完整安装包的字节差异，不表示运行中程序文件的差异。
以下条件全部满足时才使用：

- Release 清单包含当前平台完整包，以及来自当前运行版本的 `delta` 字段。
- 本机更新缓存仍保留对应版本的旧安装包，文件大小和 SHA-256 与清单一致。
- 旧包和新包各不超过 `128 MiB`，补丁小于新完整包；旧包和补丁需要读入内存。
- 补丁下载和 SHA-256 校验成功，重建文件的大小与完整包 SHA-256 也一致。

缺少旧包、版本不匹配或可选差分元数据无效时，直接下载完整包。
补丁下载、校验或重建失败时回退完整包；用户取消时停止该次操作。
首次从浏览器安装的用户通常没有更新缓存，因此首次应用内下载使用完整包。
新版本安装后继续保留下载缓存，后续版本才可能复用该安装包。
压缩安装包不保证能产生较小补丁，也不保证每次更新都节省流量。

### 发布与兼容性

清单继续使用 `schema_version: 1`，完整安装包记录新增可选的 `delta` 对象，
包含旧版本、旧包名称/大小/SHA-256 和补丁名称/大小/SHA-256。
旧清单不需要补齐该字段。客户端下载完整包时仍受既有 `512 MiB` 大小上限约束。

发布任务读取上一稳定 Release 的清单，核对旧安装包大小和 SHA-256，再调用
`scripts/generate-update-deltas.sh` 生成补丁。每个补丁必须经过 `bspatch` 重建、
逐字节比较和 SHA-256 检查，且小于完整包。生成失败时发布完整安装包。
补丁和完整包一起加入 `SHA256SUMS.txt`。本地测试通过不代表 GitHub 已生成或发布这些补丁。

可重复的本地验证入口：

```powershell
./scripts/update-test/run-local-release-tests.ps1
```

脚本使用 WSL `Ubuntu-24.04` 的 Docker 和 OpenSSL，启动 `nginx:1.31.9-alpine`，
只绑定回环地址。测试专用 HTTPS 客户端把 `github.com` 解析到该端口，并仅在测试中接受
临时自签名证书。生产客户端继续使用正常证书验证。测试检查清单读取、差分重建、
损坏补丁的完整包回退、预先取消、下载中取消和完整包摘要不匹配，并清理本次创建的容器和临时目录。
Linux CI 另执行 `bash scripts/test-update-deltas.sh`，使用真实 `bsdiff` 和 `bspatch`
复核发布脚本。

## 版本唯一来源

版本来自根 `Cargo.toml`：

```toml
[workspace.package]
version = "0.11.0"
```

发布标签必须完全一致：

```text
Cargo version 0.11.0  →  tag v0.11.0（仅在验收通过后创建）
```

三个平台的脚本都通过 `cargo metadata --locked --no-deps` 读取唯一的 `ramag-bin` 版本。标签、应用版本或产物版本不一致时，发布会在上传前失败。

macOS 的 `CFBundleShortVersionString` 和 `CFBundleVersion` 按 Apple 要求只使用 SemVer 数字核心，例如 `1.2.3-beta.1` 对应 `1.2.3`；完整 Cargo 版本同时写入 `RamagCargoVersion`，并用于标签与文件名校验。

## 文件职责

```text
scripts/build-windows.ps1
    Windows 原生构建；负责 Rust、FXC、PE、版本资源和 DLL 依赖检查

scripts/package-windows.ps1
    Windows Release 打包；负责版本、Inno Setup、冒烟测试和 SHA-256

scripts/windows/ramag.iss
    Windows 安装器行为

scripts/windows/test-installer.ps1
    Windows 静默安装和卸载冒烟测试

scripts/windows/package.Tests.ps1
    Windows 版本与标签回归测试

scripts/build-dmg.sh
    macOS 指定架构构建；负责 APP、Info.plist、adhoc 签名和 DMG

scripts/package-macos.sh
    macOS Release 打包；负责构建 ARM64、挂载复验和 SHA-256

scripts/macos/release-lib.sh
    macOS 发布脚本共用的 Cargo 版本与标签校验

scripts/macos/package-tests.sh
    macOS 版本与标签回归测试

scripts/package-linux.sh
    Linux x86_64 Release 打包；负责 deb、AppImage、结构复验和 SHA-256

scripts/linux/release-lib.sh
    Linux 发布脚本共用的 Cargo 版本、产物命名与标签校验

scripts/linux/package-tests.sh
    Linux 版本、产物命名与桌面元数据回归测试

.github/workflows/desktop-ci.yml
    三平台质量检查、安装包构建、验证和产物上传

.github/workflows/desktop-release.yml
    核验并发布与标签对应的 CI 产物
```

工作流只负责调用平台脚本和汇总产物，不在 YAML 中复制平台打包逻辑。

## GitHub Actions 流程

```text
Desktop CI（PR、main push、普通手动运行）
  → 一次共享源码检查
  → 三平台质量检查，不生成安装包

Desktop CI（main 手动运行，build_packages=true）
  → 同一提交的完整质量检查
  → 构建并验证安装包
  → 按提交保存 Windows、macOS 和 Linux 产物

Desktop Release 收到 v* 标签或手动输入的标签
  → 查找同一提交的成功 CI 并下载三平台产物
  → 核对版本和 SHA-256，从 CHANGELOG 生成变更说明及更新清单
  → 创建草稿，核对 GitHub 返回的资产名称、大小和 SHA-256 摘要
  → 发布并再次核对公开 Release
```

Desktop CI 对拉取请求及 main 的代码变更执行统一的质量门禁。共享源码检查只运行一次格式、源码尺寸与日志规范检查；随后同一 matrix 任务在 Linux、macOS 和 Windows 上使用相同的严格 Clippy 全目标命令与完整 workspace 测试命令（含默认文档测试），不再按平台选择不同测试范围。三个平台保留各自的原生工具链准备与隔离系统凭据存储测试。Clippy 已包含同一工作区和目标的类型检查，不重复运行 `cargo check-all`。原 Windows 专项测试已纳入完整工作区，不再单独编译。Windows 源码尺寸检查与共享检查重复，不再运行第二次。

自动质量任务仅针对目标为 main 的 PR 和 main push。触发范围为 Cargo workspace（含原生代码、资源、字体、proto 和测试夹具）、Cargo 配置、两个桌面工作流、实际 CI/打包脚本和许可证；独立本地 Docker 集成脚本、Git hooks 安装脚本、导入辅助脚本和纯 Markdown 文档不触发。新增构建输入时须同步检查路径过滤器（包括 Rust 文档测试引用的外部文件）。如仓库启用了必需状态检查，需确认纯文档 PR 不因工作流未触发而永久等待；不得绕过必需检查。Linux 普通质量任务不额外安装打包工具与 Xvfb；手动完整验收仍安装并运行对应检查。三平台严格 Clippy、完整 workspace 测试、隔离系统凭据测试及发布验证不变。

可选 UI profiler 的编译与 7 项专项测试、原生窗口启动冒烟测试、平台打包脚本验证统一在手动完整验收中执行。普通 PR 和 main push 不再额外触发这些任务；工作区测试仍包含默认测试目标与普通 examples 的构建。手动验收复用当次工作区测试构建的 `ui-preview`，不存在时才补充编译；Linux 使用 Xvfb，macOS 和 Windows 使用各自原生窗口。Windows 新增预览启动检查须取得实际 Runner 证据。修改可选特性、原生窗口启动或打包脚本时，应手动执行完整验收。

仅当在 main 手动触发 Desktop CI 并明确启用 `build_packages` 时，各平台在质量检查成功后打包、验证并上传产物，保留 14 天。普通质量运行与打包运行使用不同并发组；普通提交不会取消正式打包任务。发布 profile、原有安装包结构、SHA-256、标签和发布权限不变。

CI 使用固定提交的 `Swatinem/rust-cache` 缓存外部 Rust 依赖及其编译中间产物，按平台、实际 Rust 工具链和 Cargo 配置、依赖状态区分。成功的 main 普通质量任务与同仓库 PR 可保存缓存；PR 缓存由 GitHub 限定在该 PR 的合并引用范围，不会覆盖 main 缓存。外部 fork PR 和打包任务只恢复缓存；失败任务不保存缓存。开发及测试 profile 在 CI 中关闭调试符号和增量编译，避免跨 Runner 转移大型中间状态。正式 release profile 不变。首次迁移为冷缓存，不能用首次耗时或历史结果声称优化已达标。2026-12-08 的首次迁移运行 #48076910264 在三个平台均未命中缓存：macOS 21m46s、Windows 17m57s、Linux 13m57s。macOS 工作区测试编译 7m27s、随后原生冒烟入口重复编译 2m20s；Windows 四条专项测试命令的合计步骤耗时 7m00s。后续矩阵使用相同的三平台工作区测试范围，统一调整专项验收触发条件；旧平台耗时不可直接当作同等工作量的对比。矩阵显式保留原有缓存前缀，避免因 job 重命名而清空缓存。以相同质量范围的冷、热缓存运行分别记录耗时与缓存传输。

Desktop Release 从同一仓库查找 `main` 上目标提交的成功 CI。只有同一次运行包含有效的三平台产物，才会下载并核验。发布任务在 `desktop-release` 环境中运行，拥有读取 Actions 和发布 Release 的权限。发布阶段复用安装包，编译只在 CI 执行。

已正式发布的同名 Release 不会被覆盖；失败后遗留的草稿可以由同一标签工作流重试。所有外部 Action 都固定到完整 commit SHA。

## 如何使用

### 手动验证

在 GitHub 仓库中进入：

```text
Actions → Desktop CI → Run workflow → main
```

推送 `main` 只执行日常质量门禁；默认手动运行额外执行完整专项验收，但不创建安装包。需要安装包时，在当前 `main` 提交上手动勾选 `build_packages` 后运行。一次成功的打包运行包含以下三份产物：

- Windows Artifact：安装器、平台 SHA-256。
- macOS Artifact：ARM64 DMG、平台 SHA-256。
- Linux Artifact：deb、AppImage、平台 SHA-256。

首次启用工作流、修改构建脚本或升级 GPUI/Xcode/Windows SDK 后，都应先手动运行。

### 正式发布

本节是唯一正式发布规范。版本号遵循 SemVer；新增兼容功能或较大用户可见改进使用 minor，兼容修复使用 patch，不兼容变更按版本兼容策略单独评估。稳定版标签为 `vX.Y.Z`，预发布标签与稳定版分开，预发布不得作为稳定更新。

#### 阶段 R0：版本准备

- 冻结拟发布范围，以当前 main 和上一正式稳定 Tag 的差异为依据。
- 通过独立 PR 同步 `Cargo.toml`、`Cargo.lock`、`README.md`、`CHANGELOG.md`、主线开发计划与本手册。README 区分源码版本和正式版本；CHANGELOG 使用精确版本标题和“待发布”，不预填发布日期。
- 运行 `cargo metadata --locked --no-deps`、适用的本地检查和真实桌面验收；记录缺失环境，不把 Headless 或启动冒烟当成完整原生交互验收。
- PR 通过源码及三平台质量门禁后合并；记录合并后完整 SHA。不得使用 PR head、旧 main 或其他版本的 CI 替代。

#### 阶段 R1：正式打包 CI

在目标提交仍为 `main` HEAD 时运行 Desktop CI，明确启用 `build_packages=true`。等待该 SHA 的完整 CI 成功，确认同一次运行包含 Windows、macOS、Linux 三份未过期产物；保留四个完整安装包、平台摘要和专项验收记录。普通 CI 通过不满足发布门禁。检查三平台签名、公证与真实性证据；未签名、临时签名、凭据缺失或未核验均不是通过。若继续沿用未签名的历史分发方式，必须有针对本版本的明确授权及风险披露，不能默认继承。无授权时停止。

#### 阶段 R2：Tag 前置核查

确认没有并行发布者，已配置并核验下文的 Environment 与 Tag Ruleset 保护。使用带仓库读取权限的 GitHub CLI，在最新源码仓库中执行（示例为候选 0.11.0；此命令不会创建 Tag）：

```bash
git fetch origin main --tags
commit="$(git rev-parse origin/main)"
bash scripts/find-desktop-ci-artifacts.sh --pre-tag v0.11.0 "$commit" \
  bruceblink/ramag-platform release-ci-evidence.txt
```

脚本检查远端 main SHA、Cargo 版本、远端同名 Tag/Release 不存在，以及目标提交的成功打包 CI 与三平台产物，输出 run_id 和 commit。任何失败停止发布。人工核验签名、保护规则和发布审批仍是必需条件，不由此脚本代替。

只有 R0、R1、R2 通过后，在确保 main 未移动的情况下创建附注标签并推送精确引用：

```bash
git tag -a v0.11.0 "$commit" -m "Ramag 0.11.0"
git push origin refs/tags/v0.11.0
```

若版本要求加密签名 Tag，使用受控签名密钥创建 `git tag -s` 并执行 `git verify-tag`；附注 Tag 本身不等于签名 Tag。不得先推 Tag 再补 CI，不得移动或覆盖已推送的 Tag。

#### 阶段 R3：发布与独立验收

Desktop Release 复用同一 CI 的安装包，读取标签提交中的 CHANGELOG 版本条目生成变更说明，生成 SHA-256 和更新清单。上传到草稿后核验所有资产的名称、大小和 GitHub SHA-256 摘要，验证成功才公开；公开后再次核验元数据。发布验收还须独立下载四个完整安装包、可用差分包和两个清单，执行 `sha256sum --check SHA256SUMS.txt`（macOS 可用 `shasum -a 256 -c SHA256SUMS.txt`），核对更新清单版本、标签、资产名称、大小、摘要及差分来源，核验签名与目标平台安装/启动证据。仅 API 摘要存在不代表独立下载复算或签名通过。

本产品当前为原生桌面应用，不发布 OCI 产品镜像；数据库、Kafka、MQTT 等测试容器镜像不属于 Release，镜像检查记为“不适用”。若未来发布产品镜像，则发布前按不可变 digest 核验候选镜像、运行冒烟、签名与来源证明，正式发布后确认镜像版本标签仍指向该 digest。

记录完整准备提交 SHA、PR/CI/Release URL、CI run ID、Tag 对象及解析提交、每个安装包与差分包 SHA-256、更新清单、签名/公证结果、实际平台验收及所有例外。确认 GitHub Release 非草稿、稳定版非预发布、Tag 对应正确提交、资产完整后才标记正式交付。根据实际 published_at 在后续文档提交中补写 CHANGELOG 日期及 README/计划状态，不回写或移动已发布 Tag。

已推送的标签保留原提交。如果发布失败，在 `main` 手动运行 Desktop Release，填写原 `release_tag`。若 CI 产物过期或缺失，先重跑该提交原有的打包 CI（保留原参数）。如果该提交仍是 `main` 的最新提交，也可手动触发 Desktop CI 并启用 `build_packages`。普通质量运行不能替代打包运行；不能使用其他提交的产物。恢复产物后再重试发布。

正式使用前必须在 GitHub 设置中完成：

- 创建名为 `desktop-release` 的 Environment，建议配置 Required reviewers，并禁止管理员绕过。
- 为 `v*` 建立 Tag Ruleset，限制谁可以创建、更新和删除发布标签。

这些保护由 GitHub 仓库设置生效。2026-12-13 已启用两条 `v*` 标签规则。
规则 `29400031` 仅允许仓库管理员创建标签，规则 `29400026` 禁止更新和删除标签。
本次发布经所有者同意沿用 `desktop-release` 环境的设置，该环境未配置审批人。

## 本地 Windows 构建

日常开发先在当前 PowerShell 激活 Windows MSVC 工具链；脚本通过 `vswhere.exe` 和 `vcvarsall.bat` 加载 Visual Studio 18 2026 的 x64 编译器、链接器、Windows SDK 和 CMake，并固定使用 `Visual Studio 18 2026` 的 x64 CMake 生成器，然后直接使用统一的 Cargo 命令：

API 工作台的 gRPC 构建期 DescriptorSet 使用工作区内的 `protox` 纯 Rust 编译器生成，不依赖单独安装的 `protoc`；Windows 构建仍需要本节列出的 MSVC、Windows SDK、CMake 和 Release 所需的 `fxc.exe`。

`ramag-bin/build.rs` 为 Windows `ramag` 主线程预留 `4 MiB` 栈空间，以避免数据库结果视图的布局和绘制调用链耗尽默认栈。2026-09-26 已用 MSVC 构建及真实窗口验证 MySQL 结果网格和 10,000 行分页；GNU 链接参数已配置，但当次没有验证。此设置不改变查询分页或结果上限。

```powershell
. .\scripts\windows\enable-msvc-toolchain.ps1
cargo build
cargo run -p ramag-bin
```

日常 Windows x64 构建使用快速 Release profile；MSVC 路径统一使用 VS18 默认 MSVC/UCRT 运行库，并执行 Windows PE、版本资源和 DLL 依赖校验：

```powershell
.\scripts\build-windows.ps1 -Release -Fast
```

快速构建产物位于所选目标目录的 `target/<target>/release-fast/`。正式发布构建仍使用完整 Release profile：

```powershell
.\scripts\build-windows.ps1 -Release
```

正式 Windows 安装包脚本固定使用完整 Release profile，不受 `-Fast` 影响。

## 本地 Windows 打包

普通打包：

```powershell
pwsh ./scripts/package-windows.ps1
```

同时执行静默安装和卸载：

```powershell
pwsh ./scripts/package-windows.ps1 -SmokeTest
```

本地冒烟测试会拒绝覆盖正在运行或已经安装的 Ramag。输出位于：

```text
target/windows-dist/
```

### Windows 安装器约束

- 永久 `AppId=com.axemc.ramag`，首个公开版本发布后不得修改。
- 当前用户安装到 `%LOCALAPPDATA%\Programs\Ramag`，不请求管理员权限。
- 最低 Windows 版本为 Windows 10，应用架构为 x64。
- 安装界面支持英文和简体中文。
- 创建开始菜单快捷方式；桌面快捷方式默认不选中。
- 复用 `Local\RamagSingleInstanceMutex`，升级或卸载前要求退出 Ramag。
- 卸载程序文件和快捷方式，不删除用户数据库、凭据、媒体或日志。
- 安装包包含项目 `LICENSE`。
- Git 与 OpenSSH 是部分功能的外部运行时前提，不随安装包捆绑。

构建脚本允许 Windows 系统提供的 MSVC/UCRT 运行库，并拒绝未随包提供的非系统 DLL 依赖。

## 本地 Linux 打包

Linux x86_64 上生成正式结构的 Debian 安装包与 AppImage：

```bash
make linux-package
```

输出位于：

```text
target/linux-dist/
```

打包需要 `dpkg-deb`、`linuxdeploy`、`mksquashfs`、`patchelf` 等工具及 GPUI 的 Linux 构建依赖。日常可先运行 `make linux-package-test`，只验证版本、产物命名和桌面元数据，不编译应用或下载 AppImage 工具。

### Linux 应用约束

- 仅构建 `x86_64-unknown-linux-gnu`，产物架构必须为 x86-64。
- Debian 安装包安装到 `/usr/bin/ramag`，同时包含桌面文件、SVG 图标与项目 `LICENSE`。
- AppImage 包含相同的应用二进制、桌面元数据、图标和许可文件，并在生成后执行解包复验。
- Linux 当前不启用系统剪贴板集成；数据库、Git、SSH、云存储等工作台不受影响。

## 本地 macOS 打包

正式结构的 ARM64 打包：

```bash
make mac-package
```

平台开发包：

```bash
make dmg             # 当前架构
make dmg-arm64       # Apple Silicon
```

`make mac-package` 输出位于：

```text
target/macos-dist/
```

### macOS 应用约束

- Bundle ID 永久为 `com.axemc.ramag`。
- 最低系统版本为 macOS 12.0；编译时同时设置 Mach-O deployment target。
- 正式发布生成 ARM64 单架构 DMG，应用只能包含 `arm64`。
- DMG 内应用名固定为 `Ramag.app`，并提供指向 `/Applications` 的快捷方式。
- DMG 使用 macOS 原生 ULMO（LZMA）压缩；该格式要求 macOS 10.15+，低于应用要求的 macOS 12.0。
- APP 内包含 ICNS 图标和项目 `LICENSE`。
- 所有内容完成后才签名；当前使用 adhoc 签名，并执行 `codesign --deep --strict` 校验。
- DMG 创建后会校验文件系统、只读挂载并再次验证 APP、版本、架构和签名。

## 自动验证

### Windows

- 使用 Rust stable，固定构建 `x86_64-pc-windows-msvc`。
- Pester 覆盖版本转换、Cargo 元数据读取和标签匹配。
- MSVC 路径校验 VS18、Windows SDK、Visual Studio CMake 生成器、FXC、Inno Setup、PE x64、GUI 子系统和版本资源。
- 使用系统 MSVC/UCRT 运行库，并拒绝未打包的非系统 DLL。
- 验证安装器静默安装、版本和卸载。

### macOS

- 使用 Rust stable 构建 `aarch64-apple-darwin`。
- shell 回归测试覆盖 Cargo 版本、Bundle 版本和标签匹配。
- 校验 Info.plist、Bundle ID、完整 Cargo 版本和 macOS 12.0 deployment target。
- 使用 `lipo` 确认应用只包含 `arm64` 架构。
- 严格验证 APP adhoc 签名。
- 验证 DMG 文件系统，挂载后再次检查 APP 和 `/Applications` 快捷方式。

### Linux

- 使用 `--locked` 构建 `x86_64-unknown-linux-gnu` Release。
- shell 回归测试覆盖 Cargo 版本、产物命名、标签匹配和桌面元数据。
- 校验 ELF x86-64 架构、Debian 包结构，以及 AppImage 内的二进制、桌面文件、图标与许可文件。
- 分别生成并复核 Debian 安装包、AppImage 和平台 SHA-256 清单。

### 发布汇总

- 三个平台分别生成并校验 SHA-256。
- 发布任务再次校验平台清单，再生成包含全部四个安装产物的 `SHA256SUMS.txt`。
- 只有三个平台都成功，标签发布任务才会启动。

## 仍需人工验收

### Windows

- Windows 10 x64 与 Windows 11 x64 的安装、覆盖升级和卸载。
- 开始菜单、桌面快捷方式、单实例、托盘和全局快捷键。
- GPUI DirectX 渲染、Credential Manager 和剪贴板监听。
- 若声明支持，验证 Windows 11 ARM64 的 x64 模拟运行。

### macOS

- Apple Silicon Mac 的安装和首次启动。
- Dock 图标、关窗保活、重新打开、全局快捷键和单实例行为。
- GPUI Metal 渲染、Keychain、剪贴板监听和系统权限提示。
- 升级后用户数据库、凭据和日志保持不变。
- 完成正式签名与公证后，在带 quarantine 属性的真实下载文件上验证 Gatekeeper。

### Linux

- 在 Ubuntu 24.04 x86_64 验证 deb 安装、卸载、桌面菜单启动和 AppImage 直接运行。
- 验证 X11 / Wayland 下的 GPUI 渲染、系统字体、文件选择器和 OpenSSH 集成。
- 验证升级后用户数据库、凭据和日志保持不变。

## 签名与公证状态

历史对外产物尚未达到无警告分发状态。下列是仓库记录的签名边界，不是对 0.11.0 候选安装包的实测结果：

- Windows EXE 和安装器未做 Authenticode 签名，可能显示未知发布者或 SmartScreen 警告。
- macOS APP 只有 adhoc 签名，DMG 未做 Developer ID 签名和 Apple 公证，下载后可能被 Gatekeeper 阻止。
- Linux deb 与 AppImage 未做发行版仓库签名或独立代码签名，需使用 Release 提供的 SHA-256 清单校验来源与完整性。

macOS 正式签名与公证应按以下顺序接入：

1. 从受保护 Environment 临时导入 Developer ID Application 证书。
2. 使用 Hardened Runtime 签名 `Ramag.app` 并严格验证。
3. 创建并签名 DMG。
4. 使用 `xcrun notarytool submit --wait` 提交公证。
5. 使用 `xcrun stapler staple` 附加票据，并执行 Gatekeeper 验证。
6. 最后生成 SHA-256，再交给无签名凭据的发布任务。

Windows 应在受保护任务中签名应用、Inno Setup 安装器和卸载器，并添加 RFC 3161 时间戳。各平台的证书、口令、Apple ID、API Key 或 OIDC 参数都不得写入仓库。

签名验收记录按实际平台和包分别保存：

- macOS：核对 `codesign --verify --deep --strict --verbose=2`、签名身份、`spctl --assess` 及 `xcrun stapler validate`；adhoc 不等于 Developer ID 或公证通过。
- Windows：在真实 Windows 使用 `Get-AuthenticodeSignature` 或 `signtool verify /pa /v` 验证安装器和安装后的应用、发布者身份及时间戳。
- Linux：若提供独立签名，按声明的公钥和签名机制验证 deb/AppImage；只有 SHA-256 时记录为无独立签名，不能称为发布者身份认证。
- Git Tag：分别记录附注类型与加密签名验证；没有可信签名密钥时不能声称已签名。

签名后的最终字节必须参与 CI 产物摘要与 Release 摘要校验。正式签名状态或明确批准的例外在推 Tag 前记录。

## Inno Setup 许可边界

仓库未配置 Inno Setup 商业许可证。标准编译器仍可完成构建，但可能显示 `Non-commercial use only`。Inno Setup 官方请求符合其定义的商业用户购买许可证，同时说明这并非严格强制；Ramag 如果进入商业使用，应在正式发布前自行确认许可需求。

简体中文翻译固定自 Inno Setup 官方仓库提交 `683ee7e`，同目录保留上游许可，避免依赖 Runner 的可选语言文件。

## 构建环境边界

- Windows 使用明确的 `windows-2025` x64 Runner。
- macOS 使用明确的 `macos-15` ARM64 Runner，并只构建 `aarch64-apple-darwin`。
- Linux 使用明确的 `ubuntu-24.04` x64 Runner。
- 三个平台都使用 `rust-toolchain.toml` 配置的 stable 工具链。Desktop CI 按平台、工具链和依赖状态恢复精简的 Cargo 依赖及编译缓存，不保存整个 `target/` 的工作区构建和发布产物；发布读取独立的安装包产物。
- Runner 标签内部的 Visual Studio、Windows SDK、Xcode 和系统工具仍会滚动更新，因此不是字节级可复现构建。

工具链或 GPUI 升级后，重新运行 Desktop CI 并执行真实桌面验收。

## 参考资料

- [GitHub Actions Runner Images](https://github.com/actions/runner-images#available-images)
- [macOS 15 ARM64 Runner 清单](https://github.com/actions/runner-images/blob/main/images/macos/macos-15-arm64-Readme.md)
- [Windows Server 2025 Runner 清单](https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-VS2026-Readme.md)
- [GitHub Actions 工作流语法](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)
- [GitHub Environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)
- [GitHub Rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)
- [Apple CFBundleVersion](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundleversion)
- [Apple CFBundleShortVersionString](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundleshortversionstring)
- [Apple Notarizing macOS software before distribution](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)
- [Inno Setup 商业许可证说明](https://jrsoftware.org/isorder.php)

### 仓库更名兼容桥接（Operlith）

仓库更名不能自动改变已发布的客户端代码。v0.11.0 更新器只认可旧仓库路径。GitHub 将旧地址重定向到新地址时，旧版可能拒绝最新版本地址，不能依赖其自我修复。

兼容更新器固定允许 `bruceblink/ramag-platform` 与 `bruceblink/operlith` 两个准确仓库路径。首次检查保留旧 `releases/latest` 入口，允许 GitHub 重定向到新仓库同一资源。使用已确认的稳定 Tag 构造清单地址；清单版本和 Tag 必须一致。完整包、差分包、校验清单均使用该 Release 来源。GitHub 下载 CDN 只允许已核验的仓库数字 ID `1358779651` 对应路径；允许 GitHub 签名下载参数，但拒绝 GitHub Release 路径本身的查询参数、分片及其他仓库。保留 SHA-256、大小校验、差分校验和全量回退。

本次源码变更不更名、不发布、不重写历史 Tag，不更改安装包名称、应用 ID、用户数据或缓存目录。GitHub 仓库数字 ID 必须在真正更名后再次核验。若希望现有用户保持自动更新，应先发布并安装兼容桥接版本，再改仓库名称；未安装桥接版本的客户端仍需要通过可信 Release 手动升级。保持旧仓库名称空闲，不创建同名替代仓库。更名后独立验证旧地址跳转、新地址和兼容客户端的更新元数据，不以源码测试代替原生安装验收。

本地验证：`cargo test --locked -p ramag-infra-update` 检查解析与差分。macOS/Linux 在安装 Python 3、OpenSSL、Rust 后执行 `python3 scripts/update-test/run-local-release-tests.py`，分别使用旧仓库和更名重定向的合成 HTTPS 夹具，验证精确 Tag 清单、差分成功/失败回退、取消及错误摘要。该脚本不修改用户数据、不请求真实 GitHub，不是原生安装验收。
