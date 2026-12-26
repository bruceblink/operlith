# Ramag VNext：独立的人机共用本地开发者工作站

日期：2026-12-26。设计候选，不代表实现或验收完成。Ramag 基线：`86fb093a42e90f0007427d5018bbe91155a30cd3`。现行工作队列只在 [01-development-plan.md](01-development-plan.md) 维护。

## 产品定位与设计取舍

目标用户是需要在本机频繁诊断、连接、查询、编辑和交付软件的开发者、系统工程师及其获授权的 AI 客户端。不是把十余个工具拼成菜单，也不是全功能 IDE、Agent 编排平台或无约束远程控制器。PAP 不构成依赖。

VNext 允许重新设计全部 UI、信息架构、功能入口和工具工作流。旧界面、色板、排版及工具菜单不构成新设计的硬约束；现行可用版本继续独立维护，可靠的领域能力、驱动、数据保护和安全语义按实际合同保留、改造或替换。未验证的旧实现不自动成为新产品要求，不删除真实用户数据、存储或已发布资产。先交付新设计的垂直切片，再逐个替代，不一次性删空旧客户端。

## 固定源码研究：机制而非模仿

以下证据来自实际检出的完整提交与本地源码读取。本次未运行三个外部项目的程序、基准或原生窗口，因此没有跨产品速度结论。借鉴行为、架构机制与测量方法；不直接复制 AGPL 源码、图标或视觉资产；MIT 内容若未来再使用，单独核查具体文件许可证和保留通知。Ramag 当前 GPL-3.0-only，不更改许可证。

### Arke：大型目录与快速反馈

