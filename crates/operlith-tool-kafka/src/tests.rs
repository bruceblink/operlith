use std::{sync::Arc, time::Duration};

use super::metrics::metrics_result_matches;
use super::profile::request_matches;
use super::runtime_state::runtime_recovery_message;
use super::{
    KafkaSection, KafkaTool, KafkaView, bytes_to_base64, bytes_to_hex, format_message_json,
    parse_bootstrap_servers, parse_datetime_text, parse_partition_list,
};
use async_trait::async_trait;
use gpui_kit::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, point, px, size,
};
use operlith_app::KafkaService;
pub(super) use operlith_domain::entities::KafkaMessageRecord;
pub(super) use operlith_domain::entities::{
    KafkaAcl, KafkaBroker, KafkaClusterConfig, KafkaClusterId, KafkaClusterMetadata,
    KafkaConfigEntry, KafkaConfigResource, KafkaConfigResourceType, KafkaConfigSource,
    KafkaConsumerGroup, KafkaConsumerGroupOffset, KafkaConsumerMember,
    KafkaConsumerPartitionAssignment, KafkaMessagePage, KafkaMessageQuery, KafkaPartition,
    KafkaReadOnlyState, KafkaTopic,
};
use operlith_domain::error::{DomainError, KafkaError, KafkaErrorCategory, Result};
pub(super) use operlith_domain::traits::{KafkaAdminDriver, KafkaDriver, Tool};

#[path = "test_fixtures.rs"]
mod test_fixtures;
pub(super) use test_fixtures::{FakeKafkaAdminDriver, FakeKafkaDriver, FakeStorage};

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    assert!(
        cx.debug_bounds(selector).is_some(),
        "控件应参与布局: {selector}"
    );

    // 推进对话框进入动画并在同一帧完成鼠标按下/抬起，避免测试点击落在不同位置。
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let Some(bounds) = cx.debug_bounds(selector) else {
        return;
    };
    let center = point(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    );
    cx.simulate_mouse_move(center, None, Modifiers::default());
    let bounds = cx.debug_bounds(selector).unwrap_or(bounds);
    let center = point(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    );
    cx.simulate_mouse_down(center, gpui_kit::MouseButton::Left, Modifiers::default());
    let release_bounds = cx.debug_bounds(selector).unwrap_or(bounds);
    let release_center = point(
        release_bounds.origin.x + release_bounds.size.width / 2.0,
        release_bounds.origin.y + release_bounds.size.height / 2.0,
    );
    cx.simulate_mouse_up(
        release_center,
        gpui_kit::MouseButton::Left,
        Modifiers::default(),
    );
}

/// 推进确认框退出动画，确保后续点击和边界断言不命中保留的对话框层。
fn click_confirm_button_and_wait_for_exit(cx: &mut VisualTestContext, selector: &'static str) {
    click(cx, selector);
    cx.executor()
        .advance_clock(*gpui_kit::component::dialog::ANIMATION_DURATION + Duration::from_millis(1));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(cx.debug_bounds("operlith-confirm-ok").is_none());
}

fn assert_within_width(cx: &mut VisualTestContext, selector: &'static str, width: f32) {
    let bounds = cx.debug_bounds(selector);
    assert!(
        bounds
            .as_ref()
            .is_some_and(|bounds| bounds.origin.x + bounds.size.width <= px(width)),
        "{selector} 应参与布局且不应横向溢出窗口: {bounds:?}"
    );
}

#[test]
fn tool_metadata_exposes_kafka_entry() {
    let tool = KafkaTool::new();
    assert_eq!(tool.meta().id, "kafka");
    assert_eq!(tool.meta().name, "Kafka");
    assert_eq!(tool.meta().icon.as_deref(), Some("server"));
}

#[test]
fn bootstrap_input_accepts_common_separators_without_fake_values() {
    assert_eq!(
        parse_bootstrap_servers(" broker-a:9092,\nbroker-b:9092\r\n"),
        vec!["broker-a:9092", "broker-b:9092"]
    );
    assert!(parse_bootstrap_servers(" , \n ").is_empty());
}

#[test]
fn sections_prioritize_daily_kafka_resource_workflows() {
    let config = KafkaClusterConfig::new("Kafka", vec!["127.0.0.1:19092".into()]);
    let required = KafkaSection::REQUIRED.to_vec();
    assert_eq!(KafkaSection::Topics.tabs(Some(&config)), required);
    for (index, section) in required.iter().copied().enumerate() {
        assert_eq!(section.tabs(Some(&config)), required);
        assert_eq!(section.index_in(&required), index);
    }
}

#[test]
fn configured_optional_resources_extend_navigation() {
    let mut config = KafkaClusterConfig::new("Kafka", vec!["127.0.0.1:19092".into()]);
    config.schema_registry.endpoint = Some("http://127.0.0.1:8081".into());
    config.connect.endpoint = Some("http://127.0.0.1:8083".into());
    let tabs = KafkaSection::Topics.tabs(Some(&config));
    assert_eq!(
        tabs,
        vec![
            KafkaSection::Topics,
            KafkaSection::ConsumerGroups,
            KafkaSection::SchemaRegistry,
            KafkaSection::Connect,
        ]
    );
    assert_eq!(KafkaSection::SchemaRegistry.index_in(&tabs), 2);
    assert_eq!(KafkaSection::Connect.index_in(&tabs), 3);
}

