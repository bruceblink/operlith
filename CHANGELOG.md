# 版本变更记录

本文件记录 Ramag 的用户可见变化。未发布版本与正式版本分开记录；版本准备条目在 GitHub Release 验收后才补写实际发布日期。尚未实现的设计方案不计入发布内容。

> 历史说明：`0.0.1` 至 `0.0.5` 的公开版本来自上游 `tools-rs/ramag`，下方历史链接因此继续指向上游仓库。本项目从 `0.1.0` 起使用独立版本与发布记录。

## Ramag 0.11.0

对比范围：v0.10.0..v0.11.0 发布日期：2026-12-13

[完整变更](https://github.com/bruceblink/ramag-platform/compare/v0.10.0...v0.11.0)

### 🚀 功能改进 / Improvements

- Kafka 工作台按资源组织导航：Topic、消费组、Schema Registry、Connect 和 ksqlDB 可用资源分别展示；可选服务不可用时保留明确的状态反馈。
- 将消息浏览、过滤、历史和实时读取组织到 Topic 上下文，优化结果优先布局、消费组浏览、Lag 和偏移快照分页。
- 统一数据工具头部、工具栏、Kafka/API 工作台及详情面板；细化 Kafka 连接配置、资源面板、消息详情、概览加载状态与窄窗口滚动区域。

### 🐛 问题修复 / Bug Fixes

- 隔离 Kafka 历史与实时消息取消、跨工作区写操作、配置与 ACL 快照；保留选中 Topic 与活动读取保护。
- 修复 JMX 采集失败和缺失指标的区分、请求延迟单位、ksqlDB 行数上限的完成与错误处理、Connect 扩展状态解码和管理请求截止时间。
- 修复 Kafka 分区健康列表覆盖式滚动条、窄窗口消息定位按钮和系统监控最新快照测试同步问题；限制剪贴板 `parking_lot` 依赖到支持的原生平台。
- 修复外部 Broker 指标采集失败被旧快照正常状态覆盖的问题；明确保留快照时间，展示有界诊断，恢复后清除错误。
- 修复手动和周期 Broker 指标重试的加载反馈；刷新中保留已有快照与采集时间，无快照时展示加载状态，结束后正确显示结果，取消后不启动下一轮。
- 统一 Kafka 协议指标加载、空态与明细面板，改善窄窗口 Topic 和消费者组名称显示空间，保留原有展示预算。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 统一 Linux、macOS、Windows 的严格 Clippy 和 workspace 测试范围，复用精简 Cargo 缓存；完整专项验收和安装包由手动打包 CI 执行。
- 补充 Kafka 服务集成、界面回归和真实窗口证据；实际平台及未覆盖项见主线开发计划。
- 建立版本准备、同一提交的打包 CI、Tag 创建前核查、Release 资产核验和签名例外记录规范。

### 安装包签名

Windows 和 Linux 安装包无代码签名。macOS 应用采用 adhoc 签名，未提交 Apple 公证。系统可能警告或阻止安装或运行。使用方自行承担风险，可用 `SHA256SUMS.txt` 检查下载文件的完整性。

## [0.10.0] - 2026-11-28

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.9.2...v0.10.0

### 🚀 新功能 / Features

- 完成原型驱动的工作台界面统一，覆盖首页搜索、分类、列表/网格、内容密度、主题、工具栏、导航和共享面板层次。
- 为 Git、剪贴板、容器、对象存储、SSH、Kafka、MQTT、API 和数据库工作台补齐一致的响应式入口、窄窗口布局和状态反馈。
- 增加 macOS 主线程 Metal 截图运行器，用于生成真实像素验收截图。

### 🐛 问题修复 / Bug Fixes

- 修复 GPUI 升级后应用注册默认快捷键时的启动崩溃。macOS 继续使用 Cmd，Windows 和 Linux 继续使用 Ctrl。
- 修复共享面板圆角、工作区选择表面、数据库对象对话框标题和工具导航焦点顺序，减少窄窗口下的布局残留。
- 修复 Metal 截图运行器被 Linux 和 Windows 全目标检查解析导致的跨平台 CI 编译失败。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 收口 macOS 发布为 Apple Silicon ARM64，更新打包脚本、发布清单、验收脚本和桌面发布文档。
- 记录 UI 原型迁移、真实窗口验收、headless 截图和跨工作台测试结果。

## [0.9.2] - 2026-11-07

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.9.1...v0.9.2

### 🐛 问题修复 / Bug Fixes

- 修复 MongoDB 结果筛选工具栏布局，保留筛选器、编辑器和滚动区域的统一边界（[ea474c6a](https://github.com/bruceblink/ramag-platform/commit/ea474c6a)）。
- 修复 SQLite 迁移索引生成和活动事务期间的连接池重试保护（[d47d8b22](https://github.com/bruceblink/ramag-platform/commit/d47d8b22)、[1aacf006](https://github.com/bruceblink/ramag-platform/commit/1aacf006)）。
- 让数据库标题和元数据文本支持鼠标选择与复制（[8f879eab](https://github.com/bruceblink/ramag-platform/commit/8f879eab)、[bc6b91d8](https://github.com/bruceblink/ramag-platform/commit/bc6b91d8)）。

### ⚡ 性能优化 / Performance

- 优化数据库大字段查看器的响应路径，保留有界预览并支持复制完整当前值（[5ff9a923](https://github.com/bruceblink/ramag-platform/commit/5ff9a923)）。
- 补充发布构建的 Presented 帧关系和 UI 性能诊断采样，保持现有动画时长（[7ef88792](https://github.com/bruceblink/ramag-platform/commit/7ef88792)、[0a9267fa](https://github.com/bruceblink/ramag-platform/commit/0a9267fa)）。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 完成数据库工作区、系统监控真实窗口和发布构建 UI 验收记录；跨平台质量任务在 GitHub Actions 三个平台均通过（[d76d4784](https://github.com/bruceblink/ramag-platform/commit/d76d4784)）。
- 将仓库根许可证恢复为 GPLv3，并同步 Cargo SPDX 元数据、README 和架构说明（[7ffba435](https://github.com/bruceblink/ramag-platform/commit/7ffba435)）。

## [0.9.1] - 2026-11-01

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.9.0...v0.9.1

### 🐛 问题修复 / Bug Fixes

- 手动检查后明确显示当前版本状态；安装包完成 SHA-256 校验后提供“安装安装包”操作。
- 调整关于页的信息和操作布局，修正产品图标及说明文字。

## [0.9.0] - 2026-11-01

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.8.0...v0.9.0

### 🚀 新功能 / Features

- 增加启动后的自动更新检测及设置开关；关于页支持手动检查、查看下载进度、取消下载和打开已校验的安装包目录。
- 在满足缓存和安装包条件时支持可选差分下载；差分不可用或校验失败时下载完整安装包。安装仍由用户确认。

### 🐛 问题修复 / Bug Fixes

- 移除 MQTT 本地服务页过时的外部项目引用，并修复 Windows 界面预览程序打开复杂页面时的栈空间不足问题。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 合并开发计划和重复文档；补充本机 HTTPS 更新集成测试及 Windows 工具链配置说明。

## [0.8.0] - 2026-10-31

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.7.0...v0.8.0

### 🚀 新功能 / Features

- 完成系统监控、API、剪贴板、版本管理、SSH、对象存储、容器、数据库客户端、Kafka 和 MQTT 的编译期第一方插件迁移，保留工具入口、配置和现有数据边界（[插件 API 基线](https://github.com/bruceblink/ramag-platform/commit/2c0c9454)，[迁移收口](https://github.com/bruceblink/ramag-platform/commit/197839e5)）。
- 增加查询取消、取消历史和数据同步反馈；完善空状态、保存状态、失败状态和结果摘要。

### 🐛 问题修复 / Bug Fixes

- 修复数据库查询统计请求与页面请求的取消边界，避免已取消查询继续覆盖当前结果（[取消统计查询](https://github.com/bruceblink/ramag-platform/commit/88bbf364)，[取消历史](https://github.com/bruceblink/ramag-platform/commit/282cad41)）。
- 修复设置状态提示、工具管理空状态和监控状态徽标的可读性与信息层级。

### ⚡ 性能优化 / Performance

- 收口共享 UI 过渡时长，避免工具排序动画重复启动；增加可选的有界原生 UI 性能采样，默认构建不启用诊断路径（[动画收口](https://github.com/bruceblink/ramag-platform/commit/f3b5aa80)，[采样与表面层次](https://github.com/bruceblink/ramag-platform/commit/176beade)）。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 补充插件迁移、WSL Docker、真实窗口验收和跨平台 CI 记录；Linux 本机编译使用 WSL，Linux/macOS 测试由 GitHub CI 执行。

## [0.7.0] - 2026-10-25

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.6.0...v0.7.0

### 🚀 新功能 / Features

- 统一首页工具卡与默认窗口的黄金比例，改善工具入口的排列和拖动反馈（[首页布局](https://github.com/bruceblink/ramag-platform/commit/75715c14)）。

### 🐛 问题修复 / Bug Fixes

- API 工作区读取完成前不再执行请求；简化请求配置与响应区域，同时保留双分隔栏调整（[读取状态](https://github.com/bruceblink/ramag-platform/commit/0a7d6a09)，[请求工作区](https://github.com/bruceblink/ramag-platform/commit/1a193b74)）。
- 收紧共享滚动条；修复数据库对象树列元数据遮挡，以及结果网格底部的空白带（[共享滚动条](https://github.com/bruceblink/ramag-platform/commit/951f74eb)，[对象树](https://github.com/bruceblink/ramag-platform/commit/bf82ea53)，[结果网格](https://github.com/bruceblink/ramag-platform/commit/d11f8526)）。
- 修复三平台质量检查和打包发布者元数据；保持声明的 Rust `1.91` 最低版本可编译（[发布者](https://github.com/bruceblink/ramag-platform/commit/0cce4f26)，[质量检查](https://github.com/bruceblink/ramag-platform/commit/8efbfd63)，[最低版本](https://github.com/bruceblink/ramag-platform/commit/0067968f)）。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 补齐连接型工作区和数据库真实窗口验收记录，并明确后续插件接口设计顺序。数据库触发器子树与失败恢复的完整窗口验收仍在进行。

### 📝 其他变更 / Other Changes

- 移除本机协作和独立 JSON Path 提取器入口与代码。其他现有工具保留；旧本地数据库和凭据不会因这次代码清理而自动删除（[范围清理](https://github.com/bruceblink/ramag-platform/commit/7bb6174f)）。

## [0.6.0] - 2026-10-17

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.5.0...v0.6.0

### 🚀 新功能 / Features

- 增加 S3 兼容对象存储，并支持按工具管理首页和侧边栏入口（[S3 兼容存储](https://github.com/bruceblink/ramag-platform/commit/35c1943b)，[工具入口管理](https://github.com/bruceblink/ramag-platform/commit/d8137721)）。

### 🐛 问题修复 / Bug Fixes

- 修复 API 工作区分隔栏不能调整的问题；改进 DBClient 列表错误恢复、对象存储账号列表、系统设备状态和容器刷新行为（[API 分隔栏](https://github.com/bruceblink/ramag-platform/commit/9282af5c)，[DBClient 列表](https://github.com/bruceblink/ramag-platform/commit/c9b8932e)，[对象存储列表](https://github.com/bruceblink/ramag-platform/commit/b2c5b183)）。
- 修复剪贴板撤销恢复的状态流程（[剪贴板恢复](https://github.com/bruceblink/ramag-platform/commit/1dfb4ab3)）。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 升级 GPUI Kit 到 `0.7.3`，迁移窗口浮层调用，并补充 workspace、Docker 集成和 UI 回归验证。

## [0.5.0] - 2026-10-09

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.4.0...v0.5.0

### 🚀 新功能 / Features

- 统一 DBClient、VCS、SSH、对象存储、Kafka、MQTT、API、Container、剪贴板、JSON Path 和协作工具首页的标题层级、工具栏、列表面板与空状态。
- 为数据源和仓库首页补齐清晰的表头、信息列、主要操作入口和稳定列表行布局。

### 🐛 问题修复 / Bug Fixes

- 修复剪贴板删除后搜索结果、选中项和详情残留的问题。
- 修复撤销操作与过期搜索结果覆盖当前查询状态的问题；失败操作保留可用的当前数据。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 增加共享首页布局组件和跨工具的响应式布局测试，覆盖明暗主题、字体大小及紧凑窗口。
- 完成 workspace 测试、严格 Clippy、格式、源文件尺寸检查和 Windows 真实窗口验收。

## [0.4.0] - 2026-09-29

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.3.0...v0.4.0

### 🚀 新功能 / Features

- 完善容器管理工作台，支持资源筛选、有限历史日志、持续跟随、暂停展示、复制/导出和资源统计趋势（[日志工作流](https://github.com/bruceblink/ramag-platform/commit/7f4ecd04)，[统计趋势](https://github.com/bruceblink/ramag-platform/commit/6343e5f4)）。
- 扩展插件平台和本地协作能力，加入静态 JSON Path 入口、按需激活、多入口目录、任务生命周期控制和本地加密共享（[插件入口](https://github.com/bruceblink/ramag-platform/commit/86166388)，[本地协作](https://github.com/bruceblink/ramag-platform/commit/36126bed)）。

### 🐛 问题修复 / Bug Fixes

- 修复 Git 工作区批量操作、Pull 合并和 Stash 清理的目标定位与非交互行为，并稳定 Diff、历史、文件和远程操作的 UI 标识（[Pull 合并](https://github.com/bruceblink/ramag-platform/commit/302b3f12)，[稳定标识](https://github.com/bruceblink/ramag-platform/commit/d175e215)）。
- 改进数据库、容器、SSH、API 和首页设置布局在紧凑窗口中的边界、滚动和取消反馈；补齐分页图标资源并恢复原生工具导航可见性（[紧凑布局](https://github.com/bruceblink/ramag-platform/commit/39a577ee)，[分页资源](https://github.com/bruceblink/ramag-platform/commit/c3f89d04)）。

### 🔒 安全 / Security

- 插件秘密配置使用加密存储，并按能力授权和调用上下文限制访问（[插件秘密](https://github.com/bruceblink/ramag-platform/commit/2330be93)，[能力授权](https://github.com/bruceblink/ramag-platform/commit/f8607cc9)）。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 增加本机 Docker 的 SSH、容器和数据库回放，以及跨工作台 headless UI 验收；同步更新开发计划、架构文档和三平台发布校验。

## [0.3.0] - 2026-09-26

Full Changelog: https://github.com/bruceblink/ramag-platform/compare/v0.2.0...v0.3.0

### 🚀 新功能 / Features

- 建立 JetBrains 风格数据库工作区，加入连接上下文、真实 Server Objects 与会话视图，并完善查询控制台、排序、分页、事务、DDL 查看和结果导出入口（[工作区基线](https://github.com/bruceblink/ramag-platform/commit/feba0c40)，[连接上下文](https://github.com/bruceblink/ramag-platform/commit/40294304)，[DDL 查看](https://github.com/bruceblink/ramag-platform/commit/195de308)）。
- 加强数据库结果网格的虚拟分页、列宽调整、固定表头、单元格查看/复制及 CSV、JSONL 导出；编辑器支持单项撤销、提交前确认和失败后保留草稿重试（[结果网格](https://github.com/bruceblink/ramag-platform/commit/21454233)，[编辑器确认](https://github.com/bruceblink/ramag-platform/commit/0272971e)）。
- API 工作台加入执行历史管理与清理，SSH 工作区可独立配置端口转发（[API 历史](https://github.com/bruceblink/ramag-platform/commit/28d24f1c)，[SSH 转发](https://github.com/bruceblink/ramag-platform/commit/ea4c9ff7)）。

### 🐛 问题修复 / Bug Fixes

- 修复大结果集导致的栈溢出，并让垂直滚动条固定留在结果视口；同时改进数据库分页、列布局和服务器对象说明行的边界表现（[栈安全](https://github.com/bruceblink/ramag-platform/commit/76b5b2b6)，[滚动条定位](https://github.com/bruceblink/ramag-platform/commit/cc1dae2b)）。
- 修复 API 历史保存失败时丢失已完成结果的问题，并改进工作区加载错误和历史清理错误提示（[结果保留](https://github.com/bruceblink/ramag-platform/commit/1204b397)，[加载错误](https://github.com/bruceblink/ramag-platform/commit/de232c7b)）。
- 修复 MQTT 订阅背压下丢失消息、MySQL 列属性丢失、SQLite 必填列校验，以及 Linux 单实例 socket 恢复竞态（[MQTT 背压](https://github.com/bruceblink/ramag-platform/commit/3afbb077)，[MySQL 元数据](https://github.com/bruceblink/ramag-platform/commit/144c4001)，[Linux 启动](https://github.com/bruceblink/ramag-platform/commit/2b95ecf9)）。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 增加 DataGrip 能力对照、JetBrains 工作区验收标准，以及基于本机 Docker 的 MySQL/PostgreSQL 结果编辑和事务回读测试（[数据库路线图](https://github.com/bruceblink/ramag-platform/commit/ff032b43)，[DML 回读测试](https://github.com/bruceblink/ramag-platform/commit/93de7145)）。
- 扩展数据库对象树、分页、滚动、工具栏、编辑和 API 工作区的 headless 渲染与交互回归。

### 📝 其他变更 / Other Changes

- 项目及 workspace crates 统一采用 GNU Affero General Public License v3.0 only。

Ramag Platform 0.2.0
对比范围：v0.1.2..v0.2.0 发布日期：2026-09-23

新增
- API 工作台支持 HTTP 与 gRPC 请求、OpenAPI 和 Protocol Buffers 导入、gRPC 反射发现、multipart、代理、mTLS、OAuth 2.0、断言和响应变量提取。
  - 保存的请求支持启动恢复、筛选、快速打开和响应详情分区查看。
- 容器工作台支持 Registry 仓库与镜像管理，显示清单摘要和摘要值，并在操作期间支持取消。
- MQTT 本地 Broker 增加客户端、发布记录和连接事件查看。

优化
- 将桌面 UI 主线迁移到 `gpui-kit`，统一 GPUI 平台、组件和资源依赖。
- 优化 API、数据库、MongoDB、Redis、Kafka、MQTT、Git、SSH 和文件传输界面在窄窗口与紧凑对话框中的布局。

修复
- 修复 WSL 缺少 `XDG_RUNTIME_DIR` 时单实例保护停用的问题，并在启动失败时释放单实例 socket。
- 改进 Linux 系统凭据服务缺失时的启动说明；交互终端直接显示错误，不再额外调用缺失的 `zenity`。
- 修复 Windows 显示器 ID 类型不匹配导致的 Release 编译失败。

构建
- 将 workspace 版本升级到 `0.2.0`；三平台安装包、更新清单和 SHA-256 清单统一使用 `v0.2.0`。

## [0.1.2] - 2026-09-15

### 修复

- 修复 Windows Release 在源码规模检查阶段失败的问题，将结果差异筛选、MQTT Role 管理操作拆分到独立源文件。
- 保留 `v0.1.1` 已推送 tag 不变，使用包含修复的新版本 tag 发布，避免远端 tag 指向不完整构建。

### 构建

- 确保三平台发布任务执行前通过 Rust 源文件行数检查，继续使用同一版本号生成安装包、更新清单和 SHA-256 清单。

## [0.1.1] - 2026-09-15

### 优化

- 数据库结果差异视图增加“全部、修改、新增、删除”筛选，修改项同时保留基准行和当前行。
- 数据库表结构差异、执行计划、结果差异和迁移预览继续优化紧凑窗口下的工具栏与信息展示。

### 修复

- 修复数据库结果差异筛选后单元格变化区域与行变化状态不一致的问题。
- 修复 GitHub Desktop Release 在生成发布说明后重复创建 `release-assets` 目录导致发布任务失败的问题。

### 构建

- 将本次发布版本统一升级为 `0.1.1`，并保持三平台安装包、更新清单和 SHA-256 清单使用同一版本号。

## [0.1.0] - 2026-09-12

### 🚀 新功能 / Features

- Kafka 工作台新增 Topic、分区、消费者组、消息、Schema Registry、Connect、Broker 指标和只读 ksqlDB 查询工作流。
- Kafka 工作台支持消息生产、消费者组偏移重置、正则消息搜索、分区消息上下文和 Schema Registry 版本详情。
- 新增 MQTT 工作台、Broker 配置持久化、原生传输、Mosquitto 管理操作和客户端权限预览。
- 新增本机系统监控工具，并完善数据库、Kafka、MQTT、VCS、SSH / SFTP 与对象存储工作台的紧凑窗口布局。

### 🐛 问题修复 / Bug Fixes

- 修复数据库、Kafka、MQTT、VCS、SSH / SFTP、对象存储、确认对话框和首页在窄窗口或短窗口中的裁切、塌缩与操作区不可见问题。
- 修复 Git 非仓库路径处理，并稳定 Kafka 数据视图的加载状态、滚动区域和消息布局。
- 修复 Windows GNU / MSVC 构建环境选择和发布构建过程中的工具链继承问题。

### 🔒 安全 / Security

- Kafka Broker 指标访问支持显式认证配置，并继续对管理请求、消息扫描和外部响应实施大小、数量与生命周期限制。
- 保持生产写操作、远程命令和敏感配置的本地确认、加密保存与边界校验。

### ⚡ 性能优化 / Performance

- Kafka 消费者组与指标读取复用受控并发，减少重复配置与 ACL 数据复制。
- Kafka、MQTT 和 UI 数据区域继续采用有界扫描、加载和渲染策略，避免大数据量阻塞界面。

### 🧰 维护、文档与测试 / Maintenance, Docs & Tests

- 新增纯 Rust Kafka 读取传输，并使用本机 Docker 验证 Kafka、Connect、Schema Registry、ksqlDB 和 JMX 指标链路。
- 扩展 Kafka、MQTT、Windows GNU / MSVC 工具链和跨模块响应式布局的单元、渲染与集成测试。
- 更新 Kafka 传输能力、消息生产、ksqlDB 查询、Broker 指标和桌面发布文档。

## 0.0.5 - 2026-08-19

v0.0.5 是一次聚焦稳定性、跨平台预览和日常工作流的维护版本。数据库、Git、SSH / SFTP 与云存储的核心能力延续自此前版本，本节只记录本版可验证的更新。

### 改进

- 优化 Git 左栏布局、仓库级会话布局和文件树图标，降低切换仓库与查看改动时的视觉干扰。
- 修复并补强 Markdown 预览资源、样式和跨平台引用测试，使预览行为更稳定。
- 统一跨工作台复制反馈和界面文案，减少相同操作在不同工作台中的差异。
- 检查脚本兼容未安装 `rg` 的环境，降低本地与 CI 环境的工具前置要求。
- 补充窗口打开闸门、VCS 布局更新和终端测试的可见性校验，并处理对应的 Clippy 警告。

### 文档与工程

- 完善 README、贡献指南和安全资料，明确本地优先的数据边界与生产操作确认要求。
- 保持安装包签名、公证和实际发布状态以可验证的构建与 Release 记录为准，不在文档中提前宣称未完成的产物。

### 安全与边界

- 生产数据库写操作、Git 写操作和远程终端命令仍需用户在执行前确认目标与影响范围。
- 本版发布资料不包含未入库的本地截图，也不宣称安装包已生成、签名、公证或完成远程发布。

## 0.0.4 - 2026-08-14

### 新增

- 新增 MySQL 与 PostgreSQL 图形化表设计器：可创建或修改表名、字段结构，并在执行前预览 DDL 变更。
- 新增快捷键中心和统一连接选择器；可查看、修改和重置应用快捷键，并在数据库、Git、SSH、云存储等工作台快速切换连接或仓库。
- Redis Key 树新增“同名 Key 下沉展示”设置。路径节点同时也是实际 Key 时，可选择将实际 Key 作为末级叶子展示。
- 新增跨工作台的完整值复制交互：macOS 使用 `⌘ + 双击`、Windows/Linux 使用 `Ctrl + 双击`，复制当前已加载的完整数据并提示结果。
- Linux 桌面端启用 X11 与 Wayland 后端，补全现代 Linux 桌面环境支持。

### 改进

- Redis Key 树批量获取类型信息并显示紧凑类型标签；改进树引导线、同名节点层级、文件夹/文件图标和大 Keyspace 的展示性能。
- SQL、MongoDB、Redis、Git Diff/项目文件、SSH/SFTP、对象存储和剪贴板的高频数据区域统一复制语义；普通双击继续保留打开、编辑或下钻行为。
- Git 的 Changes 与 Project Files 树统一文件夹展开/收起图标和文件图标，普通文件行不再留下空的状态标记间距。
- 全部可滚动界面保留鼠标滚轮与触控板滚动，但不再显示可见滚动条，减少内容区被滚动轴挤占。
- 改进更新检查反馈、剪贴板容量展示、图标按钮提示，以及关于页的官方交流群入口。

### 修复

- 修复 MySQL 事务中的 `SHOW WARNINGS` 读取、MySQL/PostgreSQL 表结构修改执行和耗时反馈问题。
- 修复全局唤醒快捷键失效、剪贴板悬浮框重复唤醒，以及 Git 项目文件树的文件行对齐问题。
- 修复 Redis 树中路径节点与实际 Key 重叠时的展示歧义，并避免为每个 Key 单独请求类型造成的额外网络开销。

## 0.0.3 - 2026-08-12

### 新增

- 新增 MySQL、PostgreSQL、Redis 与 MongoDB 四引擎数据同步：支持元数据选择、目标范围确认、同步前检查和结果反馈，并覆盖 PostgreSQL 自定义类型与枚举。
- 新增腾讯云 COS 与阿里云 OSS 对象存储工作台：支持加密账号、必填 Bucket 挂载、目录导航、筛选、收藏、对象详情、常见文本预览和上传下载传输队列。
- 新增 Linux x86_64 桌面支持，发布产物包含 Debian 安装包与 AppImage；桌面 CI 和 Release 已覆盖 Linux、macOS 与 Windows。
- 新增应用内版本检查和更新入口，可读取 GitHub Release 更新清单并校验下载文件的 SHA-256。
- 新增 JumpServer RDP 远程会话入口，并完善 Windows JumpServer 的 SSH、终端与兼容 SFTP 工作流。

### 改进

- SFTP 与对象存储的文本预览上限统一提升至 50 MiB，JSON 等常见格式按内容格式化展示。
- 对象存储支持可点击和可输入的路径导航、名称模糊筛选、目录优先排序、秒级修改时间与当前会话内的传输进度。
- 对象存储生产模式默认关闭；开启后隐藏上传、删除等不支持的写操作，账号保存不再自动打开工作区。
- 剪贴板抽屉默认展示数量由 60 条提升至 300 条。
- SSH 连接列表补充远端平台信息，统一 Windows 与 Unix 远端路径和文件传输行为。
- macOS DMG 改用 LZMA 压缩；三平台 CI 全部启用。

### 修复

- 修复 Windows 兼容 SFTP 已成功连接却未确认远端平台，导致上传被写操作门禁错误拒绝的问题。
- 修复 PostgreSQL 枚举和自定义类型跨库同步的幂等性与依赖顺序问题。
- 修复 MySQL 同步错误映射、同步范围默认值和长文本反馈溢出问题。
- 修复 Windows 下 SSH 传输路径、Git 集成测试换行符和跨平台编译告警。

### 安全与边界

- 云存储凭据与工作区状态使用本机主密钥加密保存，Endpoint 仅允许服务商官方 HTTPS 域名。
- 云存储不请求账号级列桶权限，只访问用户明确配置的 Bucket；生产模式统一实施只读保护。
- 对象存储与 SFTP 下载使用临时文件提交和覆盖确认，取消或失败不会先删除已有目标文件。
- Windows、macOS 与 Linux 安装包仍未完成正式代码签名；macOS 安装包也未完成 Apple 公证。

## 0.0.2 - 2026-08-04

### 新增

- 新增完整的 SSH 管理工具：连接配置、SSH 命令解析、连接测试、系统配置/密码/密钥认证，以及本机主密钥加密保存。
- 新增 GPUI 内嵌终端：支持 ANSI 显示、多终端标签、常用键盘输入和终端生命周期管理；每个连接始终保留至少一个终端。
- 新增 SFTP 工作区：目录浏览、路径导航、搜索、文件预览与编辑、日志跟随、上传下载、目录传输、覆盖确认、取消与进度展示。
- 支持将当前路径、目录或文件拖到终端区域，在对应目录创建新终端，不改变已有终端。
- 新增 JumpServer 导入：可保存多个加密登录，读取组织/资产树与授权账号，并导入为可编辑、可测试的 SSH 连接。
- 数据库结果搜索新增双向 ID 转换：支持 Base10、Base16、Base36、Base58 Bitcoin、Base58 Flickr、自定义字符表和受限的外部转换器。

### 改进

- 全局设置按数据库、版本管理、SSH 和剪贴板拆分；数据库连接导入导出迁移到全局设置，可一次处理 MySQL、PostgreSQL、Redis 与 MongoDB 配置。
- 剪贴板启用、采集、全局热键和“清空全部历史”统一迁移到全局设置；停用后隐藏入口并释放热键。
- Git 仓库页使用明确的克隆入口；分支、远端、Tag 和 Stash 操作收敛到侧栏行菜单与右键菜单。
- Git Markdown 文件默认渲染预览，并可切换原文；仓库分栏宽度在当前会话内独立，重新启动后恢复默认值。
- 首页与导航统一为数据库客户端、版本管理、SSH 管理三个默认入口；剪贴板仍由用户主动启用。
- 数据库和 SSH 编辑表单会回填现有连接参数，搜索框会展示当前搜索条件或 ID 转换结果。

### 修复

- 修复 Git 新建分支等侧栏操作在 GPUI 更新期间重入 `VcsView` 导致的崩溃。
- 修复 Git 上下分栏边界不对齐、不同仓库或 SSH 连接之间相互影响宽度的问题。
- 修复 `⌘W` / `Ctrl+W` 无法关闭部分工作区标签，以及 SSH 最后一个终端被误关闭的问题。
- 修复 JumpServer 资源获取、组织树数量、授权账号选择和不支持 SSH 的资产提示。
- 修复拖动创建终端时出现多余命令输出、缺少连接欢迎信息和文件目录解析不一致的问题。
- 修复 MySQL `SHOW WARNINGS` 被错误识别为普通可分页查询，以及数据库结果搜索状态不一致的问题。

### 安全与边界

- SSH、JumpServer 和数据库敏感配置继续使用 AES-256-GCM 加密，本机主密钥保存在系统凭据库。
- 生产 SSH 连接禁止 SFTP 上传、编辑、重命名和删除；终端命令仍由远端账号权限与服务器策略约束。
- Git 功能仍为试验性；安装包仍未完成正式代码签名和 Apple 公证。

## 0.0.1 - 2026-07-24

- 首个公开预览版本。
- 提供 MySQL、PostgreSQL、Redis、MongoDB 数据库工作台，Git 试验性工作台和可选剪贴板工作台。
- 提供 macOS ARM64 / Intel DMG 与 Windows x64 安装包的统一标签发布流程。

[0.0.4]: https://github.com/tools-rs/ramag/compare/v0.0.3...v0.0.4
[0.0.5]: https://github.com/tools-rs/ramag/compare/v0.0.4...v0.0.5
[0.2.0]: https://github.com/bruceblink/ramag-platform/compare/v0.1.2...v0.2.0
[0.1.0]: https://github.com/bruceblink/ramag-platform/releases/tag/v0.1.0
[0.0.3]: https://github.com/tools-rs/ramag/compare/v0.0.2...v0.0.3
[0.0.2]: https://github.com/tools-rs/ramag/compare/v0.0.1...v0.0.2
[0.0.1]: https://github.com/tools-rs/ramag/releases/tag/v0.0.1
