# V0 现有工具用例盘点

## 范围与依据

盘点基线为 `abce9bdb3995d48eb7361a9f94480365709810a6`。以[桌面组合根](../crates/operlith-bin/src/composition.rs)的注册顺序和条件编译确定入口，以各工具的视图与服务调用识别操作。[插件描述](../crates/operlith-bin/src/plugin_descriptors.rs)说明部分入口的注册边界。

本页记录现有用例和建议取舍。用户仍需检视取舍。源码和测试文件表明实现与测试覆盖范围，不能单独证明真实服务、权限配置、原生窗口或数据回读已经通过验收。各项真实服务验收使用隔离数据和明确授权的环境。

## 工作空间与公共入口

- **Home** 通过工具目录打开现有工具，可管理首页和侧栏的工具显示位置。布局偏好改变本地设置。建议重构为按项目、环境和连接组织资源，区分最近使用与收藏。无资源时提供创建入口，不填充示例数据。依据[首页](../crates/operlith-ui/src/home_view.rs)和[活动栏](../crates/operlith-ui/src/activity_bar.rs)。
- **活动栏**负责现有工具和设置的导航与排序。建议合并导航和任务反馈的展示层，保留工具身份及用户布局偏好。任务与访问工作区按实际任务来源、取消和授权记录组织，需单独实现。依据[活动栏](../crates/operlith-ui/src/activity_bar.rs)与[合成首页预览状态](../crates/operlith-ui/examples/operlith-home/state.rs)。预览活动仅保存在当前窗口。
- **Settings** 保存外观、快捷键、工具布局及各工具偏好，包含插件和更新入口。建议保留本地设置，按工作空间服务组织。更新检查会访问发行服务，下载和安装需用户选择；安装包校验与实际安装分别验收。依据[设置页](../crates/operlith-ui/src/settings_view.rs)和[更新页](../crates/operlith-ui/src/settings_view/update.rs)。

## 工具用例与取舍建议

表中 ID 是现有注册标识。读写描述包含本地持久化与远端副作用，具体权限仍由连接和服务决定。链接指向本地实现，测试链接只说明仓库存在相应测试。

