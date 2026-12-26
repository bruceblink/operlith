# Operlith 插件接口与开发手册

> 适用基线：Operlith `0.9.2` 的第一阶段静态 Rust/GPUI 插件和第二阶段可安装插件基础模型。
> 更新日期：2026-11-13。
> 本文合并接口设计与开发方法；任务、状态和执行顺序只在[主线开发计划](01-development-plan.md)维护。

> 项目边界：本文只描述本仓库的原生静态插件和可安装插件基础。浏览器工具和其他宿主渲染插件平台属于外部独立范围，不属于本项目接口。本项目不新增共享插件协议、共享运行时或共享代码。

## 术语与命名

| 名称 | English / Acronym | 本手册中的职责 | 不表示什么 |
|---|---|---|---|
| 静态插件 | Built-in Plugin | 编译进 Operlith、通过 Rust 接口注册的工具 | 不表示可从外部目录动态加载 |
| 可安装插件 | Installable Plugin | 由插件包清单描述、可持久化安装状态的外部插件候选 | 当前不表示已启动外部进程或已执行第三方代码 |
| 插件清单 | Plugin Descriptor | 描述身份、API 版本、入口、能力和设置模式 | 不表示已经授予全部权限 |
| 插件包清单 | Plugin Package Manifest | 描述包版本、运行时、入口、能力和 SHA-256 摘要 | 不替代签名验证、沙箱和安装器 |
| 插件宿主 | Static Plugin Host | 按顺序注册、初始化、诊断和关闭静态插件 | 不执行外部不受信任代码 |
| 插件上下文 | Plugin Context | 在生命周期回调中标识插件并检查可用状态和能力授权 | 不提供对 Shell 或 GPUI 内部状态的直接访问 |
| 工具入口 | Tool Entry | 插件声明的稳定显示或执行入口 | 不要求复杂工作台使用标准表单 |
| 计算适配 | Compute Adapter | 无 UI、凭据和外部副作用的计算接口 | 不获得桌面文件、网络或 GPUI 能力 |
| 插件目录获取器 | `PluginPackageCatalogFetcher` | 按调用方请求获取并校验受限 HTTPS 目录 | 不代表目录已签名、可信、已安装或会执行代码 |
| 插件目录存储器 | `PluginPackageCatalogStore` | 保存已解析目录并在失败时保留旧 `catalog.json` | 不负责联网、签名、安装或执行插件 |

本手册适用于 `bruceblink/operlith` 的静态插件 API 和可安装插件基础模型。系统监控试点和九批保留工具迁移已进入代码基线。
当前可安装插件阶段解析本地目录清单、校验并安装本地解包目录或受限本地 `tar.gz` 归档、持久化本地状态，并已具备最小进程外握手与入口调用宿主。下载器可以接收已校验目录条目并把归档保存到新的本地缓存文件，设置页提供下载状态反馈；目录获取器已提供受限的手动 HTTPS 获取和本地原子保存。跨语言 ABI、签名和沙箱仍未实现。

## 平台与插件责任

平台负责版本校验、注册、目录、生命周期、设置、秘密、任务预算、诊断和 UI 宿主。
插件提供描述、元数据、业务逻辑和生命周期回调，通过受控上下文使用已授予的能力。
复杂数据库、API、Git、SSH、容器和系统监控工作台继续使用可信 Rust/GPUI 专用视图。
通用插件上下文不暴露 `Storage`、连接配置、文件路径、`Shell` 或 GPUI 窗口对象。

下图只表示静态登记和受控调用。布局按 A4 竖版组织；长职责在正文解释。

```mermaid
flowchart TB
    Descriptor[插件描述] --> Validator[宿主校验]
    Validator --> Host[StaticPluginHost]
    Host --> Registry[ToolRegistry]
    Registry --> Shell["Shell<br/>Activity Bar"]
    Host --> Context[PluginContext]
    Plugin[插件逻辑] --> Entry[工具入口适配]
    Entry --> Host
    Plugin --> Context
    Context --> Services["能力、设置<br/>秘密与任务"]
```

