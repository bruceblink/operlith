# Ramag Platform 主线开发计划

> 状态：唯一现行开发计划
> 更新日期：2026-12-24
> 历史完整代码审查基线：2026-11-07 提交 `b41cf9eb`；本次为计划和进度核对，不替代新的全仓代码审查。
> 本次计划同步基线：Ramag `main` 与 `origin/main` 已包含代码提交 `3a61502a0062e8b10b8488ecba952992d5202db0`；本轮只同步文档，不改代码。
> 当前主线代码基线：提交 `3a61502a0062e8b10b8488ecba952992d5202db0`，workspace 版本为 `0.11.0`。
> 最近正式版本：`v0.11.0`，标签提交为 `9894d57924a95b735b07feb703089df00e9d3c74`。
> 计划状态：保留原生开发与运维工作台，并向面向人类与 AI Agent 的本地能力和执行平台演进，作为 PAP 的可选 Desktop Worker。现有维护、静态插件、可安装插件基础和发布要求保留；新增联合执行路线见第 4 节 J0–J7。浏览器工具产品和宿主渲染插件平台仍属外部独立范围。

本文件统一维护范围、执行顺序、验收条件和未关闭事项。架构、接口设计、开发指南和
测试报告只提供技术依据，不单独安排开发任务。

## 1. 术语与维护方式

| 术语 | 含义与边界 |
|---|---|
| 主线任务 | 本文件执行队列中的具体工作；持续维护类别本身不作为可一次完成的任务 |
| 代码基线 | 已进入仓库的实现；不表示全部平台、硬件和真实窗口均已验收 |
| 原生窗口验收 | 使用 Computer Use 在真实应用窗口中操作并核对结果；启动检查和 Headless GPUI 结果分别记录 |
| 平台提交（Platform Submit） | GPUI 向窗口系统提交绘制结果；不能据此认定画面已显示 |
| 可见反馈（Visible Feedback） | 预期结果首次出现在显示画面；需要平台呈现追踪或同步录像确认 |

新增工作先写入本文件。每项说明问题、范围、通过条件、验证命令和回滚范围。
完成后删除执行队列中的条目，只在基线说明或版本变更记录中保留必要结论。
不再新增专项计划、发布计划、计划历史副本或归档计划。
旧计划的详细设计和逐次记录通过 Git 历史查阅，不恢复为当前待办。

## 2. 产品范围与固定边界

Ramag 保留数据库、Redis、MongoDB、API、Kafka、MQTT、Git、SSH/SFTP/PTY、端口转发、
对象存储、容器、剪贴板、系统监控、更新、设置、加密本地存储和 GPUI Shell。
保留现有功能的缺陷、性能、稳定性、安全、兼容性、UI、构建和发布维护。经所有者确认，增加 Capability First 主线：通过统一能力门面复用专业业务用例，逐步提供 Headless、CLI、MCP 与 PAP Worker，安全策略、资源预算、审计及实际取消自首个切片建立。PAP 负责全局 Agent、任务、调度、记忆及 Worker 协议，Ramag 负责专业工具、本地资源授权和执行；不复制 PAP Runtime。技术依据见 [PAP Desktop Worker 集成设计](09-pap-desktop-worker-integration.md) 和 [PAP ADR 0009](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/adr/0009-ramag-desktop-worker-integration.md)。新增其他业务功能仍须由用户明确提出，并先更新本计划。

- 本机协作（`collaboration`）和独立 JSON Path 提取器（`json-path-extractor`）已移除，不恢复入口。
- API 工作台内部的 JSON Path 变量和断言继续保留。
- 本项目与外部工具产品独立实现，不共享进程、运行时、内部代码包、凭据、存储或发布物。协作例外为 PAP 与 Ramag 通过经授权的版本化公开执行合同通信；保持独立安装、运行与发布。全局授权与本地授权相交，数据出站独立授权，凭据不交给模型或 PAP。
- 本项目不安排外部工具产品的原生能力迁移或跨项目插件协议；允许现有 Ramag 能力经审查逐步开放，PAP Worker 协议不等于插件协议，第三方插件不自动暴露给 Agent。
- MQTT 工作台按本项目的现有行为和明确需求独立维护，已移除的外部设计不再作为开发基线。
- 第一阶段第一方工具采用编译期静态 Rust/GPUI 插件。插件接口设计、系统监控试点和九批工具迁移已进入代码基线。
- 新增业务能力按插件模块交付。平台核心负责通用注册、生命周期、授权、设置、任务、诊断和 UI 宿主服务。
- 当前第二阶段已开始建立可安装插件的清单和本地状态模型。清单解析、兼容性校验、安装状态持久化和设置页展示先于外部代码执行。
- 动态库加载、第三方插件包的正式执行策略、WASM 执行、插件签名、沙箱、更新回滚、插件市场和远程分发仍未实现；当前仅有进程外协议和本地归档安装的最小基础。
- 维护或移除工具时保留其他工具的用户配置、凭据、历史和数据库文件。

插件接口、可安装清单和维护方法统一见[插件接口与开发手册](05-plugin-development-guide.md)。

## 3. 已有基线

2026-12-13 双方已回读主线关闭记录，RAMAG-J0 设计与计划验收已关闭。证据见[集成设计第 7 节](09-pap-desktop-worker-integration.md#7-计划变更与冲突控制)。

以下内容用于防止重复安排已完成工作，不是待执行队列。

| 领域 | 已有结果 | 证据边界 |
|---|---|---|
| 工具入口与列表 | 工具显示位置管理、数据库数据源列表、对象存储账号列表、Container/VCS/插件列表已完成对应切片 | 完整流程按工具分别验收；不扩展为所有错误与平台均已通过 |
| 连接工作区 | API 首次读取状态修复、双栏布局、两条分隔栏真实拖动，以及 API/Kafka/MQTT/SSH 全局回归已完成 | 专项数据库操作和其他未列出的原生流程仍按下节补验 |
| 数据库 | MySQL/PostgreSQL/SQLite 连接、查询与部分元数据树，触发器子树、连接恢复、事务提交/回滚读回、单元格 UPDATE 以及行内 DELETE、批量 DELETE、INSERT 的失效连接反馈已有真实窗口证据；SQLite 活动事务期间的连接池重试保护已修复并复核；SQLite 结构比较、迁移预览、执行和目标元数据回读已补齐 | `DB-RED-01..07` 的适用组合已完成；MongoDB/Redis 的 SQL 事务、DDL 和结构迁移按驱动能力标记为不适用 |
| 数据库规模与取消 | PostgreSQL 100,000 行分页、10,000 行只读查询、1,000 张表、长表头、双轴滚动、多标签隔离与页面/统计查询取消已验收 | 取消到服务端活动查询归零曾测得约 `629 ms`；这是单次环境记录，不能作为普遍时限 |
| 共享 UI 与监控 | System Pulse 迁入、公共样式、状态反馈、首页响应式网格及卡片视觉维护已进入基线；过渡时长统一为重排 `180ms`、加载 `160ms` | 页面功能、硬件准确性、发布性能和跨平台结果分别判断 |
| 静态插件 | 系统监控试点及 API、剪贴板、VCS、SSH、对象存储、容器、数据库、Kafka、MQTT 九批迁移完成 | 静态装配和代码验证不表示支持外部插件加载 |
| J1-A 系统摘要与受控执行验证 | Linux、Windows 与 macOS CPU/内存摘要源已进入主线；Linux 固定 probe、授权/预算/回收原型及密封 Worker 测试夹具持续补齐 | macOS 摘要采样切片已由 Ramag main `b2aa13e8` 的 [Desktop CI #51508238443](https://github.com/bruceblink/ramag-platform/actions/runs/51508238443) Source、macOS、Windows、Linux 四作业验收，macOS 两次原生采样 smoke test 通过。PAP PR #76 拒绝回收子切片仍由 Rust CI #49423742068 与真实特权 marker 验收。仍未验收生产 Launcher/安装信任、完整后代树与持续保管、取消回收及 PAP S4-B 整体；不据此关闭 J1-A |
| MQTT 独立文案 | 本地服务页已移除外部项目引用，保留配置生效时间和网络暴露提示 | MQTT 库测试 33 项通过；Windows 隔离预览窗口已核对文案，未启动 Broker |
| 更新检测与下载 | 自动检测开关、手动检查、进度、取消、错误反馈和已校验文件入口已实现；支持可选 BSDIFF40 差分，失败时回退完整包 | 2026-11-01 在 Windows 隔离开发构建中验证正式 `v0.9.0` 的发现、下载、取消、错误及目录打开；完整下载与差分重建文件的 SHA-256 均匹配正式安装包。该构建标记为 `0.8.0`，包含新的更新实现，不是正式 `v0.8.0` 安装包 |
| 更新页面反馈 | 已校验下载切换“安装安装包”；手动检查无更新时显示明确结果；整理版本信息与操作区，复用 Ramag 品牌标识并修正产品说明 | 2026-11-01 Windows 明暗主题真实窗口已核对标识、说明、布局和无更新提示；Headless GPUI 验证下载到安装按钮的切换及回调。未执行正式安装器，不能据此认定覆盖安装已验收；这些修复尚未包含在 `v0.9.0` 安装包中 |
| 发布（历史记录） | `v0.9.2` 已正式发布 | 2026-11-07 核对 [v0.9.2 Release](https://github.com/bruceblink/ramag-platform/releases/tag/v0.9.2) 及 [发布任务 `42289929133`](https://github.com/bruceblink/ramag-platform/actions/runs/42289929133)：Linux、macOS、Windows 打包和发布任务均成功；Release 为正式版本，包含 5 个安装包、4 个差分包、`SHA256SUMS.txt` 和 `update-manifest.json`。9 个资产的 SHA-256 均重算匹配，更新清单的 5 个安装包名称、大小和标签均与 Release 一致。标签 `v0.9.2` 是附注标签，解析到提交 `37ae32b5` |

2026-12-24 J1-A 最新切片验收记录：在 Sprite Linux 6.12.119-fly、UID 1001、Rust stable 1.100.1 上，活跃密封流与四类残留成员策略拒绝专项重复 5/5，完整 atomic 组 19/19；crate 常规测试 254 passed / 81 ignored，进程边界集成 4/4，Rustfmt、严格 Clippy、源码尺寸、日志规范和 diff 检查通过，未留测试 cgroup。主线 `baa0d203` 的 [Desktop CI #50607414490](https://github.com/bruceblink/ramag-platform/actions/runs/50607414490) Source、Windows、macOS、Linux 全部成功。范围仅为固定密封 Worker 和测试夹具，不代表生产 Launcher、连续隔离或完整树回收通过。

2026-12-24 J1-A 固定密封 Worker 字节身份夹具：Ramag main `3a61502a0062e8b10b8488ecba952992d5202db0` 新增 `sealed_probe_exec_reports_exact_self_image_digest`；以固定 Cargo example 产物字节计算 expected digest，篡改镜像和错误摘要均被拒绝，再从 sealed fd 实际启动该 example，核对子进程 `/proc/self/exe` 摘要与 sealed digest 相等。Linux 显式专项 1/1、系统库 254 passed / 82 ignored、`system_summary_process_boundary` 4/4；全目标严格 Clippy、Rustfmt、源码尺寸、日志规范与 `git diff --check` 通过。[Desktop CI #51563172631](https://github.com/bruceblink/ramag-platform/actions/runs/51563172631) Source、Linux、Windows、macOS 四项作业全部成功。该结果只证明固定本地 fixture 的实际执行字节与 sealed digest 一致；不证明生产安装身份、发布信任根、版本轮换、真实 owner/guardian 保管或后代回收。J1-A 保持开放，J1-B 不启动。

2026-12-24 联合进度：PAP PR #76 的显式拒绝回收子切片已合并并由主线 Rust CI #49423742068、Linux 特权 job 152130569211 的 PAP_SYNTHETIC_REJECTION_REAP=PASS 验收；PAP S4-B 整体仍未关闭。Ramag main `b2aa13e8b5344762b04ea97d1f604ad63ea67e74` 的 macOS 摘要采样切片已验收：
- 范围：增加 macOS `MacOsSummarySampler`，只刷新 `sysinfo` CPU 使用率和物理内存；首个 CPU 样本为 `WarmingUp`，后续值限于有限的 0–100%，内存只返回 used/total 字节。不得构造 `HostCollector`/`SamplingService`，不得注册能力、启动线程或接入 PAP Worker。
- 验收：[Desktop CI #51508238443](https://github.com/bruceblink/ramag-platform/actions/runs/51508238443) 的 Source、macOS、Windows、Linux 四作业均成功；macOS CI 实际调用 sampler 两次，验证首次预热、第二次 CPU 值有限且在 0–100%、内存 total 非零且 used 不超过 total；回归测试覆盖无效 CPU 与不可能内存值。Sprite Linux 的 macOS 目标 check/严格 Clippy、Linux crate 测试（254 passed、0 failed、81 ignored）、进程边界集成测试（4/4）、Rustfmt、源码尺寸、日志规范与 diff 检查通过；Cargo.lock 不变。并行默认测试中的两项现有锁竞争回归在串行重跑通过，验收以仓库规定的串行结果及四平台 CI 为准。
- 回滚：移除 macOS sampler、导出和新增测试及本次计划记录，保留 Linux/Windows 摘要源与既有完整采集路径。该切片不关闭 J1-A，后续仍须验收生产 Launcher/安装身份、持续资源保管与完整后代回收、取消回收及 PAP S4-B。

PAP main-only 无账户固定 App Server 启动 smoke 已由 main `61d0486` / Rust CI #51544657306 实际验收；PAP 继续按唯一计划完成剩余 S4-B 安全门禁，Ramag 继续独立推进 J1-A 中不依赖 J4/真实 Worker 的只读能力与本地授权/回收验收。双方可并行实施各自可独立验收的切片；真实 Worker、跨仓库调用及 J4 仍须等待 PAP S4-B 和双方 J1–J3/合同前置全部通过。PAP S4-B 与 Ramag J1-A 均保持开放。

2026-12-24 PAP main `61d0486ad0305d96279807e7724c56d7b8edb9bf` 的 [Rust CI #51544657306](https://github.com/bruceblink/personal-agent-platform/actions/runs/51544657306) 五项作业全部成功；特权 job [159301702533](https://github.com/bruceblink/personal-agent-platform/actions/runs/51544657306/job/159301702533) 对固定 Codex v0.167.0 实际验收无账户 `initialize/initialized`、EOF 双流排空和直接子进程退出 0，安全启动通知计数为 `config_warning_count=1 remote_control_disabled_count=1`。本项只关闭 PAP main-only 启动 smoke 子切片；不证明产品 Launcher、持续隔离或完整进程树回收，PAP S4-B 与 Ramag J1-A 继续开放。

2026-12-13 核对历史版本 [v0.10.0 Release](https://github.com/bruceblink/ramag-platform/releases/tag/v0.10.0)，发布于 2026-11-28，附注标签解析为 `d86081d2ed845eb41d4af3008127c52567fdfd7e`。GitHub API 返回 4 个完整安装包、3 个差分包、SHA256SUMS.txt 和 update-manifest.json 的资产与摘要元数据；本轮未重新下载这些历史资产或复验平台签名，不扩大为独立验收。PR #42 已 Rebase 合并至 `a297c96ed82b0243b3c5c9b42df73ff80477af1e`，PR 源码与三平台 CI 均通过。

### 3.1 2026-11-06 代码审查结论

本次审查以提交 `8820c77a` 为基线。Windows MSVC stable Rust `1.99.1` 下，以下检查均通过：

- `cargo fmt --all -- --check`
- `cargo check --locked --workspace --all-targets`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `cargo test --locked --workspace -- --test-threads=1`

本次审查未发现需要立即修复的可复现新缺陷。已核对的重点如下：

- `ramag-ui` 的 `Presented` 边界耗时已纳入 `present_p95_us`。该指标仍表示窗口系统提交，不表示屏幕合成器已显示。
- 数据库大字段查看器保留有界预览，并通过独立路径支持复制完整当前值。预览上限和复制行为已有对应测试。
- Redis 前缀扫描使用超时、缓冲树和有限重试边界。刷新失败时保留旧树，相关单元测试已通过。

本次审查还核对了 `v0.9.1` 之后的源码提交范围。`7ef88792` 只扩展 UI 采样器的 Presented 边界统计，
`89c6f053` 和 `d83a21e8` 只收紧 Redis 连接重试与扫描超时，`8f879eab` 和 `bc6b91d8` 只处理
数据库标题选择与筛选状态，均有对应测试或真实窗口记录。随后提交 `ea474c6a` 修复了 MongoDB
结果工具栏的过滤框布局和编辑器滚动条显示。动画仍保持重排 `180ms`、加载 `160ms`，后续只在取得
点击到可见反馈的显示追踪后判断是否需要优化，不以减少动画时长替代流畅度验收。

剩余问题属于验收证据范围。它们不能由本次代码检查直接关闭，也不能用 Headless 或平台提交结果替代真实可见反馈和跨平台窗口证据。

本轮源码修复在 Windows MSVC x64、stable Rust `1.99.1` 下通过格式、workspace 全目标检查、
严格 Clippy、应用构建和源文件大小检查。应用层 `284` 个单元测试、`17` 个集成测试通过；
UI 的 `166` 个单元及 Headless GPUI 测试通过；更新基础设施的 `11` 个单元测试通过。
需要 Docker 的测试在普通 `cargo test` 中保持忽略，单独执行结果如下。

本机 Docker HTTPS 更新测试使用 WSL `Ubuntu-24.04` 与 `nginx:1.27-alpine`，
覆盖清单、差分重建、损坏补丁回退、取消和摘要不匹配。首次回环连接失败，原因未能复现；
随后两次完整重跑及原端口诊断均通过，测试容器已清理。`v0.9.1` 发布后的公网测试通过：
GitHub 最新 Release 接口返回 `v0.9.1`，更新清单与标签一致，5 个安装包和 4 个差分包
的名称、大小及 SHA-256 与 GitHub 资产记录一致；`ramag-infra-update` 公网集成测试 1 项通过。
另从 `v0.8.0` 导出源码，只调整测试入口的 TLS 初始化和断言，验证旧驱动可读取正式 `v0.9.0`
清单；该结果不代表已安装旧版程序的完整升级流程。
Windows 正式安装、Linux/macOS 原生更新流程和下一次发布仍按下文的适用条件验证。

### 3.2 2026-11-07 当前代码审查

本轮以 `b41cf9eba643e68a021da48aad43285e9530339d` 为基线。开始时 `main`
工作区干净。仓库包含 37 个 workspace crate 和 1,340 个可见 Rust 源文件。
审查覆盖项目分层、启动装配、主要业务调用链、异步状态、文件和凭据操作、资源限制、
测试入口及构建配置；不将文件枚举或关键词搜索记为逐文件完整审查。

| 模块组 | 本轮核对重点 | 证据限制 |
|---|---|---|
| Domain、App、Bin、UI 与静态插件 | 启动和服务注入、插件注册与关闭、能力检查、任务数量及超时、设置与敏感设置保存 | 第一方原生代码与宿主同进程运行；插件描述不等于操作系统沙箱 |
| SQL、Redis、MongoDB 与数据库工作台 | 连接池代次、活动事务重试保护、查询取消、分页、导入导出及数据同步的目标快照 | 本轮未重跑本机 Docker 数据库集成或真实窗口；历史验收不扩展为新增场景通过 |
| API | 导入、模板展开、HTTP/gRPC/TLS/代理、已保存请求回填、迟到响应及环境变量更新 | 已确认三个独立修复切片；未运行耗尽内存输入或访问用户配置的服务 |
| 对象存储、容器、Kafka、MQTT | 对象覆盖确认、传输取消、平台与页面切换、消息流和配置切换代次 | 重点调用链静态核对；云端 COS/OSS、真实 Kubernetes、Kafka TLS/SASL/ACL 未新增运行证据 |
| Git、SSH/SFTP/PTY、隧道 | Git 参数与路径、文件预览和自动保存、SSH 子进程、SFTP 临时文件提交及清理 | 没有操作用户仓库、远端文件或 `known_hosts`；没有确认父目录链接候选的完整可利用路径 |
| 存储、剪贴板、系统监控、更新与发布脚本 | redb 与主密钥绑定、测试隔离、媒体清理、采样取消、更新来源与摘要校验、三平台检查入口 | 未读取用户系统剪贴板、修改系统凭据或运行安装器；未监测 GitHub CI |

以下结论由当前源码和调用链交叉核对确认。除检查失败外，尚未新增运行时复现测试，
也没有将修复记为已完成。P1 表示应先处理的数据完整性风险；P2 表示随后处理的
稳定性、行为一致性或验证缺口，不等于远程漏洞等级。

| 优先级 | 任务 | 确认结果与源码依据 |
|---|---|---|
| P1 | `RAMAG-STORE-001` | 审查基线中，显式运行 Linux/macOS 系统凭据测试会读取并删除生产使用的 `ramag/master-key`。本机已有加密数据库时可能失去解密所需密钥；默认忽略与临时数据库目录不隔离凭据名称。证据为提交 `b41cf9eb` 的 `crates/ramag-infra-storage/tests/keyring_round_trip.rs` 第 13–21 行和 [keyring.rs](../crates/ramag-infra-storage/src/keyring.rs) 当时的第 8–14、68–76 行。审查时未运行该测试。 |
| P1 | `RAMAG-OBJECT-001` | 上传或下载返回冲突前切换账号或 Bucket，再确认覆盖，重试会从当前选择重新读取目标。待确认状态只保留路径和 Key，可能覆盖错误远端对象，或用另一目标的内容覆盖本地文件。见 [model.rs](../crates/ramag-tool-object-storage/src/views/model.rs) 第 28–32 行、[transfer_ops.rs](../crates/ramag-tool-object-storage/src/views/transfer_ops.rs) 第 24–28、139–143、170–175、251–255 行、[destructive.rs](../crates/ramag-tool-object-storage/src/views/ops/destructive.rs) 第 12–19、62–69 行。 |
| P2 | `RAMAG-API-001` | 模板展开先追加全部替换值，最后才检查结果上限。单个输入字段合法不代表展开结果有界；用户导入不可信 API 文件后执行请求，可能因内存耗尽退出。见 [execution.rs](../crates/ramag-domain/src/entities/api/execution.rs) 第 243–273 行、[http.rs](../crates/ramag-infra-api/src/http.rs) 第 317–350 行及 [api_service.rs](../crates/ramag-app/src/usecases/api_service.rs) 第 113–129 行。没有执行耗尽内存验证，也不宣称无交互远程触发。 |
| P2 | `RAMAG-API-002` | 发送 A 后点击侧栏已保存请求 B，不取消 A，也不递增请求代次。A 的迟到结果仍可更新当前响应、提示和提取变量；提取变量还会写入当前环境。见 [render_sidebar_requests.rs](../crates/ramag-tool-api/src/render_sidebar_requests.rs) 第 52–55 行、[context.rs](../crates/ramag-tool-api/src/context.rs) 第 423–449 行、[operations.rs](../crates/ramag-tool-api/src/operations.rs) 第 225–265 行。 |
| P2 | `RAMAG-API-003` | 保存请求进入编辑器后，重新构建请求会恢复默认 `timeout_millis`，HTTP 参数的 `sensitive` 标记丢失，gRPC metadata 只保留首项且丢失敏感标记。见 [view.rs](../crates/ramag-tool-api/src/view.rs) 第 604–654、732–779 行、[context.rs](../crates/ramag-tool-api/src/context.rs) 第 472–482、514–522 行。敏感标记影响 Debug 隐藏值，不能据此声称请求值已被额外发送或历史正文必然泄露。 |
| P2 | `RAMAG-CONTAINER-001` | Docker 概览请求期间切换到 Kubernetes 不递增 `request_id`，旧回调仍可写入并显示 Docker 概览；切到 Logs 的提前返回路径也不使旧详情请求失效。见 [view.rs](../crates/ramag-tool-container/src/view.rs) 第 489–496、537–542、678–701、757–779、1845–1853 行。Registry/详情仍有可恢复入口，不报告为永久卡死。 |
| P2 | `RAMAG-QUALITY-001` | 默认严格 Clippy 通过，但启用 `ui-profiling` 后失败。14 个 `clippy::expect_used` 均来自 [profiling_tests.rs](../crates/ramag-ui/src/profiling_tests.rs) 第 21–122 行。当前 CI 对该可选特性只执行编译检查，不能由默认检查推定全部特性检查通过。 |

2026-11-07 在同一 PowerShell 进程初始化仓库 MSVC 环境后，使用 stable Rust `1.99.1`，
host 为 `x86_64-pc-windows-msvc`，得到以下本地结果。Cargo 使用离线模式，
相关外部服务测试环境变量未设置。

| 检查 | 本轮结果 |
|---|---|
| `cargo fmt --all -- --check` | 通过 |
| `cargo check --locked --workspace --all-targets` | 通过 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | 通过 |
| `cargo test --locked --workspace -- --test-threads=1` | 退出码 0；测试摘要合计 2,739 passed、0 failed、22 ignored |
| `cargo build --locked -p ramag-bin` | 通过 |
| `./scripts/windows/check-source-size.ps1` | 通过 |
| `cargo test --locked -p ramag-ui --features ui-profiling --lib profiling::tests -- --test-threads=1` | 7 项通过 |
| `cargo clippy --locked -p ramag-ui --features ui-profiling --all-targets -- -D warnings` | 未通过；14 个 `expect_used`，退出码 101 |

默认忽略的服务测试，以及因环境变量未设置而提前返回的测试，不算本机集成通过。
本轮没有新增 Docker、原生窗口、Linux/macOS 运行、正式安装或公网更新验收。
测试通过也不能关闭上表中没有回归覆盖的状态切换和数据保留缺陷。
用户要求停止 Codex Security Scan 后，本轮仅以现有源码审查和本地检查收尾；
没有完成该扫描，也不引用其未生成的报告作为证据。

## 4. 当前执行队列

2026-12-19 J1-A Windows CPU/物理内存摘要采样源已实施：`WindowsSummarySampler` 在 `GetActiveProcessorGroupCount() == 1` 时读取 `GetSystemTimes()` 并复用共享 CPU 差值公式；零组或多组时 CPU 为 `Unavailable`，`GlobalMemoryStatusEx()` 只提供物理内存 used/total 字节。Windows stable `1.100.1` MSVC 下，workspace 格式、全目标检查、严格 Clippy、全量测试、`ramag-bin` 构建及源码尺寸检查通过。调整 `serde_json` 的依赖范围后，复跑全目标检查、严格 Clippy、构建和系统监控 Windows 全目标测试，其中库测试 138 项通过、1 项忽略，实际 Windows 示例验证首次预热、后续 CPU 百分比和内存字节。正常依赖树不含 GPUI。WSL `Ubuntu-24.04` Linux stable `1.100.1` 下，系统监控库 254 项通过、81 项忽略，原 Linux 摘要示例保持有效；`Cargo.lock` 不变。提交 `14a48a9207136316ea4bce1254ef927f0caeaacd` 的 [Desktop CI #50441546697](https://github.com/bruceblink/ramag-platform/actions/runs/50441546697) 四项门禁成功。多组拒绝仅有组数 0/2 的单元测试，实际硬件采样来自单组 Windows 主机；未验证系统调用追踪、授权、执行隔离、请求取消回收或 macOS 采样。本切片关闭 Windows 摘要源实现，不关闭 J1-A；回滚仅撤销 Windows 采样、Windows 导出条件、共享公式条件、示例、回归和对应记录，保留 Linux 实现与完整采集路径。详细边界见[联合集成设计第 6.1 节](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)。

本节的日期条目保留已完成切片的过程与证据；唯一当前执行顺序以本节末尾的顺序表为准。较早条目中的“待验收/下一步”仅描述当时状态，只有仍列在当前表或条件表中的事项才是现行待办。

2026-12-13 增量：[PR #54](https://github.com/bruceblink/ramag-platform/pull/54) 的 [PR CI 49097706432](https://github.com/bruceblink/ramag-platform/actions/runs/49097706432) 四项全部成功，Linux 185 项库及 3 项集成测试通过，Rebase 合并 main `d1bc825cd92f3a84da329a28ab14165e903ac0f4`，tree 完全一致。[主线 CI 49100591884](https://github.com/bruceblink/ramag-platform/actions/runs/49100591884) Source/Linux/macOS 通过，Windows API 取消重试回归失败；[PR #55](https://github.com/bruceblink/ramag-platform/pull/55) 的 [CI 49112984198](https://github.com/bruceblink/ramag-platform/actions/runs/49112984198) 四门禁全部通过（原 Windows 失败用例通过），Rebase 合并为 `dfa74f2e30794f71e98cd6d1640c2fed88be8e4b`，文件树一致；本地 Docker 辅助脚本及纯 Markdown 不触发自动质量门禁。

本轮 J1-A 清理边界候选：固定一次绝对 stop/reap 预算，重复 stop/Drop 不续期、不重复发终止信号；实际直接 child 已回收后，仍须观察已保留的两个输出读端 EOF/HUP，存在其他写端或无法确认时拒绝结果、禁用会话并保留 owner。增加 `poll_retained_child_reap` 受信任本地非阻塞观察，只在实际 wait 成功后移除保留的 owner，不重建 PID 身份、不发信号、不续期、不恢复会话。本轮独立 Worktree 基于 PR #55 候选树复验：Sprite Linux 188 项库测试、3 项集成测试、8 个实际探针全部通过；ramag-infra-system 全目标严格 Clippy、格式、源码/日志规范通过。新增 stdout/stderr 分别缺失的回归，拒绝将未持有的管道视为已观察 EOF；含已回收 child 之外的额外管道写端、重复 stop 不续期/不重发、句柄缺失后的保留及晚到 reap。此为 direct child 及管道写端边界证据，不证明整树、异常父退出、生产安装/隔离或硬截止。保留原授权及预算，不关闭 J1-A，不启动 J1-B。

2026-12-13 增量：上述候选已 Rebase 至 PR #55 合并后的主线，形成 [PR #56](https://github.com/bruceblink/ramag-platform/pull/56)，候选文件树保持不变；[CI 49114965005](https://github.com/bruceblink/ramag-platform/actions/runs/49114965005) 四门禁全部通过，Rebase 合并为 `6485ac16e1f40e5fb9ae7991ba628963d3b5cad4`，合并文件树一致；后置 [CI 49116664663](https://github.com/bruceblink/ramag-platform/actions/runs/49116664663) 四门禁全部通过。PR #55 的后置 [CI 49114870512](https://github.com/bruceblink/ramag-platform/actions/runs/49114870512) 四门禁通过。下一独立切片在 Sprite 非 root cgroup v2 隔离环境中新增固定本地 [作用域回收探针](../scripts/system-summary-test/cgroup-scope-probe.py)，五轮共十个实际两进程作用域回收场景通过。分别验证取消与直接父进程提前退出；成员不符拒绝终止；父进程已回收且 stdout/stderr EOF 时后代仍存活，独立监督者通过新建 cgroup 的 kill、populated=0、空成员和 pidfd 实际回收确认固定夹具退出。无残留测试 cgroup。证据仅限受信任固定夹具及存活监督者，不是生产安全边界，不证明监督者异常退出、任意恶意进程逃逸或不可中断 I/O。仍须独立设计与验收生产作用域所有权、启动身份、异常恢复及其他平台；J1-A 保持开放。详见[联合集成设计第 6.1 节](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)。

2026-12-13 增量：[PR #57](https://github.com/bruceblink/ramag-platform/pull/57) 完成固定 cgroup 作用域专项复验并 Rebase 合并为 `f6861f35ae8b036fcbff32c6f4ef2c7ea4f858e0`；变更仅手动测试脚本和文档，按路径过滤未运行三平台 CI。下一候选扩展同一探针的 `--run-supervisor-crash-fixture` 模式：外层独立 guardian 保留新建组与 pidfd 所有权，内层 supervisor 在作用域外启动固定 worker 和后代后关闭组及输出句柄；以实际 SIGKILL 模拟内层 supervisor 非正常退出，确认外层 subreaper 接管活 worker、原组仍 populated，然后核验成员、回收组内两进程、实际 wait 三进程及双流 EOF，确认空组并删除。Sprite 五轮新增异常退出场景 5/5（15 次实际 wait），原取消及直接父退出回归 10/10（20 次实际 wait）；未指定模式和同时指定两模式均拒绝，无残留测试组。仅证明外层 guardian 存活时的接管回收，不等于 guardian 自身退出、重启后持久恢复或生产可信身份。仍须设计独立作用域所有权和可信恢复、实际程序原子加入边界、持久审计；不进入 J1-B。

2026-12-13 增量：[PR #58](https://github.com/bruceblink/ramag-platform/pull/58) 的存活 guardian 接管实验已验收并 Rebase 合并为 `b45604b620a63e2df749c463eb29f15a2ff2ae1f`；仅手动测试脚本与文档，未触发三平台 CI。J1-A 下一实现候选新增 Linux-only `summary::scope_recovery`：定义作用域身份字段、记录状态、所有者 epoch 与连续 revision、严格有界 JSON Lines 记录及重放。旧所有者、旧 revision、身份不匹配、非法转换、未知字段/版本和截断拒绝；恢复先记录新 epoch，进入 Unknown，不恢复执行，任何历史记录均需外部核验。32 条记录、32 KiB 总量、单条 1024 字节，计数耗尽失败关闭。Sprite Linux stable 1.100.1：新增 9 项测试，库全量 197/197，既有进程边界集成 3/3；全目标严格 Clippy、格式、源码尺寸、日志规范及 diff 检查通过。本切片只提供内存状态模型与可重放编码，不实现实际持久写入、跨进程锁、可信 kernel 身份或回收证明；完整旧记录前缀回滚不可由编码自身检测，重放终态也必须重新核验。未接入 LocalSummarySession、未开启 Agent、不读取真实用户存储。下一切片应验证原子持久化、故障中断与恢复对账，不关闭 J1-A。

2026-12-13 增量：恢复日志模型候选已形成 [PR #59](https://github.com/bruceblink/ramag-platform/pull/59)，[CI 49118822008](https://github.com/bruceblink/ramag-platform/actions/runs/49118822008) 四门禁通过，Linux 197 项库测试通过，Rebase 合并为 `952479cca1e5009d76b6aae4fb406b7229039a00`，文件树一致。下一独立候选在其固定受测树上新增 Linux-only `summary::scope_recovery::store::JournalStore`：仅使用可信祖先下已存在且有效 UID 所有的 0700 私有目录；保留原目录 fd 的非阻塞排他 flock，固定相对文件名、0600 单硬链接普通文件、拒绝最终符号链接；完整快照写入排他创建的 pending 文件，文件同步、同目录原子 rename、目录 fsync 成功后才确认提交。初始化不覆盖既有记录；未完成 pending 保留并阻止恢复写入，inspect 仅返回有界证据，不自动删除或提升。恢复要求独立可信的完整规范检查点前缀，拒绝低于已锚定历史的完整前缀回滚与分歧；恢复后先记录新 owner epoch，进入 Unknown，已记录回收的终态仍须独立核验。写入过程中观察到 I/O 或磁盘状态异常即永久阻断当次 writer，不自动重试，保留上次确认快照。Sprite Linux stable 1.100.1：新增 8 项测试（另 1 项默认 ignored 固定子进程夹具由父测试显式执行），全库 205 项通过，既有进程边界 3/3；实际跨进程锁竞争与五阶段进程中断（创建、写完、文件同步、重命名、目录同步），注入重命名后错误、检查点回滚/分歧及文件权限/链接负向通过；Rustfmt、全目标严格 Clippy、源码尺寸/日志规范和 diff 检查通过。此为本地存储候选，不证明断电/文件系统崩溃持久性、同 UID 恶意修改、目录身份替换、跨文件原子可信锚点或内核回收；独立可信检查点的持久保存/认证和 pending 安全对账仍待实现，不接入生产会话，不关闭 J1-A。

2026-12-13 增量：JournalStore 候选已 Rebase 至 #59 合并主线，形成 [PR #60](https://github.com/bruceblink/ramag-platform/pull/60)，候选树不变，[CI 49120817599](https://github.com/bruceblink/ramag-platform/actions/runs/49120817599) 四门禁通过，Rebase 合并为 `4fec1242ae4a53cd21606cadff28246da2edf209`，文件树一致。#59 的后置 [CI 49120773459](https://github.com/bruceblink/ramag-platform/actions/runs/49120773459) 四门禁通过。下一独立候选新增 Linux-only `summary::scope_recovery::store::checkpoint`：HMAC-SHA-256 认证有界规范历史，固定魔数、长度及域分离，先验 MAC 再解析，密钥由可信本地调用者提供、不持久化；独立私有目录、非阻塞目录锁及原子同步保存检查点，拒绝与日志使用同一目录 inode。仅显式调用者确认的规范历史可签发/推进，必须为既有确认历史的精确扩展；重启必须提供独立可信最小认证历史，拒绝已锚定回滚/分歧。新增只读对账，对 committed 缺失/无效/落后/分歧/匹配/未锚定扩展和 pending 缺失/无效/无可比基线/非单追加/未确认单追加分类，不自动提升、删除或重启。Sprite Linux stable 1.100.1 新增 7 项定向测试、全库 212 passed / 1 ignored 固定子进程 helper（父测试显式执行）、既有集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过。Cargo.lock 只增加已有 hmac 0.12.1 与 sha2 0.10.9 的直接依赖边。认证不证明新鲜度，独立目录不等于独立物理存储；外部密钥管理、可信最小历史的独立持久保存、跨目录提交协调、同 UID 隔离、pending 实际处置及真实 Guardian 重启仍未验收。不得签发未确认后缀、自动恢复旧授权或宣称内核回收，不关闭 J1-A。

2026-12-13 增量：认证检查点切片已对齐 #60 主线并形成 [PR #61](https://github.com/bruceblink/ramag-platform/pull/61)，候选树不变，[CI 49122506210](https://github.com/bruceblink/ramag-platform/actions/runs/49122506210) 四门禁通过，Rebase 合并为 `8cfef414dbd43ebc3828cb24b5c7e3b59e81b365`，文件树一致；#60 后置 [CI 49122463412](https://github.com/bruceblink/ramag-platform/actions/runs/49122463412) 四门禁通过。下一独立候选新增 `CoordinatedJournal`：同时持有 JournalStore 与 CheckpointStore 协作锁，核验保留目录 fd 的不同 inode、相同作用域身份、无 pending、正式文件与内存一致且规范历史完全匹配。拒绝自动签发未锚定后缀。仅受信任调用者显式确认事件可追加，先校验模型代次/转换、同步日志，再认证并同步对应精确历史；两阶段成功后才返回确认，任一 I/O 或磁盘异常阻断当次协调器，不自动重试、不提升或删除 pending。真实子进程退出覆盖日志写完、日志目录同步、锚点文件同步、锚点重命名及锚点目录同步五个阶段；缺口与 pending 阻止重新绑定，已匹配历史仍须新恢复代次，不恢复执行。Sprite Linux stable 1.100.1 新增 6 项定向测试、全库 218 passed / 2 ignored（两固定子进程夹具由父测试显式执行）、既有真实进程边界 3/3；全目标严格 Clippy、Rustfmt、源码尺寸、日志规范与 diff 检查通过。双存储顺序提交并非跨文件原子事务；外部独立可信最小历史、密钥生命周期、pending 人工/可信处置协议、真实内核状态核验和 Guardian 重启闭环未完成，不关闭 J1-A。

2026-12-13 增量：在双存储提交协调器候选的固定树上新增 Linux-only `CheckpointRepair`，处理日志已提交而检查点最多落后一条 revision 的可证实缺口。外部可信调用者必须独立确认最新目标及最小历史，分别通过 HMAC 认证；目标历史必须逐字节匹配正式日志，旧正式检查点只能完全一致或为精确的直接前驱，拒绝回滚、分歧及多 revision 缺口。持有两原目录 fd 的非阻塞排他锁，拒绝日志 pending；检查点 pending 仅允许与已独立确认的目标信封完全相同。修复前重查快照，重新同步正式日志；若缺少 pending 则原子安装已认证目标，若 pending 完全匹配则同步并原子提升该确切信封；已匹配时重新同步两个正式文件及目录。任何不确定状态保留原证据，不签发新的 MAC，不重写日志，不自动重试，成功也不恢复旧执行授权。Sprite Linux stable 1.100.1：新增 8 项测试，库全量 226 passed / 3 ignored（固定子进程 helper 由父测试显式执行），既有集成 3/3，真实修复进程中断三个阶段通过，严格 Clippy、Rustfmt、源码尺寸、日志规范与 diff 检查通过。修复依赖外部真实可信的最新目标及历史下限，未实现它们的生产密钥/防回滚存储；不完整或不匹配 pending、缺失正式检查点、超一条 revision 缺口均继续阻断。下一步明确未确认记录保全与授权对账、实际 Guardian 重启和内核核验；不关闭 J1-A。

2026-12-13 增量：双存储协调切片已对齐 #61 主线形成 [PR #62](https://github.com/bruceblink/ramag-platform/pull/62)，[CI 49124796707](https://github.com/bruceblink/ramag-platform/actions/runs/49124796707) 四门禁通过，Rebase 合并为 `95cbcc4988233c8bd525bf94c7f2fbba143c3a24`，文件树一致；#61 后置 [CI 49124758130](https://github.com/bruceblink/ramag-platform/actions/runs/49124758130) 四门禁通过。前向缺口修复候选已对齐该主线形成 [PR #63](https://github.com/bruceblink/ramag-platform/pull/63)，[CI 49127359316](https://github.com/bruceblink/ramag-platform/actions/runs/49127359316) 待最终验收。下一候选新增 Linux-only `EvidenceCapture` 与 `RecoveryEvidence`，由可信调用者提供独立认证最低历史及不同的 checkpoint/evidence 密钥；取得日志、检查点和档案三个私有目录的非阻塞排他锁，读取四个固定 committed/pending 文件的有界原始字节（区分缺失、空及损坏），独立域分离 HMAC 仅认证观察证据，不认可文件中的事件。档案最大 164032 字节；使用排他创建、文件同步、同目录 no-replace rename、目录同步保存至新档案目录，写前重查原记录，既有或未完成档案拒绝覆盖。档案可独立验 MAC 及内嵌最低历史，并用 SHA-256 摘要关联后续人工/可信授权。无源文件写入、删除、提升、密钥保存或执行授权。Sprite Linux stable 1.100.1：新增 8 项测试，库全量 234 passed / 4 ignored（固定子进程夹具由父测试显式执行），既有进程边界集成 3/3，实际档案写入中断三个阶段通过；严格 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过。证据不证明新鲜度、源文件合法或当前状态，不能授权清理；超限/不安全源文件拒绝捕获，保持阻断；不证明真实断电、独立物理故障域或同 UID 恶意进程隔离。下一步以真实内核重新核验和独立授权为前提明确未确认记录处置，不关闭 J1-A。

2026-12-13 增量：前向缺口修复 [PR #63](https://github.com/bruceblink/ramag-platform/pull/63) 的 [CI 49127359316](https://github.com/bruceblink/ramag-platform/actions/runs/49127359316) 四门禁通过，Rebase 合并为 `ea0b8fd476093c25ff892f7cd76b6b8f7578fd8d`；证据保全 [PR #64](https://github.com/bruceblink/ramag-platform/pull/64) 的 [CI 49128542789](https://github.com/bruceblink/ramag-platform/actions/runs/49128542789) 四门禁通过，Rebase 合并为 `5ad766db8dc76491b3d161ce3dc96d3dba3d2277`，合并树均一致；#63 后置 CI 49128496398 四门禁通过。下一候选新增 Linux-only `summary::scope_recovery::kernel::ObservedScope`，可信本地调用者提供已打开的 cgroup v2 目录 fd 与独立期待身份；通过 fstatfs、fstat、statx MNT_ID、固定 procfs boot_id 与当前线程 cgroup namespace fd 核对实际身份。固定读取 cgroup.events 两次及中间 cgroup.procs 首字节，不枚举 PID、不写控制文件；全部为空才返回 EmptyObserved，稳定 populated 返回 Populated，其余不一致或失败不能当作空；观测前后重新核验身份，证据绑定同时要求逻辑身份相同并返回认证档案 SHA-256 摘要。Sprite Linux 6.12.119-fly、非 root 委派 cgroup v2：新增 4 项常规测试，库全量 238 passed / 5 ignored（4 个固定子进程 helper 由父测试显式执行，1 个实际委派 cgroup 测试另行运行）；既有进程边界 3/3，真实 cgroup 专项最终代码连续 3/3，空→有进程→实际 wait→空、5 个内核身份字段错误、不同目录/逻辑 ID 错误、已删除目录拒绝、档案关联通过，清理后无残留测试 cgroup。严格 Clippy、Rustfmt、源码尺寸、日志规范与 diff 检查通过。只读观测不证明无僵尸/实际回收、持续为空、进程所有权、跨重启 inode/挂载 ID 不复用或同 UID 隔离；逻辑 ID 与代次仍由可信本地调用者独立确认。下一步应推进可持久核验的资源所有权和 Guardian 实际重启夹具，未确认记录保持阻断，不以观测或证据档案直接授权删除，不关闭 J1-A。

2026-12-14 增量：真实作用域观测候选已对齐 #64 合并主线，形成 [PR #65](https://github.com/bruceblink/ramag-platform/pull/65)，[CI 49185552400](https://github.com/bruceblink/ramag-platform/actions/runs/49185552400) 四门禁通过，Rebase 合并为 `448c2058399672c98dc6509f6425b579f6b5b836`，文件树一致。下一独立候选在隔离委派 cgroup v2 中新增 Guardian 重启夹具：独立存活 custodian 保留原目录 fd、固定直接 worker 的 pidfd 和真实 Child 所有权，通过私有 SOCK_SEQPACKET socketpair + SCM_RIGHTS 将原两个 fd 交给新 Guardian；使用有限消息及辅助数据、拒绝截断/错误数量/消息，接收 fd 必须 CLOEXEC。旧 Guardian 被实际 SIGKILL 并回收后，替代 Guardian 核验同一活作用域及 pidfd，重放共同历史并取得新 epoch，拒绝旧 owner。pidfd 传递不转移 wait 权，两个 Guardian 均验证 ECHILD，custodian 实际消费 worker 退出状态、确认双流 EOF、空作用域后通过固定私有通道报告，替代者才记录 ReclamationObserved。新增第二情形：首个 Guardian 在持有双锁但只同步日志的故障点被 SIGKILL，协调器拒绝 HistoriesDiffer，旧目标修复拒绝；仅凭 custodian 在故障前独立计算且确认的目标历史完成精确单 revision 前向修复，再进入新 epoch。Sprite Linux stable 1.100.1、6.12.119-fly：两真实情形各五轮共 10/10，实际 wait 固定 worker 与两个 Guardian 共 30 次，删除空组后保留 fd 拒绝观测，无残留测试组；常规库 239 passed / 8 ignored（4 个既有子进程 helper、1 个 Guardian helper 由父测试显式执行，3 个委派 cgroup 专项单独运行），既有进程边界 3/3，作用域身份专项复验 1/1，严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过。仅增加 Linux dev-dependency 的既有 rustix net feature，Cargo.lock 不变。此为单 worker、存活 custodian、合成密钥及可信固定夹具实验；不证明所有 owner 同时退出、跨系统重启保管、生产 IPC 认证/密钥与历史下限、任意后代树或实际未确认 pending 处置。下一步应定义 custodian 崩溃与句柄丢失的失败关闭边界并核验真实生产所有权，不关闭 J1-A。

2026-12-15 独立恢复组合回归候选：[PR #81](https://github.com/bruceblink/ramag-platform/pull/81) 的 [CI 49313865120](https://github.com/bruceblink/ramag-platform/actions/runs/49313865120) 四门禁通过，Rebase 合并为 `43bb504a1c8db4eedabf313c3eaf5371319fbb9e`，文件树与受测候选一致；[main CI 49455709599](https://github.com/bruceblink/ramag-platform/actions/runs/49455709599) 的 Source/Windows/macOS 已通过，Linux 在既有撤销并发测试中因实际 Busy、过严断言 Denied 失败，见[失败作业 152240330253](https://github.com/bruceblink/ramag-platform/actions/runs/49455709599/job/152240330253)。PAP [PR #76](https://github.com/bruceblink/personal-agent-platform/pull/76) 已合并为 `db8389bd4706b727a64fba157bc70a243f32a387`，与受测提交的完整文件补丁一致，[主线 Rust CI 49423742068](https://github.com/bruceblink/personal-agent-platform/actions/runs/49423742068) 五项通过且特权日志确认 PAP_SYNTHETIC_REJECTION_REAP=PASS。本候选已无冲突 Rebase 到 Ramag 已合并主线，扩展既有 Guardian 重启夹具，新增 ReapPending 完整提交及日志单边提交后的实际 Guardian 异常退出。独立存活 custodian 保留原 cgroup fd、worker pidfd 和 wait 权；回读待回收状态仍需对账，日志缺口拒绝直接 attach，只接受独立确认的精确前向修复，未重新 claim 不得记录回收完成。替代 Guardian 取得新 epoch、拒绝旧 owner，原 custodian 实际消费退出并核验双流 EOF 与空作用域后才记录固定夹具回收观察。Sprite Rust stable 1.100.1：整合复验真实 Guardian 四场景五轮 20/20（新增两场景 10/10），既有 GuardedRecovery 待回收专项五轮 5/5（15 个子场景），常规库 250 passed / 27 ignored，进程集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志和 diff 通过，无残留组，Cargo.lock 不变。为修复上述主线失败，PR #82 追加独立测试修复：非阻塞授权锁竞争只允许 Busy 或 Denied，均须拒绝结果、实际回收、无保留 Owner，撤销线程完成后必须拒绝旧 grant；另以真实固定活子进程分别确定性验证持锁 Busy、完成撤销 Denied 与实际回收。三项撤销测试各 50 轮，共 150/150。无生产授权逻辑变更，不放宽回收或拒绝门禁，须以新提交重新运行四项 CI，不以旧提交的通过覆盖主线失败。Guardian 重启夹具仍直接测试既有存储原语，GuardedRecovery 专项独立复验，不证明重启夹具已通过该接口完成生产端到端回收、持续隔离或冷启动恢复。保持独立 PR，待适用 CI 验收。见[待回收记录后的 Guardian 异常退出与缺口恢复](09-pap-desktop-worker-integration.md#j1-a-待回收记录后的-guardian-异常退出与缺口恢复2026-12-15)。

2026-12-15 J1-A Guardian 与 GuardedRecovery 组合恢复候选：[PR #82](https://github.com/bruceblink/ramag-platform/pull/82) 的修复后 [CI 49457802883](https://github.com/bruceblink/ramag-platform/actions/runs/49457802883) 四项成功，Rebase 合并为 `b391c44a916bd9af3d7b736fc4f6667ad176ef00`，合并树 `18d3590b0cdd54874b02ee056805d849948d632c` 与受测候选完全一致，远端分支已清理；[main CI 49462619518](https://github.com/bruceblink/ramag-platform/actions/runs/49462619518) 在候选形成时仍执行，不以 PR CI 替代后置验收。新切片以实际 SIGKILL 与 wait 回收首次 Guardian，独立存活 custodian 保留原 cgroup fd、worker pidfd、custodian pidfd、原静默 UnixStream 读端及唯一对端，仅通过两条严格有界 SCM_RIGHTS 消息移交原四个描述符，控制消息不进入 lifeline；成功路径首次及替代 Guardian 均实际调用 GuardedRecovery::attach/claim/record_reap_pending，分别确认 epoch 2/revision 4 与 epoch 3/revision 6，未 claim、重复 claim/记录拒绝。日志缺口保留原故障注入，先拒绝 attach 和旧目标、独立精确前向修复后才进入 GuardedRecovery 替代路径。新增替代者绑定前 lifeline 失效、claim 后记录前失效、旧代次 claim 拒绝三个负例，确认本实例不可重试、无非预期事件；各场景均由独立 custodian 实际消费固定 worker 的退出与双流 EOF，空作用域后仍保留 ReconcileOutstanding，未写 ReclamationObserved。Sprite Linux Rust stable 1.100.1：库 250 passed / 32 ignored，进程集成 4/4，九种 Guardian 真实专项五轮 45/45（新增五种 25/25、原四种 20/20），既有待回收观察五轮 5/5（15 个子场景），既有真实保管者退出专项 1/1（3 个子场景）；Rustfmt、严格 Clippy、源码尺寸、日志和 diff 均通过，Cargo.lock 不变，无残留作用域。复用既有双存储修复和固定子进程所有权辅助函数，仅测试与文档，不改生产实现；未证明实际生产 IPC/安装、全部保管者同时退出、持续隔离、整树回收、真实冷启动或 GuardedRecovery 双存储中断后确认路径的全量覆盖。J1-A/S4-B 保持开放，不提前进入 J1-B/J3/J4。见[Guardian 与 GuardedRecovery 组合恢复](09-pap-desktop-worker-integration.md#j1-a-guardian-与-guardedrecovery-组合恢复2026-12-15)。

2026-12-15 J1-A 跨进程持久化中断与保管失效组合验证：[PR #82 主线 CI 49462619518](https://github.com/bruceblink/ramag-platform/actions/runs/49462619518) 四项全部成功，既有 Linux 撤销测试后置门禁已恢复；[PR #83](https://github.com/bruceblink/ramag-platform/pull/83) 的 [CI 49463616860](https://github.com/bruceblink/ramag-platform/actions/runs/49463616860) 四项全部通过，Rebase 合并为 `f085224d700024322e223405c99fcde7b5ebcd24`，合并树 `e83b6efeb4a628600f6c46dc330a25485759c429` 与受测候选完全一致，远端分支已清理。本候选已对齐合并主线，测试代码及 Cargo.lock 与独立预检树完全一致。新增八种真实 Guardian SIGKILL、跨进程持久化与原 lifeline 失效组合：对 RecoveryClaimed 和 ReapPending 分别测试双存储 durable 后、最终保管复核和确认返回前关闭唯一对端并崩溃、关闭对端且先观察 LifelineUnavailable/实例永久阻断再崩溃、原保管保持时崩溃的正向对照；另对两种事件分别在实际 GuardedRecovery 调用经过日志目录 fsync 后、推进 checkpoint 前关闭对端并崩溃。后者用 cfg(test) 实例局部一次性协调器钩子进入既有 commit_with 流程，不修改正式构建行为，不继续完成故障中的提交。回读精确独立预期历史、拒绝日志缺口 attach 与旧修复目标，仅显式精确前向修复后验证仍不得从已失效的原保管句柄 claim；保持原保管的对照必须重新 claim 新 epoch 才能记录新的 populated 观察。全程实际 wait 仅由原独立 custodian 消费固定 worker 退出与双流 EOF；拒绝生成 ReclamationObserved，即使已观察空作用域仍为 ReconcileOutstanding。Sprite Linux Rust stable 1.100.1：常规库 250 passed / 40 ignored，进程集成 4/4，真实 Guardian 十七种五轮 85/85（新增八种 40/40、已有九种 45/45），既有待回收观察五轮 5/5（15 个子场景），实际保管者退出 1/1（3 个子场景），无残留作用域；Rustfmt、严格 Clippy、源码尺寸、日志、diff 通过，Cargo.lock 不变。只在测试构建增加钩子，无生产授权、持久格式、配置或新增回收接口。本候选进入独立 PR，仍需自身远端门禁与合并树核验，不提前宣称验收合并。证据仅为受控进程崩溃与静默对端失效（独立 custodian 存活），不证明断电/整机重启、全部保管者退出、所有故障点、生产 IPC/可信安装或完整进程树回收。J1-A/S4-B 保持开放，J1-B/J3/J4 不提前开始。见[跨进程持久化中断与保管失效](09-pap-desktop-worker-integration.md#j1-a-跨进程持久化中断与保管失效2026-12-15)。

2026-12-15 J1-A Guardian 与 custodian 双进程失效组合验证：[PR #83](https://github.com/bruceblink/ramag-platform/pull/83) 已四门禁通过、Rebase 合并及合并树一致核验；[主线 CI 49470711663](https://github.com/bruceblink/ramag-platform/actions/runs/49470711663) 四项全部成功。[PR #84](https://github.com/bruceblink/ramag-platform/pull/84) 固定候选树 `3e55b95a01c835112d91af9b1e29a02f4cfa07d7` 的 [CI 49470910061](https://github.com/bruceblink/ramag-platform/actions/runs/49470910061) 四项全部成功，Rebase 合并为 `5ea3371349f3b321727742a5529f740c70d0438c`，与受测文件树一致，远端分支已删除；本切片已对齐合并主线，测试代码及 Cargo.lock 与本地预检树一致，独立 PR 仍需自身远端验收。新增独立 subreaper 夹具：原 custodian 独占固定 worker Child、pidfd 与静默 lifeline 对端，先在真实 GuardedRecovery 双存储 durable 或日志目录 fsync 后的暂停点 SIGKILL Guardian 并实际 wait，再由 runner SIGKILL custodian 并实际 wait，runner 未接收 worker pidfd 或 lifeline。RecoveryClaimed / ReapPending 两事件各两持久化边界，共四种实际故障。日志缺口拒绝 attach 与旧修复目标，仅以事前独立精确目标前向修复；新进程只有原作用域观测 fd，分别在 populated 和测试专用有限 worker 自然退出后 empty 时验证原保管缺失拒绝、未 claim 的 ReclamationObserved 拒绝、精确历史不变且 ReconcileOutstanding。runner 仅凭独立 subreaper 实际收养的固定 worker 消费 wait，不把测试清理转换为生产授权；无原 worker 管道或双流 EOF 证据。Sprite Rust stable 1.100.1：常规库 250 passed / 45 ignored、进程集成 4/4；新两项专项各含两子场景，五轮 10/10 即 20/20 子场景（另首轮 4/4），既有十七种 Guardian 五轮 85/85、既有实际 custodian 退出 1/1（3 子场景），空组清理，无残留。Rustfmt、严格 Clippy、源码尺寸、日志、diff 通过，Cargo.lock 不变。仅测试与文档。双进程按确定顺序退出，不宣称任意顺序、同时故障、所有系统进程死亡、生产冷启动/授权、完整树回收或设备掉电安全；J1-A/S4-B 保持开放，不启用真实 Worker 或提前进入 J1-B/J3/J4。见[双进程失效组合](09-pap-desktop-worker-integration.md#j1-a-guardian-与-custodian-双进程失效组合2026-12-15)。

2026-12-15 J1-A custodian 先退出与 Guardian 后续故障组合验证：[PR #84](https://github.com/bruceblink/ramag-platform/pull/84) 四门禁通过、Rebase 合并为 `5ea3371349f3b321727742a5529f740c70d0438c`、合并树一致、远端分支已清理；[主线 CI 49475776825](https://github.com/bruceblink/ramag-platform/actions/runs/49475776825) 四项全部成功。[PR #85](https://github.com/bruceblink/ramag-platform/pull/85) 固定候选树 `ca8469c2edf86afb5893d0ef7bfe18eb0d25b72a` 的 [CI 49475968046](https://github.com/bruceblink/ramag-platform/actions/runs/49475968046) 四项全部成功，Rebase 合并为 `1847bf616118f42397d90f29e44f2bd49337e009`，合并树与受测树一致，远端分支已删除；本切片已对齐主线，测试代码及 Cargo.lock 与本地预检树一致，仍需独立 PR 的远端验收。新增 custodian 先退出、Guardian 后退出的四个持久化中断场景（RecoveryClaimed/ReapPending 各覆盖双存储 durable 和 journal-only fsync），及两个双存储 durable 后实际观察 CustodianExited 再终止 Guardian 的场景。runner 分别直接创建两个进程，只向 custodian 移交 Guardian 私有控制端点；custodian 将原 scope、worker pidfd、custodian pidfd 与 lifeline 读端直接移交 Guardian，runner 不接收这些保管句柄。确认真实暂停点后先 SIGKILL 并 wait custodian，再直接 SIGKILL Guardian 或从独立控制端恢复最终复核；观察路径须拒绝成功、永久阻断 observe/claim/record_reap_pending。共享双失效后验证保持原 worker populated、精确历史或独立前向修复、替代者 populated/empty 时均缺失保管拒绝、ReconcileOutstanding 与未生成 ReclamationObserved；实际收养 wait 仍仅测试清理。Sprite Linux Rust stable 1.100.1：250 passed / 48 ignored、进程集成 4/4，新增三专项五轮 15/15 即 30/30 场景，原双失效两专项五轮 10/10 即 20/20 场景、原十七种 Guardian 五轮 85/85、原 custodian 退出 1/1（3 子场景），隔离 cgroup 无残留。Rustfmt、严格全目标 Clippy、源码尺寸、日志、diff 通过，Cargo.lock 不变。仅测试与文档，不证明真正同时失效、所有中间故障点、整机掉电/重启、生产 IPC/授权、完整树回收或双流 EOF。J1-A/S4-B 保持开放，未启动 J1-B/J3/J4。见[反向故障顺序](09-pap-desktop-worker-integration.md#j1-a-custodian-先退出与-guardian-后续故障2026-12-15)。

2026-12-15 J1-A 双进程并发故障与持久化中断验证：[PR #85](https://github.com/bruceblink/ramag-platform/pull/85) 四项 CI 成功、Rebase 合并为 `1847bf616118f42397d90f29e44f2bd49337e009`、合并树一致、分支已清理；[main CI 49478182863](https://github.com/bruceblink/ramag-platform/actions/runs/49478182863) 四项全部成功。[PR #86](https://github.com/bruceblink/ramag-platform/pull/86) 精确候选树 `cbcb5929f956c5681f260ea7df507532d3e88ef8` 的 [CI 49478487536](https://github.com/bruceblink/ramag-platform/actions/runs/49478487536) 四项全部成功，Rebase 合并为 `8530c581d15b57a06075c375516922710bfb1ba6`，合并树与受测树一致、远端分支已删除；本切片已对齐主线，测试代码及 Cargo.lock 与受测预检树一致，仍需独立 PR 自身远端验收。新增两个真实信号线程在共享屏障同步，分别对 runner 自己创建的原 Guardian、原 custodian 并发调用 SIGKILL；两个调用均完成前不消费任一退出，之后分别验证实际 SIGKILL wait、Guardian 控制通道 EOF 且无额外确认、原 worker populated。RecoveryClaimed/ReapPending 各覆盖双存储 durable、journal-only 目录同步、认证 checkpoint pending 文件 fsync 后 rename 前三个边界，共六场景；新边界使用仅 cfg(test) 的实例局部、单次协调器 hook，不改变生产提交路径。认证 pending 情况核验旧正式 anchor 与独立预计算的精确 pending 字节、新 journal 历史、普通 reopen PendingWrite 与旧目标修复 JournalDoesNotMatchTarget；仅独立精确批准目标的 CheckpointRepair 返回 CompletedConfirmedPendingCheckpoint，移除 pending、保持准确历史。复用 populated/empty 替代者缺失保管拒绝、ReconcileOutstanding、未生成 ReclamationObserved 与测试收养 wait。Sprite Linux Rust stable 1.100.1：常规 250 passed / 51 ignored，进程集成 4/4；新增并发三专项五轮 15/15 即 30/30 子场景、反向三专项五轮 15/15 即 30/30、正向两专项五轮 10/10 即 20/20、原十七种 Guardian 五轮 85/85、原 custodian 退出 1/1（3 子场景），非 root 隔离 cgroup 无残留。Rustfmt、严格全目标 Clippy、源码尺寸、日志、diff 通过，Cargo.lock 不变。并发信号注入不证明内核同时死亡、全部交错、未暂停持久化时序、实际设备掉电、整机重启或生产授权/完整树回收。J1-A/S4-B 保持开放，不启动 J1-B/J3/J4。见[双进程并发故障与持久化中断](09-pap-desktop-worker-integration.md#j1-a-双进程并发故障与持久化中断2026-12-15)。

2026-12-15 J1-A Journal 临时记录与双进程并发失效组合验证：[PR #86](https://github.com/bruceblink/ramag-platform/pull/86) 四项 CI 成功、Rebase 合并为 `8530c581d15b57a06075c375516922710bfb1ba6`、合并树一致、远端分支已清理；[主线 CI 49481494138](https://github.com/bruceblink/ramag-platform/actions/runs/49481494138) 四项均成功。[PR #87](https://github.com/bruceblink/ramag-platform/pull/87) 精确候选树 `6e8d7549d0f459538f937c87e874c302d024b597` 的 [CI 49481715444](https://github.com/bruceblink/ramag-platform/actions/runs/49481715444) 四项均成功，Rebase 合并为 `c053ffc8694336cc2ffbc5d00dbfcf830063b21a`，合并树一致、远端分支已清理；本切片已对齐合并主线，须独立通过 CI。对 RecoveryClaimed/ReapPending 各新增三个真实 Journal 临时文件阶段：Created（空文件）、Written（完整写入未 fsync）、FileSynced（文件 fsync 后 rename 前），由 cfg(test) 实例局部一次性 hook 在真实 GuardedRecovery append 中暂停，通过两线程屏障并发 SIGKILL 原 Guardian/custodian、两个调用完成前不消费退出，实际 wait、控制 EOF 无新增确认、原 worker populated。旧正式 journal 与认证 anchor 字节一致、pending anchor 不存在；空 pending 分类 Invalid，完整 pending 为 SingleUnconfirmedAppend，committed 为 MatchesCheckpoint。对旧锚与事前独立计算的下一目标，JournalStore 可写重开均 PendingWrite，CheckpointRepair 均 UnexpectedJournalPending；不提升、不丢弃临时证据。新独立替代进程在 populated/empty 两阶段只持观测 fd，缺失保管拒绝，复验相同磁盘字节、ReconcileOutstanding 与未 claim 的 ReclamationObserved 拒绝；实际收养 wait 仅测试清理。Sprite Linux Rust stable 1.100.1：常规 250 passed / 54 ignored、进程集成 4/4，新增三专项五轮 15/15 即 30/30 场景，原并发三专项五轮 15/15 即 30/30、反向 30/30、正向 20/20、原 Guardian 85/85、原实际 custodian 退出 1/1（3 子场景），非 root 隔离 cgroup 无残留。严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。仅测试与文档，不提供 Journal 临时文件自动清理、修复或提升 API；Written 不证明断电持久性，FileSynced 不证明目录项持久性；仍未覆盖两存储 rename 后目录 fsync 前的并发中断、真实断电/冷启动、生产 IPC/授权、任意交错、整树回收等。J1-A/S4-B 保持开放，不开启 J1-B/J3/J4。见[Journal 临时记录与双进程并发失效](09-pap-desktop-worker-integration.md#j1-a-journal-临时记录与双进程并发失效2026-12-15)。

2026-12-15 J1-A Journal 与 Checkpoint 重命名后、目录同步前的并发失效组合验证：[PR #87](https://github.com/bruceblink/ramag-platform/pull/87) 已 Rebase 合并为 `c053ffc8694336cc2ffbc5d00dbfcf830063b21a`，四项 PR CI 均成功、合并树一致、分支已清理；[主线 CI 49486951785](https://github.com/bruceblink/ramag-platform/actions/runs/49486951785) 四项均成功。[PR #88](https://github.com/bruceblink/ramag-platform/pull/88) 精确候选树 `1a2c18edd8fa09479e8473f6c58258c17bf18178` 的 [CI 49487142033](https://github.com/bruceblink/ramag-platform/actions/runs/49487142033) 四项均成功，Rebase 合并为 `05f7240732d56ed6ad1a3c2139d5183c97f3d277`，合并树一致、远端分支已清理；本切片已对齐合并主线，须独立通过 CI。RecoveryClaimed/ReapPending 各覆盖真实 Journal 或认证 Checkpoint 的 Renamed 阶段（rename 成功、目录 fsync 前），通过仅 cfg(test) 实例局部一次性 hook 暂停实际 GuardedRecovery；复用双线程屏障并发 SIGKILL、实际 wait、无新增确认和原 worker populated 验证。旧锚和独立预计算的精确目标区分可见历史与持久化确认，两阶段均无 pending 文件；旧目标被 JournalDoesNotMatchTarget 拒绝且证据不变。Journal rename 时新 journal/旧 anchor 不可 attach，独立目标的 CheckpointRepair 完成文件及目录同步后 InstalledConfirmedCheckpoint；Checkpoint rename 时新 journal/新 anchor 可读但不证明目录 fsync，独立目标的 CheckpointRepair 重新同步后 AlreadyMatched。修复不恢复保管；替代进程 populated/empty 时仅持观测 fd、MissingHandle 拒绝、ReconcileOutstanding 与 ReclamationObserved 拒绝，实际收养 wait 仅清理。Sprite Linux Rust stable 1.100.1：常规 250 passed / 56 ignored、进程集成 4/4，新增两专项五轮 10/10 即 20/20 场景，原 Journal pending 30/30、并发 30/30、反向 30/30、正向 20/20、Guardian 85/85、实际 custodian 退出 1/1（3 子场景），首轮新增另 4/4；非 root 隔离 cgroup 无残留。严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。仅测试与文档，不证明实际掉电/冷启动、全部调度交错、Checkpoint 创建/完整写入未同步时的并发中断、生产 IPC/授权、整树回收或双流 EOF；J1-A/S4-B 保持开放，不开启 J1-B/J3/J4。见[重命名后目录同步前组合故障](09-pap-desktop-worker-integration.md#j1-a-重命名后目录同步前组合故障2026-12-15)。

2026-12-15 J1-A 认证 Checkpoint 临时文件创建与未同步写入的并发失效组合验证：[PR #88](https://github.com/bruceblink/ramag-platform/pull/88) 四项 CI 均成功、Rebase 合并为 `05f7240732d56ed6ad1a3c2139d5183c97f3d277`，合并树一致、远端分支已清理；[主线 CI 49489513509](https://github.com/bruceblink/ramag-platform/actions/runs/49489513509) 四项均成功。[PR #89](https://github.com/bruceblink/ramag-platform/pull/89) 精确候选树 `1132c91493c28454a23bfb6a3fb1a0b5875ccd47` 的 [CI 49489702937](https://github.com/bruceblink/ramag-platform/actions/runs/49489702937) 四项均成功，Rebase 合并为 `64abd9d663e9a0986f00eea7dfb3f717683ff132`，合并树一致、远端分支已清理；本切片已对齐合并主线，须独立通过 CI。对 RecoveryClaimed/ReapPending 各在真实认证 Checkpoint Created（空文件）、Written（完整写入未 fsync）暂停，Journal 已完成目录同步；复用 cfg(test) 实例局部单次 hook、双线程屏障并发 SIGKILL、实际 wait、控制 EOF 无新增确认、原 worker populated。两阶段正式 Journal 为事前独立预计算目标、无 Journal pending、旧认证 anchor 保留。Created 时空 pending 与不存在严格区分：旧锚/下一目标普通 Checkpoint reopen 均 PendingWrite，旧目标修复 JournalDoesNotMatchTarget，精确目标修复 UnexpectedAnchorPending；不删除、不覆盖、不提升空文件，保留精确旧 anchor、新 Journal、空 pending，独立替代者 populated/empty 均 MissingHandle，重复核验旧/目标历史 ReconcileOutstanding、无 claim 的 ReclamationObserved 拒绝。Written 时完整 pending 与独立批准目标字节完全一致，旧目标拒绝、普通 reopen 拒绝，精确目标 CheckpointRepair 重新同步后 CompletedConfirmedPendingCheckpoint；无保管恢复。统一测试专用 RetainedPending 分流 Journal 与空 Checkpoint 证据，未修改生产接口。Sprite Linux Rust stable 1.100.1：常规 250 passed / 58 ignored、进程集成 4/4，新增两专项五轮 10/10 即 20/20 场景，原 rename 20/20、Journal pending 30/30、并发 30/30、反向 30/30、正向 20/20、Guardian 85/85、实际 custodian 退出 1/1（3 子场景），首轮新增另 4/4；非 root 隔离 cgroup 无残留。严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。仅测试与文档，不证明真实断电/冷启动、全部调度交错、CheckpointRepair 自身再次中断与保管失效组合、生产可信 IPC/授权、整树回收或双流 EOF；J1-A/S4-B 保持开放，不开启 J1-B/J3/J4。见[认证 Checkpoint 临时文件早期故障](09-pap-desktop-worker-integration.md#j1-a-认证-checkpoint-临时文件早期故障2026-12-15)。

2026-12-15 J1-A CheckpointRepair 再次中断与原保管失效组合预检：[PR #89](https://github.com/bruceblink/ramag-platform/pull/89) 四项 CI 成功、Rebase 合并为 `64abd9d663e9a0986f00eea7dfb3f717683ff132`，合并树一致、远端分支已清理；[主线 CI 49493279792](https://github.com/bruceblink/ramag-platform/actions/runs/49493279792) Source/Linux/Windows 成功，macOS 已取消，不能记为通过。[PR #90](https://github.com/bruceblink/ramag-platform/pull/90) 精确受测树 `e005bfb190a266b3c5bc46be594e4c2952df63e9` 的 [CI 49493473851](https://github.com/bruceblink/ramag-platform/actions/runs/49493473851) 四项均成功，Rebase 合并为 `2807d64fefedfd6b738f24a565036ee9f015dde9`，合并树一致、原分支已清理；[主线 CI 49495800673](https://github.com/bruceblink/ramag-platform/actions/runs/49495800673) 已创建。本切片已对齐合并主线，测试代码及 Cargo.lock 与受测预检树一致，须独立通过 CI。对 RecoveryClaimed/ReapPending 各覆盖原 Guardian/custodian 并发 SIGKILL 后的 JournalGap 与 AnchorPending 两种状态，在独立 CheckpointRepair 真实 FileSynced、Renamed 阶段再次暂停并 SIGKILL，共八场景。两独立修复进程仅获私有控制 socket、事前计算的固定独立 floor/target 批准文件，不接收 scope fd、原 worker pidfd 或保管句柄；首个修复暂停时实际 Journal 锁拒绝外部 inspect，wait 验证 SIGKILL、控制 EOF 无新增确认、原 worker populated、锁重新可获取、Journal 始终精确不变。FileSynced 阶段旧 anchor/精确 pending，普通 reopen PendingWrite；Renamed 阶段新 anchor、无 pending，仅可见字节不证明目录 fsync。旧目标修复均 JournalDoesNotMatchTarget，证据不变。第二个独立进程重新获取两锁、复核独立批准、实际同步并返回 CompletedConfirmedPendingCheckpoint 或 AlreadyMatched；保持精确历史、不恢复 custody。替代者 populated/empty 阶段 MissingHandle、ReconcileOutstanding、未 claim 的 ReclamationObserved 拒绝，实际收养 wait 仅测试清理。Sprite Linux Rust stable 1.100.1：常规 250 passed / 63 ignored、进程集成 4/4，新增四专项五轮 20/20 即 40/40 场景，原早期 Checkpoint 20/20、rename 20/20、Journal pending 30/30、并发 30/30、反向 30/30、正向 20/20、Guardian 85/85、实际 custodian 退出 1/1（3 子场景），首轮新增另 8/8；非 root 隔离 cgroup 无残留。严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。 本轮重新构建定向测试二进制，在独立非 root cgroup 复验新增 8/8、早期 Checkpoint 4/4，测试组清理完成；格式、源码尺寸、日志规范及 diff 复检通过。仅 cfg(test) 真实 repair 暂停入口与测试文档，不证明真实断电/冷启动、全部交错、修复自身 Created/Written/DirectorySynced 边界、生产可信 IPC/授权、整树回收及双流 EOF；J1-A/S4-B 保持开放，不开启 J1-B/J3/J4。见[CheckpointRepair 再次中断](09-pap-desktop-worker-integration.md#j1-a-checkpointrepair-再次中断与原保管失效2026-12-15)。

2026-12-15 J1-A CheckpointRepair 自身持久化边界补齐：[PR #90](https://github.com/bruceblink/ramag-platform/pull/90) 四项 CI 成功并 Rebase 合并为 `2807d64fefedfd6b738f24a565036ee9f015dde9`；[PR #91](https://github.com/bruceblink/ramag-platform/pull/91) 精确受测树 `13a7d1e6dda821394650b008f6b969a686ade8d4` 的 [CI 49496110946](https://github.com/bruceblink/ramag-platform/actions/runs/49496110946) 四项成功，Rebase 合并为 `8c196315a9b3b5d456e41f15b4127e5de0324311`，合并树一致、旧远端分支已清理；#90 合并后 [CI 49495800673](https://github.com/bruceblink/ramag-platform/actions/runs/49495800673) 四项成功，#91 合并后 [CI 49506654083](https://github.com/bruceblink/ramag-platform/actions/runs/49506654083) 已启动。本切片已对齐合并主线，须独立通过 CI。增加真实独立修复进程 Created/Written（仅 JournalGap 创建路径）及 DirectorySynced（JournalGap/AnchorPending 两条路径）暂停后 SIGKILL，仍覆盖 RecoveryClaimed/ReapPending。Created 保留空 pending、精确 Journal、旧认证 anchor，独立批准也不能提升未知字节；Written 仅完全匹配独立目标的完整 pending 可由另一修复进程重新同步并提升；DirectorySynced 已完成目录同步但控制通道未确认，另一个进程显式复验并重新同步返回 AlreadyMatched。每种路径禁止恢复原保管，替代者 populated/empty 均拒绝、收养 wait 仅夹具清理。Sprite Rust stable 1.100.1：五轮新增 40/40、已有修复再次中断 40/40、早期 Checkpoint 20/20、rename 20/20、Journal pending 30/30，非 root 隔离 cgroup 无残留；普通库 250 passed / 67 ignored、进程集成 4/4、严格全目标 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过，Cargo.lock 不变。日志：`/tmp/ramag-repair-all-stages-20261215`。仅受控进程崩溃与 cfg(test) 扩展，DirectorySynced 不代表硬件掉电证据，不证明冷启动、任意组合、生产可信启动/IPC、完整树回收与双流 EOF。J1-A/S4-B 保持开放，不启动 J1-B/J3/J4；见[修复持久化边界补齐](09-pap-desktop-worker-integration.md#j1-a-修复持久化边界补齐2026-12-15)。

2026-12-15 J1-A 原保管失效与未确认记录独立证据保全：[PR #91](https://github.com/bruceblink/ramag-platform/pull/91) 四项 [CI 49496110946](https://github.com/bruceblink/ramag-platform/actions/runs/49496110946) 全部成功并 Rebase 合并为 `8c196315a9b3b5d456e41f15b4127e5de0324311`，合并树一致；[PR #92](https://github.com/bruceblink/ramag-platform/pull/92) 精确受测树 `aa2f22407d69b2ac9511d7fdc2b8dc05021c4e6d` 的 [CI 49506922272](https://github.com/bruceblink/ramag-platform/actions/runs/49506922272) 四项成功，Rebase 合并为 `982a95cf87a8333312f57dd5eee9a4419892993d`，树一致、旧远端分支已清理。#91 合并后 [CI 49506654083](https://github.com/bruceblink/ramag-platform/actions/runs/49506654083) Source/Linux/Windows 成功、macOS 取消，不记为通过；#92 独立 macOS 门禁成功，[主线 CI 49513987217](https://github.com/bruceblink/ramag-platform/actions/runs/49513987217) 已启动。本切片已对齐合并主线，须独立验收。对真实原 Guardian/custodian 失效后保留的 Journal Created/Written/FileSynced、原 Checkpoint Created 和独立修复 Checkpoint Created 五种状态（各 RecoveryClaimed/ReapPending），由独立取证子进程在三目录协作锁内用独立合成密钥保全四个原始文件与事前独立认证历史下限，不接收观察 fd、原 worker pidfd、custodian pidfd 或 lifeline/控制 socket。父进程独立核验四槽精确字节并区分缺失与空，拒绝覆盖档案；替代进程在 populated/empty 两状态独立复验认证档案、预期摘要、身份、占用及原证据不变，仍拒绝 MissingHandle、pending 修复与 ReclamationObserved。Sprite 非 root 隔离 cgroup 五轮：新增档案保全 50/50（包含于总计 150/150 故障组合回归：修复再中断 80/80、早期 Checkpoint 20/20、rename 20/20、Journal pending 30/30），实际作用域身份/占用/档案关联 5/5；常规 250 passed / 68 ignored、进程集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过，Cargo.lock 不变，无残留测试组。证据：`/tmp/ramag-retained-evidence-20261215`。仅本地合成证据与受控进程故障，不证明生产 IPC/安装、可信下限持久化、密钥管理、档案新鲜度、物理断电、全部后代回收、双流 EOF 或授权处置。J1-A/S4-B 保持开放，不进入 J1-B/J3/J4；见[原保管失效与未确认记录独立保全](09-pap-desktop-worker-integration.md#j1-a-原保管失效与未确认记录独立保全2026-12-15)。

2026-12-15 J1-A 原子启动后双流 EOF 独立回归：固定依赖 [PR #93](https://github.com/bruceblink/ramag-platform/pull/93) 受测候选树 `ce4cb7e2ecc2bfa93a3fbb844fab0efd4c7bc2ed`，[CI 49514417015](https://github.com/bruceblink/ramag-platform/actions/runs/49514417015) 四门禁成功，Rebase 合并为 `f0219fbabebad2d4ed9fd161ef5cb2de6597a86a`，回读受测树一致、旧远端分支已清理；#92 后置 CI 49513987217 的 macOS 取消，Source/Linux/Windows 成功；#93 后置 [CI 49526067337](https://github.com/bruceblink/ramag-platform/actions/runs/49526067337) 待验收。固定 clone3 原始 pidfd 载荷实际正常退出，原 cgroup 空且保管有效时，独立持有 stdout、stderr 或两者的写端，均拒绝结果并禁用会话；两写端释放正例才接受完整有界 JSON。五轮真实非 root 委派 cgroup 专项 5/5（20/20 组合），常规库 250 passed / 69 ignored，集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过，Cargo.lock 不变，无残留测试作用域。夹具模拟外部持有 FD，不证明真实后代树回收、跨进程 FD 传输或生产可信启动；J1-A/S4-B 保持开放。

2026-12-15 J1-A 固定 Guardian 直接子进程的逐消息身份绑定：固定依赖 [PR #94](https://github.com/bruceblink/ramag-platform/pull/94) 树 `de3196979f355ebe03163470d9b058268a4cf36d`，[CI 49526395061](https://github.com/bruceblink/ramag-platform/actions/runs/49526395061) 四门禁成功，Rebase 合并为 `87a0ef0443efef328b0f25c7b074889515422105`，回读受测树一致、旧远端分支已清理；#93 后置 CI 49526067337 四项成功，#94 后置 [CI 49533549225](https://github.com/bruceblink/ramag-platform/actions/runs/49533549225) 待验收。对固定直接 Guardian 的初始与替代确认消息，在发送移交句柄前启用 SO_PASSCRED，以独占 Child 的实际 PID、同一真实 UID/GID 和首次取得的 pidfd 为预期，接收前后 WNOWAIT 核验且不得消费退出状态。绑定对象同时借用原接收 socket，接收调用不再传入其他端点。错误同 UID 进程持有重复 socket 端点并发送完全匹配载荷与 FD、实际子进程缺失 SCM_CREDENTIALS、错误载荷和错误 FD 数量均拒绝；后续实际子进程发送同等有效载荷与 FD 时接受。最新加固后重跑五轮真实非 root 委派 cgroup 共 95/95（17 个 Guardian 重启回归 × 5 = 85，其中四个接入逐消息核验 × 5 = 20，另两通道测试 × 5 = 10；身份绑定用例每轮含四个负例和一个正例，共 25/25 子场景）；常规库 251 passed / 69 ignored，集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志、diff 检查通过，Cargo.lock 不变且无残留测试作用域。仅固定测试 IPC 与直接子进程 wait 边界；不是完整双向生产身份认证、任意保管者句柄真实性、特权对手防护、持续隔离或完整树回收。J1-A/S4-B 保持开放。

2026-12-15 J1-A 真实单层后代进程与双流 EOF 发布边界：固定依赖 [PR #95](https://github.com/bruceblink/ramag-platform/pull/95) 树 `643a3aefd63652d40e33e46ad1197088d494fa87`，[CI 49533879168](https://github.com/bruceblink/ramag-platform/actions/runs/49533879168) 四门禁成功，Rebase 合并为 `8edd7c07be63e81196f30567c42470718a458649`，回读受测树一致、旧远端分支已清理；#94 后置 CI 49533549225 四项成功，#95 后置 [CI 49543791219](https://github.com/bruceblink/ramag-platform/actions/runs/49543791219) 待验收。独立固定子进程内启用 subreaper，仅在非 root 委派 cgroup 内启动原直接 Child 及其真实单个 fork 后代；直接 Child 退出前由原 Owner 绑定原 pidfd 与成员关系。正例由 Child 实际 wait 后代并正常退出，空组和双 EOF 才发布完整样本。四负例中直接 Child 已正常退出并实际回收，但后代仍 populated；即便双流关闭也拒绝，其余 stdout、stderr、双写端保留均拒绝，释放并由专用夹具实际 wait 收养的后代后仍保持会话禁用。不从 PID marker 或 cgroup.procs 取得信号或 wait 目标。五轮专项 5/5、真实子场景 25/25（正例 5、负例 20），常规 251 passed / 71 ignored，集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变且无残留作用域。仅固定正常加入与单层后代，非生产原子 launcher、任意多层树/逃逸进程或整树回收权限。J1-A/S4-B 保持开放。

2026-12-15 J1-A 私有作用域整组终止与实际 wait 候选：基于 [PR #96](https://github.com/bruceblink/ramag-platform/pull/96) head `dfef00c1e42c3802a147c9abd68f7c367e2608e9`，其 [CI 49544047663](https://github.com/bruceblink/ramag-platform/actions/runs/49544047663) 四门禁成功，Rebase 合并为 `e8007aa035f36a8663ff775827e77fe37f7f38d3`，回读主线文件树一致。新增受控测试中原 cgroup 描述符相对打开 cgroup.kill，核验直接 Child/后代成员，整组终止并分别实际 wait，确认双流关闭和无剩余成员；结果 WorkerFailed 不发布。Sprite 五轮 30/30（新增 5 项），常规库 251 passed / 71 ignored、集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变。此为固定单层树实验，不扩大生产权限、不推导恢复 grant 或历史回收证明；J1-A/S4-B 继续开放。证据目录 `/home/sprite/workspace/ramag-j1-owned-scope-kill-logs-20261215`。

2026-12-15 J1-A 原子启动真实 CPU/内存摘要候选：PR #97 的 CI 49546521146 四项成功，Rebase 合并为 `b130038027ce06eaed8b0130453fc1ed2acc5e07`，回读文件树 `dcb8f95ac5cc9a2b532a160be7e90362762b35a5` 与受测候选一致，旧远端分支已清理。下一切片在固定非 root 委派 cgroup 原子启动夹具中保留构建好的样本 probe 原可执行文件描述符，授权门控通过后以固定 argv、空环境及封闭继承描述符执行真实 Linux CPU/内存采样；验证原 pidfd 实际 wait、空组与双流结果发布边界，以及门控前撤销、执行后撤销与取消拒绝。首次专项因 Sprite Cargo 二进制位于 build/<crate>/<hash>/out 而非 deps 失败；修复固定布局识别并添加回归后，五轮新增真实场景 20/20、完整原子夹具 10/10、常规库 252 passed / 72 ignored、集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变，隔离组清空。PR #97 后置 CI 49563821547 四门禁成功；未启用生产 launcher、安装信任、Agent 注册或真实数据出站，不关闭 J1-A/S4-B。

2026-12-16 J1-A 可信 Worker 文件身份候选：PR #98 的 CI 49566997460 四门禁通过，合并主线 `543639a64fe656c5a74a68612eaece1610d4c535`、文件树 `29605f632024848eec8155962c85101ce9a05c80` 与 Sprite 受测树一致，主线后置 CI 49576481778 成功，旧远端分支已清理。新增 Linux-only `summary::worker_image` 本地可信准备接口：固定 Worker 文件名、原可信目录、独立预期 UID 与 SHA-256、64 MiB 上限；先验证 O_PATH 原描述符身份，再经 procfs 重开相同对象，检测源变化并校验复制内容，生成具备写入、大小与执行位封存的 CLOEXEC 匿名文件。拒绝不支持完整封存的内核，不回退到可变文件。未执行 Worker、不建立安装签名或版本新鲜度信任、不注册 Agent；J1-A/S4-B 保持开放。Sprite Linux 6.12.119-fly 非 root UID 1001：元数据拒绝 1/1、真实封存五轮 5/5（摘要错误与源替换、写入/长度/执行位变更拒绝），常规库 253 passed / 73 ignored、集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变。

2026-12-16 J1-A 密封 Worker 镜像原子执行候选：以 GPUI Kit 1.0.0 已验收合并主线 `9cdb977848cdbb0f0b51f774ba5dc686cf459457` 为基准，复用非 root 委派 cgroup v2、原 pidfd、固定授权门控与双流/空组结果发布约束。测试从固定 Cargo 样本构建私有安装夹具，校验 SHA-256 并封存镜像；删除原文件并放置不同内容，验证替换文件摘要不匹配，仅以保留的密封描述符执行固定样本。两类真实样本夹具共同覆盖成功、启动前取消/撤销、执行后取消/撤销，并验证实际 wait、无保留 owner 与空组。[PR #101](https://github.com/bruceblink/ramag-platform/pull/101) 的 [CI 49735449905](https://github.com/bruceblink/ramag-platform/actions/runs/49735449905) 四门禁通过，Rebase 合并为 `712ea41ea96125d23ef387ba46da42d9d8fc2c9c`，回读受测树 `4536f663783f41183af49cef79afae74d42d96bf` 一致。Sprite 首次第三轮发生退出等待超时（退出 101，根因未确定，未发现测试进程/cgroup 残留）；保留首次日志，不改变时限，同树完整复验退出 0，五轮 25/25、原子专项 11/11、普通库 253 passed / 74 ignored、进程集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志和 diff 检查通过，Cargo.lock 不变。复验日志 `/home/sprite/workspace/ramag-j1-sealed-worker-exec-retry-logs-20261216`；合成摘要信任不代表生产发布签名、动态依赖鉴别或生产 Launcher。J1-A/S4-B 保持开放。

2026-12-16 J1-A 密封镜像执行失败与新授权候选：基于 #101 已验收主线，以固定非 ELF 内容生成摘要正确且封存完整的测试镜像，安装名随后替换为有效固定探针。原子子进程仅执行保留的无效镜像描述符，门控开始标记与原 pidfd 非消费 wait 应观察到 execveat 失败退出 88；实际收集器拒绝 WorkerFailed，实际回收、无保留 owner 和空 cgroup。仅在显式新 grant、独立新 cgroup 和有效密封镜像下运行实际 CPU/内存摘要；不回退到安装名、不自动重试。原样本回归补充失败场景诊断，时限和生产接口不变。待 Sprite 专项与 CI 验收；J1-A/S4-B 保持开放，不证明生产签名、动态依赖或真实 Launcher。 [PR #102](https://github.com/bruceblink/ramag-platform/pull/102) 修复后的 [CI 49753318709](https://github.com/bruceblink/ramag-platform/actions/runs/49753318709) 四门禁通过，Sprite 非 root 委派 cgroup 专项两类各五轮、原子回归 12/12、普通库 253 passed / 75 ignored、集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过，Cargo.lock 不变；验收脚本退出 0，无残留组。Rebase 合并为 `8b0f37ef69cd0f155a34dba68f29c465d256a683`，主线树 `af72a8ac5da58d7feb1364292e7ac77ac8708ea5` 与受测树一致。

2026-12-17 J1-A 密封镜像失败后授权与保管优先级候选：在固定无效密封映像发生真实 execveat 失败并通过原 pidfd 非消费 wait 观察退出 88 后，分别触发取消、撤销、保管失效、撤销与保管同时失效；验证原收集器拒绝、实际 wait、无保留 owner 和空组，保管失效优先且永久禁用会话，即使物理空组也不恢复；普通策略拒绝仅允许显式新 grant、独立新作用域与有效密封样本成功返回摘要，旧 grant 拒绝。待真实 Sprite 专项与 PR CI 验收；不改变生产接口、依赖、时限或验收门禁，J1-A/S4-B 保持开放。 [PR #103](https://github.com/bruceblink/ramag-platform/pull/103) 的 [CI 49908743785](https://github.com/bruceblink/ramag-platform/actions/runs/49908743785) 四门禁成功，前两次同树 Sprite 验收分别在第三轮出现 GrantExpired 和既有 CancelAfterRelease 退出等待超时（均退出 101；根因未确定，无残留）；保留失败日志，第三次持续活跃会话完整复验退出 0，三类专项各五轮 15/15、原子专项 13/13、普通库 253 passed / 76 ignored、集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志规范与 diff 检查通过，Cargo.lock 不变。Rebase 合并为 `524a81c7f923749a4c470cdab84a484035da9b40`，主线树 `f03d4cccc8203b554347cbeacba436b3895e4521` 与受测树一致；#102 后置 CI 49908143338 全部成功。完整复验日志 `/home/sprite/workspace/ramag-j1-sealed-failure-policy-active-logs-20261217`。未修改授权或等待时限。

2026-12-17 J1-A 密封镜像失败后残留成员候选：固定无效密封镜像实际出现 execveat 退出 88 并经原 pidfd 非消费 wait 后，由独立测试 owner 加入同一 cgroup，分别验证正常失败、取消和撤销策略在原收集器实际 wait 后均被残留作用域优先拒绝 ChildScopeUnconfirmed，同时保管连续、原 owner 无保留、残留成员仍活跃且未被收集器终止。独立 owner 清理后空组仍不恢复当前会话授权，拒绝旧 grant 及新 grant。待真实 Sprite 专项与 PR CI 验收；不修改生产接口、依赖、时限或门禁，J1-A/S4-B 保持开放。 [PR #104](https://github.com/bruceblink/ramag-platform/pull/104) 的 [CI 49911696147](https://github.com/bruceblink/ramag-platform/actions/runs/49911696147) 四门禁成功；首次 Sprite 四类专项 20/20、原子 14/14，但普通进程集成 DeadlineInFlight 预期实际为 GrantExpired（脚本退出 101，根因未确定，无残留），保留日志。持续活跃会话同树完整复验退出 0：四类专项各五轮 20/20、原子 14/14、普通库 253 passed / 77 ignored、集成 4/4、严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变。Rebase 合并为 `3c10f80aa80b678ec5f229d4b77ab01292e0832f`，主线树 `8658aebba22bcb04647865054e002566bf9831f9` 与受测树一致；#103 后置 CI 49911181751 全部通过。复验日志 `/home/sprite/workspace/ramag-j1-sealed-failure-residual-retry-logs-20261217`。未修改时限。

2026-12-17 J1-A 密封镜像执行后文件描述符候选：固定样本新增仅测试用描述符观测模式，在实际 ELF 启动、任何采样前验证 procfs 并枚举 fd，仅排除自己的目录 fd 和标准流；若有额外 fd 则拒绝且不输出摘要，不读取描述符内容。父夹具保持两个高位非 CLOEXEC 匿名管道描述符，直接固定探针对照必须发现继承并失败；实际 clone3 门控与密封描述符 execveat 在相同父描述符保持打开条件下应成功返回实际摘要、回收子进程且空组。保持现有固定模式与授权/时限，不增加生产接口、依赖或门禁；仅证明固定 Worker 入口的 fd 观察，不证明动态加载器执行前状态、整个生产生命周期或真实 Launcher。[PR #105](https://github.com/bruceblink/ramag-platform/pull/105) 修复 Linux 测试专用 fcntl API 后，[CI 49937593116](https://github.com/bruceblink/ramag-platform/actions/runs/49937593116) 四门禁通过，第三次同树 Sprite 完整验收通过：5 项密封测试各 5 轮、原子套件 15/15、常规单测 253 passed / 78 ignored、集成 4/4，空组与严格检查通过；前两次同树运行分别出现既有子进程退出时序异常及 GrantExpired/DeadlineInFlight 不一致，根因未确认，保留失败记录，未改变时限。Rebase 合并为 `95cd93e543b5a63591b7412af33b15f9baa22975`，实际主线树 `bf26914f2709b256a7e36bb1989acadc0adb94e6` 与验收树一致；J1-A/S4-B 保持开放。

2026-12-17 J1-A 同时策略拒绝与回收候选：注入固定单调时钟，在 Before、InFlight、After 三个阶段分别验证截止线前一纳秒、精确截止线、取消加截止线、授权与截止线同时到期、三条件同时成立，以及完成撤销后的拒绝优先级。实际固定活跃子进程跨门控后加入四项多条件失败场景，要求原 owner 实际 wait、无保留 owner、作用域为空，旧授权拒绝，新授权只在新隔离作用域成功。既有真实进程边界测试保持 DeadlineInFlight 严格预期和原时限，增加从公开调用开始的单调耗时诊断并先验证实际回收，不将 GrantExpired 认作成功。仅测试与文档，不改生产策略、依赖、门禁或 Launcher，不声称已修复观测到的时序异常；[PR #106](https://github.com/bruceblink/ramag-platform/pull/106) [CI 49940057321](https://github.com/bruceblink/ramag-platform/actions/runs/49940057321) 四门禁通过，#105 后置 CI 49939669295 四门禁通过；首次 Sprite 30/30 专项和 15/15 原子套件成功但既有外部管道 writer 用例自然退出超时；同树完整监控复验 30/30、15/15、254 passed / 78 ignored、集成 4/4，严格门禁及无残留检查成功，根因未确认。Rebase 合并 `793934933b8765e9bf7464ad55e4df268c2cef2a`，实际主线树 `de8fccad8be36b0c1b7d9d2510d23326811f8c35` 一致；J1-A/PAP S4-B 保持开放。

2026-12-17 J1-A 直接子进程退出与双流写端候选：将既有外部 writer 夹具的固定 sleep 替换为仅测试用显式单字节释放门，真实 pidfd 观察子进程仍活跃后再释放，原 owner 实际自然 wait 后由非消费观察者验证 ECHILD；分别保留 stdout、stderr、双流的父测试写端，独立验证每个流的 HUP 状态、拒绝发布与当前会话不可重新授权；释放全部模拟写端也不能恢复会话。保留 3 秒自然退出等待及既有授权期限与调用期限，直接暴露 wait 错误并在超时记录单调耗时，不使用数值 PID 进行信号或回收。仅测试及文档，不改生产逻辑、依赖、门禁或 Launcher；移除已知的休眠竞态，不声称已确认此前 Sprite 时序异常根因；[PR #107](https://github.com/bruceblink/ramag-platform/pull/107) [CI 50028254203](https://github.com/bruceblink/ramag-platform/actions/runs/50028254203) 四门禁与 #106 后置 CI 50027750257 四门禁通过；首次 Sprite 完整验收 20 轮 60 场景、既有 30/30 专项、15/15 原子、常规 254 passed / 78 ignored、集成 4/4、严格检查及空组通过。Rebase 合并 `7b99d7357ff0ce99efbe7a0bf5c1912627691bba`，实际主线树 `85f867283db6747330356724ad319b5e61eb75e8` 一致；J1-A/PAP S4-B 保持开放。

2026-12-17 J1-A 实际密封样本双流 EOF 与拒绝候选：使用固定已密封实际系统摘要 Worker，经原 clone3 门控及 execveat，确认真实成功退出的非消费 pidfd 观察、启动标记与物理空组，原 owner 负责实际 wait。正向双流关闭返回实际摘要；分别保留父测试 stdout、stderr、双流写端，另覆盖写端滞留与退出后取消、撤销、保管丢失组合，要求 ChildScopeUnconfirmed、实际回收、保留 owner 的回收观察以及不可恢复的会话禁用，释放写端也不恢复。保管丢失仍要求 fence 阻断，物理空组不等于完整资源回收。保留既有 2 秒非消费等待与 150 毫秒测试收集界限（只缩短不刷新既有期限），不读取额外输出或提供生产执行接口。仅测试及文档，[PR #108](https://github.com/bruceblink/ramag-platform/pull/108) [CI 50037107689](https://github.com/bruceblink/ramag-platform/actions/runs/50037107689) 四门禁与 #107 后置 CI 50036557481 四门禁通过，首次 Sprite 完整验收 35/35 隔离重复（新增 5 轮 35 场景）、20/20 普通 writer、16/16 原子、254 passed / 79 ignored、集成 4/4、严格检查和空组通过。Rebase 合并 `fae46248df122f4748584fae174bc269312ebb17`，主线树 `6f95fe8ce4d809378be75c8d39445440527e5eb5` 一致；J1-A/PAP S4-B 保持开放。

2026-12-17 J1-A 固定密封镜像输出预算与解码候选：将测试专用 execveat 参数收敛为固定枚举，复用固定 ELF 的精确 64 KiB 与超限一字节、stderr、退出失败模式，新增有效摘要伴随 stderr、非法结构、畸形 JSON，安装路径删除后仍仅执行原密封描述符。首次大输出活跃收集在第 4 轮观测 ChildMembershipUnconfirmed，保留失败记录；现改为仅测试用匿名管道容量预检/扩容，保证 64 KiB 与 64 KiB+1 固定输出均完整缓冲，实际自然退出后用 FIONREAD 非消费核验字节数，原 collector 独占读取、wait 与判定。显式要求可配置管道容量，不跳过失败；将输出边界与已知失败关闭的成员退出竞态分离，不声称验证大输出在途收集或确认该次异常的准确发生点。要求精确边界归一化、负向严格拒绝、实际回收、健康空作用域、无保留 owner，并通过新授权及新组执行原实际摘要验证恢复；旧授权拒绝。仅测试、固定 example 与文档，无生产参数、依赖、超时或门禁改动，不声称已具备生产 Launcher；修订树已通过 Sprite 全量专项（40/40、原子 17/17）以及源质量、Linux、macOS、Windows CI（50050549338）；PR #109 Rebase 合并 6b28bcf8df151dd078840663bdf5d8c5983befde，验收树一致。J1-A/PAP S4-B 保持开放。

2026-12-17 J1-A 固定密封镜像在途大输出拒绝候选：测试专用管道限制容量至低于 64 KiB，非消费观察实际满管道与存活 pidfd、健康非空受控组；随后原 collector 独占读取与 wait，验证固定活跃生产者的 64 KiB+1 超限、精确 64 KiB 后 stderr 两种拒绝，生产者保持活跃以隔离自然退出成员竞态。核验实际回收、空作用域、无保留 owner、旧授权拒绝及新授权在新组执行真实摘要恢复。不声称验证活跃自然退出的正向发布或完整生产 Launcher；仅测试与固定 example，不改变生产策略、超时、依赖或门禁。首次与同树复验均在已有 buffered-output 专项的 fresh real-summary 自然退出等待失败（exit 101），首次新在途测试 2/2 通过；不将失败归因于未验证的环境因素。为固定 finish 路径补充实际等待耗时、只读非消费管道字节数、作用域观测及具体用例上下文；不修改等待限值或生产策略。待诊断复验与 CI 验收，J1-A/PAP S4-B 保持开放。

2026-12-17 J1-A 活跃密封样本正向结果发布候选：固定合法摘要按 1 KiB 分块写入容量 4 KiB 的私有 stdout 管道，父进程用 FIONREAD 确认管道已满、pidfd 非消费 wait 确认生产者仍存活、作用域保持 populated；随后由现有 collector 独占读取并实际 wait，验证规范化摘要、双流 EOF、pidfd 回收、空作用域和无 retained owner。仅测试固定 sealed example，不改变生产策略、超时、依赖或门禁；不声称生产 Launcher、持续隔离或完整树回收。Sprite 低负载独立 cgroup 3/3 通过，待 PR CI 与完整专项验收；J1-A/PAP S4-B 保持开放。

2026-12-17 J1-A 活跃密封样本取消回收候选：在 StreamExact 合法摘要填满 4 KiB 私有 stdout 管道且生产者仍存活时，触发取消，要求现有 collector 返回 CancelledInFlight，实际回收原 pidfd、双流关闭、作用域为空、无 retained owner，并确认会话可签发后续新授权。仅测试固定 sealed example，不改变生产策略、超时、依赖或门禁；不声称硬终止、生产 Launcher 或完整树回收。Sprite 独立 cgroup 3/3 通过，待 PR CI 与增量验收；J1-A/PAP S4-B 保持开放。

2026-12-18 J1-A 活跃密封样本期限拒绝候选：复用 StreamExact 与取消夹具，在确认 4 KiB 私有 stdout 管道已满、生产者仍存活、作用域 occupied 后，仅将测试 permit 的执行期限设为当前时刻，验证 DeadlineInFlight、原 pidfd 实际回收、作用域为空、无 retained owner、可签发新授权且旧授权拒绝。该确定性注入不修改生产期限，不代替真实时间推进测试；J1-A/PAP S4-B 保持开放。

2026-12-18 增量：[PR #113](https://github.com/bruceblink/ramag-platform/pull/113) 的 [CI 50193162540](https://github.com/bruceblink/ramag-platform/actions/runs/50193162540) 四门禁通过，Rebase 合并至 `e72b8c381fee0dd4c673157a774cfaadcf238a06`，已确认主线与 Sprite 候选文件树相同。下一切片扩展活跃密封样本策略拒绝：在私有管道已满、原 pidfd 尚不可 wait 且作用域 populated 时，执行真实本地撤销或仅测试用授权到期注入，分别要求 Denied 与 GrantExpired。四种策略拒绝均需保留原 pidfd 实际回收、空作用域、无保留 owner、旧 grant 拒绝，且在不同的新隔离作用域以新 grant 实际执行固定密封 Worker 并验证摘要和清理。验证：隔离委派 cgroup v2 中重复活跃样本专项、全 atomic 套件、ramag-infra-system 常规测试、严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查和四项 Desktop CI。回滚仅本切片测试与计划，不改生产策略、超时、依赖、门禁；不宣称真实期限推进、生产 Launcher、全树回收或 J1-A/PAP S4-B 关闭。

2026-12-18 增量：[PR #114](https://github.com/bruceblink/ramag-platform/pull/114) 的 [CI 50219528263](https://github.com/bruceblink/ramag-platform/actions/runs/50219528263) 四门禁通过，Rebase 合并至 `019c328dc7172ec3a3a92d356580e71f31293a36`，主线与 Sprite 受测树一致；#113 后置 CI 50218848181 四项通过。下一切片扩展同一真实活跃密封样本：在私有输出管道满、原 pidfd 未退出且作用域 populated 时，关闭唯一静默 lifeline 对端，并覆盖实际撤销授权后关闭 lifeline 的组合，要求 CustodyUnavailable 优先于 Denied、无结果发布、原 pidfd 实际回收、物理 cgroup.procs 为空且无 retained owner；保管 fence 必须永久阻断，既有和新授权均返回 StateUnavailable。保留此前四种健康保管策略拒绝和新授权实际摘要恢复。验证为独立非 root 委派 cgroup 重复专项、完整 atomic 套件、常规 crate 测试、严格 Clippy/格式/源码尺寸/日志/diff 与四项 Desktop CI；仅测试和计划，回滚仅本切片，不改变生产保管、授权、时限、依赖或门禁，不证明生产 Launcher、整树回收或 J1-A/PAP S4-B 关闭。

2026-12-18 增量：[PR #115](https://github.com/bruceblink/ramag-platform/pull/115) 的 [CI 50233849977](https://github.com/bruceblink/ramag-platform/actions/runs/50233849977) 四门禁通过，Rebase 合并至 `0d3a1cd8d63938ecf4f4bcbf314f23e6b28ce28f`，合并树与 Sprite 受测树相同；#114 后置 CI 50233315125 四项通过。下一切片在真实活跃密封样本输出管道满、原 pidfd 活跃后，将独立测试 owner 的有限生命周期成员加入同一作用域，覆盖取消、执行期限、撤销、授权到期四种策略拒绝；要求 ChildScopeUnconfirmed、原 pidfd 实际回收、无 retained owner、原保管有效、独立成员仍活跃、作用域 populated、旧/新授权均 StateUnavailable。仅独立 owner 实际清理自身成员；物理空组后仍拒绝恢复当前会话。保留原正负向场景；验证重复活跃专项、全 atomic 套件、常规 crate 测试、严格 Clippy/格式/源码/日志/diff 与四项 Desktop CI。只修改测试和计划，回滚仅本切片，不变更生产策略、期限、依赖或门禁，不证明生产 Launcher、整树回收或 J1-A/PAP S4-B 关闭。

2026-12-14 增量：[PR #66](https://github.com/bruceblink/ramag-platform/pull/66) 的 [CI 49186907865](https://github.com/bruceblink/ramag-platform/actions/runs/49186907865) 四门禁通过，Rebase 合并为 `7111ed8f9435f07e78278429882a8661b5f38552`，文件树一致；#65 后置 [CI 49186863066](https://github.com/bruceblink/ramag-platform/actions/runs/49186863066) 四门禁通过。下一切片新增 Linux-only `CustodyFence` 与 `GuardedRecovery`：要求可信 bootstrap 提供原保管者 pidfd、独占静默 UnixStream lifeline 和已绑定作用域 fd，缺失、非 CLOEXEC、pidfd 错误、保管者退出、通道数据/EOF/关闭、poll 异常或作用域观测不确定均拒绝，观察失败后不可重置或重绑。窄恢复接口持有双存储协调器，只接受一次 RecoveryClaimed，提交前后检查保管连续性；提交后检测失败则不确认代次、不回滚已持久记录、不重试，无 grant/信号/执行/清理 API。Sprite 非 root Linux 6.12.119-fly：3 项新增常规测试，库全量 242 passed / 10 ignored（6 个固定 helper 由父测试显式执行，4 个委派 cgroup 专项单独运行）；既有进程边界集成 3/3，实际 custodian SIGKILL 前提交、持久化后确认前、成功确认后故障三个场景各三轮共 9/9，原 worker pidfd 由死去的 custodian 独占持有，worker 在故障后仍活跃；只由隔离测试 subreaper 实际 wait 自己收养的有限生命周期 worker，清理空组，无残留。严格 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过，Cargo.lock 不变。该接口是可组合候选，不改变已有模型/存储 API 的非授权性质，未接入生产 LocalSummarySession；不能证明描述符原始来源或每个 worker 句柄存在，仍依赖可信 bootstrap、独占通道、独立最低历史及密钥；观察非原子，不能阻止在途内核操作或确证全部句柄丢失后回收。下一步核验实际启动/保管者集成与授权撤销/结果发布边界，未知记录保持阻断，不关闭 J1-A。

2026-12-14 联合 J1 增量：保管者失效候选 [PR #67](https://github.com/bruceblink/ramag-platform/pull/67) 的 CI 49195929908 待最终验收；#66 主线后置 CI 49194720410 四门禁通过。下一切片将 CustodyFence 接入独立 LocalSummarySession 的显式 trusted-local `admit_custodied_fixture`：保持原 grant、generation、5 秒期限、8 KiB 输入/64 KiB 输出和单槽；准入和启动前要求原作用域为空且保管有效，固定直接 child 交给既有独占 Owner，执行中检查 fence，实际 wait/双流 EOF 后再核验空作用域、严格解码、有限重编码、最后一次保管与授权检查才返回字节。保管失效或结束作用域仍占用即禁用当前会话；不从历史 PID、路径或检查点取得新权限。旧 trusted-local 夹具接口保留，新增路径不等于生产全面装配。新增 PAP S3 合成 canonical [2,2]、合成 ID/resource 及 Ramag Git 路由混淆拒绝回归，验证有效本地 grant 也不能绕过请求校验、拒绝路径不读取采样源。PAP 对照基线 `7f96ac52e44eb25c66dd4f0471ac220137113063` 的 gateway 固定合成 route 仍不承载真实 Worker；对真实本地资源及 Ramag JSON 另行补充 PAP 双授权入口负向测试。该交叉回归不是 J3 wire schema 冻结或 J4 联调。Sprite Linux：常规库 243 passed / 11 ignored（固定 helper 和委派 cgroup 专项另有入口），既有进程边界 3/3；保管有效和通道失效的实际固定子进程场景各三轮共 6/6，实际 wait 后无残留测试组，Rustfmt、严格 Clippy、源码尺寸、日志与 diff 检查通过。首次源码尺寸失败经拆分修复；首次 JSON 数字 25/25.0 预期比较失败已对齐既有输出类型，未放宽解析。未启用生产执行、PAP 在线授权、真实数据出站、全树回收或独立可信历史下限；J1-A、PAP S4-B 均保持开放。

2026-12-14 联合 J1 残留作用域回归：Ramag [PR #68](https://github.com/bruceblink/ramag-platform/pull/68) 已通过四项 [PR CI 49197870593](https://github.com/bruceblink/ramag-platform/actions/runs/49197870593)，Rebase 合并为 `72d6624c75ff2d9a31b7b65cd5b08e97a1d44a70`，文件树与受测候选一致；PAP [PR #72](https://github.com/bruceblink/personal-agent-platform/pull/72) 已通过三平台 [Rust CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49198209816) 和两平台 [Desktop CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49198209838)，Rebase 合并为 `245526cb1ffdbb04d91e6df9358618085a528b8f`，文件树与修正后候选一致；PAP [main Rust CI 49203009759](https://github.com/bruceblink/personal-agent-platform/actions/runs/49203009759) 五项成功，含两个特权作业。Ramag main Desktop CI 与 PAP main Desktop CI 在本候选形成时仍待完成。新增两个非 root 委派 cgroup v2 真实夹具，分别在准入后启动前引入独立存活成员、直接 child 已成功退出但作用域仍有独立存活成员时，验证拒绝、不发布摘要、当前会话禁止再签发，不对其他成员隐式发信号；只有测试自己的独占 Child 负责清理，清理后实测空组。Sprite 四轮共 8/8，常规库 243 passed / 13 ignored、集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过。仅新增测试与记录，不改生产行为，不宣称整树回收、原子加入、生产启动或独立可信历史下限。J1-A、PAP S4-B 保持开放，J1-B/J3/J4 不提前启动。见[残留作用域回归](09-pap-desktop-worker-integration.md#j1-a-残留作用域与结果发布回归2026-12-14)。

2026-12-14 联合 J1 活子进程归属核验：Ramag [PR #69](https://github.com/bruceblink/ramag-platform/pull/69) 的 [CI 49204486720](https://github.com/bruceblink/ramag-platform/actions/runs/49204486720) 四门禁全部通过，Rebase 合并为 `cc1f9d12abf4a47142558d56d5461333ae5ca24d`，与受测树一致；[main CI 49207510577](https://github.com/bruceblink/ramag-platform/actions/runs/49207510577) 在候选形成时仍在执行。上一轮合成诊断确认旧 trusted-local 接口未检查子进程归属。本切片在 CustodiedFixturePermit 接收已经加入目标组的固定直接 Child 时，要求内部 Owner 原保留 pidfd 两次 WNOWAIT 活性检查，中间以原 scope fd 读取至多 8 KiB cgroup.procs，严格完整 PID 匹配并复核原保管与内核身份。拒绝错误作用域、已退出、句柄/观测异常，禁用当前会话，不读取或发布失败结果；保留原直接 child 清理与实际 wait/双流 EOF、最终空组和授权复核。固定夹具等待成员加入，残留回归先实际绑定再独立观察成功退出并核验结果拒绝。Sprite 四轮真实专项 20/20（每轮 5 项，含原保管正常/失效双场景），常规库 244 passed / 15 ignored，进程集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 均通过。初次测试借用生命周期编译错误经移交 helper 修复。此为瞬时观察，仍依赖可信启动、独占 wait 与匹配 PID 命名空间，不防止后续迁移、不证明整树回收、持续隔离或原子加入。PAP S4-B 与 Ramag J1-A 保持开放，不开启真实 Worker 或 J1-B/J3/J4。见[活子进程归属核验](09-pap-desktop-worker-integration.md#j1-a-活子进程归属核验2026-12-14)。

2026-12-14 联合 J1 运行中成员观测：Ramag [PR #70](https://github.com/bruceblink/ramag-platform/pull/70) 的 [CI 49208380700](https://github.com/bruceblink/ramag-platform/actions/runs/49208380700) 四门禁全部通过，Rebase 合并为 `cb94b69c5ae9e7ee09e7a20c16e04da4061a4d58`，受测文件树一致；上一主线 CI 49207510577 通过，[本轮主线 CI 49211183897](https://github.com/bruceblink/ramag-platform/actions/runs/49211183897) 在候选形成时仍在执行。新增每轮收集前对原保留 pidfd 的非消费活性检查、原 cgroup fd 的 8 KiB 有界完整成员观测及再次活性检查；区分已观察退出与句柄错误，缺失成员即使随后退出也拒绝、禁用会话，不发布结果。运行中成员采样保留原身份和保管通道检查，不以自然占用变化判定保管丢失；准入、回收、恢复及发布前严格空组门禁不变。真实固定夹具通过私有门控自行迁移，不向 cgroup.procs 写入其他进程的数字 PID，分别验证移交后/收集中迁移的拒绝、实际 wait 与两组清理。初次强化观测时自然退出与占用状态读取竞态产生 CustodyUnavailable；拆分活成员采样与严格占用检查，并采用确定性真实活性采样/成功退出测试，保留退出竞态的负向单测。最终 Sprite 五轮真实专项 30/30、常规库 245 passed / 16 ignored、进程集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志及 diff 通过，无残留测试组或门控目录。不证明采样之间连续隔离、原子启动或完整树回收；正常退出与成员读取相交仍可能保守拒绝。J1-A 与 PAP S4-B 保持开放，未开启 J1-B/J3/J4 或真实 Worker。见[运行中成员观测](09-pap-desktop-worker-integration.md#j1-a-运行中成员观测2026-12-14)。

2026-12-14 联合 J1 原子创建作用域实验：Ramag [PR #71](https://github.com/bruceblink/ramag-platform/pull/71) 的 [CI 49212625534](https://github.com/bruceblink/ramag-platform/actions/runs/49212625534) 四门禁全部通过，Rebase 合并为 `ff2a31bc642820db2232e64a503c04bf1095c4ff`，受测文件树一致；[主线 CI 49215982960](https://github.com/bruceblink/ramag-platform/actions/runs/49215982960) 在候选形成时仍在执行。新增独立固定 C 夹具，在显式非 root 委派 cgroup v2 环境使用 clone3 的 CLONE_INTO_CGROUP 与 CLONE_PIDFD 同时创建固定子进程和取得原 pidfd；首次自身 cgroup 观察即为目标组，不使用 fork 后迁移回退。验证 parent 活成员和原 pidfd CLOEXEC、实际退出 waitid 消费、重复 wait ECHILD、目标组清空；无效非 cgroup 描述符拒绝且无子进程、无已安装 pidfd。首轮负向实验发现 clone3 失败仍可能写入 pidfd 输出槽，但未安装描述符（实测 EBADF），修正只在成功时获得所有权，不关闭失败输出槽。最终 Sprite Linux 6.12.119-fly、GCC 15.2.0 严格 C17 编译通过，五轮正负向 10/10，显式参数拒绝 2/2，格式/尺寸/日志/diff 检查通过，无残留测试组。仅新增独立本地实验和文档，按既有 CI 路径规则不触发三平台 CI；未变更生产启动、Rust 依赖或 PAP 代码，不证明持续隔离、可信安装、完整树回收或任意环境支持。J1-A、PAP S4-B 保持开放，不启动 J1-B/J3/J4。见[原子创建作用域实验](09-pap-desktop-worker-integration.md#j1-a-原子创建作用域实验2026-12-14)。

2026-12-14 联合 J1 原 pidfd 身份接管核验：Ramag [PR #72](https://github.com/bruceblink/ramag-platform/pull/72) 的独立原子创建夹具最终专项验收及复验通过，Rebase 合并为 `ebdaf48fa5d41efe035bf2ae2e5f3204b9e6d74f`，受测文件树一致；该实验不触发现行 Desktop CI，上一主线 [CI 49215982960](https://github.com/bruceblink/ramag-platform/actions/runs/49215982960) 四门禁全部成功。本切片新增 Rust 内部 pidfd_identity 校验并接入既有 Owner 取得 pidfd 的路径：验证已有 OwnedFd 的 CLOEXEC，借可信 procfs 原描述符号有界读取 /proc/thread-self/fdinfo（最多 4 KiB），校验 procfs 与普通文件类型、唯一正整数 Pid/NSpid 完整匹配预期 PID、拒绝跨命名空间翻译或缺失/重复/不合法记录，再以原 pidfd 执行非消费 WNOWAIT 证明当前父进程可等待，失败不保留为有效句柄或据此发信号。两个真实可等待子进程互换句柄、普通 fd、非 CLOEXEC、自己的 pidfd、已回收句柄及严格解析用例拒绝，验证不提前消费退出。Sprite Rust 1.100.1：四项新增测试通过、常规库 249 passed / 16 ignored、真实 cgroup 专项三轮 18/18、进程集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志及 diff 通过，无残留测试组；Cargo.lock 不变。仍依赖可信 procfs、匹配 PID 命名空间和独占 Child wait，无法用 fdinfo 建立原始创建来源或证明持续隔离；仅验证既有 pidfd_open 路径，未接入 clone3 生产创建或提供任意 PID/fd 接管接口。J1-A、PAP S4-B 保持开放，未修改 PAP 代码或进入 J1-B/J3/J4。见[原 pidfd 身份接管核验](09-pap-desktop-worker-integration.md#j1-a-原-pidfd-身份接管核验2026-12-14)。

2026-12-14 联合 J1 原子创建原始句柄移交：Ramag [PR #73](https://github.com/bruceblink/ramag-platform/pull/73) 的 [CI 49217841869](https://github.com/bruceblink/ramag-platform/actions/runs/49217841869) 四门禁全部通过，Rebase 合并为 `2a9fdac867b3812894aa2638c5754945469aa69e`，受测树一致；[主线 CI 49219331548](https://github.com/bruceblink/ramag-platform/actions/runs/49219331548) 在候选形成时仍在执行。Owner 内部统一原有 Child 与固定原子创建夹具的 PID 和管道读端表示，原 std Child 仍保持所有权，不改变公开启动接口。仅测试构建提供成功 clone3 原 pidfd 移交，失败核验返回原 OwnedFd；测试子进程只执行固定 raw syscall/C 调用和 _exit，以 close_range 关闭四个预先准备的私有管道端之外的继承 fd，验证 scope fd 已关闭并发送就绪标记，父进程完成授权和成员观察后释放门控。验证固定合成摘要、取消回收和移交失败保留原句柄；不从失败的 clone3 输出槽获取所有权，不按数字 PID 重开 pidfd。最终 Sprite Rust 1.100.1 常规库 249 passed / 18 ignored，真实 cgroup 专项五轮 40/40、既有进程集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过，无残留测试组；Cargo.lock 不变。该固定实验仅证明测试环境中的创建移交、继承描述符关闭和原收集器回收路径，不证明生产 Launcher、可信安装、启动授权原子性、持续隔离或整树回收。J1-A、PAP S4-B 保持开放，不启动 J1-B/J3/J4。见[原子创建原始句柄移交](09-pap-desktop-worker-integration.md#j1-a-原子创建原始句柄移交2026-12-14)。

2026-12-14 联合 J1 启动门控授权复核：Ramag [PR #74](https://github.com/bruceblink/ramag-platform/pull/74) 的 [CI 49219800256](https://github.com/bruceblink/ramag-platform/actions/runs/49219800256) 四门禁全部通过，Rebase 合并为 `3610de2da0ec35d561896ecab7211a16830b8dc5`，与受测树一致；[主线 CI 49222142953](https://github.com/bruceblink/ramag-platform/actions/runs/49222142953) 在候选形成时仍在执行。固定测试启动门控新增就绪后的独立授权复核：重新核验原 pidfd 对应活子进程及保管/成员归属，持有与 revoke 共用的授权互斥锁执行一次非阻塞固定控制字节写入；拒绝关闭门控且不重试，原 Owner 负责实际回收，普通授权检查仍立即释放锁。真实测试独立观察载荷开始标记，覆盖正向、取消、撤销、授权过期、期限耗尽、锁占用、保管失效及失败移交回归；六种门控拒绝不产生开始标记或结果，实际 wait 与空组验收完成。最终 Sprite Rust 1.100.1 常规库 249 passed / 19 ignored、真实 cgroup 专项五轮 45/45、进程集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 均通过，无残留测试作用域；Cargo.lock 不变。该切片仅测试本地固定门控，不增加生产 Launcher 或公开启动接口；撤销与门控写入按同锁排序不等于取消、期限、保管和成员身份的全局原子性，仍不能证明持续隔离、完整树回收或生产授权。J1-A 与 PAP S4-B 保持开放，不提前进入 J1-B/J3/J4。见[启动门控授权复核](09-pap-desktop-worker-integration.md#j1-a-启动门控授权复核2026-12-14)。


2026-12-14 联合 J1 门控释放后的结果拒绝：Ramag [PR #75](https://github.com/bruceblink/ramag-platform/pull/75) [CI 49222934250](https://github.com/bruceblink/ramag-platform/actions/runs/49222934250) 四门禁成功，Rebase 合并为 `49b8fa9cbe3f28ae449a9971917258726c0b562d`，合并树一致；[主线 CI 49225024836](https://github.com/bruceblink/ramag-platform/actions/runs/49225024836) 在新候选验收时仍在执行。新增真实原子夹具专项：门控成功释放且原 pidfd 非消费 wait 观察载荷正常退出后、实际结果收集前，确定性触发撤销、取消、授权过期及执行期限耗尽；四种情况均拒绝结果，独立开始标记证明载荷已执行，原 Owner 实际回收、无保留 Owner、空 cgroup 验收通过。Sprite Rust 1.100.1 常规库 249 passed / 20 ignored、真实 cgroup 专项五轮 50/50、集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 检查通过，Cargo.lock 不变，无残留测试作用域。仅测试既有启动和收集之间的策略变化，不引入生产 Launcher，不宣称持续隔离、完整树回收或任意时序的策略与发布原子性。J1-A/PAP S4-B 保持开放，不修改 PAP 或提前进入 J1-B/J3/J4。见[门控释放后的结果拒绝](09-pap-desktop-worker-integration.md#j1-a-门控释放后的结果拒绝2026-12-14)。

2026-12-14 联合 J1 门控释放后的保管失效：[PR #76](https://github.com/bruceblink/ramag-platform/pull/76) 四门禁通过，Rebase 合并为 `806aacbc86933e681e2f340cac04f88418cc6188`，受测树一致；PAP [PR #73](https://github.com/bruceblink/personal-agent-platform/pull/73) 已合并，新增主线特权证据待确认。新专项在固定子进程正常退出后、实际收集前确定性关闭保管对端，覆盖单独保管失效及同时撤销。两者均拒绝发布、实际回收原 pidfd、无保留 Owner、阻断 fence 并拒绝旧授权和新授权；空 cgroup 不代表恢复保管。Sprite Rust 1.100.1 常规库 249 passed / 21 ignored，真实 cgroup 专项五轮 55/55，集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过。无残留作用域或锁文件变更。仅固定测试，不宣称持续隔离或完整树回收；J1-A/S4-B 保持开放。见[门控释放后的保管失效](09-pap-desktop-worker-integration.md#j1-a-门控释放后的保管失效2026-12-14)。

2026-12-14 联合 J1 运行中保管失效：[PR #77](https://github.com/bruceblink/ramag-platform/pull/77) 已合并且主线 CI 49241881029 四门禁通过；PAP [PR #74](https://github.com/bruceblink/personal-agent-platform/pull/74) 已合并，特权标记待核验。新固定测试在授权门控释放、独立开始标记出现后，原 pidfd 确认子进程仍活着，分别触发单独保管失效及同时撤销，进入原 Owner 回收链；结果拒绝、实际回收、持续阻断和拒绝新旧授权、空 cgroup 均核验。修复测试生命周期和拆分超限文件。Sprite 常规库 249 passed / 22 ignored、真实 cgroup 专项五轮 60/60、集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 均通过，无残留作用域。仅受限固定活子进程测试，不证明完整树回收或持续隔离。见[运行中保管失效与原始进程回收](09-pap-desktop-worker-integration.md#j1-a-运行中保管失效与原始进程回收2026-12-14)。

2026-12-14 联合 J1 活子进程策略拒绝与显式新授权：[PR #78](https://github.com/bruceblink/ramag-platform/pull/78) 四门禁通过并 Rebase 合并为 `eeed7145b19f9fc53c95d13f37d46523bfd6cdbd`，受测树一致；PAP [PR #74](https://github.com/bruceblink/personal-agent-platform/pull/74) 主线三工作流成功，实际特权标记 PAP_NATIVE_SYNTHETIC_PROFILE=PASS。新增固定活子进程回归，在授权门控释放及真实存活观察后分别触发取消、撤销、授权过期、执行期限耗尽；实际回收后原作用域为空且保管有效，显式替代授权使旧授权拒绝，新作用域固定正例成功。保管失效的持续阻断回归保持通过。Sprite 常规库 249 passed / 23 ignored，真实 cgroup 专项五轮 65/65，集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 通过，无残留作用域。仅固定测试，不自动重试、不恢复旧授权、不证明持续隔离、完整树回收或生产 Launcher。见[活子进程策略拒绝与显式新授权](09-pap-desktop-worker-integration.md#j1-a-活子进程策略拒绝与显式新授权2026-12-14)。

2026-12-14 联合 J1 活子进程策略拒绝与残留成员隔离：[PR #79](https://github.com/bruceblink/ramag-platform/pull/79) 四门禁通过并 Rebase 合并为 `10da267c799247a20be6fbafa539d5c0694e0861`，合并树一致；上一主线四门禁通过，PAP PR #74 保持已验收。新专项在原活子进程越过门控后加入独立所有者的成员，分别触发取消、撤销、授权过期及执行期限耗尽；原子进程实际回收，但独立成员仍存活、作用域 populated，结果为 ChildScopeUnconfirmed，原会话拒绝旧/新授权。独立所有者自行清理后作用域为空，原会话仍禁用。保留无残留时显式新授权正例和保管失效负例。Sprite 常规库 249 passed / 24 ignored、真实 cgroup 专项五轮 70/70、集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志、diff 均通过，无残留作用域，Cargo.lock 不变。仅固定测试，不证明完整树回收、持续隔离或生产 Launcher。见[活子进程策略拒绝与残留成员隔离](09-pap-desktop-worker-integration.md#j1-a-活子进程策略拒绝与残留成员隔离2026-12-14)。

2026-12-14 联合 J1 保管校验下的待回收证据持久化：[PR #80](https://github.com/bruceblink/ramag-platform/pull/80) 已 Rebase 合并，主线 CI 49274727438 四项通过；PAP [PR #75](https://github.com/bruceblink/personal-agent-platform/pull/75) 主线 Rust CI 49302251127 五项通过，实际特权标记 PAP_NATIVE_SYNTHETIC_EXEC_FD=PASS。新增 GuardedRecovery 的 record_reap_pending，仅在已确认 claim、实际作用域 populated、保管前后核验下协调追加一次 ReapPending；无 claim、空作用域或重复记录不写入，提交后保管失效不确认并阻断实例。回读鉴别日志与 checkpoint 核验精确历史、revision、epoch 与 ReconcileOutstanding，不生成回收完成记录，不恢复授权或新增进程控制权限。Sprite 常规库 249 passed / 25 ignored，新真实专项五轮 5/5（15 个子场景），原委派调用 14/14、实际保管者退出 1/1（3 个子场景）、集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志与 diff 通过，无残留作用域，Cargo.lock 不变。仅受限恢复观察，不证明完整树回收、持续隔离或生产 Launcher。见[保管校验下的待回收证据持久化](09-pap-desktop-worker-integration.md#j1-a-保管校验下的待回收证据持久化2026-12-14)。

2026-12-13 增量：[PR #53](https://github.com/bruceblink/ramag-platform/pull/53) 四项 PR CI（49094921625）全部通过、Linux 184 项库测试和 3 项集成测试通过，已 Rebase 合并至 `1a1dc25cda0f584449355f7b575f7f8d6c465a3b`，合并树一致。[主线 CI 49096389589](https://github.com/bruceblink/ramag-platform/actions/runs/49096389589) Source、Linux 已成功，Windows/macOS 最终门禁仍待回读。

本轮 J1-A 直接子进程所有权闭环候选：`IsolatedFixturePermit::run_child` 消耗可信本地夹具提供的 fresh Child，内部拥有管道及验证后的 Linux pidfd，只依据实际 wait/EOF 完成许可并发布严格校验后的摘要；移除公开的 finish_reaped/discard_reaped 自声明完成接口。未确认回收时保留 owner 并禁用当前会话，无数字 PID 信号回退；会话 drop 仅尽力清理、不是持久回收。固定探针从自有 O_PATH/CLOEXEC executable FD 进行 self-exec，依赖可信不变 procfs 与镜像内容，不证明生产安装身份。Sprite Linux 185 项库测试、3 项集成测试与 8 场景实际 probe 全部通过；含 pidfd 缺失的测试注入、所有者保留/禁止新授权和实际 wait 后独立 ECHILD 观察。格式/源码/日志/严格 Clippy 通过。尚无生产启动、真实审计、完整后代树/异常父退出回收、不可中断 I/O 强制截止或 macOS/Windows 采样验收；不关闭 J1-A，不启动 J1-B。


2026-12-13 增量：PR #51 的确切合并 main `74489218dcef5b4fc15c976b038f3195f13226f0` [四项主线 CI](https://github.com/bruceblink/ramag-platform/actions/runs/49092946898) 全部成功。PR #52 四项 PR CI（49093611046）全部通过，Linux 独立进程边界集成测试两项、181 项原库测试通过，已 Rebase 合并至 `580c46f2625290e9db94ab46413c0297d99a9c66`；受测候选 `27fe56ae0d45b4330305eabf211d955c1e9598c1` 与合并树完全相同。独立工作树的本地夹具组合已无损移到此 main 基线，#52 主线后置 CI 仍待确认。

J1-A 受控独立执行夹具候选：`LocalSummarySession::admit_isolated_fixture` 在原准入、共享单并发和短期授权下产生不透明、单次使用的 in-process permit；持有采样槽位，执行中检查授权/撤销/取消/期限。可信夹具拥有固定 self-exec 子进程，确认回收后才完成 permit；严格解析有界摘要结果，拒绝额外/重复/缺失字段、数组、错误可用性和越界值；放弃未完成 permit 会永久禁用该会话。Sprite Linux 184 项库测试、3 项集成测试及 8 个实际探针场景通过（含在途撤销/直接回收）；格式、源码/日志规范及严格 Clippy 通过。这仅是可信本地 fixture 的接口，不是可独立验证的回收证明或生产 Agent 权限，仍须证明安装身份、整树回收和实际生产安全/审计，未关闭 J1-A。


2026-12-13 增量：PR #51 已验收合并，候选 `e3fb113849da3b3a380702bc7f27f19ae20b4421` 的 [CI 49091790822](https://github.com/bruceblink/ramag-platform/actions/runs/49091790822) 四作业通过，Linux 181 项测试通过；合并 main `74489218dcef5b4fc15c976b038f3195f13226f0` 文件树与候选完全相同，[主线 CI](https://github.com/bruceblink/ramag-platform/actions/runs/49092946898) 尚待最终回读。系统调用对照、合成回收证据见 PR #51 [范围核查](https://github.com/bruceblink/ramag-platform/pull/51#issuecomment-7669664292) 与[回收实验](https://github.com/bruceblink/ramag-platform/pull/51#issuecomment-7669681302)。不把同步准入认作硬取消。

本轮 J1-A 独立子进程探针候选：仅固定 self-exec 模式，父进程独占 Child、非阻塞有界 stdout、拒绝 stderr，须成功退出和两流 EOF 才发布，取消/截止/超量/失败关闭管道、尝试终止并实际 wait；未回收显式失败，不声称完成。实际 Linux probe 七场景通过，新增两项 Linux 集成测试与原 181 项系统监控测试通过；fmt、源码/日志规范、严格 Clippy 通过。生产 worker 的可信身份/装配、授权到子进程的绑定、整树回收、不可中断 I/O 及其他平台未验收。不开放真实 Agent，不关闭 J1-A 或启动 J1-B。见[集成设计](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)。


2026-12-13 增量：PR #50 已合并，受测 main `f63b06cc5cbd10d41acb6bb81669327a60b5a497` 的 [Desktop CI 49089338542](https://github.com/bruceblink/ramag-platform/actions/runs/49089338542) 四作业全部通过，Linux 系统监控 172 项测试及新增四项摘要回归全部通过。关闭 Linux 同步采样源子切片，不关闭完整 J1-A。

本轮 J1-A 受控本地准入候选：使用 Linux-only `LocalSummarySession` 组合已有摘要源。显式可信本地 fixture 签发不序列化的短期授权，默认拒绝；固定能力 ID、整数版本、资源和非零代次，严格 JSON 对象与空参数，输入 8 KiB、结果 64 KiB、单并发无队列、5 秒单调期限检查，授权最长 60 秒为本轮候选值。启动前拒绝、撤销和取消/过期后丢弃迟到结果；丢弃观测不作为下一次 CPU 基线。同步读不能抢占，执行中取消须等读返回后才拒绝结果；不承诺 5 秒硬终止，不注册 Agent/Worker、不启动 J1-B。Sprite Linux stable 1.100.1：格式、源码/日志规范、严格 Clippy、无 GPUI 依赖树、系统监控 181 项测试全部通过，新增九项准入/边界回归含实际双线程竞争；显式本地探针两份摘要（含换行 382 字节）与撤销拒绝成功。待适用 CI、系统调用追踪及真正有界执行和回收；Windows/macOS 实际采样、本地生产授权/审计仍未验收。技术边界见[集成设计](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)。


2026-12-13 J1-A 首个 Linux 采样源子切片：基于 0.11.0 发布后的 main `7539c2d924be6a9aea2ec3e0140122c7550e541e`，在 `ramag-infra-system` 内增加独立、有界 CPU/内存摘要采样器，复用 CPU 差值公式，不调用完整 HostCollector 或 SamplingService、不启动后台线程、不接触正常用户存储。Linux Sprite stable 1.100.1：Rustfmt、源码尺寸、日志规范、严格 Clippy 和 crate 全量测试（172 项通过、0 失败、0 忽略）已通过；独立依赖树无 GPUI，显式 Linux probe 实际采集两份摘要（CPU 首次 WarmingUp、后续 Available，内存用量与总量为有效字节数），最终序列化含换行 367 字节，低于候选 64 KiB 输出上限。该证据不代表 Windows/macOS 采集、真实系统调用追踪、能力授权、完整输入/输出预算、并发、截止时间或取消回收通过。J1-A 不关闭，不注册 Agent 能力，不开始 J1-B；后续先建立本地授权/执行预算与实际回收边界。见[集成设计第 6.1 节](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)。


2026-12-13 本轮协同分工：所有者要求两个项目由子代理并行开发。每个仓库只安排一个实现者，主会话负责依赖核对与结果审查，不同时修改实现者负责的文件。

- Ramag 已核对 J0 关闭记录并明确 J1-A、J1-B 的验收方法。0.11.0 正式发布、PR #49 合并后，按[原型验收要求](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)先实施 J1-A。分别核对实际采集权限和返回字段。
- PAP：独立推进 S4-B 可信 Linux Launcher 的清洁启动、固定进程归属和继承文件描述符构造；按 PAP 现行计划验收，不等待 Ramag 发版。后续联合执行仍按 J4 前置条件开展。
- 两边均在 Windows 工作区编辑和执行常规开发检查，使用 PowerShell 与 stable MSVC；在执行 Cargo 前初始化 MSVC/CMake 环境并核验 `rustup run stable rustc -Vv`。WSL 仅用于 Docker 或 Linux namespace 等特定测试环境，不作为常规开发环境。真实窗口、Windows 构建、WSL 专项测试分别记录。
- 每个实现切片先确定范围、验收命令和回滚边界，再实现；验收通过后独立提交并推送。常规开发不监测 GitHub CI。Tag、Release 和合并需有单独授权。

本轮通过 `git merge-base --is-ancestor` 和 `git show` 核对双方主线中的 J0 记录，检查 J1 依赖、能力名称、文档链接和 `git diff --check`。回滚时仅撤销本轮对齐内容。

`RAMAG-UPDATE-001` 的更新实现已随 `v0.9.0` 发布；页面反馈修复已随 `v0.9.1` 正式发布。
本轮开发以提交 `543fe13d` 为起点；`v0.9.2` 标签已推送，发布包从标签提交 `37ae32b5` 构建，
最新正式版本为 `v0.11.0`。发布工作流结果和核验范围见[第 4.7 节](#47-发布维护)。
更新条件和缓存限制见[更新检测与下载](06-desktop-release.md#更新检测与下载)。

按下表顺序选择独立切片。顺序表示优先级，不表示所有任务必须串行。
每项先确认环境和现有证据，再实施、验证并记录结果。缺少某项前提时，记录阻塞原因，
继续处理不依赖该前提的任务；不以其他证据代替。新出现的明确缺陷可单独调整优先级。

2026-12-24 PAP 联合状态同步：PAP main `bbe6b72678ee89247fdfe3e3a50cccadcefef5cd` 的真实特权探针发现 Codex v0.167.0 有效 `configWarning` 带可选 `emittedAtMs`；PAP main `fdc4c5e2b825d23fe6c517170ed7c875485b111f` 已适配该时间戳与受限告警，但 EOF drain 发现额外协议帧。后续 main `9c5022a62a4aace54211e79a36dd1be3b60b6e61` 将最多四条 schema 合法告警的容忍范围延伸至有界 EOF drain；Rust CI #156 的三平台常规检查和协议 job 成功，特权 job [159287892756](https://github.com/bruceblink/personal-agent-platform/actions/runs/51540469170/job/159287892756) 再次到达 `LAUNCH_PASS`，但拒绝一条不符合受限告警校验的启动通知，method 尚未知。最新主线修复 `8ed7264d24b168a3da8435c9b4d41702be47803f` 增加仅记录 kind/method/拒绝原因/字段名的有界诊断，并对齐 schema 的 summary 字符串要求；本地全工作区与 191 项特性检查通过，新的主线 CI 待跑。该真实启动验收尚未完整通过，不关闭 PAP S4-B 或 Ramag J1-A。

| 顺序 | 任务 | 状态与依赖 |
|---|---|---|
| 当前优先 | 联合 J1-A：`RAMAG-J1` 无 GUI 只读原型 | PAP PR #76 拒绝回收子切片和 main-only 无账户 App Server 启动 smoke（main `61d0486` / Rust CI #51544657306）已按受限范围验收；其后 main `b729b4d` 的 Rust CI #159 验收退出后网络拓扑时点复核；main `22688f2` 增加 feature-only 错误 gate 拒绝与 helper 回收场景，main `6c6caf2` 将特权脚本总预算有界调整至 420 秒后 [Rust CI #51558039974](https://github.com/bruceblink/personal-agent-platform/actions/runs/51558039974) 五项通过；特权 job [159346043484](https://github.com/bruceblink/personal-agent-platform/actions/runs/51558039974/job/159346043484) 验证 `wrong_gate_rejected=true`、双流 EOF、helper 实际回收及 `codex_exec=false`，并保留正常启动验收，PAP S4-B 整体仍为独立前置；Ramag macOS `MacOsSummarySampler` 子切片已由 Desktop CI #51508238443 四项成功验收。双方可并行完成各自不依赖 J4 的安全切片；Ramag J1-A 的证据/退出边界矩阵已同步至[集成设计第 6.1 节](09-pap-desktop-worker-integration.md#61-j1-独立验收方法)（main `91128363`）；其后 Ramag main `3a61502a0062e8b10b8488ecba952992d5202db0` 的固定密封 Worker 字节身份专项本地 1/1、系统库 254 passed / 82 ignored、边界集成 4/4，[Desktop CI #51563172631](https://github.com/bruceblink/ramag-platform/actions/runs/51563172631) 四项成功；该夹具仅证明实际执行的固定 example 字节与 sealed digest 一致，不证明生产安装/发布身份或真实 reaper。仍缺生产可信安装身份、版本轮换、持续资源保管、完整后代回收和真实取消回收。下一步先明确本地 Worker 信任根与版本来源/更新轮换、首发平台安装与启动身份策略，以及唯一 owner/guardian 的生命周期和故障契约，再制定实际安装身份与原句柄移交、生产回收验收；这些门禁完成前不开始 J1-B |
| 9 | `RAMAG-UI-PLUGIN-CATALOG-TRUST-001` 签名目录设置页接入 | 代码已合并，CI 和 Linux/macOS 回归通过；隔离 HTTPS 流程及真实 Windows 设置窗口仍未验收 |
| 10 | `RAMAG-UI-CONSISTENCY-001` 全工具布局与视觉统一 | 进行中；共享外壳、主题、首页和代表页面已迁移。KRC-3 消费者组分页真实数据回读、KRC-4 移除 Registry/Connect 端点后的真实窗口回归，以及 KRC-5 全工具原生视觉/辅助功能验收仍未完成，范围见第 4.48 节及 Kafka 队列 |
| 条件等待 | `RAMAG-UI-001AC-2` 发布构建性能验收 | 保留现有 Windows `input/draw/present p95` 和空闲证据；点击到可见反馈仍需显示合成器时间或高帧率同步录像。动画保持重排 `180ms`、加载 `160ms` |
| 条件等待 | `RAMAG-PLATFORM-001` 跨平台补验 | 先完成 `RAMAG-STORE-001`，再运行凭据测试。保留 WSL 编译和 CI 入口；Linux/macOS 退出重启回读、缺少密钥错误、独立测试账户和真实窗口证据仍未取得 |
| 持续 | `RAMAG-RELEASE-001` 平台与发布维护 | `v0.11.0` 已正式发布。后续发布按第 4.7 节核对目标提交、三平台打包、标签保护和公开 Release |
| 联合 J2 | `RAMAG-J2` 能力门面、CLI 与 MCP | J1 验收后，能力描述、结构化错误、只读 CLI JSON、MCP stdio、本地授权与审计；GUI/CLI/MCP 同语义。正常用户存储先证明唯一 Runtime 所有者、本地 IPC 身份/ACL、回读和恢复；对齐 PAP Phase 2 Provider 合同 |
| 联合 J3 | `RAMAG-J3` 审批、持久化与协议合同 | J2 验收后，实现本地审批绑定、去重、租约/状态、outbox 和未知结果；与 PAP Phase 3 制定 Schema/规范化/摘要/状态/错误向量，J4 接入前冻结并通过双端合同测试；拒绝重复、过期、撤销、错资源与出站越权 |
| 联合 J4 | `RAMAG-J4` PAP Desktop Worker | J3 与 PAP Phase 1–3/Phase 4 Worker 安全前置及双端合同测试通过后，隔离节点 mTLS 配对、ramag.system.get_metrics 与 ramag.git.status 端到端、租约、ACK、断线、重启、取消及实际回收、出站拒绝；不连接真实用户设备或开放写入 |
| 联合 J5 | `RAMAG-J5` Computer Use | J4 及 PAP Phase 5 安全合同满足后实施受控桌面适配，优先结构化接口、独立平台验收，接管/锁屏/撤销后不得输入；保留 PAP 隔离浏览器及隔离 Windows 合成 Office 闭环 |
| 联合 J6 | `RAMAG-J6` 人机协作工作台 | J5 前置及实际可用能力满足后，专业 GUI、本地审批、执行历史与接管，不复制 PAP 全局管理 |
| 联合 J7 | `RAMAG-J7` 产品化 | 对齐 PAP Phase 7，独立安装/发布/升级/回滚与兼容矩阵；联合验收以双方固定 SHA、协议版本、实际正负向证据、未验证项及回滚为准 |

联合顺序见 [PAP ADR 0009](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/adr/0009-ramag-desktop-worker-integration.md)。J1 的验收方法见[集成设计第 6 节](09-pap-desktop-worker-integration.md#6-阶段对齐与验收)。PAP 可独立推进 Phase 1，J4 联调须满足双方前置条件。

上表是唯一执行队列；第 4.8 节保留七个审查修复切片的范围和结果，第 4.44 和 4.47 节定义插件补验及接入范围，第 4.48 节定义功能验收后的 UI 统一阶段。
联合 J1-A 的 Worker 信任、Linux 首期范围及 custodian/guardian 生命周期待所有者评审；当前仅为未冻结建议，见[集成设计的 owner-review 提案](09-pap-desktop-worker-integration.md#j1-a-worker-信任与保管-owner-review-提案未冻结)。PAP S4-B 对应的 [App Server 启动与身份前置](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/PHASE-1-S4-B-APP-SERVER-LAUNCH-PREFLIGHT.md) 和[当前合同冻结要求](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/DEVELOPMENT_PLAN.md#13-当前执行队列与文档职责)仍须由各自所有者确认；决策冻结前不实施生产 Launcher/自动接管或 J1-B。
已完成任务的历史结果继续保留在第 3 节和下文记录中，不再占用当前队列。
本轮按独立切片实施、验收、提交并推送；完成一个切片后再开始下一个。
性能和平台任务在条件满足后继续，release 按触发条件启动。
每个结果只覆盖实际执行的平台、驱动和步骤；缺少设备、账号、服务或窗口证据的项目保持未完成。

### 4.1 原生 UI 测量方法

现有 `ui-profiling` 特性位于 `ramag-ui` 和 `ramag-bin`，运行时显式设置
`RAMAG_UI_PROFILE=1` 才启动。采样最长 `120s`，每 `250ms` 汇总一次，
原始事件最多记录 `10,000` 条。正常构建和正常启动不启用采样，不为采样主动请求重绘。
缺失指标保留缺失状态，不能填零。

当前 `profiling.rs` 记录输入、draw、present 的耗时与各自 p95，但日志中的输入事件没有窗口 ID，
也没有足够的事件时间信息证明某次输入与哪一帧、哪一次实际显示对应。现有 `present` 指平台提交，
不是显示合成器呈现。缺失窗口归属或时间时不得推断关联。

2026-11-01 已按 [Cargo.lock](../Cargo.lock) 中的 `gpui-kit 0.7.3`、`gpui-pre 0.3.9`
和 `gpui-pre-windows 0.3.9` 静态核对依赖源码：

| 数据来源 | 可取得的信息 | 仍缺少的信息 |
|---|---|---|
| `journal::InputTiming` | 输入种类、开始与结束时间、是否触发失效重绘 | 原始输入事件没有窗口 ID 或帧 ID |
| `FrameTiming` | 窗口 ID、绘制开始与结束时间；可选的首次失效及帧请求时间 | 没有屏幕实际显示时间 |
| `PresentTiming` | 窗口 ID、平台提交开始与结束时间 | 没有单次输入 ID 或实际显示时间 |
| `IntervalBoundary::Presented` | 直接包含对应的绘制与提交记录，可保留这组已知关系 | 不能由此补出缺失的输入窗口归属 |
| `Window::input_latency_snapshot()` | 单窗口输入到提交的聚合直方图、每帧输入数和绘制期间丢弃的输入数 | 不能还原每次输入的原始时间关系，也不表示可见反馈 |

Windows 路径在 `Window::present` 中记录 `platform_window.draw` 调用前后的时间；
DirectX 渲染器调用交换链的 `Present` 后返回。上述公开记录没有提供显示合成器的呈现时间。
此结论来自源码核查，不是性能实测；Linux/macOS 平台路径尚未在本轮核查。

`RAMAG-UI-001AC-1` 接下来只补充能够真实取得的时间及已知绘制/提交关系；
输入窗口标识取得不到时明确记为缺失，不能按时间接近推断关联。
记录事件总数、原始记录数量、丢失及耗时样本丢弃数，不把前 `10,000` 条样本冒充全部事件。
当前提前退出仅关闭采样开关，没有输出最终汇总；后续切片需补齐提前退出结果。
默认功能和正常动画保持不变，不在本任务中修改 GPUI 依赖或推断实际显示时间。

完成条件：记录可用字段和限制；可关联的同窗口事件能够回读时序，跨窗口、乱序、溢出、
无样本和提前退出分别得到明确结果。若平台不提供必要信息，完成字段核查后说明缺口，
`RAMAG-UI-001AC-2` 的对应性能条件继续保持未完成。
涉及代码时运行 `cargo test --locked -p ramag-ui --features ui-profiling --lib profiling::tests -- --test-threads=1`，
并执行第 6 节的适用检查。回滚只涉及采样模块、可选特性入口、对应测试和计划记录。

2026-11-04 已完成本项实现。`crates/ramag-ui/src/profiling.rs` 现在记录采样器起点后的真实微秒时间、
绘制与平台提交的窗口标识和时间关系，并在 `ui_profiling_complete` 中记录停止原因、采样数量、
同窗口或跨窗口关系、时间乱序、时间戳早于采样起点、日志环溢出和输入窗口标识缺失。
应用退出回调会输出提前退出结果；重复完成请求只保留一条最终记录。Windows 本地定向测试
`profiling::tests` 共 6 项通过，格式检查和 `git diff --check` 通过。该切片没有改变默认渲染、动画或布局，
真实窗口验收不适用；发布构建性能条件仍未完成。

### 4.2 大字段性能复核

`DB-UX-006B-R` 复核 2026-10-27 的 PostgreSQL Debug 窗口结果。当时，`SELECT repeat('x',1048577)` 的网格截断和
当前字段查看已通过功能验收。查看器打开后工作集抽样均值增加约 `40.42 MiB`，
关闭后仍高于查询前约 `37.84 MiB`；关闭时曾短暂显示“未响应”，约 `2s` 后恢复。
这些抽样没有证明峰值、回收速度或持续泄漏。

2026-11-05 在 Windows Debug 真实窗口复核中重现了同一风险：`SELECT repeat('x',1048577)` 的结果查看器约两秒后才显示内容，
关闭操作期间窗口进入“未响应”。已将只读预览上限调整为 `256 KiB`，并让超过 `64 KiB` 的预览跳过 Markdown 解析，
复制按钮仍读取当前单值。`ramag-tool-dbclient` 的 376 项单元与渲染测试、严格 Clippy 和 Debug 构建通过。

同日修复后使用 WSL Docker 中的 PostgreSQL 测试库，在 Windows Debug 真实窗口完成三轮打开/关闭复核。
每轮都显示 `1,048,577 bytes` 和“仅显示前 256 KiB”，关闭后回到结果网格；第二、三轮关闭耗时分别约 `204 ms` 和 `196 ms`，
第三轮从打开菜单到查看器可见约 `808 ms`。复核后的进程保持 `Responding=True`，工作集为 `189,976,576` 字节，
Private Bytes 为 `173,277,184` 字节。该内存值是关闭后的单点采样，不能证明峰值或持续泄漏；本项只据此确认操作可恢复，
不把单点内存值当作回收或泄漏结论。

复核只使用本机测试库的只读表达式和隔离配置。记录重复打开/关闭、恢复时间、工作集和私有字节。
不向系统剪贴板复制样例，不改业务数据。只有复现出具体问题后，才修改对应查看器或数据路径。
通过条件是结果有界、操作可恢复、测量可复现；未解决的响应停顿继续明确列出。
涉及代码时运行 `cargo test --locked -p ramag-tool-dbclient --lib -- --test-threads=1`，
并执行第 6 节的适用检查。回滚只涉及字段查看器、对应测试和记录；不改用户数据或测试服务卷。

### 4.3 数据库真实窗口验收

完整区域定义保留在 [UI 规范的数据库矩阵](04-ui-acceptance-standard.md#4-数据库工作区功能验收)。
先核对已有证据，补验时不重复计入已经通过的查询取消和规模测试。

- `DB-RED-01..04`：连接切换、SQLite 表/视图/元数据、MongoDB/Redis 专用对象行为，以及 PostgreSQL/MySQL Server Objects 和 Virtual views 的只读操作已有真实窗口证据；PostgreSQL、MySQL 和 SQLite 对象树搜索、收藏、仅收藏筛选和最近访问筛选已在重启前后复核。PostgreSQL、MySQL、MongoDB 和 Redis 刷新失败保留旧树已有真实窗口证据，MySQL 权限受限 Server Objects 和 PostgreSQL 受限角色的 public 空状态、Server Objects 可读边界及直接权限拒绝已有真实窗口证据，Redis 最终连接失败提示已补验。SQLite Virtual views 明确显示本地驱动不支持，未计为失败。
- `DB-RED-05` / `DB-UX-003`：补排序、筛选后的页码和上下文、NULL/二进制/长字段区分、查看/复制/导出；PostgreSQL、MySQL、MongoDB 和 SQLite 的排序/筛选/分页记录已补齐对应范围，已有列宽、滚动和分页记录继续有效。
- `DB-RED-06` / `DB-UX-004B-3B`：失败查询草稿保留和恢复，SQLite 手动事务提交/回滚读回，以及行内 DELETE、批量 DELETE、INSERT 的失效连接反馈均已有真实窗口证据。SQLite 活动事务期间跳过连接池失效和重复读重试，避免在 Tokio 外释放 `PoolConnection`；原生 UPDATE 已通过，其他路径的 Headless GPUI 结果不能替代窗口操作。
- `DB-RED-07` / `DB-UX-005A..F`：DDL 查看/复制/刷新、稳定键结构差异、迁移指纹/阶段摘要、执行和目标元数据回读，以及 EXPLAIN ANALYZE 风险提示均已有真实窗口证据。代码、headless 和 Docker 回放结果仍按原范围有效。
- 首帧、滚动、标签切换和长期内存的可复现测量仍按性能标准检查；窗口截图不证明发布性能达标。

MySQL/PostgreSQL 按各自方言验证；MongoDB 不使用 SQL 事务语义，Redis 不伪造 Schema 或列。
不支持的动作显示原因，不用空结果表示成功。

`A-UI-REAL-1` 先验连接、对象树、查询、筛选、排序、滚动、详情和导出。
`A-UI-REAL-2` 在连接与回读路径可用后，验隔离表的事务、失败后的草稿保留、DDL、差异与迁移回读；
不要求所有只读补验项先关闭。
每项分别记录驱动、镜像版本、端口、测试对象、窗口操作、结果和清理；不能操作业务库。
仅补验不改代码时，Rust 测试不适用；有修复时执行 `ramag-tool-dbclient` 目标测试和第 6 节的适用检查。
清理只限本次创建的测试对象，保留既有容器和数据卷。任何未覆盖的矩阵项继续标为未完成。

2026-11-05 使用 WSL `Ubuntu-24.04` 中的 Docker PostgreSQL `17-alpine`（Windows 端口 `15432`）
在新 Debug 构建真实窗口复核 `public.bulk_records`。打开表后显示 `100,000` 行；输入
`status = 'active'` 并按 Enter 后显示 `33,333` 行；点击 `amount` 列头后排序生效，滚动和下一页
保持结果上下文，页码显示 `101-200 of 33333`；右键 `body` 单元格可打开详情并显示 Unicode 文本。
复核还发现并修复了一个状态不一致：筛选结果上点击“运行”后，旧版本会恢复 `100,000` 行但继续显示
WHERE 条件。修复后同一操作会清空 WHERE 输入并恢复 `100,000` 行，真实窗口和 `ResultPanel` 回归测试结果一致。
同日选中 3 行并选择 CSV，保存到隔离路径
`.ramag/ui-acceptance/2026-11-05/exports/bulk-selected.csv`；文件回读为 4 行、933 字节，
包含表头和 3 行数据，中文、JSON 字段和 CSV 转义均保留。JSONL 菜单可见但未单独选择和回读，
因此只关闭 CSV 导出子项，不能据此关闭完整驱动矩阵。

2026-11-05 在真实窗口完成 `A-UI-REAL-2` 的 PostgreSQL 事务切片。环境为 WSL
`Ubuntu-24.04` 的 Docker `postgres:17-alpine`，因 `keystone-persistent-postgres` 持续占用
`15432`，本次隔离测试使用 Windows 端口 `25432`；MySQL、Redis、MongoDB 同步使用
`23306`、`26379`、`27028`。测试卷为本项目专用卷，重建后由 `scripts/db-test/db-test.sh seed`
播种并通过数据量核对。WSL 使用前台 keepalive 保持 `dockerd` 运行，避免 WSL 空闲退出并停止
测试容器；未修改应用源码。

在 `public.type_matrix` 的 `id = 1` 行执行以下窗口操作：

1. 开始手动事务，把 `nullable_value` 从 `NULL` 更新为 `ui-tx-commit`；查询回读到该值，
   点击“提交”，再次查询仍为 `ui-tx-commit`。
2. 开始第二个手动事务，把同一字段更新为 `ui-tx-rollback`；事务内查询回读到该值，
   点击“回滚”，重新查询恢复为已提交的 `ui-tx-commit`。
3. 开始清理事务，把字段恢复为 `NULL` 并提交；最终查询显示 `NULL`。连接状态保持“已连接”，
   虚拟视图刷新成功并显示只读会话快照。

本切片通过条件已满足：事务状态提示、受影响行数、提交后回读、回滚后回读和清理结果均在真实
窗口中观察到。`A-UI-REAL-2` 继续保持进行中，后续补验 MySQL、DDL、差异和迁移回读；本次
仅补验且未改源码，Rust 测试不适用。

2026-11-05 完成数据库只读文本选择修复。DDL 预览改用可选择的 `TextView` SQL 代码块，保留
现有语法高亮和横向滚动；结果表列名改用单行可选择文本。列标题的普通点击仍执行排序，拖选
文本时会跳过排序事件。Windows Debug 真实窗口打开 `public.api_keys` 后，DDL 内容可见，列名
拖选后使用 Ctrl+C 并粘贴到条件框，观察到列标题字符进入输入框。共享 UI 的拖选复制测试、
数据库客户端 379 项单元与渲染测试、严格 Clippy 和 Debug 构建均通过。该记录只覆盖只读文本
选择交互，不关闭 MySQL、差异和迁移回读项。

2026-11-06 继续修复数据库只读标题的选择交互。DDL 弹框标题
`ramag_test.type_matrix` 改用单行可选择文本；移除弹框级鼠标按下拦截，保留左侧专用拖动手柄，
因此标题拖选不会移动弹框，弹框仍可拖动。结果表把列名和类型合并为同一段可选择标题，
例如 `id bigint unsigned`；普通点击仍执行排序。Windows Debug 真实窗口中，DDL 标题拖选后
使用 Ctrl+C 粘贴到过滤列输入框得到 `ramag_test.type_matrix`，DDL 代码双击选择
`CREATE` 后可复制；结果表头拖选后得到 `id bigint unsigned`。本次没有读取或改动系统剪贴板历史，
只使用应用内过滤列输入框回读剪贴板内容。`cargo fmt --all`、`cargo test -p ramag-tool-dbclient
--lib`（379 项）和 Windows Debug 构建通过；随后完成 Windows MSVC release 构建。

2026-11-06 使用 Windows MSVC Debug 构建补验 SQLite 本地文件流程。临时数据库文件包含
`acceptance_records` 表、中文和 JSON 文本、BLOB 列、索引、触发器，以及只读视图
`acceptance_recent`。连接表单测试显示“连接成功”；真实窗口的对象树显示 `main` 下 1 张表和 1 个
视图，展开表后可见 6 列、1 个索引和 1 个触发器。打开表显示 3 行，条件 `amount >= 10` 执行后保留
2 行；打开 `acceptance_recent` 显示 2 行只读结果；DDL 视图显示 `CREATE TABLE` 定义。选中 1 行并
选择 JSONL 导出，保存到本轮临时目录后回读为 155 字节、1 条可解析记录，中文标题、JSON 文本、数值、
时间和 `note` 字段均存在。SQLite 的 Virtual views 刷新显示“功能尚未实现”，符合本地文件驱动的能力边界，
不记录为失败。临时 Debug 进程、数据库、隔离配置和导出文件已清理；本次只补验且未改源码，Rust 测试不适用。

2026-11-06 使用 Windows MSVC Debug 构建补验 SQLite 对象树导航。隔离数据库包含
`alpha_records`、`beta_records` 两张表和 `alpha_recent` 视图；真实窗口搜索 `alpha` 后只显示匹配的
表和视图，选择“收藏”后表行显示星标，切换“仅收藏”后只保留 `alpha_records`。打开该表显示 2 行，
切换“最近访问”后显示该表。关闭并重新打开同一隔离配置的 Debug 进程，收藏星标和“最近访问”筛选
仍保留。SQLite Virtual views 显示本地驱动不支持，符合已记录的能力边界。临时 Debug 进程、数据库和
隔离配置已清理；本次只补验且未改源码，Rust 测试不适用。该记录关闭 SQLite 驱动的 `DB-RED-02`
搜索、收藏、最近访问和重启保存子项。

同日使用 Windows MSVC Debug 构建和隔离 SQLite 文件补验查询结果矩阵。数据库文件为
`.ramag/ui-acceptance/sqlite-query-20261106/data/sqlite_query.sqlite3`，包含 `query_records` 表的
205 行和 `query_records_recent` 只读视图；连接测试显示“连接成功”。打开表后第一页显示
`1-100 of 205`，下一页显示 `101-200 of 205`，末页显示 `201-205 of 205`。点击 `sort_value` 列头后
工具栏显示 `ORDER BY sort_value ASC`，首行变为 `id=205`、`sort_value=1`；运行当前查询后输入
`amount >= 10`，结果收敛为 `1-84 of 84`。列过滤输入 `id,label` 后网格只保留 `id` 和 `label` 两列，
行过滤结果仍为 84 行，连接状态全程为“已连接”。SQLite 的 Virtual views 继续显示“功能尚未实现”，
符合本地文件驱动的能力边界；本次没有执行写入。停止隔离应用后回读 SQLite 文件仍为 `rows=205`，
只读视图仍存在。本次关闭 SQLite `DB-RED-05` 的排序、行过滤、列过滤和多页分页子项；本次只更新
验收记录，Rust 测试不适用。

同日继续使用 WSL `Ubuntu-24.04` Docker MySQL `8.4`（Windows 端口 `23306`）补验查询结果矩阵。
在 `ramag_test` 创建临时表 `ui_acceptance_query_20261106` 并插入 205 行；Windows MSVC Debug
真实窗口打开该表后，第一页显示 `1-100 of 205`，下一页显示 `101-200 of 205`，末页显示
`201-205 of 205`。点击 `sort_value` 列头后工具栏显示 `ORDER BY sort_value DESC`，首行变为
`id=1`、`sort_value=205`；输入 `amount >= 10` 后结果显示 `1-84 of 84`，列过滤输入 `id,label`
后网格只保留两列且仍为 84 行。连接状态全程为“已连接”，本次没有执行写入；验收结束后删除临时表，
MySQL 回读 `remaining=0`，容器保持 healthy。本次关闭 MySQL `DB-RED-05` 的排序、行过滤、列过滤
和多页分页子项；本次只更新验收记录，Rust 测试不适用。

同日继续使用该隔离 SQLite 文件补验手动事务。第一次 Windows MSVC Debug 真实窗口验收在后台列元数据
读取超时后触发了 `sqlx` 的 Tokio 上下文 panic；日志确认 SQLite 单连接池被手动事务占用，重试路径在
UI 执行器中清理事务句柄是具体原因。提交 `1aacf006` 增加活动事务检测：连接池失效和事务清理在活动
事务期间跳过，读操作也不再重复重试；`prefetch_columns_for_used_tables` 在手动事务期间直接跳过。
共享事务层和 SQLite 驱动回归测试、应用层 `284` 项单元测试、严格 Clippy、Windows Debug 构建均通过。
随后在同一真实窗口中把 `amount` 从 `42` 改为 `43` 并提交，重新打开表读回 `43`；第二个手动事务把值
改为 `42`，应用修改后回滚，重新打开表仍读回已提交值 `43`。窗口和连接全程保持可用，最终日志没有
新的 `application_panic` 或事务期间的池失效重试。验收结束后停止进程并将隔离文件恢复为 `amount=42`、
`rows=205`；该切片关闭 SQLite 手动事务提交、回滚和活动事务重试保护子项。

同日继续在 WSL `Ubuntu-24.04` 的 Docker `postgres:17-alpine`（Windows 端口 `25432`）中补验
PostgreSQL JSONL 导出。WSL 保持前台 `sleep infinity` 进程，确保 Docker 服务和本地端口转发在真实窗口操作期间持续运行；
四个数据库测试容器均为 healthy。使用 `sslmode=disable` 连接 `ramag_test` 的 `public.type_matrix`，
选中全部 3 行并选择 JSONL，保存到本轮临时目录后回读为 `3062` 字节和 3 条可解析记录。记录包含
中文、JSON/JSONB、NULL、数组、时间、UUID、XML、bytea 和 PostgreSQL 数值边界；三条记录的 `id` 为
`1`、`2`、`3`。临时 Debug 进程、隔离配置和导出文件已清理；该切片关闭 PostgreSQL JSONL 选中行导出子项，
本次只补验且未改源码，Rust 测试不适用。

2026-11-06 在同一套 WSL `Ubuntu-24.04` Docker PostgreSQL `17-alpine`（Windows 端口 `25432`）中补验
对象树导航状态。真实窗口搜索 `type_matrix` 后只显示匹配表；清除搜索后选择“收藏”，表行显示星标；
切换“仅收藏”后只保留该表，再切换“最近访问”后显示该表。关闭并重新打开同一隔离配置的 Debug 进程，
收藏星标和“最近访问”筛选结果仍保留。临时 Debug 进程、隔离配置和测试数据目录已清理；本次只补验且未改源码，
Rust 测试不适用。该记录关闭 PostgreSQL 驱动的 `DB-RED-02` 搜索、收藏、最近访问和重启保存子项，
其他驱动仍按矩阵分别记录。

同日使用 WSL `Ubuntu-24.04` Docker MySQL `8.4`（Windows 端口 `23306`）补验对象树导航状态。
真实窗口搜索 `type_matrix` 后只显示匹配表；清除搜索后选择“收藏”，表行显示星标；切换“仅收藏”
后只保留该表。打开表显示 3 行数据，再切换“最近访问”后显示该表。关闭并重新打开同一隔离配置的
Debug 进程，收藏星标和“最近访问”筛选结果仍保留。临时 Debug 进程、隔离配置和测试数据目录已清理；
本次只补验且未改源码，Rust 测试不适用。该记录关闭 MySQL 驱动的 `DB-RED-02` 搜索、收藏、最近访问
和重启保存子项，其他驱动仍按矩阵分别记录。

2026-11-06 在同一套 WSL `Ubuntu-24.04` Docker MySQL `8.4` 测试服务中完成 MySQL 的写入与迁移补验。
服务使用 Windows 端口 `23306`，数据库为 `ramag_test`，连接用户为 `ramag`；操作对象为
`ramag_test.type_matrix`，执行后保持连接状态为“已连接”。事务步骤为：将 `id = 1` 的
`nullable_value` 更新为 `ui-mysql-commit` 并提交，提交后查询仍返回该值；再次更新为
`ui-mysql-rollback`，事务内查询返回临时值，回滚后查询恢复为 `ui-mysql-commit`；最后将字段
恢复为 `NULL` 并提交，最终查询返回 `NULL`。

同一窗口打开 DDL 只读视图，看到 `CREATE TABLE` 定义；点击复制显示“复制成功”，点击刷新后
定义仍可见。随后在表树中对 `type_matrix` 选择“比较表结构”，对比临时表
`type_matrix_migration_target`；差异视图以稳定列名和位置显示新增的 `migration_probe` 列。
迁移预览显示 1 条语句、1 条删除或修改语句、脚本 SHA-256 指纹和执行阶段摘要；确认后执行
`DROP COLUMN migration_probe`，界面提示“目标表结构已匹配”，回读后的差异视图不再显示该列。
临时迁移表随后执行 `DROP TABLE IF EXISTS` 清理，表树恢复为原有 4 张表。该切片覆盖 MySQL
事务提交/回滚/清理、DDL 查看/复制/刷新、稳定键差异、迁移指纹/阶段摘要、执行和目标元数据
回读；失败后的草稿保留已在下一段完成。本次只补验且未改源码，Rust 测试不适用；WSL Docker
测试服务和数据卷按本地开发约定继续保留。

同日继续在该 MySQL 连接的 SQL 编辑器中输入
`EXPLAIN ANALYZE SELECT COUNT(*) FROM \`ramag_test\`.\`type_matrix\`;` 并按 Ctrl+Enter。
执行前的高危确认明确提示“EXPLAIN ANALYZE 会执行目标查询（可能产生副作用或消耗资源）”，
同时显示目标连接、数据库和完整 SQL；点击“取消”后回到编辑器，未产生查询结果或数据变化。
该操作确认了执行计划入口会把 `EXPLAIN ANALYZE` 作为实际执行查询的高危语句处理；本次不点击
“仍要执行”，因此没有把风险提示误记为真实目标查询执行成功。

同日继续在 `ramag_test.type_matrix` 中选择 3 条结果记录，切换导出格式为 JSONL 并保存到
`.ramag/ui-acceptance/2026-11-05/exports/ramag-mysql-ramag_test-type_matrix-data-20261106-001736.jsonl`。
文件回读为 3 行、3 条 JSON 记录、`2611` 字节；首条记录的 `NULL`、中文和嵌套 JSON 对象可解析，
大整数 `bigint_unsigned` 以字符串保存，末条记录的引号、换行和制表符也保留。该结果关闭了
MySQL JSONL 选中行导出子项；MongoDB、Redis 和其他未覆盖驱动的专用导出项仍按矩阵保持未完成。

同日继续验证失败查询的草稿保留和恢复。在 SQL 编辑器中输入
`SELECT * FROM \`ramag_test\`.\`missing_table_for_draft\`; -- draft-sentinel` 并执行，结果区显示
“表不存在”错误，编辑器仍保留完整 SQL；点击“重试”后错误原因再次显示，草稿文本不变。关闭该
查询标签时确认框明确提示“未保存 SQL 草稿将丢失”，随后点击“重新打开最近关闭的查询”，新建的
`查询4` 标签恢复了相同的 `draft-sentinel` 文本。该验证只读取不存在的表名，没有修改测试库。

同日停止 WSL Docker MySQL `8.4` 和 PostgreSQL `17-alpine` 测试容器，使用已加载的真实结果表
验证失效连接写操作。PostgreSQL `public.type_matrix` 选择 1 行执行行内 DELETE，确认后显示
“已影响 0 行、0 行未匹配后出错：连接失败：连接池等待超时（数据库可能慢或不可达）”；随后选择
2 行执行批量 DELETE，显示相同的连接失败提示，结果表保留原来的 3 行。恢复 PostgreSQL
容器后健康检查通过。MySQL `ramag_test.large_values` 新增草稿填写 `id=2`、短文本、`00` 和
测试 JSON；停止 MySQL 容器后提交，右上角和底部均显示“新增失败：连接失败：连接池等待超时
（数据库可能慢或不可达）”，草稿提交后回到原结果，不产生写入。随后恢复 MySQL 容器并确认
MySQL、PostgreSQL、Redis、MongoDB 四个测试容器均为 healthy。该切片关闭 `DB-RED-06` 的
失效连接反馈子项；`DB-RED-01..04` 的刷新失败保留旧树及 Server Objects 权限/空/失败状态仍待补验。

2026-11-06 在 WSL `Ubuntu-24.04` Docker MongoDB `8.2`（Windows 端口 `27028`）中完成专用对象
补验。连接名为 `db-test-mongo`，数据库为 `ramag_demo`；真实窗口显示“已连接”，展开数据库后
看到 `capped_events`、`large_documents`、`metrics`、`orders`、`products`、`type_matrix` 和
`users` 集合。打开 `type_matrix` 后显示 2 行和 MongoDB 类型列（`_id`、字符串、整数、长整数、
小数等）；输入行筛选 `string-id` 后结果收敛为 `1 / 2` 行，连接状态保持“已连接”。本次只读
集合数据，没有写入文档。

同日继续在该 MongoDB 真实窗口中选中 `type_matrix` 的 2 行，点击导出并保存到
`.ramag/ui-acceptance/2026-11-05/exports/ramag-mongodb-ramag_demo-type_matrix-data-20261106-062028.jsonl`。
文件回读为 2 行、2 条可解析的 Extended JSON 记录；`$numberLong`、`$numberDecimal`、`$date`、
`$timestamp`、`$oid`、`$binary`、正则、数组、嵌套对象和 `null` 均保留。该切片关闭 MongoDB
选中行 JSONL 导出子项；Redis 的 Key/前缀/数据库导出仍按矩阵保持未完成。

同日继续使用 Windows MSVC Debug 构建和独立数据目录补验 MongoDB 查询结果动作。WSL
`Ubuntu-24.04` Docker MongoDB `8.2`（Windows 端口 `27028`）保持 healthy；在
`ramag_demo.type_matrix` 真实窗口中搜索集合名 `type_matrix` 后只显示匹配集合，点击
`int32Value` 列头后行顺序按数值升序变化；行过滤输入 `string-id` 后结果为 `1 / 2` 行，
列过滤输入 `_id,stringValue` 后结果表只保留 2 个指定列。清除过滤后连接状态仍为“已连接”，
数据仍为 2 行；本次只读查询，没有写入文档。该切片关闭 MongoDB `DB-RED-05` 的集合搜索、
排序、行过滤和列过滤子项；只有 2 行测试数据，因此没有把多页翻页场景记为已覆盖。

同日继续使用 WSL Docker MongoDB `8.2` 创建临时集合
`ui_acceptance_pagination_20261106`，插入 205 条带有 `page-001` 至 `page-205` 标记的测试文档。
Windows MSVC Debug 真实窗口打开该集合后，第一页显示 100 行并保留“第 1 页”状态；点击“下页”后
显示 `id=101..200` 和“第 2 页”；再次点击“下页”后末页显示 `id=201..205` 共 5 行和“第 3 页”。
连接状态全程为“已连接”，页码切换没有改变列上下文。验收结束后停止隔离应用并删除临时集合，
MongoDB 回读 `remaining=0`；本次关闭 MongoDB `DB-RED-05` 的多页分页子项，未修改既有测试集合。

同日完成 WSL Docker Redis `7-alpine`（Windows 端口 `26379`）补验。连接名为 `db-test-redis`，
窗口显示 DB0 和约 `45,014` 个键；左侧按 Hash、Large、List、Set、Special、Stream、String、ZSet
分组，未伪造 Schema 或列。打开 Hash 键 `1` 后显示 Hash 类型、永久 TTL 和 3 个元素
（`name=user-1`、`score=1`、`active=1`）；打开 List 键 `1` 后显示 List 类型、永久 TTL 和 3 个
按序元素（`first`、`value-1`、`last`）。本次只读键值，没有修改 Redis 数据。该切片关闭 MongoDB
集合树/筛选和 Redis 类型分组/详情子项；连接切换、失败刷新保留旧树、Server Objects、Virtual
views 以及其他未覆盖驱动项仍按矩阵保持未完成。

同日继续在该 Redis 真实窗口的 DB0 菜单中选择“导出库”，保存到
`.ramag/ui-acceptance/2026-11-05/exports/ramag-redis-db0-20261106-062829.jsonl`。
文件回读为 `45,038` 行，包括 1 行导出头和 `45,037` 条 Key 记录；记录保留 Key、类型、TTL 和
对应值，List 与 String 的值结构可解析。该切片关闭 Redis 数据库 JSONL 导出子项；Redis 的
单 Key、前缀导出和其他未覆盖矩阵项继续按计划补验。

同日继续在 `list:10` 的 Key 右键菜单中选择“导出”，保存到
`.ramag/ui-acceptance/2026-11-05/exports/ramag-redis-db0-key-list_10-20261106-063344.jsonl`。
文件回读为 2 行，包括导出头和 1 条 Key 记录；记录保留 `list:10`、类型 `list`、永久 TTL
以及 `first`、`value-10`、`last` 三个元素。该切片关闭 Redis 单 Key JSONL 导出子项；Redis
前缀导出和其他未覆盖矩阵项继续按计划补验。

同日继续在 `list` 前缀右键菜单中选择“导出前缀”，保存到
`.ramag/ui-acceptance/2026-11-05/exports/ramag-redis-db0-prefix-list-20261106-063808.jsonl`。
文件回读为 3,001 行，包括导出头和 3,000 条 `list:*` Key 记录；记录均保留类型 `list`、永久
TTL 和 List 值。该切片关闭 Redis 前缀 JSONL 导出子项；其他未覆盖矩阵项继续按计划补验。

同日继续在同一真实窗口切换 `db-test-mysql`、`db-test-mongo` 和 `db-test-redis` 标签。切回
MySQL 后查询工作区和 `type_matrix` 对象树仍可见；切回 MongoDB 后 `ramag_demo.type_matrix`
及 `string-id` 行筛选仍可见；切回 Redis 后 DB0 的 `list:1` 详情仍可见。三个标签的连接状态
均保持“已连接”，未重新创建连接或修改测试数据。该操作关闭连接切换子项；失败刷新保留旧树和其他未覆盖驱动项
仍按矩阵记录。

2026-11-07 使用 Windows MSVC Debug 构建和隔离副本
`.ramag/ui-acceptance/matrix-20261107-01` 补验 PostgreSQL 与 MySQL 的跨连接切换。真实窗口先切到
`db-test-postgres`，确认 `ramag_test/public`、表树和“已连接”状态；再切到 `db-test-mysql`，确认
`ramag_test`、表树和“已连接”状态；两个标签的连接上下文和对象树均未串写。该结果补充 PostgreSQL
参与跨连接切换的真实窗口记录，没有执行写入。隔离副本同时新增了 MongoDB 测试连接并通过可达性测试，
但打开元数据时返回 MongoDB `code=13` 权限错误；原因是本轮表单未填写 Docker 测试服务要求的固定账号，
该次失败不计入 MongoDB 通过证据，也不修改产品数据。应用进程已停止，测试服务保持运行。

同日按源码适用性复核 `DB-RED-03/04/06/07` 的剩余组合，并保留真实窗口证据与源码边界的区别。
`Driver::list_server_objects` 和 `Driver::list_virtual_views` 的默认实现返回不支持；当前只有
PostgreSQL/MySQL 驱动提供 Server Objects 和 Virtual views，因此 SQLite、MongoDB、Redis 的
`DB-RED-03/04` 组合标记为“不适用”，不把没有该对象模型误记为失败。`DriverKind::supports_transactions`
只对 MySQL、PostgreSQL、SQLite 返回真，MongoDB/Redis 的 `DB-RED-06` 标记为“不适用”，不显示
SQL 手动事务控件。`build_ddl_query` 对 Redis/MongoDB 返回空字符串，表结构对比入口也只接受
MySQL/PostgreSQL/SQLite，因此 MongoDB/Redis 的 `DB-RED-07` 标记为“不适用”。这些结论来自
`ramag-domain` 和驱动实现的源码核查，不替代仍需取得的真实窗口结果；A-UI-REAL-1 继续只补验
实际存在且尚未记录的驱动×动作组合。

同日使用 WSL `Ubuntu-24.04` Docker MongoDB `8.2`（Windows 端口 `27028`）和隔离副本
`.ramag/ui-acceptance/matrix-20261107-02` 取得不适用项的真实窗口证据。打开
`ramag_demo.type_matrix` 集合后，结果工具栏显示文档过滤、排序、分页和导出；窗口没有 SQL 手动事务、
DDL 或表结构比较入口，连接状态保持“已连接”，2 条文档仍可读。该结果关闭 MongoDB 的
`DB-RED-06/07` 不适用窗口项；没有执行写入。Redis 的同类不适用项仍由源码边界和既有专用对象窗口记录支持，
不把 MongoDB 结果替代 Redis 证据。

2026-11-06 在 WSL `Ubuntu-24.04` Docker PostgreSQL `17-alpine`（Windows 端口 `25432`）中补验
Server Objects 和 Virtual views。连接名为 `db-test-postgres`，数据库为 `ramag_test`，用户为
`ramag`；默认连接 URI 使用 TLS 时测试先超时，改用同一服务的
`postgres://.../ramag_test?sslmode=disable` 后测试连接成功并显示“已连接”。对象树显示
`analytics` 和 `public` Schema，`public` 下有 3 张表、1 个 view，Server Objects 展开后加载
`collations 913`，说明服务器对象读取成功。收起后打开 Virtual views 的 `sessions`，真实窗口
显示“只读会话快照”和 9 行会话记录，包含 pid、用户名、数据库、客户端地址、状态、查询开始时间
和查询文本；本次未执行写入。该切片关闭 PostgreSQL Server Objects 和 Virtual views 只读子项，
刷新失败保留旧树及权限/空/失败状态转由后续隔离服务切片补验。

同日使用同一真实窗口验证连接配置失败边界：将 `db-test-postgres` 临时端口改为未监听的
`25433` 后，应用提示“连接配置已更新，相关标签已暂停”，标签内保留连接名称并显示“重连”入口；
恢复端口 `25432` 后点击“重连”，窗口重新显示“已连接”，`analytics`、`public`、表、view、
Server Objects 和 Virtual views 对象树均恢复。该结果只证明配置更新失败的暂停与恢复流程，
不能替代刷新动作失败时保留旧树的验收，后者在下一段完成；受限角色的权限/空状态不在本步骤验证。

同日停止 WSL Docker PostgreSQL `17-alpine` 测试容器，在 `db-test-postgres` 标签点击对象树刷新。
刷新期间对象树仍显示 `analytics`、`public`、3 张表、1 个 view、Server Objects 和 Virtual views；
失败后标签状态变为“连接失败”，对象树保留原有节点，底部显示“刷新失败：连接失败：连接池等待超时
（数据库可能慢或不可达）”，并提供“重试”入口。恢复容器并点击“重试”后，标签恢复“已连接”，
结果表和对象树继续可用。该切片关闭本地 PostgreSQL 刷新失败保留旧树子项；MySQL 的刷新失败和
权限受限 Server Objects 继续由下一段补验。

同日继续在 WSL Docker MySQL `8.4` 的 `db-test-mysql` 标签补验权限和刷新失败。展开 Server Objects
后显示 `collations 286`、`users 1`，用户项为 `ramag@% · 权限受限，仅显示当前账号`，说明读取
`mysql.user` 受限时没有伪造空结果。停止 MySQL 容器后点击刷新，旧有 4 张表、1 个 view、Server
Objects 分组和 Virtual views 仍保留；对象树显示“Server Objects 刷新失败：连接失败：连接池等待超时”，
标签状态为“连接失败”并提供“重试”。恢复容器后重试，再刷新对象树，权限提示和失败提示均清除，
连接恢复为“已连接”。该切片关闭 MySQL 刷新失败保留旧树和权限受限 Server Objects 子项；
PostgreSQL 受限角色的权限/空状态在下一段隔离服务切片补验。

同日使用 WSL `Ubuntu-24.04` 的 Docker PostgreSQL `17-alpine`（Windows 端口 `25432`）建立临时
`ramag_ui_ro` 角色，角色仅保留登录和数据库连接能力，没有超级用户、建库、建角色、复制或绕过行级安全
权限。使用该角色连接 `ramag_test` 后，`public` Schema 的 `information_schema.tables` 查询结果为 `0`，
而 `pg_catalog.pg_collation` 和 `pg_catalog.pg_roles` 仍分别返回 `913` 和 `17` 条，说明 PostgreSQL
目录读取不因该角色限制而变成权限拒绝。Windows Debug 隔离数据目录的真实窗口显示 `public（空）`，
展开 Server Objects 后显示 `collations 913`；对象搜索 `users` 返回 `users 17`，搜索角色名返回
`ramag_ui_ro · LOGIN`，连接测试显示“连接成功”。本次未复现 Server Objects 的权限拒绝状态，也未把
目录可读误报为空结果；因此该切片只确认“空表树 + Server Objects 可读”的数据库边界，权限拒绝状态仍
没有可记录的真实证据。复核后删除隔离连接并删除临时角色，角色回读计数为 `0`；四个 WSL Docker
测试容器均保持 `healthy`。本切片只更新验收记录，Rust 测试不适用。

同日继续使用 WSL `Ubuntu-24.04` Docker PostgreSQL `17-alpine`（Windows 端口 `25432`）验证直接权限错误。
为隔离测试创建临时角色 `ramag_ui_denied`，只授予登录和数据库连接，撤销其对 `pg_catalog.pg_roles` 的读取权限；
Windows MSVC Debug 真实窗口连接成功后，`public` Schema 显示“（空）”，展开 `Server Objects` 后显示红色
“Server Objects 刷新失败：查询执行失败：权限不足…”提示，连接状态仍为“已连接”。该结果与前一段“空表树 +
Server Objects 可读”不同，关闭 PostgreSQL Server Objects 直接权限拒绝子项。验收结束后恢复
`pg_catalog.pg_roles` 的公共读取权限、撤销数据库 CONNECT 并删除 `ramag_ui_denied`；回读
`role_remaining=false` 且 `ramag` 仍可读取角色。本次只更新验收记录，Rust 测试不适用。

同日继续使用 WSL `Ubuntu-24.04` Docker MySQL `8.4`（Windows 端口 `23306`）补验 Virtual views。
`db-test-mysql` 真实窗口展开 `Virtual views` 后显示 `sessions`，行说明为“只读会话快照”；打开后结果表
显示 `ID`、`USER`、`HOST`、`DB`、`COMMAND`、`TIME`、`STATE` 等会话字段和 5 行当前会话记录，
连接状态保持“已连接”。该结果使用独立的只读会话查询，未执行写入；当前对象不进入表编辑路径，
DDL 和结构比较入口保持不可用。点击对象树刷新后，表、Server Objects、Virtual views 和 `sessions` 仍保留，
结果表继续可用。本次关闭 MySQL `DB-RED-04` 的 Virtual views 只读会话快照子项；本次只更新验收记录，
Rust 测试不适用。

同日继续在 WSL Docker MongoDB `8.2` 的 `db-test-mongo` 标签补验刷新失败。展开 `ramag_demo` 后
显示 `capped_events`、`large_documents`、`metrics`、`orders`、`products`、`type_matrix` 和
`users` 7 个集合；停止 MongoDB 容器并点击刷新后，标签变为“连接失败”，左侧仍保留原有数据库和
7 个集合，同时显示“连接失败：无法选择服务端（请检查 host/port/TLS）”和“刷新”入口。恢复容器
并点击刷新后，标签恢复“已连接”，7 个集合继续可用。该切片关闭 MongoDB 刷新失败保留旧树子项；
Redis 最终连接失败提示在后续正确构建复验中完成。

同日首次补验 WSL Docker Redis `7-alpine`（Windows 端口 `26379`）时启动了过期的 `target\debug\ramag.exe`，
该运行不代表当前 MSVC target 的源码修复。`db-test-redis` 刷新前显示 DB0 的 8 类 Key 分组和 `45,014` 个 Key；
停止 Redis 容器后点击刷新，扫描期间左侧旧分组继续可见。等待超过 `90s` 仍未得到最终失败文案，因此点击
“停止扫描”；停止后旧树没有被清空。该次运行只记录了旧树保留和手动中断，不能作为修复后的失败提示证据。

随后使用正确的 Windows MSVC Debug 构建 `target\x86_64-pc-windows-msvc\debug\ramag.exe` 重新复验。
`db-test-redis` 刷新前显示 DB0 的 8 类 Key 分组和 `45,014` 个 Key；停止 Redis 容器后点击刷新，
约 `10s` 内标签变为“连接失败”，底部显示“刷新失败”文案，8 类旧 Key 分组继续可见。恢复 Redis 容器并
再次刷新后，标签恢复“已连接”，底部回到 `45,014` 个 Key，分类树继续可用。该切片关闭 Redis 刷新失败
保留旧树、最终失败反馈和服务恢复子项；隔离应用与临时数据已清理。

同日对上述 Redis 刷新等待过长的问题做源码复核。`redis 0.32.7` 的 `ConnectionManager` 默认
包含 6 次内部重连，`RedisService` 在连接失败后还会清池并重试一次；两层重试叠加后，真实窗口
在服务停止超过 `45s` 时仍处于“连接中”。在 `crates/ramag-infra-redis/src/pool.rs` 将连接管理器
内部重连次数设为 `0`，保留服务层清池后的单次重试，使扫描失败可以更快进入已有的“刷新失败”
分支，同时继续保留旧树。`cargo fmt --all -- --check`、`cargo test --locked -p ramag-infra-redis --lib`
（46 项通过）、`cargo clippy --locked -p ramag-infra-redis --all-targets -- -D warnings` 均通过；
Windows MSVC Debug 构建在当前 PowerShell 进程显式使用已安装的 Windows SDK `10.0.26100.0` 后
通过。Redis 容器已恢复 `healthy`，隔离应用和临时数据已清理。

### 4.4 发布构建性能验收

`RAMAG-UI-001AC-2` 在 `RAMAG-UI-001AC-1` 具备所需计时信息后，使用发布构建，
在固定机器、数据量、刷新率和窗口尺寸下执行：

1. 首轮加载后预热 `5s`，按固定顺序导航、滚动和操作控件至少 `30s`。
2. 保留至少 `30` 次操作、`300` 个活动帧、原始日志、事件丢失数量和步骤次数。
3. 分别计算输入处理、绘制、平台提交和可见反馈的 p95。现有采样器只输出前三项的 p95；可见反馈需要平台显示追踪或同步录像，不能由平台提交时间推算。
4. 按 [UI 验收标准](04-ui-acceptance-standard.md#204-固定性能工作流与计时边界)核对：点击到可见反馈 p95 不超过 `100ms`；`60Hz` 下活动帧处理耗时 p95 不超过 `16.7ms`。
5. 动画结束且没有采样时观察 `10s`，确认没有装饰动画持续请求帧。

样本不足、事件丢失导致结果不可用或缺少呈现追踪时，记录具体限制。
完成条件：记录每项计时起止点、平台和原始证据，并分别判断 `PULSE-P01` 的点击、活动帧和空闲条件。
先保留诊断结论，再决定是否安排渲染优化，不凭主观感受增加优化范围。回滚只涉及本次测量辅助代码与记录。

2026-11-06 在 Windows 发布构建中执行两轮真实窗口采样。构建命令为
`cargo build --locked --target x86_64-pc-windows-msvc -p ramag-bin --features ui-profiling --release`；
本次命令使用已安装的 Windows SDK `10.0.26100.0` 和 MSVC stable Rust `1.99.1`，没有执行仓库的
MSVC 初始化脚本。环境为 Windows 11 Pro for Workstations `10.0.26300`、NVIDIA GeForce RTX 3060、
2560×1440、系统报告刷新率 `59Hz`，Ramag 窗口客户区约 `1431×927`、深色主题和标准字号。
两轮均预热后持续超过 `30s`，操作包含 Overview/CPU/Memory/GPU/Disk/Network/Power/Temperature/Processes
标签切换、进程列表往返滚动、列排序和 `firefox` 筛选后清空；第二轮额外执行 `200` 次交替滚轮滚动，
最后停留在设置页约 `36s`。本次没有读取或修改系统剪贴板，也没有修改数据库或设置值。

第一轮采样持续 `45.082s`：`561` 个 foreground 事件、`6` 个输入事件、`105` 个 draw 事件、
`103` 个已匹配的同窗口呈现边界；输入 p95 为 `6.132ms`，draw p95 为 `10.809ms`，
`journal_lost=0`、`duration_samples_dropped=0`、溢出为 `false`。第二轮持续 `60.106s`：
`692` 个 foreground 事件、`5` 个输入事件、`126` 个 draw 事件、`124` 个已匹配的同窗口呈现边界；
输入 p95 为 `5.294ms`，draw p95 为 `12.146ms`，同样没有日志丢失或样本丢弃。两轮 `present_events=0`，
因此 `present_p95=None`；采样器没有提供输入到屏幕可见反馈的追踪，不能用平台提交时间代替。
原始 stderr 日志保留在本机 `%TEMP%\\ramag-ui-profile-76041fd641b04aae8e97751225faa676.stderr.log`
和 `%TEMP%\\ramag-ui-profile-8a14df13e9c74000bf8195f544b83d4b.stderr.log`。

该切片证明发布构建能够完成真实窗口操作，输入和绘制 p95 低于当前阈值，且采样器没有丢失事件；
但活动帧数量仍低于 `300`，present p95、点击到可见反馈和独立空闲动画观察也没有完整证据，
所以 `RAMAG-UI-001AC-2` 继续保持未完成。本轮没有发现足以安排渲染优化的可复现瓶颈，未修改源码。
发布构建已通过；本次仅补验和更新计划，Rust 测试不适用。

同日复核采样器实现时确认，GPUI 在绘制帧存在时把平台提交作为
`IntervalBoundary::Presented` 记录，不生成独立的 `ForegroundEvent::Present`。此前采样器只从后者
收集提交耗时，所以真实窗口会出现 `present_events=0`，但已有 `presented_boundaries` 没有被用于
`present_p95`。本次让 `Presented` 边界中的提交时长进入同一有界样本集，保留独立事件计数的原含义，
并增加回归测试。`cargo test --locked -p ramag-ui --features ui-profiling --lib profiling` 的 7 项、
默认 `ramag-ui` 单元测试的 167 项、默认严格 Clippy 和 Windows MSVC `ui-profiling` Release 构建均通过。
带 `ui-profiling` 的 Clippy 仍会命中原有 profiling 测试中的 14 个 `expect_used`，该问题不由本次新增
逻辑引入，也不扩大为无关测试重构。修复后仍需重新取得点击到可见反馈和 10 秒空闲动画观察，
`RAMAG-UI-001AC-2` 继续保持未完成。

随后在同一 Windows 11、NVIDIA GeForce RTX 3060、`2560×1440`、系统报告 `59Hz` 的环境中，
使用包含该修复的 Windows MSVC Release 构建重新采样 `60.070s`。真实窗口先在数据库客户端和系统监控
页面间执行固定标签切换，再保持系统监控页面运行；采样日志为
`.ramag/ui-acceptance/2026-11-06-release-profile.stderr.log`。结果为 `560` 个输入事件、`364` 个 draw、
`363` 个同窗口 Presented 边界，`input_p95_us=239`、`draw_p95_us=8599`、`present_p95_us=1090`，
`journal_lost=0`、`duration_samples_dropped=0`、`overflow=false`，且 `invalid_presented_pairs=0`。
该次运行关闭了活动帧数量、同窗口平台提交关系和 platform present p95 的缺口；仍没有屏幕合成器时间或
点击到可见反馈追踪，也没有单独记录动画结束后的 10 秒空闲观察，因此 `RAMAG-UI-001AC-2` 继续保持未完成。

同日使用相同 Windows MSVC Release 构建执行独立空闲观察。启动采样后切换到设置页，在页面完成切换后
保持鼠标和键盘不动；原始日志保留在 `.ramag/ui-acceptance/2026-11-06-idle-profile-settings.stderr.log`。
采样总时长为 `15.118s`，页面切换后的最后一次 draw 起点约为 `3.122s`，其后约 `11.996s` 没有新的
draw 事件；`journal_lost=0`、`duration_samples_dropped=0`、`overflow=false`。该记录关闭独立 10 秒
空闲观察子项，但启动绘制的 p95 不用于活动帧性能结论，点击到可见反馈仍缺少显示合成器或同步录像证据，
所以 `RAMAG-UI-001AC-2` 继续保持进行中。

### 4.5 现有页面交互补验

以下切片分别记录操作、结果、环境和未覆盖状态。先复用已有 Headless GPUI 测试，
再补真实窗口证据；发现可复现缺陷后才修改对应代码。

2026-11-06 修复 MongoDB 查询结果工具栏的视觉不一致。原列过滤编辑器使用多行 `EditorState` 的默认
滚动条，在单行过滤框内显示垂直分隔条；行过滤输入也没有使用共享筛选外框。修复后列过滤编辑器关闭
换行、隐藏编辑器滚动条并保留补全能力；列过滤和行过滤统一使用 `filter_field` 外框，工具栏复用
`responsive_toolbar`、边框和最小可用宽度。Windows MSVC Debug 真实窗口显示红框内分隔条消失，两个
过滤框高度和基线一致，MongoDB `type_matrix` 2 行数据仍可见。Headless layout test 覆盖 `360x240`、
`360x280`、`1024x420`、`1440x420`；`ramag-tool-mongodb` 105 项测试、严格 Clippy 和 Debug 构建通过。
WSL Docker MongoDB `8.2`（Windows 端口 `27028`）健康，验收只使用隔离测试数据，未触碰用户数据或系统
剪贴板。该切片关闭 MongoDB 结果工具栏的内部滚动条和布局不一致问题；数据库驱动×动作矩阵仍按
`A-UI-REAL-1` 继续收敛。

2026-11-06 在 Windows 发布构建真实窗口中补验系统监控的 Disk 和 Network 页面。Disk 页显示当前
`C:\` 文件系统已用约 `248.1 / 299.8 GiB`、读写速率曲线和底层设备信息；该页面没有额外磁盘选择器，
页面内容在当前窗口内完整显示，因此没有滚动操作，也没有改变磁盘配置。Network 页默认显示 `以太网`，
接口选择器列出 `Teredo Tunneling Pseudo-Interface`、`vEthernet (Default Switch)`、
`vEthernet (WSL Hyper-V firewall)` 和 `以太网`；切换到前两个接口后分别观察到零速率和累计流量，
再切回 `以太网`，网络连接未被修改。未复现设备不可用提示。该记录关闭了 Disk/Network 页面可见性和
Network 接口选择/切换子项，但磁盘选择器、溢出滚动和不可用设备提示仍缺少适用或失败证据，
`RAMAG-UI-001A` 继续保持进行中；本次只读补验且未改源码，Rust 测试不适用。

同日尝试使用 Windows MSVC Release 构建补验 `RAMAG-UI-001A`。Release 构建不启用连接数据目录隔离，
启动后显示已有数据库工作区；为避免触碰用户连接和偏好，未继续操作并停止进程，临时系统目录已清理。
本次没有取得 Disk/Network 的新增窗口证据，磁盘选择器、溢出滚动和设备不可用提示继续保持未完成。
`cargo test --locked -p ramag-tool-system --lib -- --test-threads=1` 的 `114` 项均通过；这些测试覆盖
合成快照、设备选择状态和不可用文案，不能替代缺少真实窗口前提的磁盘选择器与设备失败证据。

同日使用 Windows MSVC Debug 构建和隔离的 `RAMAG_SYSTEM_STATE_DIR` 补齐 `RAMAG-UI-001A`。
在真实窗口的 Disk 页打开设备选择器，看到 `C:\`、`D:\`、`E:\`、`F:\` 和 `G:\`，切换到 `F:\` 后容量读数、读写速率和历史曲线随设备更新；向下滚动后看到“底层设备信息”和页面说明，确认内容溢出时可滚动。
随后停止窗口，在隔离 `workspace.json` 中保存不存在的 `volume:missing:test-device`，重新启动同一 Debug 构建。
Disk 页显示按钮“不可用 · volume:missing:test-device”和卡片“所选设备不可用”，并保留上方设备选择入口；本次未修改真实磁盘、网络或用户系统状态。
该切片关闭磁盘选择器、页面溢出滚动和设备不可用提示三个子项，`RAMAG-UI-001A` 标记为已完成；本次只读验收且未改源码，Rust 测试不适用。

同日使用 Windows MSVC Debug 构建和隔离数据目录补验 `RAMAG-UI-001B` 与 `RAMAG-UI-001C`。
剪贴板页显示“采集已关闭”和 `0` 条记录；为避免监听、读取或写入用户系统剪贴板，未伪造真实记录，
搜索、删除、撤销和当前结果回读继续保持未完成。首页先将“数据库客户端”拖到“API 测试”之后；
随后在侧栏将“API 测试”拖到“数据库客户端”之前，两个拖动都改变了可见顺序。两次将工具拖到窗口外后，
当前顺序均保持不变。重启同一隔离配置后，首页和侧栏均回读“API 测试”在“数据库客户端”之前。
该切片关闭 `RAMAG-UI-001C`；本次只读验收且未改源码，Rust 测试不适用。剪贴板 headless 测试
`cargo test --locked -p ramag-tool-clipboard --lib -- --test-threads=1` 的 `28` 项均通过，
但测试使用合成数据和不会读取系统剪贴板的驱动，不能替代 `RAMAG-UI-001B` 的真实窗口证据。

2026-11-06 使用同一 Windows MSVC Debug 构建和独立 redb 数据目录补齐 `RAMAG-UI-001B`。
测试程序先通过 `ramag-infra-storage` 的临时测试入口写入 4 条文本记录：3 条普通记录和
`delete-me clipboard sentinel`；测试入口使用系统凭据库中的现有 Ramag 主密钥，临时源文件在数据写入后删除。
真实窗口打开剪贴板页后，将搜索词设为 `sentinel`，结果收敛为 1 条；点击删除后显示“已删除该条目”
和“撤销”，结果区显示没有匹配项。点击“撤销”后，同一搜索重新显示该记录；清空搜索后回读 4 条记录，
点击恢复的记录后，详情区显示 `delete-me clipboard sentinel`、类型“文本”和字节数 `28 B`。
本次没有启用采集，不读取或写入用户系统剪贴板，也没有复制测试内容到系统剪贴板。隔离数据目录和应用进程
已在验收后清理；临时 fixture 测试 1 项通过。该切片关闭 `RAMAG-UI-001B`，本次未修改产品源码，
Rust 产品测试不适用。

- `RAMAG-UI-001A`：在 Disks 和 Network 页分别检查设备选择、切换、滚动及设备不可用提示。
  使用测试设备或当前只读数据，不改变系统网络和磁盘配置；设备不足时标记对应场景未完成。
  修改代码时运行 `cargo test --locked -p ramag-tool-system --lib -- --test-threads=1`。
- `RAMAG-UI-001B`：在独立测试账户或隔离的测试窗口中，使用专用记录检查搜索、删除、撤销和当前
  搜索结果回读，分别记录失败反馈。先确认测试入口不会监听或读取用户系统剪贴板；无法隔离时停止该项。
  不使用用户剪贴板历史，不向用户系统剪贴板写入测试内容。
  修改代码时运行 `cargo test --locked -p ramag-tool-clipboard --lib -- --test-threads=1`。
- `RAMAG-UI-001C`：检查首页和侧栏各自的拖动排序、取消、保存，以及重新启动后的顺序回读。
  使用隔离配置，不覆盖用户偏好；键盘支持按现有功能核对，不由本任务新增交互。
  修改代码时运行 `cargo test --locked -p ramag-ui --lib -- --test-threads=1`。

每个切片完成条件是所列适用步骤有对应的真实窗口结果，失败和不可用场景明确记录。
涉及源码时另执行第 6 节检查。回滚仅限本切片的视图、测试与验收记录。

### 4.6 跨平台补验

`RAMAG-PLATFORM-001` 在 Linux 和 macOS 分别验收现有原生窗口与系统凭据存储。
每个平台先核对安装包、运行环境和对应提交的 CI 结果，再使用独立系统测试账户或虚拟机，
以及专用测试数据库与凭据，检查启动、保存、退出重启后的回读和无法读取密钥时的错误反馈。
已有加密数据库缺少主密钥时应停止启动，不能覆盖数据库或静默重建密钥。

调试构建的 `RAMAG_UI_TEST_DATA_DIR` 只隔离数据库目录，仍使用系统凭据；发布构建不读取该变量。
因此，不能仅靠该变量隔离凭据，更不能在用户账户中删除主密钥来制造错误。
缺少独立测试账户或对应平台时，保持该平台未完成。分别记录平台、包、操作、证据和清理结果；
CI、headless 与真实窗口结果分开记录。若需要修复，先复现问题，再运行受影响 crate 测试和第 6 节检查。
回滚只涉及该次修复及其测试，不删除用户数据库、系统凭据或未由本次创建的测试资源。

2026-11-06 在 WSL `Ubuntu-24.04` 对提交 `d76d478460472cf5407093a17a40e60ee5c5990b` 执行
`cargo build --locked --workspace --all-targets`。稳定 Rust `1.99.1` 的 host/target 为
`x86_64-unknown-linux-gnu`，构建耗时约 `6m20s`，exit code 为 `0`。本次只做 Linux 编译，未在
WSL 重复运行测试；临时构建过程未修改仓库文件。

同一提交通过 GitHub Actions run `42139276053` 的三项质量任务：Linux x86_64 job
`127635730149`、Windows x64 job `127635730137`、macOS job `127635729809` 均为
`completed/success`。Linux 和 macOS 测试使用 CI 结果记录，未用 WSL 或 Windows 结果替代。
本轮增加 `.github/workflows/desktop-ci.yml` 的 `workflow_dispatch` 入口，保留原有 push/PR 路径
过滤和质量步骤。由于仍缺少 Linux/macOS 原生窗口、系统凭据和独立测试账户证据，
`RAMAG-PLATFORM-001` 继续保持进行中。

2026-11-07 手动触发的 GitHub Actions run `42274299158` 在 Linux 和 Windows 质量任务成功后，
macOS job 被取消；GitHub job 记录的 `runner_id=0` 且没有执行步骤，不能作为 macOS 失败或通过证据。
随后重新触发 run `42281721656`。该 run 已完成，Linux x86_64 job `128112125964`、Windows x64 job
`128112125621` 和 macOS job `128112125101` 均为 `completed/success`。这组结果只证明对应 CI 质量任务通过，
不能替代 Linux/macOS 原生窗口、系统凭据和独立测试账户证据；`RAMAG-PLATFORM-001` 继续保持进行中。

### 4.7 发布维护

`RAMAG-RELEASE-001` 按需检查 Windows、Linux、macOS 质量结果、真实窗口、安装包、SHA-256
和更新清单。Linux/macOS 秘密存储、签名、公证、DPI 与多显示器须有各自的环境证据。
不移动已公开标签；发现发布缺陷时使用新提交和新版本修复。

Desktop CI 在 `main` 构建、验证并保存三平台安装包。Desktop Release 从同一仓库下载
与附注标签提交一致的成功 CI 产物，复核版本、SHA-256、更新清单和 GitHub 资产摘要后发布。
发布执行顺序与签名、镜像不适用判定、故障恢复和证据要求以[桌面端构建与发布](06-desktop-release.md#正式发布)为唯一规范。
版本准备 PR 的 CI、main 普通 CI 和 main 完整打包 CI 分别记录；只有后者成功且目标 SHA、
版本、产物和签名状态符合规范后，才创建正式 Tag。任何阻塞保持待验收。

2026-12-13，[PR #49](https://github.com/bruceblink/ramag-platform/pull/49) 已合并到
`9894d57924a95b735b07feb703089df00e9d3c74`。同一提交的
[Desktop CI 49077769168](https://github.com/bruceblink/ramag-platform/actions/runs/49077769168)
通过源码检查和三平台打包。附注标签对象 `1746f474a6309af17143827d7a7bb603c1f76547` 指向该提交。
[Desktop Release 49081397919](https://github.com/bruceblink/ramag-platform/actions/runs/49081397919)
成功，[v0.11.0](https://github.com/bruceblink/ramag-platform/releases/tag/v0.11.0)
于香港时间 15:28 发布为公开稳定版。

GitHub 列出 4 个完整安装包、3 个差分包、`SHA256SUMS.txt` 和 `update-manifest.json`。
本次按所有者要求以发布工作流成功和公开稳定版为准。独立下载、差分包复核与本机替换已豁免。
Windows 和 Linux 安装包无代码签名，macOS 仅使用 adhoc 签名且未公证。Git 标签使用未签名的附注标签。
本次发布没有产品 OCI 镜像，镜像检查不适用。

2026-11-07 按用户决定将仓库根许可证恢复为 `GPL-3.0-only`。根 `LICENSE`、Cargo SPDX 元数据、README
和架构说明已同步；`ramag-infra-system` 继续保留其上游 `GPL-3.0-or-later` 文本和来源记录。
同日准备并发布 `0.9.2` 版本，Windows MSVC 格式、Clippy、构建和 profiling 定向测试通过；标签 `v0.9.2`
指向 `37ae32b5`，Desktop Release run `42289929133` 的 Linux、macOS、Windows 打包及发布步骤全部成功。

### 4.8 2026-11-07 审查后的修复切片

执行顺序和状态只在第 4 节表格维护。本节给出实现边界，不建立第二份队列。
每项都执行第 6 节适用的 Rust 检查；用户可见流程还需真实窗口验收。
受控延迟的测试驱动只用于稳定触发回调顺序，不能代替本机 Docker 集成结果。
普通开发与发布维护分开；无明确发布请求时不创建版本、标签或 Release。

2026-11-14 同步后新增前置项 `RAMAG-QUALITY-BASELINE-001`：
`check-source-size.ps1` 报告 12 个远端已有源码文件超过 600 行。
本项仅把现有测试和可清楚命名的同职责实现拆到独立文件，不改变接口、业务行为或 lint 规则，
不把超限文件加入豁免清单。验收为源码行数检查、格式、严格 Clippy、全目标编译与受影响测试通过。
stable MSVC 更新到 `1.100.0` 后，新增的 `needless_bool` 告警以等价布尔表达式修正，
保留错误传播、短路求值和原有状态提示，不增加 lint 豁免。
归档测试原先自行拼接 POSIX 路径计算包摘要，导致 Windows 有效归档测试失败。
本轮改为在临时目录写入测试文件，再调用真实 `package_digest` 生成测试包清单；
摘要不匹配和清单身份不匹配的拒绝测试继续保留，不改变已有包摘要格式。
真实插件辅助进程测试改用 Cargo 编译时提供的 `CARGO_BIN_EXE_ramag-plugin-helper` 路径，
Windows 临时入口保留 `.exe` 后缀，避免错误环境变量名和无后缀回退路径导致找不到辅助程序。
回滚只涉及本次模块拆分、等价 lint 修正及测试修正；凭据隔离和后续功能分别提交。

2026-11-14 本项已完成。Windows stable Rust `1.100.0`、MSVC x64 下，格式、
workspace 全目标编译、workspace 全目标严格 Clippy、源文件行数、日志约定和差异检查通过。
工作区串行测试结果合计 `2,823 passed / 0 failed / 25 ignored`；
其中存储隔离变更在同一工作区验证，并在下一独立提交记录。
应用与 `ui-preview` Debug 构建通过。CI YAML 可解析为三个 OS job，修改文本通过 UTF-8/LF 检查。

Computer Use 在实际 Windows 隔离预览窗口中核对了浅色插件页的运行概览、空安装列表、
目录输入和空目录说明，以及“关于”页的明暗主题显示。该窗口使用临时 redb 与注入密钥，
未读取用户连接或系统主密钥，也未下载或安装插件。
后续深色插件页切换遇到 `coordinate input geometry is unavailable` 和窗口状态过期，
刷新并重新绑定后仍未恢复，因此不计为该场景通过。Headless UI 测试与真实窗口结果分别记录。
本项没有运行 Docker、Linux/macOS 原生窗口、安装器或 GitHub CI；这些检查不能由本机编译替代。

#### 4.8.0 远端已实现切片的历史记录

下表保留同步前远端计划中的实现记录，不作为当前执行顺序。
“已完成”只表示原记录列明的验证范围；其中尚未取得的证据继续按第 4 节执行队列处理。

| 记录序号 | 任务 | 已有结果 | 原通过条件 | 验证范围与回滚 |
|---|---|---|---|---|
| 1 | `RAMAG-UI-001AC-2` 可见反馈性能证据 | 保留现有动画和渲染实现。等待显示合成器追踪或高帧率同步录像条件满足后再采样 | 能把输入、绘制、提交和实际显示时间放在同一时间轴，并得到可复核的点击到可见反馈 p95。无法取得显示时间时记录缺口，不修改动画时长 | Windows Release 真实窗口、`ui-profiling` 日志和采集原始文件。回滚只涉及性能采样入口和证据记录 |
| 2 | `RAMAG-PLATFORM-001` Linux/macOS 平台证据 | 保留 WSL Linux 编译和 CI 测试入口。取得对应平台、独立测试账户或 release 验收条件后再执行 | 平台窗口启动、系统凭据保存、退出重启回读和缺少密钥错误均有对应平台证据。CI 测试不能替代真实窗口和独立账户证据 | Linux 使用 WSL 编译，Linux/macOS 测试使用 GitHub CI 或对应平台窗口。回滚只涉及本次平台测试入口和记录 |
| 3 | `RAMAG-RELEASE-001` 触发式发布维护 | 没有 release 请求时不创建版本、标签或发布任务。收到 release 请求后先提交版本与文档，待同一 main SHA 的完整打包 CI 通过并完成签名和 Tag 前置核查，再创建 Tag | 三平台质量检查、打包、资产摘要、更新清单、签名证据或明确批准的例外，以及公开 Release 记录全部匹配 | 按[桌面端构建与发布](06-desktop-release.md)执行。公开标签不移动，缺陷使用新版本修复 |
| 4 | `RAMAG-UI-UPDATE-002` 更新下载反馈打磨 | 已完成：增加下载百分比和进度条，使用明确的“安装更新”文案；下载校验、取消和安装入口保持不变 | 已知总大小显示有界百分比和进度条；未知总大小显示准备状态；下载完成后显示安装更新；360px、1024px 和 1440px 宽度均不越界 | `ramag-ui` 更新页定向测试、严格 Clippy 和格式检查已通过。回滚只涉及更新页渲染与测试，不回滚下载逻辑 |
| 5 | `RAMAG-UI-ACCESS-001` 设置导航可访问性 | 已完成：增加按钮语义、稳定辅助技术标签、键盘焦点和焦点反馈；当前导航布局和鼠标点击行为保持不变 | 桌面纵向和窄窗口横向导航入口均可获得键盘焦点，辅助技术可区分入口名称，焦点反馈不改变布局边界 | `ramag-ui` 设置导航定向测试、严格 Clippy 和格式检查已通过。回滚只涉及导航渲染和测试 |
| 6 | `RAMAG-UI-ACCESS-002` 工具可见性开关可访问性 | 已完成：为 Home/侧边栏开关补充工具名称标签，并分离开关组与控件标识 | 辅助技术能区分工具和作用面；组标识和开关标识不重复；360px、1024px 和 1440px 布局均保持在卡片内 | `ramag-ui` 工具可见性定向测试、严格 Clippy 和格式检查已通过。回滚只涉及工具可见性渲染与测试 |
| 7 | `RAMAG-PLUGIN-FAILURE-001` 插件存储失败隔离验收 | 已完成：宿主在设置快照读取或秘密解封失败时阻止插件回调，标记插件失败并移除工具入口，同时保留初始化诊断 | 设置读取失败和秘密解封失败均生成 `Initialize` 诊断；插件回调不执行；注册表不保留失败插件；后续插件仍可继续初始化 | `ramag-app` 插件生命周期定向测试、严格 Clippy、格式检查和差异检查已通过。回滚只涉及宿主测试与插件测试清单中的敏感字段 |
| 8 | `RAMAG-DOCS-PLUGIN-001` 插件开发手册基线同步 | 已完成：将插件开发手册适用基线同步到当前 `0.9.2` 代码版本，并更新维护日期；静态插件改为第一阶段基线 | 手册入口版本与 workspace 版本一致；第一阶段静态基线、第二阶段可安装路线和未实现边界一致 | Markdown、UTF-8、LF 和差异检查已通过。回滚只涉及手册头部和本节记录 |
| 9 | `RAMAG-PLUGIN-PACKAGE-001` 可安装插件清单与本地状态 | 已完成：增加可序列化插件包清单、入口路径/能力/API/摘要校验、安装状态的串行原子持久化，并接入插件设置页展示；不启动外部代码 | 清单支持 `id`、版本、宿主 API、`process` 运行时、入口和 SHA-256；状态支持 `installed`、`enabled`、`disabled`、`quarantined`；启动后可恢复并在设置页展示；损坏文件、重复 ID、路径穿越和未知能力均拒绝 | `ramag-domain` 清单测试、`ramag-app` 安装状态测试、`ramag-ui` 插件页测试、`ramag-bin` 组合编译、严格 Clippy、格式检查和差异检查已通过。回滚只涉及清单模型、状态存储、组合根和插件页 |
| 10 | `RAMAG-PLUGIN-IPC-001` 进程外插件协议基础 | 已完成：增加长度前缀帧、JSON 信封、握手、入口调用、响应和关闭消息的纯协议层；不启动真实第三方包 | 帧长度、消息类型、插件 ID、API 主版本、能力集合和请求 ID 均校验；输入/输出使用 base64；零长度、截断、超帧、错误响应和协议版本不匹配都有确定错误；协议层不读取凭据、不执行 Shell | `ramag-app` 协议测试 8 项、严格 Clippy、格式检查和差异检查已通过。回滚只涉及协议模块、依赖锁文件和测试 |
| 11 | `RAMAG-PLUGIN-PROCESS-001` 进程外插件宿主最小闭环 | 已完成：安全解析包内入口，清空继承环境后直接启动进程，完成握手、串行入口调用、超时终止、关闭和有界 stderr 诊断；加入真实跨平台测试辅助进程 | 入口必须位于包根且不能经过符号链接；握手身份/API/能力匹配；调用超时会终止会话；关闭后不能继续调用；真实辅助进程完成握手、回显调用和关闭 | `ramag-app` 进程宿主单元测试、真实辅助进程测试、严格 Clippy、格式检查和差异检查已通过。回滚只涉及进程宿主、测试辅助进程和本节记录 |
| 12 | `RAMAG-PLUGIN-INSTALL-001` 插件包目录安装 | 已完成：读取 `plugin.json`，校验清单、包内入口、符号链接和有界包大小，核对目录摘要后原子替换版本目录并写入安装状态 | 摘要不匹配、源目录位于包目录、符号链接和不支持文件类型均拒绝；有效包完成复制、替换和状态记录；状态保存失败可恢复旧版本目录 | `ramag-app` 包安装定向测试、严格 Clippy、格式检查和差异检查已通过。回滚只涉及包安装模块、安装状态存储和本节记录 |
| 13 | `RAMAG-PLUGIN-UNINSTALL-001` 本地插件卸载与目录清理 | 已完成：校验已安装版本目录，先改名为同级临时备份，再删除安装状态；状态删除或备份清理失败时恢复目录和状态；设置页加入确认后的卸载入口 | 未知插件返回无变化；包目录缺失、符号链接和路径越界均拒绝；有效卸载同时移除状态和版本目录，不影响其他插件或版本；设置页确认后同步移除插件行 | `ramag-app` 包安装器定向测试 9 项、`ramag-ui` 插件页测试 4 项、组合编译、严格 Clippy、格式检查和差异检查已通过；macOS 隔离调试窗口已完成真实操作验收。回滚只涉及包安装器、安装状态存储、插件设置页、组合根和本节记录 |
| 14 | `RAMAG-PLUGIN-INTEGRITY-001` 启动前包摘要核验 | 已完成：进程宿主启动前按安装器相同规则重新计算包内容摘要，并与清单摘要比较；摘要不一致时不启动入口 | 安装后修改任意包文件会在启动前失败；摘要一致时真实辅助进程仍能完成握手、调用和关闭 | `ramag-app` 进程宿主单元测试 5 项、真实辅助进程测试 1 项、严格 Clippy、格式检查和差异检查已通过。回滚只涉及摘要复用、进程宿主、对应测试和本节记录 |
| 15 | `RAMAG-UI-PLUGIN-ERROR-001` 插件设置页错误反馈 | 已完成：复用设置页统一错误状态卡，补充图标、边框、错误标题和稳定调试选择器；插件最近错误与状态保存、卸载失败使用同一反馈层级 | 最近错误和插件操作错误在 360px、1024px、1440px 的明暗主题下均保持在安装状态区域内；错误原因仍可读且不改变状态逻辑 | `ramag-ui` 插件诊断定向测试 5 项、严格 Clippy、格式检查和差异检查已通过。回滚只涉及插件设置页反馈渲染、通用错误状态卡接口、对应测试和本节记录 |
| 16 | `RAMAG-PLUGIN-ARCHIVE-001` 受限本地 `tar.gz` 包安装 | 已完成：读取本地归档快照，先扫描再解包到临时目录，拒绝路径穿越、链接、特殊类型、重复路径、超量条目和超大解包内容，再复用目录安装器完成清单、摘要和状态校验 | 有效 `tar.gz` 能安装并写入状态；归档大小最多 `64 MiB`，条目最多 `1024` 项，解包内容最多 `64 MiB`；失败时不写入安装状态，临时目录由清理守卫回收 | `ramag-app` 归档安装定向测试 5 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查已通过。回滚只涉及归档安装模块、安装器桥接、依赖锁文件和本节记录 |
| 17 | `RAMAG-UI-PLUGIN-ARCHIVE-001` 设置页本地归档安装入口 | 已完成：加入 `tar.gz`/`tgz` 文件选择器，后台执行归档安装，成功后更新或新增插件行，失败时显示统一错误状态卡；安装中按钮禁用并显示进行中状态 | 插件设置页在 360px、1024px、1440px 明暗主题下显示本地归档按钮且不越界；入口使用后台任务执行安装，避免把解包和摘要核验放在 UI 更新路径中 | `ramag-ui` 插件诊断定向测试 5 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查已通过。文件选择器和后台结果回写的真实系统对话框未在本轮自动化窗口中操作，回滚只涉及插件设置页入口、对应测试和本节记录 |
| 18 | `RAMAG-PLUGIN-CATALOG-001` 本地插件目录清单解析 | 已完成：增加受限 JSON 目录清单和包候选校验；只解析元数据，不联网、不下载、不解包、不执行、不授予权限 | 清单最多 `1 MiB`、`256` 个条目；每项校验插件 ID、名称、SemVer、宿主 API、`process` 运行时、HTTPS 地址、归档 `archive_sha256`、能力集合和重复 ID/版本；继续兼容旧 `package_sha256` 字段 | `ramag-app` 目录清单定向测试 6 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查已通过。回滚只涉及目录清单模块、依赖锁文件和本节记录 |
| 19 | `RAMAG-UI-PLUGIN-CATALOG-001` 设置页本地目录候选展示 | 已完成：启动时读取插件状态目录中的 `catalog.json`，校验成功后注入设置页并展示插件名称、ID、版本、API、能力和下载地址；损坏清单只显示空状态，不联网、不下载、不执行 | 候选区域在 360px、640px、1024px、1440px 窗口中保持边界；有候选和空目录均有明确标题、引导和稳定选择器；设置页展示不改变安装状态 | `ramag-ui` 插件诊断定向测试 5 项、`ramag-bin` 组合检查、严格 Clippy、格式检查和差异检查已通过。真实窗口目录文件读取未在本轮自动化窗口中操作，回滚只涉及组合根、插件设置页和对应测试 |
| 20 | `RAMAG-PLUGIN-DOWNLOAD-001` 有界 HTTPS 插件包下载 | 已完成：对已校验的 `PluginPackageCatalogEntry.archive_sha256` 使用生产构造器下载到新的本地缓存文件，限制 HTTPS、HTTP 200、禁止重定向、64 MiB 响应大小和最终目标父目录符号链接；流式计算归档 SHA-256，`flush`/`sync_all` 后原子发布；不调用安装器或执行包内容 | `Content-Length` 和流式累计均不得超过 `MAX_PLUGIN_DOWNLOAD_BYTES = 64 MiB`；最终目标父目录必须是普通目录，目标文件必须不存在；归档摘要不匹配、HTTP 错误、重定向和写入失败都清理当前临时文件并保留已有文件；原子发布不会覆盖并发出现的目标文件；生产 `new()` 的 TLS provider 由应用启动层预先安装 | 下载器定向测试 3 项、Docker HTTPS 集成测试 1 项、`ramag-app` 严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查通过；集成测试覆盖真实 `tar.gz` 成功落盘、SHA-256、404、302、64 MiB 超限、摘要错误和临时文件清理；回滚只涉及下载器、目录条目复用、集成脚本、依赖锁文件和本节记录 |
| 21 | `RAMAG-UI-PLUGIN-DOWNLOAD-001` 设置页目录候选下载入口 | 已完成：把已校验目录候选接入下载器，在每个候选行显示稳定下载按钮、待下载/下载中/已下载状态和统一错误状态卡；下载任务使用专用 Tokio runtime 和后台执行器，缓存根目录限制在插件状态目录下；不自动安装或执行 | 设置页在 360px、1024px、1440px 明暗主题下显示下载按钮且不越界；同一页面只允许一个下载任务；成功后按钮禁用并保留已校验缓存路径；下载失败保留候选行并显示错误原因；UI 不改变 `installed.json` | `ramag-ui` 插件诊断定向测试 8 项、`ramag-app` 全量测试 337 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查已通过。真实 HTTPS 服务、真实窗口点击下载和下载后安装仍未验收；回滚只涉及下载器 runtime 入口、组合根注入、插件设置页和对应测试 |
| 22 | `RAMAG-PLUGIN-CATALOG-INSTALL-001` 下载缓存安全安装 | 已完成：安装前重新读取缓存归档并核对 `archive_sha256`，在临时解包目录逐项核对包内清单的 ID、名称、版本、API、运行时和能力集合，再复用现有摘要、入口、原子替换和状态保存流程；安装成功后设置页刷新安装状态并清理缓存 | 归档摘要或目录身份不匹配时不写入 `packages` 或 `installed.json`；能力顺序变化不影响匹配；安装失败保留缓存并显示错误；成功后候选显示“已安装”，缓存文件清理失败只记录诊断 | `ramag-app` 归档定向测试 6 项、目录清单定向测试 6 项、`ramag-ui` 插件诊断定向测试 8 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查已通过。真实 HTTPS、真实窗口点击和跨进程安装仍未验收；回滚只涉及归档安装器、目录清单字段兼容、插件设置页和对应测试 |
| 23 | `RAMAG-PLUGIN-CACHE-001` 下载缓存跨重启恢复 | 已完成：为下载归档增加受限原子索引；启动时按本地目录候选核验索引身份、单层文件名、普通文件、64 MiB 单文件上限、256 MiB 单次恢复总量和归档 SHA-256，恢复有效缓存的“安装”动作；失效记录只从恢复结果中排除，不写入安装状态 | 索引格式、条目数量和字节数受限；相对路径、路径穿越、索引/归档符号链接、目录、摘要修改和未知目录条目均不进入 UI；安装成功同步删除索引记录和归档；缓存恢复失败只记录警告，不阻止应用启动 | `ramag-app` 缓存定向测试 8 项、`ramag-ui` 插件诊断定向测试 8 项、`ramag-bin` 组合检查、严格 Clippy、格式检查和差异检查已通过。旧随机命名缓存不迁移；真实窗口和跨进程恢复仍未验收；回滚只涉及缓存索引、组合根、设置页注入和对应测试 |
| 24 | `RAMAG-UI-PLUGIN-CATALOG-RESPONSIVE-001` 插件目录候选窄窗口与长文本布局 | 已完成：候选行在窄窗口启用换行，长能力文本允许正常换行，下载地址使用稳定选择器并限制为单行省略；下载、安装、已下载和已安装状态使用不同颜色 | `360×520` 明暗主题下，候选行、下载地址、状态和动作按钮均位于目录区域和根窗口内；长文本不改变下载和安装动作 | `ramag-ui` 插件诊断定向测试 9 项、严格 Clippy、格式检查和差异检查已通过；真实窗口点击仍未验收；回滚只涉及插件目录候选渲染和对应测试 |
| 25 | `RAMAG-PLUGIN-CATALOG-FETCH-001` 远程插件目录获取与本地保存 | 已完成：增加显式的受限 HTTPS 目录获取器和本地原子存储；只在调用方主动请求时联网，启动流程继续读取本地 `catalog.json` | 目录源仅允许 HTTPS、无用户信息/查询/片段；连接 10 秒、总请求 20 秒、禁止重定向、HTTP 200 和 1 MiB 响应上限；解析成功后才原子替换本地清单，失败保留旧文件；不签名、不自动安装、不执行 | `ramag-app` fetcher/store 默认定向测试 8 项通过；Docker `nginx:1.27-alpine` HTTPS fixture 通过 200 保存、404、302、超量和失败后旧文件保留验收；严格 Clippy、格式检查、组合检查和差异检查通过。设置页真实 HTTPS 点击、第三方证书链、签名和来源信任仍未验收；回滚只涉及获取器、存储器、集成脚本、应用导出和本节记录 |
| 26 | `RAMAG-UI-PLUGIN-CATALOG-SOURCE-001` 插件目录源设置与手动刷新 | 已完成：设置页保存并恢复目录源 URL，用户点击“刷新目录”后才请求受限 HTTPS 清单；成功后原子替换本地 `catalog.json` 并刷新候选，失败保留旧候选和旧文件 | 目录源输入可编辑且使用有界 URL；获取器或存储器未配置时刷新按钮禁用；请求不在启动路径执行；成功后保存 URL 偏好，错误显示在目录区域；360px、1024px、1440px 明暗主题布局不越界 | `ramag-ui` 插件诊断定向测试 10 项、真实 macOS 预览窗口、`ramag-bin` 组合检查、严格 Clippy、格式检查和差异检查通过；真实 HTTPS 点击刷新仍未验收；回滚只涉及设置页插件目录控件、组合根注入和对应文档 |
| 27 | `RAMAG-PLUGIN-CATALOG-RUNTIME-001` 目录刷新 runtime 崩溃修复 | 已完成：目录刷新在后台线程同步进入应用层专用 Tokio runtime，避免 GPUI 后台执行器直接驱动 `reqwest` 时触发无 reactor panic；失败仍只更新错误状态并保留旧目录 | 真实窗口点击刷新不退出进程；请求、解析和保存错误可回写设置页；runtime 初始化或请求失败显示明确错误；旧目录文件不被失败请求覆盖 | `ramag-app` fetcher/store 定向测试 8 项、真实 macOS 生产调试窗口、严格 Clippy、组合检查、格式检查和差异检查通过；修复前 `SIGABRT` 崩溃报告保留在本机诊断目录；回滚只涉及目录获取 runtime 包装、UI 调用点和本节记录 |
| 28 | `RAMAG-BUILD-MACOS-LINKER-001` macOS `__eh_frame` 链接器警告修复 | 已完成：为 `aarch64-apple-darwin` 和 `x86_64-apple-darwin` 配置 `ld64` 的 `-no_compact_unwind`，保留 DWARF 展开信息并避免大型 GPUI 调试二进制超过紧凑展开表上限 | 标准 macOS 构建和 DMG 调试构建不再输出 `__eh_frame section too large`；Windows/Linux 目标不使用该参数；不改变应用运行时逻辑 | `cargo build --locked -p ramag-bin`、`scripts/build-dmg.sh --debug`、格式检查和差异检查通过；构建中仍可能显示第三方 future-incompatibility 提示，该提示与本链接器警告无关；回滚只涉及 `.cargo/config.toml` 和本节记录 |
| 29 | `RAMAG-PLUGIN-CATALOG-HTTPS-INT-001` 目录源本地 HTTPS 集成验收 | 已完成：增加可复现的本地 Docker HTTPS fixture，使用自签名 `github.com` 证书和临时端口验证目录获取器的真实 TCP、TLS、HTTP 和本地保存链路 | `catalog.json` 成功获取并保存；404、302 和超过 1 MiB 的响应返回确定错误；每个失败场景都保留已保存目录；fixture 容器运行状态、端口映射、健康检查和清理均有脚本检查 | `./scripts/plugin-test/run-local-catalog-tests.sh` 通过，脚本使用 `nginx:1.27-alpine`、临时目录和命名后台容器，结束时清理容器与临时目录；测试从非 Tokio 测试线程调用 `fetch_and_store_on_managed_runtime`。不覆盖公网证书链、目录签名、插件包下载或安装；回滚只涉及集成测试和脚本 |
| 30 | `RAMAG-PLUGIN-DOWNLOAD-HTTPS-INT-001` 插件包本地 HTTPS 集成验收 | 已完成：增加独立 Docker HTTPS fixture 和忽略测试，使用真实 `tar.gz` 响应验证下载器的成功、错误和临时文件清理路径 | 成功下载后目标文件摘要与 fixture 一致；404、302、超过 `64 MiB` 和摘要错误都返回确定错误；失败目标不产生归档或 `.part-*` 临时文件；成功文件在失败场景后保持不变；fixture 容器状态、端口、健康检查和清理均有脚本检查 | `./scripts/plugin-test/run-local-download-tests.sh` 通过，使用 `nginx:1.27-alpine`、自签名 `github.com` 证书、临时目录和命名后台容器；测试通过 `download_to_managed_runtime` 走专用 runtime。该证据不覆盖公网证书链、真实设置页点击或下载后安装；回滚只涉及下载器集成测试和脚本 |
| 32 | `RAMAG-UI-PLUGIN-CACHE-REFRESH-001` 目录刷新后恢复下载缓存 | 已完成：目录刷新成功后在后台按新目录重新核验 `downloads/index.json`，恢复摘要匹配的“已下载”候选；摘要变化、缺失文件和未知候选不恢复 | 刷新不会让有效缓存的安装按钮消失；同一插件 ID/版本但摘要变化时不显示安装按钮；缓存核验失败不阻止新目录展示；恢复不在 UI 更新线程执行 | `ramag-ui` 插件诊断定向测试 11 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查通过；回滚只涉及目录刷新缓存恢复和对应测试 |
| 34 | `RAMAG-PLUGIN-PROCESS-GROUP-001` Unix 插件进程组清理 | 已完成：macOS/Linux 插件入口启动时创建独立 process group；协议错误、调用超时、握手失败和关闭超时先终止整个进程组，再回收直接子进程 | 插件入口创建的 Unix 子进程不会因宿主会话终止而继续运行；进程组不存在时清理操作安全结束；Windows Job Object 和沙箱保持独立未实现边界 | `ramag-app` 进程宿主定向测试 6 项、严格 Clippy、`ramag-bin` 组合检查、格式检查和差异检查通过；回滚只涉及 Unix process group、`libc` 依赖和对应测试 |
| 35 | 新需求和可复现缺陷 | 用户明确提出新功能，或真实窗口、Docker 集成或本地测试产生可复现缺陷时，先在本计划增加独立切片 | 范围、通过条件、验证命令和回滚边界已写入本计划，完成后再更新状态 | 只修改受影响文件和测试，保留无关工作区内容 |
| 36 | `RAMAG-PLUGIN-PROCESS-JOB-001` Windows Job Object 进程树清理 | 已实现：Windows 入口进程启动后创建 Job Object，设置 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` 并立即接管入口；协议错误、调用超时、握手失败和关闭超时先终止 Job Object，再回收直接子进程；创建或分配失败返回明确错误，不静默退化 | Windows 目标库和全目标编译必须通过；Windows 真实子进程验收需证明入口创建的子孙进程在宿主会话终止后退出；外部 Job 限制、嵌套 Job 和入口启动到接管之间的竞态单独记录，不扩展为沙箱或资源配额 | macOS Unix 定向测试 6 项、`ramag-app` 严格 Clippy、Windows MSVC 目标库编译检查、格式检查和差异检查通过；本机没有 Windows 运行环境，真实 Job Object 子孙进程验收未完成；回滚只涉及 Windows 依赖、Job Object 生命周期、对应测试和本节记录 |
| 37 | `RAMAG-PLUGIN-CATALOG-SIGNATURE-001` 已签名插件目录核心校验 | 已完成：增加 v2 signed catalog envelope、固定域分隔和 payload 序列化、Ed25519 校验、应用内置或显式注入的 key 与 HTTPS 来源前缀绑定；旧版 v1 目录仍可展示但标记为 `LegacyUnsigned` | 篡改 payload、未知 key、无效签名、错误编码、来源不匹配和重复信任 key 必须拒绝；有效签名返回 `Verified` 状态；签名正文不记录到日志；本切片不改远程获取器、目录存储器或 UI 动作门控 | `ramag-app` 签名核心定向测试 6 项、严格 Clippy、格式检查和差异检查通过；签名获取器、签名缓存、设置页状态展示和下载/安装动作门控仍需独立切片；回滚只涉及 ring 依赖、签名模块、应用导出和本节记录 |
| 38 | `RAMAG-PLUGIN-CATALOG-SIGNATURE-STORE-001` 签名目录获取与本地保存 | 已完成：增加 `fetch_document`、受控 runtime 保存和 `load_document` API；v2 目录按来源 URL 和信任策略重新验证，v1 返回 `LegacyUnsigned`，保存保留 signed envelope 字节；失败不覆盖旧文件 | signed catalog 重启后能重新核验；来源绑定变化、未知 key、签名错误和解析错误不会替换旧文件；现有裸 v1 API 保持兼容；本切片不改变设置页下载/安装按钮 | `ramag-app` fetcher/store 定向测试 10 项通过，签名核心 6 项通过，严格 Clippy、组合检查、格式检查和差异检查通过；Docker HTTPS 成功路径和设置页信任门控仍需独立验收；回滚只涉及 fetcher/store API、签名字节保存和本节记录 |

#### 4.8.1 系统凭据测试隔离

`RAMAG-STORE-001` 只修改凭据测试装配、必要的内部入口、CI 调用和说明。
生产 `ramag/master-key` 名称、密钥格式、加密算法和现有数据库均不迁移。
为每轮测试分配独立凭据名称，测试清理只能删除本轮创建的条目；失败和取消也要执行清理。
普通错误返回和测试栈展开时执行清理；进程被强制终止或系统断电时可能残留随机测试条目。
该限制不允许清理程序扩大到生产名称或其他运行创建的条目。

通过条件：创建、读取、删除及缺少密钥错误在测试名称下成立；另一个测试名称中的哨兵密钥始终不变；
测试入口不能把生产名称作为清理目标。不得通过删除或替换真实用户主密钥验证此条件。
Linux 使用隔离 Secret Service，macOS 使用独立测试条目或账户；没有对应平台时保留该项未完成。
原生 UI 不适用。

验证：`cargo test --locked -p ramag-infra-storage --lib`；隔离完成后，在对应平台执行
`cargo test --locked -p ramag-infra-storage --lib keyring::tests::system_credential_store_round_trips_isolated_master_key -- --ignored --exact --test-threads=1`。
回滚只涉及测试隔离入口、测试、CI 步骤及说明，不删除用户凭据或数据库。

2026-11-14 已完成隔离实现和 Windows 验收。平台往返测试移入
[keyring_tests.rs](../crates/ramag-infra-storage/src/keyring_tests.rs)，
通过私有核心测试真实密钥实现。生产入口仍固定使用 `ramag/master-key`，不迁移已有数据。
旧的生产凭据删除辅助入口和 integration target 已移除；三平台 CI 使用新测试的精确过滤器。
测试只创建 `ramag-test` 下带 128 位随机后缀的账号；已存在的条目不接管、不清理。
默认测试覆盖条目隔离、缺失/损坏密钥不重建，以及错误返回后的清理。

Windows stable Rust `1.100.0`、MSVC x64 下，存储库单元测试 `82 passed / 0 failed / 4 ignored`，
存储 crate 全目标严格 Clippy 通过。精确过滤运行真实 Windows Credential Manager 测试得到
`1 passed / 0 failed`，目标条目删除后哨兵保持不变，两个随机测试条目均已清理。
本次没有读取或删除生产凭据。全工作区验证见构建基线恢复记录。
Linux Secret Service 和 macOS Keychain 的运行证据仍未取得，转入 `RAMAG-PLATFORM-001` 保留。
该平台缺口不能由 Windows 结果或 CI 配置代替。本切片不修改 UI，原生窗口检查不适用。

#### 4.8.2 对象覆盖目标绑定

2026-11-14 本轮范围：界面在打开文件选择器前保存原账号修订号及完整挂载点，
确认回调绑定原传输编号；关闭或删除账号会清理该账号的活动编号与待确认状态。
服务层在账号读锁内核对修订号和挂载点配置后才执行传输。
只修改对象存储调用链、回归测试及隔离验收入口，不改变其他工具或用户数据格式。

`RAMAG-OBJECT-001` 将账号和挂载点随 `PendingTransferConflict` 一起保存，
确认重试显式使用原目标，不再从当前选择推导。确认框显示账号、Bucket、Key 和本地路径。
原目标被删除、关闭或配置失效时，停止重试并提示重新发起；迟到回调不能恢复已关闭会话的确认。
不扩大为新的批量传输框架。

通过条件：用可控延迟触发上传、下载冲突，分别在回调前切账号、切 Bucket、关闭原会话；
确认后只操作原目标或明确拒绝，不能写入新选择的目标。取消不写文件。
用本机 Docker S3 兼容测试服务及隔离账号、文件回读结果，再做 Windows 真实窗口确认框验收；
不访问用户云账号。

验证：`cargo test --locked -p ramag-tool-object-storage --lib`、
`cargo test --locked -p ramag-app object_storage_service` 和对应对象存储集成测试。
回滚只涉及冲突状态、覆盖重试入口、提示和回归测试，不改远端已有数据或账号存储格式。

2026-11-14 已实现原目标绑定。文件选择器、首次传输、冲突状态和覆盖确认共用原账号修订号与
完整挂载点；服务层持有账号读锁核对当前配置后才调用驱动。确认按钮只处理自己的传输编号，
取消按钮不会清理其他待确认传输。关闭和删除账号时清理活动传输及待确认状态，
迟到回调不能恢复已移除的传输。

Windows stable Rust `1.100.0`、MSVC x64 下，应用层对象存储定向测试 `16 passed`；
对象存储界面库 `42 passed`，其中新增 `7` 项使用可控延迟覆盖上传、下载在回调前切换账号或
Bucket、关闭会话、取消及旧传输编号。确认和取消使用真实 GPUI 按钮。
弹窗检查覆盖明暗主题的 `360×240`、`360×640`、`1024×768` 和 `1440×900`，
这些是 Headless GPUI 结果，不是原生窗口证据。账号删除清理测试直接构造待确认状态后，
再执行真实删除确认和服务调用；它不证明冲突弹窗与删除操作的完整原生交互。

本机集成使用 WSL `Ubuntu-24.04` 的 Docker Engine `29.1.3`，
临时容器 `ramag-object-acceptance-20261114` 运行固定版本 RustFS `1.0.5`。
API/控制台端口 `19000/19001` 只映射到本机回环地址；启动后健康检查返回 HTTP 200，
已使用真实 S3 客户端确认专用 A/B Bucket 可访问。
`ramag-infra-object-storage` 的 `s3_compatible_live_round_trip` 和新增
`ramag-app --test object_transfer_target_live` 的精确忽略测试各 `1 passed`。
后者使用真实服务、驱动和临时加密 redb，核对 A/B 同名对象、拒绝覆盖、原目标覆盖上传与下载、
预取消不写入、修订号及挂载点变化拒绝、账号删除拒绝。测试只清理本次唯一前缀下登记的对象；
测试凭据只保留在进程环境，不写文件或日志。COS/OSS 云端流程本轮不适用，不能由 RustFS 结果替代。

已构建专用 `ui-preview -- object_storage` 入口。携带隔离测试配置的窗口启动命令被执行工具策略拒绝，
该调用没有执行，也没有改用其他方式传入凭据。默认设置预览的启动结果不计为对象存储确认框验收；
随后通过下述无凭据入口补齐原生交互。本轮没有监测 GitHub CI。

本轮补充无网络、无真实凭据的 `object-storage-native-preview` 原生验收入口。
它复用生产对象存储视图、应用服务、系统文件选择器和确认框，驱动只提供本次进程的受控测试数据。
该入口只补确认框文案和按钮的真实交互；网络与文件实际结果仍由上述 Docker S3 测试独立证明，
不能把离线原生窗口记为真实云服务窗口。回滚范围仍限本切片的隔离验收入口和对应记录。

同日在 Windows 真实窗口中完成上传和下载的取消、确认各一轮。
生产系统文件选择器选取本轮测试文件或不写入的预览路径，生产确认框完整显示账号、
Bucket、Key、本地路径及原目标说明。取消后确认框关闭；再次确认后任务显示完成，窗口仍可操作。
进程专用日志共记录 `4` 次 `Refuse` 和 `2` 次 `Overwrite`，两次重试的账号、Bucket 和 Key
均与原请求一致。取消操作没有产生 `Overwrite`。离线驱动不访问网络、不读写传输文件；
选定的预览下载文件未创建，原本地哨兵文件 SHA-256 保持不变。
窗口正常关闭后进程退出，临时 redb 已自动删除。日志保留在本机进程专用临时文件中。
原生窗口本轮核对深色主题；明暗主题及边界尺寸矩阵由上述 Headless GPUI 测试覆盖，
切换账号、Bucket 和关闭时的回调顺序由可控延迟测试覆盖，不冒充这些场景的原生操作证据。
真实 S3 读写、文件回读、目标隔离和取消仍由独立 Docker 集成测试证明。
以上结果关闭 `RAMAG-OBJECT-001` 的本轮修复与验收范围。

同日最终工作区检查通过：`cargo fmt --all -- --check`、
`cargo check --locked --workspace --all-targets`、
`cargo clippy --locked --workspace --all-targets -- -D warnings`、
`cargo test --locked --workspace -- --test-threads=1`、主程序与 `ui-preview` 构建、
源码行数和日志约定检查。工作区串行测试汇总为 `2,834 passed / 0 failed / 26 ignored`；
默认忽略项不计为集成通过。最终代码的 A/B S3 集成另以精确过滤和 `--ignored` 重跑得到
`1 passed / 0 failed`，测试对象清理成功。文本通过 UTF-8、LF 和差异检查。
加入离线原生入口后，以上工作区检查再次全部通过，测试数量不变，原生入口构建通过。
验收结束后已核对并正常停止、移除本轮 RustFS 临时容器。
容器没有宿主数据挂载；其 `/data` 使用 `1 GiB` 内存文件系统，两测试 Bucket 和本轮对象随容器移除。
`19000/19001` 监听已关闭，镜像、其他容器和持久数据卷均未删除。

#### 4.8.3 模板展开资源上限

2026-11-14 本轮实施范围：领域层在每段追加前核对字节预算，初始容量不超过预算；
基础设施层复用领域展开入口，继续映射为 `DomainError::InvalidConfig`。
正常展开、缺失变量和未闭合错误保持原行为。直接调用基础设施层时，
空变量名和超过 `256 bytes` 的变量名统一按领域规则返回“变量名无效”，不再使用独立解析规则。
若前段原文或变量已超限，立即返回超限错误，不再继续查找后续缺失变量或未闭合占位符。
回归使用小预算和小型 URL，核对超限不会调用驱动或本地测试服务；不构造耗尽内存的输入。

`RAMAG-API-001` 在追加原文片段和替换值前，用受检长度计算核对 `max_bytes`。
覆盖 Domain `resolve_template` 和基础设施 `expand_template`，避免任一路径先分配超限结果。
可以复用已有领域实现，但不引入新的模板语法或表达式执行能力。

通过条件：重复占位符、原文加替换值、末尾原文、多字节文本、恰好上限和超限均有边界测试；
超限时在追加前返回现有错误，不发送请求。正常展开结果和缺失变量错误保持兼容。
使用小预算测试真实实现，不生成耗尽内存的输入。此切片不修改界面，原生 UI 不适用。

验证：`cargo test --locked -p ramag-domain --lib`、
`cargo test --locked -p ramag-infra-api --lib`、
`cargo test --locked -p ramag-app api_service`。
回滚只涉及两个展开入口、最小调用适配及测试，不改保存的请求和环境变量。

2026-11-14 已完成本切片。Windows x64 MSVC stable Rust `1.100.0` 下，
领域库 `238` 项、API 驱动库 `19` 项和应用服务定向 `11` 项测试通过。
新增回归直接检查超限片段拒绝后字符串内容和容量不变；真实 HTTP 驱动在小型
回环测试服务前拒绝超限 URL，应用服务保存失败历史且不调用驱动、不改原请求或环境。
全工作区串行测试合计 `2,846 passed / 0 failed / 26 ignored`；
格式、全目标编译检查、严格 Clippy、应用构建、源文件大小和差异检查通过。
默认忽略的外部服务测试未计为本机集成通过。本切片无界面变更，原生 UI 不适用。

#### 4.8.4 请求切换与迟到结果隔离

`RAMAG-API-002` 把打开已保存请求作为请求上下文切换处理。
切换时取消原请求及 gRPC 发现，使两个代次失效，并清理旧加载状态和句柄。
迟到结果不能覆盖新请求的响应、提示、目录或环境变量；执行历史是否保存仍由原执行流程负责。

2026-11-14 本轮范围：复用视图生命周期取消入口，在已保存请求回填前统一使旧操作失效；
用真实 `ApiService` 和受控延迟驱动回放迟到成功、错误和发现结果。
现有 `ui-preview` 增加连接本机 Docker HTTP/gRPC 服务的隔离 API 模式，
仅向本次临时存储写入验收请求，不读取用户配置、凭据或工作区。
窗口回归不执行第三方接口或用户请求；回滚包含该验收入口，不涉及用户数据。

通过条件：发送 A 后打开 B，再释放 A 的延迟响应，B 的响应和环境保持不变；
同样覆盖 gRPC 发现、同协议切换、跨协议切换及取消后重试。
使用隔离 API 工作区和本机 Docker HTTP/gRPC 测试服务，做 Windows 真实窗口切换回归。

验证：`cargo test --locked -p ramag-tool-api --lib`、
`cargo test --locked -p ramag-app api_service` 和仓库 `scripts/api-test/` 对应流程。
回滚只涉及上下文切换、取消及回调判断和测试，不清空用户工作区或历史。

2026-11-15 已完成本切片。已保存请求在回填编辑器前使请求和发现代次失效，并设置旧操作的
取消标记。受控测试使用真实 `ApiService`；仅测试构建启用的回调通知标记操作类型、原代次和
是否接受结果。测试先确认旧 UI 回调已被拒绝，再检查响应、提示、环境和历史，不再用固定等待
代替回调完成证据。旧执行记录仍由服务层按原规则保存，不能把旧结果重新写入当前界面。

Windows stable Rust `1.100.0`（`x86_64-pc-windows-msvc`）下，
`ramag-tool-api` 库测试为 `47 passed / 0 failed / 2 ignored`，其中 8 项请求切换回归
覆盖 HTTP/gRPC 同协议、跨协议、只选择但不发送新请求、迟到错误、Collection、
gRPC 发现及取消后重试。`ramag-app api_service` 为 `11 passed`。
工作区串行测试退出码为 0；输出过长，未可靠汇总总数，不引用旧轮次计数。
格式、工作区全目标检查、严格 Clippy、应用构建、隔离预览示例构建、
源文件大小和差异检查通过；新增只选择不发送的测试后，重跑了受影响测试、全目标检查和
严格 Clippy。Cargo 仍提示既有未使用依赖，不将其记为本切片修复。

本机 Docker 集成使用 WSL `Ubuntu-24.04`。HTTP 服务为
`ramag-api-http-test:python-3.12.11-alpine-3.22`，gRPC 服务为
`ramag-api-grpc-test:rust-1.100.0-bookworm`；gRPC 镜像已按锁文件构建。
HTTP、HTTPS、gRPC、gRPC mTLS 及两条代理分别只映射到回环端口
`18089`、`18091`、`18090`、`18092`、`18093`、`18094`。
四个服务及代理容器均健康，HTTP `/health` 返回 healthy。
显式运行 `cargo test --locked -p ramag-tool-api --lib view::docker_tests -- --ignored --test-threads=1`
得到 `2 passed`，覆盖真实驱动的请求与发现，以及四组 HTTP/gRPC 切换后的响应和环境隔离；
`ramag-infra-api` 的 `docker_http`、`docker_grpc` 集成各 `1 passed`。
这些结果与普通库测试中的忽略项分开记录；测试容器保持运行供后续复用。

Windows 真实窗口使用新构建的 `ui-preview api-local dark 1440 900` 和进程专属临时存储，
仅访问上述本机测试服务。Computer Use 已复核 HTTP 和 gRPC 同协议切换、HTTP/gRPC
双向跨协议切换、选择新请求但不发送、gRPC 取消后重试及真实服务发现。切换后旧加载状态清理，
新请求可返回 HTTP 200 或 gRPC ok，测试环境变量保留基准值；只选择新请求时响应保持为空。
没有及时切换、旧请求已经正常完成的尝试不作为迟到隔离证据；确定性迟到发现、
错误与 Collection 顺序由上述受控测试验证，不冒充真实窗口场景。
窗口捕获中出现过超时，恢复后重新取得了目标窗口的操作和结果；不采用其他窗口画面。
预览窗口已正常关闭，进程与本轮临时数据库、监控目录均已清理。
本切片没有修改布局或主题，不把此次功能回归记为全工具视觉验收。

#### 4.8.5 编辑器字段往返保留

`RAMAG-API-003` 在现有编辑器内保留 `timeout_millis`、HTTP query/header 的敏感标记，
以及完整 gRPC metadata 的顺序、重复项和敏感标记。
未提供编辑控件的字段先随请求快照保留，不因打开、发送或保存而恢复默认值或丢弃。
不以本切片为理由重做 API 工作台。

编辑规则：HTTP 未修改的参数文本直接使用原列表；修改后先匹配同名同值的参数，
剩余参数按同名出现顺序保留敏感标记，请求头名称匹配不区分大小写。
新增名称默认不标记为敏感，清空文本删除该参数列表。
gRPC 现有两个输入框只编辑首项，修改时保留该项敏感标记及全部尾项；
同时清空两个输入框只删除首项；存在尾项时，界面明确提示此边界。
本片不新增完整 metadata 列表编辑器。
gRPC 同名多值按协议允许重复，HTTP 请求头仍按现有规则拒绝重复名称。
每次选择请求替换内存快照；切换到与快照不同的协议时，超时使用该协议默认值。
共享认证、TLS 与代理控件保持原有切换行为，不从另一协议快照复制隐藏参数。

通过条件：构造非默认超时、多项 metadata 和敏感参数，执行“加载→不修改→保存/发送”，
比较完整请求字段；再修改一个可见字段，其他字段仍保持。Debug 输出继续隐藏敏感值。
回归覆盖 HTTP 与 gRPC，并在隔离 Windows 窗口中打开、保存和重新读取请求。

验证：`cargo test --locked -p ramag-tool-api --lib`、
`cargo test --locked -p ramag-app api_service`；网络发送行为使用本机 Docker 测试服务核验。
回滚只涉及编辑器字段映射、必要的内存快照及测试，不更改现有持久化格式。

2026-11-15 已完成本切片。编辑器只在参数文本变化后解析列表，
未改动的 HTTP 正文保留原始字节和 Multipart 附加字段；仅修改其他请求头不重建正文。
`ramag-tool-api` 库测试为 `60 passed / 0 failed / 3 ignored`，其中新增 11 项
GPUI 工作区保存回读用例，以及重复查询参数重排和 Multipart 正文保留回归。
领域 API 定向测试 `21 passed`，应用服务定向测试 `11 passed`。
Windows MSVC stable Rust `1.100.0` 下，格式、工作区全目标检查、严格 Clippy、
应用及隔离预览构建均通过。工作区串行测试日志包含 108 条结果摘要，
合计 `2,869 passed / 0 failed / 28 ignored`；默认忽略项不计为集成通过。
源文件大小、UTF-8/LF、文档结构及差异检查通过。

本机 Docker 集成复用 WSL `Ubuntu-24.04` 中健康的 HTTP、gRPC 和两条代理容器。
HTTP 镜像为 `ramag-api-http-test:python-3.12.11-alpine-3.22`，
gRPC 镜像为 `ramag-api-grpc-test:rust-1.100.0-bookworm`；
HTTP、HTTPS、gRPC、gRPC mTLS 和两条代理只监听回环端口 `18089` 至 `18094`。
显式运行 `view::docker_tests -- --ignored --test-threads=1` 得到 `3 passed`，
包含新增加密 Redb 工作区加载、保存回读和真实 HTTP/gRPC 发送。
HTTP 回显验证重复查询参数与请求头，gRPC 调用成功；完整 metadata 与超时由
发送前后构造结果及持久化记录的字段比较验证，不声称服务端已逐项回显 metadata。
驱动 `docker_http`、`docker_grpc` 各 `1 passed`；四个服务及代理容器保持运行供后续复用。

Windows 真实窗口使用本次构建的 `ui-preview api-local dark 1440 900` 和隔离临时存储。
Computer Use 核对 HTTP 查询参数、请求头、保存及 HTTP 200 响应；gRPC 请求保存后切换
到其他请求、重新打开并发送得到 `ok`。随后仅修改消息字段，保存、切换、重开及实际回显
均保留新消息；浅色和深色主题的 metadata 编辑范围提示均已核对。
超时、敏感标记与未显示的 metadata 尾项不由窗口画面证明，完整字段由上述 GPUI
构造结果及保存回读测试比较。窗口正常退出，本次临时数据库和监控目录已自动清理。
此记录只说明本片功能回归，不表示全工具布局与视觉统一已开始或完成。

#### 4.8.6 容器平台及页面切换

`RAMAG-CONTAINER-001` 在平台或页面上下文变化时，使不再适用的请求失效。
按实际作用域处理概览、列表、详情、Registry 和日志的代次、取消及加载状态；
回调只能更新所属平台、页面和端点。优先使用现有状态，不为所有工具建立通用异步框架。

通过条件：延迟 Docker 概览后切 Kubernetes，旧结果不能恢复 Docker 卡片、连接或清除新页面提示；
延迟详情后切 Logs，旧结果不能恢复详情或写入旧错误；再切回原页仍能刷新并结束加载。
在本机 WSL Docker 中读取测试容器，补 Windows 真实窗口切换回归；不新增 Kubernetes 功能。

验证：`cargo test --locked -p ramag-tool-container --lib`、
`cargo test --locked -p ramag-app container_service` 和对应 Docker 只读集成测试。
回滚只涉及视图切换、请求状态和测试，不操作用户容器或数据卷。

2026-11-15 本轮实施范围：复用容器视图现有请求编号，在平台、页面、Docker 地址和
Registry 配置变化时使旧请求失效，结束不再适用的加载状态并取消日志与指标读取。
Kubernetes 页面不向 Docker 服务发起查询。回归测试等待实际 UI 回调被拒绝的通知，
不以驱动返回或固定等待代替；原生预览只接入明确配置的本机测试端点。
先运行容器视图、应用服务定向测试，再执行第 6 节默认 workspace 检查。
本机 Docker 只读查询和 Windows 真实窗口切换分别记录，不创建或修改用户容器。

2026-11-15 已完成本切片。平台、页面、Docker 地址及 Registry 地址或 HTTP 策略变化，
均使旧请求编号失效，结束旧加载状态，并取消已持有的日志和指标读取。
Kubernetes 页面不再调用 Docker 查询，且不显示 Windows Docker 连接建议。
容器视图测试 `49 passed`，其中新增九项 GPUI 上下文回归和两项端点状态回归；
测试分别覆盖旧概览成功及失败、旧列表、旧详情成功及失败、Registry 地址和策略变化、
日志与指标取消，以及 Kubernetes 提示。旧回调被拒的结果来自实际 GPUI 回调通知。
应用服务定向测试 `10 passed`。默认 workspace 串行测试以 `exit 0` 结束；
workspace 全目标编译、全目标严格 Clippy、格式、源码行数、日志规范及差异检查通过。
`ramag-bin` 和 `ui-preview` Debug 构建通过。环境为 Rust `1.100.0`、
`x86_64-pc-windows-msvc`、Visual Studio 18 2026 x64；Cargo 仍报告已有未使用依赖提示，
本片没有降低 lint 等级或隐藏提示。

Docker 验收使用 WSL `Ubuntu-24.04` 的 Docker Engine `29.1.3`，已有
`ramag-api-http-test:python-3.12.11-alpine-3.22` 测试容器保持 `healthy`，
端口 `127.0.0.1:18089/18091`。Windows 通过本轮临时 named pipe 转接 WSL
`docker system dial-stdio`；转接器只允许 GET，已核对写请求返回 `405`。
`container::tests` 两项通过，包含真实服务读取概览、筛选该测试容器、详情及日志。
没有创建、重启、修改或删除容器和数据卷，也没有更改 Docker 监听或使用 SSH 凭据。
临时转接器在本轮结束时关闭，既有测试容器继续保留。

Computer Use 在 Windows 隔离预览窗口中核对深色 `1440x900` 和最终构建的浅色
`1024x768`：显式延迟三秒后读取真实 Docker 数据；刷新时切 Kubernetes，再切资源页，
旧概览未恢复 Docker 卡片或连接；返回 Docker 后重新读取并结束加载。
深色窗口还核对测试容器详情刷新后切日志页，旧详情未重开、错误未写入日志页；
窗口均正常退出，进程专属临时数据已清理。原生最小尺寸以下只采用现有 headless
边界测试，不宣称小屏或 Linux/macOS 原生窗口通过。本次没有开始全工具换肤、发布或监测 CI。

#### 4.8.7 可选采样特性严格检查

`RAMAG-QUALITY-001` 将 profiling 测试中的可失败准备改为显式错误传播或匹配，
不降低 lint 等级，不添加批量 `allow`，不修改正常采样、动画或渲染行为。
在三平台现有质量流程中补充 `ui-profiling` 的严格检查与定向测试。

通过条件：默认 workspace 检查继续通过，可选特性的 14 个 `expect_used` 全部消除，
定向 7 项测试仍通过；新增 CI 入口的实际运行结果只在 release 或用户要求时核对。
此切片仅改变测试和检查配置，原生 UI 与 Docker 集成不适用。

验证：`cargo clippy --locked -p ramag-ui --features ui-profiling --all-targets -- -D warnings`、
`cargo test --locked -p ramag-ui --features ui-profiling --lib profiling::tests -- --test-threads=1`，
并保留 `cargo check --locked -p ramag-bin --features ui-profiling --examples`。
回滚只涉及 profiling 测试、对应 CI 步骤和说明。

2026-11-15 已完成本项。Windows x64 使用 stable Rust `1.100.0` 和 MSVC 环境，
可选特性严格 Clippy、7 项定向测试和示例编译检查通过；工作区格式、全目标检查、
严格 Clippy、串行测试、应用构建及源码行数检查通过。工作区测试汇总为
`2,880 passed / 0 failed / 28 ignored`；未设置外部服务测试变量，依赖这些变量
而提前返回的测试不计为本地服务集成验收。工作流 `actionlint` 和差异检查通过；
Linux、macOS 和 Windows 的新增 CI 步骤尚未核对运行结果。
Cargo 对现有未使用依赖输出 manifest 警告；上述 Clippy 命令的退出码均为 0。
此切片不涉及运行时 UI 或服务集成，真实窗口和 Docker 验收不适用。

### 4.9 2026-11-07 UI 更新后的真实窗口验收

使用 Windows MSVC Debug 构建 `target/debug/ramag.exe`，通过 Computer Use 操作真实窗口。
验收使用隔离目录 `.ramag/ui-acceptance/sqlite-query-20261106/data` 和
`.ramag/ui-acceptance/sqlite-query-20261106/system`，未使用用户默认配置。窗口关闭后未保留
Ramag 进程。

- 首页在约 `1200x773` 窗口显示四列工具卡片。标题、描述、管理入口和拖拽把手保持同一视觉层级；卡片宽高与源码中的 `GOLDEN_RATIO` 计算一致，阴影、边框和悬停反馈可见。原有响应式网格未改变。
- SQLite `query_records` 结果页的列过滤和行过滤控件使用统一外框。两者之间没有红框所示的垂直分隔条，单行过滤控件内没有内部垂直滚动条。查询、排序、事务、DDL、比较和导出入口保持同一工具栏基线。
- 结果表头 `id integer` 可用鼠标拖选并通过 `Ctrl+C` 复制；系统剪贴板读回完整字符串 `id integer`。DDL 只读查看器标题 `main.query_records` 也可拖选并复制，剪贴板读回完整字符串。该结果覆盖表头和 DDL 标题的真实窗口复制路径。
- SQLite 的 `Virtual views` 红色提示仍表示驱动未实现 `list_virtual_views`。这是源码定义的“不适用”状态，不是本轮布局或样式回归；本轮未修改该功能。

本轮没有源码变更。Windows Debug 真实窗口验收通过；Linux 编译和 Linux/macOS 测试按本计划的 WSL 与 GitHub CI 边界处理，本轮不重复执行。

### 4.10 2026-11-07 SQLite 结构迁移修复和真实窗口回读验收

本轮使用提交 `d47d8b22` 的 Windows MSVC Debug 构建
`target\\x86_64-pc-windows-msvc\\debug\\ramag.exe`，并使用隔离目录
`.ramag/ui-acceptance/sqlite-query-20261106/data` 和
`.ramag/ui-acceptance/sqlite-query-20261106/system`。源表为 SQLite
`query_records`，包含 `sort_value` 索引；验收没有读取或修改用户数据库。

- 修复前的 SQLite 迁移预览使用 `CREATE INDEX "idx" ON "main"."table"`，真实窗口执行返回
  `near ".": syntax error`。SQLite 要求索引名可以带数据库名，但 `ON` 后的表名不能带同一数据库限定。
- `d47d8b22` 将 SQLite 普通索引和唯一索引生成为
  `CREATE INDEX "main"."idx" ON "table" (...)`，并保留带点表名的独立标识符转义；新增回归测试覆盖该 SQL。
- 同一 SQLite 文件中的源表和目标表不能复用索引名。为避免把源表索引删除或改名，真实窗口通过独立的
  `sqlite-query-target-20261107` SQLite 文件创建目标表，再从源连接跨连接比较。比较结果显示目标缺少
  `sort_value`、`amount`、`payload` 和 `query_records_sort_idx`；迁移预览显示 4 条语句、0 条删除或修改语句。
- 人工确认后迁移成功。审批记录显示目标连接执行 4 条 SQLite 语句，随后重新打开结构比较，列和索引均无差异，
  页面显示“结构已一致”。目标表、临时连接和目标数据库文件均已清理，应用进程已关闭。
- Windows 本地验证通过：`cargo fmt --all -- --check`、
  `cargo test --locked -p ramag-tool-dbclient --lib schema_migration -- --test-threads=1`（21 项）、
  `cargo clippy --locked -p ramag-tool-dbclient --lib --all-targets -- -D warnings`、
  `cargo test --locked -p ramag-infra-sqlite --lib sqlite_driver_round_trips_queries_and_metadata -- --test-threads=1`、
  `cargo build --locked --target x86_64-pc-windows-msvc -p ramag-bin`。
- Linux 只按约定使用 WSL `Ubuntu-24.04` 编译：`cargo build --locked --workspace --all-targets`，
  stable Rust `1.99.1`、`x86_64-unknown-linux-gnu`，耗时约 `5m42s`，exit code 为 `0`；Linux 测试不在本机执行。

本项关闭 `A-UI-REAL-1` 的适用组合缺口。SQLite 的 `Virtual views` 仍按驱动未实现能力标记为不适用；
MongoDB/Redis 的 SQL 事务、DDL 和结构迁移仍按源码能力标记为不适用。后续主线只保留可见反馈性能证据、
Linux/macOS 原生平台验收和触发式发布评估。

### 4.11 2026-11-07 Release UI 更新后的同步录像验收

本轮使用 Windows MSVC Release 构建和真实窗口。环境为 Windows 11 Pro for Workstations、NVIDIA GeForce RTX 3060、
`2560×1440`、系统报告刷新率 `59Hz`；Ramag 窗口区域约 `1445×934`，采集输出为 `960×620`。应用没有读取或修改
系统剪贴板、数据库、设置值或用户凭据。

- 录像 `.ramag/ui-acceptance/visible-feedback-20261107f.mp4` 通过 `ffprobe` 校验，时长 `44.9s`，窗口区域采集有效。
  同步操作记录保存在 `.ramag/ui-acceptance/visible-feedback-20261107f.events.json`，包含系统监控的 CPU、内存、GPU、
  磁盘、网络、功耗、温度、进程和概览标签切换，以及首页和系统监控之间的往返切换，共 `33` 次操作；最后保持空闲
  `10s`，随后关闭窗口。Computer Use 状态确认 Ramag 进程退出，临时 ffmpeg 进程已清理。
- Release `ui-profiling` 原始日志为 `.ramag/ui-acceptance/visible-feedback-20261107e.ramag.log`。日志记录
  `242` 个输入事件、`344` 个 draw、`342` 个同窗口 Presented 边界，`input_p95_us=347`、`draw_p95_us=10200`、
  `present_p95_us=1060`，`journal_lost=0`、`duration_samples_dropped=0`、`overflow=false`，没有跨窗口或无效呈现关系。
- 录像输出的 `avg_frame_rate=2890/449`，约 `6.44fps`，单帧间隔约 `155ms`。窗口画面差异原始数据保存在
  `.ramag/ui-acceptance/visible-feedback-20261107f-diffs.json`，按输入时间计算的 33 次首次变化估计和统计保存在
  `.ramag/ui-acceptance/visible-feedback-20261107f-latency.json`；估计中位数约 `296ms`、p95 约 `453ms`、最大约
  `484ms`。该估计受低帧率量化影响，不能作为精确的点击到可见反馈 p95，也不能替代显示合成器时间；它只能说明
  当前采集方案不能证明 `100ms` 条件已满足。
- 本轮没有发现可单独归因于动画时长的稳定瓶颈，没有修改动画或渲染代码。`RAMAG-UI-001AC-2` 继续保持进行中，
  下一步需要单独提高窗口录像帧率或接入显示合成器追踪，再判断是否需要让动画和页面更新更流畅。

补充尝试使用 NVIDIA NVENC 和 Windows Desktop Duplication 提高录像帧率。NVENC 录像
`.ramag/ui-acceptance/visible-feedback-20261107g.mp4` 通过 `ffprobe` 校验，时长约 `44.97s`、`575` 帧、
输出 `1280×828`、`avg_frame_rate=17250/1349`（约 `12.79fps`）。应用日志记录 `202` 个输入事件、`202` 个 draw、
`201` 个同窗口 Presented 边界，`input/draw/present p95` 为 `0.305/10.342/1.124ms`，无日志丢失或溢出。
由于采集启动晚于应用，录像与前 `22` 次操作重叠；这次硬件编码诊断的首次画面变化估计 p95 约 `247ms`，
仍不能满足或证明 `100ms` 条件。`visible-feedback-20261107g.events.json`、
`visible-feedback-20261107g-diffs.json` 和 `visible-feedback-20261107g-latency.json` 保存原始记录。

同一窗口区域尝试 `ddagrab`（Desktop Duplication API）时，ffmpeg 停在输入初始化且没有生成帧；
已确认进程路径后结束该临时采集进程，没有把这次失败当作应用故障。当前 Windows 会话没有可用的显示合成器
时间证据。随后尝试启动 Windows Performance Recorder 的 `DesktopComposition.light` 和 `GPU.light` 配置，
因系统策略错误 `0xc5585011` 拒绝启用性能追踪；`wpr -status` 确认没有残留录制。`RAMAG-UI-001AC-2`
继续保持进行中。

随后把 GDI/NVENC 窗口区域缩小为 `960x700` 再试，输入仍只有约 `13fps`；ffmpeg 在停止时未完成 MP4
索引，因此不保留为有效录像证据。该实验只说明当前会话的桌面采集瓶颈不是窗口区域大小，`RAMAG-UI-001AC-2`
仍需显示合成器追踪或可用的高帧率同步录像。

### 4.12 2026-11-07 Release UI 真实窗口回归验收

在同一台 Windows 开发机上重新启动 `target/x86_64-pc-windows-msvc/release/ramag.exe`，使用 Computer Use
获取真实窗口状态和截图。窗口可启动并显示首页工具卡片。首页卡片可进入系统监控，系统监控的概览、CPU、内存、
GPU、磁盘、网络、功耗、温度和进程共 `9` 个标签页均可切换。每个页面都显示对应的数据卡片或表格，数值和历史
图表在观察期间持续刷新；温度页对不可用的 CPU 传感器显示“不可用”，同时保留可用的 GPU 温度数据。返回首页后，
工具卡片网格和左侧导航保持可见，窗口可以正常关闭，Ramag 进程退出。

本次验收没有发现页面空白、标签页卡死、窗口布局跳变或退出失败。该结果证明当前发布构建的主要 UI 流程可用，
不等同于点击到可见反馈 `100ms` 的性能结论；`RAMAG-UI-001AC-2` 仍需显示合成器时间或更高帧率同步录像，
且不通过减少动画时长替代流畅度验收。

### 4.13 2026-11-07 `v0.9.2` 发布资产验证

Desktop Release run `42289929133` 已完成且结论为 `success`。Linux x86_64、macOS 和 Windows 打包任务，
以及 `Publish GitHub Release` 任务均成功。Release [v0.9.2](https://github.com/bruceblink/ramag-platform/releases/tag/v0.9.2)
为正式版本，发布时间为 `2026-11-06T21:30:44Z`；附注标签 `v0.9.2` 解析到提交 `37ae32b5`。

- 公开资产共 `11` 个：5 个安装包、4 个从 `v0.9.1` 生成的差分包、`SHA256SUMS.txt` 和 `update-manifest.json`。
- 下载全部 9 个二进制及差分资产后，按 `SHA256SUMS.txt` 逐项重算，`9/9` 个摘要匹配；没有缺失或多余的校验记录。
- `update-manifest.json` 的版本为 `0.9.2`、标签为 `v0.9.2`，包含 5 个安装包；清单中的名称和大小与 GitHub Release 资产一致。

本项关闭 `RAMAG-RELEASE-001` 的 `v0.9.2` 发布验证。后续发布仍需使用新的版本提交和标签；
不会移动或覆盖已公开标签。Linux/macOS 原生窗口、系统凭据和独立测试账户验收仍属于
`RAMAG-PLATFORM-001`，不由发布资产核对替代。

### 4.14 2026-11-07 跨平台系统凭据与原生窗口验证入口

为补充 `RAMAG-PLATFORM-001` 的系统凭据证据，新增被 `#[ignore]` 标记的
当时的 `crates/ramag-infra-storage/tests/keyring_round_trip.rs`。普通 `cargo test` 不运行该测试，
避免改动开发机用户的 Keychain 或 Secret Service；测试创建主密钥、读取并比较同一主密钥，
再删除条目并核对缺少主密钥时的停止错误。Linux Secret Service 在条目不存在时可能返回后端的“no result found”，
因此测试不再把空条目的前置删除作为前提，避免把服务的空状态误判为失败。

- Linux Desktop CI 安装 `dbus-x11` 和 `gnome-keyring`，在临时 `dbus-run-session` 中启动 Secret Service，
  使用临时随机口令运行 `gnome-keyring-daemon --components=secrets --daemonize --unlock` 解锁登录 keyring，
  再使用 `--ignored` 执行测试。随机口令只在该 shell 中使用，不写入日志或仓库。
- macOS Desktop CI 使用运行器的 Keychain，使用 `--ignored` 执行同一测试。
- `ramag-bin/examples/ui-preview.rs` 增加 `--smoke` 模式：创建真实窗口，保持 `2s` 后退出；Linux CI
  使用 Xvfb，macOS CI 使用运行器窗口服务，分别记录启动和退出结果。该模式不读取用户配置或系统凭据。
- Windows 本机适用验证已通过 `ramag-infra-storage` 的 `78` 项单元测试和严格 Clippy；本轮没有执行 Linux 测试，
  也没有修改正常启动或凭据存储实现。

上述为入口加入时的历史记录。2026-11-07 审查确认当时的测试使用生产主密钥名称，
`RAMAG-STORE-001` 已于 2026-11-14 移除旧测试和生产删除入口；
不得在历史版本中手动执行该测试。当前隔离测试的命令和平台证据见第 4.8.1 节。
历史测试入口不计为测试隔离验收通过。

当前没有把普通开发的 GitHub CI 运行作为执行步骤。发布 release 或用户明确要求平台核对时，
再读取一条完整的 Desktop CI 运行并记录仓库、提交、运行编号、job 和失败阶段。Linux/macOS 系统凭据、原生窗口 Smoke、
退出重启回读和独立测试账户仍需按平台取得对应证据，CI 凭据测试和 Smoke 测试不能替代真实窗口步骤。

### 4.15 更新下载反馈打磨

更新页原先只显示下载字节数，没有给出百分比和视觉进度。已校验下载后的操作文案“安装安装包”也不够明确。
本切片只调整更新页的反馈层，不改变更新服务的下载、摘要校验、取消和安装调用。

- 当驱动提供总大小时，页面显示下载百分比和有界进度条。下载量超过总大小时按 `100%` 显示，避免进度条溢出。
- 总大小为零时保留“正在准备下载”，不显示虚假的百分比。
- 下载完成后按钮显示“安装更新”，保留已校验提示和打开目录入口。
- `360×640`、`1024×768` 和 `1440×900` 的更新页布局均保持在内容区域内。

验证命令为 `cargo fmt --all -- --check`、`cargo test --locked -p ramag-ui --lib settings_view::update::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-ui/src/settings_view/update.rs`、对应测试和本节记录。

2026-11-09 已完成本切片。下载总大小已知时显示有界百分比和进度条；总大小未知时继续显示准备状态；完成后按钮显示“安装更新”。
`cargo fmt --all -- --check`、`cargo test --locked -p ramag-ui --lib settings_view::update::tests -- --test-threads=1`
和 `cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings` 均通过，共 5 项更新页测试通过。

### 4.16 设置导航可访问性

设置页导航入口原先使用可点击容器，缺少稳定的按钮语义和键盘焦点反馈。该切片只补充通用交互语义，
不改变导航页面、布局尺寸或鼠标点击回调。

- 每个入口声明 `Button` 角色和对应页面标题，辅助技术可以区分“系统”“数据库”等入口。
- 入口加入键盘焦点顺序和焦点可见样式，桌面纵向导航和窄窗口横向导航都使用同一入口结构。
- 现有悬浮样式、选中背景、更新提示和 `settings-page-*` 调试标识保持不变。

验证命令为 `cargo fmt --all -- --check`、`cargo test --locked -p ramag-ui --lib settings_view::pages::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-ui/src/settings_view/pages.rs`、对应测试和本节记录。

2026-11-09 已完成本切片。设置导航入口现在声明 Button 角色、稳定的辅助技术标识和页面标题，支持 Tab 焦点顺序以及 Enter/Space 激活，
焦点状态使用现有主题色的半透明背景反馈。`cargo fmt --all -- --check`、`cargo test --locked -p ramag-ui --lib settings_view::pages::tests -- --test-threads=1`
和 `cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings` 均通过，共 4 项设置导航测试通过。

### 4.17 工具可见性开关可访问性

工具可见性设置页的 Home 和侧边栏开关原先没有包含工具名称的辅助技术标签，开关组和实际控件还复用了同一个调试标识。
本切片补充作用面和工具名称，并分离组标识与控件标识。

- Home 开关显示为“`<工具名> 的首页入口`”，侧边栏开关显示为“`<工具名> 的侧边栏入口`”。
- 组容器使用 `settings-tool-*-*-group` 标识，Switch 保留自身的 `settings-tool-home-*` 或 `settings-tool-sidebar-*` 标识。
- 现有开关状态、持久化和 Home/侧边栏独立切换行为保持不变。

验证命令为 `cargo fmt --all -- --check`、`cargo test --locked -p ramag-ui --lib tool_visibility::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-ui/src/tool_visibility.rs`、对应测试和本节记录。

2026-11-12 已完成本切片。工具可见性测试 2 项通过，覆盖 Home/侧边栏独立切换及 `360×640`、`1024×768`、`1440×900` 布局边界。
严格 Clippy、格式检查和差异检查均通过。

### 4.18 插件存储失败隔离验收

插件宿主初始化前会读取普通设置和敏感设置。此前已有存储层单元测试，但没有验证宿主在读取或解封失败时是否阻止插件回调并移除工具入口。
本切片增加宿主级测试存储，覆盖普通设置读取失败和秘密解封失败。

- 两类失败都生成 `PluginLifecycleStage::Initialize` 诊断。
- 插件的 `initialize` 回调不执行，插件状态变为 `Failed`，注册表不再保留失败工具入口。
- 失败消息保留存储错误原因，后续插件继续按注册顺序处理。

验证命令为 `cargo fmt --all`、`cargo test --locked -p ramag-app --lib plugin_lifecycle::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --lib --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-app/src/plugin_lifecycle_tests.rs` 与本节记录。

2026-11-12 已完成本切片。插件生命周期定向测试 15 项通过，包含设置快照读取失败和秘密解封失败的宿主级隔离验收。

### 4.19 插件开发手册基线同步

插件开发手册头部仍写入 `0.8.0`，而当前 workspace 和主线开发计划使用 `0.9.2`。这会让阅读者误判接口文档对应的代码版本。
本切片只更新手册适用基线和维护日期，保留静态插件范围、排除项和接口正文。

验证内容为 `Cargo.toml` 版本与手册版本一致、Markdown 结构检查、UTF-8/LF 检查和 `git diff --check`。
Rust 编译、UI 操作和 Docker 集成测试不适用。回滚范围只包括 `docs/05-plugin-development-guide.md` 的头部和本节记录。

2026-11-12 已完成本切片。手册适用基线已同步为 `0.9.2`。

### 4.20 可安装插件清单与本地状态

用户明确要求插件系统向 VS Code 和 Zed 的可安装模式演进。当前切片先建立包元数据和本地状态边界，后续再接入进程外运行时。

- `PluginPackageManifest` 保存插件 ID、SemVer 版本、宿主 API、`process` 运行时、相对入口、声明能力和 SHA-256 摘要。
- 清单校验拒绝不支持的格式/API、路径穿越、绝对路径、未知或重复能力、无效版本和非小写 64 位摘要。
- `PluginInstallationStore` 使用 `installed.json` 保存 `installed`、`enabled`、`disabled` 和 `quarantined` 状态，并限制记录数量、错误长度和文件大小。
- 状态文件使用同目录临时文件、完整写入、同步和替换；读取时重新校验所有清单。存储操作使用进程内互斥，避免并发状态更新丢失。
- 组合根在启动时读取状态并注入插件设置页。页面显示名称、ID、版本、API、运行时、状态和最近错误；设置页支持启用和禁用操作，操作通过 `PluginInstallationStore` 原子保存并立即回显。启用状态只表示本地状态，不启动外部进程。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-domain --lib traits::plugin::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --lib plugin_installation::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-domain --lib --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-app --lib --all-targets -- -D warnings`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics -- --test-threads=1`、
`cargo check --locked -p ramag-bin --all-targets`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-bin --bin ramag --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括插件包清单、安装状态存储、依赖锁文件、组合根、设置页和本节记录。

2026-11-13 已完成本切片。清单测试 12 项、安装状态测试 4 项、插件设置页测试 3 项通过，新增启用→禁用和状态文件回读验收；workspace 组合编译和严格 Clippy 通过。进程外 IPC、签名、沙箱、原子包安装、更新回滚、远程目录和真实插件窗口仍未验收。

### 4.21 进程外插件协议基础

本切片为下一阶段的独立插件进程建立纯协议边界。协议层只负责帧编解码和消息校验，不创建子进程、不执行入口、不读取凭据，也不负责沙箱。

- 使用 4 字节小端长度前缀；长度先校验，再按 `8 MiB` 上限分配帧内容。
- JSON 信封支持 `hello`、`ready`、`invoke`、`response` 和 `shutdown` 五类消息。
- 握手校验协议版本、插件 ID、宿主 API、能力集合和宿主帧上限；入口调用校验请求 ID、入口 ID 和 `4 MiB` 输入上限。
- 二进制输入和输出使用 base64；响应输出最多 `1 MiB`，失败摘要最多 `512` 字节，并要求成功标志与错误字段一致。
- 异步读写助手将截断、I/O 失败和协议错误转换为确定错误，后续进程宿主再增加超时、崩溃隔离和状态隔离。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_process_protocol::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --lib --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-app/src/plugin_process_protocol.rs`、对应测试、依赖清单/锁文件和本节记录。

2026-11-13 已完成本切片。协议测试 8 项通过。真实子进程握手、超时、崩溃恢复、签名、沙箱、安装回滚和 Windows 进程树清理仍未验收。

### 4.22 进程外插件宿主最小闭环

本切片把协议层接入真实子进程。宿主只启动清单指定的包内入口，先完成握手，再允许入口调用；失败会结束当前会话，调用方可以根据错误更新安装状态。

- 包根必须是绝对普通目录，入口必须是包内普通文件；绝对路径、父目录、符号链接和包外路径都会被拒绝。
- 进程使用直接 `Command` 启动，清空继承环境，只保留 `PATH`、Windows `SystemRoot` 和协议所需的三个 `RAMAG_PLUGIN_*` 环境变量。
- 启动阶段使用握手超时；调用阶段串行读取响应并使用 `60s` 默认超时；超时、协议错误和请求 ID 不匹配会终止会话。
- 关闭使用 `1s` 默认等待，stderr 只保留 `16 KiB` 尾部，供诊断页面读取；正常禁用和失败隔离仍由上层安装状态存储负责。
- `ramag-plugin-helper` 仅用于跨平台真实进程验收，不是 Ramag 主程序入口。启动前会按安装器相同规则重新核对包摘要；签名验证、沙箱和进程组/Job Object 子孙进程清理仍未实现。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_process::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --test plugin_process -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-app/src/plugin_process.rs`、对应测试、协议辅助进程、Tokio 特性和本节记录。

2026-11-13 已完成本切片。进程宿主单元测试 4 项和真实辅助进程测试 1 项通过。第三方插件包、Windows 进程树清理和真实窗口验收仍未完成。

### 4.23 插件包目录安装

本切片把清单和进程宿主之间的包目录边界固定下来。输入是已经解包的本地目录，安装器不下载、不执行入口，也不把凭据传入插件。

- 清单文件固定为 `plugin.json`，大小限制为 `128 KiB`；清单先执行 API、版本、能力和入口校验。
- 包摘要使用稳定的相对文件路径和文件内容计算 SHA-256，清单文件不参与自身摘要；总文件内容限制为 `64 MiB`。
- 源目录、包目录和每个包内路径拒绝符号链接；源目录不能位于包目录内，入口必须是包内普通文件。
- 包版本目录先复制到临时目录，再备份旧版本并替换；状态记录写入失败时恢复旧版本目录。
- 当前输入是本地解包目录；受限本地 `tar.gz` 归档由 `RAMAG-PLUGIN-ARCHIVE-001` 负责。远程下载、签名验证、升级回滚记录和远程市场另行实现；卸载清理由 `RAMAG-PLUGIN-UNINSTALL-001` 负责。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_installer::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings` 和 `git diff --check`。
回滚范围只包括 `crates/ramag-app/src/plugin_package_installer.rs`、对应测试和本节记录。

2026-11-13 已完成本切片。包安装测试 4 项通过，覆盖有效安装、摘要不匹配、源目录边界和符号链接拒绝。

### 4.24 本地插件卸载与目录清理

本切片补齐本地安装生命周期的卸载动作。卸载只处理已经存在的安装状态和对应版本目录，不启动插件进程，不删除其他插件或其他版本。

- 卸载前重新读取并校验安装状态，根据插件 ID 和清单版本定位包目录；插件 ID 目录、版本目录和规范化路径必须位于包根目录内，符号链接和目录外路径均拒绝。
- 先把版本目录改名为同级临时备份，再调用 `PluginInstallationStore` 删除状态；状态删除失败时恢复原目录。
- 备份目录清理失败时尝试恢复目录和安装状态；成功后只删除空的插件 ID 目录，不影响其他版本。
- 安装与卸载共享进程内操作互斥，避免同一安装器实例并发替换或删除目录。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_installer::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings` 和 `git diff --check`。
测试覆盖有效卸载、未知插件、缺失包目录、符号链接拒绝、保留其他版本，以及设置页确认后状态和目录回读。

2026-11-13 在 macOS 隔离调试应用中完成真实窗口验收。使用隔离数据目录和插件状态目录预置 `demo.package` `1.0.0`；设置页显示插件名称、版本、API、运行时和“禁用/卸载”按钮。点击“禁用”后按钮变为“启用”，`installed.json` 回读为 `disabled`；再次启用后回读为 `enabled`。点击“卸载”先显示“取消/确认卸载”，确认后插件行消失，页面显示“暂无可安装插件”，状态文件变为空数组，版本目录已删除。测试插件入口未启动。远程目录、签名验证、沙箱和升级回滚记录仍未验收。

### 4.25 启动前包摘要核验

本切片修复安装后包文件被替换仍可能启动的问题。进程宿主在解析入口并创建子进程前，复用 `PluginPackageInstaller` 的稳定路径和内容摘要规则重新计算包摘要；摘要与 `PluginPackageManifest.package_sha256` 不一致时直接返回错误，不启动入口。

- 摘要计算继续排除 `plugin.json` 自身，保留相同的相对路径顺序、文件内容和 `64 MiB` 内容上限。
- 摘要计算失败或摘要不一致都发生在 `Command::spawn` 之前；不会创建插件进程，也不会进入握手。
- 一致摘要的真实辅助进程测试继续覆盖握手、回显调用和关闭；篡改后摘要测试确认入口不会被启动。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_process::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --test plugin_process -- --test-threads=1`、
`cargo test --locked -p ramag-app --lib plugin_package_installer::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings` 和 `git diff --check`。
2026-11-13 已完成本切片。进程宿主测试 5 项、真实辅助进程测试 1 项和包安装器测试 9 项通过。签名验证、沙箱、进程组/Job Object 和资源配额仍未实现。

### 4.26 插件设置页错误反馈

插件设置页原先把状态保存失败、卸载失败和安装记录中的最近错误显示为普通红色文本。错误原因缺少统一的视觉层级和稳定的测试选择器，窄窗口下也无法用相同结构检查错误反馈边界。

本切片复用设置页错误状态卡。状态卡包含错误图标、错误标题、边框和浅色背景；插件操作错误使用 `plugin-installations-error` 选择器，插件最近错误使用包含插件 ID 的选择器。错误反馈只改变显示，不改变状态存储、卸载和恢复逻辑。

验证覆盖明暗主题和 `360×520`、`1024×520`、`1440×520` 窗口。错误状态卡和最近错误卡均保持在“已安装插件”区域内，错误原因保持可读。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断定向测试 5 项通过。真实窗口未重复操作错误反馈卡，当前证据为 headless GPUI 布局测试。

### 4.27 受限本地 `tar.gz` 包安装

此前安装器只接受已经解包的本地目录，用户不能直接把一个插件归档交给安装器。该切片增加 `PluginPackageInstaller::install_from_archive`，只处理本地 `tar.gz` 文件，不下载、不执行归档中的入口。

- 先读取归档快照并限制压缩后文件大小为 `64 MiB`，源路径必须是绝对路径、普通文件且不能是符号链接。
- 先扫描全部条目，再进行第二遍解包。条目路径必须是相对普通路径，拒绝父目录、根路径、重复路径、符号链接、硬链接、FIFO、设备文件和其他特殊类型。
- 条目数最多 `1024` 项，解包内容最多 `64 MiB`。扫描结果与第二遍解包结果必须一致，解包目录使用包目录同级的临时目录。
- 解包完成后复用目录安装器读取 `plugin.json`、核对包摘要、原子替换版本目录和写入 `installed.json`。临时目录由清理守卫回收；清理失败只记录诊断，不把已完成的安装伪报为失败。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_archive::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。有效归档安装、路径穿越、符号链接/硬链接/FIFO、重复路径、条目数量、解包大小、相对归档路径和归档符号链接测试通过。远程下载、签名验证和沙箱仍未完成。

### 4.28 设置页本地归档安装入口

本切片把 `PluginPackageInstaller::install_from_archive` 接入插件设置页。用户点击“安装本地归档”后选择 `.tar.gz` 或 `.tgz` 文件，文件选择和安装任务在后台执行，设置页保持可响应。

- 安装开始后按钮显示“安装中…”并禁用，避免同一页面重复提交归档。
- 用户取消文件选择时不修改现有安装状态；归档安装成功后按插件 ID 替换已有行或追加新行，并复用安装器已经写入的 `installed.json`。
- 归档校验或状态保存失败时保留当前插件列表，在页面显示统一的“插件操作失败”状态卡和错误原因。
- 安装按钮使用稳定选择器 `plugin-installation-install-archive`，便于布局和辅助测试验证。

验证覆盖明暗主题和 `360×520`、`1024×520`、`1440×520` 窗口，按钮保持在“已安装插件”区域内。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断定向测试 5 项通过；真实系统文件选择对话框未自动化操作，当前 UI 证据为 headless GPUI 布局测试。

### 4.29 本地插件目录清单解析

本切片为后续插件市场和远程分发保留一个安全的元数据边界。`PluginPackageCatalog::parse_json` 只读取本地 JSON 字节并返回已校验的候选包，不执行网络请求、下载、解包、安装或权限授予。

- 清单格式版本固定为 `1`，JSON 最大 `1 MiB`，最多 `256` 个包条目。
- 每个条目校验插件 ID、显示名称、SemVer 版本、宿主 API 兼容性和 `process` 运行时。
- 下载地址必须是无用户信息、无片段的 HTTPS 地址；地址长度最多 `2048` 字节。
- 归档 `archive_sha256` 必须是 `64` 个小写十六进制字符；能力必须来自已知集合且不能重复。包内 `PluginPackageManifest.package_sha256` 继续由安装器按解包内容核验。
- 同一插件 ID 和版本只能出现一次。结构体使用 `deny_unknown_fields` 拒绝未知字段，目录清单不能借此传入执行参数。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_catalog::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。有效清单、重复条目、格式版本、HTTPS 地址、SemVer、归档摘要、API、能力和资源上限测试通过。远程目录获取和签名仍未完成；本地候选展示由 `RAMAG-UI-PLUGIN-CATALOG-001` 负责。

### 4.30 设置页本地目录候选展示

本切片把插件状态目录中的 `catalog.json` 接入应用组合根和插件设置页。启动时读取并校验清单；损坏、超量或不兼容的清单只记录警告并显示空目录，不阻止内置工具和安装状态加载。

- 设置页新增“可安装插件目录”区域。每个候选显示名称、插件 ID、版本、API、进程运行时、能力和下载地址，并使用 `plugin-package-catalog` 与 `plugin-package-catalog-<id>-<version>` 选择器。
- 空目录显示下一步说明，明确当前不会联网、下载或执行代码；候选展示不改变 `installed.json`，也不授予权限。
- 目录候选由启动组合根注入，设置页只负责渲染。远程请求、归档下载、签名验证和安装动作保持独立边界。

验证覆盖明暗主题和 `360×520`、`640×520`、`1024×520`、`1440×520` 窗口。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --lib --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断定向测试 5 项通过；真实窗口读取 `catalog.json` 和目录候选展示未自动化操作，当前 UI 证据为 headless GPUI 布局测试。

### 4.31 有界 HTTPS 插件包下载

本切片增加 `PluginPackageDownloader`，把已经通过 `PluginPackageCatalogEntry::validate` 的候选包下载到新的本地缓存文件。目录字段 `archive_sha256` 表示整个 `.tar.gz` 归档的摘要；包内 `PluginPackageManifest.package_sha256` 继续表示解包文件内容摘要。下载器只负责接收、限制、归档摘要核验和原子落盘，不调用安装器，不执行包内容，也不改变安装状态。

- 生产构造器 `PluginPackageDownloader::new` 使用 HTTPS 目录条目、`HTTP 200` 和零重定向策略；`with_client` 仅用于注入客户端，调用方必须自行负责其重定向和 TLS 配置。
- `Content-Length` 和流式累计大小都受 `MAX_PLUGIN_DOWNLOAD_BYTES = 64 MiB` 限制。目标路径必须是绝对路径，最终目标父目录不能是符号链接或非目录，目标文件必须不存在。
- 下载先写同目录临时文件，完成 `flush`、`sync_all` 并核对小写 SHA-256 后再通过不覆盖的原子发布完成落盘。摘要不匹配、状态错误、超量或写入失败会清理本次已创建的临时文件。
- workspace 的 `reqwest` 使用 `rustls-no-provider`。应用启动层必须在创建下载器前安装 TLS provider；下载模块不修改全局 TLS 状态。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_downloader::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。下载器默认测试 3 项、Docker HTTPS 集成测试 1 项、严格 Clippy、组合检查、格式检查和差异检查通过；真实 `tar.gz` 成功落盘、SHA-256、HTTP 状态、超量、摘要错误和临时文件清理已由 4.41 补充验收。真实设置页点击、下载后安装、签名验证和沙箱仍需独立切片。

### 4.32 设置页目录候选下载入口

本切片把 `PluginPackageDownloader` 接入插件设置页的本地目录候选。用户可以从候选行启动下载，应用把已核验摘要的归档写入插件状态目录下的独立 `downloads` 子目录；下载完成后显示安装动作，安装仍由独立的目录清单核对流程负责。

- 每个候选使用 `plugin-package-catalog-download-<id>-<version>` 稳定选择器，并显示“待下载”“下载中”或“已下载”。同一设置页同时只运行一个下载任务，下载中按钮禁用。
- 下载任务在 GPUI 后台执行器中提交到下载器专用 Tokio runtime，避免直接在 UI 执行器中驱动 Tokio 文件和 HTTP future。目标路径由应用生成，设置页不接受用户任意写入路径。
- 下载成功后保留已校验缓存路径和“已下载”状态，并显示“安装”按钮。下载失败保留候选行，复用统一错误状态卡显示原因；下载本身不改变目录候选和 `installed.json`。
- 下载和安装、卸载互斥，避免并行写入包目录。安装按钮由 `RAMAG-PLUGIN-CATALOG-INSTALL-001` 负责清单身份核对、状态刷新和缓存清理。

验证覆盖明暗主题和 `360px`、`1024px`、`1440px` 窗口。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --lib -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断定向测试 8 项、应用层全量测试 329 项、严格 Clippy、组合检查、格式检查和差异检查通过。真实窗口点击和真实 HTTPS 服务仍未验收；下载后安装由 4.33 切片覆盖。

### 4.33 下载缓存安全安装

本切片把设置页中已完成归档摘要核验的缓存包接入安装器。安装动作重新读取缓存文件，核对目录记录的 `archive_sha256`，再在临时解包目录中核对包内 `plugin.json` 的身份字段，最后复用现有目录摘要、入口解析、原子替换和状态保存流程。

- 目录记录和包内清单必须逐项匹配 `id`、名称、版本、宿主 API、运行时和能力集合。能力按集合比较，声明顺序变化不改变结果。目录记录没有入口字段，入口路径继续由包内清单和现有入口解析器校验。
- 归档摘要在安装按钮触发时重新计算，不能只信 UI 内存中的下载路径或下载完成状态。摘要不匹配或清单身份不匹配时，在写入 `packages` 和 `installed.json` 前返回错误。
- 安装成功后设置页按插件 ID 更新安装状态，候选显示“已安装”，并删除本次缓存归档。缓存清理失败不回滚已完成安装，只记录带路径的诊断；安装失败保留缓存，允许用户重试。
- 下载缓存文件写入插件状态目录，但“已下载”路径映射在本切片仍只在本次应用进程内恢复；重启后的缓存扫描和状态恢复由 4.34 切片完成。
- 目录字段使用 `archive_sha256`。解析器继续接受历史 `package_sha256` 字段作为兼容别名；包内 `PluginPackageManifest.package_sha256` 保持解包内容摘要语义，两个摘要不能互换。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_archive::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --lib plugin_package_catalog::tests -- --test-threads=1`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --lib -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。归档安全安装定向测试 6 项、目录清单测试 6 项、插件诊断测试 8 项、应用层全量测试 329 项、严格 Clippy、组合检查、格式检查和差异检查通过。真实 HTTPS、真实窗口点击和跨进程安装仍未验收。

### 4.34 下载缓存跨重启恢复

本切片补齐下载归档的进程外缓存状态。此前归档文件会写入插件状态目录，但设置页只在当前进程内存中保存“已下载”路径；应用重启或重新创建设置页后，用户无法继续安装已经完成摘要核验的缓存。

- `PluginPackageCache` 在 `downloads/index.json` 中保存插件 ID、版本、归档摘要和单层文件名。索引写入使用同目录临时文件、完整写入、同步和原子替换。
- 启动恢复只接受绝对且非符号链接的缓存根目录、受限索引、当前本地目录候选和普通归档文件。每个候选重新检查文件大小和归档 SHA-256；单次恢复重新读取的归档总量最多 `256 MiB`。摘要不匹配、路径越界、符号链接、目录、未知候选和重复记录都不注入设置页。
- 缓存恢复失败只写入带路径的警告，不阻止内置工具和安装状态加载。恢复结果只改变设置页的“安装”动作，不写入 `packages` 或 `installed.json`。
- 安装成功后同步移除索引记录和归档。旧版本使用 PID/序列的随机归档文件名，没有索引记录时不迁移；这些文件不会被当作可安装缓存。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_cache::tests -- --test-threads=1`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo check --locked -p ramag-bin --all-targets`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings` 和 `git diff --check`。
2026-11-13 已完成本切片。缓存定向测试 8 项、插件诊断测试 8 项、严格 Clippy、组合检查、格式检查和差异检查通过。真实窗口恢复和跨进程安装仍未验收。

### 4.35 插件目录候选窄窗口与长文本布局

本切片收紧插件目录候选的响应式布局。此前候选行的标题、状态、动作按钮和下载地址共用一行，长插件名称或长 URL 可能把动作区域推到目录边界之外。

- 候选行头部和动作区域允许换行，标题栈继续使用可收缩宽度。
- 能力文本使用可换行的全宽区域。下载地址使用 `plugin-package-catalog-url-<id>-<version>` 稳定选择器、单行省略和隐藏溢出。
- 状态圆点和状态文字按待下载、下载中、安装中、已下载和已安装区分弱提示、警告和成功颜色；状态逻辑和动作互斥条件不变。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断测试 9 项、严格 Clippy、格式检查和差异检查通过。真实窗口点击仍未验收。

### 4.36 远程插件目录获取与本地保存

本切片增加远程插件目录的显式获取边界。应用启动不联网，现有组合根继续从插件状态目录读取本地 `catalog.json`；后续设置页手动刷新可以复用本切片的 API。

- `PluginPackageCatalogFetcher` 使用 HTTPS、10 秒连接超时、20 秒总请求超时、禁止重定向和固定 User-Agent。源地址拒绝用户信息、查询参数和片段。
- 响应必须是 HTTP 200。`Content-Length` 和流式累计读取均受 `MAX_PLUGIN_CATALOG_MANIFEST_BYTES = 1 MiB` 限制；响应正文不进入错误信息。
- 获取完成后复用 `PluginPackageCatalog::parse_json` 校验格式、条目和能力。解析失败、网络失败、HTTP 错误、重定向或超量都不会写入本地清单。
- `PluginPackageCatalogStore` 将已解析清单写入同目录临时文件，执行完整写入、`flush`、`sync_all` 后原子替换 `catalog.json`。根目录必须是绝对的普通目录；保存失败保留旧文件。
- 远程清单只提供候选元数据，不表示签名、来源可信或安装许可；签名、来源 URL 设置、手动刷新 UI、自动安装和沙箱继续由独立切片负责。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_catalog_fetcher::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。fetcher/store 定向测试 6 项、应用层严格 Clippy、格式检查和差异检查通过。真实 HTTPS 服务、更新页目录源设置和手动刷新仍未验收；本切片未改变启动联网行为。

### 4.37 插件目录源设置与手动刷新

本切片把远程目录获取接入插件设置页。应用启动仍只读取本地 `catalog.json`；用户需要在插件页输入目录源并主动点击“刷新目录”，避免网络请求阻塞启动。

- 设置页恢复 `plugin_catalog_source_url` 偏好，并显示有界目录源输入框和稳定选择器 `plugin-package-catalog-source-input`、`plugin-package-catalog-refresh`。
- 只有组合根同时注入 `PluginPackageCatalogFetcher` 和 `PluginPackageCatalogStore` 时刷新按钮可用。输入为空、获取器缺失或存储器缺失时只显示本地错误，不发起请求。
- 刷新在后台任务中执行。获取和解析成功后更新候选并保存 URL 偏好；任何请求、状态、超量、解析或保存错误都保留旧候选和旧 `catalog.json`。
- 预览窗口未配置获取器和存储器，刷新按钮保持禁用；真实窗口检查覆盖输入可编辑、按钮状态、空目录和说明布局。真实 HTTPS 点击刷新继续保持未完成。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-bin --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断测试 10 项、真实 macOS 预览窗口、严格 Clippy、组合检查、格式检查和差异检查通过；真实 HTTPS 点击刷新和第三方来源信任仍未验收。

### 4.38 目录刷新 runtime 崩溃修复

真实生产调试包第一次点击“刷新目录”时进程退出。macOS 崩溃报告显示，GPUI 后台执行器直接驱动 `reqwest`，在 `tokio::time::timeout` 内调用 `Handle::current()`，因没有 Tokio reactor 触发 `SIGABRT`。

- `PluginPackageCatalogFetcher::fetch_and_store_on_managed_runtime` 在后台线程同步进入固定大小的专用 Tokio runtime 执行获取和保存，并把 runtime 初始化失败和请求失败转换为可显示的错误。
- 插件设置页刷新任务改用该入口。网络请求仍只在用户点击后开始，启动流程不联网；失败仍保留旧候选和旧 `catalog.json`。
- 新增 runtime 包装错误传播和真实 `reqwest` 请求上下文单测；第一次真实窗口点击提供了修复前崩溃证据，修复后的真实 HTTPS 点击返回 HTTP 404 错误卡且进程保持运行。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_package_catalog_fetcher::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets`、`cargo build --locked -p ramag-bin` 和 `git diff --check`。
2026-11-13 已完成本切片。目录获取器定向测试 8 项、真实 macOS 生产调试窗口、严格 Clippy、组合检查、标准构建、格式检查和差异检查通过；第三方来源签名和成功目录仍需独立验收。

### 4.39 macOS `__eh_frame` 链接器警告修复

大型 GPUI 调试二进制在 macOS `ld64` 链接阶段输出 `__eh_frame section too large (max 16MB) to encode dwarf unwind offsets in compact unwind table`。该提示来自紧凑展开表容量，不是 Rust 源码错误。

- `.cargo/config.toml` 为 `aarch64-apple-darwin` 和 `x86_64-apple-darwin` 设置 `-C link-arg=-Wl,-no_compact_unwind`。
- 该参数只改变 macOS 链接器的展开表编码路径，保留 DWARF 展开信息；Windows 和 Linux 目标不继承该配置。
- 标准 `cargo build --locked -p ramag-bin` 和 `./scripts/build-dmg.sh --debug` 均不再输出该 `__eh_frame` 警告。构建仍可能显示依赖包的 future-incompatibility 提示，该提示不属于本切片。

验证命令为 `cargo build --locked -p ramag-bin`、`./scripts/build-dmg.sh --debug`、
`cargo fmt --all -- --check` 和 `git diff --check`。
2026-11-13 已完成本切片。macOS 标准构建和 DMG 调试构建通过，目标链接器警告已消失。

### 4.40 目录源本地 HTTPS 集成验收

本切片补充远程目录获取器缺少真实网络成功路径的验收证据。测试脚本在本机 Docker 中启动 `nginx:1.27-alpine`，使用临时目录生成自签名 `github.com` 证书、目录响应和有界错误响应。测试客户端只在该集成测试中允许自签证书，并把 `github.com` 解析到临时回环端口；生产获取器的 HTTPS 证书校验策略不变。

- `/plugins/catalog.json` 返回有效目录。测试通过 `fetch_and_store_on_managed_runtime` 验证生产后台入口，确认目录解析成功、原子写入完成，随后从 `PluginPackageCatalogStore` 读取到相同目录。
- `/plugins/not-found.json` 返回 `404`，`/plugins/redirect.json` 返回 `302`，`/plugins/oversized.json` 返回超过 `1 MiB` 的静态响应。三种失败都不会替换已保存的 `catalog.json`。
- 脚本检查容器状态为 `running`、`443/tcp` 映射到临时回环端口，并通过 `curl` 健康检查确认实际 HTTPS 连接。退出时删除命名容器和临时目录；脚本不使用一次性容器模式。

验证命令为 `bash -n scripts/plugin-test/run-local-catalog-tests.sh`、
`./scripts/plugin-test/run-local-catalog-tests.sh`、
`cargo test --locked -p ramag-app --lib plugin_package_catalog_fetcher::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets`、
`cargo fmt --all -- --check` 和 `git diff --check`。
2026-11-13 已完成本切片。默认 fetcher/store 测试 8 项通过，Docker fixture 集成测试 1 项通过；容器状态、端口映射、健康检查和退出清理均通过。该证据不覆盖公网证书链、目录签名、插件包下载、安装、沙箱或进程树清理。

### 4.41 插件包本地 HTTPS 集成验收

本切片补充 `PluginPackageDownloader` 缺少真实归档响应的验收证据。脚本在本机 Docker 中启动 `nginx:1.27-alpine`，使用临时目录生成自签名 `github.com` 证书、有效 `tar.gz`、超过 `64 MiB` 的响应和 HTTP 错误路由。测试客户端只在该集成测试中允许自签证书，并将 `github.com` 解析到临时回环端口；生产 `PluginPackageDownloader::new` 的证书校验策略不变。

- 有效 `remote-fixture.tar.gz` 通过 `download_to_managed_runtime` 下载到新目标，测试读取目标文件并核对 fixture SHA-256。
- `404`、`302`、`Content-Length` 超过 `MAX_PLUGIN_DOWNLOAD_BYTES` 和错误摘要分别返回 `HttpStatus`、`TooLarge` 或 `DigestMismatch`；失败目标不产生归档或 `.part-*` 临时文件。
- 成功归档在后续失败场景后仍可读取。脚本检查 fixture 容器状态为 `running`、`443/tcp` 映射到临时回环端口，并通过 `curl` 健康检查实际 HTTPS 连接；退出时删除命名容器和临时目录。

验证命令为 `bash -n scripts/plugin-test/run-local-download-tests.sh`、
`./scripts/plugin-test/run-local-download-tests.sh`、
`cargo test --locked -p ramag-app --lib plugin_package_downloader::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets`、
`cargo fmt --all -- --check` 和 `git diff --check`。
2026-11-13 已完成本切片。下载器默认测试 3 项通过，Docker fixture 集成测试 1 项通过；真实归档成功、HTTP 错误、超量、摘要错误和临时文件清理均通过。该证据不覆盖公网证书链、真实设置页点击、下载后安装、签名、沙箱或进程树清理。

### 4.42 目录刷新后恢复下载缓存

本切片修复目录刷新成功后已下载缓存从设置页消失的问题。刷新会先获取并校验新目录，再在后台使用 `PluginPackageCache::restore` 重新核验 `downloads/index.json` 和归档摘要，最后同时更新目录候选和“已下载”状态。

- 缓存恢复只接受与新目录中插件 ID、版本和 `archive_sha256` 都匹配的普通归档文件。摘要变化、文件缺失、路径异常和未知候选不会恢复。
- 缓存恢复失败只记录警告并显示新目录，不阻断目录刷新，也不在 UI 更新线程执行有界文件读取和 SHA-256 计算。
- 新增 headless GPUI 测试验证有效缓存仍显示安装按钮，并验证同一 ID/版本摘要变化后不会恢复旧缓存。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-ui --all-targets -- -D warnings`、
`cargo clippy --locked -p ramag-bin --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。插件诊断定向测试 11 项、严格 Clippy、组合检查、格式检查和差异检查通过；真实窗口目录刷新后的缓存恢复仍需单独 UI 操作验收。

### 4.43 Unix 插件进程组清理

本切片补充 macOS/Linux 进程外插件宿主的子进程清理边界。启动入口时使用 `process_group(0)` 创建独立 Unix process group；握手失败、协议错误、入口调用超时和关闭超时时向负的 PGID 发送 `SIGKILL`，随后继续回收直接子进程。这样可以覆盖入口启动的子进程，避免只终止入口进程后留下后台进程。

- 进程组 ID 只来自本次宿主创建的子进程。ID 无效或进程组已经不存在时，清理函数返回失败状态但不阻断后续直接子进程回收。
- Windows 不使用 Unix `libc::kill`；Windows Job Object、沙箱和资源配额仍需单独设计和验收。
- 新增真实 Unix `/bin/sh` 子进程测试。测试让 shell 创建 `sleep` 子进程，再终止进程组并确认 shell 以非成功状态结束。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_process::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-bin --all-targets` 和 `git diff --check`。
2026-11-13 已完成本切片。Unix 进程宿主定向测试 6 项、严格 Clippy、组合检查、格式检查和差异检查通过；Windows Job Object、沙箱、签名和资源配额仍未实现。

### 4.44 Windows Job Object 进程树清理

本切片补充 Windows 进程外插件宿主的进程树清理实现。入口进程创建后立即创建匿名 Job Object，设置 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`，并通过 `Child::raw_handle()` 把入口加入 Job。协议错误、入口调用超时、握手失败和关闭超时时调用 `TerminateJobObject`，再执行直接子进程终止和等待；Job handle 使用 RAII 关闭，避免会话异常退出时遗留进程。

- Job 创建、配置或入口分配失败会在启动阶段返回明确的 `PluginProcessError::JobObject`，不会静默退化为只终止直接入口。
- Windows 目标使用 `windows 0.57` 的 `Win32_Foundation` 和 `Win32_System_JobObjects` 功能；`ramag-infra-system` 保持为跨平台直接依赖，避免 Windows 目标在资源采样代码处缺少依赖。
- Job Object 的真实子孙进程清理需要 Windows 运行环境。当前 macOS 只完成 Windows 目标库和全目标代码检查，不能把该检查当作 Windows 运行时验收。
- 入口启动到 Job 接管之间仍存在 Windows 进程创建竞态；本切片不引入自定义 `CreateProcessW`/挂起恢复流程，也不把 Job Object 当作沙箱或资源配额实现。

验证命令为 `cargo fmt --all -- --check`、
`cargo test --locked -p ramag-app --lib plugin_process::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo check --locked -p ramag-app --target x86_64-pc-windows-msvc --lib` 和 `git diff --check`。
2026-11-13 已完成代码实现和跨目标静态检查；Windows 真实 Job Object 子孙进程验收仍需 Windows 运行环境，签名、沙箱和资源配额仍未实现。

2026-12-07 补充真实 Windows 进程树回归入口。既有集成测试只核验入口握手、调用与关闭，
不能证明子进程和孙进程已经退出。测试辅助进程在握手之后创建两级后代，后代不继承宿主协议管道，
并在失败时具有有界自然退出时间。测试在清理前取得三个仍存活进程的内核句柄，分别核验正常关闭、
调用超时、关闭超时及宿主对象释放后全部句柄进入终止状态；不主动终止后代以伪造通过。
沿用 Desktop CI 的 Windows MSVC job 中 `cargo test --locked -p ramag-app --test plugin_process -- --test-threads=1`。
2026-12-07 [Desktop CI #47775327179](https://github.com/bruceblink/ramag-platform/actions/runs/47775327179)
三平台全部通过，Windows 原生进程集成测试 5 项通过、0 失败、0 忽略，耗时 16.51 秒。
[PR #1](https://github.com/bruceblink/ramag-platform/pull/1) 已 Rebase 合并至 `dd703cb1`，本项回归验收完成。
入口启动至 Job 接管的竞态、握手失败前创建后代及真实用户窗口
均不在本次测试覆盖范围。不修改生产进程宿主、插件协议、依赖或用户数据。

### 4.45 已签名插件目录核心校验

本切片增加已签名插件目录的应用层验证核心，不改变现有远程获取器和设置页行为。目录 v2 外层包含 `key_id`、固定格式版本、完整 `PluginPackageCatalog` payload 和 URL-safe 无填充的 Ed25519 签名。签名输入固定为 `ramag-plugin-catalog-v1\\0` 域分隔符加结构化 payload JSON，避免对任意 JSON 原文或单个摘要签名。

- `PluginPackageCatalogTrustPolicy` 只接受应用内置或调用方明确注入的可信 key，并把 key 绑定到 HTTPS 来源 URL 前缀。目录不能通过自身字段提供公钥或扩大信任范围。
- v1 裸目录仍可以解析为 `LegacyUnsigned`，用于兼容展示；它不会被标记为可信来源。有效 v2 目录返回 `Verified { key_id }`。
- 解析会拒绝未知 key、来源不匹配、无效签名、签名长度或编码错误、重复信任 key 和未知外层字段。签名正文不写入日志。
- 本切片只提供验证核心。远程获取器、目录存储器、缓存恢复和设置页下载/安装动作仍需传递并检查信任状态；在这些接入完成前，不能把本切片当作远程插件来源已验收。

验证命令为 `cargo test --locked -p ramag-app --lib plugin_package_catalog_signature::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo fmt --all -- --check` 和 `git diff --check`。
2026-11-13 已完成本切片。签名核心 6 项测试通过；获取器、签名目录持久化、UI 信任状态和动作门控仍未完成。

### 4.46 签名目录获取与本地保存

本切片把 signed catalog 核心接入目录获取器和本地存储器，但不改变旧版裸目录 API 或设置页动作。`fetch_document` 在读取响应后按 source URL 和 `PluginPackageCatalogTrustPolicy` 验证 v2 envelope；v1 目录仍返回 `LegacyUnsigned`。`fetch_and_store_document_on_managed_runtime` 在专用 Tokio runtime 中执行获取、验证和原子保存，`PluginPackageCatalogStore::load_document` 在启动或刷新时再次按来源和信任策略核验。

- 保存使用解析时的目录 JSON 字节，保留 signed envelope 的 `key_id`、payload 和签名字段；不会把已签名目录降级为裸 `PluginPackageCatalog`。
- 来源不匹配、未知 key、签名错误、格式错误或保存失败时保留旧文件。读取失败返回明确的签名或存储错误，不把失败目录交给下载器。
- 旧 `fetch`、`fetch_and_store`、`load` 和 `save` API 保持 v1 兼容。调用方只有显式使用 document API 才能取得 `PluginPackageCatalogTrust`。
- 本切片尚未修改组合根和设置页。未验证或旧版目录仍可能由现有旧调用路径展示；下载/安装动作门控必须在下一切片完成。

验证命令为 `cargo test --locked -p ramag-app --lib plugin_package_catalog_fetcher::tests -- --test-threads=1`、
`cargo test --locked -p ramag-app --lib plugin_package_catalog_signature::tests -- --test-threads=1`、
`cargo clippy --locked -p ramag-app --all-targets -- -D warnings`、
`cargo fmt --all -- --check` 和 `git diff --check`。
2026-11-13 已完成本切片。fetcher/store 定向测试 10 项通过，签名核心 6 项通过；设置页信任状态和下载/安装动作门控仍未完成。

### 4.47 签名目录设置页接入

`RAMAG-UI-PLUGIN-CATALOG-TRUST-001` 完成现有签名目录能力的调用链，不新增插件市场、
自动更新或新的执行权限。组合根、启动读取和手动刷新使用 document API，
把 `PluginPackageCatalogTrust` 与来源 URL 一起交给设置页。

- 已验证目录显示签名 key 标识。旧版未签名目录可以展示，但说明未验证来源，
  禁用从该目录发起的下载及安装，缓存恢复也不能绕过此检查。
- 未知 key、错误签名、来源不匹配和读取失败保留旧目录文件；界面显示明确错误，
  不能把失败结果标记为已验证。来源 URL 的保存和读取使用同一来源绑定规则。
- 信任 key 只来自应用内置或调用方明确配置的信任策略。目录内容不能提供自己的信任 key。
  本地手动选择归档的独立安装路径保持原有行为，不冒充签名目录安装。

通过条件：有效签名、旧版目录、签名错误、来源变化、重启读取、刷新后缓存恢复和下载/安装
操作均有针对真实实现的回归测试。在隔离 Windows 配置和真实窗口中检查状态、按钮及错误反馈；
使用本机 WSL Docker HTTPS 测试服务验证签名目录获取、保存和失败后保留旧文件。
不访问用户插件目录、云账号或生产凭据，不执行第三方插件。

验证：`cargo test --locked -p ramag-app --lib plugin_package_catalog`、
`cargo test --locked -p ramag-ui --lib plugin_diagnostics`、
`cargo check --locked -p ramag-bin --all-targets` 和第 6 节适用检查。
回滚只涉及组合根、目录信任状态传递、设置页操作检查及对应测试，不删除用户插件或安装记录。

2026-12-07 以合并提交 `dd703cb1` 为基线实施目录信任接入。窗口打开和重新打开均从已保存的
来源 URL 重新读取签名文档，不复用启动时裸目录候选；手动刷新使用 document API 与应用内置信任策略。
旧版目录保留候选展示，不能恢复下载缓存。签名验证成功时显示 key ID 和来源，来源输入改变、
刷新中或刷新失败时禁用目录下载/安装；操作入口再次检查完整候选身份及信任状态。
目录刷新与目录包下载/安装互斥。本地手动归档安装入口保持原有权限和行为。
新增 UI 回归覆盖真实签名文档、未签名目录及缓存拒绝、过期候选、来源变更、刷新失败与缓存重启核验。
本轮尚未运行 CI、隔离 HTTPS 服务或真实窗口，不关闭本项；不新增插件市场、外部代码执行或信任 key。

2026-12-07 [Desktop CI #47779184498](https://github.com/bruceblink/ramag-platform/actions/runs/47779184498)
三平台质量门禁通过；Linux/macOS 日志确认签名验证、旧版目录拒绝操作、来源变化、过期候选、
缓存恢复及重启重新验证测试通过。PR #2 经 Rebase 合并至 `1c34b55f`。
隔离 HTTPS 集成及真实 Windows 设置窗口未验收，本项保留上述缺口。

### 4.48 功能验收后的全工具布局与视觉统一

2026-11-17 用户指定以 [最新交互原型](prototypes/ramag-vercel-dashboard.html) 完成界面改造、测试和验收。该指令启动本项，原型是视觉与布局基准；原型中的示例数据和模拟操作不能替代真实功能。保留现有连接、数据、工具排序及各工具的业务操作。

本轮先盘点原型与实际界面，再按共享外壳、API、数据库和其他工具划分可独立回滚的切片。每片检查明暗主题、主要操作、空状态、错误反馈和适用的窗口尺寸；运行受影响的定向测试、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、工作区测试和应用构建。涉及外部服务时使用本机 Docker，记录实际服务与结果。真实窗口与原型逐项比较；缺少的平台和未验证状态保持未完成。每片只回滚该片代码、测试和对应记录，不回滚已有业务修复或用户未提交的修改。

`RAMAG-UI-CONSISTENCY-001` 依据 2026-11-15 用户要求安排。当前各工具的布局和样式
缺少一致性，已有公共样式和单页修复不代表整体视觉质量已达到要求。本项按用户最新指令启动；
尚未完成的功能和平台验收仍独立跟踪，不在界面切片中改变其业务行为。
缺少设备的跨平台验收与可见反馈性能追踪继续单独记录，不因 UI 改造而关闭或降低要求。

本项的设计令牌指跨工具共用的颜色、字号、间距和尺寸；工作台布局指页面导航、操作区、
内容区与状态区的组织方式。统一视觉规则不要求所有工具使用相同的信息结构。
继续使用 Rust/GPUI 和现有 `ramag-ui`，不改为 Web/Electron，不引入另一套平行主题或组件库。
不增加业务功能，不改变接口、连接行为、存储格式、凭据、历史、取消及状态隔离规则。

按以下顺序拆成独立、可回滚的切片；每片验收、提交并推送后再开始下一片。

| 顺序 | 切片 | 交付与通过条件 |
|---|---|---|
| 1 | 全工具界面盘点 | 使用隔离数据记录各工具的明暗主题、导航、标题、工具栏、表格、表单、弹窗、空状态、加载和错误状态。逐页列出不一致问题和必须保留的操作，不以少数页面代替全部工具 |
| 2 | 视觉方案与代表页面确认 | 以用户指定的最新交互原型为方向，核对整体工作台、API、数据库及消息类工具的代表页面和必要状态。方案应有清楚的内容层级、克制的色彩、统一字体与图标、合适留白和可读的数据密度；不只调整颜色或圆角 |
| 3 | 共享设计规则与组件收敛 | 在 `theme.rs`、`pulse_ui.rs`、`workbench.rs` 及现有公共组件中统一设计令牌、表面层级、标题、工具栏、列表行、按钮、表单、标签、状态和弹窗。先检查复用点，避免复制样式或新增重复 API |
| 4 | 按工具迁移并验收 | 先完成 API 和数据库代表页面，再依次覆盖 Kafka、MQTT、SSH/SFTP/PTY、端口转发、对象存储、容器、Git、剪贴板、系统监控，以及首页、设置、更新和插件页面。每个工具单独核对主要操作、失败反馈和视觉结果，不批量替换后一次验收 |
| 5 | 全局一致性复核 | 按已确认方案逐页比较布局、文字层级、色彩、间距、控件尺寸、图标和交互状态；清除无必要的单页样式差异。未迁移页面和已知视觉问题保持明确清单，不能标记整体完成 |

2026-11-17 的初步核对：原型详细展示总览、API、数据库和设置；其他工具页只有布局示意。当前应用的侧栏、首页和主题与原型不同。首页没有全局最近使用记录，连接列表也没有最近使用时间；不得将普通连接或收藏显示为最近使用。工具元数据尚无分类字段。API、数据库和其他工具仍须保留现有完整操作，不能用原型示例数据代替。上述差异和各工具的明暗主题、状态与窗口验收均未完成，后续按实际证据逐项记录。

2026-11-18 共享外壳正在改造，尚未验收或提交。工作区已有未提交的数据库查询面板和共享面板修改，须继续保留。当前外壳代码的 `ramag-ui` 库测试 184 项、工作区严格 Clippy、格式和差异检查及应用与隔离预览构建通过。工作区默认测试曾在 `ramag-app` 的 panic 恢复测试中以 `SIGABRT` 退出；单项对照确认 macOS 的 `-no_compact_unwind` 链接参数触发该失败。提交 `7bac8ebf` 已移除该参数，默认单项测试和应用构建通过，链接器仍报告展开表大小警告。提交 `c9cbf5db` 修正 API gRPC 测试的视口测量；`684df020` 修正历史清理测试的确认框等待；`18db5604` 修正剪贴板撤销测试的模拟时钟；`7d37afec` 修正数据库错误提示视口测试；`82ef4fc7` 修正 Kafka 确认框测试的退出等待。相应 API、剪贴板和 Kafka 库测试分别为 60 项通过、3 项忽略，28 项通过，38 项通过。系统监控键盘导航修复在工作区中，112 项库测试通过，真实窗口尚未验证。

数据库表设计器的 360×240 headless 测试正在检查嵌套滚动。测试中行滚动句柄的最大偏移为 322px，但两次模拟滚轮事件后偏移仍为零，末行没有进入视口；临时诊断未观察到内层滚动回调。测试保留失败断言，不能声称末行可达。排除剪贴板、数据库、Kafka 和系统监控四个包后，其余工作区测试 2338 项通过、29 项忽略；完整工作区测试尚未通过。真实窗口验收因 Mac 锁屏未完成，Windows 窗口尚未检查。正式窗口最小宽度仍为 1008px，因此 760px 抽屉与底栏仅有 headless 测试证据。上述结果均不能作为全工具改造完成的依据。

静态检查表明，外层滚动组件在捕获阶段处理滚轮事件，字段行的处理器在冒泡阶段执行，因此内层处理器未收到事件。候选的纵向滚动组件会改变 Shift 加滚轮的横向滚动行为，不能直接替换。系统监控键盘导航与共享外壳须完成真实窗口验收后再提交。

2026-11-18 补充原型对照：主页缺少工具搜索和网格／列表切换，窄窗口卡片未撑满可用宽度；设置页缺少原型中的内容密度选项。工具元数据没有分类字段，分类筛选不能使用虚构分类。上述项目留在后续页面切片，不代表已完成。新增的 [设计约定](../DESIGN.md)和[交互约定](../UX-CONTRACT.md)记录当前令牌、原型目标和迁移边界；原型的中性色与当前运行时配色仍不一致。抽屉测试已改为推进下一帧，核验打开操作实际触发焦点约束，`ramag-ui` 库测试 184 项通过；辅助功能树和真实窗口仍未验证。

表设计器新增的局部滚动处理已通过 25 项相关测试，覆盖 360×240 末行可见、Shift 加滚轮只改变横向位置、横向触控板、复选框点击和滚动后编辑文本。数据库包严格 Clippy、格式与源文件大小检查通过。工作区全目标检查、严格 Clippy 和格式检查通过；工作区测试 2896 项通过、29 项忽略。恢复复选框断言后，25 项表设计器测试和数据库包严格 Clippy 再次通过。该修复尚未提交，真实窗口验收仍待完成。

共享外壳对照时发现桌面顶栏原先横跨侧栏上方，已调整为侧栏从窗口顶部开始、顶栏位于侧栏右侧；断点与数据库页切换的几何测试通过，真实窗口尚未复核。颜色静态检查发现，原型的浅色弱化文字 `#737373` 在 `#f4f4f4` 和 `#eeeeee` 上对比分别约为 4.31:1 和 4.09:1，不能直接用于这些底色上的小字。现有状态标签也有对比不足风险；后续主题切片须同时验证文字和实际叠色背景，并分开中性主按钮与图表、焦点和状态强调色。

焦点时序的临时 headless 测试复现：抽屉打开后，如果在下一帧回调执行前关闭，回调可能再次聚焦已隐藏的抽屉。测试代码已移除；真实发生概率未知。是否添加条件判断及回归测试已询问用户，在得到答复前不修改该路径。

隔离的 GPUI 离屏渲染在锁屏时生成了明暗主题的真实 Shell 和首页空态，逻辑尺寸为 1440×900，截图保存在系统临时目录 `/tmp/ramag-ui-headless/`。截图表明侧栏和顶栏的位置已调整，并发现文字导航仍居中。现已将桌面文字导航和“管理工具”入口改为左对齐，保留中宽图标栏居中；几何检查和 `ramag-ui` 的 184 项库测试通过。使用五个不连接服务的测试工具重新生成的明暗截图显示入口已对齐。离屏结果不包含原生窗口边框或辅助功能树，不能代替真实窗口验收。

上述外壳修改后再次运行工作区全目标检查、严格 Clippy、格式和源文件大小检查，均通过；完整工作区测试 2896 项通过、29 项忽略。真实窗口检查、用户对焦点时序问题的答复以及后续主题和工具页面迁移仍未完成。

进一步检查发现，窄屏导航打开时，原遮罩没有覆盖顶栏，点击主题按钮仍会切换主题。现已让遮罩覆盖整个 Shell，并按原型将导航改为居中的受限尺寸对话框；360×640 下的实际点击、遮罩关闭和对话框边界测试通过。对话框已添加带名称的关闭按钮，底部快捷入口已添加导航区域名称；模态状态和背景节点仍须在真实辅助功能树中检查。顶栏在窄屏、中宽和桌面分别使用 16px、23px、26px 水平留白。侧栏品牌区、38px 导航行、底部命令分组和拖拽落点已统一；短窗口保留紧凑布局。`ramag-ui` 库测试在这些修改后通过；真实窗口和辅助功能树仍未验证。

对话框节点现已设置模态属性，单节点测试核验了角色、名称和该属性；系统辅助功能树及背景节点行为仍未验证。360×240 测试使用 24 个测试工具，通过滚轮到达并点击末项，也检查了短窗口下的管理、快捷键和设置入口。短窗口底部命令改为横向图标行，保留各入口的辅助名称。上述修改后的 `ramag-ui` 库测试共 187 项通过；这不替代真实窗口和完整辅助功能树验收。

窄屏导航标题已按原型改为“全部工具”，桌面品牌和中宽图标栏保持原有内容。360×240 的明暗离屏截图及滚动到末项的暗色截图已生成；工具使用隔离的测试数据，未连接服务。截图确认短窗口内可显示标题、关闭入口、工具列表和底部命令。系统锁屏仍使真实窗口验收无法进行；Windows 窗口也尚未检查。

上述修改后，工作区全目标检查、严格 Clippy、格式、源文件大小和差异检查通过；工作区测试共 2899 项通过、29 项忽略，应用及隔离预览构建通过。macOS 链接器继续提示 `__eh_frame` 大小可能影响异常处理性能；第三方依赖 `block v0.1.6` 有未来 Rust 版本兼容性提示。外壳切片仍须完成真实窗口验收后才能提交和推送。

补充对照原型后，侧栏选中项移除了独立竖线，保留选中底色；顶栏路径分隔符改为斜杠，并移除顶栏阴影。管理入口与工具入口保持对齐。新增测试覆盖 760px 打开抽屉、调整至 761px 后关闭抽屉并点击桌面工具。相关定向测试通过；更新后的完整检查和真实窗口验收仍待完成。

更新后重新生成了 1024×768 API 测试页和 1440×900 首页外壳的明暗离屏截图，确认侧栏选中底色和顶栏分隔符；API 测试页使用空白内容，不连接服务或读取用户数据。窄屏底部图标与原型仍有差异；抽屉保留管理工具与快捷键入口，并把长工具列表设为独立滚动区，以保留现有操作和短窗口可达性。这些差异仍须在后续真实窗口验收中核对。

本次原型对齐后的工作区全目标检查、严格 Clippy、格式、源文件大小和差异检查均通过；工作区测试 2900 项通过、29 项忽略，应用和隔离预览构建通过。链接器的 `__eh_frame` 性能提示及第三方 `block v0.1.6` 的未来兼容性提示仍存在。

继续对照原型后，完整文字侧栏增加“开发工作台”页脚，图标栏和窄屏抽屉不显示。窄屏底部的总览与 API 入口改用现有图标资源中的 `LayoutGrid` 和 `Braces`，不增加依赖或复制图标文件。活动栏断点、短窗口可达性、图标资源和窄屏导航的定向测试通过；完整工作区检查待重跑。辅助功能代码检查发现，活动栏按钮目前没有向辅助技术标识当前页面；组件库没有直接设置该状态的接口，正在核实可行实现，系统辅助功能树也仍待验证。

已尝试在按钮上追加当前页面语义。实际组件会经过两层 `RenderOnce`，公开返回类型未暴露最终按钮节点；测试确认外层元素没有按钮角色，因此该包装方式无法可靠设置状态。实验代码已撤回，当前页面语义仍未完成，须在组件支持或可靠的替代实现可验证后处理。360×640 底部导航和 1440×900 完整侧栏的明暗离屏截图已复拍，确认图标和页脚显示；截图使用隔离测试数据。

保留页脚和图标修改后，工作区全目标检查、严格 Clippy、格式、源文件大小和差异检查通过；工作区测试 2902 项通过、29 项忽略，应用和隔离预览构建通过。macOS 链接器 `__eh_frame` 性能提示和第三方 `block v0.1.6` 未来兼容性提示仍存在。真实窗口、系统辅助功能树和当前页面语义仍未验收。

活动栏和窄屏快捷导航现在会在选中按钮的辅助名称后添加“当前页面”。隔离测试读取真实按钮节点，确认导航切换时名称随之更新；该做法没有设置标准 `aria-current` 属性，系统辅助功能树仍待验证。共享外壳的品牌、导航、分组标题和面包屑字号已按原型调整；相关布局测试和浅色离屏截图通过。上述新增修改的完整工作区检查仍待重跑。

工作区全目标检查、严格 Clippy、格式、源文件大小和差异检查通过；完整工作区测试 2905 项通过、29 项忽略，应用和隔离预览构建通过。其后新增的生产抽屉键盘定向测试共 3 项通过：双向 Tab 循环、Escape 后焦点返回菜单、管理入口及 API 入口的 Enter/Space 激活。API 测试通过真实按钮的焦点快照确认 Tab 已到达入口，再派发完整按键事件。新增测试后再次通过格式、源文件大小、差异检查和 `ramag-ui` 严格 Clippy。链接器及第三方依赖提示仍存在；Mac 和 Windows 真实窗口尚未验收。

提交范围复核：共享外壳、表设计器滚动和系统监控键盘导航属于不同改动，应分别验收和提交。查询面板的 `render.rs`、`tests.rs` 以及 `pulse_ui.rs` 含原有用户修改，不能整文件混入外壳提交；本计划文件也记录了多个切片，提交时需按内容区分。表设计器的 Shift 滚轮在横向边界的传播行为，以及系统监控旧 Settings 状态下的可见标签焦点和辅助状态，仍缺少明确验收证据；不能将这些边界标为已通过。

进一步静态核对表明，表设计器的 Shift 滚轮继续使用原有 `handle_axis_scroll`，该函数在应用位移前停止事件传播；横向边界是否应转交外层滚动尚无明确约定。系统监控持久配置中的旧 `settings` 值会恢复为 Summary，正常导航不包含 Settings；目前只发现测试或内部程序可进入旧状态，未确认有用户可触发路径。这些结论不能替代真实窗口验收。

2026-11-18 已在 macOS 的隔离原生预览检查首页、数据库和 API 导航，以及明暗主题切换。浅色导航曾出现白字与浅底对比不足；调整活动栏按钮前景与行背景后，重新打开预览并在 API 与首页之间切换，文字可读。工具管理弹层的开关原先在系统辅助树中没有名称；修复后，系统辅助树显示工具名和首页或侧边栏用途，实际切换及恢复通过。快捷键弹窗按钮原先只显示组合键；修复后，系统辅助树同时显示操作名称与组合键，真实节点测试覆盖录制状态。快捷键弹窗的 Dialog 节点仍无名称：底层组件提供名称接口，但当前使用的高层弹窗组件没有转发该接口。侧栏拖拽尝试未观察到排序变化，尚不能作为通过证据；Windows 窗口和窄屏原生窗口未验证，后者低于应用最小尺寸。

工作区全目标检查、严格 Clippy、格式、源文件大小和差异检查通过；工作区测试 2907 项通过、29 项忽略，应用和隔离预览构建通过。随后新增的侧栏拖放定向测试通过：GPUI 派发鼠标按下、移动和释放事件后，注册表顺序改变，并从隔离 Redb 存储读回相同顺序；这不能替代 macOS 窗口中的拖放验收。新增测试后 `ramag-ui` 严格 Clippy 和格式检查通过。macOS 链接器 `__eh_frame` 性能提示与第三方 `block v0.1.6` 未来兼容性提示仍存在。

快捷键按钮辅助名称和工具显示开关辅助名称分别提交为 `2e9c2280`、`da029d3a`，并已推送当前分支。为表设计器原生验收增加了显式 `sqlite-designer` 预览模式：它使用本次创建的本地 SQLite 样例库，正常退出时清理，异常终止可能留下临时目录。SQLite 装配测试和工作区检查通过，完整工作区测试 2908 项通过、29 项忽略；原生窗口验收尚未完成，该模式和其他未验收改动仍在工作区。

macOS 启动及退出检查发现，应用退出后不一定返回预览入口的尾部，原有清理代码因此未执行。预览入口现通过应用退出回调释放连接并清理本次临时数据。重新构建后的启动及退出检查以状态码 0 结束，本次 SQLite 目录、Redb 文件和监控目录均已删除；清理测试也确认相邻文件保留。该检查未覆盖真实窗口操作或 Windows 运行时。

退出清理调整后再次运行工作区全目标检查、严格 Clippy、格式、源文件大小和差异检查，均通过；工作区测试 2908 项通过、29 项忽略，预览测试 5 项通过、1 项忽略，应用及预览构建通过。

表设计器补充了按行计量的 GPUI 滚轮事件测试，确认字段列表可以滚动到末行。系统监控补充了 GPUI 正反焦点遍历测试，确认未选中的页面标签不会成为下一焦点停靠点；人工构造的 `Settings` 兼容状态可进入 `Summary` 标签，旧保存值正常读取时则会直接迁移为 `Summary`。定向测试和对应包的严格 Clippy 通过；这些模拟事件和框架焦点操作不代表原生鼠标、键盘及辅助功能树已验收。横向滚动在边界处是否应继续传给外层仍缺少交互约定。

2026-11-18 用户确认 Mac 锁屏时可使用 headless 测试验收。按此执行当前切片验收，并分别记录尚未检查的原生窗口及平台；工作区测试 2910 项通过、29 项忽略，全目标检查、严格 Clippy、格式、源文件大小和差异检查通过。

表设计器滚动修复已按上述 headless 结果验收，提交 `59ff8c53` 并推送。原生窗口输入和横向滚动边界传播仍未检查，不影响对本次 headless 验收范围的说明。

系统监控标签焦点顺序已按上述 GPUI 模拟结果验收，提交 `aeec4ea8` 并推送；原生窗口的键盘与辅助功能树仍未检查。

共享导航的 API 图标已按原型统一为花括号，桌面、紧凑栏和抽屉的 GPUI 渲染测试通过；该改动仍属于未提交的共享外壳。SQLite 预览的 headless 操作已打开真实连接和 `main.users` 的右键菜单，但点击“修改表”后没有观察到表设计器。当前不能区分模拟输入限制和实际功能问题，端到端验收未通过；失败测试与输出保存在 `/tmp/ramag-sqlite-ui-investigation/`。

按组件测试方式补充绘制后重试，GPUI 测试调度器报告 SQLite 的 Tokio 线程向测试线程调度任务，测试被判为非确定性；调整等待方式后仍未稳定通过。失败测试和临时测试依赖已从工作区撤回，诊断材料仍保存在上述目录。不能据此判定产品功能是否存在缺陷。

完成图标调整和测试清理后再次验证：工作区测试 2911 项通过、29 项忽略；预览测试 5 项通过、1 项忽略。全目标检查、严格 Clippy、格式、源文件大小、差异检查以及应用和预览构建均通过。仓库中未发现可直接复用的真实 SQLite 与 GPUI 测试调度器联合测试方式。

Mac 解锁后使用隔离 SQLite 预览完成原生窗口检查：连接样例库，从 `main.users` 的右键菜单打开表设计器，确认加载 16 个字段；深浅主题均能滚到末行。暗色窗口中编辑末行名称并切换复选框后放弃更改，重新打开后原字段名仍在。此前 headless 端到端测试失败不能证明该原生操作存在缺陷。窗口还显示 `Virtual views` 刷新失败，原因待核查；Windows 原生行为仍未检查。

用户同意后，抽屉延迟聚焦回调增加了打开状态检查。回归测试在修复前复现关闭后焦点回到隐藏抽屉，修复后通过。响应式外壳、导航和该修复作为同一切片提交 `cc56217b` 并推送；工作区测试 2912 项通过、29 项忽略，全目标检查、严格 Clippy、格式、源文件大小、差异检查与应用构建均通过。原型配色和各工具页面仍需继续迁移。

SQLite 隔离表设计器预览已作为独立验收工具提交 `6b078d31` 并推送。`Virtual views` 报错的原因是对象树把驱动按接口约定返回的 `NotImplemented` 显示成加载失败；应在对象树区分不支持和真实错误，不修改 SQLite 驱动的返回约定。

数据库树现已区分不支持、支持但无条目和真实加载失败；不支持时隐藏可选目录。连接切换和后续成功刷新可恢复该目录。数据库包 384 项测试、严格 Clippy、格式、源文件大小和差异检查通过；修复已提交 `90df3105` 并推送。更新后的隔离预览已启动，但 Mac 再次锁屏，修复后的原生窗口尚未复核。

共享主题已按原型 `#ramag-interface-concept` 的明暗背景、表面、边框、文字与中性主按钮调整；导航选中态使用中性底色。浅色成功色略微加深，以保证状态标签文字在实际叠色背景上的对比度。数据库树尺寸徽标和 Redis 数值高亮也按新主题修正。桌面首页、紧凑导航和短窗口抽屉的明暗离屏截图已检查；API 内容是合成占位，不能代表真实页面验收。工作区测试 2917 项通过、29 项忽略，预览测试 5 项通过、1 项忽略；全目标检查、严格 Clippy、格式、源文件大小、差异检查和构建通过。主题切片已提交 `3acc5b51` 并推送。

#### 当前状态核对（2026-11-18）

较早的“主题仍不一致”记录是当时状态，现由后续提交更新。共享外壳与抽屉焦点修复 `cc56217b`、主题 `3acc5b51`、表设计器字段滚动 `59ff8c53` 和系统监控标签焦点 `aeec4ea8` 均已按用户允许的 headless 范围验收并提交。锁屏期间完成的测试和离屏截图不证明原生窗口或系统辅助功能树行为。Windows 原生窗口仍未检查。

当前运行时主题提供背景、表面、抬升表面、边框、文字、弱化文字和选中背景；悬停背景映射到 `theme.list_hover`，选中背景映射到 `r-raised`。原型 `r-strong-line` 和 `r-soft` 没有同名的独立运行时令牌。浅色状态绿使用 `#176F46`，以通过实际状态底色上的小字对比检查；原型色 `#187448` 在该叠色背景上不足 4.5:1。设计约定记录这些映射和差异。

SQLite 表设计器已在修复数据库树状态前完成过原生窗口检查；提交 `90df3105` 后，macOS 原生窗口确认 SQLite 不再显示不支持的虚拟视图目录及其错误。隔离预览中的查询标签可以创建和关闭。查询栏已统一使用共享尺寸，并修复浅色主题下新增按钮图标不可见的问题，提交为 `3591b288`。修复后的按钮在明暗主题离屏截图中可见；修复后因锁屏未复核原生窗口。数据库包 384 项测试、全目标检查、严格 Clippy 和构建通过。

共享面板已使用主题的 6px 圆角，提交为 `1441a2f8`。明暗主题离屏截图显示面板圆角及内容；相关测试 8 项通过，格式、严格 Clippy、源文件大小、差异检查和构建通过。该次面板验收没有原生窗口证据，外部服务集成不适用。

截至上述 2026-11-18 核对，首页搜索和布局切换、内容密度设置及其他工具页面仍是后续工作。历史记录中的测试失败、当时未验收项和中间提交顺序保留为过程证据，不代表当前状态。

#### 本轮收尾（2026-11-20）

内容密度设置已提交并推送 `a2cfc5df`。标准档保持原有行高；紧凑档调整主导航、数据库对象树和结果行。拖拽落点与行高同步，结果表测试检查了较大字号、复选框和新增行输入。首页卡片随后接入同一设置。

首页搜索、分类和网格／列表视图已提交并推送 `4f30e35b`。内置工具按用途分类，未知工具归入“其他”。搜索和分类生效时暂停拖拽，清除筛选后恢复。macOS 隔离窗口已检查搜索、列表切换和紧凑密度；当时发现分类菜单的系统辅助功能名称缺失。修复后，GPUI 测试验证了六个菜单项名称和选择操作；系统再次锁屏，修复后的原生辅助功能树未复核。

API 工作区改造已提交并推送 `b5d92c1c`。请求导航、标题、目标栏及请求／响应区域已按原型调整。明暗主题离屏截图覆盖 360×640、1024×768 和 1440×900；360px 下的 HTTP 和 gRPC 输入及操作边界有回归测试。该次截图使用隔离数据，没有连接真实 API；API 原生窗口尚未复核。

全工作区串行测试 2928 项通过、29 项忽略；API 包串行测试 61 项通过、3 项忽略；数据库包 385 项测试通过。全工作区严格 Clippy、格式、源码大小、差异检查及应用与预览构建通过。API 包首次并行测试有 8 项异步操作超时，单项及完整串行复跑通过。构建仍报告第三方 `block` 的未来兼容性提示和 macOS 链接器展开表大小提示。未启动外部服务，本轮结果不作为外部服务集成测试证据。

主要工具页面已完成逐页切片。当前原型验收范围使用 macOS 原生窗口、GPUI headless 测试和截图。Windows 原生 UI 不属于本次范围。设置、更新、插件、MongoDB、Redis 和端口转发的代码审查与定向测试已完成。

#### Windows API 工作区复核（2026-11-21）

使用 Rust stable 1.100.0、Windows MSVC Debug 和隔离的 `ui-preview api-local`，复核桌面文字导航和 1024×768 工作区的图标导航。核对了明暗主题、请求集合、请求与响应分栏，以及当前工具在 Windows 辅助功能树中的名称。主题切换按钮现在会读出将切换到的主题。HTTP 方法和地址、gRPC 地址、服务和方法均提供明确的辅助名称。

连接失败曾只显示在响应标题右侧，正文仍显示“尚未发送”。响应区现在常驻显示错误并向 Windows 辅助功能树提供警报。若已获得响应但断言失败，正文仍可查看。补充无头回归测试，覆盖初始状态、连接失败、带正文的失败和恢复。

WSL `Ubuntu-24.04` 使用已有的 Docker 测试服务。HTTP 镜像为 `ramag-api-http-test:python-3.12.11-alpine-3.22`，回环端口为 `18089`。gRPC 镜像为 `ramag-api-grpc-test:rust-1.100.0-bookworm`，回环端口为 `18090`。两个服务均已核验健康，保持运行。真实 Windows 窗口返回 HTTP 200 和 gRPC 一元调用回显；使用未监听的回环端口复现连接失败，并核对警报和保留的请求地址。三个 Docker API 集成测试通过。真实窗口的取消完成、拖动分栏、首页交互和其他工具仍需相应证据。

Windows MSVC 工作区串行测试 2920 项通过、28 项忽略。全目标检查、严格 Clippy、格式、源码大小与差异检查，以及应用和隔离预览构建均通过。

#### Windows SQLite 会话页头复核（2026-11-21）

隔离的 `ui-preview sqlite-designer` 复现了两个问题：本地文件路径后显示了网络端口 `:0`，长路径换行时压缩了结果区。数据库会话页头现在按原型保留单行连接名称、单行地址和独立状态位置，悬停可查看完整文字。连接列表、对象树、会话页头和连接选择器共用地址格式。网络连接继续显示主机和端口。

Windows 1024×768 原生隔离窗口验证明暗主题、长路径省略、连接状态和从 `main.users` 读取一行真实 SQLite 数据。无头测试检查 360×640、1024×768、1440×900 下长名称和路径不会挤压状态或增高页头。这个切片使用临时 SQLite 文件，Docker 集成不适用。窄屏对象对话框及其他数据库驱动的原生操作仍需验收。

Windows MSVC 工作区串行测试 2921 项通过、28 项忽略，含数据库包 386 项。全目标检查、严格 Clippy、格式、源码大小与差异检查，以及应用和隔离预览构建均通过。

#### 窄屏数据库对象导航（2026-11-21）

在 760px 及以下窗口，“对象”按钮打开居中的数据库对象对话框。对象树复用当前会话的搜索、选择和上下文操作，查询区保持全宽。选择表后关闭对话框，通过现有查询流程显示数据。宽窗口保留可调整分栏。从窄窗口放大时，已打开的对话框保留到关闭，随后恢复桌面对象树。

无头测试覆盖 360×640 和 360×240 下的对话框边界、Tab 焦点约束、Esc 关闭、焦点返回、选表关闭和放大后恢复分栏。Windows 使用 `ui-preview sqlite-designer dark 360 640 --compact-window` 打开隔离预览。Windows 将实际窗口宽度调整为约 508px。实测明暗主题、选中临时 SQLite 表并读取一行、Esc 关闭后用 Enter 重新打开，以及使用关闭按钮。Windows 辅助功能树显示对话框角色与两个按钮的名称，对话框节点本身尚未提供名称。生产窗口仍以 1008px 为最小宽度。

Windows MSVC 工作区串行测试 2922 项通过、28 项忽略。全目标检查、严格 Clippy、格式、源码大小、差异检查、应用与预览构建通过。仅使用临时 SQLite，Docker 集成不适用。

#### 窄屏 API 工作台（2026-11-21）

760px 及以下窗口通过“请求集合”打开居中弹窗。弹窗复用原请求搜索、保存请求和执行历史，选中请求后关闭并把焦点返回入口。主区一次显示请求或响应，执行时打开响应，编辑内容在页签切换后保留。工作区加载失败显示重试，保存等操作仍在当前请求页提供反馈。gRPC 地址在窄屏独占一行，服务与方法放在下一行。宽屏保留集合侧栏及两条可拖动分隔栏。

GPUI 无头测试覆盖 360×640 搜索、选择请求、发送失败、焦点返回、嵌套清空确认和放大后恢复分栏，以及 360×240、1024×768、1440×900 的主要区域边界。Windows MSVC 隔离预览检查了 360×640 内容区的明暗主题、已保存请求切换、HTTP 200、gRPC 一元回显和取消延迟 HTTP 后的状态。1440×850 隔离预览保留宽屏三栏。Windows 辅助功能树显示弹窗角色和“关闭请求集合”按钮名称，弹窗节点仍未提供名称。生产应用保持 1008px 最小窗口宽度。

WSL `Ubuntu-24.04` 使用已有的 `ramag-api-http-test:python-3.12.11-alpine-3.22` 和 `ramag-api-grpc-test:rust-1.100.0-bookworm`，两者健康并通过回环端口 `18089`、`18090` 提供服务。三个 API Docker 集成测试通过，保留测试服务。API 库测试 63 项通过，Windows MSVC 工作区串行测试 2923 项通过、28 项忽略。格式、全目标检查、严格 Clippy、应用与隔离预览构建、源码大小及差异检查通过。

2026-11-27 补充修复了数据库对象弹窗和 API 请求集合弹窗的标题语义。标题节点现在提供稳定 ID、Heading 角色和辅助名称，现有窄屏对话框回归测试通过。修复提交为 `3edb7e53`。

#### Kafka 集群导航和工作区页签（2026-11-21）

按[各工具页面设计](../DESIGN.md#各工具页面设计)统一集群导航、页头状态、刷新入口及工作区页签。宽窗口保留左侧集群导航。760px 及以下使用“集群”按钮打开居中对话框，复用列表、搜索、新建和重试。选择集群后恢复主工作区，关闭后焦点返回入口。集群行提供包含名称和地址的按钮语义。主区使用共享下划线页签和溢出菜单，配置页的保存和删除入口保留在对应操作区。

Windows MSVC 使用 `ui-preview kafka` 运行隔离原生窗口，覆盖 360×640 窄屏与 1440×850 桌面的明暗主题。实际打开、关闭并选择集群，核对 Esc 后的焦点、系统辅助功能树中的集群按钮和关闭按钮、连接失败与重试、页签溢出菜单及配置页保存入口。从独立测试 Topic 按 Offset 读取一条消息。系统辅助功能树的对话框节点和 GPUI 页签溢出按钮仍缺少名称。无头测试覆盖 360×240 的关键操作、680px 对话框边界、焦点恢复和多宽度的概览、Topic、消息等页面。

在 WSL `Ubuntu-24.04` 中通过 Compose 启动 `apache/kafka:4.0.0`，核验容器健康和 Windows 回环端口 `19092`。六项使用实际 Broker 的集成用例通过，覆盖连接、主题管理、消费者组和偏移量、消息生产、读取与搜索 5000 条测试数据。Connect、Schema Registry、ksqlDB 和指标端点未在本次运行接入。测试结束后停止本次启动的 Broker，保留测试卷。

Kafka 库测试 38 项通过，Windows MSVC 工作区串行测试 2923 项通过、28 项忽略。格式、全目标检查、严格 Clippy、应用与隔离预览构建、源码大小和差异检查通过。

#### MQTT Broker 导航和消息工作区（2026-11-21）

MQTT 按[各工具页面设计](../DESIGN.md#各工具页面设计)统一页头状态、Broker 配置选择和工作区页签。宽窗口保留 Broker 配置栏。窄窗口使用“Broker 配置”按钮打开居中对话框，复用搜索、新建和配置列表。配置行提供包含名称、连接状态和地址的按钮语义。主区使用共享下划线页签，发布、订阅、本地服务和 Mosquitto 管理保留原有操作。

Windows MSVC 使用 `ui-preview mqtt` 运行隔离原生窗口，覆盖本次用户要求的主要工作区流程。实际检查 Broker 配置对话框、Esc 关闭后的焦点返回、连接成功状态、发布 Topic 和 Payload、发布成功提示、订阅页和订阅启动状态。使用 WSL `Ubuntu-24.04` 的 `eclipse-mosquitto:2.0.20`，通过 Windows 回环端口 `18883` 验证发布消息，并由独立 `mosquitto_sub` 收到 `ramag-mqtt-native-acceptance`。

MQTT 视图库测试 33 项通过。收尾检查覆盖格式、源码大小、工作区检查、严格 Clippy、应用与隔离预览构建和差异检查。按 2026-11-21 用户要求，后续不再执行窄宽度专项测试。系统辅助功能树已显示 Broker 配置按钮、关闭按钮和包含连接信息的配置行名称，页签菜单的底层溢出按钮仍使用组件默认名称。

#### SSH 工作区页签和连接导航对齐（2026-11-22）

SSH 管理器和工作区沿用共享中性色表面。连接管理标签、SSH 工作区标签和终端标签统一使用工作台标签高度与选中背景。工作区页头复用共享入口页头，连接状态、主机地址和“连接管理”入口保持同一操作层级。SFTP 路径栏使用共享工具栏高度，保留路径跳转、滚动和拖放操作。连接列表的选中行使用共享选中表面，SSH、SFTP、PTY 和端口转发行为保持原有实现。

本轮完成格式、源码大小、`ramag-tool-ssh` 全目标检查、严格 Clippy 和差异检查。按用户要求跳过窄宽度专项测试，SSH 原有的宽度相关测试未重新运行。下一批继续处理对象存储、容器、Git、剪贴板和系统监控页面。

#### 对象存储工作区表面和导航对齐（2026-11-22）

对象存储工作区复用共享中性色表面、选中表面和悬停表面。云存储账号管理与已打开账号页签统一使用工作台页签高度，Bucket 导航、对象路径、对象目录、详情头部和传输浮层统一使用工作台工具栏高度。对象列表与 Bucket 列表保留搜索、排序、上传、下载、删除、详情、传输取消和路径跳转行为。

传输浮层补充复用主题半径，和工作区面板保持一致。修复提交为 `f3d32caa`。

Windows stable Rust `1.100.0`、MSVC x64 下完成 `ramag-tool-object-storage` 全目标检查和严格 Clippy。对象存储界面库 `42 passed / 0 failed`，其中完整库测试误包含既有窄宽度用例。构建 `object-storage-native-preview` 通过，并在 Windows 真实窗口中核对本机离线数据的账号页签、Bucket 列表、对象目录和搜索控件。

#### 容器资源导航和表格对齐（2026-11-22）

容器工作区、资源导航、表头和选中行采用共享中性色。导航按钮通过组件的配色接口设置悬停状态，修复直接注册第二个悬停样式导致的渲染崩溃。回滚范围限于本次视图样式和验收记录。

容器资源概览卡补充复用主题半径，和共享面板保持一致。修复提交为 `8175339f`。

Windows stable Rust `1.100.0`、MSVC x64 下通过全目标检查、严格 Clippy 和 `ui-preview` 构建。三项定向测试覆盖四类资源表格、长表格滚动和排序。按用户要求跳过窄宽度用例。Windows `1440×900` 预览核对明暗主题、容器与镜像列表切换，以及测试容器详情的打开和关闭。预览通过临时只读命名管道访问 WSL `Ubuntu-24.04` 的 Docker Engine `29.1.3`。测试容器 `ramag-api-http-test` 使用 `python-3.12.11-alpine-3.22` 测试镜像，状态为健康，端口为 `127.0.0.1:18089/18091`。验收后关闭预览和命名管道，保留已有容器。

Git、剪贴板和系统监控页面的本轮表面修复已完成并已记录。

#### 剪贴板工作区表面统一（2026-11-27）

剪贴板列表选中项和悬停项使用共享抬升表面。详情区使用共享表面，并按窗口宽度使用左边界或上边界。搜索、筛选、复制、固定、删除、撤销和详情预览行为保持不变。改动已提交并推送 `fcf0bc94`。

剪贴板库串行测试 28 项通过，包级严格 Clippy、格式、源码大小和差异检查通过。该切片没有新增系统剪贴板读取，外部服务集成不适用。

#### Git 工作区页头统一（2026-11-27）

Git 工作区新增共享页头，显示仓库、分支、ahead/behind、变更数量或当前 Git 操作状态。页头复用工作台工具栏高度和主题中性色。活动仓库页签改为单行标题，完整标题由工作区页头显示。窄窗口和桌面窗口使用不同标题宽度，长名称保持可访问。改动已提交并推送 `47ef1457`。

Git 库串行测试 191 项通过、6 项忽略，包级严格 Clippy、格式、源码大小和差异检查通过。真实窗口和外部 Git 仓库操作不属于本次本机验收范围。

Git 工作区后续表面复核将活动仓库页签、文件页签和差异空态统一为共享中性色与主题半径。文件来源状态仍使用语义色。该修复已提交并推送 `3c5d931a`。Git 库串行测试 191 项通过、6 项忽略，严格 Clippy、格式、源码大小和差异检查通过。

#### 系统监控面板半径统一（2026-11-27）

系统监控分区改为读取主题半径，和其他工具面板共用 6px 运行时令牌。该修复已提交并推送 `b6750579`。系统监控库串行测试 114 项通过，严格 Clippy、格式、源码大小和差异检查通过。

#### 设置、更新和插件页面原生复核（2026-11-27）

macOS 隔离原生窗口已复核设置、关于与更新、插件三个页面。设置页显示主题、内容密度、字号、字体和滚动条选项，关于页显示版本、更新状态、自动更新开关和检查入口，插件页显示运行概览、安装入口、目录来源、空状态和第一方插件目录。系统辅助功能树提供这些页面主要按钮、开关和输入的名称。插件验收使用空目录状态，不下载或执行外部插件。

这次复核没有发现新的视觉差异。插件目录签名、下载、安装、沙箱和进程树的既有功能验收仍按历史记录保留未完成状态。

插件诊断页面的 headless 测试 11 项通过，覆盖空状态、目录加载错误、安装反馈和卸载确认。插件原生失败状态复核因 macOS 锁屏未完成。

2026-11-28 在 macOS 解锁后使用 `ui-preview plugin-failure dark 1440 900` 复核插件失败页面。页面显示一个就绪插件和一个待处理失败插件，设置入口辅助名称包含待处理数量，插件页的本地归档入口、目录地址输入和刷新按钮均可见。辅助功能树提供主要入口名称。预览使用隔离插件状态，不下载或执行外部插件。

2026-11-27 运行了 VCS Metal 像素截图测试。GPUI headless 几何和交互测试通过，像素截图测试因 macOS 平台必须在主线程创建而失败，未生成截图文件。该结果只证明当前测试入口不能在普通 Cargo 测试线程完成截图，不作为像素截图通过证据。

随后增加独立主线程运行器 `cargo run --locked -p ramag-tool-vcs --example vcs_metal_screenshot`。运行器使用隔离 Git 数据、主线程 Metal 平台和 offscreen window，生成 `/tmp/ramag-ui-headless/vcs-repo-list-metal-1024x768.png`。截图尺寸为 2048×1536 Retina 像素，对应逻辑窗口 1024×768，已检查仓库导航、搜索工具栏、空状态、错误提示和操作按钮。截图运行器保留在 VCS examples 中，供后续 macOS 像素复核复用。

2026-11-27 使用 GPUI `HeadlessAppContext` 和生产 `HomeView` 生成首页明暗主题截图。1440×900 截图检查标题、搜索、分类、视图切换、工具卡片和长描述。360×640 截图检查窄窗口滚动、卡片单列排列、操作入口和内容边界。截图保存在 `/tmp/ramag-ui-headless/home-light-1440x900.png`、`home-dark-1440x900.png`、`home-light-360x640.png` 和 `home-dark-360x640.png`。临时示例入口已清理。

同日再次运行完整工作区串行测试，2933 项通过、29 项忽略，0 项失败。当前 `main` 与远端同步，工作区保持干净。

MongoDB、Redis 和 SSH 专用页面在本轮完成最新串行定向测试。MongoDB 105 项、Redis 113 项和 SSH 93 项通过，SSH 1 项忽略。结果支持现有控件级圆角与共享表面约定，未发现新的页面级差异。端口转发的业务行为测试包含在 SSH 包中，真实外部连接仍使用既有验收边界。

端口转发独立 UI 测试 2 项通过，覆盖配置编辑和工作区启动、停止入口。真实 SSH 转发连接仍按现有外部环境要求验收。

#### SQL 查询失败反馈一致性（2026-12-07）

基于主线 `1c34b55f` 对照当前 API 响应错误提示和共享 Pulse 组件。
SQL 查询结果失败正文缺少有界滚动视口及与 API 一致的 Alert 辅助语义；长错误内容可能挤压结果区域。
本切片只修改结果错误展示，复用共享状态提示、失败颜色与 Alert 语义，固定重试与复制完整错误信息的操作区。
保留原始错误正文、现有重试事件、查询执行、取消、结果和连接状态；不访问外部数据库，不修改凭据。
新增隔离 Headless GPUI 回归，检查明暗主题下长错误滚动、固定按钮、原始错误保留和运行状态切换；
复用现有重试测试。验证命令：`cargo test --locked -p ramag-tool-dbclient --lib -- --test-threads=1`，
以及 Desktop CI 的格式、全目标检查、严格 Clippy 和工作区测试。
[Desktop CI #47787928153](https://github.com/bruceblink/ramag-platform/actions/runs/47787928153)
三平台质量门禁通过，Linux/macOS 日志核验长错误滚动、固定操作按钮与原有重试回归通过。
PR #3 经 Rebase 合并至 `096b0987`；真实窗口、像素级截图和系统辅助功能树仍未验收。
回滚仅涉及 SQL 结果错误界面及对应测试。

#### SQL 结果状态反馈一致性（2026-12-07）

以 `096b0987` 为基线，继续统一 Empty、Running、Released 及 RowSearchBlocker。
复用共享 Pulse 状态提示和有界滚动视口，区分尚无结果、执行中、结果释放、ID 转换中和转换失败；
失败保留 Alert 语义，非错误使用 Status。保留完整释放原因、编辑器文本、搜索操作和既有结果内存预算；
不把转换等待显示为失败，不修改转换器、查询执行、结果淘汰或取消规则。
增加明暗主题状态切换和布局回归，分别覆盖生产 SQL 结果面板和 ID 转换提示渲染器；
后者使用注入状态，不声称执行外部转换程序。验证命令：
`cargo test --locked -p ramag-tool-dbclient --lib -- --test-threads=1` 及 Desktop CI。
[Desktop CI #47791957768](https://github.com/bruceblink/ramag-platform/actions/runs/47791957768)
三平台质量门禁通过；Linux/macOS 日志确认 SQL 状态转换、编辑器内容保留与 ID 转换提示回归通过。
PR #4 经 Rebase 合并至 `25929060`。未取得原生窗口、辅助功能树及像素级截图证据；
ID 转换使用注入状态，不代表实际外部转换程序验收。回滚仅涉及本切片状态展示和测试。

#### Redis Key 详情状态反馈一致性（2026-12-07）

以 `25929060` 为基线，复用现有 Pulse 状态提示，统一未选择 Key、值加载中、加载失败及无值状态。
使用 Status/Alert 辅助语义；长错误正文使用有界滚动视口，重试按钮保留在视口之外。
不修改 Redis 驱动、请求代际、Key 读取、集合与标量虚拟滚动、写权限、TTL 和容量查询行为。
增加明暗主题 Headless GPUI 回归，覆盖长错误滚动、固定重试按钮、模拟驱动重试成功、旧提示退出、
TTL/容量局部错误不隐藏已加载值。使用现有模拟服务，不访问外部 Redis 或凭据。
验证命令：`cargo test --locked -p ramag-tool-redis --lib -- --test-threads=1` 及 Desktop CI。
[Desktop CI #47809682322](https://github.com/bruceblink/ramag-platform/actions/runs/47809682322)
三平台 PR 质量门禁通过，Linux/macOS 日志确认长错误滚动、固定重试、模拟驱动恢复及加载上限回归通过；
PR #5 经 Rebase 合并至 `f645595e`。Linux/macOS 原生窗口冒烟通过，但本次 PR 跳过安装包构建上传及 Windows 打包冒烟；
Redis 专项原生截图和系统辅助功能树仍待复核。真实外部 Redis 集成不属于本次纯展示切片。

#### Redis Key 对象树状态反馈一致性（2026-12-07）

以 `f645595e` 为基线，修复未加载或不完整扫描可能误呈空库、完整错误挤压底部续扫操作的问题。
区分未连接、准备搜索、扫描中、扫描失败、资源限制、暂停、未加载、无匹配及无 Key；
无匹配和无 Key 仅描述当前已加载结果，不据旧快照推断服务端全库状态。
长错误使用有界可滚动提示；存在保留行时不遮蔽虚拟树或续扫按钮。
保留 SCAN/MATCH、取消、失败续扫、请求代际、缓存与写权限契约，不访问真实 Redis。
增加明暗主题隔离对象树回归，检查状态互斥、保留行、错误滚动及模拟驱动失败续扫保留 cursor。
验证命令：`cargo test --locked -p ramag-tool-redis --lib -- --test-threads=1` 及 Desktop CI。
[Desktop CI #47816000982](https://github.com/bruceblink/ramag-platform/actions/runs/47816000982)
三平台 PR 质量门禁通过；Linux/macOS 实际日志确认对象树状态区分、长错误滚动、保留行和失败续扫回归通过。
PR #6 经 Rebase 合并至 `5ce486a1`。真实服务和专项原生截图仍未验收。

#### MongoDB 查询结果状态反馈一致性（2026-12-07）

以 `5ce486a1` 为基线，复用 Pulse 提示统一执行中、尚无结果、构建表格、影响行数、空钻取、
无文档、ID 转换和派生行视图状态；失败使用 Alert，非错误使用 Status。
完整查询错误进入独立有界滚动区，固定重试入口；保留现有错误和内存释放文案及重试事件。
不修改命令执行、取消、分页、筛选、钻取、转换器、写权限与内存预算。
增加明暗主题 Headless GPUI 回归，覆盖长错误滚动、固定重试、原始错误与编辑器文本保留、
无网络的非法 JSON 重试及状态恢复；保留原有三宽度回归。验证命令：
`cargo test --locked -p ramag-tool-mongodb --lib -- --test-threads=1` 及 Desktop CI。
[Desktop CI #47822053937](https://github.com/bruceblink/ramag-platform/actions/runs/47822053937)
三平台 PR 质量门禁通过，Linux/macOS 日志确认长错误滚动、固定重试、非法 JSON 恢复及原有重试回归通过。
PR #7 经 Rebase 合并至 `da7f961d`。PR 跳过安装包构建上传及 Windows 打包冒烟；原生专项截图、
系统辅助功能树及真实 MongoDB 服务未验收。

#### MongoDB 集合树状态反馈一致性（2026-12-07）

以 `da7f961d` 为基线，区分未连接、尚未加载、数据库加载、搜索中、搜索覆盖不完整、系统库隐藏、
无匹配、无数据库与加载失败。数据库列表成功标记仅用于展示，不改变自动刷新策略。
虚拟行保留 28px 固定高度，集合局部状态使用共享 Pulse 标签；全局及相关单库完整错误进入独立有界滚动区域，
保留已加载的数据库、集合、选中项与刷新操作。搜索中隐藏的失败数据库也纳入诊断，避免将局部结果误认为全量。
保留连接代际、搜索补齐、缓存预算、系统库开关、刷新事件及写权限，不访问真实服务。
增加明暗主题 Headless GPUI 回归，验证空态及不完整搜索区分、长错误滚动、保留行及状态恢复。
验证命令：`cargo test --locked -p ramag-tool-mongodb --lib -- --test-threads=1` 及 Desktop CI。
[Desktop CI #47952289550](https://github.com/bruceblink/ramag-platform/actions/runs/47952289550)
三平台 PR 质量门禁通过，Linux/macOS 日志确认空态、部分搜索、长错误滚动、保留集合及搜索缓存回归通过。
PR #8 经 Rebase 合并至 `657e3867`。注入状态测试不代表实际服务或原生专项截图验收。

#### Kafka 模块产品收敛与重构（2026-12-10，现行）

用户明确将 Kafka 模块定位为 AKHQ 风格的原生桌面 Kafka 管理客户端，而非全生态运维控制台。
范围仅限 Kafka 模块；Ramag 的共享应用外壳、其他工具、存储体系、项目架构与质量门禁保持不变。
参考 [AKHQ 官方功能](https://akhq.io/) 和 [AKHQ 源码仓库](https://github.com/tchiotludo/akhq)，
以日常资源操作为产品边界，不照搬服务端部署、权限平台和全部生态功能。

现行功能范围：
- 核心：本地集群连接配置、Topic 搜索与列表、分区、消息浏览/检索/发送、消费者组与 Lag。
- Topic 创建、分区扩容、删除和具体资源配置使用现有只读保护、明确授权及确认，不引入默认远程写入。
- Schema Registry 和 Kafka Connect 为可选辅助能力；最终仅在已配置时占用资源导航。
- 集群信息只承担连接诊断与 Broker 摘要。独立的周期指标监控不再是产品核心。
- ACL 编辑、ksqlDB 查询、全局远程配置管理退出现行产品路线；不继续其原生窗口专项。
  暂时保留已验收的协议适配、旧配置字段和历史回归，避免破坏存量连接；待替代工作流验收后审计并清理无引用代码。
  不删除用户数据，不以隐藏界面代替后续实现收敛，不宣称已完成生产安全或完整视觉验收。

新执行队列（替代 Kafka 的 KUI-9 剩余专项，不影响其他模块）：
- KRC-1：默认进入 Topics；五个资源导航入口，集群信息与连接设置移至辅助入口；
  移除 ACL/ksqlDB 导航与概览快捷入口、ksqlDB 配置编辑入口；保留旧配置值；
  指标周期刷新仅在集群信息页面运行，离开时取消。消息入口暂时保留，以免中断运行中的读取/消费/发送流程。
- KRC-2：重构 Topic 列表和详情，消息浏览/检索/发送、分区和资源配置归入 Topic 上下文；
  优先列表与结果空间，精简默认筛选，确保长文本、窄窗口和进行中的任务可达。
- KRC-3：消费者组聚焦成员、订阅 Topic、位点与 Lag，保留必要的显式确认操作。
- KRC-4：简化连接表单，将 Schema Registry / Kafka Connect 作为按配置启用的可选资源，保留只读状态与刷新。
- KRC-5：审计并移除不再需要的 Kafka 专属 UI、后台刷新和无引用实现，检查保存配置兼容性；
  仅对新范围执行真实服务、原生窗口、辅助功能与跨 DPI 验收。不得以历史专项要求扩大范围。

按 KRC-1 至 KRC-5 顺序提交独立 PR；每片保持严格 Clippy、Rustfmt、现有测试与 Desktop CI 门禁，
测试必须覆盖新入口和保留功能，不删除仍有效的安全回归。历史记录中的旧专项待办不再构成当前开发任务。

KRC-1 本地验收：默认 Topic 入口、五项资源导航、上下文辅助入口及诊断刷新生命周期已实施；
删除 ACL/ksqlDB 的用户导航与概览卡片，保留旧面板内部回归和已保存配置兼容性。
新增默认入口及离开集群信息页取消刷新测试。首轮测试发现窄窗口连接设置标签偏移，
新建连接只保留配置页标签后复验通过；严格 Clippy 首次发现测试中禁止的 panic!，改为显式断言后通过。
最终 Kafka 模块 56 项、共享 UI 212 项，共 268 项测试全部通过，0 失败、0 忽略；
workspace 全目标严格 Clippy、Rustfmt、源码尺寸、日志规范和 diff 检查通过。
证据在 Sprite 的 `/home/sprite/workspace/ramag-native-ui-test`：
akhq-navigation-regression-final.log、akhq-navigation-workspace-clippy-final.log 及对应退出码。
三平台 CI 和新范围完整原生视觉验收仍需独立核实；不以旧版截图或编译结果证明视觉通过。
KRC-1 主线 Desktop CI [#48469353091](https://github.com/bruceblink/ramag-platform/actions/runs/48469353091) 已通过。

KRC-2 第一切片：移除独立消息导航，Topic/Partition 与消费者组 Offset 定位共用消息上下文；
运行中的消息任务具有返回入口，切换目标前必须显式完成或取消任务，保留写入确认和只读保护。
首次 Linux 回归发现旧指标定位测试仍要求隐式取消读取，已补充拒绝切换、显式取消、重新定位验收。
[PR #29](https://github.com/bruceblink/ramag-platform/pull/29) 经 Rebase 合并至 `f2f9b402`；
[Desktop CI #48480407976](https://github.com/bruceblink/ramag-platform/actions/runs/48480407976) 源码及三平台门禁通过，
Linux/macOS Kafka 模块各 56 项通过、0 失败、0 忽略。

KRC-2 第二切片：从连接设置移除全局运行配置入口，迁移至选中 Topic 的上下文子页；
固定资源类型及名称，仅允许当前集群和当前 Topic 的配置读取与确认写入，保留同一资源的快照及编辑草稿。
继续保留协议适配和历史回归，不开放全局 Broker 配置编辑入口。
[PR #30](https://github.com/bruceblink/ramag-platform/pull/30) 经 Rebase 合并至 `93828746`；
[Desktop CI #48484859425](https://github.com/bruceblink/ramag-platform/actions/runs/48484859425) 源码及三平台门禁通过，
Linux/macOS Kafka 模块各 56 项通过、0 失败、0 忽略。

KRC-2 第三切片：默认折叠高级消息筛选，保留显式 Partition、范围、Limit、搜索输入及读取/取消入口；
持续展示有效搜索字段和匹配模式，展开/收起不改变查询语义、任务代次或已有结果。
已绑定 Topic 时不重复显示可编辑 Topic 输入；短窗口允许滚动到有界结果区域。
新增默认折叠、筛选状态保持、结果高度和宽短窗口回归。
[PR #31](https://github.com/bruceblink/ramag-platform/pull/31) 经 Rebase 合并至 `59d9d1fd5626fa4e957186eff996bba86844eebf`；
[Desktop CI #48494764086](https://github.com/bruceblink/ramag-platform/actions/runs/48494764086) 源码及三平台门禁通过，
Linux/macOS Kafka 模块各 56 项通过、0 失败、0 忽略。首轮测试目标缺少类型导入的问题已修复。
合并前在 Sprite 对固定 PR head `41ba838992f951752b509798ac29edbc3e022c35`
执行 `cargo clippy --locked -p ramag-tool-kafka --all-targets -- -D warnings`，退出码为 0；
本地与合并主线文件树一致，远端开发分支已删除。

2026-12-10 的历史执行分工曾要求本地全目标编译通过后提交。
2026-12-11 用户明确取消 Sprite 独立编译与测试前置门禁，并保留本地 Rustfmt 与 Clippy 门禁，现行分工以本节为准：
Sprite 负责源码编辑、静态差异审查、格式及源码规范检查、严格 Clippy、提交与推送。
提交代码前执行 `cargo fmt-check` 和受影响 crate 的 `cargo clippy --locked -p <crate> --all-targets -- -D warnings`；
跨 crate 公共接口变更覆盖相关生产者与消费者，必要时执行 `cargo clippy-all`。
Clippy 本身包含类型检查，不再重复执行独立的 `cargo check`、`cargo build` 或 `cargo test`。
本地格式或 Clippy 未通过时不得提交推送。GitHub Desktop CI 负责三平台完整编译、严格 Clippy 与全部回归测试；
保留现有 `cargo clippy-all` 和 `cargo test-all`，不新增重复编译步骤。每个代码 PR 必须核对最新提交的源码及三平台门禁均成功后
才允许 Rebase 合并，再清理已合并分支；CI 失败须修复并复验，不得绕过门禁。纯文档更新不触发代码 CI。
此变更只调整执行地点和提交前置条件，不降低 CI、真实服务或原生窗口验收标准；
KRC-5 所需原生构建产物由适用的 GitHub CI 构建取得，真实窗口交互证据仍需独立验收。

KRC-2 补充修复：历史读取与实时消费独立取消，共享资源上下文变更仍统一清理；
[PR #33](https://github.com/bruceblink/ramag-platform/pull/33) 经 Rebase 合并至 `e11685b3214fb202b3b2d89543b9ed2de5de2220`，
[Desktop CI #48509645514](https://github.com/bruceblink/ramag-platform/actions/runs/48509645514) 源码及三平台门禁通过，
Linux/macOS Kafka 模块各 56 项通过、0 失败、0 忽略；提交前本地全目标编译通过，合并后远端分支已删除。

KRC-2 代码实现及代码质量门禁已完成，真实窗口交互与辅助功能验收仍未完成。
当前 Sprite 为 Linux 环境，尚未取得最新 Windows 真实窗口 Computer Use 证据；
Linux 原生预览重建也受到存储 I/O 等待影响。旧预览、Headless GPUI 测试及 CI 不能替代真实窗口验收。
执行顺序调整：KRC-3、KRC-4 按代码质量门禁继续开发；未完成的 KRC-2 原生窗口证据并入 KRC-5 的整体验收，
作为明确的未关闭验收项保留，不降低验收标准，不宣告整体原生验收通过。



KRC-3 第一切片（已验收合并）：默认突出状态、成员、已观测 Topic 和 Lag；
Topic 摘要根据成员分配及位点快照去重，不将历史位点或未提交记录误称为完整当前订阅。
Offset 重置默认折叠，只读时隐藏；刷新或更换组及退出管理模式后收起，保留原有授权、快照新鲜度和明确确认保护。
本切片不新增远程管理操作，不修改协议适配或其他模块。
[PR #34](https://github.com/bruceblink/ramag-platform/pull/34) 经 Rebase 合并至 `783f8c8d9942a6de8ab22df63984f309162cde69`；
[Desktop CI #48561015163](https://github.com/bruceblink/ramag-platform/actions/runs/48561015163) 源码及三平台门禁通过，
Linux/macOS 的 Kafka 基础设施各 59 项、工作台各 57 项测试通过。修复 macOS 测试 HTTP fixture 接受连接后的阻塞模式，
不改变生产指标采集。提交前本地全目标编译通过，远端分支已删除。

KRC-3 第二切片（代码与远端检查及 Kafka 真实窗口基础交互已完成，消费者组分页的真实数据回读仍待补）：对消费者组已加载 Offset 快照采用每页 50 条的本地分页，
移除只能查看前 500 条的限制。分页不触发 Broker 请求，不改变 Lag 全量汇总或 Offset 重置的完整快照范围；
更换组、成功刷新或切换连接时回到第一页。保留从任意页的有效已提交位点打开消息上下文。
此前的本地编译复验已成功（退出码 0），修复了测试整数类型不明确的 E0689；
按 2026-12-11 新规则，Sprite 保留 Rustfmt 与严格 Clippy，独立编译和回归由 GitHub CI 承担。
Desktop CI 运行 `48699934569` 的源码质量、Windows x64、macOS 和 Linux x86_64 作业通过；
本地 Kafka 工作台 61 项测试也通过。2026-12-12 在 macOS Computer Use 的真实窗口中打开已保存的
`UI Acceptance Cluster`，连接本地 Kafka 后窗口显示绿色“已连接”状态；辅助功能树公开“概览”“Topics”“消息”“消费者组”、
“Schema Registry”“Kafka Connect”“ksqlDB”“ACL”“配置”页签。点击 Topics 后辅助功能树公开 Topic 筛选、
新 Topic 名称、Partition 数量、副本因子和复制名称操作；点击 Schema Registry 和 Kafka Connect 后分别公开筛选输入，
Schema Registry 公开刷新按钮，Kafka Connect 显示已读取连接器状态。真实窗口截图记录了 Schema Registry 空 Subject 状态和可见资源导航。
此前服务停止时的真实窗口也显示了“同步失败”诊断和 BrokerTransportFailure，错误状态可见且窗口保持可操作。
消费者组分页需要带有足量 Offset 数据的窗口回读，本轮未执行该动作，不能据此宣称分页真实窗口验收完成。
本轮额外启动 Kafka 4.0.0 服务，创建 120 分区的 `ramag.ui.consumer-pagination` 主题，并为
`ramag.ui.acceptance.group` 提交 120 个分区位点。使用生产 `RdkafkaDriver` 执行
`docker_kafka_lists_consumer_groups_and_offsets`，1 项通过；该结果证明服务读取路径可返回真实提交位点，仍不替代窗口分页点击和辅助功能树回读。

KRC-4 第一切片（代码、远端检查、真实服务和可选资源页签真实窗口验收已完成，端点移除的真实窗口回归仍待补）：Schema Registry 和 Kafka Connect
只在保存的非空端点存在时加入资源页签和概览卡片；未配置时仍保留连接表单入口，但不展示对应认证字段，
只读资源页保持未配置状态和手动刷新入口。切换连接或移除端点时清理对应快照，并将当前页签恢复到 Topics，
避免继续显示不可用资源。兼容历史空白端点配置，读取逻辑与导航使用同一判断。
新增可选资源导航、空白端点、概览卡片、连接表单和多窗口布局回归。
本地验证：`cargo fmt --all -- --check`、`cargo clippy --locked -p ramag-tool-kafka --all-targets -- -D warnings`、
`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1`，工作台 61 项测试全部通过。
2026-12-12 验收补充：提交 `77bbb5a0` 的 Desktop CI 运行 `48787534350` 曾因
`crates/ramag-tool-kafka/src/tests.rs` 超过 600 行失败。提交 `a9090c68` 将共享测试夹具移至
`test_fixtures.rs`，复验 Rustfmt、源码尺寸、日志规范、Kafka 严格 Clippy 和 61 项测试通过。
Desktop CI 运行 `48831022164` 的 Source quality、Windows x64、macOS 和 Linux x86_64 作业全部通过。
本机 Docker 使用 `apache/kafka:4.0.0`、`cp-schema-registry:8.3.1` 和 `apache/kafka:4.0.0` Connect，
回环端口为 `19092`、`18081` 和 `18083`。真实 Connect 空列表读取和 Schema Registry Subject 两个版本读取各 1 项通过，
测试完成后删除本轮创建的容器、网络和数据卷。2026-12-12 在 macOS Computer Use 的真实窗口中读取已保存的
Kafka Connect 和 Schema Registry 端点，窗口显示“已连接”，辅助功能树和可见画面均公开对应页签；点击两个页签后分别显示
筛选输入和只读资源状态。配置页辅助功能树回读了两个非空端点及集群名称，证明保存结果已进入真实窗口。
随后清空两个端点并执行保存时 macOS 锁屏，Computer Use 返回“需要手动解锁”的系统错误，保存后的页签收起和当前页签恢复 Topics
因此未完成真实窗口回读。端点移除、快照清理和 Topics 回退仍由 61 项工作台测试覆盖，不能把该测试证据写成真实窗口证据。
2026-12-12 锁屏期间按用户指示完成截图对比验收。对已捕获的 macOS 深色主题 `Ramag — Kafka` 窗口截图逐项核对侧栏、
集群列表、连接状态、只读标识、资源页签、Schema Registry 标题、筛选入口、刷新入口和空 Subject 状态；这些区域均在窗口边界内，
层级、状态颜色、导航选中态和空状态文案与当前 Kafka 工作台要求一致。Kafka 工作台 61 项离屏几何与交互测试再次通过，覆盖
Topics、消费者组、Schema Registry、Kafka Connect、配置页及三种窗口宽度。仓库没有保存本轮截图的像素基线文件，
因此本次是基于已捕获画面的人工结构对比，不能写成像素差异报告；锁屏也没有新增辅助功能树或动态保存回读证据。
本机 macOS 隔离 `ui-preview kafka light 360 240 --compact-window --smoke` 已完成编译、窗口创建和自动退出检查；
另在 `kafka dark 1440 850 --smoke` 尺寸完成同样检查。两次检查均未执行点击、键盘、辅助功能树或可见画面核对，
不能替代真实窗口交互验收。构建保留已有 macOS `__eh_frame`
性能提示和 `block` 未来兼容性提示。

KRC-5 静态审计（2026-12-11）：当前没有可安全独立移除的 Kafka 生产代码切片。
ACL 仍由工作区分支、读取和状态清理逻辑使用，ksqlDB 仍由查询页、配置重置和回归测试使用，
Topic 配置与消息上下文仍属于现行 Topic 工作流。指标刷新仅在集群信息页启动，离开页面时取消，符合当前路线。
保留这些协议适配、旧配置字段和历史回归，等替代工作流完成验收后再复查无引用代码；本次审计未修改运行时行为。

#### 统一工作台视觉风格（2026-12-12，进行中）

用户要求统一除性能监控界面以外的工具页面风格，重点改善 Kafka 和 API 测试工作区的层级、留白、面板、工具栏和状态反馈。
第一切片新增 `ramag-ui::workbench_components`，集中提供通用标题栏、工具栏、面板和分组标题，读取现有主题令牌，保留
`pulse_ui` 给性能监控页面使用。Kafka 主标题、页签工具栏、配置分组标题和 API 页面标题、请求工具栏、请求/响应面板已接入共享组件；
API 的成功通知也与失败通知使用同一状态提示结构。现有 debug selector、窗口断点、请求执行、Kafka 导航和只读保护保持不变。
本地验证通过：`cargo fmt --all -- --check`、三 crate 严格 Clippy、`ramag-ui` 212 项测试、Kafka 61 项测试和 API 66 项测试。
API 测试仍有 3 项显式忽略的 Docker 服务用例，原因和启动方式保持原记录。锁屏期间未重新打开修改后的原生窗口，后续需要补做
Kafka、API 及其他工具页面的真实窗口截图与辅助功能树回读。第二步已将容器、剪贴板、MQTT 和 SSH 的页面标题栏迁移到共享组件，
对应 crate 的格式、组合检查和严格 Clippy 通过。第三步已将数据库、对象存储和 VCS 的列表工具栏迁移到共享组件，
对应 crate 的组合检查和严格 Clippy 通过。后续继续清理其他自绘面板，性能监控保持现状。
本轮继续细化 API gRPC Service 目录，以及 Kafka 消费者组、Schema Registry、Kafka Connect 的资源面板，统一使用主题边框、圆角、
背景和阴影令牌。随后继续细化 Kafka 配置、Topic 详情和消息详情的内部表面。API 66 项、Kafka 61 项定向测试和两 crate 严格 Clippy 复验通过。
Kafka 配置页的 Connect、SASL、TLS、指标认证和 Schema Registry 区域已使用统一分组表面，Kafka 61 项测试和严格 Clippy 复验通过。
消息历史结果表、实时窗口控制区和实时结果区也已统一主题面板表面，Kafka 61 项测试再次通过。

以 `0c666b26` 为基线继续细化 Kafka 概览页。Broker 列表、集群摘要和 Topic 预览改用共享工作台面板，保留原有
滚动、尺寸、空状态和 debug selector；概览页的边框、圆角、背景和阴影现在与其他资源页一致。Kafka 61 项测试、
Kafka 严格 Clippy、Rustfmt 和差异检查通过。性能监控页面仍保留原有 `pulse_ui` 表面。

2026-12-12 以 `37779226` 为基线，将 Kafka Topics 列表、创建区和 Partition 列表接入共享面板，
保留原有尺寸、滚动和操作权限。将响应式工具栏移入共享组件模块，并保留原调用入口，使共享 UI 入口文件回到 600 行以内。
Windows MSVC Rust 1.100.1 下，格式、源码尺寸、日志规范、工作区全目标严格 Clippy、工作区测试、应用和预览构建均通过。
现有 GPUI 回归覆盖创建草稿保留、只读限制、分栏布局和消息上下文。

Windows 隔离预览连接 WSL Ubuntu 24.04 Docker 的 `apache/kafka:4.0.0`，回环端口为 `19092`。
Broker 健康检查和三个测试分区的 Offset 读取通过。1440×900 窗口检查了明暗主题和只读按钮状态。
筛选无匹配时保留已选 Topic 的详情，清除筛选后列表恢复。从 Partition 1 打开消息页时，辅助功能树回读的分区为 1，
返回 Topics 后恢复详情。360×640 预览验证了列表到详情的页面滚动和分区区内滚动。
关闭窄窗时，AccessKit 记录了一次无效窗口句柄异常，退出稳定性待独立复核。测试容器、网络和数据卷已清理。
回滚范围包括三个面板、工具栏函数移动和本段记录。

以 `ba769b8a3c3f7bf9510c695f726040a786f7b9a6` 为基线继续消费者组详情表面统一（代码已验收合并）：
成员列表、Offset 列表及 Lag 汇总复用共享工作台面板，保留列表零内边距和 Lag 汇总的原有内边距，
不改变快照语义、分页、消息定位、滚动及 Offset 重置授权。现有多窗口布局回归增加三个面板不超出详情滚动视口的断言。
本切片按现行 Sprite Rustfmt/严格 Clippy 与 GitHub 三平台 CI 门禁执行；尚未取得本切片真实窗口或辅助功能树证据。

[PR #36](https://github.com/bruceblink/ramag-platform/pull/36) 已 Rebase 合并至 `cae282f4ebdb14bd7faae85e440e63807ef1268a`，
[Desktop CI #48942194077](https://github.com/bruceblink/ramag-platform/actions/runs/48942194077) 源码与三平台门禁通过，
Linux/macOS Kafka 工作台各 61 项测试通过，远端分支已清理。

以 `cae282f4ebdb14bd7faae85e440e63807ef1268a` 为基线继续可选资源表面统一（代码已验收合并）：
Schema Registry 与 Kafka Connect 的列表和详情统一复用共享面板，Kafka Connect Task 状态卡片亦接入共享表面。
保留列表零内边距、详情原有内边距、窄窗口分栏和滚动条预留区；不改变可选端点、只读请求、刷新及失败快照保留语义。
响应式测试补充详情和 Task 卡片横向边界检查；本切片仍须完成 Sprite Rustfmt、严格 Clippy 与 GitHub 三平台 CI。
原生窗口和辅助功能树证据须另行验收。

[PR #37](https://github.com/bruceblink/ramag-platform/pull/37) 已 Rebase 合并至 `0c666b26023d65a9b6647d518749e2cdffd6ddda`，
[Desktop CI #48945667448](https://github.com/bruceblink/ramag-platform/actions/runs/48945667448) 源码与三平台门禁通过，
Linux/macOS Kafka 工作台各 61 项测试通过，远端分支已清理。

以 `0c666b26023d65a9b6647d518749e2cdffd6ddda` 为基线继续资源导航表面统一（代码已验收合并）：
消费者组列表、集群信息的资源导航区域和资源卡片复用共享工作台面板，保留卡片弹性布局、最小宽度、内边距和滚动边界。
更新提示文案以匹配可选资源仅在保存端点后显示的既有规则，不改变请求、刷新、导航和权限语义。
将已配置双端点的资源卡片回归扩展至明暗主题和三个窗口尺寸；保留未配置资源隐藏和概览快捷入口测试。
按现行 Sprite Rustfmt/严格 Clippy 与 GitHub 三平台 CI 执行，真实窗口和辅助功能证据仍须另行取得。

[PR #38](https://github.com/bruceblink/ramag-platform/pull/38) 已 Rebase 合并至 `da53db87c9a8360fd38ed8306f4b2c73d3b9f186`，
[Desktop CI #48949616256](https://github.com/bruceblink/ramag-platform/actions/runs/48949616256) 源码与三平台门禁通过，
Linux/macOS Kafka 工作台各 61 项测试通过，远端分支已清理。

以 `da53db87c9a8360fd38ed8306f4b2c73d3b9f186` 为基线继续连接配置表面统一（代码已验收合并）：
Kafka Connect、SASL、TLS、Broker 指标认证和 Schema Registry 配置分组复用共享工作台面板。
保留 Topic 管理模式的警示边框、原字段尺寸与顺序、条件显示、认证草稿及保存/测试连接行为。
新增 SASL_SSL 配置下的明暗主题和三个窗口尺寸检查，并验证切换至 PLAINTEXT 时 SASL/TLS 分组隐藏，
切回后恢复；不修改凭据存储和连接协议。

[PR #40](https://github.com/bruceblink/ramag-platform/pull/40) 修复主线 macOS 系统采样测试的线程时序竞争，
合并至 `0f9a725c1a0b4d921957c953d23d9c68ef584b37`；[Desktop CI #48969422040](https://github.com/bruceblink/ramag-platform/actions/runs/48969422040)
及主线复验均通过。PR #39 对齐该基线后，Sprite Rustfmt 与严格 Clippy 通过，
[Desktop CI #48978364017](https://github.com/bruceblink/ramag-platform/actions/runs/48978364017) 源码与三平台门禁通过，
Linux/macOS Kafka 工作台各 61 项测试通过，[PR #39](https://github.com/bruceblink/ramag-platform/pull/39)
已 Rebase 合并至 `962f420ff4c707e55d322ea82333860bd17241d7`，远端分支已清理。

以 `962f420ff4c707e55d322ea82333860bd17241d7` 为基线继续概览加载与部分结果界面统一（代码已验收合并）：
指标快照及对应加载骨架、Broker/Topic/集群摘要骨架复用共享面板；概览加载、部分元数据和完整元数据共用滚动视口与独立滚动条。
保留原有部分结果资源导航、取消同步、诊断及指标刷新行为；不修改性能监控页面和采样逻辑。
扩展取消同步后的部分结果滚动条检查、明暗主题和三个窗口尺寸的边界检查；真实窗口与辅助功能证据仍须另行验收。

[PR #41](https://github.com/bruceblink/ramag-platform/pull/41) 已 Rebase 合并至 `1bce936b66d53bee15abcf406bdee20dd90a12ed`，
[Desktop CI #49041684329](https://github.com/bruceblink/ramag-platform/actions/runs/49041684329) 源码与三平台门禁通过，
Linux/macOS Kafka 工作台各 61 项测试通过；独立差异审查未发现阻塞问题，合并时自动代码审查仍运行中，
不将其标记为通过。远端分支已清理。

以 `1bce936b66d53bee15abcf406bdee20dd90a12ed` 为基线修复概览 Partition 健康列表覆盖式滚动条（代码已验收合并）：
使用共享工作台面板和独立 16px 滚动轨道，窄窗口优先保留消息定位按钮空间，提供含 Topic 和 Partition 的按钮辅助名称。
保留虚拟列表行高、展示上限、快照语义和消息上下文保护；不修改 Broker 请求及指标采集。
扩展 1200、900、360px 窗口的行与滚动条边界断言，在 360px 窗口点击实际定位按钮，
并验证未自动读取消息。真实窗口、跨 DPI 和系统辅助功能树仍独立验收。



[PR #42](https://github.com/bruceblink/ramag-platform/pull/42) 已 Rebase 合并至
`a297c96ed82b0243b3c5c9b42df73ff80477af1e`，
[main Desktop CI #49047882962](https://github.com/bruceblink/ramag-platform/actions/runs/49047882962) 通过。

[PR #43](https://github.com/bruceblink/ramag-platform/pull/43) 已 Rebase 合并至
`af3010af233cd81c97680f8b1124a6dfaf25f59b`；
[Desktop CI #49048860598](https://github.com/bruceblink/ramag-platform/actions/runs/49048860598)
源码与三平台质量门禁均通过。版本准备合并不等于发布；不创建 Tag，待冻结后核验精确 main 的完整打包运行及签名、仓库保护。

以 `af3010af233cd81c97680f8b1124a6dfaf25f59b` 为基线修复外部 Broker 指标采集反馈（本切片待合并）：
采集失败优先显示失败状态；有历史快照时明确显示保留快照及其原采集时间，无快照时不显示虚假数据。
首次采集、空状态及明细复用共享工作台面板。长诊断采用 112px 有界滚动区，使用共享状态提示和 Alert 语义。
保持外部 exporter 与协议指标快照独立；不改变请求、刷新代次、取消、采集值、展示上限或快照保留规则。
新增状态映射单元测试和 Headless GPUI 明暗主题、360/900/1200px 几何、失败保留/恢复及无快照失败回归。
Sprite Linux Rustfmt、源码尺寸、日志规范、严格 Kafka Clippy 和 Kafka 库 63 项测试通过；
本切片的 GitHub 三平台 CI、真实窗口、DPI、系统辅助功能树及真实 exporter 故障复核仍待验收。
回滚范围仅为本次 Broker 渲染、调用、对应测试和文档条目。

[PR #44](https://github.com/bruceblink/ramag-platform/pull/44) 已合并；
其遗留重试状态问题由 [PR #46](https://github.com/bruceblink/ramag-platform/pull/46) 补偿修复。
受测主线 `6bee18590234b3c382d04c149f2c42c54611e0a1` 的
[Desktop CI #49067652576](https://github.com/bruceblink/ramag-platform/actions/runs/49067652576)
源码和三平台门禁均通过，各平台 Kafka 64 项测试通过，两项 P2 审查意见已关闭。
真实 exporter 故障、原生窗口、DPI 与系统辅助功能树仍需独立验证。

协议指标面板统一切片由本地候选 `04b9bcf253349a48acc6ac85632af6cb07809e84`
移植至 J0 已关闭的主线 `f9012b3c9496542b202d63bf885da733a81a2333`，保留原分支。
Topic、Partition、消费者组 Lag 的加载骨架和 Topic/消费者组数据、空态使用共享工作台面板；
窄窗口为 Topic 与消费者组名称保留整行空间，不改变快照、采集请求和明细预算。
新增 Headless GPUI 回归，覆盖明暗主题、360/900/1200px、加载/空态/有数据切换的横向边界、
长名称可读宽度、Topic 与消费者组各 50 条展示上限和完整快照保留。
原候选的本地测试为历史证据；最新组合候选已在独立 Sprite 工作树执行 cargo fmt-check、make size-check log-check、git diff --cached --check、cargo clippy --locked -p ramag-tool-kafka --all-targets -- -D warnings、cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1，全部通过，Kafka 65 项通过、0 失败、0 忽略；协议指标面板和周期 Broker 重试回归均通过。Release 门禁合成测试及 cargo metadata --locked --no-deps 的 37 个 workspace 包版本一致性检查通过（0.11.0）；不表示正式打包或发布验收。
本切片尚未进入远端 CI；真实窗口、DPI、系统辅助功能树仍独立验收。
回滚仅涉及本切片的指标面板、对应测试和文档记录。

#### Kafka 工作台 UI 重新设计（2026-12-08，历史记录）

本次用户要求在状态统一之外重新设计 Kafka 工具界面。按现有共享 Pulse/Workbench 视觉系统，
先处理影响消息操作空间与可用性的主工作流，再审查概览、Topics、消费者组及其余管理页面。
设计目标是结果优先、明确读写权限、避免所有任务控制同时堆叠，并保留现有导航与业务操作。

第一切片：消息页固定模式栏，分为历史浏览、实时消费、消息发送。默认历史浏览；
模式切换只修改展示状态，不启动或停止任务、不清除输入、结果及选中项。
在其他消息模式保留取消历史读取及停止实时消费入口；实时状态区分未运行、暂停展示、重连和等待。
历史查询保留加载骨架、范围搜索、分页、表格与详情；预算触达时不声称扫描完整。
消息发送仍使用原有只读限制、确认和单条 UTF-8 写入契约；不新增 Broker 功能。
全局错误提示使用有界滚动和 Alert，普通通知使用 Status，避免长诊断挤压模式栏。
新增双主题 Headless GPUI 模式切换、任务保留、跨模式停止及长错误滚动回归；
保留原有窄窗口、加载骨架、消息分页、确认和失败草稿保留测试，按实际溢出验证滚动范围。
验证：`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1` 和 Desktop CI。
[Desktop CI #47984956638](https://github.com/bruceblink/ramag-platform/actions/runs/47984956638)
三平台 PR 质量门禁通过；Linux/macOS 日志确认模式切换、输入保留、跨模式停止、长错误滚动、
消息表/详情布局、写入确认与加载回归通过。PR #9 经 Rebase 合并至 `9d175289`。

第二切片（KUI-2）：集群概览和资源导航。资源卡片前置并增加明确打开入口，复用工作区页签的导航与按需读取逻辑。
独立展示 Broker、Topic、Partition 的已读取数量或未知状态，不把未取得列表当作零；
部分元数据成功时保留资源导航及已读取 Topic 预览。区分本地配置、已读取元数据与同步失败，不以配置推断服务可用。
保留集群侧栏已有配置与选择，加载失败提供有界滚动诊断和固定重试。
概览连接诊断和指标错误独立滚动，保留恢复入口、快照来源及采集时间，不改指标采集契约。
双主题回归覆盖部分元数据、导航、长错误与重试；保留原有布局、骨架屏及权限测试。
验证：`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1` 和 Desktop CI。
[Desktop CI #47995324372](https://github.com/bruceblink/ramag-platform/actions/runs/47995324372)
三平台 PR 质量门禁通过；Linux/macOS 日志确认未知计数、部分元数据导航、保留本地配置、
长错误重试、指标与 Topic 的 Partition 定位回归通过。PR #10 经 Rebase 合并至 `687dba9c`。

第三切片（KUI-3）：Topic 与 Partition 主从工作区。创建表单默认折叠并保留输入草稿，
仅有管理权限且非阻塞状态时可展开；继续复用现有创建、扩容、删除确认和内部 Topic 保护。
列表区分尚无读取结果、已读取空列表及无匹配，保留筛选之外的选中 Topic 详情，
显示匹配数量和已有列表；运行时诊断使用有界滚动，刷新入口独立。
详情展示实际 Partition 数量及显示上限；Leader 未知、副本信息未知和 ISR 集合不一致不推断为健康。
分区列表使用独立 16px 滚动条，不覆盖行内容；切换 Topic 重置详情滚动位置；
保持原有搜索、分页、200 项分区展示上限、历史消息定位与安全写入契约。
新增双主题创建表单折叠、只读约束、草稿及选中项保留、空态、错误与滚动边界回归，
保留现有实际点击创建/扩容/删除确认测试和跨消息模式定位断言。
验证：`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1` 和 Desktop CI。
[Desktop CI #48033319425 第三次验收](https://github.com/bruceblink/ramag-platform/actions/runs/48033319425/attempts/3)
三平台 PR 门禁通过；Linux/macOS 日志确认 Topic 草稿和选择保留、Partition 元数据状态、消息定位和布局回归通过。
PR #11 经 Rebase 合并至 `4647e7e0`。

第四切片（KUI-4）：消费者组与 Lag 工作区。按实际可用宽度切换主从布局，列表和详情各自保留独立滚动条；
区分初次读取、刷新、空列表、无匹配和失败，筛选不清除选中详情。
同一集群的消费者组刷新失败保留已有快照，显式标记非最新；成功刷新前禁止基于旧快照重置 Offset，
保持跨集群清理和请求代次隔离。Offset 重置有独立管理区，保留原确认与只读约束。
Lag 汇总基于全部已读取 Offset，使用宽整数累加非负有效值，分别展示未知和负值；
无有效值时不显示为零。保留 500 条 Offset 展示上限、成员分配展示限制和从提交 Offset 定位历史消息的契约。
新增双主题实际模拟读取失败与恢复、筛选保留、陈旧快照管理保护、Lag 边界及滚动条回归；
保留现有重置确认、复制和消息定位测试。
验证：`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1` 和 Desktop CI。
[Desktop CI #48073658123](https://github.com/bruceblink/ramag-platform/actions/runs/48073658123)
三平台 PR 质量门禁通过；Linux/macOS 日志确认复制、刷新失败恢复、Lag 汇总边界、Offset 保护及布局回归通过。
PR #12 经 Rebase 合并至 `d6bd3e56`。真实 Kafka 服务、原生专项截图和系统辅助功能树仍待验收。

第五切片（KUI-5）：Schema Registry 主从工作区。区分未配置、尚未读取、读取中、成功空列表、无匹配和失败；
同一集群刷新失败保留 Subject 和已选版本详情并标记非最新，成功刷新仅在已选 Subject 不再存在时清除详情。
刷新列表不隐式重读版本内容；再次选择 Subject 仍按原有有界读取契约查询版本。
按可用宽度分配列表和详情，Schema 正文独立滚动条，限制长错误区域并提供重读当前版本的入口。
保留只读契约、请求代次和配置切换清理。新增双主题模拟刷新失败、恢复、空列表、筛选保留以及窗口宽度回归。
验证：`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1` 和 Desktop CI。
[Desktop CI #48186362527](https://github.com/bruceblink/ramag-platform/actions/runs/48186362527)
三平台 PR 质量门禁通过；Linux/macOS 日志确认刷新恢复、筛选、详情及滚动边界回归通过。
PR #14 经 Rebase 合并至 `3dfbcaed`。真实 Registry 服务、原生专项截图和系统辅助功能树仍待验收。

第六切片（KUI-6）：Kafka Connect 只读主从工作区。区分未配置、未读取、加载、成功空列表、无匹配和读取失败；
同集群刷新失败保留已读连接器与选中详情，标记非最新，成功刷新时只清除不再存在的选中连接器。
按主区可用宽度切换布局，列表、详情分别保留滚动空间；显示连接器状态、Worker、Task 状态和已返回的诊断。
Task 统计覆盖已读取快照，界面最多渲染前 200 项并明确展示限制，不将未知状态或缺失 Task 推断为健康。
保留只读接口、请求代次、取消与跨集群清理，不新增 Connect 写操作。
双主题模拟刷新失败、恢复、空列表、筛选保留与三档窗口宽度回归；
验证：`cargo test --locked -p ramag-tool-kafka --lib -- --test-threads=1` 和 Desktop CI。
[Desktop CI #48195686176](https://github.com/bruceblink/ramag-platform/actions/runs/48195686176)
三平台 PR 门禁通过，日志确认连接器搜索、刷新恢复、Task 详情及布局回归通过；
PR #15 经 Rebase 合并至 `93cfcfa1`。Sprite Linux 的 Kafka 工具定向测试 49 项通过。
真实 Connect 服务及原生专项界面验收仍待完成。

第七切片（KUI-7）：ksqlDB 只读查询工作区。固定查询编辑区，结果占用剩余空间；
区分未配置、未执行、执行中、已取消、失败、成功空结果及截断。取消不再记作查询失败；
保留 SQL 草稿，编辑后标明当前状态属于上一次提交的查询。未配置、保存中、删除中和连接读取中禁止执行。
保存集群配置或切换上下文时清除结果并取消旧请求；保留请求代次和集群身份校验，拒绝迟到结果。
结果表支持独立横向及纵向滚动条，每页最多 50 行，保留全部已读取结果并明确截断状态。
无字段名时按观察到的列数生成位置标签，缺失值明确标记，字段展示不超过现有 128 列上限；
展示 Query ID 和服务返回的完成消息，不扩大 HTTP 读取预算或新增写操作。
测试覆盖真实模拟异步取消、迟到结果、只读输入验证、未配置、空结果、截断、分页和明暗主题三档窗口尺寸。
Sprite 执行格式、Clippy 和 Kafka 定向回归；GitHub Desktop CI 通过后合并。真实 ksqlDB 服务、原生专项截图仍待验收。
第八切片（KUI-8A）：ACL 工作区。查询及创建表单默认折叠，保留同集群草稿；只读模式不提供创建入口。
按完整 Broker 筛选条件关联快照，同条件刷新失败保留规则和选中项并禁止删除；筛选变化、集群切换及配置保存使旧快照失效。
迟到读取结果须匹配请求代次、集群与筛选条件；创建和删除确认绑定集群、操作代次及完整规则，删除仅允许当前成功快照中的选中规则。
写入成功使旧快照失效并重新读取；写入失败时不假定远端未生效。列表和详情使用独立 16px 滚动条，紧凑窗口纵向排列。
2026-12-09，Sprite Linux 基于 `cffd1d55` 恢复未提交修改，Rust 1.100.1；`cargo fmt-check`、
`cargo clippy-all`、`make size-check log-check`、`git diff --check` 与
`cargo test --locked -p ramag-tool-kafka -- --test-threads=1` 通过（52 项通过、0 失败、0 忽略）。
回归包含明暗主题、三档窗口尺寸、同筛选快照失败与恢复、完整规则身份、过期确认拒绝、折叠与只读保护。
[Desktop CI #48214590709](https://github.com/bruceblink/ramag-platform/actions/runs/48214590709) 源码质量及 Linux/macOS/Windows 三平台门禁全部通过；
PR #18 经 Rebase 合并至 `757fe7e0179853cd6e01de213afe5d35a184b093`，已合并远端分支删除。
真实 ACL Broker 及原生窗口专项验收仍待完成，不以本地模拟测试替代。

第九切片（KUI-8B）：配置管理工作区。区分未读取、读取中、成功空结果、失败及陈旧快照；同一资源刷新失败保留快照和草稿，
重新读取成功前禁止修改。资源或集群切换及保存连接配置使旧快照失效；按集群、资源类型、资源名称和请求代次校验结果。
读取和修改使用同一已保存连接，未保存的连接表单不能重定向已确认的 Admin 请求；确认绑定资源、配置键和操作，设置时核对原草稿值。
保留只读、敏感值和动态配置来源限制；写入失败不允许基于旧快照再次修改，写入成功后重新读取。
列表和详情独立滚动；长值完整详情、窄窗口和双主题纳入回归。
2026-12-09，Sprite Linux 基于 `757fe7e0` 复验：`cargo fmt-check`、`cargo clippy-all`、
`make size-check log-check`、`git diff --check`、`cargo test --locked -p ramag-tool-kafka -- --test-threads=1` 全部通过；
53 项测试通过，0 失败、0 忽略。
[Desktop CI #48221735587](https://github.com/bruceblink/ramag-platform/actions/runs/48221735587)
源码质量及 Linux/macOS/Windows 三平台门禁通过；PR #19 经 Rebase 合并至 `4bf3abe182401ceccbca868eb62c45b590d3a1b7`，远端开发分支已删除。
真实 Broker 配置修改及原生窗口专项验收仍待完成。
最后切片（KUI-9）：Kafka 工作台整体视觉与交互验收；执行全部阶段回归，分别记录三平台 CI、
真实服务及原生窗口证据，未取得的证据保持待验证。不改变现有业务接口。
2026-12-09，基于 `4bf3abe18240` 的跨工作区审查：
统一进行中的远程写操作互斥及本地配置切换、保存、删除、连接测试和刷新保护；
Topic、消息、消费者组、ACL 和配置管理写入绑定已保存连接及当前管理权限，拒绝过期确认，
消息读取和持续消费也使用已保存连接。未保存的连接测试仅反馈草稿结果，不覆盖当前集群快照；
保存已改变的连接后重置旧快照和任务，删除本地配置后清除其他管理页快照。
新增异步生产器跨页签回归，验证未保存连接不能重定向、切换后过期确认拒绝和未结束写操作的上下文保护；
新增九页签、明暗主题、`360x640`、`1024x768`、`1440x900` 的共享外壳回归。
Sprite Linux（Rust 1.100.1）：`cargo fmt-check`、`cargo clippy-all`、
`make size-check log-check`、`git diff --check` 通过；Clippy 首次报告测试代码不必要 clone，已修正并完整复验。
`cargo test --locked -p ramag-tool-kafka -p ramag-ui -- --test-threads=1` 通过，
Kafka 55 项、共享 UI 212 项，共 267 项，0 失败、0 忽略。
[Desktop CI #48226423448](https://github.com/bruceblink/ramag-platform/actions/runs/48226423448)
源码质量及 Linux/macOS/Windows 三平台门禁通过；PR #20 经 Rebase 合并至 `ffcd916a02565fb5d76f163b129061091fab6e10`，
远端分支已删除。[补充验收证据](https://github.com/bruceblink/ramag-platform/pull/20#issuecomment-7540083662)记录正式应用、
原生预览构建和六组 Linux Xvfb 启动烟测通过；启动烟测不代表完整原生交互验收。

2026-12-09，基于 `ffcd916a` 完成 Docker Broker 专项验收与缺陷修正：
在现有 Sprite 安装 Docker Engine 29.1.3、Compose 2.40.3，使用 Apache Kafka 4.0.0 KRaft 独立回环夹具，
固定集群 ID，开启 StandardAuthorizer。Docker 仅用于测试，不进入生产架构。
Sprite 的 crun/cgroup 和 docker exec 限制导致容器内部健康检查失败；从宿主验证实际 Kafka 协议及 Broker 数据，
不把容器状态或静态 fixture 当作真实服务通过。
初次扫描在内部 Topic Leader 收敛期间遇到 NotLeaderForPartition；修正 LeaderNotAvailable/NotLeaderForPartition
为可恢复错误，保留显式重新读取，不自动重试有副作用的写入。
修正 ACL 与消费者组 Offset 重置将 100ms 空轮询误判为整个请求超时的问题；
保留真实截止时间和取消语义。新增三个回归测试在修复前失败、修复后通过。
时间范围测试依据已读记录时间戳而不是夹具相对于当前时间的年龄，检查目标记录及每条结果的时间边界。
真实 Broker 初始夹具含 5000 条消息，三个分区分别为 1667、1667、1666 条。Native 6 项、
纯 Rust 1 项、ACL 精确删除及配置动态覆盖 2 项集成测试通过，共 9 项；ACL 测试检查应用只读保护与规则精确匹配，
测试连接使用隔离 superuser，不代表生产 ACL/TLS/SASL 授权策略兼容验收。
管理专项须显式运行：设置 `RAMAG_TEST_KAFKA_ADMIN_BOOTSTRAP=127.0.0.1:19092`，并使用独立 ACL-enabled
Docker Broker（集群 ID `MkU3OEVBNTcwNTJENDM2Qk`）；
`cargo test --locked -p ramag-infra-kafka --no-default-features --features cmake-build --test docker_kafka_admin -- --ignored --test-threads=1`。
普通 CI 不假定存在该服务。Native 与 pure-rust 共同启用的基础设施单元测试 48 项，
Kafka 工作台 55 项、共享 UI 212 项通过；全部定向单元和实际执行的集成测试共 324 项通过，无失败。
`cargo fmt-check`、严格 workspace Clippy、双后端全目标严格 Clippy、`make size-check log-check`、`git diff --check` 通过。
源码尺寸门禁曾因测试文件超过 600 行而失败，已提取独立时间范围测试模块并复验，未放宽门禁。
日志保留于 Sprite 专用目录 `/home/sprite/workspace/ramag-docker-test`，包括 `poll-before-fix.log`、
`combined-lib-final.log`、`native-scan-final.log`、`native-broker-regression.log`、
`pure-rust-integration.log`、`admin-integration.log` 和 `workbench-final.log`。
[Desktop CI #48239907365](https://github.com/bruceblink/ramag-platform/actions/runs/48239907365)
源码质量及 Linux/macOS/Windows 门禁全部通过；PR #21 经 Rebase 合并至 `9b7dc3dd05375507b11fd6adf4348d422a5bb2ce`，远端分支已删除。

2026-12-09，基于 `9b7dc3dd` 完成 Kafka Connect 4.0.0 容器专项验收。
原隔离夹具将整个 Kafka libs 目录作为 plugin.path，扫描大量依赖导致 REST 长时间未就绪；
Sprite 专用 Connect 配置删除该 plugin.path，并设置 plugin.discovery=service_load，保留内置 MirrorMaker 连接器。
使用 Host Network、127.0.0.1:18083 REST 和 127.0.0.1:19092 独立测试 Broker；不改变生产部署配置。
空连接器列表的既有真实 REST 集成测试通过。使用 [心跳夹具](../scripts/kafka-test/fixtures/connect-heartbeat.json)
在隔离服务上通过 POST /connectors 创建 ramag-fixture-heartbeat，确认 GET /connectors?expand=status
返回嵌套 status 对象、RUNNING 连接器、source 类型、Worker 和 RUNNING Task 0。
旧解析器错误读取扁平字段，导致未知状态和空 Task 列表；兼容真实嵌套格式与历史扁平格式，拒绝非对象 status。
新增两项单元回归修复前失败、修复后通过；新增实际 Connect 状态集成测试通过。
生产 Connect 适配器仍为只读；夹具创建与清理由隔离测试操作者执行，不能向生产连接器发送此 JSON。
复跑时，确认使用本轮独立 Docker Broker 和 Connect；先运行空列表用例，再向本机 Connect 提交上述 JSON，
等待连接器和 Task 均 RUNNING；设置 `RAMAG_TEST_KAFKA_CONNECT_STATUS_ADDR=127.0.0.1:18083` 后运行
`cargo test --locked -p ramag-infra-kafka --no-default-features --features cmake-build --test docker_kafka_connect_status -- --ignored --test-threads=1`；
结束时仅删除本轮创建的 ramag-fixture-heartbeat，其他连接器与数据不删除。
基础设施双后端单元测试 50 项、Kafka 工作台 55 项、共享 UI 212 项和实际 Connect 两项，共 319 项通过。
Rustfmt、完整 workspace 严格 Clippy、双后端全目标严格 Clippy、源码尺寸、日志规范与 diff 检查通过。
证据位于 Sprite 既有 ramag-docker-test 目录：connect-expanded-status.json、connect-integration.log、
connect-before-fix.log、connect-after-fix.log、connect-status-integration.log、connect-combined-lib.log、connect-workbench.log。
[Desktop CI #48253902715](https://github.com/bruceblink/ramag-platform/actions/runs/48253902715)
通过；PR #22 经 Rebase 合并至 `a7ef759b5cac62cf62286c55f72c0d3b36de4118`。

2026-12-09，基于 `a7ef759b5` 完成隔离 Schema Registry 8.3.1 的真实 REST 与扩展 Rust 集成验收。
使用现有 Kafka 4.0.0 Broker（127.0.0.1:19092）、Schema Registry（127.0.0.1:18081）
及独立内部主题 `_ramag_schema_registry_test`。首次启动无法订阅内部主题；确认该主题的单分区
Leader 和 ISR 正常后重启原容器，REST 返回空 Subject 列表。
沿用 Windows 测试脚本的两版 JSON Schema 夹具，在隔离服务中注册后回读 Subject、Version 和内容。
扩展测试覆盖 Subject 列表、版本列表 [1, 2]、两个版本的完整 JSON、有效且不同的注册 ID、
Schema 类型及不存在的 Version 3 映射为 NotFound；显式配置 Registry 后缺少 Broker 配置不再静默跳过。
重新编译后实际集成测试 1 项、基础设施双后端单元测试 50 项、Kafka 工作台 55 项、共享 UI 212 项通过，共 318 项，无失败。
Rustfmt、workspace 全目标严格 Clippy、双后端全目标严格 Clippy、源码尺寸、日志规范与 diff 检查通过。
复跑：仅对隔离夹具设置 `RAMAG_TEST_SCHEMA_REGISTRY=http://127.0.0.1:18081` 和
`RAMAG_TEST_KAFKA_BOOTSTRAP=127.0.0.1:19092`，执行
`cargo test --locked -p ramag-infra-kafka --no-default-features --features cmake-build --test docker_kafka -- docker_schema_registry::docker_schema_registry_reads_versions_and_latest_content --exact --test-threads=1`。
证据位于 Sprite 的 `/home/sprite/workspace/ramag-docker-test`：schema-empty-subjects.json、
schema-subjects.json、schema-versions.json、schema-v1.json、schema-v2.json、schema-expanded-integration.log、
schema-combined-lib.log、schema-transport-clippy.log、schema-workspace-clippy.log、schema-workbench-retry.log。
本轮不改变生产适配器或部署配置。
[Desktop CI #48293677615](https://github.com/bruceblink/ramag-platform/actions/runs/48293677615)
通过；PR #23 经 Rebase 合并至 `7c453a571afaaf5644aaef2da968b967239196fe`。

2026-12-09，基于 `7c453a57` 完成 ksqlDB 8.3.1 真实服务专项及行数边界修复。
旧隔离 Broker 的主题元数据与事务协调不稳定；保留原有 Broker、Connect、Registry 和失败测试容器，
在同一 Sprite 另建独立 Kafka 4.0.0（127.0.0.1:29092、controller 39093）及 ksqlDB（127.0.0.1:18088）。
最终隔离夹具使用单分区 offsets/transaction-state 内部主题、Broker session timeout 120000ms、单副本；
关闭夹具的 processing stream 自动创建与 Confluent support metrics，不改变生产部署和事务机制。
向三分区 ramag.integration.messages 写入既有 seed.txt 的 5000 条消息并核对总 offset。
以隔离 service ID ramag_sprite_ksqldb_stable_ 创建 RAMAG_INTEGRATION_STREAM；
GET /info 返回 8.3.1/RUNNING，CREATE STREAM 返回 SUCCESS。真实 /query 分别返回 20、1002、1001 行
（SQL LIMIT 分别为 20、1000、1001），完成消息为 Limit Reached；多分区并发下服务端可能超过 SQL LIMIT。
旧解析器达到 1000 行即停止扫描并标记截断，导致精确上限误标记、丢失完成消息、隐藏后续错误。
三项新增回归在修复前全部失败（4 通过、3 失败），修复后全部通过。
继续扫描有界响应中的控制及错误块，仅丢弃超出 1000 行的结果；4 MiB 响应预算、5s HTTP 超时和只读约束保持不变。
扩展真实集成测试覆盖非空结果、列、夹具数据、HTTP 404 分类、1000 行上限、截断和完成消息；
显式配置 ksqlDB 而缺少 Broker 参数时不再静默跳过。冷启动阶段曾有较长 REST 延迟，
本轮驱动真实集成验收使用已就绪服务，不宣称冷启动或生产安全配置已验收。
复跑：仅对隔离夹具设置 `RAMAG_TEST_KSQLDB=http://127.0.0.1:18088` 和
`RAMAG_TEST_KAFKA_BOOTSTRAP=127.0.0.1:29092`，执行
`cargo test --locked -p ramag-infra-kafka --no-default-features --features cmake-build --test docker_kafka docker_ksqldb:: -- --test-threads=1`。
基础设施双后端 53 项、真实 ksqlDB 2 项、Kafka 工作台 55 项、共享 UI 212 项，共 322 项实际测试通过。
Rustfmt、完整 workspace 严格 Clippy、双后端全目标严格 Clippy、源码尺寸、日志规范及 diff 检查通过。
证据位于 Sprite 的 `/home/sprite/workspace/ramag-docker-test`：ksqldb-stable-info.json、
ksqldb-stable-offsets.txt、ksqldb-stable-create-stream.json、ksqldb-query-20.json、ksqldb-query-1000.json、
ksqldb-query-1001.json、ksqldb-before-fix-retry.log、ksqldb-combined-lib.log、ksqldb-real-integration.log、
ksqldb-transport-clippy-final.log、ksqldb-workspace-clippy.log、ksqldb-workbench.log。
[Desktop CI #48322205574](https://github.com/bruceblink/ramag-platform/actions/runs/48322205574)
通过；PR #24 经 Rebase 合并至 `06549ef36f4e0a40348b5722e2a8fd8e2a64ad23`。

2026-12-10，基于 `06549ef3` 完成隔离 Broker Metrics Exporter 真实 JVM 专项及延迟量纲修复。
在现有 Sprite 内使用 Kafka 4.0.0（127.0.0.1:39092，controller 49093，JMX 19999）
及 JMX Exporter 1.6.0（127.0.0.1:19101），均仅对回环开放；隔离 Broker 使用单副本，
offsets/transaction-state 各一分区、session timeout 120000ms；测试数据与生产隔离。
使用仓库固定的 standalone jar SHA-256，直接在 Kafka 镜像 JVM 中运行同版 jar；
仅将 fixture 配置的 hostPort 改为回环 JMX 地址。未使用静态 Prometheus 文件替代真实采集。
向三分区 ramag.integration.messages 写入 5000 条消息并核对总 offset。
真实 HTTP 无认证返回 401，正确认证返回 200，jmx_scrape_error 为 0。
旧 exporter 规则将 RequestBytes 等非总耗时均值错误标为 request_latency_ms：
原始样本中最大值为 Produce 的 RequestBytes 46215.454545454544 字节，真正 TotalTimeMs 最大均值为 983ms，
共 87 条 RequestBytes 序列。两项新增解析回归修复前失败、修复后通过。
修正 fixture 仅导出 TotalTimeMs；解析器过滤旧 exporter 显式标注的非 TotalTimeMs 延迟样本，
保留无 request_metric 标签的标准毫秒指标兼容性。修复后真实采样共 87 条 TotalTimeMs 延迟序列，
非 TotalTimeMs 为零；磁盘样本四条、聚合 548332 字节为该次采样值，不作为固定性能门限。
扩展真实集成测试验证 401/PermissionDenied、认证后 Ready、四类指标、三分区磁盘聚合下界、
jmx_scrape_error=0、延迟量纲；显式配置 exporter 却缺 Broker 参数不再静默使用错误端口。
复跑：仅对隔离夹具设置 `RAMAG_TEST_KAFKA_BROKER_METRICS=http://127.0.0.1:19101/metrics`、
`RAMAG_TEST_KAFKA_BOOTSTRAP=127.0.0.1:39092`，执行
`cargo test --locked -p ramag-infra-kafka --no-default-features --features cmake-build --test docker_kafka -- docker_broker_metrics::docker_kafka_reads_real_broker_jmx_exporter --exact --test-threads=1`。
双后端基础设施 55 项、真实 JMX 集成 1 项、Kafka 工作台 55 项、共享 UI 212 项，共 323 项实际测试通过；
Rustfmt、完整 workspace 严格 Clippy、双后端全目标严格 Clippy、源码尺寸、日志规范及 diff 检查通过。
证据位于 Sprite 的 `/home/sprite/workspace/ramag-docker-test`：jmx-offsets.txt、jmx-before-fix.prom、
jmx-after-fix.prom、jmx-before-fix-tests.log、jmx-combined-lib.log、jmx-real-integration.log、
jmx-transport-clippy.log、jmx-workspace-clippy.log、jmx-workbench.log。
为缓解 Sprite 文件系统等待和资源竞争，仅停止此前已完成验收的隔离测试服务，
保留原有容器、数据与日志。本轮不宣称生产安全配置、所有异常采集场景或原生视觉已验收。
[Desktop CI #48436262122](https://github.com/bruceblink/ramag-platform/actions/runs/48436262122)
通过；PR #25 经 Rebase 合并至 `8b6a4fc8bca18438bd76a51ad1df2a40d0c79cea`。
复核原始采样：725 条延迟名称序列中有 638 条非 TotalTimeMs，其中 87 条为 RequestBytes；
修复后仅保留 87 条有效 TotalTimeMs 序列。

2026-12-10，基于 `8b6a4fc8` 完成隔离 JMX 异常采集与恢复专项。
停止本轮独立 Broker ramag-sprite-jmx-broker，保留数据、容器与运行中的 Exporter。
真实 HTTP 返回 200；首次响应无受支持指标且 jmx_scrape_error 为 0，重复采集后为 1。
旧解析器忽略明确的失败标志，将真实故障映射为 NoData；修复后非零失败标志使整次快照
成为 CollectionFailed，丢弃同次响应中已有的指标，不把缺失值替换为 0。
首次未报告失败且无数据的响应仍是 NoData；不推断尚未报告的上游失败。
同时在 Infra 解析边界拒绝 CPU 超出 0..100 及超过领域 MAX_KAFKA_BROKERS 数量上限的响应，
避免将无效快照作为 Partial/Ready 传入应用层。保留 5s HTTP 超时、4 MiB 响应上限及只读约束。
新增 8 项回环 HTTP/解析回归覆盖明确采集失败、异常 CPU、Broker 数量、空/部分数据、
HTTP 503、超大 Content-Length、非法 UTF-8、请求超时和取消前后边界；
3 项在修复前失败，修复后通过。取消仍依赖阻塞请求返回或现有超时，不宣称即时中断。
新增显式 ignored 的真实 Broker 停止集成测试，修复前失败、修复后通过；未配置时不能冒充执行通过。
恢复同一个 Broker 后确认真实 HTTP 200、jmx_scrape_error=0、四类指标及原测试 Topic，
重新执行正常 JMX 集成测试通过。没有删除或重建数据。
复跑：仅对隔离服务设置 `RAMAG_TEST_KAFKA_BROKER_METRICS=http://127.0.0.1:19101/metrics` 和
`RAMAG_TEST_KAFKA_BOOTSTRAP=127.0.0.1:39092`，停止指定测试 Broker 并确认 jmx_scrape_error=1，
执行 `cargo test --locked -p ramag-infra-kafka --no-default-features --features cmake-build --test docker_kafka -- docker_broker_metrics::docker_kafka_reports_failed_jmx_scrape --exact --ignored --test-threads=1`；
完成后重启同一 Broker，等待采集恢复，再执行正常集成测试。
双后端基础设施 63 项、真实故障及恢复集成各 1 项、Kafka 工作台 55 项、共享 UI 212 项，共 332 项实际测试通过。
Rustfmt、完整 workspace 严格 Clippy、双后端全目标严格 Clippy、源码尺寸、日志规范及 diff 检查通过。
证据在 Sprite 的 `/home/sprite/workspace/ramag-docker-test`：jmx-abnormal-before-stop.prom、
jmx-abnormal-broker-stopped.prom、jmx-abnormal-broker-stopped-repeat.prom、jmx-abnormal-recovered.prom、
jmx-abnormal-before-unit.log、jmx-abnormal-before-real.log、jmx-abnormal-combined-lib.log、
jmx-abnormal-after-real.log、jmx-abnormal-recovery.log、jmx-abnormal-transport-clippy.log、
jmx-abnormal-workspace-clippy.log、jmx-abnormal-workbench.log 与对应退出码。
[Desktop CI #48442335091](https://github.com/bruceblink/ramag-platform/actions/runs/48442335091)
通过；PR #26 经 Rebase 合并至 `fa1b0484c010077e343cf93f1f102e5ae2b4c1c8`。

2026-12-10，基于 `fa1b0484` 扩展 Kafka 隔离原生预览入口。
默认 Broker 仍为 127.0.0.1:19092；RAMAG_KAFKA_PREVIEW_BROKER_PORT、METRICS_PORT、
REGISTRY_PORT、CONNECT_PORT、KSQLDB_PORT（后四项使用相同 RAMAG_KAFKA_PREVIEW_ 前缀）
仅接受 1..65535 的十进制端口，初始地址由程序拼接回环 IP；可显式启用 METRICS_AUTH=fixture。
预览使用临时 Redb 存储，不加载用户生产连接；默认 ReadOnly，装配真实读取、监控及辅助 HTTP
适配器，不装配远程管理及生产适配器。该初始配置约束不是操作系统级网络隔离。
新增三项配置测试覆盖默认只读、回环地址和测试认证、非法端口及未配置认证；全部通过。
原生预览构建、workspace 全目标严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过；
Kafka 工作台 55 项、共享 UI 212 项，加预览配置 3 项，共 270 项定向测试通过。
Linux X11/Xvfb 使用本地隔离 Kafka 测试 Broker（39092）和 JMX Exporter（19101），
三分区消息总 offset 5000。真实预览窗口完成明暗主题启动、集群选择、Topic 导航与详情、
概览滚动，以及从 1440x900 调整至 1024x768 的窗口操作与截图；辅助服务未配置状态有截图。
这些证据来自隔离原生预览而非正式生产应用或 Headless GPUI；不证明物理显示、完整视觉一致性、
全部输入路径、辅助功能树、跨 DPI、已配置辅助服务的窗口操作或生产安全配置已经验收。
部分窄窗口详情可达性仍需继续核查。
证据目录为 Sprite 的 `/home/sprite/workspace/ramag-native-ui-test`，包含
kafka-preview-config-tests.log、kafka-preview-build.log、kafka-preview-workspace-clippy.log、
kafka-preview-workbench.log 及退出码；窗口记录 kafka-x11-cjk-capture.log、
kafka-x11-interaction.log、kafka-x11-light-capture.log；
原始截图 kafka-dark-cjk-selected.png、kafka-dark-topics.png、kafka-dark-overview-scroll.png、
kafka-light-topic-detail.png、kafka-light-topic-resized.png 与 kafka-preview-screenshot-sha256.txt。
[Desktop CI #48451118200](https://github.com/bruceblink/ramag-platform/actions/runs/48451118200)
四项门禁通过；PR #27 已合并至 `53b7953dc1af3d2f2d088b23ecdc63c42ad0005c`。
该预览能力保留为后续 KRC 范围内的验收工具。原有完整生态窗口专项由现行 KRC 队列替代；
仅对保留功能重新确定视觉、交互、辅助功能、跨 DPI 与生产安全兼容性验收范围。
布局应遵循统一规则，同时保留工具职责：API 使用请求与响应分区；数据库保留对象树和稠密结果表；
消息工具保留发布、订阅与消息流；终端、日志及系统监控保留对应内容的显示方式。
主操作、次操作和危险操作应清楚区分，避免全部按钮同等突出、无必要的多层边框和卡片嵌套。
加载、取消、禁用、无数据、失败与恢复使用一致的反馈方式，不能用“现代化”理由隐藏诊断信息。

视觉验收与功能验收分别记录。每片至少检查明暗主题、正常与长文本、空状态及错误状态；
按第 6 节检查 `360x640`、`1024x768`、`1440x900`，弹窗追加 `360x240` 的 headless 边界。
低于生产最小尺寸的结果注明无头测试或隔离预览。Windows 原生 UI 不属于本次验收范围。
macOS 原生窗口检查缩放与调整大小、侧栏和分栏、
双轴滚动、键盘焦点、悬停与禁用状态，以及主要任务完成流程。
最终视觉方案与实现截图逐项比较；编译成功、headless 或点击功能通过不能替代视觉验收。
Linux/macOS 及跨 DPI、多显示器只对实际取得的环境记录结果。

验证运行受影响工具与 `ramag-ui` 的定向测试，以及第 6 节的格式、全目标检查、严格 Clippy、
工作区测试、应用构建、源文件大小和差异检查。涉及外部服务的流程使用本机 WSL Docker；
未涉及服务的纯样式切片将 Docker 集成标记为“不适用”。保留已有隔离预览和真实窗口验收入口。
回滚以单个工具或共享组件切片为边界，只撤回本片布局、样式、组件及对应测试；
不回滚已验收的功能修复，不删除或迁移用户数据。

## 5. 条件限制与未纳入执行的事项

以下内容保留其未验证状态，不因合并文档自动启动新功能。

| 事项 | 处理边界 |
|---|---|
| 平台与硬件 | macOS 网络自动选择、Linux/macOS 原生窗口与秘密存储、GPU/PawnIO 不同硬件、进程授权、托盘恢复和跨 DPI/多显示器，需要对应平台或设备证据；Windows 开发机结果不能代替 |
| 监控差异 | 单位/量程/图例、失败来源、键盘焦点、配置损坏恢复和后台历史连续性按实际缺陷复核；新增温和结束、托盘动态图、偏好同步等能力先取得明确范围 |
| 外部服务 | COS/OSS 云端流程、真实 Kubernetes、Kafka TLS/SASL/ACL 服务兼容及生产 exporter 安全配置，须具备对应测试环境；RustFS、明文 Broker 或代码检查不替代这些结果 |
| 更新库跨程序复用 | [架构说明](02-architecture.md#跨程序复用评估)已评估提取边界与现有方案；尚未安排提取或发布公共库。Ramag 根许可证为 `GPL-3.0-only`，继续保持独立发布边界 |
| 历史扩展设想 | 更多本地 Broker 管理、容器写操作扩展、纯 Rust Kafka 默认替换和外部插件承载，均不从旧路线图自动恢复排期 |
| WSL 启动 | `Ubuntu-24.04` Docker Engine 和登录任务已有手动运行检查；实际重新登录/重启后的启动仍未验证，见[开发入门指南](03-development-guide.md#95-wsl-docker-环境) |
| 历史数据恢复 | [2026-10-06 测试报告](testing/2026-10-06-ui-integration-test-report.md#ssh-清理事故与恢复状态)记录用户 `known_hosts` 未恢复，仍需匹配备份或用户确认重新核验；新测试通过不能关闭此事项 |
| 隔离验收数据 | 保留本轮更新验收的隔离配置、缓存和日志，以及部分旧验收临时目录，便于复核。后续清理先确认专用目录和保留需要，不删除用户配置、凭据或既有服务数据 |
| 插件包跨平台摘要 | 当前目录摘要使用本机相对路径表示，Windows 的反斜杠与 Unix 的正斜杠会得到不同摘要。现有安装器与启动核验使用同一规则；不能由本机测试推定同一归档跨平台可安装。统一规则需要明确格式版本和旧 Windows 包的兼容处理，不能在文件拆分中静默更改 |

## 6. 验证命令与证据规则

文档变更检查 UTF-8、LF、Markdown 结构、相对链接与章节锚点，并运行 `git diff --check`。
仅改文档时，Rust 编译、UI 操作和 Docker 集成测试标记为“不适用”。

Rust 变更从 workspace 根目录执行。Windows 在执行 Cargo 的同一 PowerShell 进程内，
先使用仓库支持的脚本初始化 MSVC/CMake，再确认 stable Rust 使用 MSVC 主机。
不把其他进程的环境或历史安装记录当作本次工具链证据：

```powershell
. ./scripts/windows/enable-msvc-toolchain.ps1
rustup run stable rustc -Vv
# 预期 host 为 x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace -- --test-threads=1
cargo build --locked -p ramag-bin
./scripts/windows/check-source-size.ps1
git diff --check
```

Linux 编译使用 WSL 中的仓库路径和 Linux stable Rust。Linux/macOS 测试不在本机替代执行，
由 `.github/workflows/desktop-ci.yml` 的对应 job 提供结果。CI 结果记录仓库、运行编号、提交和 job 状态。

原生 UI 采样另运行：

```powershell
cargo test --locked -p ramag-ui --features ui-profiling --lib profiling::tests -- --test-threads=1
cargo clippy --locked -p ramag-ui --features ui-profiling --all-targets -- -D warnings
cargo check --locked -p ramag-bin --features ui-profiling --examples
cargo build --locked --release -p ramag-bin --features ui-profiling
```

- UI 先使用 Computer Use 和真实窗口。不可用时按恢复流程检查，分别记录启动、headless 与未完成的原生交互。
- Headless GPUI 至少覆盖 `360x640`、`1024x768`、`1440x900` 和明暗主题。弹窗追加 `360x240`。生产最小尺寸以下可用 `ui-preview --compact-window` 补充原生交互证据，并记录实际窗口尺寸。
- 外部服务集成使用 WSL `Ubuntu-24.04` 的本机 Docker Engine。记录服务、镜像版本、端口、健康、实际连接、测试和清理结果。保留用户要求持续运行的服务。
- 数据库基线为 MySQL `8.4+`、PostgreSQL `17+`。使用仓库 `scripts/db-test/` 流程；未启动真实服务时不能计为集成通过。
- Linux 本机仅用 WSL 编译；Linux/macOS 测试由 `.github/workflows/desktop-ci.yml` 执行。普通开发不读取 GitHub CI 运行结果。
  发布 release 或用户明确要求时，再记录仓库、提交、运行编号、job、失败阶段和原生验收范围。三平台质量检查、发布打包和原生验收分别记录。
- 发布按[桌面端构建与发布](06-desktop-release.md)和标签提交范围生成说明；验证包、SHA-256 和更新清单后再报告发布验收完成。
- 通过状态附具体日期、提交、环境、命令及证据范围。历史环境限制不代表当前工具仍不可用。

## 7. 回滚与文档边界

每个实现切片只回滚其代码、测试和计划条目，不回滚无关工作或删除用户数据。
性能诊断切片的回滚范围是可选特性、采样模块、入口与相关 CI 检查，不涉及正常布局、动画或配置。
数据库窗口验收只清理本轮明确创建的测试对象，不重建用户容器或数据卷。
公开版本标签不移动、不覆盖；已发布缺陷使用新提交和新版本修复。

文档只在对应职责文件维护；编号与入口见[文档索引](README.md)。旧文件名、历史记录和变更前内容
可通过 `git log --follow -- <文档路径>` 与 `git show <提交>:<旧文档路径>` 查阅。
用户全局配置不进入仓库提交。