#[test]
fn auxiliary_pages_are_contextual_and_retired_pages_have_no_navigation() {
    let required = KafkaSection::REQUIRED.to_vec();
    for section in [KafkaSection::Overview, KafkaSection::Config] {
        let tabs = section.tabs(None);
        assert_eq!(tabs[0], section);
        assert_eq!(tabs[1..], required);
        assert_eq!(section.index_in(&tabs), 0);
    }
    for section in [
        KafkaSection::Acls,
        KafkaSection::KsqlDb,
        KafkaSection::Messages,
        KafkaSection::TopicConfig,
    ] {
        assert_eq!(section.tabs(None), required);
        assert!(!section.tabs(None).contains(&section));
        assert_eq!(
            section.index_in(&required),
            KafkaSection::Topics.index_in(&required)
        );
    }
}

#[test]
fn unconfigured_optional_pages_stay_hidden() {
    let required = KafkaSection::REQUIRED.to_vec();
    for section in [KafkaSection::SchemaRegistry, KafkaSection::Connect] {
        let tabs = section.tabs(None);
        assert_eq!(tabs, required);
        assert!(!tabs.contains(&section));
        assert_eq!(section.index_in(&tabs), 0);
    }
}

#[test]
fn blank_optional_endpoints_stay_hidden() {
    let mut config = KafkaClusterConfig::new("Kafka", vec!["127.0.0.1:19092".into()]);
    config.schema_registry.endpoint = Some("  ".into());
    config.connect.endpoint = Some("\n".into());
    let required = KafkaSection::REQUIRED.to_vec();
    assert_eq!(KafkaSection::Topics.tabs(Some(&config)), required);
    assert!(!KafkaSection::SchemaRegistry.is_available_for(Some(&config)));
    assert!(!KafkaSection::Connect.is_available_for(Some(&config)));
}

#[test]
fn acl_constructor_uses_kafka_wildcard_host() {
    let acl = KafkaAcl::new(
        "User:app",
        operlith_domain::entities::KafkaAclResourceType::Topic,
        "events",
        operlith_domain::entities::KafkaAclPatternType::Literal,
        operlith_domain::entities::KafkaAclOperation::Read,
        operlith_domain::entities::KafkaAclPermission::Allow,
    );
    assert_eq!(acl.host, "*");
    assert!(acl.validate().is_ok());
}

#[test]
fn partition_input_accepts_multiple_values_and_rejects_duplicates() {
    assert_eq!(parse_partition_list("0, 2\n4"), Ok(vec![0, 2, 4]));
    assert!(parse_partition_list("0,0").is_err());
    assert!(parse_partition_list("-1").is_err());
    assert!(parse_partition_list(" ").is_err());
}

#[test]
fn message_formats_preserve_binary_values() {
    assert_eq!(bytes_to_hex(&[0, 15, 255]), "000fff");
    assert_eq!(bytes_to_base64(b"hello"), "aGVsbG8=");
    let record = KafkaMessageRecord {
        topic: "events".into(),
        partition: 1,
        offset: 2,
        timestamp: None,
        key: Some(vec![0xff]),
        value: Some(vec![0, 1, 2]),
        headers: vec![operlith_domain::entities::KafkaMessageHeader {
            key: "trace".into(),
            value: Some(vec![0xfe]),
        }],
    };
    let json = format_message_json(&record);
    assert!(json.contains("value_base64"));
    assert!(json.contains("AAEC"));
    assert!(json.contains("/w=="));
}

#[test]
fn datetime_parser_normalizes_rfc3339_to_utc() {
    let parsed = parse_datetime_text("2026-08-30T18:00:00+08:00", "时间");
    assert_eq!(
        parsed.map(|value| value.map(|value| value.to_rfc3339())),
        Ok(Some("2026-08-30T10:00:00+00:00".into()))
    );
    assert!(parse_datetime_text("not-a-time", "时间").is_err());
}

#[test]
fn async_request_results_require_current_generation_and_context() {
    let first_cluster = KafkaClusterId::new();
    let second_cluster = KafkaClusterId::new();

    assert!(request_matches(
        2,
        2,
        Some(&first_cluster),
        Some(&first_cluster)
    ));
    assert!(request_matches::<KafkaClusterId>(2, 2, None, None));
    assert!(!request_matches(
        2,
        1,
        Some(&first_cluster),
        Some(&first_cluster)
    ));
    assert!(!request_matches(
        2,
        2,
        Some(&second_cluster),
        Some(&first_cluster)
    ));
    assert!(!request_matches(2, 2, Some(&first_cluster), None));
}

