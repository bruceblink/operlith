use std::{
    collections::BTreeMap,
    io::Read,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use operlith_domain::{
    entities::{
        KafkaBrokerMetricsSnapshot, KafkaBrokerRuntimeMetrics, KafkaClusterConfig,
        KafkaMetricsSnapshotState, KafkaMetricsSource, MAX_KAFKA_BROKERS,
    },
    error::{DomainError, Result},
    traits::KafkaBrokerMetricsDriver,
};
use reqwest::blocking::{Client, Response};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const CPU_METRIC: &str = "operlith_kafka_broker_cpu_usage_percent";
const MEMORY_METRIC: &str = "operlith_kafka_broker_memory_used_bytes";
const DISK_METRIC: &str = "operlith_kafka_broker_disk_used_bytes";
const LATENCY_METRIC: &str = "operlith_kafka_broker_request_latency_ms";
const JMX_SCRAPE_ERROR_METRIC: &str = "jmx_scrape_error";

/// 读取 Prometheus/OpenMetrics exposition 文本中的 Operlith Broker 指标。
#[derive(Clone)]
pub struct PrometheusBrokerMetricsDriver {
    client: Client,
}

impl PrometheusBrokerMetricsDriver {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .user_agent(concat!("Operlith/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| DomainError::Other("创建 Broker 指标 HTTP 客户端失败".into()))?;
        Ok(Self { client })
    }

    fn snapshot_blocking(&self, config: &KafkaClusterConfig) -> KafkaBrokerMetricsSnapshot {
        // KafkaClusterId identifies the saved Operlith profile, not the Kafka cluster returned by
        // Metadata. Do not copy it into the external snapshot as an unverified cluster ID.
        let cluster_id = None;
        let Some(endpoint) = config.broker_metrics.endpoint.as_deref() else {
            return KafkaBrokerMetricsSnapshot::unavailable(
                cluster_id,
                Utc::now(),
                KafkaMetricsSnapshotState::SourceNotConfigured,
                None,
            );
        };

        let mut request = self.client.get(endpoint);
        if let (Some(username), Some(password)) = (
            config.broker_metrics.username.as_deref(),
            config.broker_metrics.password.as_deref(),
        ) {
            request = request.basic_auth(username, Some(password));
        }
        let response = match request.send() {
            Ok(response) => response,
            Err(error) => {
                let message = request_error_message(&error);
                tracing::warn!(operation = "kafka_broker_metrics_request", error = %message, "外部 Broker 指标请求失败");
                return KafkaBrokerMetricsSnapshot::unavailable(
                    cluster_id,
                    Utc::now(),
                    KafkaMetricsSnapshotState::CollectionFailed,
                    Some(message),
                );
            }
        };

        if !response.status().is_success() {
            let status = response.status();
            let state = if status == reqwest::StatusCode::UNAUTHORIZED
                || status == reqwest::StatusCode::FORBIDDEN
            {
                KafkaMetricsSnapshotState::PermissionDenied
            } else {
                KafkaMetricsSnapshotState::CollectionFailed
            };
            return KafkaBrokerMetricsSnapshot::unavailable(
                cluster_id,
                Utc::now(),
                state,
                Some(format!("外部 Broker 指标源返回 HTTP {}", status.as_u16())),
            );
        }

        let body = match read_response_body(response) {
            Ok(body) => body,
            Err(message) => {
                return KafkaBrokerMetricsSnapshot::unavailable(
                    cluster_id,
                    Utc::now(),
                    KafkaMetricsSnapshotState::CollectionFailed,
                    Some(message),
                );
            }
        };
        match parse_exposition(&body) {
            Ok(parsed) => KafkaBrokerMetricsSnapshot {
                cluster_id,
                sampled_at: parsed.sampled_at,
                source: KafkaMetricsSource::ExternalBrokerMetrics,
                state: parsed.state,
                error: parsed.error,
                brokers: parsed.brokers,
            },
            Err(error) => KafkaBrokerMetricsSnapshot::unavailable(
                cluster_id,
                Utc::now(),
                KafkaMetricsSnapshotState::CollectionFailed,
                Some(error),
            ),
        }
    }

    fn snapshot_blocking_with_cancel(
        &self,
        config: &KafkaClusterConfig,
        cancelled: &AtomicBool,
    ) -> Result<KafkaBrokerMetricsSnapshot> {
        super::ensure_not_cancelled(cancelled, "读取外部 Broker 指标")?;
        let snapshot = self.snapshot_blocking(config);
        super::ensure_not_cancelled(cancelled, "读取外部 Broker 指标")?;
        Ok(snapshot)
    }
}

#[async_trait]
impl KafkaBrokerMetricsDriver for PrometheusBrokerMetricsDriver {
    async fn broker_metrics_snapshot(
        &self,
        config: &KafkaClusterConfig,
    ) -> Result<KafkaBrokerMetricsSnapshot> {
        self.broker_metrics_snapshot_with_cancel(config, Arc::new(AtomicBool::new(false)))
            .await
    }

    async fn broker_metrics_snapshot_with_cancel(
        &self,
        config: &KafkaClusterConfig,
        cancelled: Arc<AtomicBool>,
    ) -> Result<KafkaBrokerMetricsSnapshot> {
        config.validate().map_err(DomainError::InvalidConfig)?;
        let driver = self.clone();
        let config = config.clone();
        smol::unblock(move || driver.snapshot_blocking_with_cancel(&config, &cancelled)).await
    }
}

fn read_response_body(mut response: Response) -> std::result::Result<String, String> {
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err("外部 Broker 指标响应超过 4 MiB 限制".into());
    }
    let mut body = Vec::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|_| "读取外部 Broker 指标响应失败".to_string())?;
        if read == 0 {
            break;
        }
        if body.len().saturating_add(read) > MAX_RESPONSE_BYTES {
            return Err("外部 Broker 指标响应超过 4 MiB 限制".into());
        }
        body.extend_from_slice(&buffer[..read]);
    }
    String::from_utf8(body).map_err(|_| "外部 Broker 指标响应不是 UTF-8 文本".into())
}

