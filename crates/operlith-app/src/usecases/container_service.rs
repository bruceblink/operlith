//! 容器管理应用服务：把结构化只读请求转交给容器基础设施适配器。

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use operlith_domain::entities::{
    ContainerEndpointProfile, ContainerImageOperationPreview, ContainerImageOperationRequest,
    ContainerImageOperationResult, ContainerListQuery, ContainerLogQuery, ContainerPage,
    ContainerRegistryCredential, DockerConnectionInfo, DockerContainerDetail, DockerContainerLogs,
    DockerContainerStats, DockerContainerSummary, DockerImageDetail, DockerImageSummary,
    DockerNetworkDetail, DockerNetworkSummary, DockerOverview, DockerVolumeDetail,
    DockerVolumeSummary,
};
use operlith_domain::error::{
    ContainerError, ContainerErrorCategory, DomainError, READ_ONLY_MESSAGE, Result,
};
use operlith_domain::traits::{ContainerDriver, ContainerOperationCancellation};

mod container_log_follow;

#[cfg(test)]
mod container_service_follow_tests;

#[cfg(test)]
mod container_service_stats_tests;

/// 容器管理只依赖领域接口；Docker 客户端类型不进入应用层和 UI。
pub struct ContainerService {
    driver: Arc<dyn ContainerDriver>,
}

impl ContainerService {
    pub fn new(driver: Arc<dyn ContainerDriver>) -> Self {
        Self { driver }
    }

    pub fn driver(&self) -> &Arc<dyn ContainerDriver> {
        &self.driver
    }

    fn ensure_docker(profile: &ContainerEndpointProfile) -> Result<()> {
        unsupported_kubernetes(profile)
    }

    pub async fn test_connection(
        &self,
        profile: &ContainerEndpointProfile,
    ) -> Result<DockerConnectionInfo> {
        Self::ensure_docker(profile)?;
        self.driver.test_connection(profile).await
    }

    pub async fn overview(&self, profile: &ContainerEndpointProfile) -> Result<DockerOverview> {
        Self::ensure_docker(profile)?;
        self.driver.overview(profile).await
    }

    pub async fn list_containers(
        &self,
        profile: &ContainerEndpointProfile,
        query: &ContainerListQuery,
    ) -> Result<ContainerPage<DockerContainerSummary>> {
        Self::ensure_docker(profile)?;
        self.driver.list_containers(profile, query).await
    }

    pub async fn get_container(
        &self,
        profile: &ContainerEndpointProfile,
        container_id: &str,
    ) -> Result<DockerContainerDetail> {
        Self::ensure_docker(profile)?;
        self.driver.get_container(profile, container_id).await
    }

    pub async fn container_stats(
        &self,
        profile: &ContainerEndpointProfile,
        container_id: &str,
        cancellation: ContainerOperationCancellation,
    ) -> Result<DockerContainerStats> {
        Self::ensure_docker(profile)?;
        if cancellation.load(Ordering::Relaxed) {
            return Err(DomainError::Container(ContainerError::new(
                ContainerErrorCategory::Cancelled,
                "读取 Docker 容器指标",
                "Docker 容器指标读取已取消",
            )));
        }
        self.driver
            .container_stats(profile, container_id, cancellation)
            .await
    }

    pub async fn container_logs(
        &self,
        profile: &ContainerEndpointProfile,
        container_id: &str,
        query: &ContainerLogQuery,
    ) -> Result<DockerContainerLogs> {
        self.container_logs_with_cancel(
            profile,
            container_id,
            query,
            Arc::new(AtomicBool::new(false)),
        )
        .await
    }