| 组件 | 职责与限制 |
|---|---|
| `PluginDescriptor` / `PluginEntryDescriptor` | 描述静态插件身份、API 版本、入口、能力和设置 |
| `PluginPackageManifest` | 描述可安装包的 ID、SemVer、宿主 API、`process` 运行时、相对入口、能力和 SHA-256；不执行包内容 |
| `PluginInstallationStore` | 保存 `installed`、`enabled`、`disabled` 和 `quarantined` 状态；不负责下载或升级 |
| `PluginPackageInstaller` | 校验本地 `plugin.json`、摘要和包内路径，原子替换或卸载版本目录；不下载、不执行入口 |
| `PluginPackageDownloader` | 使用受限 HTTPS 客户端把已校验目录条目下载到新的缓存文件并核对 SHA-256；不安装、不改变状态、不执行入口 |
| `PluginPackageCatalogFetcher` | 只在调用方主动请求时获取 HTTPS 目录；旧 API 保持 v1 兼容，document API 校验 signed envelope；不启动时联网、不安装、不执行 |
| `PluginPackageCatalogStore` | 保存 v1 或已核验 signed document 到同目录临时文件并原子替换 `catalog.json`；加载 document 时重新检查来源和信任策略；失败时保留旧文件 |
| `PluginPackageCatalogDocument` / `PluginPackageCatalogTrustPolicy` | 解析 v1 兼容目录或 v2 signed envelope，使用 Ed25519 和来源前缀验证信任；不负责联网、持久化或 UI 动作门控 |
| `PluginProcessHost` | 校验包内入口、启动外部进程、完成握手和有界入口调用；Unix 使用独立进程组，Windows 使用 Job Object 清理进程树；不提供签名或沙箱 |
| `StaticPluginHost` | 校验、注册、初始化、关闭、执行和失败隔离；不负责动态发现或进程管理 |
| `PluginContext` | 提供生命周期检查、权限、快照和有界任务；不暴露宿主内部对象 |
| `ToolRegistry` | 登记工具可见性和顺序，不作为业务服务容器 |
| `PluginCatalog` | 展示第一方入口、平台、能力和审核状态，不执行目录代码 |

## API 版本与身份

宿主 API 为 `PluginApiVersion(1, 0)`。插件主版本必须相同，插件次版本不得高于宿主。
不兼容版本在注册阶段拒绝，并记录双方版本；插件发布版本不能替代 API 兼容检查。
未来若引入非 Rust 承载方式，身份、版本和能力校验仍须在创建任务或视图前完成。

### 可安装插件清单和本地状态

`PluginPackageManifest` 是外部插件接入的第一层数据约定。它要求插件 ID 使用现有小写 ASCII 规则，版本使用 SemVer，运行时当前固定为 `process`，入口必须是包内相对路径，能力必须属于宿主已知集合，包摘要必须是小写 64 位 SHA-256。清单解析成功只表示元数据可接受，不表示包可信或可以执行。

`PluginInstallationStore` 将记录保存到指定目录的 `installed.json`。每条记录包含清单、`installed`、`enabled`、`disabled` 或 `quarantined` 状态和有界的最近错误。状态文件写入使用同目录临时文件、完整写入和同步后替换；加载时重新执行清单校验。设置页可以把已安装插件切换为 `enabled` 或 `disabled`，按钮调用同一存储接口并立即更新显示。该操作不绕过清单和权限校验，不启动外部进程。

进程外宿主在使用 `enabled` 状态前会重新核对包摘要，并执行握手、消息大小、超时和崩溃隔离；签名验证和操作系统权限隔离仍未实现。安装、更新和卸载必须继续使用独立的原子包目录与回滚记录。

`PluginProcessHost` 使用 `PluginPackageManifest.entrypoint` 解析包内普通文件，拒绝绝对路径、父目录和符号链接。宿主清空继承环境，只保留 `PATH`、Windows `SystemRoot` 和 `OPERLITH_PLUGIN_ID`、`OPERLITH_PLUGIN_PROTOCOL_VERSION`、`OPERLITH_PLUGIN_PACKAGE_ROOT`。握手通过后，入口调用按请求顺序发送，超时或协议错误会结束当前会话。stderr 只保留有界尾部，不把完整进程输出写入日志。