fn request_error_message(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "外部 Broker 指标请求超时".into()
    } else if error.is_connect() {
        "无法连接外部 Broker 指标源".into()
    } else {
        "外部 Broker 指标请求失败".into()
    }
}

#[derive(Debug)]
struct ParsedExposition {
    sampled_at: DateTime<Utc>,
    state: KafkaMetricsSnapshotState,
    error: Option<String>,
    brokers: Vec<KafkaBrokerRuntimeMetrics>,
}

#[derive(Default)]
struct BrokerValues {
    cpu_usage_percent: Option<f64>,
    memory_used_bytes: Option<f64>,
    disk_used_bytes: Option<f64>,
    request_latency_ms: Option<f64>,
}

fn parse_exposition(body: &str) -> std::result::Result<ParsedExposition, String> {
    let mut values = BTreeMap::<i32, BrokerValues>::new();
    let mut sampled_at: Option<DateTime<Utc>> = None;
    for line in body.lines() {
        let Some(metric) = sample_metric_name(line) else {
            continue;
        };
        // The standalone JMX exporter can return HTTP 200 even when its
        // upstream JVM is unreachable. Treat a failed scrape as a failure of
        // the entire snapshot, including any earlier samples in this response.
        if metric == JMX_SCRAPE_ERROR_METRIC {
            if let Some((_, _, value, _)) = parse_sample_line(line)?
                && value != 0.0
            {
                return Err("JMX Exporter 采集失败".into());
            }
            continue;
        }
        let Some(field) = metric_field(metric) else {
            continue;
        };
        let Some((metric, labels, value, timestamp)) = parse_sample_line(line)? else {
            continue;
        };
        // Older JMX exporter rules labeled every RequestMetrics mean as
        // latency, including RequestBytes. Only the end-to-end time has the
        // requested semantics; keep accepting canonical unlabeled samples.
        if matches!(field, MetricField::Latency)
            && label_value(labels, "request_metric").is_some_and(|kind| kind != "TotalTimeMs")
        {
            continue;
        }
        let Some(broker_id_text) = label_value(labels, "broker_id") else {
            return Err(format!("指标 {metric} 缺少 broker_id 标签"));
        };
        let broker_id = broker_id_text
            .parse::<i32>()
            .map_err(|_| format!("指标 {metric} 的 broker_id 无效"))?;
        if broker_id < 0 {
            return Err(format!("指标 {metric} 的 broker_id 不能为负数"));
        }
        if matches!(field, MetricField::Cpu) && value > 100.0 {
            return Err(format!("指标 {metric} 数值无效"));
        }
        if values.len() >= MAX_KAFKA_BROKERS && !values.contains_key(&broker_id) {
            return Err(format!(
                "Broker 运行指标数量超过 {MAX_KAFKA_BROKERS} 个上限"
            ));
        }
        let broker = values.entry(broker_id).or_default();
        match field {
            MetricField::Cpu => broker.cpu_usage_percent = Some(value),
            MetricField::Memory => broker.memory_used_bytes = Some(value),
            MetricField::Disk => {
                broker.disk_used_bytes =
                    Some(sum_metric_value(broker.disk_used_bytes, value, metric)?);
            }
            MetricField::Latency => {
                broker.request_latency_ms =
                    Some(max_metric_value(broker.request_latency_ms, value));
            }
        }
        if let Some(timestamp) = timestamp.and_then(parse_timestamp) {
            sampled_at = Some(sampled_at.map_or(timestamp, |current| current.max(timestamp)));
        }
    }

    let brokers = values
        .into_iter()
        .map(|(broker_id, values)| KafkaBrokerRuntimeMetrics {
            broker_id,
            cpu_usage_percent: values.cpu_usage_percent,
            memory_used_bytes: values.memory_used_bytes,
            disk_used_bytes: values.disk_used_bytes,
            request_latency_ms: values.request_latency_ms,
        })
        .collect::<Vec<_>>();
    let state = if brokers.is_empty() {
        KafkaMetricsSnapshotState::NoData
    } else if brokers.iter().any(|broker| {
        broker.cpu_usage_percent.is_none()
            || broker.memory_used_bytes.is_none()
            || broker.disk_used_bytes.is_none()
            || broker.request_latency_ms.is_none()
    }) {
        KafkaMetricsSnapshotState::Partial
    } else {
        KafkaMetricsSnapshotState::Ready
    };
    let error = (state == KafkaMetricsSnapshotState::NoData)
        .then_some("没有找到可识别的 Broker 运行指标".into());
    Ok(ParsedExposition {
        sampled_at: sampled_at.unwrap_or_else(Utc::now),
        state,
        error,
        brokers,
    })
}

