use super::*;
use operlith_domain::entities::{
    KafkaConsumerGroup, KafkaConsumerGroupOffset, KafkaConsumerMember,
    KafkaConsumerPartitionAssignment, KafkaTopic, MAX_KAFKA_CONSUMER_GROUPS,
    MAX_KAFKA_GROUP_ASSIGNMENT_BYTES, MAX_KAFKA_GROUP_MEMBERS, MAX_KAFKA_GROUP_OFFSETS,
    MAX_KAFKA_GROUP_TOTAL_ASSIGNMENTS, MAX_KAFKA_GROUP_TOTAL_MEMBERS, MAX_KAFKA_PARTITIONS,
};
use rdkafka::topic_partition_list::{Offset, TopicPartitionList};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

impl RdkafkaTransport {
    /// 读取消费者组的每个高成本阶段都检查取消信号，及时释放临时客户端和快照。
    pub(super) fn list_consumer_groups_blocking_with_cancel(
        &self,
        config: &KafkaClusterConfig,
        cancelled: &AtomicBool,
    ) -> Result<Vec<KafkaConsumerGroup>> {
        Self::ensure_build_features(config)?;
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
        let topics = self.list_topics_blocking_with_cancel(config, cancelled)?;
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
        self.list_consumer_groups_with_topics_blocking_with_cancel(config, &topics, cancelled)
    }

    pub(super) fn list_consumer_groups_with_topics_blocking_with_cancel(
        &self,
        config: &KafkaClusterConfig,
        topics: &[KafkaTopic],
        cancelled: &AtomicBool,
    ) -> Result<Vec<KafkaConsumerGroup>> {
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
        let browser = self.create_consumer(config)?;
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
        let group_list = browser
            .fetch_group_list(None, self.request_timeout)
            .map_err(|error| errors::map_kafka_error(error, "读取 Kafka 消费者组"))?;
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
        if group_list.groups().len() > MAX_KAFKA_CONSUMER_GROUPS {
            return Err(DomainError::InvalidConfig(format!(
                "Kafka 消费者组数量超过 {MAX_KAFKA_CONSUMER_GROUPS} 个上限"
            )));
        }

        let mut partitions = TopicPartitionList::new();
        let mut high_watermarks = HashMap::new();
        for topic in topics {
            ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
            for partition in &topic.partitions {
                ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
                partitions.add_partition(&topic.name, partition.id);
                if partitions.count() > MAX_KAFKA_GROUP_OFFSETS {
                    return Err(DomainError::InvalidConfig(format!(
                        "Kafka 消费者组 Offset 查询范围超过 {MAX_KAFKA_GROUP_OFFSETS} 个上限"
                    )));
                }
                if let Some(high) = partition.high_watermark {
                    high_watermarks.insert((topic.name.as_str(), partition.id), high);
                }
            }
        }
        let mut groups = Vec::with_capacity(group_list.groups().len());
        let mut total_members = 0usize;
        let mut total_assignments = 0usize;
        let mut total_offsets = 0usize;
        for group in group_list.groups() {
            ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
            if group.members().len() > MAX_KAFKA_GROUP_MEMBERS {
                return Err(DomainError::InvalidConfig(format!(
                    "消费者组成员数量超过 {MAX_KAFKA_GROUP_MEMBERS} 个上限：{}",
                    group.name()
                )));
            }
            validate_group_member_budget(&mut total_members, group.members().len())?;
            let mut members = Vec::with_capacity(group.members().len());
            for member in group.members() {
                ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
                let assigned_partitions = member
                    .assignment()
                    .map(decode_member_assignment)
                    .unwrap_or_default();
                validate_group_assignment_budget(
                    &mut total_assignments,
                    assigned_partitions.len(),
                )?;
                members.push(KafkaConsumerMember {
                    member_id: member.id().to_owned(),
                    client_id: member.client_id().to_owned(),
                    client_host: (!member.client_host().is_empty())
                        .then(|| member.client_host().to_owned()),
                    assigned_partitions,
                });
            }
            let offsets = fetch_group_offsets(
                self,
                config,
                group.name(),
                &partitions,
                &high_watermarks,
                cancelled,
            )?;
            total_offsets = total_offsets.saturating_add(offsets.len());
            if total_offsets > MAX_KAFKA_GROUP_OFFSETS {
                return Err(DomainError::InvalidConfig(format!(
                    "消费者组 Offset 快照超过 {MAX_KAFKA_GROUP_OFFSETS} 个上限"
                )));
            }
            groups.push(KafkaConsumerGroup {
                group_id: group.name().to_owned(),
                state: (!group.state().is_empty()).then(|| group.state().to_owned()),
                protocol: (!group.protocol().is_empty()).then(|| group.protocol().to_owned()),
                members,
                offsets,
            });
        }
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组")?;
        groups.sort_by(|left, right| left.group_id.cmp(&right.group_id));
        Ok(groups)
    }

