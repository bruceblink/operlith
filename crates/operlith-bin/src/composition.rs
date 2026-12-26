//! 应用服务、存储和工具注册表组合。

use super::*;

#[path = "plugin_descriptors.rs"]
mod plugin_descriptors;
#[path = "plugin_installations.rs"]
mod plugin_installations;

/// Reqwest 选择 no-provider 模式后，进程组合根负责在构建任何客户端前安装 Provider。
pub(super) fn install_tls_crypto_provider() -> anyhow::Result<()> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        anyhow::bail!("无法安装 TLS 加密 Provider");
    }
    Ok(())
}

pub(super) fn build_connection_service()
-> anyhow::Result<(Arc<ConnectionService>, Arc<dyn Storage>)> {
    use operlith_domain::entities::DriverKind;
    use std::collections::HashMap;

    let mut drivers: HashMap<DriverKind, Arc<dyn Driver>> = HashMap::new();
    drivers.insert(DriverKind::Mysql, Arc::new(MysqlDriver::new()));
    drivers.insert(DriverKind::Postgres, Arc::new(PostgresDriver::new()));
    drivers.insert(DriverKind::Sqlite, Arc::new(SqliteDriver::new()));

    let storage_impl =
        open_application_storage().map_err(|e| anyhow::anyhow!("初始化 redb 存储失败: {e}"))?;
    info!(operation = "storage_open", path = %storage_impl.path().display(), "storage opened");
    let storage: Arc<dyn Storage> = Arc::new(storage_impl);

    let svc = Arc::new(ConnectionService::new(drivers, storage.clone()));
    Ok((svc, storage))
}

/// Debug UI acceptance can use an absolute, isolated data directory while
/// retaining the normal system-key encryption. Release builds always open
/// the platform data directory; this switch never copies existing records.
fn open_application_storage() -> operlith_domain::error::Result<RedbStorage> {
    #[cfg(debug_assertions)]
    if let Some(directory) = std::env::var_os("OPERLITH_UI_TEST_DATA_DIR") {
        let directory = std::path::PathBuf::from(directory);
        if !directory.is_absolute() {
            return Err(operlith_domain::error::DomainError::Storage(
                "UI 测试数据目录必须是绝对路径".into(),
            ));
        }
        return RedbStorage::open(&directory.join("operlith.redb"));
    }
    RedbStorage::open_default()
}

/// 启动期同步批量读取偏好。current-thread runtime 不创建后台工作线程；同一批 key 共用一次初始化。
pub(super) fn read_preferences(
    storage: &Arc<dyn Storage>,
    keys: &[&'static str],
) -> HashMap<&'static str, String> {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            warn!(operation = "preference_runtime_init", error = %error, key_count = keys.len(), "preference runtime creation failed");
            return HashMap::new();
        }
    };
    let mut preferences = HashMap::with_capacity(keys.len());
    for &key in keys {
        match runtime.block_on(storage.get_preference(key)) {
            Ok(Some(value)) => {
                preferences.insert(key, value);
            }
            Ok(None) => {}
            Err(error) => {
                warn!(operation = "preference_load", error = %error, key, "load preference failed");
            }
        }
    }
    preferences
}

/// 生产组合根把共享本地存储注入插件宿主；测试组合可省略存储以保持无状态。
pub(super) fn build_plugin_host_with_storage(
    storage: Option<Arc<dyn Storage>>,
) -> Arc<StaticPluginHost> {
    let permission_policy = PluginPermissionPolicy::default();
    let host = match storage {
        Some(storage) => Arc::new(StaticPluginHost::with_storage_and_permissions(
            Arc::new(ToolRegistry::new()),
            storage,
            permission_policy,
            PluginSettingsMigrator::default(),
        )),
        None => Arc::new(StaticPluginHost::with_permission_policy(
            Arc::new(ToolRegistry::new()),
            permission_policy,
        )),
    };
    plugin_descriptors::register_dbclient_tool(&host);
    register_api_tool(&host);
    plugin_descriptors::register_kafka_tool(&host);
    plugin_descriptors::register_mqtt_tool(&host);
    register_vcs_tool(&host);
    register_ssh_tool(&host);
    register_object_storage_tool(&host);
    register_container_tool(&host);
    register_system_tool(&host);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    register_clipboard_tool(&host);
    let report = host.initialize_all();
    for failure in report.failures {
        warn!(
            operation = "builtin_plugin_initialize",
            plugin_id = %failure.plugin_id,
            stage = %failure.stage,
            error = %failure.error,
            "built-in plugin is unavailable"
        );
    }
    host
}