| 入口 | 用例、资源与影响 | 建议及依据 |
|---|---|---|
| 数据库客户端 `dbclient` | 保存或复制连接，按驱动和连接身份浏览对象、执行查询、查看结果和历史。SQL 写入影响选定数据库，事务提交与回滚须核对实际结果。连接配置、凭据和历史分别保存。Redis 的库号、键和命令，MongoDB 的数据库、集合和文档使用各自面板。SQLite 以文件为资源。 | 保留连接和查询语义，重构连接导航与结果反馈。Redis/MongoDB 从该入口进入，保留各自编辑模型。同步按驱动约束处理，Redis 不提供此同步入口。依据[连接与面板](../crates/operlith-tool-dbclient/src/views/dbclient_view/mod.rs)、[查询执行](../crates/operlith-tool-dbclient/src/views/query_tab/actions/execution.rs)、[同步约束](../crates/operlith-tool-dbclient/src/views/data_sync_dialog.rs)。 |
| API 测试 `api` | 选择集合、请求和环境，发送 HTTP 或 gRPC 请求并查看响应。请求可能修改远端数据；保存请求和历史会改变本地记录。授权信息和响应可能含敏感数据。 | 保留请求编辑和响应上下文，合并资源导航。请求发送、历史清理分别处理。依据[发送操作](../crates/operlith-tool-api/src/operations.rs)、[工作区保存](../crates/operlith-tool-api/src/workspace_save.rs)、[历史操作](../crates/operlith-tool-api/src/history_operations.rs)。 |
| Kafka `kafka` | 选择集群和 Topic，查询消息、消费组及分区状态，按权限发布消息或管理 Topic、ACL、Connect。发布和管理操作会改变远端集群。连接配置在本机保存。 | 保留集群与 Topic 身份，重构消息和管理任务反馈。消费者组分页回读与可选端点缺失需独立验收。依据[消息生产](../crates/operlith-tool-kafka/src/message_producer.rs)、[管理操作](../crates/operlith-tool-kafka/src/admin.rs)、[现有说明](07-kafka-workbench.md)。 |
| MQTT `mqtt` | 选择 Broker 配置，连接、订阅主题和发布消息。管理本地 Mosquitto 或动态安全配置会改变服务和客户端权限。配置与消息记录的保存范围需按操作核对。 | 保留订阅和发布，重构长时间连接与断开反馈。将本地服务和权限管理作为独立操作。依据[消息操作](../crates/operlith-tool-mqtt/src/mqtt_view/mqtt_operations.rs)、[订阅](../crates/operlith-tool-mqtt/src/mqtt_view/subscription_operations.rs)、[权限管理](../crates/operlith-tool-mqtt/src/mqtt_view/dynamic_security_operations.rs)。 |
| 版本管理 `vcs` | 打开本地 Git 仓库，查看文件、差异和历史，暂存、提交、切换分支、拉取或推送。操作可能修改工作树、索引、本地提交或远端引用。 | 保留仓库身份和变更预览，重构文件导航与操作结果。写操作明确仓库、分支和影响范围。依据[仓库打开](../crates/operlith-tool-vcs/src/views/vcs_view_ops_repo/repo_open.rs)、[提交面板](../crates/operlith-tool-vcs/src/views/workspace_commit.rs)、[远端操作](../crates/operlith-tool-vcs/src/views/vcs_view_ops_remote.rs)。 |
| SSH 管理 `ssh` | 选择主机配置建立终端或 SFTP 会话，浏览、上传、下载和删除文件，管理转发。命令作用于远端，传输改变本地或远端文件。JumpServer 连接与资产有独立身份。 | 保留连接及会话身份，合并资源导航。重构传输进度、取消和失败反馈，删除需明确目标。依据[连接操作](../crates/operlith-tool-ssh/src/views/ops_connection.rs)、[文件操作](../crates/operlith-tool-ssh/src/views/ops_files.rs)、[传输](../crates/operlith-tool-ssh/src/views/ops_transfer.rs)。 |
| 云存储 `object_storage` | 选择账号、存储桶和对象路径，列举、预览、上传、下载或删除对象。上传和删除改变远端对象，下载写入本地文件。挂载与账号配置有本地状态。基础设施提供 COS、OSS 和 S3 兼容驱动，具体操作依服务能力。 | 保留对象与账号身份，合并连接导航，重构传输冲突处理。按各驱动分别核对行为。依据[工作区操作](../crates/operlith-tool-object-storage/src/views/workspace_ops.rs)、[传输](../crates/operlith-tool-object-storage/src/views/transfer_ops.rs)、[删除](../crates/operlith-tool-object-storage/src/views/ops/destructive.rs)和[驱动选择](../crates/operlith-infra-object-storage/src/operator_cache.rs)。 |
| 容器管理 `container` | Docker 工作台可按连接查看容器、镜像、网络和存储卷的资源信息与日志等数据。具体操作依服务支持和只读设置。Kubernetes 有选择入口，当前只读查询尚未接入，相关操作不可用。 | 保留 Docker 资源与连接上下文，重构操作反馈。Kubernetes 接入与真实集群验收后置。依据[工具视图](../crates/operlith-tool-container/src/view.rs)和[服务限制](../crates/operlith-app/src/usecases/container_service.rs)。 |
| 系统监控 `system` | 读取本机 CPU、内存、磁盘、网络和进程采样，筛选进程并查看趋势。结束进程会改变系统状态，需核对进程身份与权限。采样可用性依平台和设备而异。 | 保留诊断和进程上下文，重构采样与显示调度。缺失或过期数据显示原因。依据[工作区](../crates/operlith-tool-system/src/workspace.rs)、[进程操作](../crates/operlith-tool-system/src/process_panel.rs)、[采样展示](../crates/operlith-tool-system/src/screens.rs)。 |
| 剪贴板 `clipboard` | 在 macOS 和 Windows 注册。启用后按设置采集剪贴内容，在本机保存、搜索、删除或粘贴。粘贴会影响目标应用，删除改变历史。采集范围受开关和排除设置影响。 | 保留可选的本地服务，合并设置入口，避免占据一级工作区。裁剪重复入口需先核对快捷键和抽屉使用。依据[历史操作](../crates/operlith-tool-clipboard/src/views/clipboard_view/ops.rs)、[快速粘贴](../crates/operlith-tool-clipboard/src/views/drawer/mod.rs)、[注册条件](../crates/operlith-bin/src/composition.rs)。 |

Linux 组合根不注册剪贴板入口。其他九个工具在组合根注册。注册成功与实际连接、权限和操作成功分别核验。

