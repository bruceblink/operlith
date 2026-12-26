# Operlith 开发入门指南

本文面向第一次参与 Operlith 开发的贡献者。先建立可运行基线，再沿一条真实功能调用链理解项目。

架构细节请配合阅读[架构说明](02-architecture.md)，任务范围和执行顺序统一参考[主线开发计划](01-development-plan.md)，构建和发布流程请参考[桌面端构建与发布](06-desktop-release.md)。

## 1. 开始之前

Operlith 是一个 Rust 2024 Cargo workspace，桌面界面使用 GPUI。仓库通过 [`rust-toolchain.toml`](../rust-toolchain.toml) 固定使用 Rust stable channel，进入仓库后 rustup 会自动选择对应工具链。

### 1.1 通用依赖

- Git
- rustup
- 系统 Git，供 VCS 功能调用
- OpenSSH，供 SSH、SFTP 和数据库 SSH 隧道使用

### 1.2 平台构建依赖

Windows 使用 Visual Studio 18 2026 Build Tools 的 C++ workload、Windows 10/11 SDK 和 CMake。激活脚本自动定位完整的 VS18 安装，载入 x64 MSVC、Windows SDK 和 CMake，固定使用 `Visual Studio 18 2026` 的 x64 CMake 生成器，并选择官方 `stable-x86_64-pc-windows-msvc` Rust host/target。

如果尚未持久配置 MSVC 工具链，请在普通 PowerShell 中先运行激活脚本。脚本只修改当前 PowerShell 进程，不要求安装或配置 MSYS2、MinGW-w64、Ninja，也不会写入用户级环境变量。激活后直接使用与 Linux、macOS 相同的 Cargo 命令：

```powershell
. .\scripts\windows\enable-msvc-toolchain.ps1
cargo test -p operlith-tool-system --lib
cargo clippy-all
```

如果本机已将 MSVC、SDK、`INCLUDE`、`LIB`、`PATH` 和通用 CMake 设置保存到用户环境变量，
重新启动终端后可直接运行 Cargo。由旧进程启动的集成终端仍继承旧值，需要重启其宿主程序。
Visual Studio 或 SDK 更新后，用激活脚本重新核对工具路径。
`CARGO_TARGET_DIR` 和 `CMAKE_TOOLCHAIN_FILE` 含仓库路径，应在当前项目中管理，避免固定到用户全局环境。

`make db-test` 在 Windows 下调用同一套 MSVC 环境；数据库测试使用的 Cargo 编译缓存也位于仓库 `target/` 内。

环境准备好后，运行、检查和测试始终使用同一组 `cargo` 命令。

macOS 还需要 Xcode Command Line Tools：

```bash
xcode-select --install
```

可以先检查主要工具是否可用：

```powershell
git --version
rustup show active-toolchain
rustc --version
cargo --version
ssh -V
```

## 2. 建立可运行基线

在修改代码前，先从当前分支启动未修改的应用。Windows、Linux 和 macOS 都执行同一条命令：

```text
cd operlith
cargo dev
```

第一次构建需要下载并编译 GPUI 等依赖，耗时会明显长于后续增量构建。启动成功后，建议实际操作一次以下页面：

1. 首页和设置
2. 数据库连接与查询
3. Git 仓库和工作区
4. SSH 连接、终端与 SFTP
5. macOS/Windows 上的剪贴板工具

这一步的目标是建立产品认知，并确认后续异常不是由本地基础环境造成的。

## 3. 项目结构

```text
operlith
├── Cargo.toml（workspace 配置）
├── crates/
│   ├── operlith-bin
│   ├── operlith-ui
│   ├── operlith-tool-*
│   ├── operlith-app
│   ├── operlith-domain
│   ├── operlith-infra-*
│   └── operlith-terminal
├── docs/（说明与设计）
├── scripts/（构建与测试脚本）
├── .github/（CI 与发布工作流）
└── Makefile（任务编排）
```

`Cargo.toml` 统一公共依赖和编译配置；`docs/` 包含架构、性能、设计与发布说明。
`scripts/` 和 `Makefile` 提供打包、集成测试及源码检查入口。各 crate 职责见下表。

依赖方向遵循务实的 Clean Architecture：

```text
operlith-bin（组合入口）
├── operlith-tool-*、operlith-ui（展示层）
├── operlith-infra-*（基础设施适配器）
└── operlith-app（用例编排）
    └── operlith-domain（实体与接口）
```

各层职责如下：