`PluginPackageInstaller` 从本地解包目录读取 `plugin.json`，也可以通过 `install_from_archive` 接收受限本地 `tar.gz` 归档。归档先读取快照，再扫描和解包；压缩后最多 `64 MiB`，最多 `1024` 项，解包内容最多 `64 MiB`，拒绝父目录、根路径、重复路径、符号链接、硬链接和特殊文件。解包结果继续交给目录安装器，使用稳定的相对文件路径和文件内容计算 SHA-256，清单文件不参与自身摘要。目录安装器还拒绝源目录位于包目录内、符号链接和不支持的文件类型；有效包先复制到临时目录，再备份旧版本目录并替换，状态保存失败时恢复旧版本目录。卸载时先校验状态对应的版本目录，再将目录改名为同级备份，删除状态后清理备份；状态操作或清理失败会尝试恢复目录和状态，不删除其他插件或版本。插件设置页提供确认后的卸载入口和本地归档安装入口；归档选择和安装在后台执行，成功后更新插件行，失败时保留列表并显示错误状态卡。状态保存失败、卸载失败和安装记录中的最近错误使用统一的错误状态卡显示，包含错误标题、图标、边框和稳定调试选择器；该反馈只改变显示，不改变状态存储或恢复逻辑。

`PluginPackageCatalog::parse_json` 用于读取本地 v1 目录清单候选。它只校验格式和包元数据，不发起 HTTP 请求，不下载归档，不解包，不执行代码，也不改变安装状态。`PluginPackageCatalogDocument` 另外解析 v2 signed envelope，对固定 payload 执行 Ed25519 校验，并检查 `key_id` 与 HTTPS 来源前缀绑定。内置发行密钥标识为 `operlith-release-2026-v1`，来源前缀为 `https://raw.githubusercontent.com/bruceblink/operlith/refs/tags/`。v1 目录保留 `LegacyUnsigned` 状态，只能作为未验证候选展示。目录清单条目通过格式校验和信任策略后才能进入可信下载或安装流程。获取器、存储器和设置页仍需显式传递并检查信任状态。

`PluginPackageDownloader` 只接受已经通过 `PluginPackageCatalogEntry::validate` 的候选。目录字段 `archive_sha256` 表示整个 `.tar.gz` 归档的摘要；包内 `PluginPackageManifest.package_sha256` 表示解包文件内容摘要。生产构造器默认使用 HTTPS、要求 `HTTP 200`、禁止重定向，并同时限制响应头和流式累计大小为 `64 MiB`。下载内容先写同目录临时文件，完成 `flush`、`sync_all` 和归档 SHA-256 核对后再通过不覆盖的原子发布完成落盘；最终目标父目录拒绝符号链接或非目录，已存在目标文件不会被覆盖。`PluginPackageDownloader::new` 使用 workspace 的 `rustls-no-provider`，应用启动层必须先安装 TLS provider；`download_to_managed_runtime` 为 GPUI 等非 Tokio 执行器提供专用 runtime 入口。下载器不调用安装器或执行包内容。当前已使用本地 Docker HTTPS fixture 验证真实 `tar.gz` 成功落盘、SHA-256、HTTP 错误、超量响应、摘要错误和临时文件清理；公网证书链、真实设置页点击和下载后安装仍需独立验收。

`PluginPackageCatalogFetcher` 只接受 HTTPS、无用户信息/查询参数/片段的目录源地址，使用 10 秒连接超时、20 秒总超时、HTTP 200 和禁止重定向策略。响应的 `Content-Length` 与流式累计读取都受 `MAX_PLUGIN_CATALOG_MANIFEST_BYTES` 限制。旧 API 使用 `PluginPackageCatalog::parse_json` 保持 v1 兼容；document API 使用 `PluginPackageCatalogDocument::parse_json` 验证 v2 签名、来源前缀和 `PluginPackageCatalogTrustPolicy`。`PluginPackageCatalogStore` 将已解析 document 的 JSON 字节写入同目录临时文件，执行 `flush`、`sync_all` 后原子替换；获取、解析、签名或保存失败时不改变旧的 `catalog.json`。插件设置页仍恢复 `plugin_catalog_source_url` 偏好，下一切片需要改用 document API 并把 `LegacyUnsigned` 与 `Verified` 状态传到动作门控。当前已使用本地 Docker HTTPS fixture 验证旧版成功目录、HTTP 错误、重定向、超量响应和旧文件保留；签名 HTTPS fixture、设置页信任状态和下载/安装门控仍需独立验收。

