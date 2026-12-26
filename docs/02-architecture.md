# Operlith 架构说明（现行 Operlith 内核兼容基线）

## 设计目标

1. **可扩展**：支持 MySQL、PostgreSQL、SQLite、Redis、MongoDB、Git、SSH/SFTP、对象存储和 Docker 等现有工具；Kubernetes 当前只有连接模型，资源查询尚未实现。
2. **可演化**：未来加入新工具（不只是数据库）不需要重构 domain / app 层
3. **可测试**：核心业务逻辑能脱离 GUI 单独测试
4. **可维护**：模块边界清晰，依赖方向单一

## 独立开发者工作站架构

VNext 重设计以 [产品设计与参考源码研究](10-vnext-product-design.md) 为设计输入；下文描述现行实现和必须验证的领域边界。现有界面只作回归基线，不限定 VNext 视觉或工具布局。

**决策（2026-12-25）**：Operlith 是面向独立开发者的本地工作站，同时服务人类和 AI。它不是个人 Agent 调度平台、通用模型运行器，也不属于 PAP 体系。用户不需要安装或连接 PAP、其他管理平台或者云服务即可使用 Operlith。PAP 仅可作为外部客户端，通过通用能力接口和明确本地授权访问。现行原生工具是功能与可靠性基线，VNext 允许重新设计完整界面和工具工作流。人类使用不依赖 AI；不将产品重写为通用 Agent。

### 已有实现与边界（源码证据）