- `Koimsurai/Arke@87fbe97142b66ca3a69a6c699007eae14edc454b`，Cargo 声明 AGPL-3.0-only。
- [列表实际源码](https://github.com/Koimsurai/Arke/blob/87fbe97142b66ca3a69a6c699007eae14edc454b/crates/app/src/explorer/view/list.rs#L1178-L1222)：文件和网格使用 GPUI uniform_list，按可见行范围构造；保持滚动句柄。并非全量绘制。
- [排序实际源码](https://github.com/Koimsurai/Arke/blob/87fbe97142b66ca3a69a6c699007eae14edc454b/crates/app/src/explorer/sort_filter.rs#L220-L280)：后台排序带 generation/version 与当前排序条件校验；旧结果不覆盖新列表；文件夹大小递增时避免每条结果重排。
- [测量入口](https://github.com/Koimsurai/Arke/blob/87fbe97142b66ca3a69a6c699007eae14edc454b/crates/app/src/bench.rs) 和 [列表测量](https://github.com/Koimsurai/Arke/blob/87fbe97142b66ca3a69a6c699007eae14edc454b/crates/app/src/bench_list.rs)：提供测量代码；README 数字不作为 Ramag 实测。
- **设计建议：** Git/SFTP/对象存储对象导航共用清晰的面包屑、筛选、键盘、分栏与选择稳定性；后台工作有界，行级渐进更新，目录节点取消与代次隔离。不是为 Ramag 增造完整 Windows 文件管理器。

### Argus：实时诊断与 AI 读取

- `Ray-lea/Argus@d0b2cde1e01593b53fc82116d837f223a056379c`，Cargo 声明 AGPL-3.0-or-later。
- [视图模型](https://github.com/Ray-lea/Argus/blob/d0b2cde1e01593b53fc82116d837f223a056379c/crates/argus-view-logic/src/model/process_rows.rs#L40-L70)：以 Arc<Snapshot> 和索引组织进程行，避免每次 UI 更新全量克隆源数据。
- [表格实际渲染](https://github.com/Ray-lea/Argus/blob/d0b2cde1e01593b53fc82116d837f223a056379c/src-gpui/src/frontend/tables/body.rs#L19-L95)：可见范围构造、共享滚动；辅助技术启用时回到组件行。优化不应以牺牲无障碍为代价。
- [AI 入口](https://github.com/Ray-lea/Argus/blob/d0b2cde1e01593b53fc82116d837f223a056379c/crates/argus-app/src/automation.rs) 和 [协议校验](https://github.com/Ray-lea/Argus/blob/d0b2cde1e01593b53fc82116d837f223a056379c/crates/argus-app/src/automation/protocol.rs#L100-L170)：MCP stdio bridge 通过本地管道读取宿主已采样的数据；独立版本、查询约束和字段最小化，而非任意进程命令。
- **设计建议：** 系统监控以总览→趋势→进程/容器/网络明细→诊断结论为单一工作流；采样与 UI 呈现解耦；AI 读取相同有界采样，声明采样时刻、缺失和平台能力。关闭可选接入仍可正常使用 GUI。

### Tabletist：结构化数据库工作流

- `igor-alexandrov/tabletist@635505df1fa5bae7d0438f07386958f7bfcca84d`，Cargo 和 LICENSE 声明 MIT；实际 UI 使用 egui，不误称 GPUI。
- [网格源码](https://github.com/igor-alexandrov/tabletist/blob/635505df1fa5bae7d0438f07386958f7bfcca84d/src/ui/grid.rs#L1190-L1215) 与 [可见行及回收测试](https://github.com/igor-alexandrov/tabletist/blob/635505df1fa5bae7d0438f07386958f7bfcca84d/src/ui/grid.rs#L3601-L3645)：可见单元格检查、可见行构建数量与遗忘网格状态回收测试。
- [查询接入](https://github.com/igor-alexandrov/tabletist/blob/635505df1fa5bae7d0438f07386958f7bfcca84d/crates/tabletist-access/src/operations.rs#L1050-L1098)：先校验请求、应用限额和 read-only 解析，检查来源并有界返回；不能保障隐藏规则的引擎拒绝。
- [AI gateway](https://github.com/igor-alexandrov/tabletist/blob/635505df1fa5bae7d0438f07386958f7bfcca84d/crates/tabletist-core/src/backend/agents.rs)：独立数据库只读会话与 GUI 会话；连接钥匙由本地 keyring 取得；提案与人工批准关联。独立会话不是跳过数据库实际最小权限的理由。
- **设计建议：** 统一连接浏览、对象详情、SQL 编辑/取消、表格、数据写入预览、导出和任务状态；AI 查询与 GUI 采用共享语义但独立配额/会话，写入只先生成明确目标、差异和审批请求。

## 新信息架构和功能边界

- **工作空间（Home）**：按项目、环境、连接组织资源；快速打开、最近使用和收藏明确区分。新建工作空间离线可用。不存在已配置资源时不展示伪数据。
- **开发（Develop）**：Git 仓库、Diff、文件导航、SSH/SFTP/PTY 及本地任务，按实际资源身份关联；不造完整 IDE。编辑/执行/删除分别授权。
- **数据（Data）**：SQL 数据库、Redis、MongoDB、对象存储等使用统一连接管理、标签式工作区、结果页、查询计划、筛选、分页、大字段查看、导出及明确编辑预览。非 SQL 领域差异保留，不强行统一协议。
- **接口与消息（Connect）**：HTTP API、Kafka、MQTT、端口转发；请求/响应、订阅与生产消息角色明确，操作结果和副作用可见。
- **运行与诊断（Observe）**：系统和容器监控、趋势、进程/服务、诊断记录；改造为以问题发现为中心，采样和展示独立调度。
- **任务与访问（Activity and Access）**：跨工具可观测的运行任务、取消/失败/重试及批准记录；人类和 AI 的来源、作用域、结果有区别。AI 接入默认关闭，所有敏感资源/产生副作用的操作都必须从授权能力目录中逐项启用。不是 PAP 的任务调度器。
- 剪贴板、更新和偏好是工作空间服务或辅助入口，不要求每个工具占据一级导航。不凭 UI 统一扩大读取范围或允许未授权调用。

视觉语言：紧凑但可读的原生工具风格，低装饰、清晰层级、语义色和独立字体密度设定。统一左侧项目/对象导航、中央标签工作区、按需右侧详情、底部任务反馈。窄窗口按优先级隐藏辅助面板但不丢失可访问性。命令面板、键盘导航、稳定选择、空/等待/错误/取消/过期状态、确认与回滚是核心交互，不是后续补丁。先画关键工作流草图，再高保真方向与三条真实原生垂直切片；不以现有截图为视觉硬门禁。

## 性能设计原则及验证办法

复用 Ramag 已有 [结果分页](https://github.com/bruceblink/ramag-platform/blob/86fb093a42e90f0007427d5018bbe91155a30cd3/crates/ramag-ui/src/result_paging.rs)、[结果内存预算](https://github.com/bruceblink/ramag-platform/blob/86fb093a42e90f0007427d5018bbe91155a30cd3/crates/ramag-ui/src/result_memory.rs) 与 [性能采集](https://github.com/bruceblink/ramag-platform/blob/86fb093a42e90f0007427d5018bbe91155a30cd3/crates/ramag-ui/src/profiling.rs) 的可靠机制，不能以旧性能记录推断新客户端已经达到目标。复核实现是否独立可抽取。

- 固定相同合成数据、操作脚本、Release 构建、机器、OS、显示刷新率、DPI 及采样窗口，至少 5 次；分别报告冷启动和热启动、P50/P95/P99、峰值 RSS、CPU/GPU、帧呈现与资源回收，不把提交帧当实际呈现。
- 代表负载 A：1k/10k/100k Git 或文件对象，目录进入、刷新与筛选切换；同帧渲染对象数受可见区限制，旧代次零覆盖、选中对象保持；测输入到可见反馈、首屏、内存、取消时间。
- 代表负载 B：1k/10k 合成进程、固定采样频率，快速滚动、排序和搜索；稳定索引、窗口隐藏时停不必要绘制；AI 并发读取不额外全量采样、不阻塞 UI。记录漏帧与采样新鲜度。
- 代表负载 C：本地合成 SQLite/受授权测试 PostgreSQL（无生产数据），10k/100k 行、宽表、长文本和慢查询；页/结果内存预算有上限，取消与连接回收可观测；AI 非授权写入、超量输出、越权字段确定性拒绝。CLI/MCP 与 GUI 由同一领域合同驱动。
- 用户已确认 GPUI Kit 为唯一生产 UI 框架，GPUI Fast 为默认后端。固定 GPUI Kit/Fast 的实际锁版本，以相同数据模型、操作和验收标准，与旧版 GPUI 回归基线分别报告构建时间、包体、启动、RSS、帧表现、IME、辅助技术以及各平台维护成本。不再比较 Rune 选型，不预先宣称 GPUI Fast 更快；只有实际通过原生正确性和性能目标后才能进入后续阶段。
- 初步候选目标：持续滚动时 60Hz 目标帧预算 16.7ms；常规本地选择和键盘反馈 P95 ≤100ms；未达即诊断，不把候选目标写成实测。完整新 UI Release 相比现行同机器同操作基线不得出现未解释的资源或交互退化。GPU/OS 无法测量时列缺口，不以模型替代原生结果。

## 工程与迁移

新外壳可先用独立候选入口、合成数据与可替换视图适配层实现。通过 V1 GPUI Kit / Fast 原生验收后，每次替代一个垂直流程：读取现有驱动、真实业务合同、故障恢复、持久化与权限再接入。旧版本及其数据保留可回退；明确用户数据格式与兼容策略、禁止双写和自动破坏性迁移。设计可重做，安全门禁和真实用户数据不能丢。合同未验收的 AI 能力不发布。

验收按 [UI 验收标准](04-ui-acceptance-standard.md) 的真实原生证据定义、适用平台及 [现有开发计划](01-development-plan.md) 实施。候选设计、合成 headless、真实原生窗口、真实业务端到端、发布相互区别。V0 的视觉原型先经用户检视，在此之前不将一个未获认可的新 UI 写入默认产品。