    pub async fn container_logs_with_cancel(
        &self,
        profile: &ContainerEndpointProfile,
        container_id: &str,
        query: &ContainerLogQuery,
        cancellation: ContainerOperationCancellation,
    ) -> Result<DockerContainerLogs> {
        Self::ensure_docker(profile)?;
        query.validate().map_err(DomainError::InvalidConfig)?;
        if cancellation.load(Ordering::Relaxed) {
            return Err(DomainError::Container(ContainerError::new(
                ContainerErrorCategory::Cancelled,
                "读取 Docker 容器日志",
                "Docker 容器日志读取已取消",
            )));
        }
        let logs = self
            .driver
            .container_logs(profile, container_id, query, cancellation)
            .await?;
        Ok(redact_container_logs(logs))
    }

    pub async fn list_images(
        &self,
        profile: &ContainerEndpointProfile,
        query: &ContainerListQuery,
    ) -> Result<ContainerPage<DockerImageSummary>> {
        Self::ensure_docker(profile)?;
        self.driver.list_images(profile, query).await
    }

    pub async fn get_image(
        &self,
        profile: &ContainerEndpointProfile,
        image_id: &str,
    ) -> Result<DockerImageDetail> {
        Self::ensure_docker(profile)?;
        self.driver.get_image(profile, image_id).await
    }

    /// 只生成结构化预览，不访问 Docker；实际写入必须在后续确认流程中执行。
    pub fn preview_image_operation(
        &self,
        profile: &ContainerEndpointProfile,
        request: &ContainerImageOperationRequest,
    ) -> Result<ContainerImageOperationPreview> {
        Self::ensure_docker(profile)?;
        profile.validate().map_err(DomainError::InvalidConfig)?;
        request.validate().map_err(DomainError::InvalidConfig)?;
        Ok(ContainerImageOperationPreview {
            endpoint_id: profile.id.clone(),
            operation: request.operation,
            source_reference: request.source_reference.clone(),
            target_reference: request.target_reference.clone(),
            force: request.force,
            destructive: request.operation.destructive(),
            requires_confirmation: true,
            can_execute: !profile.read_only,
            blocked_reason: profile.read_only.then(|| READ_ONLY_MESSAGE.into()),
        })
    }

    pub async fn execute_image_operation(
        &self,
        profile: &ContainerEndpointProfile,
        request: &ContainerImageOperationRequest,
        credential: Option<&ContainerRegistryCredential>,
    ) -> Result<ContainerImageOperationResult> {
        self.execute_image_operation_with_cancel(
            profile,
            request,
            credential,
            Arc::new(AtomicBool::new(false)),
        )
        .await
    }

    pub async fn execute_image_operation_with_cancel(
        &self,
        profile: &ContainerEndpointProfile,
        request: &ContainerImageOperationRequest,
        credential: Option<&ContainerRegistryCredential>,
        cancellation: ContainerOperationCancellation,
    ) -> Result<ContainerImageOperationResult> {
        Self::ensure_docker(profile)?;
        profile.validate().map_err(DomainError::InvalidConfig)?;
        request.validate().map_err(DomainError::InvalidConfig)?;
        if let Some(credential) = credential {
            credential.validate().map_err(DomainError::InvalidConfig)?;
        }
        if profile.read_only {
            return Err(DomainError::Forbidden(READ_ONLY_MESSAGE.into()));
        }
        self.driver
            .execute_image_operation(profile, request, credential, cancellation)
            .await
    }

    pub async fn list_networks(
        &self,
        profile: &ContainerEndpointProfile,
        query: &ContainerListQuery,
    ) -> Result<ContainerPage<DockerNetworkSummary>> {
        Self::ensure_docker(profile)?;
        self.driver.list_networks(profile, query).await
    }

    pub async fn get_network(
        &self,
        profile: &ContainerEndpointProfile,
        network_id: &str,
    ) -> Result<DockerNetworkDetail> {
        Self::ensure_docker(profile)?;
        self.driver.get_network(profile, network_id).await
    }

    pub async fn list_volumes(
        &self,
        profile: &ContainerEndpointProfile,
        query: &ContainerListQuery,
    ) -> Result<ContainerPage<DockerVolumeSummary>> {
        Self::ensure_docker(profile)?;
        self.driver.list_volumes(profile, query).await
    }