## 后续验收依据

首条验证用例为 Git 文件差异与暂存。使用隔离的本地测试仓库，准备一个含两个文件改动和一个未跟踪文件的工作树。先在[原型 Develop](prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)核对资源树、文件筛选、差异和选中状态，再在现有[差异视图](../crates/operlith-tool-vcs/src/views/workspace_diff.rs)查看同一文件。原型仅展示合成差异。

在现有[暂存操作](../crates/operlith-tool-vcs/src/views/vcs_view_ops_patch.rs)中核对暂存片段前后的仓库、文件和片段身份。暂存后用 `git diff --cached` 和 `git diff` 检查索引与工作树，未选改动应保留。切换文件或刷新后再次核对选择，过期片段应提示重新选择。失败时记录错误和实际索引状态。已有[状态转换测试](../crates/operlith-tool-vcs/src/views/vcs_view_ops_sync/tests.rs)覆盖暂存与取消暂存后的分组变化。

原型的目录范围筛选、文件选择和差异预览使用合成数据。原型显示只读差异。现有原生 Changes 视图支持按路径搜索、分组、暂存和撤回片段。提交与比较视图不提供片段写操作。

## Git 原生候选验收

PR #132 已合入 `main`，合入后的提交为 `6385582f`。以下记录以 `c8be5151` 为候选起点，包含后续的末尾换行修复。使用独立的 Git 工作台预览和临时仓库，仓库不配置远端。准备两个文件的改动和一个未跟踪文件，并在一个文件中准备两个分离片段。状态目录须为仓库外尚不存在的绝对路径。将下面的路径替换为本次创建的临时路径后启动。

```sh
cargo run --locked -p operlith-bin --example git-workbench-preview -- --repo /绝对/临时仓库 --state-dir /绝对/新状态目录
```

在最近列表打开该仓库。搜索不存在的路径应显示空结果，搜索 `SRC/` 应显示对应文件。选择 `src/service.rs`，逐个暂存两个片段并撤回。每一步用 `git diff --cached` 和 `git diff` 查看差异，核对索引仅包含已选择的片段，工作树与其他文件保持原样。用 `git show :src/service.rs` 读取索引中的文件字节。打开文件历史，核对路径和基线提交。对末尾没有换行的文件重复暂存与撤回，用 `git show :tests/service_tests.rs` 读取索引中的实际字节。

在 macOS ARM64、Rust 1.100.1 的 1280 × 800 GPUI 实窗中，搜索、空状态、片段暂存和撤回、文件历史均通过上述检查。第二片段的上下文包含末尾换行。末尾没有换行的 `tests/service_tests.rs` 暂存和撤回后，索引字节保持准确。

候选版本的 Git 仓库集成测试通过 17 项。VCS 库测试通过 193 项，忽略 6 项。可用以下命令复验驱动和视图的相关测试。

```sh
cargo test --locked -p operlith-infra-git --test integration repository_tests:: -- --test-threads=1
cargo test --locked -p operlith-tool-vcs --lib -- --test-threads=1
```

测试覆盖旧索引冲突和末尾换行状态变化后的旧片段标识。窗口操作使用真实临时仓库，索引和工作树由本机 Git 命令回读核对。

文件监听会合并刷新事件。索引上下文冲突会使 Git 拒绝应用。辅助技术、输入到实际显示的延迟及其他平台的原生窗口仍需单独验收。

### Git 外部工作树变更

基于 `6385582f` 的修复候选在 macOS ARM64、1280 × 800 原生窗口显示两个片段。用 shell 改写临时仓库的首个片段。验收进程通过 PATH 包装暂停监听触发的路径状态查询，最长 30 秒，用于模拟迟到结果。点击旧片段后，界面提示重新选择并显示新内容。Git 回读显示索引未变，工作树保留外部改写。释放查询后选择新片段重试，索引仅包含第一片段，第二片段留在工作树。

修复代码提交为 `db12ed1c` 和 `c78e2e73`。VCS 库测试通过 199 项，忽略 6 项，包含 4 项真实 Git 测试和 2 项 GPUI 无窗口调度测试。调度测试覆盖同状态全量刷新重读，以及切换仓库后旧错误不覆盖当前状态。检查与 Git 写索引之间，外部程序仍可能继续改写工作树。包含修复的 `main` 通过格式检查、全目标检查、严格 Clippy、构建和工作区测试。工作区测试通过 3,015 项，忽略 33 项。

