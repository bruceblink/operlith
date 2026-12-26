//! 隔离 Kafka 原生验收：初始配置只允许显式回环测试端口，不读取用户连接。

use std::sync::Arc;

use operlith_app::KafkaService;
use operlith_domain::{entities::KafkaClusterConfig, traits::Storage};
use operlith_infra_kafka::{
    KafkaConnectHttpDriver, KsqlDbHttpDriver, PrometheusBrokerMetricsDriver, RdkafkaTransport,
    SchemaRegistryHttpDriver,
};

const BROKER_PORT: &str = "OPERLITH_KAFKA_PREVIEW_BROKER_PORT";
const METRICS_PORT: &str = "OPERLITH_KAFKA_PREVIEW_METRICS_PORT";
const REGISTRY_PORT: &str = "OPERLITH_KAFKA_PREVIEW_REGISTRY_PORT";
const CONNECT_PORT: &str = "OPERLITH_KAFKA_PREVIEW_CONNECT_PORT";
const KSQLDB_PORT: &str = "OPERLITH_KAFKA_PREVIEW_KSQLDB_PORT";
const METRICS_AUTH: &str = "OPERLITH_KAFKA_PREVIEW_METRICS_AUTH";

pub(super) fn service(storage: Arc<dyn Storage>) -> anyhow::Result<Arc<KafkaService>> {
    let cluster = preview_cluster(|name| match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(error.into()),
    })?;
    let _ = rustls::crypto::ring::default_provider().install_default();
    let transport = Arc::new(RdkafkaTransport::new());
    // Keep admin and producer adapters unsupported in this read-only preview.
    // The real read/monitoring and auxiliary HTTP adapters exercise the same
    // service paths as production without enabling remote mutations here.
    let service = Arc::new(
        KafkaService::new(transport.clone(), storage)
            .with_monitoring_driver(transport)
            .with_broker_metrics_driver(Arc::new(PrometheusBrokerMetricsDriver::new()?))
            .with_schema_registry_driver(Arc::new(SchemaRegistryHttpDriver::new()?))
            .with_connect_driver(Arc::new(KafkaConnectHttpDriver::new()?))
            .with_ksqldb_driver(Arc::new(KsqlDbHttpDriver::new()?)),
    );
    futures::executor::block_on(service.save_cluster(&cluster))?;
    Ok(service)
}

fn read_port(
    lookup: &mut impl FnMut(&str) -> anyhow::Result<Option<String>>,
    name: &str,
) -> anyhow::Result<Option<u16>> {
    lookup(name)?
        .map(|value| {
            let port = value
                .parse::<u16>()
                .ok()
                .filter(|port| *port != 0 && value.bytes().all(|byte| byte.is_ascii_digit()))
                .ok_or_else(|| anyhow::anyhow!("{name} 必须是 1–65535 的回环测试端口"))?;
            Ok(port)
        })
        .transpose()
}

fn preview_cluster(
    mut lookup: impl FnMut(&str) -> anyhow::Result<Option<String>>,
) -> anyhow::Result<KafkaClusterConfig> {
    let broker = read_port(&mut lookup, BROKER_PORT)?.unwrap_or(19092);
    let mut cluster =
        KafkaClusterConfig::new("本机 Kafka 测试集群", vec![format!("127.0.0.1:{broker}")]);
    cluster.broker_metrics.endpoint = read_port(&mut lookup, METRICS_PORT)?
        .map(|port| format!("http://127.0.0.1:{port}/metrics"));
    cluster.schema_registry.endpoint =
        read_port(&mut lookup, REGISTRY_PORT)?.map(|port| format!("http://127.0.0.1:{port}"));
    cluster.connect.endpoint =
        read_port(&mut lookup, CONNECT_PORT)?.map(|port| format!("http://127.0.0.1:{port}"));
    cluster.ksqldb.endpoint =
        read_port(&mut lookup, KSQLDB_PORT)?.map(|port| format!("http://127.0.0.1:{port}"));

    match lookup(METRICS_AUTH)?.as_deref() {
        None => {}
        Some("fixture") if cluster.broker_metrics.endpoint.is_some() => {
            // These are the public, isolated JMX fixture credentials.
            cluster.broker_metrics.username = Some("operlith-metrics".into());
            cluster.broker_metrics.password = Some("operlith-metrics-test-password".into());
        }
        Some(_) => anyhow::bail!("{METRICS_AUTH} 仅允许已配置指标端口时显式使用 fixture"),
    }
    cluster.validate().map_err(anyhow::Error::msg)?;
    Ok(cluster)
}

#[cfg(test)]
mod tests {
    use super::*;
    use operlith_domain::entities::KafkaReadOnlyState;

    fn config(values: &[(&str, &str)]) -> anyhow::Result<KafkaClusterConfig> {
        preview_cluster(|name| {
            Ok(values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned()))
        })
    }

    #[test]
    fn default_preview_stays_read_only_without_auxiliary_endpoints() -> anyhow::Result<()> {
        let cluster = config(&[])?;
        assert_eq!(cluster.bootstrap_servers, ["127.0.0.1:19092"]);
        assert_eq!(cluster.read_only, KafkaReadOnlyState::ReadOnly);
        assert!(cluster.broker_metrics.endpoint.is_none());
        assert!(cluster.schema_registry.endpoint.is_none());
        assert!(cluster.connect.endpoint.is_none());
        assert!(cluster.ksqldb.endpoint.is_none());
        assert!(cluster.broker_metrics.password.is_none());
        Ok(())
    }

    #[test]
    fn explicit_fixture_ports_use_only_loopback_and_fixture_auth() -> anyhow::Result<()> {
        let cluster = config(&[
            (BROKER_PORT, "39092"),
            (METRICS_PORT, "19101"),
            (REGISTRY_PORT, "18081"),
            (CONNECT_PORT, "18083"),
            (KSQLDB_PORT, "18088"),
            (METRICS_AUTH, "fixture"),
        ])?;
        assert_eq!(cluster.bootstrap_servers, ["127.0.0.1:39092"]);
        assert_eq!(cluster.read_only, KafkaReadOnlyState::ReadOnly);
        assert_eq!(
            cluster.broker_metrics.endpoint.as_deref(),
            Some("http://127.0.0.1:19101/metrics")
        );
        assert_eq!(
            cluster.schema_registry.endpoint.as_deref(),
            Some("http://127.0.0.1:18081")
        );
        assert_eq!(
            cluster.connect.endpoint.as_deref(),
            Some("http://127.0.0.1:18083")
        );
        assert_eq!(
            cluster.ksqldb.endpoint.as_deref(),
            Some("http://127.0.0.1:18088")
        );
        assert_eq!(
            cluster.broker_metrics.username.as_deref(),
            Some("operlith-metrics")
        );
        assert!(cluster.broker_metrics.password.is_some());
        Ok(())
    }

    #[test]
    fn rejects_non_ports_and_auth_without_explicit_fixture() {
        for name in [
            BROKER_PORT,
            METRICS_PORT,
            REGISTRY_PORT,
            CONNECT_PORT,
            KSQLDB_PORT,
        ] {
            for value in [
                "",
                "0",
                "65536",
                "+80",
                "80 ",
                "external.example:80",
                "http://127.0.0.1:80",
            ] {
                assert!(config(&[(name, value)]).is_err());
            }
        }
        assert!(config(&[(METRICS_AUTH, "fixture")]).is_err());
        assert!(config(&[(METRICS_PORT, "19101"), (METRICS_AUTH, "other")]).is_err());
    }
}
