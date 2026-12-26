//! Docker-backed Schema Registry version and content integration tests.
use super::*;

use operlith_domain::{error::KafkaErrorCategory, traits::KafkaSchemaRegistryDriver};
use operlith_infra_kafka::SchemaRegistryHttpDriver;

fn docker_schema_registry_endpoint() -> Option<String> {
    match env::var("OPERLITH_TEST_SCHEMA_REGISTRY") {
        Ok(value) if !value.trim().is_empty() => Some(value),
        _ => {
            eprintln!(
                "Skipping Docker Schema Registry integration test; set OPERLITH_TEST_SCHEMA_REGISTRY or run scripts/kafka-test/kafka-test.ps1 test."
            );
            None
        }
    }
}

/// Reads the real Docker Registry REST endpoints for versions and Schema content.
#[test]
fn docker_schema_registry_reads_versions_and_latest_content()
-> Result<(), Box<dyn std::error::Error>> {
    install_tls_crypto_provider();
    let Some(endpoint) = docker_schema_registry_endpoint() else {
        return Ok(());
    };
    let bootstrap = docker_bootstrap()
        .ok_or("Schema Registry fixture requires OPERLITH_TEST_KAFKA_BOOTSTRAP")?;
    let mut config = KafkaClusterConfig::new("operlith-docker-schema-registry", vec![bootstrap]);
    config.schema_registry.endpoint = Some(endpoint);
    let driver = SchemaRegistryHttpDriver::new()?;

    let subject = "operlith.integration.orders-value";
    let subjects = smol::block_on(driver.list_subjects(&config))?;
    assert!(subjects.iter().any(|item| item.name == subject));
    let versions = smol::block_on(driver.list_versions(&config, subject))?;
    assert_eq!(versions, vec![1, 2]);

    let first = smol::block_on(driver.get_version(&config, subject, 1))?;
    let latest = smol::block_on(driver.get_version(&config, subject, 2))?;
    for (detail, version) in [(&first, 1), (&latest, 2)] {
        detail.validate()?;
        assert_eq!(detail.subject, subject);
        assert_eq!(detail.version, version);
        assert!(detail.id > 0);
        assert_eq!(detail.schema_type.as_deref(), Some("JSON"));
    }
    assert_ne!(first.id, latest.id);
    let first_schema: serde_json::Value = serde_json::from_str(&first.schema)?;
    let latest_schema: serde_json::Value = serde_json::from_str(&latest.schema)?;
    assert_eq!(
        first_schema,
        serde_json::json!({"type": "object", "properties": {"id": {"type": "integer"}}})
    );
    assert_eq!(
        latest_schema,
        serde_json::json!({"type": "object", "properties": {"id": {"type": "integer"}, "status": {"type": "string"}}})
    );

    let missing = smol::block_on(driver.get_version(&config, subject, 3));
    assert!(matches!(
        missing,
        Err(DomainError::Kafka(error)) if error.category == KafkaErrorCategory::NotFound
    ));
    Ok(())
}
