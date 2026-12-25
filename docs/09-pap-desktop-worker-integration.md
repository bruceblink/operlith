# Ramag Platform — PAP Desktop Worker 集成设计（历史技术记录）

> **2026-12-25 状态变更：** 本文保留历史联合设计、原始源码事实和验收证据，不再规定 Ramag 当前产品定位、阶段依赖或执行顺序。Ramag 是独立、本地优先、面向人类与 AI 的开发者工作站；PAP 仅为可选外部客户端。本文的本地授权、预算、进程所有权、实际停止与回收等安全要求仍可复用，已有证据边界不变。所有 PAP S4-B、Phase 或 J4 联合阻断均只描述当时联合路线，不是现行本地工作站验收或发布前置。未冻结提案仍不是生产授权。现行设计见[独立开发者工作站架构](02-architecture.md#独立开发者工作站架构)，唯一实施队列见[主线开发计划](01-development-plan.md)。

- 日期：2026-12-24
- 联合设计 J0/0.2 已于 2026-12-13 关闭，双方主线记录见第 7 节。J1-A 已有 Linux/Windows/macOS 摘要源及 Linux 固定执行夹具的分阶段证据；Ramag main `b2aa13e8` 的 [Desktop CI #51508238443](https://github.com/bruceblink/ramag-platform/actions/runs/51508238443) 四作业通过，macOS 两次原生摘要采样通过。Ramag 代码基线 `baa0d203` 的活跃密封流/残留成员策略切片已通过专项与 CI。PAP PR #76 的固定合成直接子进程拒绝回收切片已由主线 Rust CI #49423742068 与真实特权 marker 验收；PAP S4-B 整体仍未关闭。J1-A 整体仍未验收：生产 Launcher/安装信任、完整进程树回收与持续保管、取消回收，以及 PAP S4-B 完整安全前置仍待关闭。
- 权威联合决策：[PAP ADR 0009](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/adr/0009-ramag-desktop-worker-integration.md)（[PAP #63](https://github.com/bruceblink/personal-agent-platform/pull/63) 已合并）。
- 本文仅描述 Ramag 实施设计与验收边界，不是第二份开发计划；执行顺序以 [01-development-plan.md](01-development-plan.md) 为准。0.11.0 发布与维护证据见主线开发计划第 4.7 节。
- 代码评估基线：[af3010af](https://github.com/bruceblink/ramag-platform/commit/af3010af233cd81c97680f8b1124a6dfaf25f59b)，PAP [aa445b80](https://github.com/bruceblink/personal-agent-platform/commit/aa445b80a7792ae2b3f8b1d0b5dd97a773546a95)。

## 1. 产品及组件

Ramag 演进为基于 Rust、GPUI Kit、本地优先、同时面向人类和 AI Agent 的专业能力及执行平台；可选注册为 PAP Desktop Worker。保留数据库/Git/SSH/API/Kafka/MQTT/对象存储/容器/系统监控等工作台。GUI、CLI、MCP 与 PAP Worker 共享能力语义及执行门面；不用 GUI 自动点击代替结构化能力。Ramag 不实现 PAP 的模型、Agent Runtime、长期记忆、跨设备任务调度或全局管理 UI。独立启动、存储、密钥、发布与许可不变；只有版本化、受控的执行协议作为跨项目独立性约束例外。

逻辑拓扑：
```text
GPUI / CLI / MCP stdio / PAP Worker Adapter
                  |
    Capability Catalog + Invocation facade
                  |
    local policy / budget / cancel / audit
                  |
       ramag-app service / domain trait
                  |
         ramag-infra-* / OS / remote
```

现有 ToolRegistry (ramag-app/src/tool_registry.rs) 负责工具对象、首页/侧栏可见性与顺序；可见性不表示调用权限。建立独立能力描述与调用门面，复用现有业务用例、领域 trait、预算和插件机制中经过审查的部分，不把插件协议/生命周期权限当 Worker 认证或 Agent 授权。现有 ramag-app 不直接依赖 GPUI Kit，但 ramag-bin/src/composition.rs 装配连接与存储；先抽取无 GPUI 的最小组合根，不一次迁移全部工具、不先建六个 crate。首期仅静态第一方能力；第三方动态插件不自动暴露给 Agent。

## 2. 本地进程、状态及存储

J1 使用独立 CLI/测试组合根和隔离 fixture，不打开正常用户 redb，不读取系统主密钥，不运行桌面、不启动网络监听。验证实际无 GPUI 依赖与运行；若使用 ramag-app 全量依赖导致成本过高，按最小职责拆分共享装配模块，而非复制驱动。J2 逐步形成唯一 Runtime 所有者；初期可在原 GUI 进程内承载本地能力，独立 headless 仅在无 GUI 所有者时启动。目标为独立本地服务，GUI/CLI/MCP/Worker 通过受控 IPC 使用同一所有者；先验证平台身份/ACL、单实例锁、用户会话与密钥库、启动/退出/休眠、崩溃恢复、原数据可回读，再迁移正常用户存储。Unix 以用户私有 socket/peer credentials，Windows 以用户限定 named pipe/ACL 为候选，必须实测而非假定同用户就授权 Agent。禁止第二进程并发打开或自行复制用户 ramag.redb，禁止静默重置缺失主密钥或生成替代数据。GUI 的人类授权与 AI 授权主体独立，现有业务保护不得降级。采集线程、Git worker pool、数据库/SSH 独立 runtime 继续复用；不得在 GPUI 线程等待任务回收。资源并发按连接/仓库/会话划分，读写隔离；同资源写入须串行且有显式审批。退出/锁屏与后台执行规则分别定义，用户可紧急停止；不默认自启动或驻留。持久审计、去重与 outbox 的具体本地存储设计在 J3 评审，不能与 PAP SQLite 共库。

## 3. 能力合同和首个实现

每个能力描述至少有稳定 ID、整数合同版本、输入/输出 schema、资源类别、权限/副作用、输出敏感度、时间/字节/并发预算、取消能力、平台条件。能力发现仅返回授权元数据；不可用必须返回明确原因而不是空成功。调用使用受信任主机解析资源句柄；不允许任意路径、SQL、命令行、URL 或凭据作为首批参数。所有入口调用统一策略门面，不依赖提示词或按钮可见性。返回结构化结果、时间、资源代次、分页/截断标记、错误分类和执行证据。超量拒绝或有明确截断，不能在无界缓冲后才检查。对取消尚未证明的能力，不宣称支持真实取消。PAP 内部 u32 能力版本与本地整数合同显式映射；MCP 名称映射不得改变权限。具体 wire schema、规范化/摘要算法与测试向量由双方 J3 制定，在 J4 实际接入前冻结并通过双端合同测试。

J1-A 使用 `ramag.system.get_metrics`。首选在 `ramag-infra-system` 内复用 CPU 和内存计数逻辑，提供独立的摘要采样路径。现有 `HostCollector::collect()` 采集完整快照，`SamplingService` 的单槽只限制待取快照数量，单份快照的字节数仍取决于采集内容。两者均不能直接作为 J1-A 的调用入口。采样与取消的验收方法见第 6.1 节。
J1-B：ramag.git.status，复用 ramag-domain GitDriver::status 与 ramag-infra-git；仅临时注册仓库和受信任 RepoId，限制输出、禁止网络和任意参数，审查系统 Git 配置、环境、外部 helper、worktree/symlink、index/refs/工作树意外写入及子进程清理。只读不等同无副作用；验证失败则禁用。默认候选预算单并发、5 秒、8 KiB 输入、64 KiB 输出；真实测量后确认，不作为现有 SLA。
J2：按需增加 ramag.git.list_repositories（授权句柄）、ramag.git.diff（有界范围、数据脱敏/出站授权）、ramag.database.describe_table（隔离 PostgreSQL 测试库、专用低权限账号、无任意 SQL）。之后按具体用例逐项能力化。Redis、MongoDB、Kafka/MQTT、API、对象存储、容器等分别建模，不用单一模糊 driver 合并不同语义；API/消息系统的读取也可能产生副作用，需独立审查。

### 3.1 源码审查补充：取消与输出的具体缺口

以下是固定基线源码观察，不是实际原型或性能测试结果：

- [git_cmd.rs](https://github.com/bruceblink/ramag-platform/blob/af3010af233cd81c97680f8b1124a6dfaf25f59b/crates/ramag-infra-git/src/git_cmd.rs#L23-L53) 的 GIT_OPTIONAL_LOCKS=0，以及 [machine_command](https://github.com/bruceblink/ramag-platform/blob/af3010af233cd81c97680f8b1124a6dfaf25f59b/crates/ramag-infra-git/src/git_cmd.rs#L120-L139) 的 core.fsmonitor=false 已减少某些副作用；仍须测试 Git 配置、替换路径、继承环境及外部 helper，不能从这两个参数推出完整隔离。
- [status.rs](https://github.com/bruceblink/ramag-platform/blob/af3010af233cd81c97680f8b1124a6dfaf25f59b/crates/ramag-infra-git/src/status.rs#L50-L90) 使用 run_git_bytes 读取 porcelain v2；[git_cmd.rs](https://github.com/bruceblink/ramag-platform/blob/af3010af233cd81c97680f8b1124a6dfaf25f59b/crates/ramag-infra-git/src/git_cmd.rs#L142-L230) 的一次性输出路径使用固定 64 MiB stdout/1 MiB stderr 限额，读取并等待子进程，没有请求级取消参数。J1 的 64 KiB 输出预算必须在采集/转换期间落实，而非等待既有 64 MiB 缓冲后仅截断最终 JSON；超量及超时必须验证实际子进程和读线程清理。
- [runtime.rs](https://github.com/bruceblink/ramag-platform/blob/af3010af233cd81c97680f8b1124a6dfaf25f59b/crates/ramag-infra-git/src/runtime.rs#L77-L94) 的同步任务入队后独立执行并以 oneshot 返回；丢弃 receiver 不停止任务。需在入队、取队、启动和执行中分别检查取消/截止时间；验证队列等待计入总预算、取消后不启动、子进程及其允许的后代均回收。保留原 GUI 行为；不能证明的取消能力保持禁用。
- [SamplingService](https://github.com/bruceblink/ramag-platform/blob/af3010af233cd81c97680f8b1124a6dfaf25f59b/crates/ramag-infra-system/src/service.rs#L181-L192) 的 Drop 设置 stop 后 join 当前采集线程，没有硬截止证明。J1 先评估独立采集与有界缓存摘要两种路径；若选择已有快照，输出采集时间/最大陈旧期限，不把旧数据当当前实时指标。未实际回收不得报告 Cancelled，不阻塞 UI。

原型必须同时记录正常、错误、超量、取消竞争、队列饱和与资源回收的实际证据。先处理系统摘要 J1-A，再在其验收后处理 Git J1-B；不扩大资源范围、不接触正常用户 redb。

## 4. 安全执行与数据边界

PAP 的全局授权与本地授权相交；本地独立拒绝。默认关闭 Agent 接入及远程出站；设备配对不授权任意资源、工具或结果上传。资源由用户显式选取，句柄与本地资源身份/代次绑定，重新配置使旧授权失效；防止路径替换、竞态、软链接越界与权限扩大。凭据只交给本地执行器必要驱动，不返回到模型、MCP、PAP、日志或审计。首期生产环境不接入，后续生产写保护由实际 DB/远端账号最小权限与本地策略共同保证，不用 SQL 关键字匹配当安全边界；SQL UDF、EXPLAIN ANALYZE、SSH 终端、Docker socket、HTTP GET、消息消费均有潜在副作用。未授权的剪贴板历史、屏幕流、文件与原始结果默认不开放。数据出站独立审批、脱敏、有界；结果不可信内容不触发指令或自动扩大权限。
审批与 agent/worker/action、能力版本、资源、规范参数摘要、预算、有效期绑定且一次性消费。本地审计保存时间、资源句柄、版本、调用关联、策略决定、结果摘要/回收证据；不保存秘密和原始敏感数据，保留期限与容量明确。取消意图不同于实际停止，超时/断线/重启遇不确定副作用标记 OutcomeUnknown，未确认幂等性不自动重试。执行后验证实际资源回收。真实办公、生产写、任意 Shell、提权、第三方未隔离插件不在首期。

## 5. MCP、PAP 与 Computer Use

CLI 先支持明确资源句柄和 JSON 结果；MCP 采用本地 stdio 候选，只暴露授权且已验收能力，不默认监听公网。PAP Worker 复用 PAP 权威 Phase 4 协议；Ramag 负责节点端适配、身份/本地授权、能力快照、租约/fencing/去重、取消、结果 ACK/outbox、断线对账。未冻结版本、无配对、错身份、过期、旧租约、参数摘要不符、资源撤销或出站拒绝均失败关闭。不另建 Ramag 专用远程协议、不要求 PAP 安装或共享凭据。网络连接默认出站，仅经用户配对启用；mTLS 证书不复用业务凭据。MCP 与 PAP Adapter 是两个协议适配器，不能绕开统一执行门面。

Computer Use 属 J5，依赖 PAP Phase 5 控制协议与本地安全原型验收。优先原生能力，其次标准结构化接口、Accessibility、最后视觉操作；失败不自动扩大权限。Ramag 负责本地允许列表、目标窗口身份、独占桌面租约、会话/焦点检查、输入队列、截图范围、暂停/接管/紧急停止与回收；PAP 负责全局任务编排和控制。用户接管、锁屏、权限撤销、窗口/会话变化后不得继续发送 Agent 输入。仅合成应用或隔离测试桌面验收，macOS 可优先进行独立真实窗口验证；PAP Phase 5 的隔离 Windows 合成 Office 闭环仍需单独验收，其他平台未完成则禁用并记录，不以编译代替验收。PAP 隔离浏览器路线保留。

## 6. 阶段对齐与验收

J0：联合架构及计划同步；保留 0.11.0 发布门禁和当前维护。J1（PAP S4-B→S7/D4）：只读本地原型，独立无 GUI 构建/运行、真实隔离 Git、真实系统摘要、输出/取消/负向、正常用户存储不触及。J2（PAP Phase 2）：能力注册、CLI、MCP stdio、最小审计与资源授权，GUI/CLI/MCP 同语义且拒绝未授权；验证单一 Runtime 所有者与 IPC 后才接入真实用户存储。J3（PAP Phase 3）：审批/状态持久化、固定 schema 和跨仓库测试向量、未知结果、故障恢复。J4（PAP Phase 4）：真实隔离配对与两项只读能力端到端；包含错身份、撤销、断线、旧 fencing、重复/乱序、两端重启、ACK、取消回收及出站拒绝。J5（PAP Phase 5）：受控桌面适配器；J6（PAP Phase 6）：现有 GPUI 工作台与本地审批/监控/接管，避免复制 PAP 全局控制；J7（PAP Phase 7）：发布、升级、兼容、恢复与可选第三方接入。各自版本独立、联合验收以双方固定 SHA/协议版本为证据，不将文档/模拟/编译计作实际执行。PAP 原 S4-B 安全门禁不改变；Ramag 既有发布质量门禁不改变。

### 6.1 J1 独立验收方法

Ramag 先核对 0.11.0 正式发布验收记录及在途维护处置。两项均完成后，使用隔离测试目录、临时授权和独立无 GUI 入口执行下列检查。PAP 仅使用合成环境推进 Phase 1。两个项目各自构建和运行。

1. **入口与资源**。用 `cargo tree --locked -p <原型包名> -e normal` 检查运行依赖，并独立构建、启动原型。记录文件、凭据、网络访问及线程变化。不得加载 GPUI、打开正常用户 redb、读取系统主密钥、开启监听或向外发送结果。未知能力、插件绕过、资源代次不符、授权过期或撤销均须在调用驱动前拒绝。
2. **J1-A 系统摘要**。`ramag.system.get_metrics` 只返回整机 CPU 使用率、内存用量和总量、采集时间及各指标可用性。CPU 用百分比，内存用字节。保留 `WarmingUp`、`Unavailable`、`Failed`，缺值时省略数值或返回空值。对比首次预热与后续有效读数，验证过期缓存拒绝、超时和取消后线程实际退出。若用缓存，记录采集时间、最大可用时长和实际年龄。
3. **J1-B 仓库状态**。J1-A 通过后才验证 `ramag.git.status`。用临时注册的 `RepoId` 分别查询干净、暂存、未暂存和未跟踪状态。与预设改动逐项比较，核对调用前后 HEAD、refs、index 和工作树文件清单与摘要。任意路径、额外 Git 参数、失效句柄、越界链接和不受信任的外部程序均应拒绝。分别记录超量、超时和取消后的子进程退出、管道关闭和读取线程回收。
4. **共同预算与结果**。以单并发、5 秒、输入 8 KiB、输出 64 KiB 为候选值，在边界值和超出一字节时验证读取、转换和序列化上限。并发占满时验证有界拒绝。分别覆盖启动前取消、执行中取消、完成与取消竞争。记录耗时、实际字节数、终态和资源回收时间。无法确认停止时保留未回收状态并禁用该路径，禁止报告 `Cancelled`。日志和审计只保留关联标识、策略决定和结果摘要。

**J1-A 采集范围**。[完整采集入口](../crates/ramag-infra-system/src/host/mod.rs) 在 Windows 默认根目录（`root == "/"`）下会调用 GPU、能耗和温度采集器。[通用采集路径](../crates/ramag-infra-system/src/host/portable.rs) 还会刷新网络、磁盘和硬件组件，并通过[进程采集器](../crates/ramag-infra-system/src/host/portable/processes.rs)读取全部进程与用户列表。Linux 的 `HostCollector::collect_cpu_memory()` 还读取逐核 CPU 数据、频率、负载、线程数、运行时间、温度、内存细项和缺页计数。

J1-A 只授权整机 CPU 使用率、内存用量和总量。独立采样路径应复用相应计数逻辑，只处理计算这些摘要所需的数据；逐项核验实际读取范围，不调用完整快照采集，也不读取其他指标。J1-A 不得启动温度驱动或触发其他采集。只有隔离测试环境中已有、独立获准运行且实际提供摘要缓存的采集服务，才可作为摘要来源；J1-A 不得启动或重新配置该服务。缓存只保留最新一份摘要，单份大小不得超过共同结果预算中实测确定的上限。原型不得读取完整快照、进程、用户、网络、磁盘或设备明细，也不得消费其他调用者的 [`take_latest()` 单槽数据](../crates/ramag-infra-system/src/service.rs)。检查返回值、日志、审计及临时文件，出现摘要以外的数据即判失败。

PAP 的 `system.get_metrics` 使用 `synthetic:system`，只产生合成结果。PAP Phase 1 应拒绝将任一 Ramag 能力名称路由到该入口。真实设备配对和跨项目调用留到 J4。

#### J1-A 当前证据与退出边界

下表对齐现有实现与已记录验收，不增加新的执行顺序；开发顺序仍以[主线开发计划](01-development-plan.md)为准。

| 范围 | 当前可复核证据 | 目前不能声称 | 并行事项、阻断关系与下一项验收证据 |
|---|---|---|---|
| 生产安装与版本身份 | Linux [`worker_image.rs`](../crates/ramag-infra-system/src/summary/worker_image.rs) 固定本地镜像准备及 [`worker_image/tests.rs`](../crates/ramag-infra-system/src/summary/worker_image/tests.rs) 的文件元数据、大小、摘要和 sealing 负向测试；Ramag main [`3a61502a0062e8b10b8488ecba952992d5202db0`](https://github.com/bruceblink/ramag-platform/commit/3a61502a0062e8b10b8488ecba952992d5202db0) 新增 [`sealed_probe_exec_reports_exact_self_image_digest`](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic/real_sample.rs)：固定 Cargo example 字节摘要，篡改/错误摘要均拒绝，实际 sealed-fd 执行后的 `/proc/self/exe` 摘要相等。Linux 本地专项 1/1、系统库 254 passed / 82 ignored、进程边界集成 4/4；[Desktop CI #51563172631](https://github.com/bruceblink/ramag-platform/actions/runs/51563172631) 四项作业全部成功。 | 该 fixture 只证明固定 example 的实际执行字节与 sealed digest 一致；不证明生产安装身份、发布来源、Worker 版本可信或升级后仍为同一受信版本，不将 Ramag App 或测试 harness 摘要当作 Worker 信任根，也不证明生产 owner/guardian 回收。 | 可并行梳理安装信任与升级验收要求。生产信任根、版本身份如何锚定、更新轮换及平台策略均待决；确定这些输入后，需用实际安装产物验证合法版本启动、替换/篡改版本拒绝及升级前后身份处理，并由生产启动路径验收唯一 owner/guardian 与真实回收。真实 PAP Worker/J4 另受 PAP S4-B 与联合前置阻断。 |
| 启动所有权与文件描述符 | [`fixture_child.rs`](../crates/ramag-infra-system/src/summary/invocation/fixture_child.rs) 保留固定直接 `Child`、pidfd 与输出读端；[`custodied/tests/atomic.rs`](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic.rs) 的固定 clone3 夹具核验原 pidfd 移交及闭集 FD；[`real_sample/post_exec_fds.rs`](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic/real_sample/post_exec_fds.rs) 覆盖固定密封样本的额外 FD 拒绝。 | 这些测试不构成生产 Launcher；不证明生产创建者、执行文件及所有权移交可信，也不证明任意启动路径在 exec 前后都只保留获准 FD。 | 可并行完成启动者、父子所有权和 FD 清单的本地设计。信任输入与 Launcher 明确后，需验收实际安装文件的启动身份、原始句柄直接交给唯一 owner、exec 前后 FD 清单及失败启动后的实际回收。真实 PAP Launcher/配对调用属于 PAP S4-B/J4 前置范围。 |
| 持续保管与资源作用域 | [`scope_recovery/kernel/custody.rs`](../crates/ramag-infra-system/src/summary/scope_recovery/kernel/custody.rs)、[`custodied.rs`](../crates/ramag-infra-system/src/summary/invocation/custodied.rs) 提供原型 fence 与固定 fixture 门禁；`custodied/tests/atomic.rs`、`descendant.rs`、`membership.rs`、`residual_scope.rs` 覆盖委派 cgroup 中的身份/成员观察、固定后代及残留成员拒绝。Sprite 专项及 [Ramag Desktop CI #50607414490](https://github.com/bruceblink/ramag-platform/actions/runs/50607414490) 通过；范围仍限固定 Worker 与测试夹具。 | 瞬时 pidfd、成员列表、lifeline 或空组观察不能证明执行全程持续隔离、所有进程均留在作用域，或生产 owner/guardian 故障后仍有完整回收权。 | 可并行定义需由谁持有作用域及故障状态如何失败关闭；信任根与平台策略待决。下一验收须由真实本地启动路径证明作用域身份、执行前后连续保管、成员变化拒绝、owner/guardian 失效处理及最终所有自有成员实际清理。跨项目联调仍由 J4 阻断。 |
| 取消与完整后代回收 | [`invocation/tests.rs`](../crates/ramag-infra-system/src/summary/invocation/tests.rs)、[`system_summary_process_boundary.rs`](../crates/ramag-infra-system/tests/system_summary_process_boundary.rs)、`custodied/tests/atomic.rs` 与 `descendant.rs` 覆盖预算、策略拒绝、固定子进程实际 wait、双流 EOF，以及委派 cgroup 内的固定后代与残留成员场景。 | 同步采样不可抢占；fixture 的取消/回收证据不等于生产 Launcher 的取消，也不证明任意后代树、异常退出或各平台进程均已停止。不能将取消意图单独报告为 `Cancelled`。 | 可并行确定本地取消结果分类和资源回收记录要求。下一验收须通过实际受控启动路径触发启动前/执行中取消及完成竞争，确认子进程和所有受控后代实际退出、管道关闭、owner 收尾；无法确认时保留未回收状态并拒绝成功。真实 PAP Worker 的端到端取消回收仍受 PAP S4-B/J4 阻断。 |
| 跨平台摘要能力 | [`summary.rs`](../crates/ramag-infra-system/src/summary.rs)、[`windows.rs`](../crates/ramag-infra-system/src/summary/windows.rs)、[`macos.rs`](../crates/ramag-infra-system/src/summary/macos.rs) 提供摘要源；[`summary/tests.rs`](../crates/ramag-infra-system/src/summary/tests.rs)、[`windows/tests.rs`](../crates/ramag-infra-system/src/summary/windows/tests.rs) 及 macOS sampler 测试覆盖预热、数值范围和失败状态。Windows/MSVC 与 Linux 的采样记录见上文候选条目；macOS 实际采样由 [Desktop CI #51508238443](https://github.com/bruceblink/ramag-platform/actions/runs/51508238443) 验收。 | 采样源已覆盖三平台，不等于授权调用门面、无 GUI 原型运行或取消回收也跨平台可用；`summary::invocation` 当前为 Linux-only。无缓存，故没有缓存年龄证据，也不能由此声称缓存新鲜度。 | 可并行维护各平台摘要源与实际采样证据；不得借此扩展采集指标。跨平台调用/运行范围仍待决定；确认支持平台后，需在相应隔离环境实际运行无 GUI 摘要入口，核对返回字段、平台错误状态、未授权拒绝及禁止资源未访问。各平台的启动和取消/回收证据按其实际机制单独记录。真实跨项目调用由 J4 阻断。 |

本表中的 Ramag 本地设计、安装/启动验收和隔离运行可与 PAP S4-B 并行推进；信任根、版本轮换和各平台生产启动策略尚未决定，本表不预设其方案。PAP S4-B 整体安全门禁以及双方 J1–J3/合同前置仍阻断真实 PAP-Ramag Worker 配对、跨仓库调用和 J4 联合验收。文档记录、合成结果、编译或 fixture 测试均不替代表中要求的实际安装身份、资源所有权与回收证据。

#### J1-A Worker 信任与保管 owner-review 提案（未冻结）

**状态：待所有者审阅；以下建议不是已批准决策、生产合同或实施授权。** PAP S4-B 的相关 owner 合同前置见 [PAP 当前开发计划的合同冻结要求](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/DEVELOPMENT_PLAN.md#13-当前执行队列与文档职责) 与 [App Server 启动及运行中身份前置](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/PHASE-1-S4-B-APP-SERVER-LAUNCH-PREFLIGHT.md)。

- **Worker 身份与更新。** 本地试验建议只 pin 当前固定 Worker 构建的摘要，用来验证摘要拒绝与 sealed 执行字节相等；摘要从固定 Worker 产物取得，不从 Ramag App、测试 harness 或可变安装路径推导。生产候选为 Worker 专用签名清单，独立于插件目录签名密钥；建议 Ramag release 维护者负责清单签名及密钥轮换/撤销，Ramag installer 执行版本防回滚，PAP 只消费已验证的 Worker 身份。信任根存放、密钥保管、版本下限持久化及紧急轮换规则仍待所有者冻结。
- **首期平台与能力缺失。** 建议 J1-A 受控 Worker 调用先仅支持 Linux；所需的可执行 sealed memfd、procfs 身份核验、pidfd 及选定隔离 profile 的内核能力缺失或不可确认时，拒绝调用并保持关闭，不回退到路径执行或未封存映像。Windows/macOS 的 Worker 启动与回收另行定义并验收；现有三平台摘要采样不表示这些平台已支持 Worker 执行。
- **唯一 owner 与 guardian。** 建议每次调用由短生命周期 custodian 独占直接子进程句柄并承担唯一实际 wait/reaper；guardian 仅观察和 fence，不接管实际回收。唯一 custodian 失联或 guardian 无法继续提供保管/fence 证据时，记为 `Unknown`、拒绝新调用且不恢复授权，不把信号、EOF 或作用域观测当作回收。自动接管需另行决策，并先冻结身份、移交与恢复证据合同。

以上默认值须经所有者确认后，才能转为实施门禁；特别是生产信任根、签名密钥轮换/撤销、防回滚状态保存及 guardian/custodian 接管策略仍未决定。该提案不关闭 J1-A，也不解除 PAP S4-B/J4 前置。

#### J1-A Linux 采样源实现候选（2026-12-13）

- `ramag-infra-system::summary::LinuxSummarySampler` 是 Linux 专用同步采样原语，不是已注册的 `ramag.system.get_metrics` 能力。固定打开 `/proc/stat` 与 `/proc/meminfo`，拒绝最终路径符号链接、非 procfs 与非普通文件。逐字节读取整机 CPU 首行（512 字节行上限），内存只解析 MemTotal 和 MemAvailable（单行 256 字节、总前缀 4096 字节），到达目标记录即停止。内存前缀中的其他必要经过记录不解析、不返回；不采集完整快照。CPU 复用前八项计数差值算法，不重复计入 guest；首次、计数回退或未推进返回 WarmingUp，失败后丢弃基线。内存单位为字节，缺失字段或失败不伪造零。
- 返回值只含采集时间、CPU 百分比及内存 used/total、可用性；不返回原始操作数或读错误细节。仅由调用者持有一份 CPU 计数基线，不提供缓存结果、不启动工作线程、不建立 IPC 或监听。
- 本地验收：Sprite Linux stable 1.100.1，`cargo tree --locked -p ramag-infra-system -e normal` 无 GPUI；`cargo fmt-check`、`make size-check log-check`、`cargo clippy --locked -p ramag-infra-system --all-targets -- -D warnings`、`cargo test --locked -p ramag-infra-system --lib -- --test-threads=1` 均通过，172 项测试通过。新增四项覆盖读取边界、非法/缺失/超限源、预热/回退/失败恢复、输出字段。`cargo run --locked -p ramag-infra-system --example system_summary_probe` 实际返回两份摘要，首次 CPU WarmingUp、第二次 Available，输出含换行 367 字节。示例为显式本地探针，不是 Worker/CLI 能力入口。
- 未验证：Windows/MSVC、macOS 实际采样、系统调用级别读取范围追踪、完整授权与资源代次、请求级期限与取消回收、输入/输出上限负向和并发拒绝；同步读取不证明硬截止或可抢占。不开始 J1-B，不将此候选计作 J1-A 完整验收。回滚只撤销摘要模块、测试/示例、共享 CPU 公式抽取及本记录，保留原完整采集路径和发布历史。

#### J1-A Windows CPU/物理内存摘要采样源候选（2026-12-19）

- [`summary::WindowsSummarySampler`](../crates/ramag-infra-system/src/summary/windows.rs) 是调用者持有基线的同步采样源。只有 `GetActiveProcessorGroupCount()` 返回 1 时才调用 `GetSystemTimes()`；返回 0 或多个处理器组时，CPU 为 `Unavailable`，不把主处理器组数据当作整机结果。`GetSystemTimes()` 返回的内核时间（kernel time）包含空闲时间（idle）；采样源先拆出空闲时间，再复用共享 CPU 差值公式。`GlobalMemoryStatusEx()` 的返回结构只取用 `ullTotalPhys` 和 `ullAvailPhys`，按 `used = total - available` 返回字节；总量为零或可用量大于总量时返回 `Failed`。
- 采样源不调用 `HostCollector` 或 `SamplingService`，不读取逐核、进程、用户、网络、磁盘、设备或其他指标，不创建后台线程、IPC、摘要结果缓存或 Agent 能力。CPU 失败时清除基线；内存和 CPU 可用性分别记录。Windows 示例为显式本地探针：[system_summary_windows_probe.rs](../crates/ramag-infra-system/examples/system_summary_windows_probe.rs)。
- 验收环境为 Windows x64 MSVC、Rust stable `1.100.1`。`cargo fmt --all -- --check`、workspace 全目标 `cargo check`、严格 Clippy、workspace 测试、`ramag-bin` 构建及源码尺寸检查通过。调整 `serde_json` 的依赖范围后，复跑全目标检查、严格 Clippy、构建和 `ramag-infra-system` Windows 全目标测试，其中库测试 138 项通过、1 项忽略。实际 Windows 示例取得 CPU 首次 `WarmingUp`、后续 `Available`，百分比和物理内存字节数均在有效范围。`cargo tree --locked -p ramag-infra-system -e normal` 不含 GPUI。WSL `Ubuntu-24.04`、Linux stable `1.100.1` 的系统监控库测试 254 项通过、81 项忽略；原 Linux 示例仍取得首次 `WarmingUp` 和后续有效 CPU/内存摘要。生产代码仅在 Linux 依赖 `serde_json`，全平台测试和 Windows 示例通过开发依赖使用它。`Cargo.lock` 未变化。
- 多处理器组拒绝由传入组数为 0 和 2 的单元测试覆盖；本机实际 Windows 示例走单组路径。未取得多组硬件采样、系统调用追踪或 macOS 采样证据。此候选不覆盖准入、隔离执行、请求取消和实际回收；J1-A 保持开放，J1-B 不开始。回滚范围为 Windows 采样模块、共享摘要模块的 Windows 条件导出、Windows 回归和示例、依赖声明及本节记录；Linux 采样实现和完整快照路径保持不变。

#### J1-A 本地准入与结果预算候选（2026-12-13）

PR #50 已合并，确切受测 main `f63b06cc5cbd10d41acb6bb81669327a60b5a497` 的 [Desktop CI](https://github.com/bruceblink/ramag-platform/actions/runs/49089338542) 四作业成功，Linux 172 项系统监控测试通过。此证据只关闭 Linux 同步采样源。

- `ramag-infra-system::summary::invocation::LocalSummarySession` 是受信任本地 fixture 专用的 Linux 准入原型，不是生产 Policy、Agent/CLI/MCP/Worker 的入口或 wire v1。固定能力 `ramag.system.get_metrics`、能力版本 1、资源 `local:system-summary`、可信本地设定的非零资源代次。请求必须为 JSON 对象、包含空对象 params，拒绝未知/重复字段、数组表示、错能力/版本/资源/代次、缺项及超限。授权对象不可序列化，不能由请求提供或签发；默认无授权，实例绑定、到期和撤销均拒绝。可信持有者独占签发最长 60 秒的临时授权，并重置 CPU 基线。这是原型上限，不是最终协议。
- 在解析前检查输入 8 KiB；在序列化时限制输出 64 KiB，不先生成无界结果。单调用占用采样互斥槽，不排队，繁忙立即拒绝。5 秒单调期限从入口计算；授权、取消和期限在读取前、读取返回后及发布前复核。并发撤销在短时策略锁内生效；已准入同步读取可能继续，撤销只阻断后续授权检查和结果发布，不能撤回此前已发布的结果。取消令牌只能单向设置，执行中取消返回 CancelledAfterReturn，表示同步读取已返回、结果被丢弃，不是具有硬截止的任务取消终态。未发布观测不用于下一次 CPU 差值。同步 I/O 的硬终止/抢占、完整资源回收证明与执行级审计仍待实现，不准 Agent 调用。
- 实测 Sprite Linux stable 1.100.1：`cargo fmt-check`、`make size-check log-check`、`cargo clippy --locked -p ramag-infra-system --all-targets -- -D warnings`、`cargo test --locked -p ramag-infra-system --lib -- --test-threads=1`，181 项测试通过；九项新测试覆盖严格解析、输入/输出边界值和加一、默认拒绝、跨实例/替换/撤销/过期授权、启动前取消、恰好期限、读取返回后取消、丢弃基线、无队列和真实双线程占槽/撤销竞争。测试时钟及可控读取仅存在于私有测试入口。依赖树无 GPUI；`cargo run --locked -p ramag-infra-system --example system_summary_invocation_probe` 在显式临时授权下实际取得两份 CPU/内存摘要，WarmingUp 至 Available，输出含换行 382 字节，撤销后调用被拒绝。
- 未验证：系统调用追踪、独立受限执行器的硬截止、阻塞读取的强制停止与实际回收、真实 Agent 主体/审计、正常用户存储、Windows/MSVC 与 macOS 实际采样。无后台工作线程、持久授权、IPC、网络监听或真实设备；J1-A 仍开放，J1-B 未开始。回滚仅撤销准入原型、测试/示例和本次记录，保留已验收摘要源和既有采集路径。

#### J1-A 固定独立子进程执行探针（2026-12-13）

PR #51 已合并，四项 PR CI 成功，受测候选与 main `74489218dcef5b4fc15c976b038f3195f13226f0` tree 相同，main 后置 CI 待回读。已记录 strace 6.19 空 Rust 对照：探针相对控制仅打开 /proc/stat 两次（108 字节）及 /proc/meminfo 两次（168 字节），两者均有运行时 /proc/self/maps 一次；本次未观察到其他打开路径、网络、新进程/线程或临时 HOME 访问。仅为单次同步探针观察，不是强制隔离证明。

新增 `examples/system_summary_process_probe.rs` 与私有 owner 模块，仅 Linux 固定 self-exec 模式，不接收任意路径或命令、不继承环境、stdin 为 null、stdout/stderr 独立管道。父端独占 Child，非阻塞读取、64 KiB 输出预算、stderr 首字节即拒绝、无读线程；成功终态须同时观察直接子进程成功退出和两流 EOF，再检查期限/取消。超限/异常/取消/截止关闭管道并尝试 kill，随后有界 2 秒回收检查；无法确认时返回 Unreclaimed，不发布部分结果。仅适用于无竞争 waiters/auto-reap 的固定直接子进程；spawn 及不可中断 I/O 的硬上界、后代树回收和异常父退出仍未证明。该原型不复用同步 CPU 跨调用基线：每个固定采样 child 内部预热后采样一次，不是生产执行合同。

Sprite Linux stable 1.100.1：Rustfmt、源码/日志规范、严格 Clippy、原 crate 181 项测试通过；新增 `cargo test --locked -p ramag-infra-system --test system_summary_process_boundary -- --test-threads=1` 两项集成测试通过（固定 /usr/bin/python3 合成夹具）。实际 `cargo build --locked -p ramag-infra-system --example system_summary_process_probe` 后在空环境和私有 HOME 中执行七场景，真实采样结果 181 字节；精确 65536 字节成功、加一拒绝、stderr/非零退出/超时/取消均确认直接 child 回收。新增集成测试进入既有 Linux Workspace CI，无工作流变更；临时 HOME 无文件，临时目录清理。未将独立探针注册到 LocalSummarySession 或 Agent；下一步固定安装身份、授权/资源预算贯穿执行和发布、终止与未回收状态管理及整树/系统调用回归。不关闭 J1-A；回滚限新增示例、测试和记录。

#### J1-A 受控本地独立执行夹具（2026-12-13）

#51 合并 main `74489218dcef5b4fc15c976b038f3195f13226f0` 的 [主线 CI 49092946898](https://github.com/bruceblink/ramag-platform/actions/runs/49092946898) 四项通过。#52 的 [PR CI 49093611046](https://github.com/bruceblink/ramag-platform/actions/runs/49093611046) 四项通过，Linux 181 项库测试及两项独立进程边界测试实际通过；已合并到 main `580c46f2625290e9db94ab46413c0297d99a9c66`，合并树与受测候选一致，独立工作树基线已无损同步。#52 主线后置 CI 尚待确认。

新增 `IsolatedFixturePermit`：使用原 LocalSummarySession 授权对象、严格请求解析、资源代次、单调时钟和共享采样互斥槽（与同步调用互斥），无新队列、远程连接或任意命令。固定可信夹具可进行执行中 checkpoint，授权过期/撤销、取消、截止或其他策略错误使父端停止并等待实际子进程回收。可信 fixture 只有在确认固定 child 成功退出和双流 EOF/回收后才调用 finish_reaped；失败回收已确认或未创建 child 则 discard_reaped。未完成 permit 被丢弃时永久禁用会话，禁止重新发授权或调用；独立结果不污染同步 CPU 基线。方法是可信本地调用者声明，不能由远端 Agent 使用，不构成不可伪造 OS 回收证明；丢弃 permit 不会停止操作系统资源，生产异常父退出/未回收 owner 持久保留仍待实现。

严格响应解码以 64 KiB 原始字节上限开始，JSON 各层强制对象，拒绝重复、未知、缺失字段和数组；可用性只能为固定四状态，Available 必须有数值、其余必须显式 null，CPU 有限 0–100%，内存 total 正数且 used<=total，采集时间为非零 u64。验证后按既有有界 encoder 重新序列化，前后再做授权检查；不返回错误原文或原始未知字段。时间仅结构有效，未证明实际新鲜度。Linux probe 使用固定 /proc/self/exe 和已核对 procfs 类型、自有闭集参数、空继承环境，不从请求取路径；假设可信且不变的 procfs，不证明原子安装身份或系统级隔离。

Sprite Linux stable 1.100.1：Rustfmt、源码尺寸/日志规范、严格 Clippy、`cargo test --locked -p ramag-infra-system --lib -- --test-threads=1`（184 项通过），`cargo test --locked -p ramag-infra-system --test system_summary_process_boundary -- --test-threads=1`（3 项通过）。固定独立 probe 在空环境和私有临时 HOME 中运行 8 个场景，真实授权摘要 181 字节、精确 65536 字节、加一拒绝、stderr/非零退出/截止/取消/在途授权撤销；观察到直接 child 回收，撤销后再准入拒绝。新增结果非法形状、数值、状态和字节边界；会话互斥、迟到结果拒绝、丢弃 permit 禁用及实际在途撤销的回归。未证明其他平台采样、真实 Worker/Agent、不可中断内核 I/O 的硬截止、整树回收、生产可信安装、后置 syscall 追踪或审计，J1-A 保持开放，不启动 J1-B。

#### J1-A 内部直接子进程所有权与许可完成（2026-12-13）

#53 的 [PR CI 49094921625](https://github.com/bruceblink/ramag-platform/actions/runs/49094921625) 四项通过，Linux 184 库测试及 3 集成测试通过；合并到 `1a1dc25cda0f584449355f7b575f7f8d6c465a3b` 且 tree 一致。其 [main CI 49096389589](https://github.com/bruceblink/ramag-platform/actions/runs/49096389589) Source/Linux 成功，Windows/macOS 待最终回读。

本候选将原 example 私有 owner 移入 Linux invocation 内部，沿用已有 Rustix 版本，仅启用 process feature、无新增依赖版本。公开可信本地 permit 改为 `run_child(Child)` 消耗 fresh、独占直接 Child；不再公开 finish_reaped/discard_reaped。内部保留 Child/管道，初始 try_wait 的已消费终态可直接记录，否则获取 CLOEXEC pidfd，以 waitid(WNOWAIT) 核验可等待 direct child，后续只通过保留 pidfd 发固定 SIGKILL 与 waitid 实际回收，无数字 PID fallback。维持 64 KiB 非阻塞输出、stderr/非零退出拒绝、前后授权、取消/期限检查、双流 EOF 和严格结果重编码。失败仅在实际直接 child 回收后释放许可；Unreclaimed 将 owner 保留在会话内部并永久禁用该会话，不返回结果。初始 spawn 和 fresh Child 归属、无竞争等待者/auto-reap、可信 fixture 是前提；丢弃会话尽力清理但不是持久恢复。不能由此证明进程树或不可中断 I/O 硬截止。

Linux 固定 self-exec probe 在可信不变 procfs 中打开 /proc/self/exe 的 O_PATH/CLOEXEC 句柄，核验普通可执行文件、inode 和非标准 FD，保留直到通过 /proc/self/fd/<内部 fd> 启动固定闭集模式；不接收请求路径。此为自有 fixture 对象绑定，不是生产签名/不可变安装身份。实际成功及拒绝场景均使用内部 permit 完成，测试另保留 pidfd 在返回后以 WNOWAIT 观察 ECHILD（父进程已不能再次 wait），不是竞争等待者。注入缺失 pidfd 测试验证 owner 被保留及禁用会话，恢复保存句柄仅为测试清理，不开放生产恢复或证明真实 D-state。

Sprite Linux stable 1.100.1：Rustfmt、源码/日志规范、严格 Clippy、`cargo test --locked -p ramag-infra-system --lib -- --test-threads=1`（185 项通过）、`cargo test --locked -p ramag-infra-system --test system_summary_process_boundary -- --test-threads=1`（3 项通过）、实际固定 probe（8 场景成功）。末次真实摘要 196 字节；有效 JSON 原始 65536 字节经过规范化为 151 字节；超限、错误流、非零退出、固定 5 秒期限、取消和撤销均拒绝并实际回收 direct child。首次编译 Mode 命名冲突、首次探针 25/25.0 比较失败均已修复，未放宽校验。临时空 HOME 无写入；不记录原始摘要值。后置 CI、进程树/异常父退出、生产执行程序身份、完整安全审计及其他平台实际采样仍未验收。J1-A 保持开放，J1-B 未开始。

#### J1-A 保留 owner 晚到回收与流关闭边界（2026-12-13）

[PR #54](https://github.com/bruceblink/ramag-platform/pull/54) 的 [PR CI](https://github.com/bruceblink/ramag-platform/actions/runs/49097706432) 四项成功，Linux 185 库测试与 3 集成测试通过；合并 `d1bc825cd92f3a84da329a28ab14165e903ac0f4` 文件树一致。[main CI](https://github.com/bruceblink/ramag-platform/actions/runs/49100591884) Source/Linux/macOS 成功，Windows API 取消重试回归失败；修复 [PR #55](https://github.com/bruceblink/ramag-platform/pull/55) 的 [CI 49112984198](https://github.com/bruceblink/ramag-platform/actions/runs/49112984198) 四门禁通过，Windows 原失败测试通过，Rebase 合并为 `dfa74f2e30794f71e98cd6d1640c2fed88be8e4b`。本清理边界候选已对齐该主线，[PR #56](https://github.com/bruceblink/ramag-platform/pull/56) 的 [CI 49114965005](https://github.com/bruceblink/ramag-platform/actions/runs/49114965005) 四门禁通过，合并为 `6485ac16e1f40e5fb9ae7991ba628963d3b5cad4`，合并文件树一致。PR #55 的后置 [CI 49114870512](https://github.com/bruceblink/ramag-platform/actions/runs/49114870512) 四门禁通过；PR #56 后置 [CI 49116664663](https://github.com/bruceblink/ramag-platform/actions/runs/49116664663) 四门禁全部通过。

新候选在既有 Rustix 版本启用 event feature。初次停止设定唯一绝对 2 秒清理预算，最多一次使用原保留 pidfd 的固定 SIGKILL 请求；不把请求、ESRCH 或时间耗尽当作回收，不续期或重新绑定数字 PID。实际 direct child 回收前若观察失败或预算耗尽，关闭读端、保留 owner 并禁用会话。已回收后，必须对两个已知输出读端确认原 EOF 或非消费 poll HUP（拒绝 ERR/NVAL）；其他写端仍存在、读端之前已丢弃或无法确认时，返回 ChildScopeUnconfirmed 并禁用会话，拒绝发布/新授权。HUP 只证明当时该 pipe 无写者，不证明所有后代或其他资源不存在。

受信任本地 `poll_retained_child_reap` 只对会话内部保留 owner 非阻塞执行原 pidfd wait；Reaped 表示已观察实际 direct child 回收、移除本地 owner，不解除会话禁用、不证明完整作用域；Pending 包含句柄缺失及无法确认的状态，NoRetainedOwner 不代表资源已清理。不提供新信号、数字 PID fallback 或恢复授权。会话/父进程异常退出仍须另行证明持久回收。

本轮独立 Worktree 基于 PR #55 候选树复验：Sprite Linux stable 1.100.1，fmt-check、make size-check log-check、ramag-infra-system 全目标严格 Clippy、`cargo test --locked --offline -p ramag-infra-system --lib -- --test-threads=1`（188/188）、`cargo test --locked --offline -p ramag-infra-system --test system_summary_process_boundary -- --test-threads=1`（3/3）均通过；固定 probe 在空继承环境和私有 HOME 中 8/8 场景成功，末次真实摘要 196 字节，私有 HOME 无文件。新增 stdout/stderr 分别缺失的负向回归，未持有的管道不得被误认为已观察 EOF，实际 direct child 回收后仍禁用会话。新增实际自然回收 child 外部写端保留测试（测试父进程持有额外写端模拟转移，无遗留孤儿）、清理预算过期后两次 stop 不续期/不重发及测试注入句柄丢失、保留 owner 和显式晚到 reap，晚到回收后仍拒绝签发。真实整树、异常父退出、不可中断内核 I/O、生产可信安装和安全审计、macOS/Windows 实际采样仍未验收；不关闭 J1-A，不启动 J1-B。


#### J1-A Linux cgroup v2 固定作用域实验（2026-12-13）

新增显式本地探针 [cgroup-scope-probe.py](../scripts/system-summary-test/cgroup-scope-probe.py)。仅在隔离、非 root、已委派的 cgroup v2 命名空间内手动运行，不在常规三平台 CI 执行，不装配 Worker，不接受外部进程 ID 或任意 cgroup 路径。不修改父 cgroup 控制项；每个场景创建随机命名的新作用域，固定测试父进程先进入作用域、再 fork 后代；独立监督者留在作用域外并作为本进程的 subreaper，保留 pidfd。终止前核对成员允许集合、拒绝意外嵌套组；只写新建组的 cgroup.kill。成员不符时不终止，握手未完成时不授权组终止。结果要求实际 pidfd wait、不可再次 wait、cgroup.events populated=0 与 cgroup.procs 空，最后移除新建空组。

Sprite Linux 6.12.119-fly、UID 1001、Python 3.13.17：以 `python3 -I -S scripts/system-summary-test/cgroup-scope-probe.py --run-delegated-fixture` 连续五轮，每轮取消与模拟直接父进程提前退出各一例，共十例实际回收、二十个子进程实际 wait；五次成员允许集合不匹配均拒绝且两进程仍活着，随后仅清理已核验组；五次观察直接父进程已经 wait 且 stdout/stderr 均 EOF，后代仍然活着，再由独立监督者清理。未传显式运行参数时拒绝；AST 检查通过；没有残留本探针 cgroup。仅输出场景和状态，不记录 PID、原始指标或用户数据。

这证明直接子进程回收和双流 EOF 不是进程树回收证明；也验证当前 Sprite 中受信任固定 fork 夹具可由存活的独立监督者清理。Linux 后续可评估委派 cgroup v2 与独立监督者作为生产候选，不以此认定已实现生产隔离：同 UID 恶意迁移及核对与终止间的竞态、任意后代树、不可中断内核 I/O、真实执行程序的原子加入/身份、监督者自身异常退出与重启对账、持久审计、macOS/Windows 对应机制均未验收。不扩大权限，不启动 Agent；J1-A 保持开放，J1-B 未开始。


#### J1-A 内层监督者异常退出与存活 guardian 接管实验（2026-12-13）

固定作用域实验已由 [PR #57](https://github.com/bruceblink/ramag-platform/pull/57) Rebase 合并为 `f6861f35ae8b036fcbff32c6f4ef2c7ea4f858e0`；Rebase 后再次执行两个真实回收场景，清理后无残留组。此仅手动测试脚本与文档切片，未触发三平台 CI。

在同一 [cgroup-scope-probe.py](../scripts/system-summary-test/cgroup-scope-probe.py) 中增加独立显式模式 `--run-supervisor-crash-fixture`。外层 guardian 独占新建组目录句柄、有限生命周期夹具的 pidfd 与控制/读取端，使用本进程 subreaper；内层 supervisor 保持在作用域外，仅启动固定 worker，随后关闭组和输出句柄。worker 加入新建组后再 fork 后代。有限握手确认预期成员、两级存活状态及 supervisor 不在组内；仅对已知、由 guardian 创建的内层 supervisor 保留 pidfd 发送 SIGKILL，并消费实际退出状态。再次以 WNOWAIT 核验活 worker 已由 guardian 收养且原作用域仍 populated，核验原成员后才终止新建组。验收要求三进程分别实际 wait 且不可重复 wait、组为空、stdout/stderr EOF，最终删除新建空组。原两个场景的命令与验收语义保留，不接受组合或任意模式参数。

Sprite Linux 6.12.119-fly、UID 1001、Python 3.13.17：`python3 -I -S scripts/system-summary-test/cgroup-scope-probe.py --run-supervisor-crash-fixture` 与原 `--run-delegated-fixture` 各连续五轮；监督者异常退出与接管 5/5，15 次实际进程 wait，原两场景 10/10，20 次实际进程 wait。成员不符拒绝回归仍通过，缺少显式参数与同时传入两模式均拒绝，AST 和 diff 检查通过，无残留探针 cgroup。此记录只覆盖受信任固定夹具及存活 guardian，不证明所有监督者同时退出或 guardian 自身重启后的恢复，不证明生产组独占、同 UID 迁移竞态或任意程序隔离。后续应先冻结作用域身份和恢复状态机，验证外层故障、可持续所有权、异常重启对账和禁止未确认资源重用；不引入真实 Agent、不访问真实用户数据、不关闭 J1-A。


#### J1-A 作用域身份及有界恢复日志模型（2026-12-13）

[PR #58](https://github.com/bruceblink/ramag-platform/pull/58) 的存活 guardian 接管实验已完成专项验收，Rebase 合并为 `b45604b620a63e2df749c463eb29f15a2ff2ae1f`，不触发常规三平台 CI。

新增 Linux-only [scope_recovery.rs](../crates/ramag-infra-system/src/summary/scope_recovery.rs)，版本 1 为内部候选记录格式，不是 PAP wire 协议。身份包含非全零 128 位 scope ID、boot ID、非零 cgroup namespace inode、mount ID、目录 inode、设备号及非零资源代次。字段由可信本地启动者提供，记录中的身份声明本身不是内核句柄，不实现 ID 生成或实际 boot/mount/目录核验。每条记录绑定相同身份、owner epoch 与连续 revision。单次 invocation 从 Prepared 开始；运行、停止、待回收、Unknown 与 ReclamationRecorded 为记录状态。不得从停止、未知或终态重新启动；恢复 claim 仅增加一次 epoch 并进入 Unknown，旧 epoch/revision 及不同身份拒绝。解码后必须先记录恢复 claim 才可追加非终态观察；终态也需要独立重新核验，不提供可重新使用或授权执行的结论。失败不改变模型，不触发任何进程操作。

严格 JSON Lines 编码：最多 32 条、总量 32 KiB、单条 1024 字节，必须有结尾换行，拒绝缺失/重复/未知字段、嵌套数组替代对象、未知版本、非零约束失败、非法状态转移、计数溢出、身份及所有权不一致、缺失或重复 revision。编码不包含 PID、任意路径、命令、授权秘密或原始结果；已完整截断的旧前缀仍可能是有效数据，不能仅靠重放检测回滚。内存 compare-and-append 不是跨进程锁或内核 fencing；ReclamationRecorded 仅记录受信任观察者的声明，不是进程回收证明。

Sprite Linux stable 1.100.1：新增 9 项定向测试，`cargo test --locked --offline -p ramag-infra-system --lib -- --test-threads=1` 197/197，原 `system_summary_process_boundary` 3/3，全目标严格 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过。本切片无文件系统、持久写入、网络、生产进程操作、LocalSummarySession 装配及真实用户数据访问。后续先建立隔离目录内原子写入与同步、唯一写入者锁及外部可信恢复核验，故障注入验证写入前后中断及完整旧前缀回滚，不恢复任何旧授权；不能以模型测试替代真实内核身份、持久恢复或审计验收，J1-A 保持开放。


#### J1-A 私有目录恢复日志原子持久化候选（2026-12-13）

恢复日志内存模型为 [PR #59](https://github.com/bruceblink/ramag-platform/pull/59) 的候选切片，后续在其固定树上实现独立 [JournalStore](../crates/ramag-infra-system/src/summary/scope_recovery/store.rs)。仅接受可信祖先下既有、有效 UID 所有、权限 0700 的目录，拒绝最终符号链接并保留原目录 fd；以目录 inode 上非阻塞排他 flock 排除同一目录上的协作写入者。所有文件操作使用固定相对名称 `scope-journal.jsonl`、`scope-journal.next`，不接受请求指定的文件名。读取拒绝最终符号链接、非普通文件、非本 UID、非 0600、非单链接和不同设备文件；读入总量有界，正式记录要求规范编码。该约束不是抵御同 UID 恶意写入、祖先或目录替换的操作系统沙箱；调用者仍须验证目录身份。

初始化以排他创建 pending、完整快照写入、文件 sync_all、同目录 no-replace rename、目录 fsync 完成；追加使用模型副本，先核对当前已提交文件与上次快照字节一致、无 pending，再执行同样的原子替换。成功同步后才推进内存 revision/epoch；I/O 或磁盘状态异常阻断当前 writer，保留先前确认记录，不重试不确定的提交。检查接口同样受目录锁约束，只读取有界 committed/pending 字节，不自动修复、删除或提升 pending。存在 pending 时拒绝重新打开写入。进程退出释放协作锁不证明作用域回收。

恢复必须提供独立可信的完整规范历史前缀检查点，拒绝低于该锚点的完整前缀回滚及任何已锚定历史分歧；允许合法未锚定后缀作为待对账证据，不能发现该后缀自身的回滚或伪造。外部可信检查点的来源、身份、持久性和认证尚非本实现。重放后仍需新 recovery claim 才能记录非终态观察，进入 Unknown；不能恢复执行或以终态证明内核回收。

Sprite Linux stable 1.100.1：新增 8 项定向测试，库全量 205 passed、0 failed、1 ignored（固定子进程 helper，由父测试显式运行）；既有 `system_summary_process_boundary` 3/3，fmt、全目标严格 Clippy、源码尺寸、日志规范及 diff 检查通过。实际子进程验证锁竞争与退出释放；在创建 pending、写完、文件同步、rename、目录同步五个阶段显式退出（不运行 Rust 析构），前 3 个阶段保留旧 committed 与 pending 并拒绝继续写，后 2 个阶段观察到新 committed 且恢复须新 epoch。另在 rename 后注入错误验证不确认提交、不重试、保留旧内存检查点；验证已锚定前缀回滚、分歧、实时文件变化、权限、链接、非规范编码及超量拒绝。进程退出不等于断电或真实文件系统崩溃；未验证存储介质故障、文件系统语义差异、外部可信锚点原子更新和 pending 的独立对账处理。未装配 LocalSummarySession 或真实 Agent，不访问正常用户存储，不执行生产作用域操作。J1-A 保持开放。


#### J1-A 认证检查点与只读恢复对账候选（2026-12-13）

[PR #59](https://github.com/bruceblink/ramag-platform/pull/59) 的 [CI 49118822008](https://github.com/bruceblink/ramag-platform/actions/runs/49118822008) 四门禁通过，Rebase 合并为 `952479cca1e5009d76b6aae4fb406b7229039a00`，合并文件树一致。原子持久化切片 [PR #60](https://github.com/bruceblink/ramag-platform/pull/60) 的 [CI 49120817599](https://github.com/bruceblink/ramag-platform/actions/runs/49120817599) 四门禁通过，Rebase 合并为 `4fec1242ae4a53cd21606cadff28246da2edf209`，合并树一致。新增 [checkpoint.rs](../crates/ramag-infra-system/src/summary/scope_recovery/store/checkpoint.rs)，为可信本地调用者提供独立认证检查点候选；不把该接口注册为 capability。

固定信封为 8 字节魔数 RMGJCP01、4 字节大端历史长度、完整规范 JSON Lines 历史与 32 字节 HMAC-SHA-256；域分离字符串为 ramag.system.summary.checkpoint.v1 加 NUL，总上限 32812 字节。认证覆盖头部及历史，先有界检查再用库的恒定时间 MAC 验证，之后才解析历史及绑定调用者提供的完整 ScopeIdentity。使用已锁定的 hmac 0.12.1 与 sha2 0.10.9，不实现自制密码算法；仅新增 Linux 直接依赖边。密钥为外部借用 32 字节，拒绝全零，不生成、持久化或输出密钥。显式 seal_confirmed/advance_confirmed 是可信调用者对快照的确认决定，不从未锚定后缀自动签发；已认证字节本身不证明任何内核状态。

CheckpointStore 使用与日志不同 inode 的 0700 私有目录，独立非阻塞目录 flock；固定 scope-checkpoint.auth 与 scope-checkpoint.next 名称，沿用有界、安全文件读取与原子写入、文件/目录同步。推进须精确扩展原有规范历史，等值不写；磁盘不一致或 I/O 失败阻断当前实例，不自动重试；pending 阻止打开。恢复必须传入独立可信最小认证信封并核验当前记录包含其精确历史前缀，拒绝低于该下限的有效旧信封或分歧记录。仅不同目录 inode 不构成独立故障域或抵抗同 UID 恶意修改；外部可信下限自身的防回滚存储及认证密钥生命周期不是本模块实现。

JournalStore 增加 reopen_authenticated 与 assess_authenticated。后者在既有目录锁下对 committed 相对于认证历史分类（Missing、Invalid、BeforeCheckpoint、Diverged、MatchesCheckpoint、UnanchoredExtension），对 pending 分类（Absent、Invalid、NoComparableCommitted、NotSingleAppend、SingleUnconfirmedAppend）。仅当前 committed 已匹配或延伸锚点、pending 是精确单 revision 规范扩展时才报告未确认单追加；不据此承认实际事件，不自动提升、删除或恢复写入，不重启作用域。

Sprite Linux stable 1.100.1：新增 7 项定向测试，库全量 212 passed、0 failed、1 ignored（固定 helper 已被父测试显式执行），既有进程边界 3/3；严格 Clippy、Rustfmt、源码尺寸、日志规范与 diff 检查通过。覆盖篡改、错误密钥、错误身份、格式边界、有效旧信封回滚/分歧、独立存储、锁竞争、注入 rename 后及文件同步后错误、磁盘替换、只读 pending 分类且证据不变。未执行断电/介质故障、可信下限自身独立持久化、双目录原子协调、密钥管理、同 UID 攻击隔离或真实 Guardian 重启；未实现 pending 自动处置或生产授权/内核证明。J1-A 保持开放。


#### J1-A 日志与认证检查点顺序提交协调候选（2026-12-13）

认证检查点与只读对账 [PR #61](https://github.com/bruceblink/ramag-platform/pull/61) 的 [CI 49122506210](https://github.com/bruceblink/ramag-platform/actions/runs/49122506210) 四门禁通过，Rebase 合并为 `8cfef414dbd43ebc3828cb24b5c7e3b59e81b365`，文件树一致。顺序提交 [PR #62](https://github.com/bruceblink/ramag-platform/pull/62) 的 [CI 49124796707](https://github.com/bruceblink/ramag-platform/actions/runs/49124796707) 四门禁通过，Rebase 合并为 `95cbcc4988233c8bd525bf94c7f2fbba143c3a24`，合并树一致；#61 后置 CI 49124758130 四门禁通过。新增 [CoordinatedJournal](../crates/ramag-infra-system/src/summary/scope_recovery/store/checkpoint/coordination.rs)，消费并持有两个存储对象及原目录协作锁，不提供可绕过协调的可变存储引用。绑定前及每次提交前核对两个保留目录 fd 的设备号/inode 不同、作用域身份一致、已确认历史逐字节相等、正式文件与内存一致且无 pending；拒绝缺口、分歧及已阻断实例，不从不确定后缀自动签发认证。调用者负责独立确认事件、真实内核身份及外部可信历史下限。

显式 commit_confirmed 先在模型副本校验身份、owner epoch、revision 与状态转换；模型拒绝不改写文件。随后依次完成 JournalStore 原子持久化、对同一规范历史的 HMAC 认证及 CheckpointStore 原子持久化。仅两阶段成功才报告本次提交确认。任何观察到的存储失败永久阻断本协调器，不重试、不回滚磁盘、不删除 pending；last_confirmed 仅表示本实例最后共同确认的历史，不代表当前磁盘或内核状态。重新绑定要求当前两个正式文件精确一致，无未决文件；重放仍须新的 recovery claim，不能恢复旧执行权。此协议不提供两个独立文件间的原子事务、外部可信锚点同步或活内核回收证明。

Sprite Linux stable 1.100.1：新增 6 项定向测试，库全量 218 passed、0 failed、2 ignored（固定子进程夹具均由父测试显式执行），既有进程边界集成 3/3；全目标严格 Clippy、Rustfmt、源码尺寸、日志规范和 diff 检查通过。真实子进程分别在日志写完、日志目录同步、检查点文件同步、检查点重命名、检查点目录同步时退出（不执行 Rust 析构）；验证旧正式记录及 pending 保留、日志未锚定扩展拒绝绑定、检查点 pending 阻止恢复、正式历史一致时仍需新代次。另验证双锁持有、旧 epoch/revision 拒绝、检查点预检失败不写日志、日志同步失败不推进检查点、日志已同步但检查点失败不确认及不重试。仅覆盖测试文件系统上的进程中断，不代表断电或介质故障。可信最小历史独立防回滚保存、密钥获取与轮换、pending 明确处置、内核核验、真实 Guardian 重启与生产会话装配仍待实现。J1-A 保持开放。


#### J1-A 独立确认的检查点缺口修复候选（2026-12-13）

新增 [CheckpointRepair](../crates/ramag-infra-system/src/summary/scope_recovery/store/checkpoint/recovery.rs)，基于双存储提交协调器候选的固定树。此接口仅对已有正式日志与正式检查点执行可证实的前向修复，调用者必须在这两个可能陈旧的本地文件之外独立确认最新目标及可信历史下限；两者均通过既有 HMAC-SHA-256 信封验证及 ScopeIdentity 绑定，目标精确扩展或匹配下限。不得将从本地文件读取、认证成功的内容本身当成独立确认。不引入新的签发或密钥保存路径。

打开时同时取得两个原目录 fd 上的非阻塞排他锁，要求正式日志等于目标规范历史；正式检查点认证通过且只能等于目标或恰为目标的精确直接前驱（revision 只差一条）。任何日志 pending 都拒绝；检查点 pending 只有在前驱情形且与外部目标信封逐字节一致时才可进入修复。缺失正式检查点、错误身份、认证失败、目标落后/分歧/超前、超过单 revision 缺口及不匹配 pending 均拒绝，不改写原证据。

完成时在双锁下重查快照，使用经过文件类型及权限等校验的实际 fd 再核对精确字节并同步正式日志与目录。已匹配则同步正式检查点及目录；若正式检查点落后一条且无 pending，则用既有排他创建、完整写入、文件同步、同目录 rename、目录 fsync 安装外部已认证目标；若 pending 与目标完全一致，则先同步该确切文件，再 rename 至正式记录并同步目录。不生成新 MAC，不重写正式日志。任何执行失败令当次修复对象不可复用，需重新独立确认和检查；不自动重试、不回滚、不删除未知记录。完成仅表示两个本地文件获得一致性/同步确认，后续仍须新 recovery claim，不能获得旧授权或内核回收证明。

Sprite Linux stable 1.100.1：新增 8 项定向测试，库全量 226 passed、0 failed、3 ignored（固定子进程夹具均由父测试显式执行），既有真实进程边界集成 3/3；全目标严格 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过。验证双锁、外部确认的前向修复、完全匹配 pending 提升、已匹配重新同步、错误密钥与篡改拒绝、回滚及分歧/多 revision 拒绝、未知 pending 保留、打开后快照变化、注入 rename 后失败；实际子进程在新 pending 文件同步、既有 pending 文件同步、pending rename 后退出，重查保持日志字节不变，仅凭重新独立确认的目标完成修复，仍须新的恢复代次。测试采用独立构造的合成确认历史，不证明生产可信下限的获取或保存，不代表断电/介质故障，也不防御不遵守协作锁的同 UID 恶意并发。未完成不确定 pending 的保全与处置、生产密钥/独立防回滚存储、真实内核核验及 Guardian 重启闭环。J1-A 保持开放。


#### J1-A 未确认记录的独立认证证据保全候选（2026-12-13）

新增 [EvidenceCapture 与 RecoveryEvidence](../crates/ramag-infra-system/src/summary/scope_recovery/store/checkpoint/evidence.rs)，基于前向缺口修复候选的固定树。在可信祖先下的三个既有 0700 私有目录同时取得非阻塞排他 flock，核验保留 fd 的设备/inode 不重复；固定只读源为日志正式/待提交和检查点正式/待提交四个文件，沿用权限、普通文件、所有者、单链接及总量限制。原始字节不要求合法 JSON 或认证信封，以完整保留受损记录；拒绝超限或不安全文件，不读取其内容，不修改任何源文件。缺失和空文件独立表示。

证据版本 1：8 字节魔数 RMGEVD01，五个带 4 字节大端长度的字段，依序为调用者独立提供且经验证的最低检查点信封、四个原始源文件；可选缺失用 u32::MAX 表示，空文件长度为零；末尾为 32 字节 HMAC-SHA-256 标签，认证域 ramag.system.summary.recovery-evidence.v1 加 NUL。最大 164032 字节，按字段限制再解析；使用独立于检查点密钥的非全零 evidence 密钥，拒绝相同密钥。先验外层 MAC，再独立验最低检查点信封和完整 ScopeIdentity，严禁把此信封当作合法检查点、当前事实或授权；原始四个文件只表示观察字节。SHA-256 摘要供外部授权关联确切档案，不作为许可。证据可包含任意损坏数据，不输出或记日志；不加密，依赖私有目录访问限制。

写入前在三锁下重新核对全部源字节及档案状态，采用既有排他创建、完整写入、文件同步、同目录 no-replace rename、目录 fsync。每个独立档案目录只允许一次成功保全，固定 recovery-evidence.auth 和 recovery-evidence.next 文件名。未完成或既有档案拒绝覆盖，不自动重试；读档案时 pending 阻断，成功认证只证明历史快照内容。过程不提升、删除或重写任何源文件，不签发历史事件，不恢复旧授权。

Sprite Linux stable 1.100.1：新增 8 项定向测试，库全量 234 passed、0 failed、4 ignored（固定子进程夹具均由父测试显式执行），既有真实进程边界 3/3；全目标严格 Clippy、Rustfmt、源码尺寸、日志规范和 diff 检查通过。验证原始字节无损保存、缺失/空区别、认证域隔离、不同密钥、完整身份、篡改、格式/长度、文件权限/链接/上限、三锁/目录别名、写前源变化和档案不覆盖。实际子进程分别在档案文件同步、重命名、目录同步后退出，原四个源文件保持不变，旧日志 pending 继续阻断恢复；注入 I/O 失败也不自动重试或处置源。未证明断电、真实介质故障、同 UID 恶意并发、密钥管理和独立可信历史下限持久保存。证据保全不等于处置批准；后续须绑定独立授权与实际内核身份/资源回收证据，防止仅凭认证历史移除未确认记录或恢复旧执行权。J1-A 保持开放。


#### J1-A Linux 实际作用域身份与只读占用核验候选（2026-12-13）

前向缺口修复 [PR #63](https://github.com/bruceblink/ramag-platform/pull/63) 的 CI 49127359316 四门禁通过，Rebase 合并为 `ea0b8fd476093c25ff892f7cd76b6b8f7578fd8d`；证据保全 [PR #64](https://github.com/bruceblink/ramag-platform/pull/64) 的 CI 49128542789 四门禁通过，Rebase 合并为 `5ad766db8dc76491b3d161ce3dc96d3dba3d2277`，合并树均一致。后续新增 [ObservedScope](../crates/ramag-infra-system/src/summary/scope_recovery/kernel.rs)。不从请求或档案选择路径；可信本地 launcher/recovery owner 提供已打开目录 fd 与独立期待 ScopeIdentity。要求 cgroup v2 文件系统、目录类型和非零链接/ inode；用 statx MNT_ID 获取实际挂载 ID，缺失则拒绝；用固定可信 procfs boot_id、当前线程 cgroup namespace fd（NSFS）取得启动与命名空间身份。逻辑 scope ID、资源代次由调用者提供，不能由内核推导。核对实际 boot ID、namespace inode、mount ID、目录设备和 inode，绑定与每次观测前后均重新检查。新建可信作用域可捕获候选身份，但不得用此接口为恢复时的新目录补签旧身份。

固定相对名称 cgroup.events 与 cgroup.procs 只读、NOFOLLOW、NONBLOCK、CLOEXEC 打开，验证同 cgroup2 文件系统、设备、挂载及普通文件。events 总量限制 4096 字节，严格解析唯一 populated 值；procs 只读首字节判断是否有直接成员，不枚举 PID。两次 events 中间观察 procs，只有两次 populated=0 且无成员才返回 EmptyObserved，两次 populated=1 返回 Populated，其他返回 Inconsistent；格式、身份或读取失败拒绝。observe_evidence 要求认证档案内最低历史的完整逻辑及内核身份与当前绑定一致，返回证据 SHA-256 摘要及本次观测，不证明历史文件仍为当前状态，不产生授权。

Sprite Linux 6.12.119-fly、UID 1001 委派 cgroup v2：新增 4 项常规测试，库全量 238 passed / 5 ignored（4 个固定 helper 由父测试显式执行，1 个委派 cgroup 测试显式单独执行），既有真实进程边界 3/3。实际专项最终代码连续三轮通过：独立新建两个测试组，核验 5 个实际内核身份字段及不同目录拒绝；空组观测、固定自加入组子进程在途 populated、直接子进程实际 wait 后空组、删除后的保留 fd 拒绝；认证证据关联及逻辑 ID 不符拒绝，未遗留测试组。严格 Clippy、Rustfmt、源码尺寸、日志规范与 diff 检查通过。库本身不创建、迁移、终止、删除进程或 cgroup；只有显式隔离测试夹具执行上述操作。

观测非原子，不能证明之后仍为空、实际 wait/reap、无僵尸或双管道关闭，也不证明旧 mount ID/inode 不复用、可信 procfs 不被替换、同 UID 恶意并发隔离或 Guardian 持久恢复。禁止将 EmptyObserved、认证档案或其关联摘要作为未确认记录删除授权。后续优先完成实际跨 Guardian 退出的资源所有权/回收证据与外部授权，再确定 pending 处置；生产执行器、密钥及防回滚独立信任边界仍未验收，不关闭 J1-A。


#### J1-A 存活保管者下 Guardian 实际重启及提交缺口实验（2026-12-14）

作用域只读核验 [PR #65](https://github.com/bruceblink/ramag-platform/pull/65) 的 [CI 49185552400](https://github.com/bruceblink/ramag-platform/actions/runs/49185552400) 四门禁通过，Rebase 合并为 `448c2058399672c98dc6509f6425b579f6b5b836`，合并树一致。下一独立候选新增 [Guardian 重启夹具](../crates/ramag-infra-system/src/summary/scope_recovery/kernel/tests/guardian_restart.rs)，不装配生产 Worker，不增加生产能力。仅 Linux 测试启用已有 rustix net feature，未改变 Cargo.lock。固定 private socketpair 使用 SOCK_SEQPACKET 与 SCM_RIGHTS，消息最多 64 字节且至多两个 fd，严格匹配固定消息及 fd 数量，拒绝 MSG_TRUNC、MSG_CTRUNC、异常辅助类型及非 CLOEXEC 描述符；有界 poll，不建立监听服务。

独立存活 custodian 保留新建 cgroup fd、直接 worker 的 pidfd/Child 以及双输出流。worker 固定自加入组、有限生命周期。第一个 Guardian 通过私有通道接收同一原始 fd，核对实际组身份/占用，确认 pidfd 活跃但 waitid 返回 ECHILD；在协调存储提交 RecoveryClaimed 后，custodian 只终止自己创建的 Guardian 并实际 wait，确认 worker 仍在原组内存活。替代 Guardian 由 custodian 新建，接收保留 fd，按独立构造的可信最低历史重新绑定两存储，推进 owner epoch 1→2→3，旧 owner 拒绝；不使用日志数字 PID 重开句柄，不重启 worker。实际直接 worker 退出由 custodian 固定控制消息触发，只有其消费 wait，随后验证 pidfd ready、不可再次 wait、stdout/stderr EOF、作用域为空；经固定通道告知替代 Guardian，才记录回收观察，并与独立预期完整历史逐字节比较。最终移除已确认空组，旧 fd 观测拒绝。此为存活 custodian 的夹具证据，回收记录仍不是通用内核回收许可。

第二个场景在第一 Guardian 持双锁只完成日志持久同步后暂停，由 custodian 实际 SIGKILL。重新打开协调器拒绝 HistoriesDiffer；旧认证目标的修复拒绝。custodian 在故障前通过独立模型计算确定的 RecoveryClaimed 目标并观察固定同步握手和实际死亡，才将预先确认的目标提供给 CheckpointRepair；仅精确前向修复这一条 revision，不从磁盘未知后缀签发，不修改 worker，替代 Guardian 之后才能取得新代次。两个场景均不恢复旧 grant 或开放执行入口。

Sprite Linux 6.12.119-fly、UID 1001 委派 cgroup v2、Rust stable 1.100.1：最终代码两个实际场景各连续五轮，共 10/10，实际消费三种固定子进程退出共 30 次，无残留测试 cgroup；原实际作用域与证据关联专项复验 1/1。库全量 239 passed、0 failed、8 ignored（五个固定子进程 helper 由父测试显式执行，三个委派 cgroup 专项另行运行），既有真实进程边界集成 3/3；新增常规通道测试覆盖正确 fd 数量、错误消息/缺失/额外描述符、超长/截断拒绝及后续正常包。严格 Clippy、Rustfmt、源码尺寸、日志规范和 diff 检查通过。

不证明 custodian 自身故障或所有 owner 同时退出后的资源所有权，不证明跨机器重启、防止 mount/inode 复用、任意进程树、生产 IPC 对端认证、独立密钥及可信历史下限持久保存、断电或未知 pending 的处置。测试密钥和可信最低历史仅为本地合成夹具；pidfd 可转移观测能力不等于转移父子进程 wait 权。下一步明确句柄丢失后的失败关闭与实际保管者生命周期，不能把认证档案、空组观测或固定消息当作真实生产授权。不关闭 J1-A。


#### J1-A 待回收记录后的 Guardian 异常退出与缺口恢复（2026-12-15）

Ramag [PR #81](https://github.com/bruceblink/ramag-platform/pull/81) 的 [CI 49313865120](https://github.com/bruceblink/ramag-platform/actions/runs/49313865120) 四门禁全部通过，Rebase 合并为 `43bb504a1c8db4eedabf313c3eaf5371319fbb9e`，实际合并树 `579b80619d3cef11febc6010a098f3dca99a5eb1` 与受测本地候选一致；[main CI 49455709599](https://github.com/bruceblink/ramag-platform/actions/runs/49455709599) Source/Windows/macOS 通过，[Linux 作业 152240330253](https://github.com/bruceblink/ramag-platform/actions/runs/49455709599/job/152240330253) 在既有撤销并发集成测试返回 Busy 而预期 Denied 时失败；不将该后置门禁记为通过。PAP [PR #76](https://github.com/bruceblink/personal-agent-platform/pull/76) 已合并为 `db8389bd4706b727a64fba157bc70a243f32a387`，完整提交补丁一致；[main Rust CI 49423742068](https://github.com/bruceblink/personal-agent-platform/actions/runs/49423742068) 五项通过，[特权作业](https://github.com/bruceblink/personal-agent-platform/actions/runs/49423742068/job/152130569211) 实际出现 PAP_SYNTHETIC_REJECTION_REAP=PASS，含错误 inode 拒绝、直接子进程实际回收、输出排空和正向自然退出。两个已合并远端分支均已不存在。本独立候选已无冲突 Rebase 到上述 Ramag 合并主线，前次整合预检树与 Rebase 后更新记录前的树一致。

沿用真实委派 cgroup v2、独立存活 custodian 与既有私有 SCM_RIGHTS 夹具，增加两个测试：第一 Guardian 实际提交 RecoveryClaimed 并在确认作用域仍 populated、原 worker pidfd 活跃后提交 ReapPending；另一场景在同一持锁实例完成 claim 的双存储提交，随后仅同步待回收日志、不推进 checkpoint。两种场景都由独占测试父进程实际终止自己创建的 Guardian 并回收，原 worker 仍存活。日志缺口禁止直接 attach，拒绝旧确认目标；只允许使用故障前独立构造的精确目标进行现有前向修复。回读精确历史必须为 PendingReap / ReconcileOutstanding，重放后未重新 claim 时拒绝追加 ReclamationObserved。替代 Guardian 接收原 fd、推进 owner epoch 并拒绝旧 owner；仅由原 custodian 实际消费直接 worker 退出、确认双流 EOF 和空作用域并通过固定通道报告后，才由替代 Guardian 记录夹具回收观察。独立预期模型从 Prepared 开始生成各阶段精确检查点，不从未知磁盘后缀签名。保留原 RecoveryClaimed 完整提交与日志缺口两种测试。

Sprite Linux / Rust stable 1.100.1 整合复验：真实 Guardian 重启四种专项连续五轮共 20/20（含两个新增待回收场景共 10/10）；PR #81 的 GuardedRecovery 待回收专项独立五轮 5/5（15 个时序子场景）；常规库 250 passed / 0 failed / 27 ignored；进程边界集成 4/4；严格 Clippy、Rustfmt、源码尺寸、日志、diff 检查通过，无残留专项 cgroup，Cargo.lock 不变。测试 oracle 使用独立内存模型，不跳过重放 claim 约束。本候选只增加既有存储原语和固定夹具的组合回归，GuardedRecovery 专项与 Guardian 重启夹具分别验证，不证明二者已在生产运行时端到端装配，也不证明生产 custodian/Guardian、持续保管、完整进程树、所有 owner 同时退出或真实重启后的可信恢复；不扩大生产权限、不开放真实 Worker、不关闭 J1-A/S4-B。

PR #82 独立测试修复：既有非阻塞授权检查使用 lease.try_lock，撤销持锁时允许返回 Busy，释放后已撤销 grant 返回 Denied；两者均须失败关闭。原并发撤销集成测试仅允许这两种错误，并保持真实 wait / ECHILD 后置观察，新增无保留 Owner 断言，撤销线程完成后仍强制 Denied。新增持实际 lease 锁的固定活直接子进程专项（确定性 Busy、实际回收、撤销完成后拒绝），以及无并发竞争的已撤销许可移交活子进程专项（确定性 Denied、实际回收、拒绝旧 grant）。绝不接受成功结果、其他错误或未确认回收。Sprite 三项撤销回归各 50 轮共 150/150，组合 cgroup 专项复验 25/25；只改变测试与验收记录，生产授权、收集器、清理预算、CI 配置及 Cargo.lock 不变。新提交必须完成全部 CI，随后回读新主线；不以原 PR CI 通过替代该异常修复。


#### J1-A Guardian 与 GuardedRecovery 组合恢复（2026-12-15）

[PR #82](https://github.com/bruceblink/ramag-platform/pull/82) 修复后 [CI 49457802883](https://github.com/bruceblink/ramag-platform/actions/runs/49457802883) 四项通过，Rebase 合并提交 `b391c44a916bd9af3d7b736fc4f6667ad176ef00`，合并后的实际文件树 `18d3590b0cdd54874b02ee056805d849948d632c` 与受测候选完全一致，远端分支已清理。[主线 CI 49462619518](https://github.com/bruceblink/ramag-platform/actions/runs/49462619518) 在本候选形成时仍执行。PR #82 已包含主线 Busy/Denied 竞争回归修复，不能把旧 main CI 的 Linux 失败视作通过；必须回读新 main CI。

新增 `guardian_restart/guarded.rs` 五个显式委派 cgroup v2 专项。独立存活 custodian 保留原 cgroup 目录 fd、直接 worker pidfd、自身 pidfd、同一原静默 UnixStream 读端与唯一对端。两个相继 Guardian 均由 custodian 明确创建，使用同一私有 SOCK_SEQPACKET 通道中的两个精确两 fd 的 SCM_RIGHTS 消息移交原始描述符，所有收到 fd 均 CLOEXEC，静默对端从不转移、不重建，握手不污染 lifeline。首次 Guardian 通过 GuardedRecovery 确认 claim 与待回收观察后，由 custodian 实际 SIGKILL 并 wait；始终只使用测试自己创建的子进程与句柄。替代 Guardian 重放经过独立预期模型鉴别的共同历史，仍需 claim，不能由历史 pending 直接取得新观察或回收权限。

1. **确认 pending 后重启：** 首次 Guardian 调用 GuardedRecovery::attach、claim、record_reap_pending，得到 epoch 2/revision 4；未 claim、重复 claim 及重复 pending 观察拒绝。替代者使用同一原始句柄 claim epoch 3，再确认新的 populated 观察 revision 6。
2. **日志缺口精确修复后重启：** 保留原直接存储故障注入，只同步日志不确认 checkpoint，首次 Guardian 实际终止；拒绝不一致 attach 与旧目标，使用故障前独立计算的精确历史完成前向修复，再由替代 Guardian 实际通过 GuardedRecovery 取得新 epoch 和 pending。此场景不宣称首次故障由 GuardedRecovery 公共 API 产生。
3. **替代者绑定前保管失效：** 关闭唯一静默对端，即使双存储完全一致，原 reader 与原 pidfd 仍在也不得 bind，准确保留首次 pending 历史。
4. **替代者 claim 后保管失效：** claim 成功的控制握手后关闭唯一对端，下一次 record_reap_pending 返回 LifelineUnavailable，随后观察/追加 Unavailable；保留已确认的新 claim，不补写 pending。
5. **旧代次 claim 拒绝：** 替代者持有正确原句柄却提交旧 epoch/revision，返回 StaleOwner；用正确代次重试和后续观察均 Unavailable，持久历史不变。

所有场景在 Guardian 操作及失效后仍核验 worker 实际存活；只有原 custodian 独占实际 wait、双流 EOF 与空作用域。Guardian 对原 worker pidfd 的非消费 wait 始终 ECHILD；不隐式发信号或回收其他 owner。即使真实退出、空组与固定报告已确认，GuardedRecovery 不提供 ReclamationObserved 写入；重新打开精确持久历史仍要求 ReconcileOutstanding，未重新 claim 的完成事件拒绝写入。成功与失效路径均检查预期 epoch/revision/历史及状态，不签名未知恢复数据。将既有修复与固定工作进程启动/实耗 wait 辅助代码共用，原四种未加 GuardedRecovery 的专项保持验证。

Sprite Linux Rust stable 1.100.1：普通库 250 passed / 0 failed / 32 ignored；进程边界集成 4/4；真实九种 Guardian 回归五轮 45/45（新增五种 25/25、已有四种 20/20），既有 GuardedRecovery 待回收专项五轮 5/5（15 个子场景），既有真实 custodian 退出专项 1/1（3 个子场景），无残留专项 cgroup；Rustfmt、严格全目标 Clippy、源码尺寸、日志、diff 检查通过，无 Cargo.lock 变更。仅固定测试与验收文档，不新增生产调用、回收、信号或授权接口。此证据依赖可信测试 bootstrap、亲缘关系、独立存活 custodian 与其保留原句柄、合成密钥及独立预期历史；不证明生产可信安装/IPC、持续保管、任意进程树回收、所有 owner 同时退出或冷启动历史可信恢复，不证明 GuardedRecovery 所有双存储故障点已在真实跨进程重启组合中覆盖。保持 J1-A / S4-B 开放，真实 Worker 与 J1-B / J3 / J4 不提前启用。


#### J1-A 跨进程持久化中断与保管失效（2026-12-15）

[PR #82 主线 CI 49462619518](https://github.com/bruceblink/ramag-platform/actions/runs/49462619518) 四项全部成功，既有 Linux 撤销并发测试失败已由修复后的合并提交复验。当前 [PR #83](https://github.com/bruceblink/ramag-platform/pull/83) 固定 head `523a87b809f8e6ad75d58ab3a56a53ff71a56a08` 的 [CI 49463616860](https://github.com/bruceblink/ramag-platform/actions/runs/49463616860) 四项成功，Rebase 合并为 `f085224d700024322e223405c99fcde7b5ebcd24`，合并树 `e83b6efeb4a628600f6c46dc330a25485759c429` 与受测候选完全一致，远端分支已清理。以下本地独立组合验证已对齐合并主线，测试代码及 Cargo.lock 与受测预检树完全一致。

新增固定 `guardian_restart/guarded/fault.rs` 八个真实跨进程专项。沿用同一原 custodian、原四个描述符、唯一静默对端及严格控制消息，分别对 RecoveryClaimed 和 ReapPending 的两个持久化边界施加可确定观测的故障：

- **双存储已确认写入、最终 custody 复核前**：仅通过 cfg(test) 包装调用原 claim_with/record_reap_pending_with 已有提交后回调，在 Guardian 进程内部发出 durable（非 ack）标记并阻塞于独立私有包通道。分别关闭唯一对端后直接实际 SIGKILL、关闭对端后恢复最终复核并确认 LifelineUnavailable 和实例永久 Unavailable 后实际 SIGKILL、保持原 lifeline 对端且直接实际 SIGKILL 作正向对照。两类事件各三种，共六种场景。实际回读独立预计算的精确历史：失效场景无恢复新 claim/pending；原保管存活才允许替代 Guardian 重新 claim 新 epoch 并确认新的 populated 观察。
- **日志目录 fsync 完成、checkpoint 尚未推进**：新增仅 cfg(test) 的协调器实例局部一次性钩子，调用已存在的 commit_with 阶段回调，在真实 JournalStore 的 DirectorySynced 阶段发出 journal-only durable 标记并阻塞。首次 Guardian 直接调用正常 GuardedRecovery::claim 或 record_reap_pending，在标记后关闭原 lifeline 唯一对端并实际 SIGKILL。两个真实场景分别核对旧 anchor 和完整新 journal，拒绝 HistoriesDiffer 和旧修复目标；仅凭测试 custodian 事先独立计算、明确批准的精确目标完成前向修复。修复是历史维护，不恢复保管，替代 Guardian 持原句柄仍因 LifelineUnavailable 拒绝 bind。钩子只存在测试构建，也不会在超时/异常时继续成功提交。既有 #83 的直接存储故障注入场景继续保留。

所有八种情况均验证原 worker 在 Guardian 崩溃、保管失效、修复及替代者结果之后仍实际存活；原 custodian 独占真实 wait、双流 EOF、空作用域。重新打开鉴别历史记录仍为 ReconcileOutstanding，未重新 claim 的 ReclamationObserved 被拒绝，实际空组、先前 durable 标记及独立回收报告均不生成授权。保管失效在本切片特指唯一原静默对端关闭：原 custodian 本身持续存活并保留其直接 child 所有权；不等同于全部所有者消失或完整进程树回收。

Sprite Linux Rust stable 1.100.1：预检库 250 passed / 0 failed / 40 ignored；进程边界集成 4/4；真实非 root 委派 cgroup v2 中十七种 Guardian 回归五轮 85/85，其中新增八种 40/40、既有九种 45/45，既有 GuardedRecovery 待回收观察五轮 5/5（15 个子场景），既有真实 custodian 退出专项 1/1（3 个子场景），无残留 cgroup；Rustfmt、严格全目标 Clippy、源码尺寸、日志和 diff 检查通过，Cargo.lock 不变。实际 fsync 成功和进程 SIGKILL 并不等同于断电、存储设备掉电持久性、全系统重启或冷启动恢复；尚未覆盖双存储的全部中间故障点、全部 owner 同时退出、生产可信安装/IPC、持续保管、任意进程树。本候选独立 PR 的远端门禁及合并树验收仍待完成。J1-A / S4-B 保持开放，真实 Worker 与 J1-B / J3 / J4 不提前启用。

#### J1-A Guardian 与 custodian 双进程失效组合（2026-12-15）

基于 [PR #84](https://github.com/bruceblink/ramag-platform/pull/84) 的精确候选树 `3e55b95a01c835112d91af9b1e29a02f4cfa07d7` 完成本地预检；四项 CI 已全部通过，Rebase 合并为 `5ea3371349f3b321727742a5529f740c70d0438c`，合并文件树一致，远端分支已删除。本候选测试代码及 Cargo.lock 与预检树一致，已对齐主线，仍需自身独立 PR 远端验收。新增 `guardian_restart/guarded/owner_loss.rs`，复用已验证的真实持久化暂停点。

- 仅独立 fixture runner 设置 subreaper，不接收 worker pidfd、原静默 lifeline 任一端或 worker 管道。原 custodian 作为独立进程启动固定有限时间 worker，保有其 Child 和 pidfd、原 scope fd、自己的 pidfd、独占的 lifeline 对端，并将原观测描述符移交首次 Guardian。
- 对 RecoveryClaimed 和 ReapPending 分别等待双存储 durable 或 journal 目录 fsync 后、checkpoint 推进前的真实内部标记。custodian 对自己创建的 Guardian 实际 SIGKILL 并 wait，确认 worker 仍活跃后只向 runner 发送无 fd 的固定控制标记。runner 实际 SIGKILL 自己创建的 custodian 并 wait，再确认 scope populated；两原进程现均退出。
- 对日志缺口复用原修复实验，拒绝 attach 与旧目标，仅使用事前独立生成的精确目标完成显式前向修复。无缺口场景回读精确历史。新的独立替代进程只接收 scope 观测 fd，不重建原 pidfd 或 lifeline；传入无关 socket 仍因 MissingHandle 拒绝。验证 populated 阶段及测试 worker 退出后的 empty 阶段均不生成新 claim 或 ReclamationObserved，持久化历史完整不变，ReconcileOutstanding 保留。
- 固定 worker 在私有测试释放文件出现时退出，并有有限超时，stdin/stdout/stderr 均为 null。原 worker 的 wait 由独立 runner 以实际收养关系执行业务之外的清理，不从历史 PID 推导、未向 worker 发信号、不证明原双流 EOF；不会把测试清理作为可恢复保管的依据。空 scope 后删除隔离测试组。

Sprite Linux Rust stable 1.100.1：常规库 250 passed / 0 failed / 45 ignored，进程集成 4/4；两种新增专项各覆盖两个持久化子场景，五轮 10/10 专项、20/20 场景（首轮另有 4/4），原十七种 Guardian 真实专项五轮 85/85；既有真实 custodian 退出 1/1（3 子场景），无残留隔离 cgroup。Rustfmt、全目标严格 Clippy、源码尺寸、日志、diff 通过。Cargo.lock 不变。测试环境首次重复挂载 cgroup2 失败，改用私有 mount/cgroup namespace 中对新建委派组的 bind mount 后成功，未放宽非 root 隔离要求。

边界：确定性顺序为 Guardian 先退出、custodian 后退出，不证明反向顺序或真正同时失效；保留 runner 的观测能力和测试专用清理通道，不宣称完整生产冷启动、全部系统进程失效、真实掉电、任意进程树回收或生产 IPC/授权。J1-A / S4-B 仍开放，禁止提前进入 J1-B / J3 / J4。

#### J1-A custodian 先退出与 Guardian 后续故障（2026-12-15）

基于 [PR #85](https://github.com/bruceblink/ramag-platform/pull/85) 精确本地候选树 `ca8469c2edf86afb5893d0ef7bfe18eb0d25b72a` 完成独立预检；四项 CI 已全部通过，Rebase 合并为 `1847bf616118f42397d90f29e44f2bd49337e009`，文件树一致，远端分支已删除。此候选已对齐主线，测试代码及 Cargo.lock 与预检树一致，仍需独立 PR 远端验收。

- 新增 `guardian_restart/guarded/owner_loss/reverse.rs`。独立 subreaper runner 分别直接创建原 custodian 与原 Guardian，保留自身的控制通道，但不接收原 worker pidfd、原 custodian pidfd 或原 lifeline。runner 只向 custodian 发送 Guardian 的私有控制端点。custodian 使用原有两条严格有界 SCM_RIGHTS 包直接向 Guardian 移交原四个描述符，随后关闭临时控制端点副本；唯一静默对端仍仅由 custodian 保留。
- RecoveryClaimed 与 ReapPending 分别在实际双存储 durable、journal-only fsync 两种中间边界暂停。runner 确认真实标记后 SIGKILL 并 wait 原 custodian，确认 worker 仍 populated；原 Guardian 控制通道仍独立存活且无成功响应，再实际 SIGKILL 并 wait Guardian。四个场景。
- 两种双存储 durable 确认前场景另执行实际 custodian 死亡后的最终保管复核；Guardian 必须返回 CustodianExited（区别于仅静默对端关闭的 LifelineUnavailable），后续 observe、claim、record_reap_pending 均为 Unavailable，不返回成功确认，随后 runner 终止并 wait Guardian。两个场景。
- 复用原双失效后的独立历史计算、日志缺口 attach/旧修复目标拒绝及精确前向修复，fresh replacement 只持有原 scope 观测 fd。实际 worker 仍 populated 和随后测试清理后的 empty 均拒绝缺失保管，历史精确不变，保持 ReconcileOutstanding，不能凭空组生成 ReclamationObserved。subreaper 实际收养 wait 仅用于孤立固定测试 worker，不构成生产保管或回收证据。

Sprite Linux Rust stable 1.100.1：常规系统库 250 passed / 0 failed / 48 ignored、进程集成 4/4；新增三专项各含两子场景五轮 15/15 即 30/30 子场景，原双失效两专项五轮 10/10 即 20/20 子场景，原十七种 Guardian 回归五轮 85/85，既有实际 custodian 退出 1/1（3 子场景）；另首轮新增 6/6、原双失效 4/4。非 root 隔离 cgroup v2 无残留；严格全目标 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。

此处覆盖两种确定性进程死亡顺序及部分确认前交错，不证明同一瞬间死亡、全部存储中间故障点、生产 IPC 身份与授权、真实设备掉电、整机重启及冷启动、完整进程树回收或原 worker 双流 EOF。仅测试与文档，J1-A / S4-B 保持开放，不提前进入 J1-B / J3 / J4。

#### J1-A 双进程并发故障与持久化中断（2026-12-15）

基于 [PR #86](https://github.com/bruceblink/ramag-platform/pull/86) 精确本地树 `cbcb5929f956c5681f260ea7df507532d3e88ef8` 完成独立预检；四项 CI 已全部通过，Rebase 合并为 `8530c581d15b57a06075c375516922710bfb1ba6`，合并树一致，远端分支已删除。此候选测试代码及 Cargo.lock 与受测预检树一致，已对齐主线，仍需独立 PR 远端验收。

- 新增 `guardian_restart/guarded/owner_loss/concurrent.rs`，沿用直达 Guardian 的原四描述符移交和独立 subreaper runner。两条真实信号线程在同一屏障会合后分别对自己创建的原 Guardian、原 custodian 调用 SIGKILL；若第二线程创建失败，释放第一线程并使场景失败，不阻塞屏障。未等待任一进程退出即完成两个 signal 调用，再分别核验两次实际 SIGKILL wait。Guardian 控制通道 EOF 且没有任何新增确认，原 worker 仍 populated。runner 未接收原 worker/custody 句柄。
- 对 RecoveryClaimed 与 ReapPending 分别覆盖三个真实持久化暂停点：双存储 durable 后、调用者确认前；真实 Journal 目录 fsync 后、checkpoint 尚未推进；真实认证 checkpoint pending 文件 fsync 后、rename 前。最后一个边界通过现有协调器 anchor_phase 回调实现 cfg(test) 实例局部单次 hook，正式构建不包含 hook，正式提交行为不变。
- checkpoint pending 场景同时核验新 journal 与原先独立预计算的 target 字节一致，旧正式 anchor 和精确 pending 记录均仍在；普通 CheckpointStore::reopen 拒绝 PendingWrite，旧目标的 CheckpointRepair::open 拒绝 JournalDoesNotMatchTarget，拒绝后两 anchor 文件保持不变。仅由事前独立批准的精确 target 执行窄修复，得到 CompletedConfirmedPendingCheckpoint，重新打开的历史精确一致、pending 文件消失。日志缺口场景复用 HistoriesDiffer 与 InstalledConfirmedCheckpoint 验证。
- 两个原进程退出后，独立替代进程在 populated 与测试 worker 退出后的 empty 阶段均只持 scope 观测 fd，拒绝缺失保管；无新 claim 或 ReclamationObserved，保持 ReconcileOutstanding。测试收养 wait 只清理固定 worker，不形成授权。

Sprite Linux Rust stable 1.100.1：250 passed / 0 failed / 51 ignored，进程集成 4/4；新增并发三专项五轮 15/15 即 30/30 场景，既有反向三专项五轮 15/15 即 30/30、正向两专项五轮 10/10 即 20/20、原十七种 Guardian 五轮 85/85、原实际 custodian 退出 1/1（3 子场景）；另首轮新增 6/6、反向 6/6、正向 4/4。非 root 隔离 cgroup v2 无残留；严格全目标 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。

边界：并发注入不声称两进程死亡时间完全相同或覆盖所有调度交错；Guardian 处于受控暂停点，尚未验证解除暂停与并发故障之间所有竞态、journal 临时文件中断、设备掉电、整机重启、生产可信 IPC/授权、完整进程树回收或双流 EOF。仅测试与文档，J1-A/S4-B 仍开放，不提前开始 J1-B/J3/J4。

#### J1-A Journal 临时记录与双进程并发失效（2026-12-15）

基于 [PR #87](https://github.com/bruceblink/ramag-platform/pull/87) 精确候选树 `6e8d7549d0f459538f937c87e874c302d024b597` 四项 CI 均成功，Rebase 合并为 `c053ffc8694336cc2ffbc5d00dbfcf830063b21a`，合并树一致、远端分支已清理；本切片已对齐合并主线，须独立通过 CI。

- 新增 `guardian_restart/guarded/owner_loss/journal_pending.rs`，对 RecoveryClaimed 和 ReapPending 分别在真实 Journal append 的 Created、Written、FileSynced 暂停点注入双进程并发终止，共六场景。三个点都在 rename 前。仅 cfg(test) 的协调器实例局部单次 hook 选择实际 persist 阶段，不改变正式构建提交行为。
- 沿用原四描述符直接移交以及双线程屏障 SIGKILL；两个调用完成前不 wait 任一，分别实际等待两原进程退出，Guardian 控制通道 EOF 且无新增确认，原 worker 仍 populated。runner 未得到原 worker/custody 句柄。
- 独立预计算 old/target 历史并核对：正式 Journal 内容等于旧锚历史、正式认证 anchor 精确不变、pending anchor 不存在；Created 时临时 Journal 为空且 PendingRelation::Invalid；Written/FileSynced 时临时内容与独立目标完全一致，PendingRelation::SingleUnconfirmedAppend；三种场景 committed 均 MatchesCheckpoint。
- 普通可写 JournalStore::reopen_authenticated 使用旧锚或独立下一目标均被 PendingWrite 拒绝；CheckpointRepair::open 使用旧目标或独立下一目标均被 UnexpectedJournalPending 拒绝，即使完整临时字节已 file-sync，也不能当作已提交事件提升。没有自动删除、签名、提升、回滚或处置 pending 的路径。只读取并验证原字节，独立目标仅是测试期望，不是批准 pending promotion。
- 新独立替代进程在原 worker populated 和收养 wait 后 empty 两阶段都只接收一个 scope 观测 fd，拒绝缺失保管；重复核对全部磁盘证据、旧历史 ReconcileOutstanding、未 claim 的 ReclamationObserved 拒绝。原 worker 由 dedicated test subreaper 实际收养 wait，仅清理测试资源。

Sprite Linux Rust stable 1.100.1：250 passed / 0 failed / 54 ignored，进程集成 4/4；新增三专项五轮 15/15 即 30/30 场景，原并发三专项五轮 15/15 即 30/30、反向三专项 15/15 即 30/30、正向两专项 10/10 即 20/20、原十七种 Guardian 五轮 85/85、原实际 custodian 退出 1/1（3 子场景）；首轮新增另 6/6，原并发/反向各 6/6、正向 4/4。隔离 cgroup 无残留；严格全目标 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。

边界：Written 后可见完整字节不是掉电持久性，FileSynced 不证明未 rename 的目录项持久性；仅受控真实进程崩溃并保留磁盘证据，尚未验证两存储 rename 到目录 fsync 之间的并发故障、设备掉电、整机重启、生产认证 IPC 与可信安装、完整进程树回收或全部交错。没有引入 Journal pending 清理/提升 API；J1-A/S4-B 保持开放，不提前进入 J1-B/J3/J4。

#### J1-A 重命名后目录同步前组合故障（2026-12-15）

[PR #87](https://github.com/bruceblink/ramag-platform/pull/87) 四项 CI 通过、Rebase 合并为 `c053ffc8694336cc2ffbc5d00dbfcf830063b21a`，合并树一致、分支已清理。[主线 CI 49486951785](https://github.com/bruceblink/ramag-platform/actions/runs/49486951785) 四项均成功。基于 [PR #88](https://github.com/bruceblink/ramag-platform/pull/88) 精确候选树 `1a2c18edd8fa09479e8473f6c58258c17bf18178` 的 [CI 49487142033](https://github.com/bruceblink/ramag-platform/actions/runs/49487142033) 四项均成功，Rebase 合并为 `05f7240732d56ed6ad1a3c2139d5183c97f3d277`，合并树一致、远端分支已清理；本切片已对齐合并主线，须独立通过 CI。

- 新增 `guardian_restart/guarded/owner_loss/rename.rs` 两专项，对 RecoveryClaimed、ReapPending 各覆盖真实 Journal、认证 Checkpoint 两类 Renamed（rename 完成、目录 fsync 前）阶段，共四场景。仅 cfg(test) 实例局部单次 hook，沿用真实 GuardedRecovery 路径和原四描述符直接移交。
- 双线程屏障并发 SIGKILL 原 Guardian 与 custodian，两个调用均完成前不消费任一退出，实际等待两进程退出，控制通道 EOF 且无新增确认，固定原 worker 仍 populated。
- 两个阶段的新正式 Journal 均等于独立预计算目标，Journal/Checkpoint 均无 pending。Journal rename 时旧正式 anchor 精确不变，新 journal 与旧 anchor 不可组成协调器（HistoriesDiffer）；Checkpoint rename 时两者均为新目标，仅凭读取不能证明目录 fsync。旧目标修复均 JournalDoesNotMatchTarget，原字节不变。
- 只用事前独立批准的目标执行 CheckpointRepair：Journal rename 时重新同步准确 journal 与目录，安装认证 checkpoint，返回 InstalledConfirmedCheckpoint；Checkpoint rename 时对已匹配文件与目录重新同步，返回 AlreadyMatched。历史修复不重新建立保管关系，不自动签名本地读出的数据。
- 新替代者在 populated 与收养 wait 后 empty 两阶段仅持 scope 观测 fd，MissingHandle 拒绝；精确历史仍 ReconcileOutstanding，未 claim 的 ReclamationObserved 拒绝。收养 wait 仅测试清理，无残留隔离组。

Sprite Linux Rust stable 1.100.1：250 passed / 0 failed / 56 ignored，进程集成 4/4；新增两专项五轮 10/10 即 20/20 场景，原 Journal pending 30/30、原并发 30/30、反向 30/30、正向 20/20、原十七种 Guardian 85/85、原实际 custodian 退出 1/1（3 子场景），首轮新增另 4/4；非 root 隔离 cgroup 无残留。严格全目标 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。

边界：仅受控进程崩溃，不声称物理掉电持久性、冷启动、真正同一时刻死亡或所有交错。尚需验证认证 Checkpoint Created/Written 并发中断、可信生产启动和授权、整树回收、双流 EOF；无生产 API 变化。J1-A/S4-B 保持开放，不进入 J1-B/J3/J4。

#### J1-A 认证 Checkpoint 临时文件早期故障（2026-12-15）

[PR #88](https://github.com/bruceblink/ramag-platform/pull/88) 四项 CI 通过、Rebase 合并为 `05f7240732d56ed6ad1a3c2139d5183c97f3d277`，合并树一致、分支已清理。[主线 CI 49489513509](https://github.com/bruceblink/ramag-platform/actions/runs/49489513509) 四项均成功。基于 [PR #89](https://github.com/bruceblink/ramag-platform/pull/89) 精确候选树 `1132c91493c28454a23bfb6a3fb1a0b5875ccd47` 的 [CI 49489702937](https://github.com/bruceblink/ramag-platform/actions/runs/49489702937) 四项均成功，Rebase 合并为 `64abd9d663e9a0986f00eea7dfb3f717683ff132`，合并树一致、远端分支已清理；本切片已对齐合并主线，须独立通过 CI。

- 新增 `guardian_restart/guarded/owner_loss/anchor_early.rs` 两专项，对 RecoveryClaimed 与 ReapPending 分别在认证 Checkpoint 真实 Created、Written 后、文件 fsync 前暂停，共四场景；Journal 已成功目录同步。仅 cfg(test) 单次实例 hook，双线程屏障并发 SIGKILL 原 Guardian/custodian，实际等待各自退出、控制 EOF 无新增确认，原 worker populated。
- 两阶段正式 Journal 精确匹配独立预计算目标、Journal 无 pending、旧正式 anchor 字节不变。Created 时 pending 文件存在但为空，旧锚下 Journal 分类 UnanchoredExtension，普通 Checkpoint reopen 使用旧锚或新目标均 PendingWrite；旧目标修复 JournalDoesNotMatchTarget，精确目标修复 UnexpectedAnchorPending，保持三份原始文件，不清理、不覆盖空证据。
- Written 时完整认证 pending 必须逐字节匹配事前独立批准目标，普通 reopen 和旧目标修复拒绝，仅独立批准的精确目标调用 CheckpointRepair 重新同步并完成 pending rename，返回 CompletedConfirmedPendingCheckpoint。可读字节不证明原 writer 完成 fsync。
- 新增测试专用 `pending_evidence.rs` 统一分流 Journal pending 与空 Checkpoint 证据。替代进程 populated/empty 两阶段仅获 scope 观测 fd，MissingHandle 拒绝；未修复空 Checkpoint 时重复核验全部原字节、旧/目标历史 ReconcileOutstanding，并拒绝没有新 claim 的 ReclamationObserved；已修复完整 Checkpoint 时仍缺失保管，不允许继承原执行权。实际收养 wait 仅测试清理。

Sprite Linux Rust stable 1.100.1：250 passed / 0 failed / 58 ignored，进程集成 4/4；新增两专项五轮 10/10 即 20/20 场景，原 rename 20/20、Journal pending 30/30、并发 30/30、反向 30/30、正向 20/20、原十七种 Guardian 85/85、原实际 custodian 退出 1/1（3 子场景），首轮新增另 4/4；非 root 隔离 cgroup 无残留。严格全目标 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。

边界：受控实际进程崩溃，不证明物理掉电持久性、冷启动、全部交错或生产启动可信链。下一步验证 CheckpointRepair 自身再次中断与原保管失效组合，继续核查生产 IPC/授权、整树回收及双流 EOF。未引入生产接口或自动证据处置；J1-A/S4-B 保持开放，不启动 J1-B/J3/J4。

#### J1-A CheckpointRepair 再次中断与原保管失效（2026-12-15）

[PR #89](https://github.com/bruceblink/ramag-platform/pull/89) 四项 CI 成功、Rebase 合并为 `64abd9d663e9a0986f00eea7dfb3f717683ff132`，合并树一致、远端分支已清理。[主线 CI 49493279792](https://github.com/bruceblink/ramag-platform/actions/runs/49493279792) Source/Linux/Windows 成功、macOS 已取消。[PR #90](https://github.com/bruceblink/ramag-platform/pull/90) 精确受测树 `e005bfb190a266b3c5bc46be594e4c2952df63e9` 的 [CI 49493473851](https://github.com/bruceblink/ramag-platform/actions/runs/49493473851) 四项成功，Rebase 合并为 `2807d64fefedfd6b738f24a565036ee9f015dde9`，合并树一致、原分支已清理；[主线 CI 49495800673](https://github.com/bruceblink/ramag-platform/actions/runs/49495800673) 已创建。本切片已对齐合并主线，需独立通过 CI。

- 新增 `guardian_restart/guarded/owner_loss/repair_interruption.rs` 四专项：原 Guardian/custodian 并发 SIGKILL 后的 JournalGap、AnchorPending 两种真实状态，各在独立 CheckpointRepair 的 FileSynced 或 Renamed 暂停并 SIGKILL；每项覆盖 RecoveryClaimed/ReapPending，共八场景。
- 事前独立计算并保留 floor/target 批准文件，两个修复孩子仅收到私有控制 socket 与固定夹具批准路径，无 scope fd、worker/custodian pidfd、lifeline 或原进程管道。首个修复进程暂停时 JournalStore::inspect 返回 Locked，证明原锁实际持有；SIGKILL wait、控制 EOF 无新增确认，原 worker populated；后续 inspect 重新获锁且 Journal 字节精确不变。
- FileSynced 时旧正式 anchor 不变、完整 pending 匹配独立目标，普通 Checkpoint reopen PendingWrite；Renamed 时新正式 anchor 匹配目标、pending 不存在，可读不证明目录 fsync 已完成；两者旧目标修复均 JournalDoesNotMatchTarget，证据保持原样。
- 第二独立修复进程重新取得存储锁并复验事前独立批准的目标，显式重新同步文件与目录；FileSynced 的恢复返回 CompletedConfirmedPendingCheckpoint，Renamed 的恢复返回 AlreadyMatched。父进程验证实际成功退出、精确 Journal/anchor、无 pending、原 worker 仍 populated；修复没有恢复 custody。
- 后续新独立替代者在 populated/empty 阶段仍只获 scope 观测 fd，MissingHandle 拒绝、精确历史 ReconcileOutstanding，未 claim 的 ReclamationObserved 拒绝、无新增历史；实际收养 wait 仅测试清理。

Sprite Linux Rust stable 1.100.1：250 passed / 0 failed / 63 ignored，进程集成 4/4；新增四专项五轮 20/20 即 40/40 场景，原早期 Checkpoint 20/20、rename 20/20、Journal pending 30/30、并发 30/30、反向 30/30、正向 20/20、原十七种 Guardian 85/85、原实际 custodian 退出 1/1（3 子场景），首轮新增另 8/8；非 root 隔离 cgroup 无残留。严格全目标 Clippy、Rustfmt、源码尺寸、日志、diff 通过，Cargo.lock 不变。 本轮重新构建定向测试二进制，独立非 root cgroup 复验新增 8/8、早期 Checkpoint 4/4，测试组清理完成；格式、源码尺寸、日志规范及 diff 复检通过。

边界：修复过程中受控真实进程崩溃，不证明设备掉电、冷启动、全交错或生产可信权限；未覆盖修复自身 Created/Written/DirectorySynced 暂停及后续再次重试交错。下一步补齐这些修复阶段，并继续验证生产可信启动/IPC、授权和结果发布、整树回收与双流 EOF。仅 cfg(test) 入口、测试和文档，J1-A/S4-B 保持开放，不启动 J1-B/J3/J4。


#### J1-A 修复持久化边界补齐（2026-12-15）

[PR #91](https://github.com/bruceblink/ramag-platform/pull/91) 精确受测树 `13a7d1e6dda821394650b008f6b969a686ade8d4` 经 [CI 49496110946](https://github.com/bruceblink/ramag-platform/actions/runs/49496110946) 四项原样通过，Rebase 合并为 `8c196315a9b3b5d456e41f15b4127e5de0324311`，合并树一致、旧远端分支已清理。#90 合并后 CI 49495800673 四项成功；#91 合并后 [CI 49506654083](https://github.com/bruceblink/ramag-platform/actions/runs/49506654083) 已启动。本切片已对齐合并主线，须独立通过 CI。

- 扩展 cfg(test) RepairPause 至 Created、Written、DirectorySynced，实际执行既有 CheckpointRepair，未增加生产修复路径。Created/Written 仅适用于 JournalGap；已有精确 pending 的 AnchorPending 不会重新创建或写入。
- 原 Guardian/custodian 并发失效后，首个独立修复进程在指定真实存储阶段暂停并 SIGKILL；实际 Journal 锁排他、wait/EOF、无新增确认、原 worker populated、精确 Journal 不变均复核。
- Created 保留空 pending 与旧认证 anchor；普通 reopen 及旧/精确目标修复拒绝，不删除或提升未知证据。Written 保留完整且与独立批准目标相同的 pending；仅 fresh CheckpointRepair 重同步并提升确切字节。
- DirectorySynced 已完成文件与目录同步而未报告完成；JournalGap/AnchorPending 各覆盖，独立重试返回 AlreadyMatched，旧目标仍拒绝。最终替代进程无原保管句柄；populated/empty 都不获得回收权，收养 wait 只用于测试清理。

Sprite Linux Rust stable 1.100.1，新增 40/40 与原修复再中断 40/40（每项五轮，RecoveryClaimed/ReapPending 两子场景）、早期 Checkpoint 20/20、rename 20/20、Journal pending 30/30。常规 250 passed / 67 ignored、集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变，隔离非 root cgroup 无残留。证据目录 `/tmp/ramag-repair-all-stages-20261215`，包含 build.log、isolated.log、cargo-tests.log、clippy.log。

边界：填补明确的修复阶段受控进程中断组合，不证明实际断电、冷启动、全部调度交错或持续隔离；不能将本地同步记录解释为真实数据出站、生产授权或整树回收证明。J1-A/S4-B 保持开放，不启动 J1-B/J3/J4。


#### J1-A 原保管失效与未确认记录独立保全（2026-12-15）

[PR #92](https://github.com/bruceblink/ramag-platform/pull/92) 精确受测树 `aa2f22407d69b2ac9511d7fdc2b8dc05021c4e6d` 经 [CI 49506922272](https://github.com/bruceblink/ramag-platform/actions/runs/49506922272) 四项通过，Rebase 合并为 `982a95cf87a8333312f57dd5eee9a4419892993d`，合并树一致、旧分支已清理。#91 合并后 CI 49506654083 Source/Linux/Windows 成功、macOS 取消；#92 独立 macOS 成功，[主线 CI 49513987217](https://github.com/bruceblink/ramag-platform/actions/runs/49513987217) 已启动。本切片已对齐主线，须独立验收。

- 原 Guardian/custodian 实际失效后，五类保留状态（Journal Created/Written/FileSynced、原 checkpoint Created、独立修复 checkpoint Created）各覆盖 RecoveryClaimed/ReapPending。既有故障 runner 等待真实退出，未把收养 wait 当作原保管。
- 新增独立证据子进程，仅收到固定私有测试根路径，使用事前独立预计算的认证历史下限和独立合成证据密钥，在既有三目录协作锁内保全四个源槽；不接收观察 fd、原 worker pidfd、custodian pidfd、lifeline 或控制 socket。未修改生产接口。
- 父进程从档案重新验证认证边界，逐字节对照独立 oracle，区分不存在与空文件，关联真实 populated 作用域及精确摘要；再次调用档案保全拒绝 ArchiveExists，重新读取确认原档案不变，复核所有源文件未改。
- 原工作进程仍存活及夹具独立等待结束后，两个独立替代进程分别用观测 fd 复验同一档案、摘要、身份与 populated/empty 占用，并继续拒绝缺失保管句柄、未确认记录修复和无 claim 的 ReclamationObserved。档案只关联观测，不授权清理。

Sprite Linux Rust stable 1.100.1：五轮新增档案保全 50/50（包含于修复再中断 80/80、早期 Checkpoint 20/20、rename 20/20、Journal pending 30/30 共 150/150 实际组合），身份/占用/档案关联 5/5；250 passed / 68 ignored，集成 4/4，严格全目标 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变，非 root 隔离 cgroup 无残留。证据目录 `/tmp/ramag-retained-evidence-20261215`：build.log、isolated.log、cargo-tests.log、clippy.log。

边界：合成密钥及独立预期记录仅用于固定夹具，不证明生产密钥/历史下限独立防回滚、档案新鲜度、真实冷启动或物理断电。依然不证明生产可信安装/IPC、整体进程树回收、双流 EOF 或未确认记录处置授权。后续应验证可信启动/保管者集成和授权及结果发布，保留所有不确定记录，不启动 J1-B/J3/J4。

#### J1-A 原子启动后双流 EOF 独立回归（2026-12-15）

依赖 [PR #93](https://github.com/bruceblink/ramag-platform/pull/93) 固定树 `ce4cb7e2ecc2bfa93a3fbb844fab0efd4c7bc2ed`，其 [CI 49514417015](https://github.com/bruceblink/ramag-platform/actions/runs/49514417015) 四门禁成功，Rebase 合并为 `f0219fbabebad2d4ed9fd161ef5cb2de6597a86a`，回读受测树一致、旧远端分支已清理；#92 后置 CI 49513987217 的 macOS 取消，Source/Linux/Windows 成功；#93 后置 [CI 49526067337](https://github.com/bruceblink/ramag-platform/actions/runs/49526067337) 待验收。

固定 clone3 夹具使用原始 pidfd、原作用域、可信本地授权门控和实际收集路径。测试仅在父进程私有 /proc/self/fd 重新打开自己的 stdout/stderr 管道写端，证明原直接子进程正常退出、空作用域且保管有效后，分别保持 stdout、stderr 或两者开放，直至收集期限到达。三个负例均返回 ChildScopeUnconfirmed，原 pidfd 经实际 wait 回收，保留 Owner 只允许确认直接子进程回收，释放写端前后均拒绝原授权和新授权。两独立写端均释放的正例返回符合原样本的完整 JSON。未改变生产代码、依赖、权限或信号目标。

Sprite Linux 6.12.119-fly / Rust 1.100.1 / UID 1001：五轮真实隔离委派 cgroup 专项 5/5，四组合每轮共 20/20（正例 5、负例 15）；常规库 250 passed / 69 ignored，集成 4/4，严格全目标 Clippy、Rustfmt、源码尺寸、日志规范和 diff 检查通过，Cargo.lock 不变，无残留测试作用域。首次编译的借用生命周期错误已修复；首次精确名称筛选运行了零测试，不计入验收。复跑显式核对完整测试名称和五次实际执行记录。证据目录 `/home/sprite/workspace/ramag-j1-atomic-dual-eof-logs-20261215`。

边界：仅证明固定原子启动路径在外部写端未关闭时不会误发布。未启动后代进程或进行跨进程 FD 传输，不证明完整后代树回收或生产可信 launcher/IPC。此处无生产权限变化；J1-A/S4-B 保持开放。

#### J1-A 固定 Guardian 直接子进程的逐消息身份绑定（2026-12-15）

固定依赖 [PR #94](https://github.com/bruceblink/ramag-platform/pull/94) 文件树 `de3196979f355ebe03163470d9b058268a4cf36d`，[CI 49526395061](https://github.com/bruceblink/ramag-platform/actions/runs/49526395061) 四门禁成功，Rebase 合并为 `87a0ef0443efef328b0f25c7b074889515422105`，回读受测树一致、旧远端分支已清理；#93 后置 CI 49526067337 四项成功，#94 后置 [CI 49533549225](https://github.com/bruceblink/ramag-platform/actions/runs/49533549225) 待验收。

固定本地 Guardian 测试通道新增 DirectSender，仅从独占直接 Child 获取预期 PID 和原 pidfd，接收前后对原 pidfd WNOWAIT，拒绝失去独占 wait 的观测。真实 UID/GID 与子进程继承的测试身份一致。在移交 scope/worker 描述符前启用 SO_PASSCRED，严格解析内核 SCM_CREDENTIALS，核对消息发送者及既有载荷、数量、CLOEXEC 和非截断条件。终态确认允许来自已退出但未回收的原 Child，外部仍须实际 wait。传统无凭据通道仍拒绝额外凭据；未改其他夹具的发送方向或授权。

绑定对象同时借用原接收 socket，后续 receive 不再接受 socket 参数，避免调用方替换接收端点。同 UID 的父进程持有重复 child socket 端点并发送匹配 marker 与 SCM_RIGHTS，验证拒绝；真实子进程在关闭 SO_PASSCRED 接收的条件下发送匹配报文也必须拒绝，重新打开 SO_PASSCRED 后，错误载荷和缺少预期 FD 均拒绝；最终真实直接子进程从同端点发送匹配载荷与描述符，核对接收描述符的设备和 inode 一致并正常退出。四个已有 Guardian 重启路径（正常 claim、claim gap、pending、pending gap）接入固定逐消息确认；其他十三个故障/保管回归保留。

Sprite Linux / Rust 1.100.1 / 非 root UID 1001：最新加固后重跑五轮真实隔离委派 cgroup，共 95/95，包含 85/85 Guardian 重启测试（其中直接接入逐消息核验 20/20）及 10/10 通道测试；身份绑定用例每轮四个拒绝和一个成功，共 25/25 子场景；常规库 251 passed / 69 ignored，集成 4/4，严格全目标 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变，无残留测试作用域。证据目录 `/home/sprite/workspace/ramag-j1-credentialed-guardian-bound-logs-20261215`。

边界：仅验证受控测试中同 UID 不同直接发送进程的区分，依赖原 Child 尚未消费 wait、可信启动者、匹配 PID 命名空间与非特权环境；非生产 IPC、非双向认证、非特权对手防护，不证明收到的任意工作进程句柄归属或后代树完整回收，不修改生产接口及其权限。J1-A/S4-B 继续开放。

#### J1-A 真实单层后代进程与双流 EOF 发布边界（2026-12-15）

固定依赖 [PR #95](https://github.com/bruceblink/ramag-platform/pull/95) 文件树 `643a3aefd63652d40e33e46ad1197088d494fa87`，[CI 49533879168](https://github.com/bruceblink/ramag-platform/actions/runs/49533879168) 四门禁成功，Rebase 合并为 `8edd7c07be63e81196f30567c42470718a458649`，回读受测树一致、旧远端分支已清理；#94 后置 CI 49533549225 四项成功，#95 后置 [CI 49543791219](https://github.com/bruceblink/ramag-platform/actions/runs/49543791219) 待验收。

相较父进程模拟保留管道写端，本测试启动实际单层 fork 后代。每个模式运行在新的专用 subreaper 测试进程内，固定 Python 直接子进程先加入私有 cgroup，经原 Owner 的 pidfd 与成员观测后才释放固定启动 marker。后代在同一作用域继承真实输出管道，按模式关闭写端并留下准备 marker，受独立测试控制文件与有限期限约束。marker PID 仅用于核对 cgroup.procs 与实际 wait 返回身份，绝不作为信号或 wait 的选取参数。

- 正例：直接 Child 先由自身实际 wait 后代，随后正常退出；原 Owner 实际 wait、空作用域和双 EOF 之后才返回有界合法 JSON。
- 四负例：原直接 Child 正常退出，但真实后代保持 populated；分别关闭双流、保留 stdout、保留 stderr、保留双写端，全部 ChildScopeUnconfirmed。双流关闭负例通过空作用域门禁拒绝，其他三例通过双流关闭未确认拒绝并保留 Owner 的直接回收观测。原授权与新授权均拒绝。
- 负例由专用测试 subreaper 释放并实际 wait 唯一已收养后代，核验身份与正常退出、作用域空、无待 wait 子进程；原会话仍不可再次授权。没有生产整组信号、生产 subreaper 改动或后代控制授权。

Sprite Linux 6.12.119-fly / Rust 1.100.1 / UID 1001：五轮非 root 隔离委派 cgroup 5/5 外层、25/25 实际独立后代场景（5 正、20 负），常规库 251 passed / 71 ignored，集成 4/4，严格全目标 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变，无残留测试作用域。首次 rustix API 类型和方法编译错误已修复，未计为通过。证据目录 `/home/sprite/workspace/ramag-j1-real-descendant-eof-logs-20261215`。

边界：受控固定直接 Child 先自行加入、再 fork 真实单层后代，不是生产原子可信启动，不证明任意多层树、迁移逃逸、完整资源回收权限或真实 Worker 发布。保留 J1-A/S4-B 开放状态，不修改生产代码、依赖或权限。

#### J1-A 私有作用域整组终止与实际 wait 验证（2026-12-15）

候选基于 [PR #96](https://github.com/bruceblink/ramag-platform/pull/96) head `dfef00c1e42c3802a147c9abd68f7c367e2608e9`、受测树 `cadc1defd5aacb3306478a6f93c105afadacbf44`；PR #96 的 [CI 49544047663](https://github.com/bruceblink/ramag-platform/actions/runs/49544047663) 四门禁成功，Rebase 合并为 `e8007aa035f36a8663ff775827e77fe37f7f38d3`，回读主线文件树一致，旧远端分支已清理；#95 后置 CI 49543791219 四项成功。

新增真实单层进程树终止场景。专用非 root subreaper 持有新建私有 cgroup 原目录描述符，固定直接 Child 及其单层后代保持活跃且均持有输出写端。该测试在信号前独立核验原目录身份、占用及恰有两个预期成员。仅通过原目录描述符相对打开 `cgroup.kill`，写入 1。PID 只用于成员一致性核验，不用于选取信号目标或重开进程句柄。

原直接 Child 的原 pidfd WNOWAIT 核验 SIGKILL，随后由原 Owner 消费实际 wait；等待作用域空，检查双流关闭，执行结果为 WorkerFailed，不允许发布部分输出。专用 subreaper 再消费唯一收养的后代 wait，核对 SIGKILL 与准备 marker 身份、没有待 wait 子进程、空组可移除。作用域空、信号成功均不单独作为实际回收证据。

Sprite 非 root 隔离委派 cgroup v2 五轮，30/30 实际场景（既有 25 项与新增 5 项），常规库 251 passed / 71 ignored，集成 4/4，Clippy 严格全目标、Rustfmt、源码尺寸、日志规范、diff 检查通过，Cargo.lock 不变。未发现残留测试组或控制目录。验收证据目录 `/home/sprite/workspace/ramag-j1-owned-scope-kill-logs-20261215`。

边界：仅验证可信固定夹具内的单层进程树整组终止，不能证明生产 cgroup 独占、迁移逃逸防护、多层嵌套、真实 Worker 可信启动或跨进程/重启后完整授权回收。不提供生产 cgroup.kill 接口、不修改生产权限及持久化状态，不将本测试 wait 推广为 Guardian 回收或新 grant 的证据。J1-A/S4-B 仍然开放。

#### J1-A 原子启动真实 CPU/内存摘要候选（2026-12-15）

基于已验收合并的 PR #97，固定 Linux 测试夹具保留本地构建的 `system_summary_process_probe` 可执行文件描述符。子进程经原 cgroup 与原 pidfd 原子创建，门控释放后才以固定参数、空环境和 `execveat` 执行该描述符；关闭无关继承描述符，仅保留有界输出通道，不接受请求指定的程序、参数或路径。正例验证真实 CPU 百分比、内存用量/总量、时间戳及输出预算；负例验证门控前撤销和执行后撤销/取消拒绝发布；每个场景消费原子创建的原 pidfd 实际 wait、确认空组。既有固定合成夹具保持原语义。

复验前先在同一 Cargo target 目录构建 `cargo build --locked -p ramag-infra-system --example system_summary_process_probe`，随后在显式非 root 隔离委派 cgroup v2 中运行 `cargo test --locked -p ramag-infra-system --lib atomic_real_summary_obeys_authorization_and_publication -- --ignored --test-threads=1`。测试只信任本地构建的固定二进制，不提供生产安装完整性、签名校验或跨平台启动保证。首次实际专项因测试二进制位于 Sprite Cargo build/<crate>/<hash>/out 而非标准 deps 目录失败。修复后识别两种固定布局，其他布局拒绝，新增常规解析回归。Sprite 非 root 委派环境五轮真实场景 20/20，完整原子专项 10/10（含一次额外的四场景真实采样），常规库 252 passed / 72 ignored，集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志规范、diff 检查通过；Cargo.lock 不变，隔离组清空。原始失败与最终证据保留在 `/home/sprite/workspace/ramag-j1-atomic-real-summary-logs-20261215`。J1-A/S4-B 保持开放。

#### J1-A 可信 Worker 文件身份与封存候选（2026-12-16）

基于已验收 PR #98。新增 Linux-only `summary::worker_image`：可信 bootstrap 独立提供原安装目录描述符、所有者 UID 及预期 SHA-256。固定相对文件名 `ramag-system-summary-worker`；拒绝目录或文件组/其他用户可写、错误所有者、符号链接、硬链接、非普通文件、特殊执行位、无所有者执行位、空文件及超过 64 MiB。先以 O_PATH 检查，再经已验证 procfs 重开原对象，核对前后元数据。将有界内容复制到匿名文件并比对预期摘要；要求 Linux 6.3+ 可执行 memfd、CLOEXEC 和 F_SEAL_WRITE/GROW/SHRINK/EXEC/SEAL 全部成功。仅返回该对象的所有权和摘要，不启动进程，不以旧路径重新选择可执行文件；不支持的环境明确拒绝。

该接口不认证外部摘要和 UID 的来源，不证明安装根、签名/版本新鲜度、ELF 可执行性、动态依赖完整性、最小权限、持续隔离或真实生产 launcher。源替换/修改后的匿名快照不受影响，不据此授权发布或恢复 grant。Sprite Linux 6.12.119-fly 非 root UID 1001：元数据拒绝常规测试 1/1，真实封存专项五轮 5/5，库全量 253 passed / 73 ignored，集成 4/4，严格 Clippy、Rustfmt、源码尺寸、日志规范和 diff 检查通过，Cargo.lock 不变，未观察到残留测试目录。原始验收证据 `/home/sprite/workspace/ramag-j1-sealed-worker-image-logs-20261216`，真实专项复验 `cargo test --locked -p ramag-infra-system --lib real_sealed_image_is_independent_of_source_and_rejects_digest_mismatch -- --ignored --test-threads=1`。J1-A/S4-B 保持开放。

#### J1-A 保管者故障与原始句柄丢失失败关闭候选（2026-12-14）

[PR #66](https://github.com/bruceblink/ramag-platform/pull/66) 的 [CI 49186907865](https://github.com/bruceblink/ramag-platform/actions/runs/49186907865) 四门禁通过，Rebase 合并为 `7111ed8f9435f07e78278429882a8661b5f38552`，合并树一致。#65 后置 CI 49186863066 四门禁通过。新增 Linux-only [CustodyFence 与 GuardedRecovery](../crates/ramag-infra-system/src/summary/scope_recovery/kernel/custody.rs)，为受信任 bootstrap 提供窄恢复准入候选，不注册 capability，不装配生产执行器。

CustodyFence 消费原 custodian pidfd、专用静默 UnixStream lifeline 与已绑定 ObservedScope，缺任一拒绝。要求原句柄由可信启动者独立绑定，三 fd 必须 CLOEXEC；非消费 waitid(WNOWAIT) 只做 pidfd 类型/退出状态的辅助核验，ECHILD 不证明所有权或存活。零等待 poll 核验 pidfd 与静默通道，pidfd 退出、通道可读（含异常数据、EOF）、关闭或任何错误均拒绝；作用域观测前后均核验保管连续性，观测不一致也拒绝。一旦观测失败，当前 fence 永久阻断；不提供更换句柄、重置、从 PID 或路径重建的接口。UnixStream 对端唯一性及 pidfd 原始来源仍由可信 bootstrap 建立，模型不证明每个 worker 句柄都存在或具备 wait 权。

GuardedRecovery 消费并持有双存储协调器及 CustodyFence，要求完整作用域身份匹配；只提供一次显式 RecoveryClaimed 记录，提交前后检查 fence。失败后不允许继续观测/提交；持久写入后丢失保管连续性时不返回新 epoch 成功确认，不抹掉已写历史、不自动重试。成功记录的 epoch 不是 kernel fencing token、执行许可或回收证明。已有低层日志/协调器仍为模型及存储原语，不宣称已由该候选全面保护。没有启动、信号、grant、pending 删除或结果发布接口；不提供失去全部资源句柄后的重新授权。

Sprite Linux 6.12.119-fly、非 root 委派 cgroup v2、Rust stable 1.100.1：新增 3 项常规测试（静默通道数据/半关闭与无效 pidfd、真实 custodian 退出即使通道仍打开、缺原始 scope 拒绝）；全库 242 passed、0 failed、10 ignored（6 个固定子进程 helper 由父测试显式执行，4 个真实 cgroup 专项另行运行），原进程边界集成 3/3。新增显式独立子进程 subreaper 夹具，固定 custodian 启动 worker 并独占其原 pidfd，worker 有限自然生命周期且关闭继承通道；测试 runner 不接收 worker PID/pidfd。实际 SIGKILL custodian 三种阶段：提交前拒绝且旧历史不变；日志与检查点均同步后确认前拒绝但新历史留存；成功确认一次后故障仍永久阻断。最终代码三阶段各三轮，9/9；核验故障后 worker 仍 populated、匹配历史也不能替代缺失句柄，独立隔离 runner 仅以实际收养的固定子进程身份消费自然退出，移除空组后拒绝旧 fd 观测，无残留测试组。此 wait 仅是测试清理，不是 gate 授权；不从历史 PID 查找或发送信号。严格 Clippy、Rustfmt、源码尺寸、日志规范及 diff 检查通过；无 Cargo.lock 变更。

此为活保管者的瞬时连续性观察和失效阻断，不是原子授权检查、生产 IPC 身份认证、完整进程树回收、冷启动所有权证明或跨系统重启持久保管；仍需可信 bootstrap、独立密钥/历史下限与实际生产启动/撤销/结果发布集成。当前保留所有不确定历史，不处置未知 pending，不关闭 J1-A。


#### J1-A 本地保管连续性与 PAP 合成边界联合回归候选（2026-12-14）

保管者失效候选 [PR #67](https://github.com/bruceblink/ramag-platform/pull/67) 的 CI 49195929908 待最终验收；#66 主线后置 CI 49194720410 已四门禁通过。新增 [CustodiedFixturePermit](../crates/ramag-infra-system/src/summary/invocation/custodied.rs)，由明确的 trusted-local LocalSummarySession 准入持有既有独占许可与原 CustodyFence 借用。先核对资源代次与本地 grant/request，准入、启动前要求空作用域且有效保管；执行中检查保管与原授权，原内部 Owner 保留直接 child/pidfd、输出预算、实际 wait 与双流 EOF。完成时只读核验空作用域和保管状态，严格解码、有限重编码、最终复核保管与授权后才返回。失效或未确认 scope 禁用当前会话，不把直接 child 回收当作整树回收，不生成新授权、不从历史重开 PID 或执行路径。既有无此 fence 的 trusted-local 夹具接口仍保留；该窄路径不是生产 Worker 的唯一控制链。保管连续性检查非原子，可信 host 仍须独立证明原始句柄与固定 child 的归属，不能替代授权撤销原子性、可信生产安装或实际内核资源回收。

联合边界回归对应 PAP ADR 0009 与 PAP 主线 `7f96ac52e44eb25c66dd4f0471ac220137113063`：PAP S3 `system.get_metrics` 使用 `synthetic:system` 和 canonical bytes [2,2]，不允许别名到 Ramag `ramag.system.get_metrics`、`local:system-summary` 和严格 JSON 本地请求；反向混淆同样拒绝。Ramag 测试在有效本地 grant 下验证这些混合 ID/资源/编码及 `ramag.git.status` 均被拒绝、不进入采集或占用执行槽。PAP 侧独立补充真实本地 route/原始请求及两条合成授权入口的负向测试，保持 source: synthetic 和未执行生命周期；不共享内部类型、活动库、密钥、网络或生产授权。此为 J1 独立安全边界对照，不冻结 J3 Worker 协议、不进入 J4。

Sprite Linux：常规库 243 passed、0 failed、11 ignored（固定 helper 和真实委派专项另有显式入口），既有进程边界集成 3/3；实际固定子进程正常返回及静默通道断开两个场景各连续三轮，6/6；失效场景不返回数据，实际直接 child 回收，后续授权与执行拒绝，无残留测试组。严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过。首次源文件超长经模块拆分修复，首轮 25/25.0 JSON 比较预期对齐原有类型后复验通过。未证明生产启动、全树回收、独立防回滚锚点、PAP/Worker 连接或结果出站。J1-A 与 PAP S4-B 保持开放。

#### J1-A 残留作用域与结果发布回归（2026-12-14）

Ramag [PR #68](https://github.com/bruceblink/ramag-platform/pull/68) 的 [PR CI 49197870593](https://github.com/bruceblink/ramag-platform/actions/runs/49197870593) 四门禁通过，Rebase 合并为 `72d6624c75ff2d9a31b7b65cd5b08e97a1d44a70`，文件树 `88f493665eee9dbdf00a06a908e550fee78862af` 与受测候选一致。PAP 对照 [PR #72](https://github.com/bruceblink/personal-agent-platform/pull/72) 的 [Rust CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49198209816) 三平台及 [Desktop CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49198209838) 两平台通过，Rebase 合并为 `245526cb1ffdbb04d91e6df9358618085a528b8f`，文件树 `c2be07699e515bd93af062c95aee3f680666c5c3` 与修正后受测候选一致；PAP [main Rust CI 49203009759](https://github.com/bruceblink/personal-agent-platform/actions/runs/49203009759) 五项通过，含真实特权挂载及固定合成协议作业。Ramag [main Desktop CI 49202995610](https://github.com/bruceblink/ramag-platform/actions/runs/49202995610) 与 PAP [main Desktop CI 49203009887](https://github.com/bruceblink/personal-agent-platform/actions/runs/49203009887) 在本候选形成时仍待完成。

新增 [残留作用域真实回归](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/residual_scope.rs)。第一个场景在有效 grant 与空组准入后引入另一个独立受控 Child，待实际成员加入后调用启动前 checkpoint，必须返回 ChildScopeUnconfirmed。第二个场景在启动前检查通过后引入独立成员，另一个固定 sample child 进入同组、写固定摘要并成功退出；通过原 pidfd 的 WNOWAIT 观察成功退出，随后交给既有 permit，确认真实 wait 已被消费，结果仍因作用域 populated 返回 ChildScopeUnconfirmed。两场景都禁止同一会话再调用和签发，其他成员仍存活，未隐式发送组信号；测试仅使用其原独占 Child 清理，随后观测空组并移除私有组。第二场景故意违反正常空组启动前提以验证最终防线，不能作为可信原子加入证明。

Sprite Linux 6.12.119-fly、UID 1001、已委派 cgroup v2、Rust stable 1.100.1：`cargo test --locked --offline -p ramag-infra-system --lib residual_scope -- --ignored --test-threads=1` 四轮 8/8；常规库 243 passed / 0 failed / 13 ignored，既有 `system_summary_process_boundary` 3/3；严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过，未见该夹具残留作用域。新增两项真实专项保持显式 ignored，不把常规 CI 的忽略作为真实专项证据。仅增加回归及记录，不更改生产授权、进程清理、存储或 Worker 行为，不证明整树回收、实际可信 launcher、原子绑定或独立防回滚锚点。J1-A 与 PAP S4-B 保持开放，J1-B/J3/J4 不提前实施。

#### J1-A 活子进程归属核验（2026-12-14）

Ramag [PR #69](https://github.com/bruceblink/ramag-platform/pull/69) 的 [CI 49204486720](https://github.com/bruceblink/ramag-platform/actions/runs/49204486720) Source/Linux/macOS/Windows 四门禁通过，Rebase 合并为 `cc1f9d12abf4a47142558d56d5461333ae5ca24d`，文件树 `b43822712e79d676efe945216cedf2824859ccd2` 与受测候选一致；[main CI 49207510577](https://github.com/bruceblink/ramag-platform/actions/runs/49207510577) 在本候选形成时仍在执行。此前合成诊断确认目标组为空、固定直接子进程没有加入该组时旧 trusted-local 接口仍可返回合成摘要；这属于已记录的可信调用者前提，并非生产 Worker 权限。

本切片在 [CustodiedFixturePermit](../crates/ramag-infra-system/src/summary/invocation/custodied.rs) 接收已经加入原作用域且仍存活的固定直接 Child 时，使用独占 [Owner](../crates/ramag-infra-system/src/summary/invocation/fixture_child.rs) 原 pidfd 做两次非消费 WNOWAIT 活性检查，中间通过 [CustodyFence](../crates/ramag-infra-system/src/summary/scope_recovery/kernel/custody.rs) 与原 scope fd 读取有界 cgroup.procs，复核原内核身份、保管者与通道。最多读取 8 KiB，验证所有 PID 记录完整、正整数、有界；只匹配整个 PID，不导出列表或据此发信号。成员不匹配、已退出或不能确认活性返回 ChildMembershipUnconfirmed，保管与观测异常返回 CustodyUnavailable；禁止当前会话重新签发，拒绝路径交给原 Owner 按既有绝对清理预算实际回收，未确认时保留 owner，最终错误允许按既有更强的清理/保管阻断结果报告。不扩大本地 grant、不增加新的信号目标、执行入口或网络协议。此前正常授权、执行中保管与撤销、严格有界结果、实际 wait/双流 EOF 和最后空组观察继续生效。

新增 [真实归属回归](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/membership.rs) 与有界 PID 解析用例。错组的固定活子进程、已经自然成功退出且具有合法输出的固定子进程均被拒绝并实际回收；当前会话禁用，两组清理后为空。原保管正常/失效与残留作用域回归保留：固定夹具先观察加入，残留结果回归先通过活子进程绑定，再以独立 WNOWAIT 观察成功退出、执行原内部收集和结果发布路径，证明其他成员仍存活时不发布。真实专项四轮 20/20（每轮 5 项，其中一项含保管正常和失效两个场景），常规库 244 passed / 0 failed / 15 ignored、既有进程边界集成 3/3；Rust stable 1.100.1，Sprite 非 root 已委派 cgroup v2；严格 Clippy、Rustfmt、源码尺寸、日志和 diff 检查通过，未见残留夹具组。初次编译的测试借用生命周期错误通过独立移交 helper 修复后复验。

成员读取与 pidfd 活性检查不是原子操作；依赖可信父进程、独占 wait、匹配 PID 命名空间、原句柄与可信启动者。不能证明子进程此前未运行、在检查之间或检查后未迁移、完整进程树回收、生产 launcher、跨平台真实执行或原子授权。旧不带保管的本地 fixture 路径仍存在。不修改 PAP 代码或 J3 协议，不开启真实 Worker；J1-A、S4-B 保持开放。

#### J1-A 运行中成员观测（2026-12-14）

Ramag [PR #70](https://github.com/bruceblink/ramag-platform/pull/70) 的 [CI 49208380700](https://github.com/bruceblink/ramag-platform/actions/runs/49208380700) 四门禁通过，Rebase 合并为 `cb94b69c5ae9e7ee09e7a20c16e04da4061a4d58`，文件树 `d47af5fcc02e7db61453d4dbd37892b97c70959a` 与受测候选一致；上一主线 CI 49207510577 通过，[本轮主线 CI 49211183897](https://github.com/bruceblink/ramag-platform/actions/runs/49211183897) 在候选形成时仍在执行。

在既有活子进程移交归属检查上，增加每轮结果收集前的成员采样。Owner 原保留 pidfd 的 WNOWAIT 检查明确区分已观察退出与 pidfd 不可用；仍活时，以原 scope fd 有界读取 cgroup.procs（8 KiB），严格匹配完整 PID，前后复核原 scope 内核身份、CLOEXEC 及保管通道，再检查原 child pidfd。只接受正向成员观测和同一活子进程或随后观察到的退出。若活性不可确认、成员未找到或身份不匹配，拒绝结果、禁用当前会话；负向成员观测不因随后退出而转为通过。已观察退出仍须实际 owned wait、双流 EOF、成功状态、原授权和最后严格空组检查。新采样不将运行中自然占用变化直接判为保管丢失；原准入、恢复、移交和最终严格占用检查保留，不改变安全收尾或 journal 协议。

新增真实回归：固定夹具先完成真实活成员绑定和采样，再由私有门控触发自身迁移到另一新建测试组，分别测试进入收集前及收集过程中。拒绝路径由原 Owner 执行实际 wait，两个私有组为空，移除组及门控文件；生产收集器不迁移任何进程，测试也不向 cgroup.procs 写入其他进程的数字 PID。新增纯逻辑测试覆盖负向观测与退出竞态，保留错组、提前退出、保管失效及残留作用域回归。初次强化采样复验观察到自然退出与占用状态读取竞态引发 CustodyUnavailable；拆分成员采样和严格占用检查，并将正向真实样本设计为活成员绑定/采样后等待实际成功退出、再走原收集和发布路径。未将失败计为通过；最终候选五轮真实专项 30/30（每轮六项、含两个迁移场景与保管正常/失效场景），常规库 245 passed / 0 failed / 16 ignored，进程集成 3/3，Rust stable 1.100.1、Sprite 非 root 委派 cgroup v2；严格 Clippy、Rustfmt、源码尺寸、日志及 diff 通过，无残留测试组或门控目录。Cargo.lock 不变。

该切片仅证明已观测的成员不匹配会被拒绝；依赖可信启动、独占 wait 与 PID 命名空间，离散采样之间的迁移不能被证明不存在，正常退出与成员读取相交可能产生保守拒绝。未证明持续内核隔离、原子创建/加入、启动前不执行、完整树回收、跨平台生产 launcher 或真实 Worker。保持 J1-A、PAP S4-B 开放，未修改 PAP 代码或提前启动 J1-B/J3/J4。

#### J1-A 原子创建作用域实验（2026-12-14）

Ramag [PR #71](https://github.com/bruceblink/ramag-platform/pull/71) 的 [CI 49212625534](https://github.com/bruceblink/ramag-platform/actions/runs/49212625534) 四门禁通过，Rebase 合并为 `ff2a31bc642820db2232e64a503c04bf1095c4ff`，文件树 `6122a0f4bc4896f4fec1250f9192fa2e1275923d` 与受测候选一致；[主线 CI 49215982960](https://github.com/bruceblink/ramag-platform/actions/runs/49215982960) 在候选形成时仍在执行。

新增 [atomic-cgroup-probe.c](../scripts/system-summary-test/atomic-cgroup-probe.c)。仅在显式非 root、隔离且已委派的 cgroup v2 环境运行，创建自己的新作用域并保留原目录 fd。通过 Linux clone3 同时指定 CLONE_INTO_CGROUP 与 CLONE_PIDFD，创建固定子进程和取得原 pidfd。子进程首次观察 /proc/self/cgroup 即匹配目标组，再发送固定就绪标记；父进程检查原 pidfd CLOEXEC、非消费 WNOWAIT 活性、目标组 populated 及完整唯一成员，释放私有门控后观察实际成功退出并消费 waitid，复验 ECHILD、空组和目录移除。没有 fork 后迁移回退、任意命令、Worker 或生产授权。失败清理仅限本夹具拥有的子进程，未确认回收不报告成功。

负向场景传入本夹具独占的 /dev/null 非 cgroup fd；实际内核拒绝（EBADF），不存在新子进程或已安装 pidfd。首轮发现失败的 clone3 仍可能写入 pidfd 输出槽，随后内核释放保留的描述符号；该输出值不是所有权，不能关闭或作为有效句柄使用。最终夹具只在 clone3 成功后接管 pidfd，失败输出槽仅在单线程无并发 fd 分配的测试前提下检查未安装状态，保留无回退、实际 wait 与清理门禁。

复跑（仅限隔离委派测试环境）：

```sh
work=$(mktemp -d)
trap 'rm -f "$work/probe"; rmdir "$work"' EXIT
cc -std=c17 -Wall -Wextra -Werror -Wpedantic -O2 scripts/system-summary-test/atomic-cgroup-probe.c -o "$work/probe"
"$work/probe" --run-delegated-fixture
```

最终 Sprite Linux 6.12.119-fly、UID 1001、GCC 15.2.0：严格编译、五轮正负向 10/10、缺少显式参数及额外参数拒绝 2/2，输出 ATOMIC_CGROUP_PROBE_PASS；无残留测试组，Rustfmt、源码尺寸、日志及 diff 检查通过。未将初次失败计为通过。该实验仅验证当前环境的内核原子创建能力和原 pidfd 取得/失败契约；C 夹具独立于 Rust workspace，不接入生产 Launcher 或 CI，不修改既有 CI 触发规则。其他内核、委派权限、seccomp、冻结或不可用控制器环境可能拒绝；正常执行后的迁移限制、安装身份、最小权限、继承 FD、可信启动集成、持续隔离和完整进程树回收仍需单独验收。J1-A 与 PAP S4-B 保持开放，PAP 代码未变更，不提前启动 J1-B/J3/J4。

#### J1-A 原 pidfd 身份接管核验（2026-12-14）

Ramag [PR #72](https://github.com/bruceblink/ramag-platform/pull/72) 独立 C 实验严格编译及最终五轮正负向专项、合并前再三轮复验通过，Rebase 合并为 `ebdaf48fa5d41efe035bf2ae2e5f3204b9e6d74f`，文件树 `769e81174fa8b952d04e359f6edcc99b34dbf4c5` 与受测候选一致。该纯本地实验/文档切片按现行规则不触发 Desktop CI；其前一主线 [CI 49215982960](https://github.com/bruceblink/ramag-platform/actions/runs/49215982960) Source/Linux/macOS/Windows 已全部成功。独立区分真实专项通过与未触发 CI。

新增内部 [pidfd_identity](../crates/ramag-infra-system/src/summary/invocation/fixture_child/pidfd_identity.rs) 核验，接入既有 Owner 的 pidfd_open 成功取得 OwnedFd 后、保留或信号操作前的检查。要求 CLOEXEC；在可信 procfs 的 /proc/thread-self/fdinfo 目录通过原 fd 号有界读取对应记录（4 KiB 上限），验证目录及记录文件系统和普通文件类型、唯一 Pid 与 NSpid 正整数完整匹配预期直接子进程 PID，拒绝重复/缺失、溢出、非规范值和多级 PID 翻译；允许无关字段。通过原 fd 的 waitid WNOWAIT 再核验当前父进程可等待。读取 fdinfo 本身不能证明父子归属；失败不取得有效执行身份，也不根据记录发信号、重开数字 PID 或替代原句柄。原有独占 wait、清理预算、结果与保管门禁不变。尚不提供从不可信数字 PID/fd、持久日志或外部请求取得所有权的接口。

新增四项 [身份校验测试](../crates/ramag-infra-system/src/summary/invocation/fixture_child/pidfd_identity/tests.rs)：严格有界字段解析，两个同父且真实可等待子进程互换句柄拒绝，普通 fd、无 CLOEXEC、自身 pidfd、已回收句柄拒绝，以及未消费退出状态的核验。固定测试仅清理自身独占直接子进程。Sprite Linux 6.12.119-fly / Rust stable 1.100.1：常规库 249 passed / 0 failed / 16 ignored，真实 cgroup 专项三轮 18/18、原进程边界集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过，无残留测试作用域。Cargo.lock 不变。

该切片仍依赖可信 procfs、匹配 PID 命名空间与独占 wait；不兼容或无法观测的 fdinfo 保守拒绝，不声称所有内核均支持。核验目前接入既有 pidfd_open 路径，不是 clone3 原始 pidfd 的生产 Launcher 接管。下一步应在固定可信启动者中验证原始创建结果直接移交给 Rust owner、继承 FD 清单与准入门控，禁止失败的 clone3 输出槽被解释为所有权。仍需生产安装、最小权限、持续隔离和完整树回收；J1-A、PAP S4-B 保持开放，不修改 PAP 代码或启动 J1-B/J3/J4。

#### J1-A 原子创建原始句柄移交（2026-12-14）

Ramag [PR #73](https://github.com/bruceblink/ramag-platform/pull/73) 的 [CI 49217841869](https://github.com/bruceblink/ramag-platform/actions/runs/49217841869) Source/Linux/macOS/Windows 四门禁通过，Rebase 合并为 `2a9fdac867b3812894aa2638c5754945469aa69e`，文件树 `9cf36bdd93c4a7b14d2e9c0a686bd86d49f6ce6c` 与受测候选一致；[主线 CI 49219331548](https://github.com/bruceblink/ramag-platform/actions/runs/49219331548) 在新候选形成时仍在执行。

[Owner](../crates/ramag-infra-system/src/summary/invocation/fixture_child.rs) 内部独立保存 PID 与统一的 File 管道读端，标准 Child 仍由原 Owner 持有；原公开 Child 接收接口、清理预算、输出上限和结果门禁不变。仅测试构建提供 from_atomic_fixture，接收成功创建的原始 OwnedFd，按已有 pidfd_identity 核验后移交给同一 Rust 收集器；失败返回原 OwnedFd，由固定创建夹具负责清理，不重开 PID 或据错误身份发信号。既有 Owner 测试移动至独立文件以遵守源码尺寸规则。

新增 [atomic.rs](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic.rs) 显式非 root 委派 cgroup v2 固定测试：仅使用新建测试作用域及已核对的原目录身份，clone3 原子创建与原 pidfd 一并返回，失败槽不形成所有权。子进程不返回 Rust 运行时，仅执行固定 raw syscall/C 调用与 _exit；预先确定门控读端、就绪写端、stdout/stderr 写端的私有清单，close_range 关闭其他继承 fd（不回退），验证继承的 scope fd 已关闭后发送就绪标记。父进程核验原始 pidfd、归属及当前授权，正向样本释放门控、观察真实成功退出后走原收集和发布链；取消样本不释放门控，由原 Owner 通过保留句柄实际回收；负向样本拒绝错误预期身份并返回同一原始描述符，创建者完成实际 wait。独立观察句柄仅由原 pidfd 复制，未重新 pidfd_open。

最终 Sprite Linux 6.12.119-fly / Rust stable 1.100.1：常规库 249 passed / 0 failed / 18 ignored，真实 cgroup 专项五轮 40/40（每轮八项，新增成功/取消及失败移交场景）、进程边界集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志、diff 检查通过，无残留测试作用域。Cargo.lock 不变。初次编译的 unused_mut 警告已消除，最终 -D warnings 通过。

该切片只提供固定测试中的原始句柄移交及四端点继承关闭证据，未引入生产 clone3 Launcher 或任意 raw PID/fd 接管接口。仍依赖可信父进程、隔离委派环境、独占 wait 与匹配 PID 命名空间；子进程释放门控不等于原子授权，也未证明任意可执行文件可信、持续内核隔离、完整进程树回收、跨平台启动或真实 Worker。J1-A 与 PAP S4-B 保持开放，PAP 代码未变更，不提前进入 J1-B/J3/J4。

#### J1-A 启动门控授权复核（2026-12-14）

Ramag [PR #74](https://github.com/bruceblink/ramag-platform/pull/74) 的 [CI 49219800256](https://github.com/bruceblink/ramag-platform/actions/runs/49219800256) Source/Linux/macOS/Windows 四门禁通过，Rebase 合并为 `3610de2da0ec35d561896ecab7211a16830b8dc5`，文件树 `d0ad1cbd8f6a4e0c27359547bb554d666f6ab19f` 与受测候选一致；[主线 CI 49222142953](https://github.com/bruceblink/ramag-platform/actions/runs/49222142953) 在新候选形成时仍在执行。

新增测试专用 [start_gate.rs](../crates/ramag-infra-system/src/summary/invocation/custodied/start_gate.rs)，固定子进程已创建、完成继承 fd 关闭并就绪后，释放其私有门控前重新核验原 pidfd 对应活子进程、保管及 cgroup 成员身份。共享授权检查提取 checked_lease，普通检查在返回时立即释放锁；固定测试门控使用同一授权互斥锁完成一次非阻塞、固定单字节写入并释放锁，因而与 revoke 对同一授权锁的操作有明确顺序。门控写端单次消费，不重试、不发送任意负载。拒绝由原 Owner 进入既有回收链，实际 wait 才能完成回收；未确认回收时仍保留既有失败语义。并未增加生产启动入口或改变公开请求合同。

[真实原子夹具](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic.rs) 在就绪标记之外增加独立载荷开始标记，证明门控拒绝不是仅隐藏结果。覆盖正常释放、就绪后取消、撤销、授权过期、执行期限耗尽、授权锁占用、保管失效，以及原失败移交回归。期限与过期测试在固定夹具内部设置到期值，锁占用采用确定性持锁；六种门控拒绝均返回对应错误、没有载荷开始标记、完成原 pidfd 的实际 wait，并移除空作用域。保管失效继续禁用会话。正常释放验证固定结果和开始标记，保留既有实际回收与发布校验。

最终 Sprite Linux 6.12.119-fly / Rust stable 1.100.1：常规库 249 passed / 0 failed / 19 ignored，真实 cgroup 专项五轮 45/45（每轮九个测试，含多场景门控用例），原进程边界集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过，无残留测试作用域。Cargo.lock 不变。初次编译 Read/Write 的 by_ref 方法重名已修正，最终复验通过。

仅证明固定测试门控及授权撤销与控制字节写入的互斥锁排序。取消标志、期限、保管、成员观察与实际子进程读门控不是同一原子事务；门控之后的变化仍须执行中的策略和回收门禁处理，不承诺硬时限或持续隔离。未接入生产 Launcher、可信安装及原子生产授权，未证明完整进程树回收或跨平台执行。J1-A 与 PAP S4-B 保持开放，PAP 代码未变更，不提前进入 J1-B/J3/J4。

#### J1-A 门控释放后的结果拒绝（2026-12-14）

Ramag [PR #75](https://github.com/bruceblink/ramag-platform/pull/75) 的 [CI 49222934250](https://github.com/bruceblink/ramag-platform/actions/runs/49222934250) Source/Linux/macOS/Windows 四门禁通过；Rebase 合并为 `49b8fa9cbe3f28ae449a9971917258726c0b562d`，文件树 `1c75a111a9da47a7200f4a33e45b5860a6243353` 与 Sprite 受测树一致，源分支已自动删除。[主线 CI 49225024836](https://github.com/bruceblink/ramag-platform/actions/runs/49225024836) 在候选验收时仍在执行。

新增固定 [真实原子夹具](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic.rs) 专项 `atomic_gate_post_release_policy_blocks_publication`。父进程先成功释放门控，再用原 pidfd 的非消费 wait 观察子进程正常退出，子进程独立开始标记和退出状态证明固定载荷已执行。随后在实际收集前确定性触发授权撤销、取消、授权过期、执行期限耗尽四种状态变化。四种情况均保留原 Owner 并进入既有收集和回收链，返回对应错误，无结果字节，确认实际 wait、无保留 Owner、空 cgroup。保留先前六种门控前拒绝及正常返回回归；不依赖定时睡眠触发策略变化。

Sprite Linux / Rust stable 1.100.1 验证：常规库 249 passed / 0 failed / 20 ignored，真实 cgroup 专项五轮 50/50（每轮十个测试，新增专项内含四个子场景），进程边界集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过。真实专项使用专用委派 cgroup、独立 cgroup/mount namespace 和非 root UID 1001；首次新 cgroup2 挂载失败，改为私有绑定挂载专用作用域，测试结束后确认无残留测试作用域。Cargo.lock 不变。

仅验证固定门控成功后、结果收集前的授权状态变化；不能据此宣称任意时序的取消、撤销、到期与返回原子化，也不证明生产 Launcher、可信安装、持续隔离或完整进程树回收。PAP S4-B 保持开放，PAP 不增加协议、授权或运行时依赖；J1-A 保持开放，不提前进入 J1-B/J3/J4。

#### J1-A 门控释放后的保管失效（2026-12-14）

[PR #76](https://github.com/bruceblink/ramag-platform/pull/76) 的 [CI 49234033395](https://github.com/bruceblink/ramag-platform/actions/runs/49234033395) 四门禁成功，Rebase 合并为 `806aacbc86933e681e2f340cac04f88418cc6188`，合并树 `05555abcab84e38a4dcc8e8cff308b134ad441f9` 与受测树一致，远程源分支已删除。[主线 CI 49239355083](https://github.com/bruceblink/ramag-platform/actions/runs/49239355083) 在本候选形成时仍执行中。PAP [PR #73](https://github.com/bruceblink/personal-agent-platform/pull/73) 已 Rebase 合并为 `fc9d1414f030adb4154957fbe7bc34244bbef83e`，Rust 与 Desktop 适用 PR 门禁通过；[主线特权验收](https://github.com/bruceblink/personal-agent-platform/actions/runs/49239369933) 尚待确认。

新增真实固定原子夹具 `atomic_gate_post_release_custody_loss_disables_session`，在门控释放、独立载荷开始并正常退出（原 pidfd 非消费 wait）后、结果收集前关闭保管对端；分别覆盖仅保管失效、撤销与保管失效同时可观测两种情形。均拒绝结果并返回 CustodyUnavailable，原 Owner 实际 wait 回收，未保留 Owner；原 fence 保持阻断，旧授权调用与新授权申请均拒绝。直接读取测试 cgroup 的空成员列表仅作为物理清理证据，不恢复保管或会话。保留其他门控前后回归。修正测试注释，区分门控拒绝与后续收集拒绝的载荷开始标记。

Sprite Linux / Rust stable 1.100.1：常规库 249 passed / 0 failed / 21 ignored，真实委派 cgroup 专项五轮 55/55（每轮十一项），进程边界集成 3/3，严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过；无残留专项作用域，Cargo.lock 不变。该切片只验证已退出固定直接子进程的确定性收集前状态，不证明执行中持续保管、完整进程树回收、真实 Worker 或生产 Launcher。不改变 PAP 运行接口，J1-A / S4-B 保持开放，不提前进入 J1-B/J3/J4。

#### J1-A 运行中保管失效与原始进程回收（2026-12-14）

[PR #77](https://github.com/bruceblink/ramag-platform/pull/77) 已 Rebase 合并为 `bca6ca7c5efc477d5724afbb4a0c258e189aee4e`，受测树一致、源分支删除，[主线 CI 49241881029](https://github.com/bruceblink/ramag-platform/actions/runs/49241881029) 四门禁通过。PAP [PR #74](https://github.com/bruceblink/personal-agent-platform/pull/74) 已合并为 `5f984580048279ea9ec051623917e56982f6eafb`，适用 PR 门禁通过，新增特权标记仍须实际核验。

新增固定测试子进程模式：正常授权释放门控，读取独立开始标记，使用原 pidfd 的非消费 wait 确认子进程仍活着；关闭保管对端（分别覆盖单独失效及同时撤销），再次确认活性，随后交给原 Owner 进入既有收集/回收路径。两场景均返回 CustodyUnavailable，实际 wait 回收、无保留 Owner、fence 持续阻断、拒绝旧/新授权、物理作用域为空。子进程仅固定有界等待，不接收外部命令。将原 post-release 回归移入独立模块，修复测试借用生命周期；atomic.rs 为 562 行，符合源码尺寸限制。

Sprite Linux / Rust stable 1.100.1：常规库 249 passed / 0 failed / 22 ignored；真实委派 cgroup 专项五轮 60/60；进程边界集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志及 diff 检查通过，无残留专项作用域。首次编译的生命周期错误已修复。仅证明固定活子进程在确定性失效后进入既有回收链，不证明持续隔离、任意并发时序、完整树回收或生产 Launcher；J1-A/S4-B 保持开放。

#### J1-A 活子进程策略拒绝与显式新授权（2026-12-14）

[PR #78](https://github.com/bruceblink/ramag-platform/pull/78) 的 [CI 49244766463](https://github.com/bruceblink/ramag-platform/actions/runs/49244766463) 四门禁通过，Rebase 合并为 `eeed7145b19f9fc53c95d13f37d46523bfd6cdbd`，受测树一致、远程源分支删除；[主线 CI 49249997238](https://github.com/bruceblink/ramag-platform/actions/runs/49249997238) 待确认。PAP [PR #74](https://github.com/bruceblink/personal-agent-platform/pull/74) 已完成合并后的 [Rust CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49243675220)、[Desktop CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49243675181) 与 [Release preflight](https://github.com/bruceblink/personal-agent-platform/actions/runs/49243675213)；[特权作业](https://github.com/bruceblink/personal-agent-platform/actions/runs/49243675220/job/151496102980) 实际出现 PAP_NATIVE_SYNTHETIC_PROFILE=PASS，完整 S4-B 仍开放。

扩展原固定活子进程门控回归。独立开始标记和原 pidfd 非消费 wait 先确认 child 存活，再确定性触发取消、撤销、授权过期或执行期限耗尽之一，进入既有 collector/Owner 回收路径；四类均返回对应错误、实际 wait、无保留 Owner、原 fence 未阻断、原作用域为空。在确认回收后，显式签发替代授权，旧授权拒绝；新授权使用独立新作用域完成固定正例并确认回收。保留保管失效及同时撤销的负例，确认永久禁用会话与普通策略拒绝的区别。不恢复旧授权或自动重试，不证明回收前任意并发竞争的全局原子性，不复用旧作用域作为生产合同。

Sprite Rust stable 1.100.1：常规库 249 passed / 0 failed / 23 ignored，真实委派 cgroup 专项五轮 65/65（每轮十三项，新增专项内含四种负例及各自新授权正例），进程边界集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过，无残留专项作用域。Cargo.lock 不变。仅固定子进程回归，不证明持续内核隔离、完整树回收、可信生产 Launcher 或任意时序的授权原子性。J1-A / S4-B 保持开放。

#### J1-A 活子进程策略拒绝与残留成员隔离（2026-12-14）

[PR #79](https://github.com/bruceblink/ramag-platform/pull/79) 的 [CI 49251082438](https://github.com/bruceblink/ramag-platform/actions/runs/49251082438) 四门禁全部通过，Rebase 合并为 `10da267c799247a20be6fbafa539d5c0694e0861`，受测文件树一致且远程源分支删除；[主线 CI 49259293543](https://github.com/bruceblink/ramag-platform/actions/runs/49259293543) 待确认。上一主线 CI 49249997238 四门禁成功。PAP 主线保持已验收 PR #74 基线。

扩展固定活子进程回归：原子创建子进程通过授权门控并确认存活后，在同一作用域加入由测试单独持有的独立成员；分别触发取消、撤销、授权过期和执行期限耗尽。四种情况均确认原 Owner 实际回收，独立成员仍活着，原作用域仍 populated，返回 ChildScopeUnconfirmed 而非普通策略拒绝；原会话拒绝旧授权和新授权。仅独立测试所有者清理其自身子进程，随后确认作用域为空，但原会话仍拒绝调用及新授权。沿用已有 HeldChild 测试夹具，保留无残留成员的显式新授权正例以及保管失效负例。无生产代码或权限扩大。

Sprite Rust stable 1.100.1：常规库 249 passed / 0 failed / 24 ignored；真实委派 cgroup 专项五轮 70/70（每轮十四项，新增专项覆盖四种策略拒绝组合）；进程边界集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志与 diff 检查通过，无残留专项作用域，Cargo.lock 不变。仅证明受控夹具内独立成员的所有权边界与会话不可恢复性，不证明任意进程树回收、持续隔离或生产 Launcher。J1-A / S4-B 保持开放。

#### J1-A 保管校验下的待回收证据持久化（2026-12-14）

[PR #80](https://github.com/bruceblink/ramag-platform/pull/80) 的 [CI 49260251691](https://github.com/bruceblink/ramag-platform/actions/runs/49260251691) 四项通过，Rebase 合并为 `f45d533af718f08d1f519c54084c5c7550e3ffbc`，合并树 `a1fe0ca220a14b0d0e93230d08266f54f042eb5b` 与受测树一致；[主线 CI 49274727438](https://github.com/bruceblink/ramag-platform/actions/runs/49274727438) 成功。PAP [PR #75](https://github.com/bruceblink/personal-agent-platform/pull/75) 已合并为 `8aae45945ce4972b804481fa58770393b9c43c1c`，适用 [主线 Rust CI 49302251127](https://github.com/bruceblink/personal-agent-platform/actions/runs/49302251127) 五项成功，[特权作业](https://github.com/bruceblink/personal-agent-platform/actions/runs/49302251127/job/151697334619) 实际出现 PAP_NATIVE_SYNTHETIC_EXEC_FD=PASS；只关闭固定合成执行描述符子切片，不关闭 S4-B。

新候选为 GuardedRecovery 增加受限 record_reap_pending 接口。仅在本实例已确认 RecoveryClaimed、实际保管校验通过且作用域真实 populated 时，沿用已确认身份、epoch 与 revision 协调写入一次 ReapPending，提交后再次核验原保管句柄。无 claim、空作用域或已确认待回收记录时不追加事件；提交前保管失效不写入，提交后观察失效则拒绝确认并阻断实例，即使磁盘已保存匹配的日志与 checkpoint。空作用域不是原子进程或完整资源回收证据，不生成 ReclamationObserved、不恢复授权、不取得发送信号或回收其他所有者进程的权限；前后观察不代表持续保管。沿用现有事件格式、鉴别和协调写入，不新增持久格式或依赖。

真实委派 cgroup 专项使用固定测试所有者及实际存活成员，验证空作用域、一次确认、提交前及提交后 lifeline 失效、独立所有者自行清理后仍不产生回收完成记录。重新打开经鉴别的日志与 checkpoint，核对精确历史、revision、epoch 及 ReconcileOutstanding。Sprite Rust stable 1.100.1：常规库 249 passed / 0 failed / 25 ignored；新专项五轮 5/5，每轮三种提交时序，共 15 个子场景；既有委派 cgroup 调用回归 14/14，既有实际保管者退出回归 1/1（含三个子场景），进程集成 3/3；严格 Clippy、Rustfmt、源码尺寸、日志和 diff 门禁通过，无残留专项作用域，Cargo.lock 不变。首次编译发现多余 mut 警告并已修复。不证明进程树回收、持续隔离、实际异常重启后全量资源归属或生产 Launcher；J1-A / S4-B 保持开放。

## 7. 计划变更与冲突控制

唯一实施队列仍为 01-development-plan.md；已同步 Capability First 主线及授权协议例外，保留历史、在途维护、0.11.0 发布门禁、独立进程/存储/凭据和发布。原候选先归档、不提前执行的历史决策见合并 PR #45。完成的 J0 移出当前队列，证据保留在本节和基线说明。

2026-12-13 联合 J0 验收（设计版本 J0/0.2，非 wire v1）：PAP [#63](https://github.com/bruceblink/personal-agent-platform/pull/63)、[#64](https://github.com/bruceblink/personal-agent-platform/pull/64) 与 Ramag [#45](https://github.com/bruceblink/ramag-platform/pull/45)、[#47](https://github.com/bruceblink/ramag-platform/pull/47) 已合并。固定回读基线 PAP [47730b435c5a64e55f335987a4e9851bd1b1e07a](https://github.com/bruceblink/personal-agent-platform/commit/47730b435c5a64e55f335987a4e9851bd1b1e07a)、Ramag [521f09992b265f01bb107d6e93e8c2290cf1e1fe](https://github.com/bruceblink/ramag-platform/commit/521f09992b265f01bb107d6e93e8c2290cf1e1fe)；两份权威计划、README、架构设计及 J0–J7 依赖一致。PAP #61 受测 b797d6766fd7c5c75b7ba47c07012c695252d91d 的 [Rust CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49065261260) 五作业及 [Desktop CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49065261290) 两作业全部成功；真实 Launcher 和完整 S4-B 仍未验收。Ramag #46 受测 6bee18590234b3c382d04c149f2c42c54611e0a1 的 [主线 CI](https://github.com/bruceblink/ramag-platform/actions/runs/49067652576) 四作业全部成功，三个平台 Kafka 64 项回归各通过，#44/#46 P2 已关闭。CI 证据仅对应各自受测 SHA；后续纯文档不触发新 CI，不是 Release SHA 证据。

### 7.1 2026-12-13 配对关闭核验

双方已回读各自 `origin/main`，核对下列关闭提交均为主线祖先，且两份第 7 节中的设计基线和关闭记录一致。J0/0.2 的设计与计划验收已关闭。协议字段及跨仓库测试向量留到 J3 确定。

- PAP [0485e6d](https://github.com/bruceblink/personal-agent-platform/commit/0485e6da3830409a7a0e79baa58f78b4417c425f)，核对时主线为 `2c5542e4bb801e5769cc8ff6898a3e1f905ed742`。
- Ramag [f9012b3c](https://github.com/bruceblink/ramag-platform/commit/f9012b3c9496542b202d63bf885da733a81a2333)，核对时主线为 `0f292dbfea7d5154c83b2d2010428b48b24b376f`。

J1 两边独立验收。PAP 继续 S4-B，Ramag 已完成 0.11.0 发布及在途维护收口，证据见[主线开发计划](01-development-plan.md#47-发布维护)。各自记录受测提交、平台、命令、实际输入与结果、失败路径、回收证据及未验证项。联合状态以两边实际结果为准，任一侧缺少证据时 J1 保持未完成。
