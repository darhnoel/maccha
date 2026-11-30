use crate::ir::DiagramKind;
use crate::layout::geometry::{
    endpoint_side_for_point, node_center, path_bend_count, path_length,
    segment_hits_node_shape_interior, segment_intrudes_endpoint_rect, segments_intersect,
    segments_share_endpoint, source_exits_outward, target_enters_from_outside,
};
use crate::layout::{Layout, NodeLayout};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FlowchartQualityMetrics {
    pub edge_count: usize,
    pub bad_source_exits: usize,
    pub bad_target_entries: usize,
    pub endpoint_node_intrusions: usize,
    pub endpoint_node_reentries: usize,
    pub non_endpoint_node_hits: usize,
    pub crossings: usize,
    pub bends: usize,
    pub path_length: f32,
    pub center_manhattan: f32,
    pub path_to_center_manhattan_ratio: f32,
    pub quality_score: f32,
}

impl FlowchartQualityMetrics {
    /// Violations that should be treated as non-negotiable once repair/fallback
    /// stages are wired in. `endpoint_node_reentries` is exposed separately so
    /// existing dogleg debt can be tracked without breaking all fixtures at once.
    pub fn hard_violation_count(&self) -> usize {
        self.bad_source_exits
            + self.bad_target_entries
            + self.endpoint_node_intrusions
            + self.non_endpoint_node_hits
    }

    pub fn geometry_debt_count(&self) -> usize {
        self.hard_violation_count() + self.endpoint_node_reentries
    }
}

/// Compute a numeric quality report for flowcharts.
///
/// This is deliberately separate from `validate_layout_invariants`: validation is
/// a compatibility gate for today's renderer, while this score is the contract we
/// can ratchet down as route repair improves.
pub fn flowchart_quality_metrics(layout: &Layout) -> Option<FlowchartQualityMetrics> {
    if layout.kind != DiagramKind::Flowchart {
        return None;
    }

    let mut metrics = FlowchartQualityMetrics::default();
    metrics.edge_count = layout.edges.len();

    for edge in &layout.edges {
        if edge.points.len() < 2 {
            metrics.bad_source_exits += 1;
            metrics.bad_target_entries += 1;
            continue;
        }
        let Some(from) = layout.nodes.get(&edge.from) else {
            continue;
        };
        let Some(to) = layout.nodes.get(&edge.to) else {
            continue;
        };

        let start = edge.points[0];
        let end = edge.points[edge.points.len() - 1];
        let next = edge.points[1];
        let prev = edge.points[edge.points.len() - 2];
        let start_side = endpoint_side_for_point(from, start);
        let end_side = endpoint_side_for_point(to, end);

        if !source_exits_outward(start_side, start, next) {
            metrics.bad_source_exits += 1;
        }
        if !target_enters_from_outside(end_side, prev, end) {
            metrics.bad_target_entries += 1;
        }
        if segment_intrudes_endpoint_rect(start_side, next, start, from) {
            metrics.endpoint_node_intrusions += 1;
        }
        if segment_intrudes_endpoint_rect(end_side, prev, end, to) {
            metrics.endpoint_node_intrusions += 1;
        }
        metrics.endpoint_node_reentries += endpoint_reentry_count(&edge.points, from, true);
        if edge.to != edge.from {
            metrics.endpoint_node_reentries += endpoint_reentry_count(&edge.points, to, false);
        }

        for (node_id, node) in &layout.nodes {
            if node_id == &edge.from
                || node_id == &edge.to
                || node.hidden
                || node.anchor_subgraph.is_some()
            {
                continue;
            }
            if edge
                .points
                .windows(2)
                .any(|segment| segment_hits_node_shape_interior(segment[0], segment[1], node))
            {
                metrics.non_endpoint_node_hits += 1;
            }
        }

        metrics.bends += path_bend_count(&edge.points);
        metrics.path_length += path_length(&edge.points);
        let from_c = node_center(from);
        let to_c = node_center(to);
        metrics.center_manhattan += (to_c.0 - from_c.0).abs() + (to_c.1 - from_c.1).abs();
    }

    metrics.crossings = edge_crossing_count(layout);
    metrics.path_to_center_manhattan_ratio =
        metrics.path_length / metrics.center_manhattan.max(1.0);
    metrics.quality_score = flowchart_quality_score(&metrics);
    Some(metrics)
}

fn flowchart_quality_score(metrics: &FlowchartQualityMetrics) -> f32 {
    metrics.bad_source_exits as f32 * 10_000.0
        + metrics.bad_target_entries as f32 * 10_000.0
        + metrics.endpoint_node_intrusions as f32 * 8_000.0
        + metrics.non_endpoint_node_hits as f32 * 20_000.0
        + metrics.endpoint_node_reentries as f32 * 400.0
        + metrics.crossings as f32 * 120.0
        + metrics.bends as f32 * 3.0
        + metrics.path_to_center_manhattan_ratio * 40.0
}

fn endpoint_reentry_count(points: &[(f32, f32)], node: &NodeLayout, is_source: bool) -> usize {
    if points.len() < 3 {
        return 0;
    }
    let last_segment_idx = points.len().saturating_sub(2);
    points
        .windows(2)
        .enumerate()
        .filter(|(idx, segment)| {
            let allowed_endpoint_stub = if is_source {
                *idx == 0
            } else {
                *idx == last_segment_idx
            };
            !allowed_endpoint_stub && segment_hits_node_shape_interior(segment[0], segment[1], node)
        })
        .count()
}

fn edge_crossing_count(layout: &Layout) -> usize {
    let mut crossings = 0usize;
    for (left_idx, left) in layout.edges.iter().enumerate() {
        for right in layout.edges.iter().skip(left_idx + 1) {
            for left_seg in left.points.windows(2) {
                for right_seg in right.points.windows(2) {
                    if segments_share_endpoint(left_seg[0], left_seg[1], right_seg[0], right_seg[1])
                    {
                        continue;
                    }
                    if segments_intersect(left_seg[0], left_seg[1], right_seg[0], right_seg[1]) {
                        crossings += 1;
                    }
                }
            }
        }
    }
    crossings
}