    pub(super) fn create_group_consumer(
        &self,
        config: &KafkaClusterConfig,
        group_id: &str,
    ) -> Result<BaseConsumer> {
        Self::ensure_build_features(config)?;
        let mut client_config = config::build_client_config(config, self.request_timeout)?;
        client_config.set("group.id", group_id);
        client_config
            .create()
            .map_err(|error| errors::map_kafka_error(error, "创建 Kafka Offset 查询客户端"))
    }
}

pub(super) fn validate_group_member_budget(total: &mut usize, count: usize) -> Result<()> {
    let next_total = total
        .checked_add(count)
        .ok_or_else(|| DomainError::InvalidConfig("消费者组成员总数量超出可计算范围".into()))?;
    if next_total > MAX_KAFKA_GROUP_TOTAL_MEMBERS {
        return Err(DomainError::InvalidConfig(format!(
            "消费者组成员总数量超过 {MAX_KAFKA_GROUP_TOTAL_MEMBERS} 个上限"
        )));
    }
    *total = next_total;
    Ok(())
}

pub(super) fn validate_group_assignment_budget(total: &mut usize, count: usize) -> Result<()> {
    let next_total = total
        .checked_add(count)
        .ok_or_else(|| DomainError::InvalidConfig("消费者组分配总数量超出可计算范围".into()))?;
    if next_total > MAX_KAFKA_GROUP_TOTAL_ASSIGNMENTS {
        return Err(DomainError::InvalidConfig(format!(
            "消费者组分配总数量超过 {MAX_KAFKA_GROUP_TOTAL_ASSIGNMENTS} 个上限"
        )));
    }
    *total = next_total;
    Ok(())
}

fn fetch_group_offsets(
    driver: &RdkafkaTransport,
    config: &KafkaClusterConfig,
    group_id: &str,
    partitions: &TopicPartitionList,
    high_watermarks: &HashMap<(&str, i32), i64>,
    cancelled: &AtomicBool,
) -> Result<Vec<KafkaConsumerGroupOffset>> {
    ensure_not_cancelled(cancelled, "读取 Kafka 消费者组 Offset")?;
    if partitions.count() == 0 {
        return Ok(Vec::new());
    }
    let consumer = driver.create_group_consumer(config, group_id)?;
    ensure_not_cancelled(cancelled, "读取 Kafka 消费者组 Offset")?;
    let committed = consumer
        .committed_offsets(partitions.clone(), driver.request_timeout)
        .map_err(|error| errors::map_kafka_error(error, "读取 Kafka 消费者组 Offset"))?;
    ensure_not_cancelled(cancelled, "读取 Kafka 消费者组 Offset")?;
    let mut offsets = Vec::new();
    for element in committed.elements() {
        ensure_not_cancelled(cancelled, "读取 Kafka 消费者组 Offset")?;
        element
            .error()
            .map_err(|error| errors::map_kafka_error(error, "读取 Kafka 消费者组 Offset"))?;
        let Offset::Offset(committed_offset) = element.offset() else {
            continue;
        };
        if committed_offset < 0 {
            continue;
        }
        let topic = element.topic();
        let key = (topic.to_owned(), element.partition());
        let end_offset = high_watermarks
            .get(&(topic, key.1))
            .copied()
            .filter(|end| *end >= committed_offset);
        let lag = end_offset.map(|end| end.saturating_sub(committed_offset));
        offsets.push(KafkaConsumerGroupOffset {
            topic: key.0,
            partition: key.1,
            committed_offset: Some(committed_offset),
            end_offset,
            lag,
        });
        if offsets.len() > MAX_KAFKA_GROUP_OFFSETS {
            return Err(DomainError::InvalidConfig(format!(
                "消费者组 Offset 数量超过 {MAX_KAFKA_GROUP_OFFSETS} 个上限：{group_id}"
            )));
        }
    }
    offsets.sort_by(|left, right| {
        left.topic
            .cmp(&right.topic)
            .then(left.partition.cmp(&right.partition))
    });
    ensure_not_cancelled(cancelled, "读取 Kafka 消费者组 Offset")?;
    Ok(offsets)
}