设置页的目录候选使用稳定的下载按钮和“待下载”“下载中”“已下载”“安装中”“已安装”状态。缓存根目录由应用组合根注入到插件状态目录下的 `downloads` 子目录；下载完成后通过 `PluginPackageCache` 写入受限原子索引，应用重启或目录刷新后按当前目录重新核验索引和归档摘要，并恢复匹配候选的“安装”动作。候选头部和动作区域允许换行，能力文本可以换行，长下载地址使用单行省略；状态颜色只提供视觉提示，不改变动作逻辑。下载失败或安装失败显示统一错误状态卡，安装失败保留缓存并允许重试，成功后更新 `installed.json` 并清理索引和归档。旧随机命名缓存不迁移，真实窗口点击仍未验收。

目录候选安装使用 `PluginPackageInstaller::install_catalog_archive`。安装按钮触发时重新读取归档并核对 `archive_sha256`，临时解包后逐项核对包内清单的 ID、名称、版本、API、运行时和能力集合，再调用现有入口解析、内容摘要和原子安装流程。目录清单没有入口字段，因此入口路径只由包内清单和安装器校验。归档摘要和解包内容摘要不能互换。

应用从插件状态目录读取 `catalog.json`，校验成功后把候选注入插件设置页。设置页只展示候选元数据；空目录、损坏清单和不兼容条目不会阻止内置工具启动，也不会写入安装状态。

当前实现可以使用 `operlith-plugin-helper` 完成跨平台真实进程的握手、回显调用和关闭验收；启动前还会重新核对包摘要。该辅助进程只服务测试，不是主程序入口。macOS/Linux 入口启动时创建独立 Unix process group，Windows 入口启动后立即加入配置了 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` 的 Job Object；协议错误、调用超时和关闭超时时先终止进程组或 Job Object，再回收直接子进程。Windows Job Object 的真实子孙进程验收需要 Windows 运行环境；公网来源信任、签名、沙箱、资源配额和第三方窗口仍需独立切片。

| 项目 | 接口上限与兼容要求 |
|---|---|
| `PluginId` | 小写 ASCII 稳定标识，最多 `64` 字节；显示名称不作身份 |
| 入口 | ID 最多 `128` 字节，单插件最多 `16` 个，ID 在插件内唯一 |
| 旧单入口描述 | 未显式提供 `entries` 时由宿主生成兼容入口 |
| 输入/输出声明 | `Text`、`Json` 或 `Binary`；入口载荷声明最多 `4 MiB`，实际执行还受任务结果预算限制 |
| 描述校验 | 名称、说明、设置和入口遵守领域上限；重复入口或缺少主入口时整组拒绝 |

## 能力范围

插件必须使用稳定的小写 ASCII `PluginId`，入口 ID 必须与工具元数据 ID 一致。宿主当前接受的能力只有 `ui.entry`、`ui.notification`、`storage.plugin` 和 `task.scoped`。插件不能直接读取全局配置、其他插件设置、凭据、连接配置或 `operlith-ui` 内部对象。

| 能力 | 允许用途 | 边界 |
|---|---|---|
| `ui.entry` | 登记和显示入口 | 不直接修改 Shell 或创建外部窗口 |
| `ui.notification` | 宿主内通知 | 不发送外部消息 |
| `storage.plugin` | 当前插件的普通/敏感快照 | 不读取原始存储、其他插件或用户连接 |
| `task.scoped` | 受生命周期约束的有界任务 | 不创建无限任务或绕过取消 |

任意文件、网络、子进程、系统密钥环和数据库访问不属于上述默认能力。

## 创建工具插件

插件实现 `operlith_domain::Tool`，把工具身份集中在 `ToolMeta`，再用 `StaticPluginAdapter` 接入宿主：

```rust
use std::sync::Arc;
use operlith_app::{StaticPluginAdapter, StaticPluginHost};
use operlith_domain::{Tool, ToolMeta};

struct ExampleTool { meta: ToolMeta }

impl ExampleTool {
    fn new() -> Self {
        Self { meta: ToolMeta::new("example", "Example", "A bounded example tool") }
    }
}