| 层 | 职责 |
|---|---|
| `operlith-domain` | 定义实体、统一错误和 `Driver`、`Storage`、`Tool` 等抽象接口 |
| `operlith-app` | 通过 Domain trait 编排业务用例，提供 Service 和 `ToolRegistry` |
| `operlith-infra-*` | 实现数据库、Git、SSH、剪贴板、本地存储和更新等外部能力 |
| `operlith-tool-*` | 实现用户可以直接操作的具体工具界面和交互 |
| `operlith-ui` | 提供 `Shell`、`HomeView`、设置、主题和共享 UI |
| `operlith-bin` | 创建具体实现、注入依赖、注册工具并启动 GPUI |
| `operlith-terminal` | 提供 GPUI 内嵌终端内核与视图 |

## 4. 程序启动链路

二进制目标由 [`crates/operlith-bin/Cargo.toml`](../crates/operlith-bin/Cargo.toml) 声明，包名为 `operlith-bin`，生成的程序名为 `operlith`，入口文件是 [`crates/operlith-bin/src/main.rs`](../crates/operlith-bin/src/main.rs)。

正常启动链路如下：

```text
cargo dev
    ↓
main()
    ↓
SSH askpass 特殊模式判断
    ↓
初始化日志和单实例控制
    ↓
创建 Storage、Driver 和应用 Service
    ↓
创建静态插件宿主与 ToolRegistry
    ↓
创建并运行 GPUI Application
    ↓
注册主题、快捷键、退出回调和平台后台任务
    ↓
open_main_window()
    ↓
创建 Home、Settings 和各 Tool View
    ↓
注册到 Shell 并创建 Root
```

启动相关代码主要分布在：

| 文件 | 内容 |
|---|---|
| [`main.rs`](../crates/operlith-bin/src/main.rs) | 日志、单实例、GPUI 生命周期、快捷键和后台任务 |
| [`composition.rs`](../crates/operlith-bin/src/composition.rs) | Driver、Storage、Service 和 Tool 的依赖装配 |
| [`windows.rs`](../crates/operlith-bin/src/windows.rs) | 主窗口、工具视图注册、托盘和重复启动唤起 |
| [`shell.rs`](../crates/operlith-ui/src/shell.rs) | ActivityBar、首页、设置和工具页面切换 |

`crates/operlith-bin/build.rs` 是 Cargo 编译期构建脚本，不是程序运行入口。

## 5. 推荐的代码阅读顺序

不要先阅读所有基础设施实现。建议按以下顺序理解项目：

1. 阅读[架构说明](02-architecture.md)，理解分层和依赖方向。
2. 从 [`main()`](../crates/operlith-bin/src/main.rs) 了解应用启动阶段。
3. 阅读 [`composition.rs`](../crates/operlith-bin/src/composition.rs)，了解具体实现如何注入 Service。
4. 阅读 [`windows.rs`](../crates/operlith-bin/src/windows.rs)，了解视图如何创建并注册到 `Shell`。
5. 阅读 [`Tool` trait](../crates/operlith-domain/src/traits/tool.rs) 和 [`ToolRegistry`](../crates/operlith-app/src/tool_registry.rs)。
6. 阅读 [`Shell`](../crates/operlith-ui/src/shell.rs)，理解页面导航和工具视图容器。
7. 选择一个具体工具，沿一次用户操作追踪到基础设施实现。

例如，一次 SQL 查询的主要调用方向是：

```text
查询按钮
→ operlith-tool-dbclient
→ ConnectionService
→ Driver trait
→ MysqlDriver / PostgresDriver
→ 查询结果
→ UI 渲染
```

这种纵向阅读方式比逐个 crate 横向通读更容易建立完整认识。

## 6. 根据开发方向定位代码

| 开发方向 | 首先阅读 | 后续调用链 |
|---|---|---|
| 公共界面、主题、主导航 | `operlith-ui` | `operlith-bin/src/windows.rs` |
| SQL 数据库 | `operlith-tool-dbclient` | `ConnectionService` → `Driver` → `operlith-infra-sql-*` |
| Redis | `operlith-tool-redis` | `RedisService` → `KvDriver` → `operlith-infra-redis` |
| MongoDB | `operlith-tool-mongodb` | `MongoService` → `DocDriver` → `operlith-infra-mongodb` |
| Git | `operlith-tool-vcs` | `GitDriver` → `operlith-infra-git` |
| SSH/SFTP | `operlith-tool-ssh` | `SshService` → `operlith-infra-ssh` → `operlith-terminal` |
| 剪贴板 | `operlith-tool-clipboard` | `ClipboardService` → `ClipboardDriver` → `operlith-infra-clipboard` |
| 本地存储和加密 | `operlith-infra-storage` | `Storage` trait 及使用它的 Service |
| 新增独立工具 | `Tool` 和 `ToolRegistry` | `composition.rs` → `windows.rs` |

