# Operlith VNext 唯一开发计划

更新：2026-12-26（UTC+8）。状态：V0 进行中。产品设计唯一目标为 [Operlith VNext](10-vnext-product-design.md)。现有 v0.11.0 客户端是可运行的兼容和回归基线，不再以旧 UI 修饰、旧截图或 PAP 联合排期为长期研发主线。

## 1. 实际进度与证据基线

- 产品名称 Operlith 和 Facet 图标已由用户确认。仓库为 `bruceblink/operlith`，ID 为 `1358779651`。当前源码使用独立的安装标识、数据目录和凭据名称。程序不迁移旧版本数据，历史 Release 保持原状。
- #119 独立产品定位、#120 VNext 设计和 [PR #127](https://github.com/bruceblink/operlith/pull/127) 原型已合并。视觉参考为[单文件交互原型](prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)，其合并提交为 `a4926430eedf30275c794cbb647743a28cdf158a`。原型仅使用合成数据。
- 用户选择沿用 GPUI Kit 和 GPUI。原生工作台首页已实现独立预览，视觉和交互以 PR #127 的单文件原型为准。预览使用合成资源，支持搜索、选择、打开与返回、详情和外观设置。预览不连接数据库、远程主机或凭据库。
- 使用 `cargo run --locked -p operlith-ui --example operlith-home` 启动预览。追加 `-- --size 360x640` 可检查窄窗口，桌面尺寸为 `1024x768` 和 `1440x900`。应用标识为 `app.likanug.operlith`，程序不迁移旧版本数据。
- 2026-12-26 在 macOS ARM64 验收首页预览。真实窗口覆盖上述三种尺寸，检查导航、搜索与清空、资源选择、打开与返回、详情、最近活动、外观设置和键盘操作。`cargo test --locked -p operlith-ui --example operlith-home -- --test-threads=1` 通过 13 项检查。预览使用合成资源。真实连接、辅助技术和显示延迟尚未验收，V0 继续进行。
- [现有工具用例盘点](11-v0-tool-inventory.md)已覆盖桌面注册入口、公共入口、资源身份及读写影响。取舍建议待用户检视。基线 `abce9bdb3995d48eb7361a9f94480365709810a6` 在 macOS ARM64、Rust 1.100.1 上分别通过 `built_in_plugins_are_ready_before_the_main_window_uses_the_registry` 和 `clipboard_tool_is_registered_last` 的 `operlith-bin` 测试。
- [PR #128](https://github.com/bruceblink/operlith/pull/128) 以 `841a6dec` 合入产品名称与安装标识。[PR #129](https://github.com/bruceblink/operlith/pull/129) 在评审分支合并为 `5e182c6d`，其图标和原生首页源码通过 [PR #130](https://github.com/bruceblink/operlith/pull/130) 进入 `main`，合并提交为 `abce9bdb`。
- Cargo workspace 为 0.11.0、Rust 1.100.1、GPL-3.0-only。正式 [v0.11.0](https://github.com/bruceblink/operlith/releases/tag/v0.11.0) 发布于 2026-12-13，附注标签解析为 `9894d57924a95b735b07feb703089df00e9d3c74`，GitHub 发布页记录九项资产。此次未重新下载、运行或验签旧包。
- 历史代码基线 [Desktop CI 51563172631](https://github.com/bruceblink/operlith/actions/runs/51563172631) 对提交 `3a61502a0062e8b10b8488ecba952992d5202db0` 的四项作业成功。该记录不覆盖后续产品改动。
- 静态第一方工具、SQL/Redis/MongoDB 数据驱动、Git、SSH/SFTP/PTY、API、消息、对象存储、容器、剪贴板、系统监控、本地加密存储、更新和现有 GPUI Shell 已存在。已发布功能与真实旧版测试证据见 [旧计划固定提交](https://github.com/bruceblink/operlith/blob/6468e6fc1b34e0cf7d1462fb40c7da7b7cff992c/docs/01-development-plan.md#3-已有基线)、[性能历史报告](08-performance.md) 和 [CHANGELOG](../CHANGELOG.md)。已有代码/历史局部验收不表示每个工具和平台均已通过端到端验收。
- OPERLITH-J1-A 已有 Linux、Windows、macOS 的只读 CPU/内存摘要源与固定 Linux 密封执行测试程序、预算和回收负例。[macOS 采样 CI 51508238443](https://github.com/bruceblink/operlith/actions/runs/51508238443)、[作用域 CI 50607414490](https://github.com/bruceblink/operlith/actions/runs/50607414490) 及最新 CI 可核验。固定 Worker 的字节身份、原句柄和部分实际子进程回收不是生产启动/持续保管/完整进程树验收。J1-A 未关闭，J1-B、CLI/API/MCP 生产门面和 AI 真实调用均不宣称交付。[本地能力安全规范及原始证据](09-local-capability-security.md)。
- 插件签名目录核心与设置页门控已进入代码（`crates/operlith-app/src/plugin_package_catalog_signature.rs`、`crates/operlith-ui/src/plugin_diagnostics_tests_catalog.rs`），不代表正式第三方插件执行安全、隔离 HTTPS 全流程或原生 Windows 设置页已验收。
- 旧版仍有明确业务/环境缺口：Kafka 消费者组真实分页回读、Registry/Connect 端点移除后的真实窗口回归、跨平台原生/辅助技术、独立账户与密钥缺失/退出重启回读、真实渲染呈现性能、第三方插件签名与完整进程树收口。详细未验收项映射见第 4 节。既有 v0.11.0 的 CI 或历史截图不能关闭 VNext 工作。

## 2. 产品范围与固定边界

Operlith 为独立、本地优先、人类与 AI 共用的开发者工作站。不是个人 Agent 编排平台、通用 IDE 或远程控制器。PAP 只是可选外部消费者，没有必需的产品、代码、运行时、数据、凭据、发布、安装或验收依赖。

- 新产品的功能分区、交互和 UI 均允许重新设计、合并、替换及裁剪。先做用例和可靠性评估，再决定现有能力去留；保持可用旧版与可回退的数据路径。
- 可靠领域驱动、安全合同、连接及资源身份、最小授权、真实取消与回收、用户数据与凭据隔离不得因 UI 重写而弱化。不会擅自删除用户历史或迁移真实数据。不恢复已移除的本机协作和独立 JSON Path 提取器；API 内部 JSON Path 仍是领域能力。
- 外部调用和数据出站默认关闭；人类 GUI 不等待 AI 能力。共用同一能力语义和授权边界，但会话、配额、凭据和审计必须按实际资源隔离；无任意 SQL/Shell 默许。
- GPL-3.0-only 保持；上游 MIT/AGPL 等参考项目以机制和独立实现为原则，保留实际第三方 notice，不拷贝不兼容代码及资产。
- 不预设 GPUI Kit 或 Rune 为未来胜者。既有 GPUI 是当前发布基线，候选框架按 V1 同工作负载与真实平台证据决定。

## 3. 唯一现行开发顺序

默认在最新 `main` 开发。每项独立验收、提交并正常推送，明确验收边界和回滚范围。用户明确要求或分支保护要求 PR 时，使用聚焦分支并按标准流程合并。各阶段依据实际验收证据完成。V0/V1 设计候选未确认前不替换默认入口。既有版本安全和严重缺陷修复、V4 本地安全前置可以独立进行。

### V0 产品与设计冻结（当前）

已完成：固定 Arke、Argus、Tabletist 的完整 SHA 与许可、独立定位、六个核心工作区、候选性能原则及现有工具用例盘点。盘点取舍建议待用户检视。待完成：

1. 现有工具用例和功能盘点见[盘点文档](11-v0-tool-inventory.md)。用户检视取舍后，按保留用例进入后续流程。
2. 以 [PR #127 原型](prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html) 为视觉参考，继续核对工作空间与文件/Git、数据与数据库、系统诊断的流程。原型只使用合成数据。基线 `abce9bdb` 在 macOS ARM64 使用 Chrome 159.0.8154.113、Playwright 1.66.1 运行原型脚本，`verify.cjs` 通过 109 项，`mobile-test.cjs` 通过 614 项并覆盖 140 个页面状态，`reach.cjs` 通过 16 项，`contrast.cjs` 检查 14 组颜色，最低对比度 4.86:1。两批流程未记录 JavaScript 错误或 HTTP(S) 请求。过期、服务中断、真实权限和输入法组合仍需验收。
3. 用户检视视觉及功能取舍，确认设计要求与 V1 验收任务。完成条件：真实可查看的原型、用例清单、设计选择和可检验条件。V0 正在验收。

供用户检视的取舍和 V1 验收清单见[设计取舍与验收清单](11-v0-tool-inventory.md#v0-设计取舍与-v1-验收清单)。以 PR #127 的单文件原型为视觉参考，沿用 GPUI Kit 和 GPUI。当前优先使用 Mac 本机证据，正式发布平台仍按[发布规范](06-desktop-release.md)执行。用户确认前，V0 保持进行中。

- [PR #132](https://github.com/bruceblink/operlith/pull/132) 已通过本机 Git 候选验收并合入 `main`，合并后的提交为 `6385582f`。在 macOS ARM64 的 1280 × 800 原生窗口验证了临时仓库搜索、片段暂存与撤回、文件历史和索引字节回读。末尾没有换行的文件也通过暂存与撤回检查。该提交的 workspace 测试通过 3,006 项，首页预览测试通过 13 项。复验命令和范围见[盘点文档](11-v0-tool-inventory.md#git-原生候选验收)。
- 本轮检查 SQLite 查询与事务、系统诊断采样与状态，并完成 Git 外部工作树变更的原生验收。辅助技术、输入到屏幕可见反馈的延迟及用户设计取舍仍待确认。详见[盘点文档](11-v0-tool-inventory.md)。
- 基于 `6385582f` 的本地候选在 macOS ARM64、1280 × 800 原生窗口验证了 SQLite 查询、零行结果列、写入与事务回滚。系统窗口验证了概览与内存页往返、真实本机汇总采样和历史曲线。具体步骤和范围见[本机原生检查](11-v0-tool-inventory.md#后续本机原生检查)。
- SFTP 已在本机隔离 OpenSSH 服务验证上传、下载、覆盖确认与取消，真实集成测试通过 5 项。基于 `43a2b58b` 的 Mac 原生窗口验证了短暂断连和持续离线时的文件状态。持续离线后，任务行错误文字被截断，残留提示无法完整读取。`23c28a69` 修复详情显示，GPUI 定向回归通过。详情查看与网络恢复重试仍待实窗复验，跨平台也待验证。见[SFTP 断连检查](11-v0-tool-inventory.md#sftp-断连原生检查)。
- 系统诊断的采样间隔可调整。`e34073bf` 的实际进程采样测试覆盖筛选和退出后的详情清理。Mac 实窗交互仍待复验。见[系统诊断检查](11-v0-tool-inventory.md#系统诊断检查)。
- 基于 `825e3266` 的 SQLite 权限恢复检查发现，文件恢复权限后，旧连接仍可能报只读错误。`16188ca6` 在非手动事务的独立查询收到只读错误时关闭该连接并保留错误。显式重试使用新连接。隔离文件回读验证了写入、事务回滚和未自动重放。原生权限显示仍待复验。见[SQLite 权限恢复检查](11-v0-tool-inventory.md#sqlite-权限恢复检查)。
- 本轮 GPUI 离屏检查发现，SFTP 多行错误会撑开任务行。任务摘要现显示首行并省略超出部分，详情保留完整错误。四种窗口尺寸的详情滚动、复制和关闭检查通过。SQLite 查询页通过真实临时文件拒写和点击重试检查。编辑器保留 SQL，独立回读确认写入仅执行一次。系统进程操作通过取消、确认和对照进程检查。主页预览 13 项通过。原生窗口操作仍待 Mac 解锁后复验。见[本轮验收记录](11-v0-tool-inventory.md#查询与传输反馈离屏检查)。
- `ef8e5d2f` 的系统 GPUI 离屏检查覆盖采样从正常到过期、不可用再恢复。过期期间保留原采样时刻，恢复后记录新采样，进程选择和详情保持正确。隔离 OpenSSH 的 SFTP 驱动回归通过 5 项。`5810221f` 的离屏任务行检查覆盖断线详情、恢复后主动覆盖和文件回读。Mac 仍锁屏，原生交互复验和用户设计确认仍待完成。见[系统诊断检查](11-v0-tool-inventory.md#系统诊断检查)和[真实 SFTP 恢复复验](11-v0-tool-inventory.md#真实-sftp-恢复复验)。
- 基于 `dcc2646f` 的 GPUI 离屏检查发现，SFTP 目录已显示但平台仍在探测时，上传入口仍可获得键盘焦点。`eb13f845` 在平台与 SFTP 能力确认前禁用写入入口，测试中的目录刷新仍可用。离屏回归和真实 OpenSSH 恢复测试通过。见[SFTP 写入能力检查](11-v0-tool-inventory.md#sftp-写入能力检查)。

### V1 原生技术与公共外壳（待 V0）

继续以 GPUI Kit 和 GPUI 实现当前工作。若后续需要评估 Rune，先固定候选依赖，以同样模型、数据量、界面行为和操作脚本运行比较。记录构建与包体、冷/热启动、点击可见反馈 P50/P95/P99、CPU/RSS/GPU、持续帧表现、可见行数、IME、键盘、无障碍、生命周期及跨平台维护。按 [候选性能设计](10-vnext-product-design.md#性能设计原则及比较办法) 复现三类数据负载。当前没有切换框架的决定。

完成条件：固定依赖版本，取得真实原生窗口和量化性能证据，并记录技术决策。若开展框架比较，记录同条件测量结果。候选外壳包含统一资源导航、标签、命令面板、主题、任务反馈及状态约定；不接生产数据，不把 headless 模型等同原生显示。现有默认入口保持可用，直至 V5 满足替换条件。

### V2 三个端到端垂直切片（待 V1）

- 开发与资源：Git/SFTP 对象导航、稳定选择、筛选/刷新、代次和取消；避免每个文件变化全量重建。隔离合成仓库与真实隔离 SFTP 分开验收。
- 系统诊断：采样与展示独立，稳定索引、虚拟列表、来源时刻、缺失/过期与历史；真实跨平台采样和可见反馈测量。不得从试验采样夸大完整安全执行。
- 数据工作区：SQL 连接、对象浏览、编辑与有界结果、取消、失败恢复、事务/DDL/预览/回读与导出。非 SQL 领域差异保留。真实隔离 SQLite/PostgreSQL 等按适用驱动完整验收。

完成条件：每条流程合成/真实隔离资源/原生 UI 证据、性能与安全回归均可核验。具体指标见 [UI 验收](04-ui-acceptance-standard.md)。

### V3 其余工具产品化（待 V2）

按 V0 用例优先级逐个迁移 API、Kafka/MQTT、容器、对象存储、Redis、MongoDB 及其余获保留用例，统一工作空间、导航、命令、任务和反馈，而非强制所有工具使用相同领域语义。现有插件框架以真实隔离安全为门槛，不自动扩张至公共插件市场。每次一个可独立回退的业务切片；用户数据结构、连接、历史可回读；旧工具保留直到新流程通过。

### V4 人与 AI 共用能力（本地安全前置可先并行，外部开放待对应功能与门禁）

依据 [本地能力安全合同](09-local-capability-security.md)。顺序为：

- J1-A：先冻结本地生产身份/签名清单、版本和回滚、Linux 首发与唯一 custodian/guardian 策略；验证真实安装文件、闭集 FD、原句柄移交、连续作用域、异常/取消竞争与真实完整后代及双流回收。未证明安全停止不得开放。
- J1-B：J1-A 对应门禁通过后，以隔离 Git 数据验证本地只读能力、配置/路径/代次/环境、no network、helper、预算和回收；禁止任意命令。
- J2：独立无 GUI 组合根与版本化能力目录；只读 CLI JSON、本机 IPC，再 MCP stdio。先验证单一存储所有者、连接身份、权限/ACL、崩溃恢复与数据回读；GUI 与 AI 共享授权语义、不共享不受控会话。
- J3：审批、资源作用域、撤销、审计、规范化请求摘要、幂等、版本、租约、未知/未回收状态及受限结果；显式高风险写操作审批与实际回读。
- J4：在本地接口验收后选一实际外部客户端做可选互操作，PAP 无主线前置地位。设备配对/远程会话、数据出站均另行授权。
- J5（条件研究）：若结构化接口不能满足真实必要用例，再研究受控桌面操作；未经独立平台安全合同、接管/锁屏/撤销后停止和回收验证，不开放。
- J6：将经过验证的授权、结果、取消及审批反馈逐项纳入 V2/V3 的工作台。只有实际完成的结构化能力可以发布，未验收能力默认关闭。

### V5 独立产品迁移与发布（待前述适用门禁）

验证独立安装、当前产品的升级、回退与用户数据回读。旧产品数据留在原处，当前版本不执行迁移。分别记录三平台原生、包体、签名与发布证据。依 [发布规范](06-desktop-release.md) 检查包、SHA-256 和更新清单。VNext 设计、功能、数据和性能符合验收后才切换默认入口。公共历史标签保持原状。

## 4. 已有任务对齐与回归缺口

以下为现行阶段的明确验收输入，而非旧 UI 排期。已完成切片的完整记录可在历史固定提交查阅；只保留尚未验证及仍影响新产品安全的事项。

下列历史任务编号已按当前产品名称统一书写。原始编号和当时的证据见[固定计划](https://github.com/bruceblink/operlith/blob/a4926430eedf30275c794cbb647743a28cdf158a/docs/01-development-plan.md)。

- OPERLITH-UI-CONSISTENCY-001、旧 Pulse/深蓝视觉原型、旧布局批次及动画数值排期：已由 V0–V3 替代；旧截图只作已发布版本的回归记录，不用旧基线冻结新 UI。
- OPERLITH-UI-RUNE-001：并入 V1，同等候选比较；不单独再开迁移路线。
- OPERLITH-UI-001AC-2：并入 V1/V2 原生与性能验收。原 Windows input/draw/present 证据保留，点击到实际可见反馈仍缺合成器或同步高帧率证据。
- OPERLITH-UI-PLUGIN-CATALOG-TRUST-001：代码已入主线；隔离 HTTPS 与真实 Windows 窗口仍缺。V3 如保留插件界面则复核；第三方插件正式执行之前仍需签名门控、完整进程树、沙箱、配额与回滚。旧 Windows/Unix 本机相对路径摘要必须先定义版本化跨平台兼容，不静默变更。
- OPERLITH-STORE-001、OPERLITH-PLATFORM-001：保留为 V4/J2 与 V5 前置；Linux/macOS 实际独立账户、凭据缺失、退出重启回读、原生窗口证据尚缺。不能用编译或 Windows 成功代替。
- Kafka KRC-3/KRC-4/KRC-5：V3 的真实消费者组分页回读、移除可选端点后窗口/状态回归及全工具适用原生/辅助技术。已入代码的 ACL、ksqlDB、Registry 和 Connect 行为保留至产品取舍与回归验收。真实 TLS/SASL/ACL 及多 Broker 生产 exporter 未验证。
- J1–J6 旧联合编号：只保留为本地能力和验收证据索引，并入 V4；外部 PAP 阶段不再影响本地排期。J7 与 OPERLITH-RELEASE-001 并入 V5 及现有发布维护。
- 硬件和外部环境：GPU/PawnIO、macOS 网络、托盘、跨 DPI/多显示器、真实 Kubernetes、COS/OSS 和生产服务兼容需各自实际环境；不重启旧功能扩张设想。历史 WSL 登录/重启 Docker 启动未验证。
- 历史 2026-10-06 `known_hosts` 恢复缺口仍开放，见[原始测试报告](testing/2026-10-06-ui-integration-test-report.md#ssh-清理事故与恢复状态)。不得因新测试通过关闭其数据恢复状态。未经授权不恢复、迁移或删除用户文件；不将测试目录视为用户资源。

## 5. 验证与回滚

- 文档：UTF-8、相对链接、固定来源、标题、代码事实、无断链接及 `git diff --check`；仅文档不触发产品编译。不声称未运行测试通过。
- Rust：仓库锁定工具链；`cargo fmt --all -- --check`、`cargo check --locked --workspace --all-targets`、严格 Clippy、目标与适用工作区测试、`cargo build --locked -p operlith-bin`、源文件和安全规则；依 [开发指南](03-development-guide.md) 初始化 Windows MSVC、真实目标平台。本轮以 Mac 本机证据为准。需要 PR 时遵守审查和分支保护要求，合并后核验 `main`。
- UI：合成 headless、真实原生窗口、真实输入/IME/辅助技术、实际服务与硬件、实际显示呈现和发布包分别记证。小窗口、缩放、明暗主题、长数据、取消、错误和恢复不能略过。DB 实验仅隔离合成数据与授权测试服务，不连接生产。
- 每个状态附 commit SHA、环境、命令、样本、失败及未经验证范围；保存原始证据，不能以历史 CI 当候选结果。
- 单一开发计划，不新建平行路线图。历史设计及执行日志可通过 [清理前固定主线](https://github.com/bruceblink/operlith/tree/6468e6fc1b34e0cf7d1462fb40c7da7b7cff992c) 或 Git 历史读取。回滚仅涉及对应切片，不删除用户数据、不覆盖历史标签、不擅自改变其他项目。