### SFTP 本机集成

使用 `6385582f` 的 SSH 驱动，在本机 Debian 12/OpenSSH 独立 Compose 服务中运行 `openssh_sftp_round_trip_is_streamed_and_cleaned`，通过 1 项。服务使用回环动态端口，测试校验主机密钥并连接，完成上传、下载、远端字节回读和清理。测试服务已回收。

基于 `56a2e004` 的候选在 macOS ARM64、1280 × 800 GPUI 独立预览中，使用合成配置连接本机 Debian 12.15/OpenSSH 9.2 的标准 SFTP 服务。取消同名确认后，远端原内容保持。确认覆盖上传和本机同名下载后，本地与远端逐字节一致。512 MiB 上传在 96% 取消后，远端无目标或临时文件。原窗口误报“传输失败”。在 `3e361c15` 的候选中，约 7% 取消后，提示和任务行均显示已取消，任务行保留重试。独立回读确认无目标和残留。随后在窗口重试至 100%，远端与源文件的 SHA-256 一致，目录无额外临时文件。

真实服务的双向覆盖和取消测试通过 2 项，覆盖上传、下载和目录归档取消。取消处理提交为 `3e361c15`。应用按实际传输结果显示状态，迟到的取消请求不会改变已成功或独立失败的结果。断连修复提交为 `bcff3cf1`。断连后，驱动只重连一次，最多额外用 5 秒尝试清除本次已打开且未提交的临时普通文件。驱动不重放上传或扫描目录，保留原错误。真实服务的重连清理和持续离线提示测试通过 2 项。原目标和同目录哨兵文件保持原样，恢复后主动重试通过逐字节检查。持续离线时提示临时文件可能仍存在。断连时的原生操作和跨平台仍需验收。

最终候选的真实 SFTP 测试通过 5 项。格式、源码大小、全目标检查、严格 Clippy 和桌面构建通过。工作区测试通过 3,023 项，忽略 33 项。本轮测试容器、网络、镜像标签和合成密钥已清理。

```sh
cargo test --locked -p operlith-infra-ssh --test integration openssh_sftp_round_trip_is_streamed_and_cleaned -- --test-threads=1
cargo test --locked -p operlith-infra-ssh --test integration sftp_transfer_regression:: -- --test-threads=1
cargo test --locked -p operlith-infra-ssh --test integration sftp_disconnect:: -- --test-threads=1
```

运行前须配置隔离服务和测试连接。未配置 `OPERLITH_TEST_SSH_HOST` 时该测试会跳过实际连接。

### SFTP 断连原生检查

基于 `43a2b58b`，在 macOS ARM64、1280 × 800 的 `ui-preview -- ssh` 窗口，用合成配置连接本机隔离的 Debian 12.15/OpenSSH 9.2。两次同名上传均使用 768 MiB 文件。回环中继发现正在写入的专用临时文件后触发断连。

短暂断连后，任务约在 1% 显示失败，并提供重试和覆盖。直接回读确认旧目标和同目录核验文件逐字节保持原样，临时文件已清除。持续离线时任务也约在 1% 显示失败，两个原文件保持原样，留下一个未提交临时文件。任务行错误文字被截断，通知消失后无法读到完整残留提示。详情查看和恢复重试仍待原生复验。

详情修复提交为 `23c28a69`。GPUI 定向回归通过 1 项，覆盖焦点遍历、Enter 打开详情、完整复制和 Esc 关闭。已取消和已完成的任务不显示详情入口。`ui-preview ssh light 1280 800 --smoke` 确认窗口可打开并正常退出。Mac 锁屏，原生详情查看和网络恢复后的重试仍待复验。

`cargo test-all` 通过 3,024 项，失败 0 项，忽略 33 项。`cargo fmt-check`、源码大小、`cargo check-all`、`cargo clippy-all`、主二进制和预览构建均通过。本轮 Docker 服务和中继已回收。

本轮真实服务复验通过 5 项。运行前须配置隔离服务和测试连接。

```sh
cargo test --locked -p operlith-infra-ssh --test integration sftp_ -- --test-threads=1
```

### SQLite 权限恢复检查