    pub async fn get_volume(
        &self,
        profile: &ContainerEndpointProfile,
        volume_name: &str,
    ) -> Result<DockerVolumeDetail> {
        Self::ensure_docker(profile)?;
        self.driver.get_volume(profile, volume_name).await
    }
}

/// Kubernetes 只读适配器接入前，应用层明确返回未实现，而不是把请求误发给 Docker。
pub fn unsupported_kubernetes(profile: &ContainerEndpointProfile) -> Result<()> {
    if profile.platform.is_docker() {
        return Ok(());
    }
    Err(DomainError::NotImplemented(
        "Kubernetes 只读查询将在 CMT-007 接入".into(),
    ))
}

fn redact_container_logs(mut logs: DockerContainerLogs) -> DockerContainerLogs {
    let mut changed = false;
    for line in &mut logs.lines {
        if redact_container_log_line(line) {
            changed = true;
        }
    }
    if changed {
        logs.bytes = logs.lines.iter().map(|line| line.message.len()).sum();
    }
    logs
}

fn redact_container_log_line(line: &mut operlith_domain::entities::DockerContainerLogLine) -> bool {
    if !contains_sensitive_log_marker(&line.message) {
        return false;
    }
    line.message = "[日志行包含敏感信息，已隐藏]".into();
    true
}

