//! Regression tests for the bounded external metrics adapter.
use super::*;
use operlith_domain::error::KafkaErrorCategory;
use std::{io::Write, net::TcpListener, sync::atomic::Ordering, thread, time::Instant};

type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn serve_once<F>(
    handler: F,
) -> TestResult<(KafkaClusterConfig, thread::JoinHandle<std::io::Result<()>>)>
where
    F: FnOnce(&mut std::net::TcpStream) -> std::io::Result<()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let address = listener.local_addr()?;
    let server = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => return Err(error),
            }
        };
        // Accepted sockets can inherit nonblocking mode on BSD/macOS.
        // Only accept needs polling; HTTP request/response I/O must use bounded
        // blocking operations so a fragmented request cannot race the fixture.
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let mut request = Vec::new();
        let mut buffer = [0_u8; 256];
        while !request.ends_with(b"\r\n\r\n") {
            let read = stream.read(&mut buffer)?;
            if read == 0 || request.len() + read > 8192 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid test request",
                ));
            }
            request.extend_from_slice(&buffer[..read]);
        }
        handler(&mut stream)
    });
    let mut config = KafkaClusterConfig::new(
        "broker metrics abnormal fixture",
        vec!["127.0.0.1:9092".into()],
    );
    config.broker_metrics.endpoint = Some(format!("http://{address}/metrics"));
    Ok((config, server))
}

fn driver() -> TestResult<PrometheusBrokerMetricsDriver> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    Ok(PrometheusBrokerMetricsDriver::new()?)
}

fn join_server(server: thread::JoinHandle<std::io::Result<()>>) -> TestResult {
    server.join().map_err(|_| "test HTTP server panicked")??;
    Ok(())
}

fn snapshot_from_body(status: u16, body: &[u8]) -> TestResult<KafkaBrokerMetricsSnapshot> {
    let mut response = format!(
        "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(body);
    let (config, server) = serve_once(move |stream| stream.write_all(&response))?;
    let snapshot = smol::block_on(driver()?.broker_metrics_snapshot(&config));
    join_server(server)?;
    Ok(snapshot?)
}

#[test]
fn http_200_with_failed_jmx_scrape_is_collection_failed() -> TestResult {
    for body in [
        "jmx_scrape_error 1.0\n",
        "operlith_kafka_broker_cpu_usage_percent{broker_id=\"1\"} 25\njmx_scrape_error 1.0\n",
    ] {
        let snapshot = snapshot_from_body(200, body.as_bytes())?;
        assert_eq!(snapshot.state, KafkaMetricsSnapshotState::CollectionFailed);
        assert!(snapshot.brokers.is_empty());
        assert!(snapshot.error.is_some());
    }
    Ok(())
}

#[test]
fn invalid_cpu_does_not_escape_as_partial_or_ready() -> TestResult {
    for value in ["NaN", "-1", "101", "+Inf"] {
        let body = format!("operlith_kafka_broker_cpu_usage_percent{{broker_id=\"1\"}} {value}\n");
        let snapshot = snapshot_from_body(200, body.as_bytes())?;
        assert_eq!(
            snapshot.state,
            KafkaMetricsSnapshotState::CollectionFailed,
            "{value}"
        );
        assert!(snapshot.brokers.is_empty());
        assert!(snapshot.validate().is_ok());
    }
    Ok(())
}

#[test]
fn rejects_excessive_broker_cardinality() {
    let mut body = String::new();
    use std::fmt::Write as _;
    for id in 0..=MAX_KAFKA_BROKERS {
        let _ = writeln!(
            body,
            "operlith_kafka_broker_memory_used_bytes{{broker_id=\"{id}\"}} 1"
        );
    }
    assert!(parse_exposition(&body).is_err());
}

#[test]
fn distinguishes_empty_partial_and_http_failure() -> TestResult {
    let empty = snapshot_from_body(200, b"jmx_scrape_error 0.0\n")?;
    assert_eq!(empty.state, KafkaMetricsSnapshotState::NoData);
    let partial = snapshot_from_body(
        200,
        b"operlith_kafka_broker_cpu_usage_percent{broker_id=\"1\"} 0\n",
    )?;
    assert_eq!(partial.state, KafkaMetricsSnapshotState::Partial);
    assert_eq!(partial.brokers[0].cpu_usage_percent, Some(0.0));
    assert_eq!(partial.brokers[0].memory_used_bytes, None);
    let failed = snapshot_from_body(503, b"private test body")?;
    assert_eq!(failed.state, KafkaMetricsSnapshotState::CollectionFailed);
    assert!(
        failed
            .error
            .as_deref()
            .is_some_and(|e| e.contains("503") && !e.contains("private"))
    );
    Ok(())
}

#[test]
fn rejects_oversized_content_length_and_invalid_utf8() -> TestResult {
    let (config, server) = serve_once(|stream| {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            MAX_RESPONSE_BYTES + 1
        )
    })?;
    let snapshot = smol::block_on(driver()?.broker_metrics_snapshot(&config))?;
    join_server(server)?;
    assert_eq!(snapshot.state, KafkaMetricsSnapshotState::CollectionFailed);
    assert!(
        snapshot
            .error
            .as_deref()
            .is_some_and(|e| e.contains("4 MiB"))
    );
    let invalid = snapshot_from_body(200, &[0xff])?;
    assert_eq!(invalid.state, KafkaMetricsSnapshotState::CollectionFailed);
    Ok(())
}

#[test]
fn cancellation_after_request_does_not_publish_snapshot() -> TestResult {
    let flag = Arc::new(AtomicBool::new(false));
    let server_flag = flag.clone();
    let (config, server) = serve_once(move |stream| {
        server_flag.store(true, Ordering::Release);
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    })?;
    let result = smol::block_on(driver()?.broker_metrics_snapshot_with_cancel(&config, flag));
    join_server(server)?;
    assert!(
        matches!(result, Err(DomainError::Kafka(error)) if error.category == KafkaErrorCategory::Cancelled)
    );
    Ok(())
}

#[test]
fn pre_cancelled_collection_returns_cancelled_without_connecting() -> TestResult {
    let mut config = KafkaClusterConfig::new("cancelled metrics", vec!["127.0.0.1:9092".into()]);
    config.broker_metrics.endpoint = Some("http://127.0.0.1:1/metrics".into());
    let result = smol::block_on(
        driver()?.broker_metrics_snapshot_with_cancel(&config, Arc::new(AtomicBool::new(true))),
    );
    assert!(
        matches!(result, Err(DomainError::Kafka(error)) if error.category == KafkaErrorCategory::Cancelled)
    );
    Ok(())
}

#[test]
fn request_timeout_is_a_collection_failure() -> TestResult {
    let (config, server) = serve_once(|_| {
        thread::sleep(Duration::from_millis(5500));
        Ok(())
    })?;
    let started = Instant::now();
    let snapshot = smol::block_on(driver()?.broker_metrics_snapshot(&config))?;
    let elapsed = started.elapsed();
    join_server(server)?;
    assert_eq!(snapshot.state, KafkaMetricsSnapshotState::CollectionFailed);
    assert!(
        snapshot
            .error
            .as_deref()
            .is_some_and(|e| e.contains("超时"))
    );
    assert!(elapsed >= Duration::from_secs(4) && elapsed < Duration::from_secs(8));
    Ok(())
}
