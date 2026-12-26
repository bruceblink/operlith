use super::*;
use chrono::Duration;
use operlith_domain::entities::KafkaMessageRecord;

pub(super) fn assert_time_range(
    driver: &RdkafkaDriver,
    config: &KafkaClusterConfig,
    first: &KafkaMessageRecord,
) {
    // Anchor the bounded query to an observed fixture timestamp, not the
    // wall clock: an otherwise healthy fixture may have been seeded long ago.
    let Some(timestamp) = first.timestamp else {
        panic!("the seeded fixture must carry a timestamp");
    };
    let start = timestamp - Duration::milliseconds(1);
    let end = timestamp + Duration::milliseconds(1);
    let time_scan =
        KafkaMessageQuery::by_time(FIXTURE_TOPIC, vec![first.partition], start, Some(end))
            .with_limits(10, 1024 * 1024, 30, 3);
    let time_page_result = smol::block_on(driver.read_messages(config, &time_scan));
    assert!(
        time_page_result.is_ok(),
        "the Docker fixture should be readable by time: {time_page_result:?}"
    );
    let Ok(time_page) = time_page_result else {
        return;
    };
    assert!((1..=10).contains(&time_page.records.len()));
    assert!(time_page.records.iter().all(|record| {
        record.partition == first.partition
            && record
                .timestamp
                .is_some_and(|time| time >= start && time <= end)
    }));
    assert!(
        time_page
            .records
            .iter()
            .any(|record| { record.partition == first.partition && record.offset == first.offset })
    );
}