fn sum_metric_value(
    current: Option<f64>,
    value: f64,
    metric: &str,
) -> std::result::Result<f64, String> {
    // JMX exporter emits one disk sample per topic/partition; keep the model's
    // one-value-per-Broker contract by summing those bounded samples.
    let total = current.unwrap_or(0.0) + value;
    if total.is_finite() {
        Ok(total)
    } else {
        Err(format!("指标 {metric} 聚合后的数值无效"))
    }
}

fn max_metric_value(current: Option<f64>, value: f64) -> f64 {
    // Request latency has one sample per request type, so expose the slowest
    // observed mean rather than making the result depend on sample order.
    current.map_or(value, |current| current.max(value))
}

#[derive(Clone, Copy)]
enum MetricField {
    Cpu,
    Memory,
    Disk,
    Latency,
}

fn metric_field(metric: &str) -> Option<MetricField> {
    match metric {
        CPU_METRIC => Some(MetricField::Cpu),
        MEMORY_METRIC => Some(MetricField::Memory),
        DISK_METRIC => Some(MetricField::Disk),
        LATENCY_METRIC => Some(MetricField::Latency),
        _ => None,
    }
}

fn sample_metric_name(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    Some(
        line.split_once(|character: char| character == '{' || character.is_ascii_whitespace())
            .map_or(line, |(metric, _)| metric),
    )
}

