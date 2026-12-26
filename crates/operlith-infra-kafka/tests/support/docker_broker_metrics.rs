use super::*;

const BROKER_METRICS_USERNAME: &str = "operlith-metrics";
const BROKER_METRICS_PASSWORD: &str = "operlith-metrics-test-password";

fn docker_broker_exporter_endpoint() -> Option<String> {
    match env::var("OPERLITH_TEST_KAFKA_BROKER_METRICS") {
        Ok(value) if !value.trim().is_empty() => Some(value),
        _ => {
            eprintln!(
                "Skipping Docker Kafka JMX exporter integration test; set OPERLITH_TEST_KAFKA_BROKER_METRICS or run scripts/kafka-test/kafka-test.ps1 test."
            );
            None
        }
    }
}

/// Requests metrics from the real Kafka JVM through the local JMX exporter.
#[test]
fn docker_kafka_reads_real_broker_jmx_exporter() -> Result<(), Box<dyn std::error::Error>> {
    install_tls_crypto_provider();
    let Some(endpoint) = docker_broker_exporter_endpoint() else {
        return Ok(());
    };
    let bootstrap =
        docker_bootstrap().ok_or("JMX exporter fixture requires OPERLITH_TEST_KAFKA_BOOTSTRAP")?;
    let mut config = KafkaClusterConfig::new("operlith-docker-kafka-jmx", vec![bootstrap]);
    config.broker_metrics.endpoint = Some(endpoint.clone());
    let driver = PrometheusBrokerMetricsDriver::new()?;

    let client = reqwest::blocking::Client::builder()
        .timeout(StdDuration::from_secs(5))
        .no_proxy()
        .build()?;
    let unauthenticated_response = client.get(&endpoint).send()?;
    assert_eq!(
        unauthenticated_response.status(),
        reqwest::StatusCode::UNAUTHORIZED
    );

    let unauthenticated = smol::block_on(driver.broker_metrics_snapshot(&config))?;
    assert_eq!(
        unauthenticated.state,
        operlith_domain::entities::KafkaMetricsSnapshotState::PermissionDenied
    );
    assert!(
        unauthenticated
            .error
            .as_deref()
            .is_some_and(|error| error.contains("401"))
    );

    config.broker_metrics.username = Some(BROKER_METRICS_USERNAME.into());
    config.broker_metrics.password = Some(BROKER_METRICS_PASSWORD.into());
    let authenticated_response = client
        .get(&endpoint)
        .basic_auth(BROKER_METRICS_USERNAME, Some(BROKER_METRICS_PASSWORD))
        .send()?;
    assert_eq!(authenticated_response.status(), reqwest::StatusCode::OK);
    let body = authenticated_response.text()?;
    assert!(body.lines().any(|line| line == "jmx_scrape_error 0.0"));
    let latency_samples = body
        .lines()
        .filter(|line| line.starts_with("operlith_kafka_broker_request_latency_ms{"))
        .collect::<Vec<_>>();
    assert!(!latency_samples.is_empty());
    assert!(
        latency_samples
            .iter()
            .all(|line| line.contains("request_metric=\"TotalTimeMs\""))
    );
    let partition_samples = body
        .lines()
        .filter(|line| {
            line.starts_with("operlith_kafka_broker_disk_used_bytes{")
                && line.contains("topic=\"operlith.integration.messages\"")
        })
        .collect::<Vec<_>>();
    for partition in 0..3 {
        assert!(
            partition_samples
                .iter()
                .any(|line| line.contains(&format!("partition=\"{partition}\"")))
        );
    }

    let mut fixture_disk_bytes = 0.0;
    for line in partition_samples {
        fixture_disk_bytes += line
            .split_whitespace()
            .last()
            .ok_or("missing fixture disk metric value")?
            .parse::<f64>()?;
    }
    assert!(fixture_disk_bytes > 0.0);

    let snapshot = smol::block_on(driver.broker_metrics_snapshot(&config))?;
    assert_eq!(
        snapshot.state,
        operlith_domain::entities::KafkaMetricsSnapshotState::Ready
    );
    assert_eq!(snapshot.brokers.len(), 1);
    let broker = &snapshot.brokers[0];
    assert_eq!(broker.broker_id, 1);
    assert!(broker.cpu_usage_percent.is_some_and(|value| value >= 0.0));
    assert!(broker.memory_used_bytes.is_some_and(|value| value > 0.0));
    // The fixture topic is append-only during this test; the aggregate must
    // include at least the bytes of all three of its partitions.
    assert!(
        broker
            .disk_used_bytes
            .is_some_and(|value| value >= fixture_disk_bytes)
    );
    assert!(broker.request_latency_ms.is_some_and(|value| value >= 0.0));
    Ok(())
}

/// Run only against the dedicated JMX fixture with its Kafka Broker stopped.
/// The exporter must remain available and report a failed JMX scrape.
#[test]
#[ignore = "requires the isolated JMX exporter with its Broker stopped"]
fn docker_kafka_reports_failed_jmx_scrape() -> Result<(), Box<dyn std::error::Error>> {
    install_tls_crypto_provider();
    let endpoint = env::var("OPERLITH_TEST_KAFKA_BROKER_METRICS")?;
    let url = reqwest::Url::parse(&endpoint)?;
    assert_eq!(url.scheme(), "http");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    let bootstrap = env::var("OPERLITH_TEST_KAFKA_BOOTSTRAP")?;
    let mut config = KafkaClusterConfig::new("isolated failed JMX scrape", vec![bootstrap]);
    config.broker_metrics.endpoint = Some(endpoint.clone());
    config.broker_metrics.username = Some(BROKER_METRICS_USERNAME.into());
    config.broker_metrics.password = Some(BROKER_METRICS_PASSWORD.into());

    let response = reqwest::blocking::Client::builder()
        .timeout(StdDuration::from_secs(5))
        .no_proxy()
        .build()?
        .get(&endpoint)
        .basic_auth(BROKER_METRICS_USERNAME, Some(BROKER_METRICS_PASSWORD))
        .send()?;
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    assert!(
        response
            .text()?
            .lines()
            .any(|line| line == "jmx_scrape_error 1.0")
    );

    let driver = PrometheusBrokerMetricsDriver::new()?;
    let snapshot = smol::block_on(driver.broker_metrics_snapshot(&config))?;
    assert_eq!(
        snapshot.state,
        operlith_domain::entities::KafkaMetricsSnapshotState::CollectionFailed
    );
    assert!(snapshot.brokers.is_empty());
    assert!(snapshot.error.is_some());
    snapshot.validate()?;
    Ok(())
}