本次只读核对固定提交 [`254a4b61c3273624b43ee19d8584b318419e37ef`](https://github.com/bruceblink/operlith/commit/254a4b61c3273624b43ee19d8584b318419e37ef)，workspace 0.11.0。本次文档未新增运行实验，不将历史编译或 fixture 证据记为当前生产验收。

- [Cargo.toml](../Cargo.toml) 包含 37 个 workspace crate，以 Rust 2024、GPUI Kit 1.0 系列及领域层、应用层、工具层、基础设施分层组织。未声明 PAP 运行时依赖。
- [operlith-bin/src/main.rs](../crates/operlith-bin/src/main.rs) 及 [composition.rs](../crates/operlith-bin/src/composition.rs) 是目前 GUI 装配根，构造独立业务服务与驱动，共用 `Arc<dyn Storage>`，启动时注册静态插件。没有已交付的通用 Headless/API/MCP 组合根；插件 helper 不能等同能力服务器。
- [ToolRegistry](../crates/operlith-app/src/tool_registry.rs) 管理工具对象、启用状态、首页/侧栏可见性与顺序；[StaticPluginHost](../crates/operlith-app/src/plugin_host.rs) 管理插件生命周期和宿主权限。可见性或插件权限不等同于 AI 调用许可。
- [operlith-app/src/usecases](../crates/operlith-app/src/usecases) 编排数据库连接、API、Kafka、MQTT、容器、对象存储、Redis、MongoDB、SSH、剪贴板等业务；[domain traits](../crates/operlith-domain/src/traits) 保留专用领域接口语义。部分工具的交互状态与操作仍在 GUI 层，按实际调用链逐项抽取，不能假定每项均可直接 Headless。
- [operlith-infra-storage](../crates/operlith-infra-storage/src) 使用 redb、加密记录和系统密钥库；缺失原密钥时不应重置用户数据库。现有正常用户存储由 GUI 组合根持有，不能创建第二份独立写入者。
- [系统摘要源](../crates/operlith-infra-system/src/summary.rs) 与 [Linux 本地准入原型](../crates/operlith-infra-system/src/summary/invocation.rs) 提供有限 CPU/内存摘要及执行测试程序，不是生产 API。既有 Linux/Windows/macOS 采样证据、固定密封执行和回收实验见[本地能力安全规范](09-local-capability-security.md#j1-a-确切证据与未验收条件)。完整生产身份、持续保管、真实取消和所有后代回收尚未验收。
- [历史性能报告](08-performance.md) 区分数据量、操作时延、编译与真实窗口；[UI 验收规范](04-ui-acceptance-standard.md) 已要求区别原生窗口与 Headless GPUI、平台提交与可见反馈。本轮仅引用其历史方法。

### 目标组件与依赖（设计建议，尚未全部实现）

```text
人类 GPUI 工作台       本机 CLI/API       MCP / AI 客户端
     │                     │                  │
     └──────同一版本化能力门面、授权与本地资源解析──────┘
                             │
               预算、审计、执行生命周期、结果出站
                             │
              operlith-app 用例 / operlith-domain 领域接口
                             │
               专用驱动、宿主资源、加密本地存储
```

GUI 保留原生交互与高度专业化的工作台；它不是单纯 CLI 包装器。能力层负责统一业务语义，但不是统一所有 Driver。继续复用既有业务用例、领域接口、数据保护和独立 runtime；能力门面逐项形成，不建立空抽象或一次迁移全部工具。

- **能力注册**：稳定能力 ID、整数合同版本、输入/输出 Schema、资源种类、权限和副作用、敏感度、字节/时间/并发预算、取消能力及平台可用性。发现接口仅返回本主体允许的元数据。未实现、未授权、资源冲突或平台不可用须返回结构化错误。
- **统一调用**：可信状态解析资源句柄与代次，核对请求版本、参数、主体、审批和到期状态，在副作用前重新核验授权。GUI、CLI、本机 API、MCP 不能因入口不同而扩大权限；AI 调用主体与用户手工操作分别授权。记录请求关联 ID、能力版本、资源句柄、策略决定、结果摘要、实际终态和资源回收证据。输出截断须在有界读取边界内实施。
- **本机入口**：CLI 优先 JSON、明确退出码和稳定能力标识；本地 API 先采用本机 IPC 与独立身份认证。Unix 私有 socket/peer credentials、Windows 用户限定命名管道/ACL 为待验候选；不把同一 OS 用户身份等同 AI 授权。MCP 先以 stdio 适配相同能力合同，不默认开启 HTTP、网络监听或远程发现。任何外部客户端只能消费已验收并明确授权的公开接口。
- **进程与资源**：保持现有 GPUI smol、独立 Tokio、同步 worker 分层；无 GUI 原型先使用独立临时数据。正式目标为一个可靠的本地 Runtime 所有者，先验证启动竞争、锁、IPC、休眠/退出、崩溃恢复、密钥恢复及现有配置回读，再迁移正常工作站存储。禁止第二个进程写入同一 redb 或复制真实用户库作为默认兼容方案。隔离执行器逐平台验证可信安装、唯一 owner、最小权限、实际取消、回收及未知状态处理。
- **数据与凭据**：本地优先，Operlith 独立拥有配置、历史、资源、审计、审批和加密凭据；业务凭据只由必要驱动消费，不返回到模型或其他客户端。模型输入和工具输出可能不可信，不因结果内容自动执行指令。数据出站与本地执行授权分别判定，默认关闭。撤销授权、代次变化、失效的任务领取锁或资源不明时拒绝。任何未确定副作用的中断记录 OutcomeUnknown，不自动重放非幂等操作；取消意图不能替代实际回收证据。
- **独立发布**：版本、安装、离线运行、配置迁移、回滚、凭据和运行时均由 Operlith 管理。外部客户端故障或不存在不影响人类使用或本地测试/发布。PAP 可使用与其他客户端相同的授权能力；如以后需要特有协议适配，必须先完成独立接口规范和安全审查，保持可卸载、默认关闭，不把其他项目阶段或账号作为本地前置。

### 现有工具与逐项能力开放

当前的全功能 GUI 保留。AI 接入是按具体工作流开放能力，不等于将 UI 全部公开。

- 系统监控：先验证仅 CPU/内存摘要的本地能力，不访问完整进程列表、用户名、设备、磁盘、网络或温度驱动；GPU、其他硬件指标未授权不采集。系统采样源三平台存在，但调用、真实执行和取消各自验收。
- Git：先隔离仓库 status，再评估限定范围的 Diff；可信 RepoId 与代次，验证路径替换、Git 配置、外部 helper、继承环境、网络与写入副作用。提交、推送、Rebase 等须另行审批和恢复设计。
- 数据库：先专用测试库与最小权限元数据查询；不把任意 SQL、UDF 或 `EXPLAIN ANALYZE` 当成可安全读取。事务、写入、同步及导出分别建模。
- API、Kafka、MQTT、对象存储、容器：读取请求或消费也可能改变远端状态；逐项验证网络目标、凭据、消费位点、覆盖、配额、取消和资源控制。未验证时不暴露。
- SSH/SFTP、PTY、剪贴板及插件：远程命令、路径访问、屏幕和剪贴板内容敏感；默认外部不可见。不自动暴露原生终端、任意文件、运行第三方插件、系统提权或桌面控制。

### 质量与界面技术路线

实际验收以[唯一主线开发计划](01-development-plan.md)、[UI 验收规范](04-ui-acceptance-standard.md)和[桌面发布规范](06-desktop-release.md)为准。

- 独立性：不安装或启动 PAP、无云登录，验证本机启动、各保留工作台、离线持久回读；外部客户端未连接、失效、超时或撤销时 GUI 仍可使用。新能力等价请求、未授权、超限一字节、重复、错版本/资源代次、并发饱和、执行中取消、进程和存储故障均须有真实或明确标注的合成证据；不能以合成替代生产回收。
- 原生界面：当前发布版使用 GPUI Kit；V1 通过实际比较选择新框架，验收 macOS Apple Silicon、Windows x64 和 Linux x86_64 的实际支持范围。通过真实窗口验证输入法、键盘、焦点、DPI、多显示器、布局、数据虚拟化和无障碍，不以编译、Headless 或 Present 提交等同可见反馈。
- 资源与 GPU：同一固定提交、Release profile、操作系统/硬件、驱动、分辨率、缩放、主题、测试数据与重复次数。分别报告冷/热启动、空闲 CPU、进程 RSS/峰值、线程与子进程数、可用的 GPU 内存/利用率及帧时间、点击到可见反馈 p50/p95/p99、任务取消至资源实际回收时间。使用系统提供的 GPU/显示跟踪或同步录像；环境无权限、GPU 不可见或无原生窗口则记录未测，绝不填零或用软件渲染代替。资源增长和可见反馈回归用同硬件重复测量并保留原始分布，预算由 baseline 明确后冻结，不捏造 SLA。
- Rune：仅独立可行性研究，不预设迁移。固定上游提交和锁定依赖；用同一数据集、交互脚本、Release 配置和实际平台，对照 GPUI 与 Rune 的大数据虚拟表、编辑器/终端、图表和中文输入、焦点/辅助技术、GPU 与资源表，记录可见性和打包/恢复差异。只有实际优势和功能等价、迁移成本及许可证可接受，才提交独立 ADR 分阶段决定迁移；没有证据保持 GPUI。

## 架构思想

**Clean Architecture 务实版**——保留分层与依赖方向铁律，不强求 4 层、不每个 use case 都拆 Input/Output Port、不引入过度间接层。

### 分层与依赖方向

```text
operlith-bin（组合根）
├── operlith-ui、operlith-tool-*（视图）
├── operlith-infra-*（基础设施）
├── operlith-terminal（内嵌终端）
└── operlith-app（用例与插件宿主）
    └── operlith-domain（模型与接口）
```

此图展示启动时的装配分组，不表示全部 crate 依赖。Tool 通过 App 编排业务，Infra 实现领域接口；
SQL、KV、文档、Git、SSH 和剪贴板各自保留专用接口。具体 crate、驱动和存储职责见下文。
图中保留分组关系，避免把全部 crate 和长说明挤在同一张 A4 图中。

### 铁律

1. **依赖方向单一**：永远向内/向下，禁止反向依赖
2. **Domain 边界**：不依赖 GUI、数据库驱动或具体基础设施；基础工具依赖以 `operlith-domain/Cargo.toml` 为准
3. **接口先于实现**：跨层调用通过 Domain 定义的 trait（`Driver` / `KvDriver` / `DocDriver` / `GitDriver` / `SshDriver` / `JumpServerDriver` / `ClipboardDriver` / `Storage` / `Tool`）

## Crate 详解

### `operlith-domain`（核心）

**职责**：定义实体 + trait 抽象。

**关键内容**：
- `entities/`：数据库连接与结果、Redis / MongoDB 数据模型、Git 仓库模型、SSH 配置与传输、JumpServer 资源、剪贴条目、ID 转换配置等
- `traits/`：`Driver`（SQL）、`KvDriver`（Redis）、`DocDriver`（MongoDB）、`GitDriver`（Git）、`SshDriver`、`JumpServerDriver`、`ClipboardDriver`、`ObjectStorageDriver`、`Storage`、`Tool`
- `error.rs`：统一错误 `DomainError`

**为什么不让 `Driver` 涵盖一切**：SQL / KV / 文档 / Git / SSH 等后端的方法集差异大（`execute` vs `get_value` vs `find` vs `commit` vs `list_directory`），强合并会让一侧充斥 NotImplemented，破坏语义清晰度。

### `operlith-app`（应用层）

**职责**：编排 Domain trait 完成业务用例。

**关键内容**：
- `ConnectionService`：SQL 侧 facade，按 `config.driver` 分发到 MySQL、PostgreSQL 或 SQLite
- `RedisService`：Redis 侧 facade
- `MongoService`：MongoDB 侧 facade（连接 CRUD + 文档操作 + 查询历史，与 SQL 共用同一张 history 表）
- `SshService`：SSH 配置、连接测试、SFTP、传输队列与 JumpServer 导入编排
- `ObjectStorageService`：COS/OSS/S3 兼容账号生命周期、必填 Bucket 挂载验证、对象分页、只读限制、传输队列与加密工作区
- `DataSyncService`：MySQL、PostgreSQL、Redis 与 MongoDB 同类型连接的数据同步、预检、范围检查与结果汇总
- `UpdateService`：版本比较、平台产物选择、更新下载状态与取消编排
- `id_conversion`：结果搜索使用的双向 ID 转换，隔离内置算法和外部进程边界
- `ToolRegistry`：管理已注册的 Tool

### `operlith-infra-sql-shared`（SQL 共享层）

**职责**：提供 MySQL、PostgreSQL 和 SQLite 驱动共用的 SQL 执行、事务与连接池基础设施。

**关键内容**：
- `SqlBackend` trait：每个 driver 仅 impl 这一个，方言/取消 SQL/池构造/row 解码全在这里
- `impl_driver_for!` 宏：一行从 `SqlBackend` 生成 Domain `Driver` 实现
- `runtime.rs`：所有 SQL driver 共用的 tokio multi-thread runtime（2 worker）
- `pool.rs`：泛型 `PoolCache<Db>`
- `sql.rs`：多语句切分、LIMIT 注入

共享层复用 SQL 执行和错误映射；各驱动保留自己的方言、类型、连接和取消行为。

### `operlith-infra-mysql` / `operlith-infra-postgres` / `operlith-infra-sqlite`

分别实现 `SqlBackend`。MySQL 用反引号和 `KILL QUERY`，PostgreSQL 用双引号和 `pg_cancel_backend(pid)`；SQLite 使用本地数据库文件，并明确报告不支持跨连接远程查询取消。

### `operlith-infra-redis`

实现 `KvDriver`，封装 redis-rs 的 `aio::ConnectionManager`（自动重连）。

**连接缓存按 `(ConnectionId, db)` 维度**——Redis SELECT 是连接级状态，不能跨 db 复用。

**独立 tokio runtime**：与 SQL 共享会让 SQL 长查询挤占 Redis Pub/Sub 流。

### `operlith-infra-mongodb`

实现 `DocDriver`，封装 mongodb 官方驱动（`Client` 自带连接池 + 自动重连，clone 仅是 Arc 复制）。

**连接缓存按 `ConnectionId` 维度**——与 SQL 一致，**不像** Redis 要带 db：MongoDB 的 db 切换是命令级而非连接级。

**BSON ↔ Extended JSON 双向映射**：文档统一用 `serde_json::Value`，`types.rs` 负责 `ObjectId → {"$oid"}` / `Decimal128 → {"$numberDecimal"}` / `DateTime → {"$date"}` 等转换。

**独立 tokio runtime**：桥接形态同 Redis，避免某类数据库的长查询挤占其它类的查询。

### `operlith-infra-git`

实现 `GitDriver`：[`gix`](https://github.com/Byron/gitoxide) 负责仓库发现，status / diff / log / 分支与写操作复用系统 Git，保证与用户 Git 配置和凭据链兼容。

**同步 → async 桥接**：固定上限的 worker pool + `futures::oneshot` 派发，避免高频刷新反复创建线程，**不需要 tokio**。

**仓库路径与写锁按 `RepoId` 缓存**；只串行化写操作，status / 分支等只读查询可并发执行。文件监听优先走路径级 status，只有 Git refs 变化才刷新分支。

### `operlith-infra-ssh` / `operlith-terminal`

`operlith-infra-ssh` 实现 `SshDriver` 与 `JumpServerDriver`。终端命令和主机校验复用系统 OpenSSH；结构化文件操作通过 SFTP 会话完成，上传下载使用临时目标与提交阶段，避免失败时直接破坏原文件。SSH 使用独立 Tokio runtime，避免终端、目录读取和传输任务占用数据库 runtime。

`operlith-terminal` 是不依赖具体 SSH 后端的 GPUI 终端组件，负责 ANSI 状态、终端快照、键盘序列编码和绘制。工具层只负责终端生命周期与 SSH 进程 IO 桥接。

生产 SSH 配置当前只在领域层和基础设施层禁止 SFTP 写操作；终端命令仍由远端账号权限约束。更严格的低影响诊断模式仍属于独立设计目标，不能与现状混同。

### `operlith-infra-clipboard`

实现 `ClipboardDriver`，对接 macOS / Windows 系统剪贴板与来源应用。采集开关、全局热键和历史清理由应用层与全局设置统一编排；正文和媒体通过 `Storage` 加密持久化。

### `operlith-infra-storage`

实现 `Storage` trait：数据库连接、SSH 配置、查询历史、偏好 KV、Git 仓库列表、云对象存储账号与剪贴历史。

对象存储账号、每账号工作区偏好和全局会话偏好使用同一主密钥加密；账号删除通过单事务同时删除账号记录和对应的每账号工作区偏好，全局会话在 UI 保存或下次恢复时过滤已删除账号。

### `operlith-infra-object-storage`

对象存储基础设施只负责已配置 Bucket 的数据面操作，不请求账号级列桶 API。`OperatorCache` 使用 OpenDAL 访问 Bucket 内对象；COS/OSS Endpoint 根据服务商和 Region 生成，并通过官方 HTTPS 域名白名单校验。S3 兼容账号使用用户提供的 Endpoint；远程地址必须使用 HTTPS，本机回环地址允许 HTTP，OpenDAL 默认使用 path-style 请求。OSS 数据面通过受限 Reqwest transport 明确使用 V4 签名。HTTP 统一使用 `rustls-no-provider`，由 `operlith-bin` 组合根在创建任何 Reqwest Client 前安装进程级 `ring` Provider，不引入 OpenSSL 或 AWS-LC。

该 Crate 持有 2 worker 的独立 Tokio runtime、最多 32 个 Operator 的 LRU 缓存和有 TTL 的 Operlith 游标缓存。传输使用临时文件提交；Windows 覆盖下载通过 `MoveFileExW` 原子替换，避免先删除旧文件形成数据丢失窗口。关闭应用时由 `ObjectStorageService::shutdown` 有界停止 runtime。

### `operlith-infra-update`

通过 GitHub Release 更新清单检查新版本，按当前平台选择产物并流式下载。更新清单、标签、资产名称、下载域名、文件大小和 SHA-256 均在下载时校验；下载写入专用缓存的临时文件，完成校验后再保存为安装包，取消或失败会清理不完整文件。

可选的 BSDIFF40 差分只使用本机缓存中版本和平台匹配的旧安装包。驱动校验旧包与补丁，
重建后再校验完整安装包。差分不可用时回退完整下载；安装由用户确认。检测周期、缓存限制和发布条件见[桌面端构建与发布](06-desktop-release.md#更新检测与下载)。

#### 跨程序复用评估（历史记录）

本节保留历史公共更新库评估。当前不安排跨项目公共库抽取或共享插件协议。Operlith 负责本仓库的原生桌面主产品。

可以提取通用更新库，但现有 `operlith-infra-update` 还不能直接供其他程序使用。它依赖
`operlith-domain` 的实体、错误类型和 `UpdateDriver`；GitHub 仓库、`Operlith` 安装包名称、
缓存目录和 User-Agent 也固定在当前实现中。`operlith-app` 另外负责平台包选择、自动检测
频率和设置持久化，关于页负责显示及用户操作。

| 方案 | 适用范围 | 对当前发布流程的影响 |
|---|---|---|
| 提取现有更新库 | 保留目前的清单、完整包校验和可选差分；由调用程序提供仓库、版本、平台资产名和缓存目录 | 需要把清单和补丁生成脚本一起整理为可复用的发布工具；Operlith 通过适配层保留现有行为 |
| [`self_update`](https://github.com/jaemk/self_update) | 支持多个发布来源，提供检查和替换可执行文件的能力 | 需要核对本项目安装包、清单、进度、取消及 BSDIFF 差分是否能满足要求；不能仅凭能检查版本认定可直接替换 |
| [Velopack](https://docs.velopack.io/) | 提供打包、安装和差分更新流程，也提供 Rust 接口 | 使用其包和发布索引，需要重新评估现有安装器、构建、迁移及各平台验收 |

建议先以当前 GitHub Release 清单和“下载已校验的安装包”为边界，评估提取一个独立库：

- 公共库提供稳定版本检查、资产下载、进度与取消、SHA-256 校验、可选差分重建和完整包回退。
- 调用方提供应用标识、仓库、当前版本、目标资产名称和缓存目录。更新来源必须限制为预期的 HTTPS 地址及可信下载跳转。
- 公共库使用独立的数据与错误类型，不依赖 Operlith 的领域层、数据库或 GPUI。库对外暴露异步接口；Operlith 适配层负责接入现有运行时。
- 计划任务、自动检测开关、检查间隔、界面文案、安装确认和安装器执行由各程序负责。公共库不默认覆盖运行中的程序。
- 差分发布工具应支持调用程序的资产名称和清单；没有匹配旧包或补丁不可用时下载完整包。首次接入的其他程序需要生成兼容的清单和可选补丁。
- 以两个不同应用标识和缓存目录验证隔离，覆盖旧清单、完整下载、差分重建、失败回退、取消、损坏文件和三平台构建。Operlith 还需保留现有真实窗口及发布验收。

当前实现继承仓库的 `GPL-3.0-only` 许可证。独立发布前应先核对代码授权与目标许可证，
再决定包名、版本和发布位置。本节是可行性评估，不代表公共库已经实现或发布。
外部工具产品与本仓库的独立边界仍按[主线开发计划](01-development-plan.md#2-产品范围与固定边界)执行。

### `operlith-tool-object-storage`

GPUI 视图提供账号搜索、加密会话恢复、必填 Bucket 挂载、地域分组、当前目录名称筛选、加密收藏路径、对象元数据详情、悬浮传输进度、多任务取消和覆盖确认。对象列表通过 `uniform_list` 行级虚拟化；上传、下载和删除按 OpenDAL 实际能力门控。OpenDAL 不可无损表示的远端 Key 仍可见，但所有数据面操作按钮均禁用。

**安全**：
- 主密钥由 `keyring` crate 以 `operlith` / `master-key` 存入 macOS Keychain / Windows Credential Manager，首次启动自动生成
- 数据库和 SSH 密码字段用 `aes-gcm` 加密后才落 redb
- 测试通过 `open_with_key(&path, &key)` 注入固定密钥，不污染真实系统凭据库

需要持久化的服务由组合根注入同一个 `Storage` 实例。数据库连接按 `DriverKind` 过滤，SSH 配置、Git 仓库和剪贴历史使用各自的存储表。

### `operlith-tool-container`

Docker 引擎（Docker Engine）负责容器、镜像、网络和数据卷；镜像仓库（Registry v2）负责仓库、标签和镜像清单。二者使用不同的服务与连接配置。
容器界面通过 `ContainerService` 调用 `DockerDriver`，并通过 `ContainerRegistryService` 调用 `RegistryHttpDriver`。Docker 引擎执行镜像拉取和推送；Registry 适配器负责有界只读查询。

```mermaid
flowchart TB
    User[用户] --> ToolUI[容器管理界面]
    subgraph Services[应用服务]
        direction LR
        App[ContainerService]
        RegistryApp["ContainerRegistry<br/>Service"]
    end
    subgraph Drivers[基础设施适配器]
        direction LR
        Docker[DockerDriver]
        RegistryDriver[RegistryHttpDriver]
    end
    subgraph Endpoints[外部服务]
        direction LR
        Engine[Docker Engine]
        Registry[Registry v2]
    end
    ToolUI --> App
    ToolUI --> RegistryApp
    App --> Docker
    RegistryApp --> RegistryDriver
    Docker --> Engine
    RegistryDriver --> Registry
    Engine -->|镜像拉取与推送| Registry
```

Docker 地址支持本机 socket、Windows named pipe、SSH 或 HTTPS；远程 TCP 不允许明文。Registry 分页链接必须与配置端点同源，仓库、标签和响应大小有上限。
Docker 与 Kubernetes 使用不同的平台模型和连接字段：Docker 配置拒绝 Kubernetes 字段，Kubernetes 配置必须带 context；当前没有 Kubernetes 查询适配器，应用层明确返回未实现。
Docker、Registry 和 UI 测试分别记录证据；没有本机服务时不能将模拟结果写成真实服务验收。未实现的写操作或集群扩展不会自动排入开发计划。

### `operlith-tool-dbclient`

DB Client 主视图（SQL + Redis + MongoDB 共用入口）。新建连接表单内通过 driver 选择器决定路径，按 `DriverKind` 分发到 `SessionEntity::Sql`（MySQL + Postgres 共用 `ConnectionSession`）/ `SessionEntity::Redis` / `SessionEntity::Mongo`（装载 `operlith-tool-mongodb` 的视图）。

包含：连接列表、连接表单、表树、SQL 编辑器（含补全）、查询面板、结果集表格（行内编辑 / 排序 / 过滤 / 导出）、查询历史。

### `operlith-tool-redis`

Redis 专属视图：DB 切换、Key 树（Trie 命名空间分组 + uniform_list 行级虚拟化）、Key 详情（按 6 类型分发渲染：String / List / Hash / Set / ZSet / Stream）、新建 Key 对话框。

### `operlith-tool-mongodb`

MongoDB 专属视图，由 dbclient 在 `SessionEntity::Mongo` 装载（**非独立 Tool**）。左 collection 树（Database → Collection 双层）+ 右多 Tab 查询面板。runCommand 风格 JSON 编辑器（`{"find":..., "filter":...}` / `{"aggregate":..., "pipeline":[...]}`），文档结果表格化（嵌套 object 扁平化为 dotted path）。提供 `RunMongoQuery` / `NewMongoQueryTab` / `FormatMongoJson` / `ToggleMongoEditor` 四个 Action，靠 `KeyContext` 复用 SQL 键位而不冲突。

### `operlith-tool-vcs`

Git 客户端，IDEA 风格三栏布局：仓库管理页 / 工作区（Changes / Project Files / Stash）/ 历史日志 / Commit 详情 / Diff 视图（unified + split）/ Blame / Reflog / 冲突编辑器 / Interactive Rebase。

### `operlith-tool-ssh`

SSH 管理视图：连接列表与 SSH 命令解析、JumpServer 资源导入、内嵌多终端、SFTP 目录浏览、文件预览与编辑、上传下载及传输队列。一个连接对应一个独立工作区；终端和分栏状态不在不同连接间共享。

### `operlith-tool-clipboard`

剪贴历史列表与详情视图。工具是否注册为可见入口由全局设置控制；关闭时同时停止后台采集并释放全局热键。

### `operlith-ui`

主壳：`Shell`（左 ActivityBar + 中央 Tool 视图）、`HomeView`（首页）、主题（VSCode 风暗/亮色板）、`OperlithAssets`（rust-embed 内嵌 svg + `gpui_kit::assets::Assets` 兜底）。

### `operlith-bin`（主入口）

依赖注入中心：
1. `logging::init`：默认 `info`（可用 `RUST_LOG` 覆盖），stderr + 文件双路输出；日志超过 10 MiB 时保留一份滚动备份
2. `build_connection_service`：装配 `MysqlDriver`、`PostgresDriver`、`SqliteDriver` 和 `RedbStorage`
3. `build_redis_service` / `build_mongo_service`：分别装配 `RedisDriver` / `MongoDriver`，复用同一 Storage
4. `build_plugin_host_with_storage`：注册并初始化数据库、API、Kafka、MQTT、Git、SSH、对象存储、容器和系统监控插件；支持平台还注册剪贴板插件
5. `app.on_reopen`：macOS 无窗口时从 Dock 重开；Windows 走系统托盘常驻（关窗采集不停，托盘唤回/退出；托盘安装失败回退关窗即退）+ 单实例（双开唤起已有实例）
6. `cx.bind_keys`：使用 GPUI `secondary-*` 注册跨平台主修饰键（macOS Command / Windows Ctrl）

## 关键技术决策

### 1) 多 Runtime 桥接

GPUI 内部用 smol，sqlx / redis-rs / mongodb / SSH 基础设施依赖 tokio，**直接调用会 panic**（找不到 tokio reactor）。数据库类型和 SSH 各自持有独立 runtime，避免长查询、长连接或文件传输互相挤占任务线程。

| Runtime | 用途 | 来源 |
|---------|------|------|
| smol | UI 事件循环 | GPUI 内部 |
| tokio (SQL) | sqlx 查询 | `operlith-infra-sql-shared::runtime`（MySQL、PostgreSQL 和 SQLite 共用，2 worker） |
| tokio (Redis) | redis-rs 操作 | `operlith-infra-redis::runtime`（独立 2 worker） |
| tokio (MongoDB) | mongodb 文档操作 | `operlith-infra-mongodb::runtime`（独立 2 worker） |
| tokio (SSH) | SFTP、JumpServer 与传输任务 | `operlith-infra-ssh::runtime`（独立 3 worker） |
| tokio (Object Storage) | COS/OSS/S3 兼容对象访问与传输 | `operlith-infra-object-storage::runtime`（独立 2 worker） |
| std::thread | redb / 系统 Git 同步 API | `Storage` 与 `GitDriver` 各自的 `run_blocking` |

**为什么分开**：Redis Pub/Sub、SSH 会话与传输是长生命周期任务，不应被 SQL 长查询挤占；MongoDB 同理独立一份。同种类型 driver（如多个 SQL）共享则合理。

### 2) 通过 GPUI Kit 统一 UI 依赖

应用只直接依赖发布版 `gpui-kit`，GPUI、组件、Assets 和 Platform 分别通过 `gpui_kit`、`gpui_kit::component`、`gpui_kit::assets` 和 `gpui_kit::platform` 使用。`Cargo.lock` 中的 `gpui-component` 是 Kit 的传递依赖，不应重新加入 workspace manifest。

升级流程：先修改根 `gpui-kit` 版本或 feature，再运行 `cargo check --workspace --all-targets`、`cargo test --workspace --lib`、格式和 Clippy 检查，并补做真实 Windows/macOS 窗口验收。不要单独升级底层 `gpui` 或组件包，也不要用命名空间别名恢复旧 API。

### 3) `redis` crate features 缺一不可

```toml
features = ["aio", "tokio-comp", "tokio-rustls-comp", "tls-rustls-webpki-roots", "connection-manager"]
```

- 缺 `tokio-rustls-comp`：编译报 `connect_tcp_tls` 缺实现
- 缺 `connection-manager`：`PoolCache` 没有自动重连句柄

### 4) `mongodb` crate features 缺一不可

```toml
features = ["rustls-tls", "bson-2", "compat-3-3-0"]
```

- `bson-2`：与 workspace 单列的 `bson = "2"` 对齐，否则两份 bson 类型不互通（同 GPUI 双份 zed 的坑）
- `compat-3-3-0`：mongodb 3.3+ 强制要求显式接受的兼容性约束，缺了编译报错
- `rustls-tls`：走 rustls，与项目其它 TLS 选型一致，避免引入 openssl

### 5) Release Profile 极致优化

正式 Release 使用 `lto = "fat"`、`codegen-units = 1`、`panic = "abort"` 和 `strip = true`。这些选项会增加构建时间；实际性能和产物大小应按目标平台测量。

## 扩展边界

按 VNext 产品和用例取舍演进；新增业务能力须有明确范围，并先更新[主线开发计划](01-development-plan.md)。本项目不扩展外部浏览器工具产品，也不恢复重复桌面工作台。
插件接口、宿主注册和测试方法统一见[静态插件接口与开发手册](05-plugin-development-guide.md)。
SQL、KV、文档数据库和其他领域保留各自的接口语义，不为统一形式合并不兼容的驱动。

## 测试策略

| 层 | 测试类型 | 备注 |
|----|---------|------|
| Domain | 单元测试 | 纯 Rust 逻辑 |
| App | 单元测试 | 编排逻辑 |
| Infra（SQL / Redis / MongoDB） | 集成测试连真实 DB | 缺环境变量自动 skip |
| Infra（Object Storage） | XML/签名/缓存/传输单元测试 + 默认忽略的 COS/OSS/S3 兼容往返测试 | 真实测试要求专用 Bucket、Prefix 和显式环境变量；S3 兼容用例可使用本机 RustFS |
| Infra（Storage / Git） | 单元测试 + tempdir | 不依赖外部服务 |
| Infra（SSH） | 单元测试 + 可选 OpenSSH 集成测试 | 外部服务测试按环境跳过 |
| UI | GPUI 无头渲染与状态回归测试 + 手动验收 | 覆盖关键布局、焦点和交互状态 |

仓库已配置 Windows / macOS 桌面打包发布工作流；常规提交前检查应在本地运行 `cargo fmt-check`、`cargo check-all`、`cargo clippy-all`、`cargo test-all`。数据库集成测试需配置 `OPERLITH_TEST_*` 环境变量；SSH 集成测试需要可用的 OpenSSH 测试端点。

## 参考资料

- [Clean Architecture by Robert Martin](https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html)
- [zed-industries/zed](https://github.com/zed-industries/zed) — GPUI 框架来源
- [gpui-kit](https://github.com/longbridge/gpui-kit) — 应用侧 GPUI 聚合依赖和 UI 组件入口
- [gitoxide](https://github.com/Byron/gitoxide) — 纯 Rust Git 实现
- [mongo-rust-driver](https://github.com/mongodb/mongo-rust-driver) — MongoDB 官方 Rust 驱动