impl Tool for ExampleTool {
    fn meta(&self) -> &ToolMeta { &self.meta }
}

fn register_example(host: &StaticPluginHost) -> Result<(), Box<dyn std::error::Error>> {
    let tool: Arc<dyn Tool> = Arc::new(ExampleTool::new());
    host.register_plugin(Arc::new(StaticPluginAdapter::from_tool(tool)?))?;
    Ok(())
}
```

需要自定义资源清理时，实现 `StaticPlugin` 的 `initialize` 和 `shutdown`。初始化失败只禁用当前插件；宿主继续处理后续插件。关闭按成功初始化的逆序执行，关闭后的 `PluginContext::ensure_available` 会拒绝迟到调用。

正常生命周期依次为注册、初始化中、就绪、关闭中和卸载。注册失败撤销当前插件入口与目录登记；
初始化失败停止当前插件任务并记录 `Initialize` 错误；关闭失败记录 `Shutdown` 错误并继续处理其他插件。
卸载时发送取消信号，已保存的上下文拒绝迟到调用。错误与诊断只保留有界摘要，不回显秘密或请求正文。

## 多入口和标准入口

一个插件可以通过 `PluginDescriptor::with_entries` 声明多个 `PluginEntryDescriptor`。每个入口必须有稳定 ID、显示名称、输入/输出数据类型和载荷上限；所有入口由宿主一次校验、一次注册，任一入口无效时整组拒绝。复杂工作台可以注册自己的 GPUI 视图，轻量入口使用平台标准入口面板，不得把网页页面嵌入桌面窗口。

入口执行必须经过 `StaticPluginHost::execute_entry`。宿主先检查插件状态、入口 ID、输入大小、任务能力、超时和结果字节预算；插件不能绕过宿主直接创建无限任务或把结果写入其他插件状态。

需要记录成功入口运行指标时，使用返回的 `PluginTaskExecution::join_with_metrics()`。它返回 `PluginTaskCompletion`，可读取受预算保护的结果、`elapsed()` 和 `output_bytes()`；需要同时记录取消、超时或失败时，使用 `join_with_outcome()` 返回的 `PluginTaskOutcome`。普通调用继续使用 `join()`，以保持只关心结果的接口不变。`elapsed()` 从任务提交开始计时，包含调度等待，只用于 headless 运行记录，不等同于 GPUI 首帧时间或进程级内存测量。

任务预算由 `operlith-app::plugin_tasks` 执行：单插件最多 `8` 个活动任务，名称最多 `128` 字节且
拒绝控制字符，最长运行 `60s`，单次结果最多 `1 MiB`。入口上限可以进一步收紧预算。
输入先检查大小再占用任务名额；超时、关闭、卸载和用户取消都发送取消信号。
入口执行错误最多保留 `512` 字节，并保持 UTF-8 边界。接口声明的 `4 MiB` 不放宽任务结果的 `1 MiB` 限制。

## 第一方目录和双端核心

每个静态插件注册成功后，宿主会从 `catalog_entries` 生成第一方目录项。默认实现只声明桌面原生支持；只有已经提供独立 Web/WASM 计算适配的入口才允许覆盖该方法并标记 `web: true`。目录记录 API 版本、能力、数据处理范围和审核状态，不执行目录中的代码。

```rust
use operlith_app::PluginCatalogEntry;