type ParsedSample<'a> = (&'a str, &'a str, f64, Option<f64>);

fn parse_sample_line(line: &str) -> std::result::Result<Option<ParsedSample<'_>>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let (metric, labels, values) = if let Some(open) = line.find('{') {
        let metric = &line[..open];
        let labeled_values = &line[open + 1..];
        let end = labeled_values
            .find('}')
            .ok_or_else(|| format!("指标 {metric} 标签未闭合"))?;
        (
            metric,
            &labeled_values[..end],
            labeled_values[end + 1..].trim_start(),
        )
    } else {
        let (metric, values) = line
            .split_once(|character: char| character.is_ascii_whitespace())
            .ok_or_else(|| "外部 Broker 指标行缺少值".to_string())?;
        (metric, "", values.trim_start())
    };
    let mut tokens = values.split_whitespace();
    let value = tokens
        .next()
        .ok_or_else(|| format!("指标 {metric} 缺少值"))?
        .parse::<f64>()
        .map_err(|_| format!("指标 {metric} 数值无效"))?;
    if !value.is_finite() || value < 0.0 {
        return Err(format!("指标 {metric} 数值无效"));
    }
    let timestamp = tokens
        .next()
        .map(|token| {
            token
                .parse::<f64>()
                .map_err(|_| format!("指标 {metric} 时间戳无效"))
        })
        .transpose()?;
    Ok(Some((metric, labels, value, timestamp)))
}

fn label_value<'a>(labels: &'a str, name: &str) -> Option<&'a str> {
    labels.split(',').find_map(|label| {
        let (key, value) = label.split_once('=')?;
        if key.trim() != name {
            return None;
        }
        value.trim().strip_prefix('"')?.strip_suffix('"')
    })
}