#[test]
fn metrics_refresh_results_require_generation_and_cluster_context() {
    let first_cluster = KafkaClusterId::new();
    let second_cluster = KafkaClusterId::new();

    assert!(metrics_result_matches(
        4,
        4,
        Some(&first_cluster),
        Some(&first_cluster)
    ));
    assert!(!metrics_result_matches(
        4,
        3,
        Some(&first_cluster),
        Some(&first_cluster)
    ));
    assert!(!metrics_result_matches(
        4,
        4,
        Some(&second_cluster),
        Some(&first_cluster)
    ));
    assert!(!metrics_result_matches::<KafkaClusterId>(
        4,
        4,
        None,
        Some(&first_cluster)
    ));
}

#[test]
fn consumer_group_filter_keeps_source_indices_without_cloning_snapshots() {
    let groups = vec![
        KafkaConsumerGroup {
            group_id: "orders-worker".into(),
            state: None,
            protocol: None,
            members: Vec::new(),
            offsets: Vec::new(),
        },
        KafkaConsumerGroup {
            group_id: "Payments-Worker".into(),
            state: None,
            protocol: None,
            members: Vec::new(),
            offsets: Vec::new(),
        },
    ];

    assert_eq!(
        super::render_consumer_groups::matching_consumer_group_indices(&groups, "worker"),
        vec![0, 1]
    );
    assert_eq!(
        super::render_consumer_groups::matching_consumer_group_indices(&groups, "payments"),
        vec![1]
    );
    assert_eq!(
        super::render_consumer_groups::matching_consumer_group_indices(&groups, ""),
        vec![0, 1]
    );
}

#[test]
fn topic_filter_keeps_source_indices_for_bounded_page_rendering() {
    let topics = vec![
        KafkaTopic {
            name: "orders.events".into(),
            partitions: Vec::new(),
            internal: false,
        },
        KafkaTopic {
            name: "metrics".into(),
            partitions: Vec::new(),
            internal: false,
        },
        KafkaTopic {
            name: "orders.commands".into(),
            partitions: Vec::new(),
            internal: false,
        },
    ];

    assert_eq!(
        super::render_topics::matching_topic_indices(&topics, "orders"),
        vec![0, 2]
    );
    assert_eq!(
        super::render_topics::matching_topic_indices(&topics, ""),
        vec![0, 1, 2]
    );
}

#[test]
fn cluster_filter_keeps_source_indices_without_cloning_all_profiles() {
    let clusters = vec![
        KafkaClusterConfig::new("Orders", vec!["orders:9092".into()]),
        KafkaClusterConfig::new("Metrics", vec!["metrics:9092".into()]),
        KafkaClusterConfig::new("Orders backup", vec!["backup:9092".into()]),
    ];

    assert_eq!(
        super::render_sidebar::matching_cluster_indices(&clusters, "orders"),
        vec![0, 2]
    );
    assert_eq!(
        super::render_sidebar::matching_cluster_indices(&clusters, ""),
        vec![0, 1, 2]
    );
}

#[test]
fn runtime_recovery_message_only_marks_retryable_kafka_errors() {
    let network_error = DomainError::Kafka(
        KafkaError::new(
            KafkaErrorCategory::Network,
            "读取消息",
            "Kafka Broker 暂时不可达",
        )
        .retryable(true),
    );
    assert_eq!(
        runtime_recovery_message("读取消息", &network_error),
        Some("读取消息失败：Kafka Broker 暂时不可达；请检查 Kafka 连接后刷新元数据".into())
    );

    let permission_error = DomainError::Kafka(KafkaError::new(
        KafkaErrorCategory::PermissionDenied,
        "读取消息",
        "Kafka 拒绝读取请求",
    ));
    assert!(runtime_recovery_message("读取消息", &permission_error).is_none());
    assert!(runtime_recovery_message("读取消息", &DomainError::Storage("离线".into())).is_none());
}

#[path = "visual_acl_tests.rs"]
mod visual_acl_tests;
#[path = "visual_config_tests.rs"]
mod visual_config_tests;
#[path = "visual_connect_tests.rs"]
mod visual_connect_tests;
#[path = "visual_consumer_group_tests.rs"]
mod visual_consumer_group_tests;
#[path = "visual_ksqldb_tests.rs"]
mod visual_ksqldb_tests;
#[path = "visual_loading_tests.rs"]
mod visual_loading_tests;
#[path = "visual_message_tests.rs"]
mod visual_message_tests;
#[path = "visual_message_workspace_tests.rs"]
mod visual_message_workspace_tests;
#[path = "visual_metrics_tests.rs"]
mod visual_metrics_tests;
#[path = "visual_overview_tests.rs"]
mod visual_overview_tests;
#[path = "visual_profile_tests.rs"]
mod visual_profile_tests;
#[path = "visual_runtime_tests.rs"]
mod visual_runtime_tests;
#[path = "visual_schema_registry_tests.rs"]
mod visual_schema_registry_tests;
#[path = "visual_shell_tests.rs"]
mod visual_shell_tests;
#[path = "visual_tests.rs"]
mod visual_tests;
#[path = "visual_topic_tests.rs"]
mod visual_topic_tests;
#[path = "visual_workbench_tests.rs"]
mod visual_workbench_tests;