impl StaticPlugin for ExamplePlugin {
    // descriptor/tool/execute implementations omitted
    fn catalog_entries(&self) -> Vec<PluginCatalogEntry> {
        self.descriptor()
            .entry_descriptors()
            .iter()
            .map(|entry| {
                PluginCatalogEntry::desktop_only(self.descriptor(), entry)
                    .with_web_support(true)
            })
            .collect()
    }
}
```

桌面端直接调用现有工具的 Rust 核心。浏览器端属于独立实现范围。Operlith 的 WASM 适配不在当前路线内，不能获得桌面凭据、网络、文件系统或 GPUI 能力。此前的 JSON Path/WASM 参考实现已经移除；新的计算插件只有在用户明确说明后才进入计划。

## 插件设置和敏感数据

普通设置只通过 `PluginSettingsSnapshot` 进入插件，敏感设置只通过 `PluginSecretStore` 进入插件。插件不得把密码、令牌、连接配置、原始业务数据或完整请求正文写入日志、目录元数据、普通设置或错误文本。跨项目数据交换不属于当前插件平台范围；如需增加，必须先得到用户明确说明并单独设计数据边界。

## 清单、设置和生命周期

需要声明完整描述时，使用 `PluginDescriptor::new`，再通过 builder 添加说明、能力和设置。设置只允许 `Boolean`、`Integer`、`String`、`Enum` 和 `StringList`，并受数量、长度和枚举值上限约束。API 主版本不同、重复插件 ID、重复入口 ID、未知能力、非法设置键和默认值类型错误都会在注册阶段返回诊断。

`operlith-bin` 在启动时创建 `StaticPluginHost`，注册内置工具后调用 `initialize_all`；退出时调用 `shutdown_all`。插件状态包括 `Registered`、`Initializing`、`Ready`、`ShuttingDown`、`Failed` 和 `Unloaded`。一个插件失败不得阻塞其他插件，也不得让失败插件继续出现在可用工具列表中。

### 能力授予和运行时检查

清单中的能力声明只说明插件需要什么，不能自动获得权限。宿主通过 `PluginPermissionPolicy` 按插件 ID 显式授予能力，再用 `PluginContext::require_capability` 包住每一次受控服务调用。该检查会先验证插件仍处于可用生命周期，再验证能力已在清单中声明且已由策略授予；默认策略不授予任何能力。读取设置和秘密快照同样要求宿主授予 `storage.plugin`。

### 设置命名空间和运行时快照

宿主使用 `PluginSettingsSnapshot::from_namespaced_values` 读取某个插件的候选设置。完整键必须以 `plugin.<plugin-id>.` 开头，并且键名和值类型必须出现在该插件清单中；其他插件命名空间、未知键、重复键、敏感设置、类型不匹配和超出字符串/列表上限的值都会返回 `PluginSettingsError`。缺失值只使用清单默认值补齐。敏感设置始终排除在普通快照之外。

设置修改通过 `update` 或 `update_namespaced` 生成新快照，旧快照保持不变；普通快照只包含通过清单校验的完整值集。持久化、迁移和秘密存储分别通过下列接口处理。

`PluginSettingsStore` 将快照编码为版本 1 的 JSON 包络，使用 `plugin.<plugin-id>.__snapshot.v1` 保存主记录，并在替换前把旧主记录复制到 `plugin.<plugin-id>.__snapshot.backup.v1`。读取主记录失败时自动校验备份；两者都损坏时返回恢复失败，宿主不得启动受影响插件。备份和主记录只保存普通设置，敏感设置由秘密存储单独处理。

需要升级旧包络时，宿主通过 `PluginSettingsMigrator` 注册连续的版本步骤。每一步在内存中接收和返回有界的命名空间映射，所有步骤成功且生成的新快照通过清单校验后才可交给插件；迁移函数返回失败、缺少步骤或超过步骤上限都会拒绝启动，并保留主记录以便备份恢复。迁移不会自动写回配置，避免失败流程覆盖可恢复数据。

敏感设置必须使用 `PluginSecretStore`，不能放入普通设置快照。秘密快照只接受清单中 `sensitive` 为真的键，宿主使用 `Storage::seal` 和 `Storage::unseal` 保存到独立的 `plugin.<plugin-id>.__secrets.v1` 密文键，并保留加密备份。密文前缀、包络版本、明文和密文大小都会校验；插件命名空间、普通设置键、类型或格式不匹配会被拒绝，日志和错误不会输出秘密正文。`StaticPluginHost` 在调用 `initialize` 前加载两个快照并写入 `PluginContext`；加载、恢复或迁移失败会禁用当前插件并从工具注册表移除。Windows Credential Manager、主密钥和秘密上下文真实链路已完成；Linux Secret Service、macOS Keychain 和正式发布环境仍需分别验收。

## 测试和验收

插件至少覆盖清单校验、重复入口、初始化失败隔离、逆序关闭、迟到上下文调用、未声明/未授予能力拒绝、设置命名空间隔离、类型/大小校验、不可变快照更新、主记录备份恢复、双记录损坏拒绝、迁移失败回退和秘密密文读写，以及 Activity Bar 和设置诊断在 360/1024/1440 宽度下的 headless 布局。提交前运行：

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
pwsh -NoProfile -File scripts/windows/check-source-size.ps1
git diff --check
```