### 6.1 新增 Tool 的典型改动范围

新增业务工具须先由用户明确提出，并更新主线开发计划。确认范围后通常需要：

1. 新建 `operlith-tool-*` crate 并实现 `Tool`。
2. 将 crate 加入 workspace。
3. 在 `build_plugin_host_with_storage` 中注册工具及静态插件描述。
4. 在 `open_main_window` 中创建视图。
5. 使用 `Shell::register_tool_view` 注册视图。

这会同时涉及多个 crate，不建议作为第一次改动。

## 7. 第一个开发任务如何选择

第一次改动应尽量限制在一个 crate 内，例如：

- 调整一个已有页面的交互或布局
- 修复一个范围明确的小问题
- 为纯函数补充边界处理和单元测试
- 给现有 Service 增加一个不改变跨层接口约定的小能力

不建议从以下任务开始：

- 新增一种数据库类型
- 新增完整工具
- 重构 `Storage`
- 统一 SQL、KV、文档数据库等语义不同的接口
- 升级 GPUI 或重新解析整个 `Cargo.lock`

这些任务通常会同时穿过 Domain、App、Infra、Tool 和 Bin，需要先充分理解现有接口约定。

## 8. 开发时必须守住的边界

1. `operlith-domain` 不得依赖 GPUI、sqlx、redb、Redis 或具体 Infra crate。
2. `operlith-app` 依赖 Domain trait，不直接创建 MySQL、Redis 等具体实现。
3. 具体实现集中在 `operlith-bin` 组合入口中装配。
4. UI 通过 Service 完成业务操作，不绕过应用层直接访问数据库或存储。
5. SQL、KV、文档、Git 和 SSH 应保留符合自身语义的接口，不制造万能 Driver。
6. 只有在存在真实重复和共同约束时才增加共享层。
7. GPUI 使用 smol，数据库和 SSH 等基础设施使用各自的 Tokio runtime，不要在 UI 任务中直接调用依赖 Tokio reactor 的驱动代码。
8. 剪贴板、托盘和单实例逻辑包含平台条件编译，修改后要检查相关平台 target。

## 9. 日常开发与验证

### 9.1 修改前

确认工作树状态，避免混入无关改动：

```powershell
git status --short --branch
git log -10 --oneline
```

### 9.2 开发过程中

优先执行当前 crate 的快速检查。以下命令在三个平台的写法相同：

```text
cargo fmt --all
cargo check -p operlith-ui --all-targets
cargo test -p operlith-ui
cargo clippy -p operlith-ui --all-targets -- -D warnings
```

上例以 `operlith-ui` 为例，开发其他模块时替换为实际 crate 名称。

修改跨 crate 接口约定时，应同时测试直接生产者和消费者。

### 9.3 提交前

完整提交前检查为：

```text
cargo fmt-check
cargo check-all
cargo clippy-all
cargo test-all
```

`Makefile` 只负责平台打包、源码检查和 Docker 数据库测试；日常编译、运行、格式、Clippy 与 Rust 测试统一直接使用 Cargo。

数据库基础设施改动还应运行真实数据库集成测试：

```bash
make db-test
```

该命令会通过 Docker 启动并填充 MySQL、PostgreSQL、Redis 和 MongoDB 测试环境。普通 UI 或纯 Domain 改动不需要每次重建数据库测试数据。

#### 隔离的 DBClient 原生验收

`ui-preview` 复用生产 Shell 和 DBClient 视图，使用进程专属临时 redb、固定测试密钥和三条无密码 MySQL 记录。SQL 连接不注册驱动；Redis/MongoDB 使用拒绝网络请求的验收驱动。数据库表单测试、打开连接、版本读取和同步读取均返回不可用错误，不创建数据库网络连接。正常退出后清理本次临时文件，不读取用户连接或系统凭据。

```powershell
& .\scripts\windows\invoke-cargo-msvc.ps1 -CargoCommand run -CargoOptions @('--locked','-p','operlith-bin','--example','ui-preview','--','dbclient','dark','1024','768')
```

参数依次为页面、主题、宽度和高度。主题使用 `dark` 或 `light`；最后追加 `large` 使用 18px 字号，省略时使用 16px。原生窗口最小尺寸为 1008x672。

列表首次加载后，F6 模拟列表读取失败，F8 模拟长错误，F7 恢复正常读取。每次控制都通过保存临时样例增加连接修订号，再由生产列表刷新。失败状态下可以点击“重试”验证连续失败；搜索框和旧连接应保留。行操作验收只打开编辑、同步或删除对话框，然后取消返回。