/// 启动时装配安装状态；目录在窗口组合根按已保存来源重新核验。
type PluginInstallationLoad = (
    Option<Arc<operlith_app::PluginInstallationStore>>,
    Option<Arc<operlith_app::PluginPackageInstaller>>,
    Vec<operlith_app::PluginInstallation>,
    Option<Arc<operlith_app::PluginPackageDownloader>>,
    Option<std::path::PathBuf>,
);

pub(super) fn load_plugin_installations() -> PluginInstallationLoad {
    plugin_installations::load_plugin_installations()
}

#[cfg(test)]
pub(super) fn build_tool_registry() -> Arc<ToolRegistry> {
    build_plugin_host_with_storage(None).registry()
}

/// 统一登记显式第一方描述；描述或注册失败只隔离当前工具。
fn register_first_party_tool(
    host: &StaticPluginHost,
    tool: Arc<dyn operlith_domain::Tool>,
    descriptor: Result<operlith_domain::PluginDescriptor, operlith_domain::PluginRegistrationError>,
    descriptor_operation: &'static str,
    register_operation: &'static str,
) {
    let tool_id = tool.meta().id.clone();
    let descriptor = match descriptor {
        Ok(descriptor) => descriptor,
        Err(error) => {
            warn!(
                operation = descriptor_operation,
                tool_id = %tool_id,
                error = %error,
                "build first-party plugin descriptor failed"
            );
            return;
        }
    };
    let plugin = StaticPluginAdapter::new(descriptor, tool);
    if let Err(error) = host.register_plugin(Arc::new(plugin)) {
        warn!(
            operation = register_operation,
            tool_id = %tool_id,
            error = %error,
            "register first-party plugin failed"
        );
    }
}

/// 注册系统监控第一方试点；保留原工具实例和专用 GPUI 视图，只显式冻结插件描述。
fn register_system_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(SystemTool::new()),
        system_plugin_descriptor(),
        "system_plugin_descriptor",
        "system_plugin_register",
    );
}

/// 注册 API 工作台第一方适配；保留现有服务注入和专用 GPUI 视图路径。
fn register_api_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(ApiTool::new()),
        api_plugin_descriptor(),
        "api_plugin_descriptor",
        "api_plugin_register",
    );
}

/// 注册版本管理第一方适配；保留现有 Git 驱动和 GPUI 工作台路径。
fn register_vcs_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(VcsTool::new()),
        vcs_plugin_descriptor(),
        "vcs_plugin_descriptor",
        "vcs_plugin_register",
    );
}

/// 注册 SSH 第一方适配；保留远程服务、终端和 SFTP 工作台路径。
fn register_ssh_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(SshTool::new()),
        ssh_plugin_descriptor(),
        "ssh_plugin_descriptor",
        "ssh_plugin_register",
    );
}

/// 注册对象存储第一方适配；保留账号、对象列表和传输工作台路径。
fn register_object_storage_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(ObjectStorageTool::new()),
        plugin_descriptors::object_storage_plugin_descriptor(),
        "object_storage_plugin_descriptor",
        "object_storage_plugin_register",
    );
}

/// 注册容器管理第一方适配；保留 Docker、Kubernetes 和镜像仓库工作台路径。
fn register_container_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(ContainerTool::new()),
        plugin_descriptors::container_plugin_descriptor(),
        "container_plugin_descriptor",
        "container_plugin_register",
    );
}

/// SSH 工具的稳定入口和远程连接边界；不声明新的插件能力。
fn ssh_plugin_descriptor()
-> Result<operlith_domain::PluginDescriptor, operlith_domain::PluginRegistrationError> {
    let id = operlith_domain::PluginId::new(SshTool::ID)?;
    Ok(
        operlith_domain::PluginDescriptor::new(id, "SSH 管理", SshTool::ID)
            .with_description("远程终端、文件浏览与安全传输；连接由用户显式管理。")
            .with_entries(vec![
                operlith_domain::PluginEntryDescriptor::new(SshTool::ID, "SSH 管理")
                    .with_description("终端、文件浏览和安全传输工作台。"),
            ]),
    )
}

/// 版本管理的稳定入口和本机仓库边界；不声明网络或凭据能力。
fn vcs_plugin_descriptor()
-> Result<operlith_domain::PluginDescriptor, operlith_domain::PluginRegistrationError> {
    let id = operlith_domain::PluginId::new(VcsTool::ID)?;
    Ok(
        operlith_domain::PluginDescriptor::new(id, "版本管理", VcsTool::ID)
            .with_description("Git 可视化工作台；仓库操作由用户显式触发。")
            .with_entries(vec![
                operlith_domain::PluginEntryDescriptor::new(VcsTool::ID, "版本管理")
                    .with_description("提交、分支、合并和推拉工作台。"),
            ]),
    )
}