fn contains_sensitive_log_marker(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    [
        "password=",
        "password:",
        "\"password\"",
        "passwd=",
        "passwd:",
        "token=",
        "token:",
        "\"token\"",
        "access_token",
        "client_secret",
        "authorization",
        "bearer ",
        "-----begin ",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use operlith_domain::entities::{
        ContainerListQuery, ContainerPage, ContainerPlatform, DockerContainerLogLine,
        DockerContainerSummary, DockerEngineVersion, DockerLogStream, DockerResourceCounts,
    };
    use operlith_domain::error::{ContainerError, ContainerErrorCategory};
    use std::sync::atomic::Ordering;

    struct MockContainerDriver;

    struct CancellationContainerDriver;

    struct QueryCaptureDriver {
        captured: Arc<std::sync::Mutex<Option<ContainerListQuery>>>,
    }

    struct LogCaptureDriver;

    #[async_trait]
    impl ContainerDriver for MockContainerDriver {
        async fn test_connection(
            &self,
            profile: &ContainerEndpointProfile,
        ) -> Result<DockerConnectionInfo> {
            Ok(DockerConnectionInfo {
                endpoint_id: profile.id.clone(),
                api_version: Some("1.55".into()),
                server_version: Some("29.7.2".into()),
                server_name: Some("test-engine".into()),
                operating_system: Some("linux".into()),
                architecture: Some("amd64".into()),
                read_only: profile.read_only,
            })
        }

        async fn overview(&self, profile: &ContainerEndpointProfile) -> Result<DockerOverview> {
            Ok(DockerOverview {
                connection: self.test_connection(profile).await?,
                version: DockerEngineVersion {
                    api_version: Some("1.55".into()),
                    min_api_version: Some("1.40".into()),
                    server_version: Some("29.7.2".into()),
                    build_time: None,
                    git_commit: None,
                    go_version: None,
                    os: Some("linux".into()),
                    architecture: Some("amd64".into()),
                    kernel_version: None,
                    experimental: Some(false),
                },
                counts: DockerResourceCounts {
                    containers: 1,
                    running_containers: 1,
                    paused_containers: 0,
                    stopped_containers: 0,
                    images: 1,
                    networks: Some(1),
                    volumes: Some(1),
                },
                cpu_count: Some(12),
                memory_bytes: Some(1024),
            })
        }
    }

    #[async_trait]
    impl ContainerDriver for QueryCaptureDriver {
        async fn list_containers(
            &self,
            _profile: &ContainerEndpointProfile,
            query: &ContainerListQuery,
        ) -> Result<ContainerPage<DockerContainerSummary>> {
            *self.captured.lock().expect("筛选请求锁不应中毒") = Some(query.clone());
            Ok(ContainerPage {
                items: Vec::new(),
                page: query.page,
                page_size: query.page_size,
                total: 0,
                has_more: false,
            })
        }
    }

    #[async_trait]
    impl ContainerDriver for LogCaptureDriver {
        async fn container_logs(
            &self,
            _profile: &ContainerEndpointProfile,
            _container_id: &str,
            query: &ContainerLogQuery,
            cancellation: ContainerOperationCancellation,
        ) -> Result<DockerContainerLogs> {
            assert_eq!(query.tail, 20);
            assert!(!cancellation.load(Ordering::Relaxed));
            Ok(DockerContainerLogs {
                container_id: "container-1".into(),
                lines: vec![
                    DockerContainerLogLine {
                        stream: DockerLogStream::Stdout,
                        message: "server ready".into(),
                    },
                    DockerContainerLogLine {
                        stream: DockerLogStream::Stderr,
                        message: "password=super-secret".into(),
                    },
                ],
                bytes: 31,
                dropped_lines: 0,
                truncated: false,
            })
        }
    }

    #[async_trait]
    impl ContainerDriver for CancellationContainerDriver {
        async fn execute_image_operation(
            &self,
            _profile: &ContainerEndpointProfile,
            _request: &ContainerImageOperationRequest,
            _credential: Option<&ContainerRegistryCredential>,
            cancellation: ContainerOperationCancellation,
        ) -> Result<ContainerImageOperationResult> {
            assert!(cancellation.load(Ordering::Relaxed));
            Err(DomainError::Container(ContainerError::new(
                ContainerErrorCategory::Cancelled,
                "测试镜像操作",
                "测试取消",
            )))
        }
    }

    #[test]
    fn delegates_connection_and_overview_to_driver() {
        let service = ContainerService::new(Arc::new(MockContainerDriver));
        let profile = ContainerEndpointProfile::new_docker("test", "unix:///var/run/docker.sock");
        let overview = smol::block_on(service.overview(&profile)).expect("overview should pass");
        assert_eq!(overview.counts.containers, 1);
        let connection =
            smol::block_on(service.test_connection(&profile)).expect("connection test should pass");
        assert_eq!(connection.endpoint_id, profile.id);
    }

    #[test]
    fn forwards_resource_search_to_driver_without_rewriting_it() {
        let captured = Arc::new(std::sync::Mutex::new(None));
        let service = ContainerService::new(Arc::new(QueryCaptureDriver {
            captured: captured.clone(),
        }));
        let profile = ContainerEndpointProfile::new_docker("test", "unix:///var/run/docker.sock");
        let query = ContainerListQuery {
            page: 2,
            page_size: 25,
            search: Some("  Web API  ".into()),
        };

        smol::block_on(service.list_containers(&profile, &query)).expect("容器列表筛选请求应成功");

        let captured = captured
            .lock()
            .expect("筛选请求锁不应中毒")
            .clone()
            .expect("驱动应收到容器列表筛选请求");
        assert_eq!(captured.page, 2);
        assert_eq!(captured.page_size, 25);
        assert_eq!(captured.search.as_deref(), Some("  Web API  "));
    }

    #[test]
    fn container_logs_validate_query_and_hide_sensitive_lines() {
        let service = ContainerService::new(Arc::new(LogCaptureDriver));
        let profile = ContainerEndpointProfile::new_docker("test", "unix:///var/run/docker.sock");
        let query = ContainerLogQuery {
            tail: 20,
            ..Default::default()
        };

        let logs = smol::block_on(service.container_logs(&profile, "container-1", &query))
            .expect("容器日志请求应成功");
        assert_eq!(logs.lines[0].message, "server ready");
        assert_eq!(logs.lines[1].message, "[日志行包含敏感信息，已隐藏]");
        assert!(!logs.lines[1].message.contains("super-secret"));

        let invalid = ContainerLogQuery { tail: 0, ..query };
        assert!(matches!(
            smol::block_on(service.container_logs(&profile, "container-1", &invalid)),
            Err(DomainError::InvalidConfig(_))
        ));

        let cancellation = Arc::new(AtomicBool::new(true));
        assert!(matches!(
            smol::block_on(service.container_logs_with_cancel(
                &profile,
                "container-1",
                &query,
                cancellation,
            )),
            Err(DomainError::Container(error))
                if error.category == ContainerErrorCategory::Cancelled
        ));
    }

    #[test]
    fn rejects_kubernetes_until_its_driver_is_added() {
        let profile = ContainerEndpointProfile {
            id: Default::default(),
            name: "kubernetes".into(),
            platform: ContainerPlatform::Kubernetes,
            address: "https://kubernetes.example.test".into(),
            context: Some("dev".into()),
            namespace: None,
            read_only: true,
        };
        assert!(matches!(
            unsupported_kubernetes(&profile),
            Err(DomainError::NotImplemented(_))
        ));
    }

    #[test]
    fn image_operation_preview_blocks_read_only_without_touching_driver() {
        let service = ContainerService::new(Arc::new(MockContainerDriver));
        let profile = ContainerEndpointProfile::new_docker("local", "unix:///var/run/docker.sock");
        let request = ContainerImageOperationRequest::new(
            operlith_domain::entities::ContainerImageOperationKind::Delete,
            "local/app:stable",
        )
        .with_force(true);
        let preview = service
            .preview_image_operation(&profile, &request)
            .expect("preview should pass");
        assert!(!preview.can_execute);
        assert!(preview.destructive);
        assert!(preview.requires_confirmation);
        assert_eq!(preview.blocked_reason.as_deref(), Some(READ_ONLY_MESSAGE));
    }

    #[test]
    fn image_tag_preview_requires_target_and_allows_writable_profile() {
        let service = ContainerService::new(Arc::new(MockContainerDriver));
        let profile = ContainerEndpointProfile::new_docker("local", "unix:///var/run/docker.sock")
            .with_read_only(false);
        let request = ContainerImageOperationRequest::new(
            operlith_domain::entities::ContainerImageOperationKind::Tag,
            "local/app:stable",
        )
        .with_target("local/app:release");
        let preview = service
            .preview_image_operation(&profile, &request)
            .expect("preview should pass");
        assert!(preview.can_execute);
        assert_eq!(
            preview.target_reference.as_deref(),
            Some("local/app:release")
        );
        assert!(!preview.destructive);
    }

    #[test]
    fn image_operation_execution_is_blocked_before_driver_on_read_only_profile() {
        let service = ContainerService::new(Arc::new(MockContainerDriver));
        let profile = ContainerEndpointProfile::new_docker("local", "unix:///var/run/docker.sock");
        let request = ContainerImageOperationRequest::new(
            operlith_domain::entities::ContainerImageOperationKind::Pull,
            "library/alpine:3.20",
        );
        let result = smol::block_on(service.execute_image_operation(&profile, &request, None));
        assert!(matches!(
            result,
            Err(DomainError::Forbidden(message)) if message == READ_ONLY_MESSAGE
        ));
    }

    #[test]
    fn image_operation_with_cancel_forwards_the_shared_cancellation_flag() {
        let service = ContainerService::new(Arc::new(CancellationContainerDriver));
        let profile = ContainerEndpointProfile::new_docker("local", "unix:///var/run/docker.sock")
            .with_read_only(false);
        let request = ContainerImageOperationRequest::new(
            operlith_domain::entities::ContainerImageOperationKind::Pull,
            "library/alpine:3.20",
        );
        let cancellation = Arc::new(AtomicBool::new(true));
        let result = smol::block_on(service.execute_image_operation_with_cancel(
            &profile,
            &request,
            None,
            cancellation,
        ));
        assert!(matches!(
            result,
            Err(DomainError::Container(error))
                if error.category == ContainerErrorCategory::Cancelled
        ));
    }
}
