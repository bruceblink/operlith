# Ramag Platform — PAP Desktop Worker 集成设计

- 日期：2026-12-13
- 联合设计：J0/0.2，设计与计划验收通过；双方配对关闭记录均合并回读后正式关闭。不代表真实 Agent 接入或远程执行已实现。
- 权威联合决策：[PAP ADR 0009](https://github.com/bruceblink/personal-agent-platform/blob/main/docs/adr/0009-ramag-desktop-worker-integration.md)（[PAP #63](https://github.com/bruceblink/personal-agent-platform/pull/63) 已合并）。
- 本文仅描述 Ramag 实施设计与验收边界，不是第二份开发计划；执行顺序以 [01-development-plan.md](01-development-plan.md) 为准。当前 0.11.0 发布、在途维护及全部已有验收不回退。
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

J1-A：ramag.system.get_metrics，复用 ramag-infra-system 的 HostCollector/SamplingService 有界快照；只返回 CPU/内存摘要、采集时间、可用性，不包含进程命令行、环境变量、主机秘密或温度驱动启用。验证取消/截止时间和采集线程实际退出；如果系统采集无法抢占，明确未完成回收，不假称 Cancelled。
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

J1 验收建议：精确 cargo test/check/clippy 目标随实现确定；CI 不需要引入全量 GPUI 以验证 headless 合同，保留现有仓库 CI；实际系统采集与临时 Git fixture 记录输入、结果、时间、预算、操作系统、前后文件状态和取消/回收。负向覆盖未知能力、错误资源、过期/撤销、超限、超时、数据拒绝、插件绕过、任意路径、未获授权连接及敏感输出。J1 不依赖 PAP 已实现真实 Worker；J4 之前不得接入真实用户设备。对取消或单所有者 IPC 不能证明安全的功能保持禁用。

## 7. 计划变更与冲突控制

唯一实施队列仍为 01-development-plan.md；已同步 Capability First 主线及授权协议例外，保留历史、在途维护、0.11.0 发布门禁、独立进程/存储/凭据和发布。原候选先归档、不提前执行的历史决策见合并 PR #45。完成的 J0 移出当前队列，证据保留在本节和基线说明。

2026-12-13 联合 J0 验收（设计版本 J0/0.2，非 wire v1）：PAP [#63](https://github.com/bruceblink/personal-agent-platform/pull/63)、[#64](https://github.com/bruceblink/personal-agent-platform/pull/64) 与 Ramag [#45](https://github.com/bruceblink/ramag-platform/pull/45)、[#47](https://github.com/bruceblink/ramag-platform/pull/47) 已合并。固定回读基线 PAP [47730b435c5a64e55f335987a4e9851bd1b1e07a](https://github.com/bruceblink/personal-agent-platform/commit/47730b435c5a64e55f335987a4e9851bd1b1e07a)、Ramag [521f09992b265f01bb107d6e93e8c2290cf1e1fe](https://github.com/bruceblink/ramag-platform/commit/521f09992b265f01bb107d6e93e8c2290cf1e1fe)；两份权威计划、README、架构设计及 J0–J7 依赖一致。PAP #61 受测 b797d6766fd7c5c75b7ba47c07012c695252d91d 的 [Rust CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49065261260) 五作业及 [Desktop CI](https://github.com/bruceblink/personal-agent-platform/actions/runs/49065261290) 两作业全部成功；真实 Launcher 和完整 S4-B 仍未验收。Ramag #46 受测 6bee18590234b3c382d04c149f2c42c54611e0a1 的 [主线 CI](https://github.com/bruceblink/ramag-platform/actions/runs/49067652576) 四作业全部成功，三个平台 Kafka 64 项回归各通过，#44/#46 P2 已关闭。CI 证据仅对应各自受测 SHA；后续纯文档不触发新 CI，不是 Release SHA 证据。

PAP #65 为独立发布预检候选，不涉及本次计划/架构/README。Ramag Sprite 未推送 04b9bcf253349a48acc6ac85632af6cb07809e84 维护候选只在历史区域追加计划记录，原分支和工作树保留，后续须基于新 main 同步。J0 设计与计划验收通过，以本次两仓库配对关闭记录均合并并回读一致为正式关闭条件。Ramag 0.11.0 发布及在途维护仍未关闭，不提前启动 J1 实现；PAP Phase 1 按既有前置独立推进。未冻结 wire 协议、未开放真实设备、生产资源、Computer Use 或发布授权。回滚仅撤销本次状态登记，保留原设计、实现和历史验收。