/// 解码 Kafka ConsumerProtocolAssignment；损坏或超限的协议数据会安全地显示为空分配。
pub(super) fn decode_member_assignment(bytes: &[u8]) -> Vec<KafkaConsumerPartitionAssignment> {
    if bytes.len() > MAX_KAFKA_GROUP_ASSIGNMENT_BYTES {
        return Vec::new();
    }
    let mut reader = AssignmentReader { bytes, position: 0 };
    let Some(_version) = reader.read_i16() else {
        return Vec::new();
    };
    let Some(topic_count) = reader.read_i32() else {
        return Vec::new();
    };
    if topic_count < 0 || usize::try_from(topic_count).unwrap_or(usize::MAX) > MAX_KAFKA_PARTITIONS
    {
        return Vec::new();
    }
    let mut assignments = Vec::new();
    for _ in 0..topic_count {
        let Some(topic) = reader.read_string() else {
            return Vec::new();
        };
        let Some(partition_count) = reader.read_i32() else {
            return Vec::new();
        };
        if partition_count < 0
            || usize::try_from(partition_count).unwrap_or(usize::MAX) > MAX_KAFKA_PARTITIONS
        {
            return Vec::new();
        }
        for _ in 0..partition_count {
            let Some(partition) = reader.read_i32() else {
                return Vec::new();
            };
            if partition < 0 || assignments.len() >= MAX_KAFKA_PARTITIONS {
                return Vec::new();
            }
            assignments.push(KafkaConsumerPartitionAssignment {
                topic: topic.clone(),
                partition,
            });
        }
    }
    let Some(user_data_length) = reader.read_i32() else {
        return Vec::new();
    };
    if user_data_length < -1 {
        return Vec::new();
    }
    if user_data_length >= 0
        && !reader.skip(usize::try_from(user_data_length).unwrap_or(usize::MAX))
    {
        return Vec::new();
    }
    if reader.remaining() != 0 {
        return Vec::new();
    }
    assignments
}

struct AssignmentReader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl AssignmentReader<'_> {
    fn read_i16(&mut self) -> Option<i16> {
        let bytes = self.read_exact(2)?;
        Some(i16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let bytes = self.read_exact(4)?;
        Some(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_string(&mut self) -> Option<String> {
        let length = self.read_i16()?;
        if length <= 0 {
            return None;
        }
        let bytes = self.read_exact(usize::try_from(length).ok()?)?;
        String::from_utf8(bytes.to_vec()).ok()
    }

    fn read_exact(&mut self, length: usize) -> Option<&[u8]> {
        let end = self.position.checked_add(length)?;
        let bytes = self.bytes.get(self.position..end)?;
        self.position = end;
        Some(bytes)
    }

    fn skip(&mut self, length: usize) -> bool {
        self.read_exact(length).is_some()
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.position)
    }
}
