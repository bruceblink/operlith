use async_trait::async_trait;
use operlith_domain::entities::{
    ConnectionConfig, ConnectionId, KafkaAcl, KafkaBroker, KafkaClusterConfig,
    KafkaClusterMetadata, KafkaConfigEntry, KafkaConfigResource, KafkaConfigResourceType,
    KafkaConfigSource, KafkaConsumerGroup, KafkaConsumerGroupOffset, KafkaConsumerMember,
    KafkaConsumerPartitionAssignment, KafkaMessagePage, KafkaMessageQuery, KafkaMessageSearchQuery,
    KafkaPartition, KafkaTopic, QueryRecord, QueryRecordId,
};
use operlith_domain::error::Result;
use operlith_domain::traits::{KafkaAdminDriver, KafkaDriver, Storage};

pub struct FakeStorage {
    pub(super) cluster: KafkaClusterConfig,
}

#[async_trait]
impl Storage for FakeStorage {
    async fn list_kafka_clusters(&self) -> Result<Vec<KafkaClusterConfig>> {
        Ok(vec![self.cluster.clone()])
    }

    async fn list_connections(&self) -> Result<Vec<ConnectionConfig>> {
        Ok(Vec::new())
    }

    async fn get_connection(&self, _id: &ConnectionId) -> Result<Option<ConnectionConfig>> {
        Ok(None)
    }

    async fn save_connection(&self, _config: &ConnectionConfig) -> Result<()> {
        Ok(())
    }

    async fn delete_connection(&self, _id: &ConnectionId) -> Result<()> {
        Ok(())
    }

    async fn append_history(&self, _record: &QueryRecord) -> Result<()> {
        Ok(())
    }

    async fn list_history(
        &self,
        _connection_id: Option<&ConnectionId>,
        _limit: usize,
    ) -> Result<Vec<QueryRecord>> {
        Ok(Vec::new())
    }

    async fn delete_history(&self, _id: &QueryRecordId) -> Result<()> {
        Ok(())
    }

    async fn clear_history(&self, _connection_id: Option<&ConnectionId>) -> Result<()> {
        Ok(())
    }

    async fn get_preference(&self, _key: &str) -> Result<Option<String>> {
        Ok(None)
    }

    async fn set_preference(&self, _key: &str, _value: &str) -> Result<()> {
        Ok(())
    }
}

pub struct FakeKafkaDriver;

#[async_trait]
impl KafkaDriver for FakeKafkaDriver {
    async fn test_connection(&self, _config: &KafkaClusterConfig) -> Result<()> {
        Ok(())
    }

    async fn cluster_metadata(&self, _config: &KafkaClusterConfig) -> Result<KafkaClusterMetadata> {
        Ok(KafkaClusterMetadata {
            cluster_id: Some("test-cluster".into()),
            controller_id: Some(0),
            brokers: vec![KafkaBroker {
                id: 0,
                host: "127.0.0.1".into(),
                port: 19092,
                rack: None,
                version: Some("4.0.0".into()),
                is_controller: true,
            }],
            kafka_version: Some("4.0.0".into()),
        })
    }

    async fn list_topics(&self, _config: &KafkaClusterConfig) -> Result<Vec<KafkaTopic>> {
        Ok(vec![KafkaTopic {
            name: "operlith.integration.messages".into(),
            internal: false,
            partitions: (0..3)
                .map(|id| KafkaPartition {
                    id,
                    leader: Some(0),
                    replicas: vec![0],
                    isr: vec![0],
                    low_watermark: Some(0),
                    high_watermark: Some(1),
                })
                .collect(),
        }])
    }

    async fn list_consumer_groups(
        &self,
        _config: &KafkaClusterConfig,
    ) -> Result<Vec<KafkaConsumerGroup>> {
        Ok(vec![KafkaConsumerGroup {
            group_id: "operlith.integration.consumer".into(),
            state: Some("Stable".into()),
            protocol: Some("range".into()),
            members: vec![KafkaConsumerMember {
                member_id: "member-1".into(),
                client_id: "consumer-1".into(),
                client_host: Some("/127.0.0.1".into()),
                assigned_partitions: vec![KafkaConsumerPartitionAssignment {
                    topic: "operlith.integration.messages".into(),
                    partition: 0,
                }],
            }],
            offsets: vec![KafkaConsumerGroupOffset {
                topic: "operlith.integration.messages".into(),
                partition: 0,
                committed_offset: Some(1),
                end_offset: Some(4),
                lag: Some(3),
            }],
        }])
    }

    async fn read_messages(
        &self,
        _config: &KafkaClusterConfig,
        _query: &KafkaMessageQuery,
    ) -> Result<KafkaMessagePage> {
        Ok(KafkaMessagePage::empty())
    }

    async fn search_messages(
        &self,
        _config: &KafkaClusterConfig,
        _query: &KafkaMessageSearchQuery,
    ) -> Result<KafkaMessagePage> {
        Ok(KafkaMessagePage::empty())
    }
}

pub struct FakeKafkaAdminDriver;

#[async_trait]
impl KafkaAdminDriver for FakeKafkaAdminDriver {
    async fn list_acls(
        &self,
        _config: &KafkaClusterConfig,
        _filter: &operlith_domain::entities::KafkaAclFilter,
    ) -> Result<Vec<KafkaAcl>> {
        Ok(vec![KafkaAcl::new(
            "User:operlith",
            operlith_domain::entities::KafkaAclResourceType::Topic,
            "operlith.integration.messages",
            operlith_domain::entities::KafkaAclPatternType::Literal,
            operlith_domain::entities::KafkaAclOperation::Read,
            operlith_domain::entities::KafkaAclPermission::Allow,
        )])
    }

    async fn create_acl(&self, _config: &KafkaClusterConfig, _acl: &KafkaAcl) -> Result<()> {
        Ok(())
    }

    async fn delete_acl(&self, _config: &KafkaClusterConfig, _acl: &KafkaAcl) -> Result<()> {
        Ok(())
    }

    async fn describe_configs(
        &self,
        _config: &KafkaClusterConfig,
        resource_type: KafkaConfigResourceType,
        resource_name: &str,
    ) -> Result<KafkaConfigResource> {
        Ok(KafkaConfigResource {
            resource_type,
            resource_name: resource_name.to_owned(),
            entries: vec![
                KafkaConfigEntry {
                    key: "retention.ms".into(),
                    value: Some("60000".into()),
                    source: KafkaConfigSource::DynamicTopic,
                    is_read_only: false,
                    is_default: false,
                    is_sensitive: false,
                },
                KafkaConfigEntry {
                    key: "cleanup.policy".into(),
                    value: Some("delete".into()),
                    source: KafkaConfigSource::Default,
                    is_read_only: false,
                    is_default: true,
                    is_sensitive: false,
                },
                KafkaConfigEntry {
                    key: "ssl.keystore.password".into(),
                    value: None,
                    source: KafkaConfigSource::Default,
                    is_read_only: true,
                    is_default: true,
                    is_sensitive: true,
                },
            ],
        })
    }

    async fn update_config(
        &self,
        _config: &KafkaClusterConfig,
        _request: &operlith_domain::entities::KafkaConfigUpdateRequest,
    ) -> Result<()> {
        Ok(())
    }
}