此入口验证生产组件的真实窗口行为。完整 `operlith.exe` 的启动、用户配置、驱动连接和跨工具流程需要单独记录；360x640 属于 headless 防御检查。

### 9.4 提交

每个可独立评审的修复或功能使用单独提交。提交前查看近期历史并保持仓库现有风格，例如：

```text
docs: clarify development workflow
fix: preserve database query cancellation state
perf: reduce duplicate git workspace refreshes
refactor: isolate ssh transport state
```

提交前检查暂存内容：

```powershell
git diff --cached --stat
git diff --cached --check
```

完成并验证一个独立改动后先提交。只有用户授权或仓库流程要求时才推送；提交和推送分开执行。

### 9.5 WSL Docker 环境

Windows 开发机使用 WSL 2 中的 Docker Engine 时，在仓库根目录的 PowerShell 7.2 及以上版本执行：

```powershell
.\scripts\windows\invoke-wsl-docker.ps1 info
.\scripts\windows\invoke-wsl-docker.ps1 ps
.\scripts\windows\invoke-wsl-docker.ps1 compose version
```

脚本默认使用 `Ubuntu-24.04` 和 `unix:///var/run/docker.sock`，不依赖 Docker Desktop context。
其他发行版通过 `-Distribution` 指定，并须已配置 systemd 与 Docker Engine。
Docker 的单短横线选项应放入参数数组，通过 `-DockerArguments` 传入。
容器挂载路径使用 `/mnt/f/...` 等 WSL 路径。

```powershell
$dockerArguments = @('ps', '-a')
.\scripts\windows\invoke-wsl-docker.ps1 -DockerArguments $dockerArguments
```

首次配置或修复登录启动任务时执行 `-ConfigureStartup`；`-StopKeepAlive` 停止当前保持任务，
保留下次登录触发器，不执行 `wsl --shutdown`。测试完成后按各测试脚本的 `down` 或 `clean` 处理专用资源。
卸载 Docker Desktop 可能移除其管理的数据；WSL Docker 的 `/var/lib/docker` 是独立目录。

2026-10-26 已手动验证登录任务、Docker Engine 和本机 PostgreSQL 连接；
Windows 重启或重新登录后的自动启动没有在当次验证。复用既有服务前仍需核对当前状态和实际连接。

### 9.6 本地 Kafka 服务与指标验收

