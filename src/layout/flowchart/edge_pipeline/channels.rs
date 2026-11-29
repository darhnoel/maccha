use super::ports::visible_node_bounds;
use super::{
    HUB_CHANNEL_MIN_DEGREE, HUB_CHANNEL_PAD_RATIO, MAX_RESERVED_ROUTING_CHANNELS,
    RANK_CHANNEL_MIN_GAP_RATIO,
};
use crate::config::LayoutConfig;
use crate::ir::{DiagramKind, Graph};
use crate::layout::NodeLayout;
use crate::layout::routing::{ReservedRoutingChannel, ReservedRoutingChannelAxis, is_horizontal};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

fn push_reserved_channel(
    channels: &mut Vec<ReservedRoutingChannel>,
    channel: ReservedRoutingChannel,
) {
    if !channel.coord.is_finite()
        || !channel.span_min.is_finite()
        || !channel.span_max.is_finite()
        || channel.span_max <= channel.span_min
    {
        return;
    }
    let duplicate = channels.iter().any(|existing| {
        existing.axis == channel.axis
            && (existing.coord - channel.coord).abs() <= 3.0
            && existing.span_min <= channel.span_max
            && channel.span_min <= existing.span_max
    });
    if !duplicate {
        channels.push(channel);
    }
}

pub(super) fn build_flowchart_reserved_channels(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) -> Vec<ReservedRoutingChannel> {
    if graph.kind != DiagramKind::Flowchart || nodes.len() < 4 {
        return Vec::new();
    }
    let Some(bounds) = visible_node_bounds(nodes) else {
        return Vec::new();
    };
    let horizontal = is_horizontal(graph.direction);
    let mut channels = Vec::new();
    let span_pad = (config.node_spacing * 0.9).max(24.0);
    let min_rank_gap = (config.node_spacing * RANK_CHANNEL_MIN_GAP_RATIO).max(18.0);

    let mut intervals: Vec<(f32, f32)> = nodes
        .values()
        .filter(|node| !node.hidden && node.anchor_subgraph.is_none())
        .map(|node| {
            if horizontal {
                (node.x, node.x + node.width)
            } else {
                (node.y, node.y + node.height)
            }
        })
        .collect();
    intervals.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    let mut prev_end: Option<f32> = None;
    for (start, end) in intervals {
        if let Some(prev) = prev_end {
            let gap = start - prev;
            if gap >= min_rank_gap {
                let coord = (start + prev) * 0.5;
                let (axis, span_min, span_max) = if horizontal {
                    (
                        ReservedRoutingChannelAxis::Vertical,
                        bounds.min_y - span_pad,
                        bounds.max_y + span_pad,
                    )
                } else {
                    (
                        ReservedRoutingChannelAxis::Horizontal,
                        bounds.min_x - span_pad,
                        bounds.max_x + span_pad,
                    )
                };
                push_reserved_channel(
                    &mut channels,
                    ReservedRoutingChannel {
                        axis,
                        coord,
                        span_min,
                        span_max,
                    },
                );
            }
            prev_end = Some(prev.max(end));
        } else {
            prev_end = Some(end);
        }
    }

    let mut degree_by_node: HashMap<&str, usize> = HashMap::new();
    for edge in &graph.edges {
        *degree_by_node.entry(edge.from.as_str()).or_insert(0) += 1;
        *degree_by_node.entry(edge.to.as_str()).or_insert(0) += 1;
    }
    let hub_pad = (config.node_spacing * HUB_CHANNEL_PAD_RATIO).max(24.0);
    let mut hubs: Vec<(&NodeLayout, usize)> = nodes
        .values()
        .filter(|node| !node.hidden && node.anchor_subgraph.is_none())
        .filter_map(|node| {
            let degree = degree_by_node.get(node.id.as_str()).copied().unwrap_or(0);
            (degree >= HUB_CHANNEL_MIN_DEGREE).then_some((node, degree))
        })
        .collect();
    hubs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));
    for (node, _degree) in hubs.into_iter().take(8) {
        let vertical_span_min = node.y - hub_pad;
        let vertical_span_max = node.y + node.height + hub_pad;
        let horizontal_span_min = node.x - hub_pad;
        let horizontal_span_max = node.x + node.width + hub_pad;
        for coord in [node.x - hub_pad, node.x + node.width + hub_pad] {
            push_reserved_channel(
                &mut channels,
                ReservedRoutingChannel {
                    axis: ReservedRoutingChannelAxis::Vertical,
                    coord,
                    span_min: vertical_span_min,
                    span_max: vertical_span_max,
                },
            );
        }
        for coord in [node.y - hub_pad, node.y + node.height + hub_pad] {
            push_reserved_channel(
                &mut channels,
                ReservedRoutingChannel {
                    axis: ReservedRoutingChannelAxis::Horizontal,
                    coord,
                    span_min: horizontal_span_min,
                    span_max: horizontal_span_max,
                },
            );
        }
        if channels.len() >= MAX_RESERVED_ROUTING_CHANNELS {
            channels.truncate(MAX_RESERVED_ROUTING_CHANNELS);
            break;
        }
    }

    channels.truncate(MAX_RESERVED_ROUTING_CHANNELS);
    channels
}