/// API 工作台的稳定身份和本地请求边界；不声明新的设置或外部能力。
fn api_plugin_descriptor()
-> Result<operlith_domain::PluginDescriptor, operlith_domain::PluginRegistrationError> {
    let id = operlith_domain::PluginId::new(ApiTool::ID)?;
    Ok(
        operlith_domain::PluginDescriptor::new(id, "API 测试", ApiTool::ID)
            .with_description("发送 HTTP 与 gRPC 请求；请求仅在用户触发后执行。")
            .with_entries(vec![
                operlith_domain::PluginEntryDescriptor::new(ApiTool::ID, "API 测试")
                    .with_description("HTTP 与 gRPC 请求工作台。"),
            ]),
    )
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
/// 注册剪贴板第一方适配；保留本地服务、加密历史和浮层视图路径。
fn register_clipboard_tool(host: &StaticPluginHost) {
    register_first_party_tool(
        host,
        Arc::new(ClipboardTool::new()),
        clipboard_plugin_descriptor(),
        "clipboard_plugin_descriptor",
        "clipboard_plugin_register",
    );
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
/// 剪贴板工具的稳定身份和本地数据处理边界；不声明新增插件设置或外部能力。
fn clipboard_plugin_descriptor()
-> Result<operlith_domain::PluginDescriptor, operlith_domain::PluginRegistrationError> {
    let id = operlith_domain::PluginId::new(ClipboardTool::ID)?;
    Ok(
        operlith_domain::PluginDescriptor::new(id, "剪贴板", ClipboardTool::ID)
            .with_description("剪贴历史和快速粘贴；数据只在本机加密处理。")
            .with_entries(vec![
                operlith_domain::PluginEntryDescriptor::new(ClipboardTool::ID, "剪贴板")
                    .with_description("加密历史、搜索和快速粘贴工作台。"),
            ]),
    )
}

/// 系统监控试点的稳定身份、入口和数据处理说明；不声明设置或外部能力。
fn system_plugin_descriptor()
-> Result<operlith_domain::PluginDescriptor, operlith_domain::PluginRegistrationError> {
    let id = operlith_domain::PluginId::new(SystemTool::ID)?;
    Ok(
        operlith_domain::PluginDescriptor::new(id, "系统监控", SystemTool::ID)
            .with_description("查看本机性能、磁盘、网络和运行中进程；数据只在本机采集。")
            .with_entries(vec![
                operlith_domain::PluginEntryDescriptor::new(SystemTool::ID, "系统监控")
                    .with_description("本机指标和运行中进程工作台。"),
            ]),
    )
}

pub(super) fn build_redis_service(storage: Arc<dyn Storage>) -> Arc<RedisService> {
    let driver: Arc<dyn KvDriver> = Arc::new(RedisDriver::new());
    Arc::new(RedisService::new(driver, storage))
}

pub(super) fn build_mongo_service(storage: Arc<dyn Storage>) -> Arc<MongoService> {
    let driver: Arc<dyn DocDriver> = Arc::new(MongoDriver::new());
    Arc::new(MongoService::new(driver, storage))
}

pub(super) fn build_kafka_service(storage: Arc<dyn Storage>) -> Arc<KafkaService> {
    let driver = Arc::new(RdkafkaTransport::new());
    let read_driver: Arc<dyn KafkaDriver> = driver.clone();
    let admin_driver: Arc<dyn KafkaAdminDriver> = driver.clone();
    let producer_driver: Arc<dyn KafkaProducerDriver> = driver.clone();
    let monitoring_driver: Arc<dyn KafkaMonitoringDriver> = driver;
    let service = KafkaService::new(read_driver, storage)
        .with_admin_driver(admin_driver)
        .with_producer_driver(producer_driver)
        .with_monitoring_driver(monitoring_driver);
    let service = match PrometheusBrokerMetricsDriver::new() {
        Ok(driver) => service.with_broker_metrics_driver(Arc::new(driver)),
        Err(error) => {
            warn!(
                operation = "kafka_broker_metrics_client_init",
                error = %error,
                "initialize external Kafka Broker metrics client failed"
            );
            service
        }
    };
    let service = match SchemaRegistryHttpDriver::new() {
        Ok(driver) => service.with_schema_registry_driver(Arc::new(driver)),
        Err(error) => {
            warn!(
                operation = "kafka_schema_registry_client_init",
                error = %error,
                "initialize Schema Registry HTTP client failed"
            );
            service
        }
    };
    let service = match KafkaConnectHttpDriver::new() {
        Ok(connect_driver) => service.with_connect_driver(Arc::new(connect_driver)),
        Err(error) => {
            warn!(
                operation = "kafka_connect_client_init",
                error = %error,
                "initialize Kafka Connect HTTP client failed"
            );
            service
        }
    };
    let service = match KsqlDbHttpDriver::new() {
        Ok(driver) => service.with_ksqldb_driver(Arc::new(driver)),
        Err(error) => {
            warn!(
                operation = "kafka_ksqldb_client_init",
                error = %error,
                "initialize ksqlDB HTTP client failed"
            );
            service
        }
    };
    Arc::new(service)
}

/// 组合根创建 HTTP 与动态 gRPC 驱动；网络请求只在 API 工作台点击发送后发生。
pub(super) fn build_api_service(storage: Arc<dyn Storage>) -> anyhow::Result<Arc<ApiService>> {
    let http_driver: Arc<dyn operlith_domain::traits::ApiDriver> =
        Arc::new(HttpApiDriver::new().map_err(|error| {
            anyhow::anyhow!("初始化 API HTTP 驱动失败：{}", error.user_message())
        })?);
    let grpc_driver: Arc<dyn operlith_domain::traits::ApiDriver> =
        Arc::new(GrpcApiDriver::new().map_err(|error| {
            anyhow::anyhow!("初始化 API gRPC 驱动失败：{}", error.user_message())
        })?);
    let service = ApiService::new(http_driver, grpc_driver, storage)
        .map_err(|error| anyhow::anyhow!("初始化 API 应用服务失败：{}", error.user_message()))?;
    Ok(Arc::new(service))
}

/// 组合根启用 Native MQTT 驱动；未连接 Broker 时只创建客户端适配器，不发起网络请求。
pub(super) fn build_mqtt_service(storage: Arc<dyn Storage>) -> Arc<MqttService> {
    let driver: Arc<dyn MqttDriver> = Arc::new(NativeMqttTransport::new());
    let management_driver = Arc::new(NativeMosquittoDynamicSecurityDriver::new());
    let static_config_driver = Arc::new(LocalMosquittoStaticConfigDriver::new());
    let local_server_driver = Arc::new(NativeMqttLocalServer::new());
    Arc::new(
        MqttService::new(driver, storage)
            .with_dynamic_security_driver(management_driver)
            .with_static_config_driver(static_config_driver)
            .with_local_server_driver(local_server_driver),
    )
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn build_clipboard_service(storage: Arc<dyn Storage>) -> Arc<ClipboardService> {
    let driver: Arc<dyn ClipboardDriver> = Arc::new(PlatformClipboardDriver::new());
    Arc::new(ClipboardService::new(driver, storage))
}

pub(super) fn build_ssh_service(storage: Arc<dyn Storage>) -> Arc<SshService> {
    let driver: Arc<dyn SshDriver> = Arc::new(OpenSshDriver::new());
    let service = SshService::new(driver, storage);
    match JumpServerHttpDriver::new() {
        Ok(driver) => {
            let driver: Arc<dyn JumpServerDriver> = Arc::new(driver);
            Arc::new(service.with_jumpserver_driver(driver))
        }
        Err(error) => {
            warn!(operation = "jumpserver_client_init", error = %error, "initialize JumpServer client failed");
            Arc::new(service)
        }
    }
}

pub(super) fn build_object_storage_service(
    storage: Arc<dyn Storage>,
) -> anyhow::Result<Arc<operlith_app::ObjectStorageService>> {
    let infra = Arc::new(
        operlith_infra_object_storage::ObjectStorageInfra::new().map_err(|error| {
            anyhow::anyhow!("初始化对象存储基础设施失败：{}", error.safe_message)
        })?,
    );
    let driver: Arc<dyn operlith_domain::traits::ObjectStorageDriver> = infra;
    Ok(Arc::new(operlith_app::ObjectStorageService::new(
        driver, storage,
    )))
}

pub(super) fn build_update_service(storage: Arc<dyn Storage>) -> Option<Arc<UpdateService>> {
    match GitHubUpdateDriver::new(env!("CARGO_PKG_VERSION")) {
        Ok(driver) => Some(Arc::new(UpdateService::new(
            Arc::new(driver),
            storage,
            env!("CARGO_PKG_VERSION"),
        ))),
        Err(error) => {
            warn!(operation = "application_update_service_init", error = %error, "initialize update service failed");
            None
        }
    }
}

pub(super) fn build_container_service() -> Arc<operlith_app::ContainerService> {
    let driver: Arc<dyn operlith_domain::traits::ContainerDriver> =
        Arc::new(operlith_infra_container_docker::DockerDriver::new());
    Arc::new(operlith_app::ContainerService::new(driver))
}

pub(super) fn build_container_registry_service()
-> anyhow::Result<Arc<operlith_app::ContainerRegistryService>> {
    let driver = operlith_infra_container_registry::RegistryHttpDriver::new()
        .map_err(|error| anyhow::anyhow!("初始化镜像仓库基础设施失败：{}", error.user_message()))?;
    Ok(Arc::new(operlith_app::ContainerRegistryService::new(
        Arc::new(driver),
    )))
}

#[cfg(test)]
mod tests {
    use super::{
        api_plugin_descriptor, ssh_plugin_descriptor, system_plugin_descriptor,
        vcs_plugin_descriptor,
    };

    #[test]
    fn ssh_plugin_descriptor_preserves_stable_entry_and_minimal_capability() {
        let result = ssh_plugin_descriptor();
        assert!(result.is_ok(), "SSH 插件描述应始终有效：{:?}", result.err());
        let Some(descriptor) = result.ok() else {
            return;
        };

        assert_eq!(descriptor.id.as_str(), "ssh");
        assert_eq!(descriptor.entry_id, "ssh");
        assert_eq!(descriptor.entry_descriptors().len(), 1);
        assert_eq!(descriptor.capabilities.len(), 1);
        assert_eq!(descriptor.capabilities[0].as_str(), "ui.entry");
        assert!(descriptor.settings.is_empty());
    }

    #[test]
    fn vcs_plugin_descriptor_preserves_stable_entry_and_minimal_capability() {
        let result = vcs_plugin_descriptor();
        assert!(
            result.is_ok(),
            "版本管理插件描述应始终有效：{:?}",
            result.err()
        );
        let Some(descriptor) = result.ok() else {
            return;
        };

        assert_eq!(descriptor.id.as_str(), "vcs");
        assert_eq!(descriptor.entry_id, "vcs");
        assert_eq!(descriptor.entry_descriptors().len(), 1);
        assert_eq!(descriptor.capabilities.len(), 1);
        assert_eq!(descriptor.capabilities[0].as_str(), "ui.entry");
        assert!(descriptor.settings.is_empty());
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    use super::clipboard_plugin_descriptor;

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn clipboard_plugin_descriptor_preserves_stable_entry_and_minimal_capability() {
        let result = clipboard_plugin_descriptor();
        assert!(
            result.is_ok(),
            "剪贴板插件描述应始终有效：{:?}",
            result.err()
        );
        let Some(descriptor) = result.ok() else {
            return;
        };

        assert_eq!(descriptor.id.as_str(), "clipboard");
        assert_eq!(descriptor.entry_id, "clipboard");
        assert_eq!(descriptor.entry_descriptors().len(), 1);
        assert_eq!(descriptor.capabilities.len(), 1);
        assert_eq!(descriptor.capabilities[0].as_str(), "ui.entry");
        assert!(descriptor.settings.is_empty());
    }

    #[test]
    fn api_plugin_descriptor_preserves_stable_entry_and_minimal_capability() {
        let result = api_plugin_descriptor();
        assert!(result.is_ok(), "API 插件描述应始终有效：{:?}", result.err());
        let Some(descriptor) = result.ok() else {
            return;
        };

        assert_eq!(descriptor.id.as_str(), "api");
        assert_eq!(descriptor.entry_id, "api");
        assert_eq!(descriptor.entry_descriptors().len(), 1);
        assert_eq!(descriptor.capabilities.len(), 1);
        assert_eq!(descriptor.capabilities[0].as_str(), "ui.entry");
        assert!(descriptor.settings.is_empty());
    }

    #[test]
    fn system_plugin_descriptor_preserves_stable_entry_and_minimal_capability() {
        let result = system_plugin_descriptor();
        assert!(result.is_ok(), "系统插件描述应始终有效：{:?}", result.err());
        let Some(descriptor) = result.ok() else {
            return;
        };

        assert_eq!(descriptor.id.as_str(), "system");
        assert_eq!(descriptor.entry_id, "system");
        assert_eq!(descriptor.entry_descriptors().len(), 1);
        assert_eq!(descriptor.entry_descriptors()[0].id, "system");
        assert_eq!(descriptor.capabilities.len(), 1);
        assert_eq!(descriptor.capabilities[0].as_str(), "ui.entry");
        assert!(descriptor.settings.is_empty());
    }
}