基于 `825e3266`，使用隔离 SQLite 文件和目录。文件权限设为 `0444`、目录设为 `0555` 后，读取成功，写入返回只读错误 `code 8`。恢复权限不会主动刷新已打开的连接。`16188ca6` 在非手动事务的独立查询收到只读错误时关闭当前连接，保留错误供用户查看。此范围包含单批事务。用户显式重试时使用新连接。

独立回读验证值从 7 变为 8，确认失败写入未自动重放。检查覆盖 `UPDATE`、`RETURNING`、单批事务和手动事务失败后的回滚。只读期间再次查询可能缓存另一个只读连接。恢复后首次写入仍可能报一次只读错误，再次重试成功。原生窗口中的权限提示仍待复验。

SQLite 和 SQL 共享包测试通过 48 项。

```sh
cargo test --locked -p operlith-infra-sqlite -p operlith-infra-sql-shared -- --test-threads=1
```

### 查询与传输反馈离屏检查

在 GPUI 离屏窗口中，SFTP 多行错误撑开任务行，详情按钮位于约 `y=2081`，超出视口。`91392fa8` 修复后，任务摘要显示错误首行，并省略超出部分。详情保留完整错误。`360x640`、`1024x768`、`1440x900` 和 `360x240` 的检查覆盖详情入口、滚动至错误末尾、复制原文和关闭。定向测试通过 2 项。SSH 包测试通过 97 项，忽略 1 项。

`80b63777` 的 SQLite 查询页测试使用权限受控的临时文件。写入被拒绝后，错误卡片提供重试，编辑器保留原 SQL。恢复权限并点击重试后，独立回读确认值从 7 变为 8，失败写入未自动执行。定向测试通过 1 项，重复运行 6 次均通过。数据库客户端包测试通过 391 项。首页预览测试另通过 13 项。

```sh
cargo test --locked -p operlith-tool-ssh --lib transfer_detail_tests -- --test-threads=1
cargo test --locked -p operlith-tool-dbclient --lib sqlite_readonly_error_can_be_retried_without_replaying_writes -- --test-threads=1
cargo test --locked -p operlith-ui --example operlith-home -- --test-threads=1
```

