//! Explicitly opt-in read-only checks for an existing Docker Connect fixture.
#![cfg(feature = "cmake-build")]

use operlith_domain::entities::KafkaClusterConfig;
use operlith_domain::traits::KafkaConnectDriver;
use operlith_infra_kafka::KafkaConnectHttpDriver;
use std::net::SocketAddr;

#[test]
#[ignore = "requires a running isolated Kafka Connect heartbeat fixture"]
fn docker_connect_reads_running_connector_and_task() -> Result<(), Box<dyn std::error::Error>> {
    let address: SocketAddr = std::env::var("OPERLITH_TEST_KAFKA_CONNECT_STATUS_ADDR")?.parse()?;
    assert!(address.ip().is_loopback(), "fixture must use loopback");
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut config =
        KafkaClusterConfig::new("isolated Connect fixture", vec!["127.0.0.1:19092".into()]);
    config.connect.endpoint = Some(format!("http://{address}"));
    let driver = KafkaConnectHttpDriver::new()?;
    let connectors = smol::block_on(driver.list_connectors(&config))?;
    let connector = connectors
        .iter()
        .find(|connector| connector.name == "operlith-fixture-heartbeat")
        .ok_or("expected running heartbeat fixture")?;
    connector.validate()?;
    assert_eq!(connector.connector_type.as_deref(), Some("source"));
    assert_eq!(connector.state, "RUNNING");
    assert!(
        connector
            .worker_id
            .as_ref()
            .is_some_and(|id| !id.is_empty())
    );
    assert_eq!(connector.tasks.len(), 1);
    assert_eq!(connector.tasks[0].id, 0);
    assert_eq!(connector.tasks[0].state, "RUNNING");
    assert!(
        connector.tasks[0]
            .worker_id
            .as_ref()
            .is_some_and(|id| !id.is_empty())
    );
    Ok(())
}
