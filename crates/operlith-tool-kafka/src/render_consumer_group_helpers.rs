use super::*;

const MAX_VISIBLE_GROUP_ASSIGNMENTS: usize = 200;
const MAX_VISIBLE_OBSERVED_TOPICS: usize = 8;

/// Clamp a requested page to the loaded snapshot and bound rendered rows.
pub(super) fn consumer_offset_page(total: usize, requested: usize) -> (usize, usize, Range<usize>) {
    let pages = total.div_ceil(CONSUMER_GROUP_OFFSET_PAGE_SIZE);
    let page = requested.min(pages.saturating_sub(1));
    let start = page.saturating_mul(CONSUMER_GROUP_OFFSET_PAGE_SIZE);
    let end = start
        .saturating_add(CONSUMER_GROUP_OFFSET_PAGE_SIZE)
        .min(total);
    (page, pages, start..end)
}

/// A group snapshot contains assignments and offset records, not a complete
/// subscription declaration. Deduplicate both sources without claiming that
/// an offset from a formerly assigned Topic is a current subscription.
pub(super) fn observed_group_topics(
    group: &KafkaConsumerGroup,
) -> std::collections::BTreeSet<&str> {
    group
        .members
        .iter()
        .flat_map(|member| {
            member
                .assigned_partitions
                .iter()
                .map(|assignment| assignment.topic.as_str())
        })
        .chain(group.offsets.iter().map(|offset| offset.topic.as_str()))
        .collect()
}

pub(super) fn observed_group_topic_summary(group: &KafkaConsumerGroup) -> (usize, String) {
    let topics = observed_group_topics(group);
    let count = topics.len();
    let text = if count == 0 {
        "当前快照没有 Topic 记录".into()
    } else {
        let mut names = topics
            .into_iter()
            .take(MAX_VISIBLE_OBSERVED_TOPICS)
            .collect::<Vec<_>>()
            .join(", ");
        if count > MAX_VISIBLE_OBSERVED_TOPICS {
            names.push_str(&format!("（显示 {MAX_VISIBLE_OBSERVED_TOPICS} / {count}）"));
        }
        names
    };
    (count, text)
}

pub(super) fn matching_consumer_group_indices(
    groups: &[operlith_domain::entities::KafkaConsumerGroup],
    query: &str,
) -> Vec<usize> {
    groups
        .iter()
        .enumerate()
        .filter_map(|(index, group)| {
            (query.is_empty() || group.group_id.to_lowercase().contains(query)).then_some(index)
        })
        .collect()
}

pub(crate) fn group_metric(
    label: &'static str,
    value: &str,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w(px(110.0))
        .gap(px(3.0))
        .p(px(10.0))
        .border_1()
        .border_color(theme.border)
        .rounded(px(6.0))
        .bg(theme.secondary.opacity(0.45))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(div().min_w_0().text_sm().truncate().child(value.to_owned()))
}

pub(crate) fn consumer_member_row(
    member: &operlith_domain::entities::KafkaConsumerMember,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    let assignments = member
        .assigned_partitions
        .iter()
        .take(MAX_VISIBLE_GROUP_ASSIGNMENTS)
        .map(|assignment| format!("{}-{}", assignment.topic, assignment.partition))
        .collect::<Vec<_>>();
    let assignment_text = if assignments.is_empty() {
        "没有分配".to_owned()
    } else if assignments.len() < member.assigned_partitions.len() {
        format!(
            "{}（显示 {} / {}）",
            assignments.join(", "),
            assignments.len(),
            member.assigned_partitions.len()
        )
    } else {
        assignments.join(", ")
    };
    v_flex()
        .w_full()
        .gap(px(4.0))
        .px(px(12.0))
        .py(px(9.0))
        .border_b_1()
        .border_color(theme.border)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .truncate()
                        .child(member.client_id.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .min_w_0()
                        .max_w(px(180.0))
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(
                            member
                                .client_host
                                .clone()
                                .unwrap_or_else(|| "地址未知".into()),
                        ),
                ),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .text_xs()
                .text_color(theme.muted_foreground)
                .whitespace_normal()
                .child(format!("Member ID：{}", member.member_id)),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .w_full()
                .min_w_0()
                .whitespace_normal()
                .child(format!("分配：{assignment_text}")),
        )
}

pub(crate) fn consumer_offset_row(
    offset: &operlith_domain::entities::KafkaConsumerGroupOffset,
    theme: &gpui_kit::component::Theme,
    browse_action: Option<gpui_kit::AnyElement>,
) -> impl IntoElement {
    let lag_text = display_option_i64(offset.lag);
    let lag_color = match offset.lag {
        Some(0) => theme.success,
        Some(value) if value > 0 => theme.warning,
        Some(_) => theme.danger,
        None => theme.muted_foreground,
    };
    h_flex()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(8.0))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .truncate()
                .child(format!("{} / {}", offset.topic, offset.partition)),
        )
        .child(offset_value("已提交", offset.committed_offset, theme))
        .child(offset_value("末尾", offset.end_offset, theme))
        .child(
            div()
                .flex_none()
                .w(px(88.0))
                .text_right()
                .text_xs()
                .text_color(lag_color)
                .child(format!("Lag {lag_text}")),
        )
        .children(browse_action)
}