以上交互由 GPUI 离屏测试执行。Mac 锁屏期间，原生详情、网络恢复重试和权限提示的实窗复验仍待进行。输入法组合、辅助技术和输入到屏幕可见反馈的延迟仍需相应设备证据。用户尚需确认[设计取舍与 V1 验收清单](#v0-设计取舍与-v1-验收清单)。

`cargo test-all` 通过 3,030 项，失败 0 项，忽略 33 项。`cargo fmt-check`、源码大小检查、`cargo check-all`、`cargo clippy-all`、主程序和预览构建均通过。SSH、SQLite Designer、System 的 `1280x800 --smoke` 均正常打开并退出。Mac 锁屏期间，启动检查无法验证原生窗口交互。

### 数据库隔离服务检查

本机隔离 Compose 使用 MySQL 8.4.13 和 PostgreSQL 17.12，回环端口分别为 `54648`、`54647`。两项服务健康检查、TCP 连接和真实认证查询均通过。集成测试通过 35 项，另有 2 项因未准备完整种子数据而跳过。已执行项覆盖查询、错误、事务、保存点、独立回读和迁移。两个独立项目的容器、网络和卷均已清理。

运行前需配置隔离服务和对应测试数据。

```sh
cargo test --locked -p operlith-infra-postgres -p operlith-infra-mysql --test integration --test transaction_savepoints --test migration_replay -- --test-threads=1 --nocapture
```

### 系统诊断检查

源码审核确认真实采样间隔可调整。当前没有真实暂停和恢复入口，HTML 原型中的暂停状态仅用于演示。合成测试中，`process_panel` 通过 8 项，进程身份、详情线程数和延迟采样状态各通过 1 项。

`e34073bf` 在 macOS ARM64 的系统包测试通过 116 项，其中 `real_process_search_and_exit_reconcile_details` 通过 1 项。测试启动两个专用 `sleep` 进程，由实际 `HostCollector` 采样。GPUI 离屏检查按名称和 PID 筛选、选择详情，以及进程退出后清除所选项和详情。测试进程与资源已回收。`ui-preview system light 1280 800 --smoke` 通过启动和退出检查。Mac 锁屏，进程筛选和退出仍需在原生窗口复验。

`3dd1ff19` 的系统包测试通过 117 项。`confirmed_action_ends_only_the_selected_owned_process` 使用实际采样核对两个专用子进程的身份。GPUI 离屏点击结束任务后，取消操作保留两个进程。确认操作通过生产入口向选中的进程发送 `SIGTERM`，对照进程仍存活。新采样清除已退出进程的详情。测试进程与临时目录已回收。Mac 锁屏，原生窗口的确认交互仍待复验。

```sh
cargo test --locked -p operlith-tool-system real_process_search_and_exit_reconcile_details -- --test-threads=1
cargo test --locked -p operlith-tool-system -- --test-threads=1
```

`ef8e5d2f` 使用合成快照驱动实际 GPUI 屏幕控制器。`process_screen_recovers_after_stale_and_missing_samples` 通过 1 项。采样依次从 `Current` 变为 `Stale`、`Unavailable`，再由新采样恢复为 `Current`。过期时原采样时刻和历史长度保持不变。不可用时保留原因，历史曲线保留断点。进程选择的身份和详情在状态变化中保持。系统包测试通过 118 项，严格 Clippy 通过。该检查使用 GPUI 离屏环境，Mac 原生窗口仍待解锁复验。

```sh
cargo test --locked -p operlith-tool-system process_screen_recovers_after_stale_and_missing_samples -- --test-threads=1
```

### 真实 SFTP 恢复复验

本轮在本机隔离 Compose 的 Debian 12.15/OpenSSH 9.2 服务上再次运行 [SFTP 断连检查](#sftp-断连原生检查)中的驱动集成命令，通过 5 项。直连认证和回环中继恢复后的认证均已核验。测试使用专用目录和合成文件，检查上传、覆盖、取消和断线恢复。

`5810221f` 的 SFTP 恢复联动测试通过 1 项。首次上传经 `SshService` 排队并执行。GPUI 离屏打开失败详情并复制完整错误。独立下载确认旧目标和对照文件保持原样，专用临时文件仍存在。中继恢复后任务未自动重放。测试点击覆盖并确认，回读新目标的 16 MiB 内容和对照文件，字节均与预期一致。首次上传未经过系统文件选择器。Mac 锁屏，原生详情和恢复重试仍待实窗复验。

在 Mac 本机使用 Docker Compose、Python 3、`ssh` 和 `ssh-keygen` 运行下列命令。脚本从现有 SSH 测试镜像定义创建独立服务，固定主机公钥，通过回环中继触发一次断线。脚本结束时清理本轮容器、网络、卷、镜像和临时密钥。独立运行通过 1 项，断线计数为 1，退出码为 0。

```sh
python3 scripts/ssh-test/recovery-test.py
```

本轮 `cargo test-all` 通过 3,031 项，失败 0 项，忽略 34 项。真实 SFTP 恢复测试需单独运行上述脚本。格式、源码大小、`cargo check-all`、`cargo clippy-all`、主程序和预览构建均通过。SSH 和 System 的 `1280x800 --smoke` 启动与退出检查通过，实窗交互仍待复验。

### SFTP 写入能力检查

基于 `dcc2646f`，GPUI 离屏测试模拟目录已显示、SFTP 能力为 `Available`、操作系统为 `Unknown` 且平台探测仍在进行。原版上传入口仍可通过键盘获得焦点。服务的写入检查会拒绝未知平台上的写操作。

`eb13f845` 对齐写入入口与能力状态，离屏测试通过 1 项。平台未知或 SFTP 能力失败时，上传和新建目录无法获得焦点。平台与 SFTP 能力确认后，两个入口恢复。测试点击新建，确认就绪时打开对话框，未就绪时不打开。测试中的刷新入口保持可用，生产连接隐藏写入控件。界面在执行写操作前再次检查能力。远程编辑器在能力未确认时禁用保存并保留草稿。菜单和编辑器交互仍待单独复验。

SSH 包测试通过 98 项，忽略 2 项，严格 Clippy 通过。使用[真实 SFTP 恢复复验](#真实-sftp-恢复复验)脚本另行通过 1 项，测试资源已清理。`cargo test-all` 通过 3,032 项，失败 0 项，忽略 34 项。格式、源码大小、全仓检查、严格 Clippy、主程序和预览构建通过。SSH 预览的 `1280x800 --smoke` 启动与退出检查通过。Mac 原生窗口、输入法、辅助技术、输入到屏幕可见反馈的延迟和用户设计确认仍待完成。

```sh
cargo test --locked -p operlith-tool-ssh --lib sftp_writes_wait_for_confirmed_platform_and_channel -- --test-threads=1
```

## 本机验证记录

基线 `abce9bdb`，macOS ARM64，Rust 1.100.1。

- `cargo test --locked -p operlith-infra-git --test integration repository_tests:: -- --test-threads=1` 通过 13 项。使用真实临时仓库验证读回、局部暂存撤回和路径筛选。
- `cargo test --locked -p operlith-infra-sqlite -- --test-threads=1` 通过 6 项。使用临时数据库验证查询和事务回读。
- `cargo test --locked -p operlith-tool-system observation_tests -- --test-threads=1` 通过 3 项。使用合成数据验证状态模型区分过期与权限状态。

这些结果覆盖驱动和状态模型。其他界面示例测试此次未单独重跑。原生窗口中的完整流程、真实权限和显示延迟仍需按用例验收。

### 后续本机原生检查

[PR #133](https://github.com/bruceblink/operlith/pull/133) 已合入 `main`，合入提交为 `1c141aab`。首轮 SQLite 和系统窗口检查基于 `6385582f`，使用 macOS ARM64、1280 × 800 原生窗口。SQLite 使用隔离临时数据库，验证连接、`main/users` 对象树、种子行、手写查询、语法错误和重试后恢复数据。修复后的 SQLite 原生复验基于 `62f7325a`，该提交只包含 SQLite 驱动和预览测试。变基后的提交为 `9df36ab6`。`SELECT id FROM users WHERE 0` 显示 `id integer` 列和零行。零行 `UPDATE` 显示 0 行受影响。手动事务将 `quota` 更新为 13 后显示 1 行受影响，回滚后原生查询和独立 SQLite 回读均为 12。系统概览与内存页可往返切换，读取真实本机汇总采样和历史曲线。进程表交互、真实权限与恢复、暂停和显示延迟仍未验收。

可使用以下命令启动候选窗口，也可从数据库窗口切换到系统页。

```sh
cargo run --locked -p operlith-bin --example ui-preview -- sqlite-designer light 1280 800
cargo run --locked -p operlith-bin --example ui-preview -- system light 1280 800
```

SQLite 驱动测试通过 8 项，SQLite 预览目标测试通过 1 项。系统进程状态、身份和详情的合成回归测试通过，不代表实际权限已验证。

```sh
cargo test --locked -p operlith-infra-sqlite -- --test-threads=1
cargo test --locked -p operlith-bin --example ui-preview sqlite_designer_preview_seeds_local_table_and_only_registers_sqlite -- --test-threads=1
```

1. 先由用户检视上述取舍。以隔离资源为每项保留用例记录输入身份、预期结果、失败和取消行为。
2. 工作空间与 Git/SFTP 优先检查筛选后身份、切换资源后的迟到结果、传输取消和工作树变更。数据工作区分别检查 SQL、Redis、MongoDB 的实际语义和写入回读。系统诊断检查采样时刻、缺失、过期与进程身份变化。
3. [首页预览测试](../crates/operlith-ui/examples/operlith-home/tests.rs)、[数据库结果错误测试](../crates/operlith-tool-dbclient/src/views/query_tab/error_feedback_tests.rs)、[API 请求测试](../crates/operlith-tool-api/src/request_roundtrip_tests.rs)和[系统屏幕测试](../crates/operlith-tool-system/src/screen_tests/rendered_screens.rs)提供现有测试入口。此次盘点未重新运行这些测试，真实服务和原生验收结果按[主线计划](01-development-plan.md)及[验收标准](04-ui-acceptance-standard.md)分别记录。
4. 按[单文件原型](prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)检查空、等待、错误、取消、过期、权限和任务反馈。用户确认设计与可检验条件后，才关闭 V0。

## V0 设计取舍与 V1 验收清单

以下供用户检视。视觉参考仅使用 [PR #127 单文件原型](prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)，功能取舍以本页用例盘点和 [VNext 设计](10-vnext-product-design.md)为依据。原型使用合成数据。当前建议尚待用户确认，V0 保持进行中。

| 关键流程 | 建议取舍 | 验收条件 |
|---|---|---|
| 工作空间与开发资源 | 按项目、环境和连接组织资源。首页区分最近使用与收藏。Git 保留仓库、文件、片段身份。SFTP 保留主机、路径、覆盖确认和传输任务。 | 搜索和切换资源后保持正确选择。旧结果不覆盖新资源。Git 暂存与撤回后回读索引。SFTP 使用隔离服务验证覆盖、取消、断线和恢复，回读目标与临时文件状态。 |
| 数据工作区 | SQL 保留连接、对象、查询和事务上下文。Redis 与 MongoDB 保留各自的数据操作。结果按页和内存预算展示。 | 使用隔离数据库核对对象、空结果列、查询、取消、写入与回滚。断线或失败时保留输入并说明结果。缺少可靠行标识时禁用写入。大结果滚动与分页不串连接。 |
| 运行与诊断 | 统一总览、趋势和进程明细。采样与显示独立调度，显示采样时刻、缺失和过期。系统原型的 Pause preview 只切换合成演示状态，V0 未要求实现原生暂停。 | 调整采样间隔，核对真实采样与历史。筛选、排序及进程退出后保持正确身份。检查过期和权限不足提示。使用自行启动的测试进程验证结束动作及结果。 |

V1 使用固定合成数据验证共享外壳的资源导航、标签、命令面板、主题、任务与访问反馈。三个流程的真实连接、写入、取消、恢复和结果回读在 V2 按各工具语义验收。空、等待、失败、取消和权限状态应有文字说明。写入和危险操作须显示目标及影响。其余工具按[主线计划](01-development-plan.md)的 V3 顺序推进。用户需确认上述取舍、原型视觉方向和 V1 验收范围。

V1 的性能候选使用三组固定负载。Git 或文件对象覆盖 1k、10k、100k 项，系统进程覆盖 1k、10k 项，数据库结果覆盖 10k、100k 行并包含宽表、长文本和慢查询。检查可见行数、选择稳定性、迟到结果隔离、取消和内存上限。完整负载定义见 [VNext 性能办法](10-vnext-product-design.md#性能设计原则及比较办法)。

本轮候选 `e34073bf` 使用 macOS ARM64、Rust 1.100.1。`cargo test-all` 通过 3,027 项，失败 0 项，忽略 33 项。格式、源码大小、`cargo check-all`、`cargo clippy-all`、主程序和预览构建均通过。SQLite 设计器和系统预览在 `1280x800` 下通过 `--smoke` 启动与退出检查。Mac 锁屏，权限提示、SFTP 恢复和系统进程操作仍待实窗复验。

### 验收证据与范围

基于 `825e3266` 在 Mac 使用 Chrome 159.0.8154.113、Playwright 1.66.1 按[原型说明](prototypes/operlith-v0.5/README.md)离屏复验。`verify.cjs`、`mobile-test.cjs`、`reach.cjs`、`contrast.cjs` 均通过。对应结果为 109 项、614 项和 140 个页面状态、16 项、14 组颜色，最低对比度为 4.858245456:1。脚本未记录 JavaScript 错误或 HTTP(S) 请求。此轮未修改 HTML，离屏结果不覆盖真实输入法或辅助技术。

- Mac 优先使用 ARM64 原生窗口和隔离资源。Git 片段与外部变更见 [Git 原生候选验收](#git-原生候选验收)，SQLite 与系统概览见[后续本机原生检查](#后续本机原生检查)，SFTP 断连见 [SFTP 断连原生检查](#sftp-断连原生检查)。已有结果只覆盖所记录的候选与操作。SFTP 详情和恢复重试、系统进程筛选和退出仍待实窗复验。
- 按 [UI 验收标准](04-ui-acceptance-standard.md)检查 `360x640`、`1024x768`、`1440x900`，弹窗追加 `360x240`。分别记录离屏布局、键盘和真实窗口结果。中文输入法组合、辅助技术、真实权限与缩放需要对应设备或系统设置验证，未取得证据时保留待验收。
- Windows x64 和 Linux x86_64 的原生交互仍需在各自环境核验。Mac 优先不改变[正式发布平台](06-desktop-release.md)，也不代表其他平台已验收。
- 按 [VNext 性能办法](10-vnext-product-design.md#性能设计原则及比较办法)固定 Release 构建、设备、刷新率、数据量和操作脚本，至少测五次。记录冷启动、热启动、P50/P95/P99、资源占用、帧时间与回收。输入到可见反馈需合成器记录或同步高帧率录像。当前缺少该证据，候选目标尚未实测确认。