本地端到端测试使用 `scripts/kafka-test/` 的专用 Docker Compose 环境。
Windows Docker 调用按[本节的 WSL Docker 环境](#95-wsl-docker-环境)配置，
不连接远程集群或业务账号。命令从仓库根目录执行：

```powershell
pwsh -File scripts/kafka-test/kafka-test.ps1 -Command up
pwsh -File scripts/kafka-test/kafka-test.ps1 -Command test -MessageCount 5000
pwsh -File scripts/kafka-test/kafka-test.ps1 -Command status
```

| 测试服务 | 镜像或版本 | 本机端口 |
|---|---|---|
| KRaft Broker | `apache/kafka:4.0.0` | `127.0.0.1:19092` |
| JMX Exporter | 本地构建 `operlith-kafka-jmx-exporter:1.6.0` | `127.0.0.1:19101/metrics` |
| 静态 OpenMetrics 响应 | `nginx:1.31.9-alpine` | `127.0.0.1:19100/metrics` |
| Kafka Connect | `apache/kafka:4.0.0` | `127.0.0.1:18083` |

脚本还管理 Schema Registry 和 ksqlDB 测试服务，具体镜像、端口和健康条件以
`scripts/kafka-test/compose.yaml` 为准。测试应记录实际启动、健康、连接和清理结果。
`docker_kafka_reads_real_broker_jmx_exporter` 分别验证未认证请求返回 `401`、认证后返回
`200`，再解析 CPU、内存、磁盘和延迟指标。测试认证只用于本机，不能作为生产凭据。
指标字段和来源边界见 [Kafka 工作台说明](07-kafka-workbench.md#broker-运行指标)。

只有需要继续检查时才保留专用服务。停止服务或删除其专用数据卷分别执行：

停止并保留数据卷：

```powershell
pwsh -File scripts/kafka-test/kafka-test.ps1 -Command down
```

确认测试数据不再需要后，删除该测试项目的容器、网络和数据卷：

```powershell
pwsh -File scripts/kafka-test/kafka-test.ps1 -Command clean
```

`clean` 不用于其他 Compose 项目。

### 9.7 Docker 测试服务恢复

数据库、HTTP、gRPC、MQTT、SSH 和 Kafka 测试入口在启动前检查其专用容器。
`scripts/windows/docker-test-lifecycle.ps1` 发现测试容器退出、暂停、重启或不健康时，
按脚本边界移除并重建该实例；启动或健康检查失败时执行一次清理重试。
这只处理脚本声明的专用容器，不删除数据卷。数据库凭据和 Kafka 数据仍按各脚本的
`down`/`clean` 策略处理。持久开发服务不能套用一次性测试环境的清理流程。

## 10. 常见问题

### 首次编译很慢

GPUI Kit 及其底层依赖编译量较大。首次构建耗时长属于预期现象，后续修改应尽量使用单 crate 的 `cargo check` 和 `cargo test` 保持反馈速度。

### 修改 UI 后没有自动进入目标页面

确认 Tool 已在 `build_plugin_host_with_storage` 注册，并在 `open_main_window` 中通过 `Shell::register_tool_view` 注册对应视图。仅实现 `Tool` 不会自动创建页面。

### 异步代码提示没有 Tokio reactor

GPUI 的异步执行环境不是 Tokio。数据库、Redis、MongoDB 和 SSH 已有各自的 runtime 与桥接层，应通过对应 Service 或 Infra 封装执行，不要从 UI 直接调用底层异步驱动。

### 集成测试被跳过

部分 Infra 测试需要真实数据库或 OpenSSH 环境。测试进程成功但用例被跳过，不代表完成真实环境验收，应根据改动范围补充相应环境后重新执行。

### 是否可以直接更新依赖

项目 UI 依赖入口是根 workspace 的 `gpui-kit`。 1.0.0 迁移后，版本约束限定为 1.0.x（`~1.0.0`），Cargo.lock 固定本次验收的确切版本。保留默认官方 GPUI 0.3.0 后端、默认 Assets、X11 和原有语法高亮特性。窗口创建返回异步 Task，必须等待结果或显式托管任务，不能在完成前记录句柄或报告烟测成功。普通功能开发不要刷新整个 `Cargo.lock`，也不要直接添加 `gpui`、`gpui_platform`、`gpui_macros` 或 `gpui-component` 依赖。只有明确进行 GPUI Kit 版本升级时，才作为独立任务修改 `gpui-kit` 版本和 feature，并执行全目标检查、workspace 测试和真实平台验收。

## 11. 开发检查清单

开始开发前：

- [ ] 未修改版本可以正常启动
- [ ] 已阅读架构说明和相关功能入口
- [ ] 已确认改动所属层和涉及的 crate
- [ ] 工作树中没有被误认为本次任务的无关改动

完成开发后：

- [ ] 没有破坏 Domain、App、Infra、Tool 的依赖方向
- [ ] 已运行相关 crate 的格式、检查、测试和 Clippy
- [ ] 跨层接口约定改动已覆盖生产者和消费者
- [ ] 外部数据库、SSH 或平台功能已说明真实环境验证情况
- [ ] 提交只包含一个可独立评审的功能或修复

## 12. 文档与图表维护

`docs/README.md` 按连续两位编号列出现行文档。编号表示阅读顺序，不表示新增开发阶段。
任务范围、进度和后续安排只维护在 `01-development-plan.md`；历史测试报告按日期保留，不重新编号。
接口、架构、环境和验收方法分别放入所属文档，避免同一规则保留多个副本。

Markdown 中所有设计图、流程图、架构图、时序图、部署图、状态图和文本图均须兼顾
屏幕阅读与 A4 打印，包括 Mermaid、ASCII 图和嵌入图片：

- 默认 A4 竖版 `210 × 297 mm`，四边至少 `10 mm` 留白；必要时使用 A4 横版，并在输出中明确方向。
- 图形、标题、箭头和标注均位于可打印区域内。打印不裁切、不跨页断开单图，屏幕上不依赖横向滚动。
- 先分层或拆图，再精简节点文字。字段和长职责放到正文或表格中，不能靠缩小到难以阅读的字号塞入整图。
- 同层节点并列，箭头只表示实际依赖、控制或数据流；双向关系分别标注请求和返回。
- 修改后同时检查屏幕渲染和 A4 PDF 预览，核对字号、换行、分组、箭头、页面边界和中文字体。
- 无法渲染或生成预览时，只报告静态检查通过，明确缺少的视觉验收；源文件语法通过不等于 A4 布局通过。

全局规则由用户的 Codex 配置维护，不复制进仓库。本节只说明本仓库文档的验收方法。