真实 Windows 窗口截图和键盘操作仍需单独完成；headless 测试不能替代真实窗口证据。

## 当前未实现能力

当前版本可以解析可安装插件清单、按调用方请求获取并保存受限 HTTPS 目录、在设置页保存目录源并手动刷新、下载并安全安装已校验的本地缓存包、安装本地目录或受限 `tar.gz` 归档并保存本地安装状态，也有最小独立插件进程宿主。Unix 平台已经清理插件进程组，Windows 已加入 Job Object 进程树清理实现，应用层具备 signed catalog 核心校验；设置页信任状态和缓存门控已接入（见 `crates/operlith-ui/src/plugin_diagnostics/catalog_state.rs` 及 `plugin_diagnostics_tests_catalog.rs`）。隔离 HTTPS 全流程和实际 Windows 设置页证据仍待补充，正式第三方插件执行仍缺少完整签名门控、操作系统沙箱、资源配额和安装回滚。Windows Job Object 仍需在 Windows 真实环境验证入口创建子孙进程后的关闭结果。用户明确要求这些能力时，先更新[主线开发计划](01-development-plan.md)，完成威胁模型、权限边界和协议决策，再安排实现。

## 承载与兼容决策

| 方式 | 结论与边界 |
|---|---|
| 编译期静态 Rust/GPUI | 当前采用，复用工具 crate、类型系统和主程序发布流程 |
| WASM/WASI 计算适配 | 仅保留为无 UI、凭据、网络的计算候选，不作为桌面宿主 |
| 运行时动态库 | 当前排除，ABI、崩溃隔离、签名与分发未形成完整方案 |
| 进程外 IPC 插件 | 当前采用长度前缀 JSON 协议和最小宿主闭环；Unix 和 Windows 已有进程树清理实现；后续继续补签名、沙箱、资源配额和安装回滚 |
| WebView | 排除，不作为原生工作台的嵌入方式 |

插件新增可选描述时保持 API 主版本；新增 API 次版本能力必须显式声明并支持旧宿主拒绝。
API 主版本变化另建接口。入口 ID、设置键或能力重命名按兼容性变化处理，提供迁移或保留旧标识。
静态插件随 Operlith 主程序升级。可安装插件的清单和本地状态先独立于静态注册流程；这些决定不批准外部插件分发、第三方代码执行或恢复已移除工具。

## 安全边界与验证

| 风险 | 现有控制 | 未覆盖范围 |
|---|---|---|
| 跨插件读取设置 | 命名空间校验和不可变快照 | 动态外部代码隔离 |
| 绕过服务权限 | 生命周期、声明和授予检查 | 进程外协议 |
| 任务或结果无限增长 | 数量、时间、取消和字节预算 | 恶意进程的 OS 级隔离 |
| 初始化或关闭失败 | 单插件失败隔离、逆序关闭和诊断 | 外部进程崩溃恢复 |
| 秘密泄露 | 独立密文存储与有界错误 | 第三方审计与签名 |
| API 不兼容 | 主次版本校验 | 多版本外部包仓库 |

接口维护需核对身份、权限、设置、入口、失败恢复、卸载，以及原有流程、配置、凭据、数据和工具顺序。
通过领域清单测试、宿主测试、Headless GPUI 和目标平台构建后，再记录真实窗口的对应操作。
文档维护检查接口字段、术语和图表；回滚仅涉及本次接口或文档差异，不删除用户数据。

## 交付顺序

1. 先更新主线文档中的设计确认和验收条件。
2. 在 `operlith-domain` 定义有界实体和纯计算核心，再在 `operlith-app` 编排宿主服务。
3. 在 `operlith-tool-*` 中实现 GPUI 视图，并在 `operlith-bin` 完成依赖装配。
4. 通过目标测试、对应 UI 验收和 workspace 检查后，创建英文 Conventional Commit。推送遵守用户授权和仓库流程。

插件维护先明确一个可独立验证的改动，复用现有目录、设置和工具入口。
新增计算入口或双端适配须由用户明确提出，再写入主线开发计划。