fn offset_value(
    label: &'static str,
    value: Option<i64>,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(96.0))
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(format!("{label} {}", display_option_i64(value)))
}

pub(crate) fn empty_group_message(
    message: &'static str,
    theme: &gpui_kit::component::Theme,
) -> impl IntoElement {
    div()
        .w_full()
        .px(px(12.0))
        .py(px(14.0))
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(message)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct LagSummary {
    pub(super) known: usize,
    pub(super) unknown: usize,
    pub(super) negative: usize,
    pub(super) total: i128,
}

/// Aggregate only non-negative reported Lag, not the size of the displayed subset.
pub(super) fn summarize_lag(
    offsets: &[operlith_domain::entities::KafkaConsumerGroupOffset],
) -> LagSummary {
    let mut summary = LagSummary::default();
    for offset in offsets {
        match offset.lag {
            Some(value) if value >= 0 => {
                summary.known += 1;
                summary.total += i128::from(value);
            }
            Some(_) => summary.negative += 1,
            None => summary.unknown += 1,
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_pages_cover_snapshot_without_skips_or_out_of_range_rows() {
        let size = CONSUMER_GROUP_OFFSET_PAGE_SIZE;
        assert_eq!(consumer_offset_page(0, usize::MAX), (0, 0, 0..0));
        assert_eq!(consumer_offset_page(size, 1), (0, 1, 0..size));
        let total = 501_usize;
        let pages = total.div_ceil(size);
        let indices: Vec<_> = (0..pages)
            .flat_map(|page| consumer_offset_page(total, page).2)
            .collect();
        assert_eq!(indices, (0..total).collect::<Vec<_>>());
        assert_eq!(
            consumer_offset_page(total, usize::MAX),
            (pages - 1, pages, (pages - 1) * size..total)
        );
    }

    #[test]
    fn observed_topics_deduplicate_assignments_and_offsets_without_inferring_subscriptions() {
        let mut group = KafkaConsumerGroup {
            group_id: "group".into(),
            state: None,
            protocol: None,
            members: Vec::new(),
            offsets: Vec::new(),
        };
        assert_eq!(observed_group_topics(&group).len(), 0);
        group
            .members
            .push(operlith_domain::entities::KafkaConsumerMember {
                member_id: "member".into(),
                client_id: "client".into(),
                client_host: None,
                assigned_partitions: ["assigned", "shared"]
                    .into_iter()
                    .map(
                        |topic| operlith_domain::entities::KafkaConsumerPartitionAssignment {
                            topic: topic.into(),
                            partition: 0,
                        },
                    )
                    .collect(),
            });
        group.offsets = ["shared", "offset-only"]
            .into_iter()
            .map(
                |topic| operlith_domain::entities::KafkaConsumerGroupOffset {
                    topic: topic.into(),
                    partition: 0,
                    committed_offset: Some(0),
                    end_offset: None,
                    lag: None,
                },
            )
            .collect();
        assert_eq!(
            observed_group_topics(&group)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["assigned", "offset-only", "shared"]
        );
        assert_eq!(
            observed_group_topic_summary(&group),
            (3, "assigned, offset-only, shared".into())
        );
        group.offsets.extend((0..8).map(|index| {
            operlith_domain::entities::KafkaConsumerGroupOffset {
                topic: format!("topic-{index}"),
                partition: 0,
                committed_offset: None,
                end_offset: None,
                lag: None,
            }
        }));
        let (count, summary) = observed_group_topic_summary(&group);
        assert_eq!(count, 11);
        assert!(summary.ends_with("（显示 8 / 11）"));
        assert!(!summary.contains("topic-7"));
    }

    #[test]
    fn lag_summary_separates_zero_unknown_negative_and_large_values() {
        let offsets = [Some(0), None, Some(-1), Some(i64::MAX), Some(i64::MAX)]
            .into_iter()
            .enumerate()
            .map(
                |(index, lag)| operlith_domain::entities::KafkaConsumerGroupOffset {
                    topic: format!("events-{index}"),
                    partition: 0,
                    committed_offset: None,
                    end_offset: None,
                    lag,
                },
            )
            .collect::<Vec<_>>();
        assert_eq!(
            summarize_lag(&offsets),
            LagSummary {
                known: 3,
                unknown: 1,
                negative: 1,
                total: i128::from(i64::MAX) * 2,
            }
        );
        assert_eq!(summarize_lag(&[]), LagSummary::default());
    }
}
