//! Explicitly opt-in tests against the dedicated loopback ACL-enabled Docker broker.
#![cfg(feature = "cmake-build")]

use operlith_domain::entities::{
    KafkaAcl, KafkaAclFilter, KafkaAclOperation, KafkaAclPatternType, KafkaAclPermission,
    KafkaAclResourceType, KafkaClusterConfig, KafkaConfigResourceType, KafkaConfigSource,
    KafkaConfigUpdateRequest, KafkaReadOnlyState,
};
use operlith_domain::error::DomainError;
use operlith_domain::traits::{KafkaAdminDriver, KafkaDriver};
use operlith_infra_kafka::RdkafkaDriver;
use rdkafka::ClientConfig;
use rdkafka::admin::{AdminClient, AdminOptions, NewTopic, TopicReplication};
use rdkafka::client::DefaultClientContext;
use std::net::SocketAddr;
use std::time::Duration;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn fixture() -> TestResult<(RdkafkaDriver, KafkaClusterConfig)> {
    // Never infer a writable destination from production settings. Both an
    // explicit loopback endpoint and the dedicated Compose cluster ID are required.
    let bootstrap = std::env::var("OPERLITH_TEST_KAFKA_ADMIN_BOOTSTRAP")?;
    let address: SocketAddr = bootstrap.parse()?;
    assert!(address.ip().is_loopback(), "admin fixture must be loopback");
    let mut config = KafkaClusterConfig::new("isolated admin fixture", vec![bootstrap]);
    let driver = RdkafkaDriver::new();
    let metadata = smol::block_on(driver.cluster_metadata(&config))?;
    assert_eq!(
        metadata.cluster_id.as_deref(),
        Some("MkU3OEVBNTcwNTJENDM2Qk"),
        "refusing to write to a non-fixture cluster"
    );
    config.read_only = KafkaReadOnlyState::ReadWrite;
    Ok((driver, config))
}

#[test]
#[ignore = "requires an explicitly configured isolated ACL-enabled Docker Kafka fixture"]
fn docker_kafka_acl_exact_delete_and_read_only() -> TestResult {
    let (driver, config) = fixture()?;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let principal = format!("User:operlith-fixture-{suffix}");
    let topic = format!("operlith.integration.acl.{suffix}");
    let first = KafkaAcl::new(
        principal.clone(),
        KafkaAclResourceType::Topic,
        topic.clone(),
        KafkaAclPatternType::Literal,
        KafkaAclOperation::Read,
        KafkaAclPermission::Allow,
    );
    let mut second = first.clone();
    second.host = "127.0.0.1".into();
    second.pattern_type = KafkaAclPatternType::Prefixed;
    let filter = KafkaAclFilter {
        principal: Some(principal),
        resource_type: Some(KafkaAclResourceType::Topic),
        resource_name: Some(topic),
        ..Default::default()
    };
    let mut read_only = config.clone();
    read_only.read_only = KafkaReadOnlyState::ReadOnly;
    assert!(matches!(
        smol::block_on(driver.create_acl(&read_only, &first)),
        Err(DomainError::Forbidden(_))
    ));
    assert!(smol::block_on(driver.list_acls(&config, &filter))?.is_empty());
    smol::block_on(driver.create_acl(&config, &first))?;
    smol::block_on(driver.create_acl(&config, &second))?;
    let before = smol::block_on(driver.list_acls(&config, &filter))?;
    assert_eq!(before.len(), 2);
    assert!(before.contains(&first) && before.contains(&second));
    assert!(matches!(
        smol::block_on(driver.delete_acl(&read_only, &first)),
        Err(DomainError::Forbidden(_))
    ));
    smol::block_on(driver.delete_acl(&config, &first))?;
    assert_eq!(
        smol::block_on(driver.list_acls(&config, &filter))?,
        vec![second.clone()]
    );
    smol::block_on(driver.delete_acl(&config, &second))?;
    assert!(smol::block_on(driver.list_acls(&config, &filter))?.is_empty());
    Ok(())
}

#[test]
#[ignore = "requires an explicitly configured isolated ACL-enabled Docker Kafka fixture"]
fn docker_kafka_config_dynamic_override_roundtrip() -> TestResult {
    let (driver, config) = fixture()?;
    let name = format!(
        "operlith.integration.config.{}",
        uuid::Uuid::new_v4().simple()
    );
    let admin: AdminClient<DefaultClientContext> = ClientConfig::new()
        .set("bootstrap.servers", config.bootstrap_servers.join(","))
        .create()?;
    // Seed an existing dynamic override; the application deliberately cannot
    // change inherited/default settings into dynamic overrides.
    let topic = NewTopic::new(&name, 1, TopicReplication::Fixed(1)).set("retention.ms", "60000");
    let options = AdminOptions::new().request_timeout(Some(Duration::from_secs(10)));
    let results = smol::block_on(admin.create_topics([&topic], &options))?;
    assert_eq!(results, vec![Ok(name.clone())]);
    let kind = KafkaConfigResourceType::Topic;
    let read = || smol::block_on(driver.describe_configs(&config, kind, &name));
    let initial = read()?;
    let entry = initial
        .entry("retention.ms")
        .ok_or("missing retention.ms")?;
    assert_eq!(entry.source, KafkaConfigSource::DynamicTopic);
    assert_eq!(entry.raw_value_for_update(), Some("60000"));
    assert!(entry.can_modify(kind));
    assert!(
        initial
            .entries
            .iter()
            .all(|entry| !entry.is_sensitive || entry.value.is_none())
    );

    let update = KafkaConfigUpdateRequest::set(kind, name.clone(), "retention.ms", "120000");
    let mut read_only = config.clone();
    read_only.read_only = KafkaReadOnlyState::ReadOnly;
    assert!(matches!(
        smol::block_on(driver.update_config(&read_only, &update)),
        Err(DomainError::Forbidden(_))
    ));
    smol::block_on(driver.update_config(&config, &update))?;
    assert_eq!(
        read()?
            .entry("retention.ms")
            .and_then(|entry| entry.raw_value_for_update()),
        Some("120000")
    );
    let delete = KafkaConfigUpdateRequest::delete(kind, name.clone(), "retention.ms");
    smol::block_on(driver.update_config(&config, &delete))?;
    let inherited = read()?;
    let entry = inherited
        .entry("retention.ms")
        .ok_or("missing inherited retention.ms")?;
    assert_ne!(entry.source, KafkaConfigSource::DynamicTopic);
    assert!(!entry.can_modify(kind));
    assert!(matches!(
        smol::block_on(driver.update_config(&config, &update)),
        Err(DomainError::Forbidden(_))
    ));
    smol::block_on(driver.delete_topic(&config, &name))?;
    Ok(())
}