fn parse_timestamp(value: f64) -> Option<DateTime<Utc>> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    if value > 100_000_000_000.0 {
        Utc.timestamp_millis_opt(value as i64).single()
    } else {
        Utc.timestamp_opt(value as i64, (value.fract() * 1_000_000_000.0) as u32)
            .single()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    #[test]
    fn maps_http_auth_failures_to_permission_denied()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let driver = PrometheusBrokerMetricsDriver::new()?;

        for status in [401, 403] {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            let address = listener.local_addr()?;
            let server = std::thread::spawn(move || {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = [0_u8; 1024];
                let _ = stream.read(&mut request);
                let response = format!(
                    "HTTP/1.1 {status} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(response.as_bytes());
            });
            let mut config =
                KafkaClusterConfig::new("broker-metrics-auth", vec!["127.0.0.1:9092".into()]);
            config.broker_metrics.endpoint = Some(format!("http://{address}/metrics"));

            let snapshot = smol::block_on(driver.broker_metrics_snapshot(&config))?;
            assert!(server.join().is_ok(), "local test server should finish");
            assert_eq!(snapshot.state, KafkaMetricsSnapshotState::PermissionDenied);
            assert!(
                snapshot
                    .error
                    .as_deref()
                    .is_some_and(|error| error.contains(&status.to_string()))
            );
        }
        Ok(())
    }

    #[test]
    fn parses_bounded_prometheus_exposition_and_preserves_sample_time() {
        let result = parse_exposition(
            "# HELP ignored ignored\noperlith_kafka_broker_cpu_usage_percent{broker_id=\"0\"} 12.5 1725600000000\noperlith_kafka_broker_memory_used_bytes{broker_id=\"0\"} 20\noperlith_kafka_broker_disk_used_bytes{broker_id=\"0\"} 30\noperlith_kafka_broker_request_latency_ms{broker_id=\"0\"} 4.5\n",
        );
        let error = result.as_ref().err();
        assert!(result.is_ok(), "valid exposition: {error:?}");
        let Some(parsed) = result.ok() else {
            return;
        };
        assert_eq!(parsed.state, KafkaMetricsSnapshotState::Ready);
        assert_eq!(parsed.brokers.len(), 1);
        assert_eq!(parsed.brokers[0].cpu_usage_percent, Some(12.5));
        assert_eq!(parsed.brokers[0].request_latency_ms, Some(4.5));
        assert_eq!(parsed.sampled_at.timestamp_millis(), 1_725_600_000_000);
    }

    #[test]
    fn reports_partial_and_ignores_unrelated_metrics() {
        let result = parse_exposition(
            "node_cpu_seconds_total{cpu=\"0\"} NaN\noperlith_kafka_broker_cpu_usage_percent{broker_id=\"2\"} 10\n",
        );
        let error = result.as_ref().err();
        assert!(result.is_ok(), "valid exposition: {error:?}");
        let Some(parsed) = result.ok() else {
            return;
        };
        assert_eq!(parsed.state, KafkaMetricsSnapshotState::Partial);
        assert_eq!(parsed.brokers[0].broker_id, 2);
    }

    #[test]
    fn aggregates_repeated_disk_samples_and_keeps_maximum_latency() {
        let result = parse_exposition(
            "operlith_kafka_broker_disk_used_bytes{broker_id=\"1\",topic=\"a\"} 10\noperlith_kafka_broker_disk_used_bytes{broker_id=\"1\",topic=\"b\"} 20\noperlith_kafka_broker_request_latency_ms{broker_id=\"1\",request=\"Fetch\"} 2\noperlith_kafka_broker_request_latency_ms{broker_id=\"1\",request=\"Produce\"} 5\n",
        );
        let error = result.as_ref().err();
        assert!(result.is_ok(), "valid exposition: {error:?}");
        let Some(parsed) = result.ok() else {
            return;
        };
        assert_eq!(parsed.brokers[0].disk_used_bytes, Some(30.0));
        assert_eq!(parsed.brokers[0].request_latency_ms, Some(5.0));
    }

    #[test]
    fn rejects_known_metric_without_broker_label() {
        let result =
            parse_exposition("operlith_kafka_broker_cpu_usage_percent{instance=\"broker\"} 10\n");
        assert!(result.is_err(), "broker label is required");
        let Some(error) = result.err() else {
            return;
        };
        assert!(error.contains("broker_id"));
    }

    #[test]
    fn ignores_legacy_latency_samples_with_non_total_time_dimensions()
    -> std::result::Result<(), String> {
        let parsed = parse_exposition(concat!(
            "operlith_kafka_broker_request_latency_ms{broker_id=\"1\",request=\"Produce\",request_metric=\"RequestBytes\"} 46215.4545\n",
            "operlith_kafka_broker_request_latency_ms{broker_id=\"1\",request=\"Produce\",request_metric=\"TotalTimeMs\"} 12\n",
            "operlith_kafka_broker_request_latency_ms{broker_id=\"1\",request=\"Fetch\",request_metric=\"LocalTimeMs\"} 500\n",
            "operlith_kafka_broker_request_latency_ms{broker_id=\"1\",request=\"Fetch\",request_metric=\"TotalTimeMs\"} 20\n",
            "operlith_kafka_broker_request_latency_ms{broker_id=\"2\",request_metric=\"RequestBytes\"} 65536\n",
        ))?;
        assert_eq!(parsed.brokers.len(), 1);
        assert_eq!(parsed.brokers[0].broker_id, 1);
        assert_eq!(parsed.brokers[0].request_latency_ms, Some(20.0));
        Ok(())
    }

    #[test]
    fn wrong_dimension_does_not_create_available_latency() -> std::result::Result<(), String> {
        let parsed = parse_exposition(concat!(
            "operlith_kafka_broker_cpu_usage_percent{broker_id=\"1\"} 10\n",
            "operlith_kafka_broker_request_latency_ms{broker_id=\"1\",request_metric=\"RequestBytes\"} 46215\n",
        ))?;
        assert_eq!(parsed.state, KafkaMetricsSnapshotState::Partial);
        assert_eq!(parsed.brokers[0].request_latency_ms, None);
        Ok(())
    }
}

#[cfg(test)]
#[path = "broker_metrics_abnormal_tests.rs"]
mod abnormal_tests;
