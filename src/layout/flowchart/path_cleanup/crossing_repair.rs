use std::collections::{BTreeMap, HashSet};

use super::endpoint_reentry::{
    flowchart_endpoint_direction_violation_count, flowchart_endpoint_reentry_count,
};
use super::node_detours::{
    first_non_endpoint_node_hit, flowchart_path_hits_non_endpoint_nodes, node_detour_candidates,
};
use super::subgraph_detours::flowchart_path_foreign_subgraph_hit_count;
use super::{append_path_segments, bump_orthogonal_segment};
use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::NodeLayout;
use crate::layout::routing::{Segment, compress_path, edge_crossings_with_existing, path_length};
use crate::layout::types::SubgraphLayout;

/// The segments of every route except `repair_idx`, and that route's crossing
/// count against them. Both are pure functions of `routed_points`, so a
/// baseline stays valid until any route changes.
struct RepairBaseline {
    other_segments: Vec<Segment>,
    crossings: usize,
}

impl RepairBaseline {
    fn new(routed_points: &[Vec<(f32, f32)>], repair_idx: usize) -> Self {
        let mut other_segments = Vec::new();
        for (idx, points) in routed_points.iter().enumerate() {
            if idx != repair_idx {
                append_path_segments(points, &mut other_segments);
            }
        }
        let crossings = edge_crossings_with_existing(&routed_points[repair_idx], &other_segments).0;
        Self {
            other_segments,
            crossings,
        }
    }
}

/// A route's bounding box as `(min_x, min_y, max_x, max_y)`, built with
/// `f32::min`/`f32::max` so NaN coordinates are skipped.
type RouteBox = (f32, f32, f32, f32);

fn route_box(points: &[(f32, f32)]) -> RouteBox {
    points.iter().fold(
        (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ),
        |(min_x, min_y, max_x, max_y), &(x, y)| {
            (min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y))
        },
    )
}

/// Whether two route boxes are disjoint. `orthogonal_crossing` only returns a
/// point `(x, y)` whose coordinates are taken from the two segments and lie
/// strictly inside their ranges, so it lies in both (closed) boxes: disjoint
/// boxes can never produce one. A NaN coordinate never takes part in an
/// `orthogonal_crossing` result, and the boxes skip NaN.
fn route_boxes_disjoint(a: RouteBox, b: RouteBox) -> bool {
    a.2 < b.0 || b.2 < a.0 || a.3 < b.1 || b.3 < a.1
}

pub(in crate::layout) fn repair_flowchart_orthogonal_crossings(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    routed_points: &mut [Vec<(f32, f32)>],
    config: &LayoutConfig,
) {
    if graph.edges.len() < 2 {
        return;
    }
    let margin = (config.node_spacing * 0.24).clamp(10.0, 24.0);

    // Each accepted candidate strictly reduces this route's crossings against
    // the current set, so let the pass drain dense graphs instead of stopping
    // after an arbitrary four repairs. Keep a defensive cap for pathological
    // inputs while scaling the budget with the number of edges.
    let repair_budget = graph.edges.len().saturating_mul(2).clamp(4, 64);
    for _ in 0..repair_budget {
        if !repair_first_orthogonal_crossing(graph, nodes, subgraphs, routed_points, margin) {
            break;
        }
    }

    // Dense orthogonal layouts can reach a local minimum where removing one
    // specific pairwise crossing merely exchanges it for different crossings.
    // Make one deterministic pair-priority repair per edge. Prefer candidates
    // that do not increase the global count, but let a substantially longer
    // edge take a tightly bounded tradeoff to preserve a short interior edge.
    // Consider local notches before outer lanes to avoid graph-wide detours.
    let mut pair_priority_repaired = HashSet::new();
    // Baselines are cached per repair route and dropped whenever any route
    // changes, since every baseline reads every other route.
    let mut baselines: Vec<Option<RepairBaseline>> =
        (0..routed_points.len()).map(|_| None).collect();
    for fixed_idx in 0..routed_points.len() {
        for repair_idx in 0..routed_points.len() {
            if fixed_idx == repair_idx
                || pair_priority_repaired.contains(&repair_idx)
                || routed_points[repair_idx].len() < 4
            {
                continue;
            }
            if let Some(candidate) = pair_priority_crossing_candidate(
                graph,
                nodes,
                subgraphs,
                routed_points,
                fixed_idx,
                repair_idx,
                margin,
                &mut baselines[repair_idx],
            ) {
                routed_points[repair_idx] = candidate;
                pair_priority_repaired.insert(repair_idx);
                baselines.iter_mut().for_each(|baseline| *baseline = None);
            }
        }
    }
}

/// One rescan of the first repair loop: scans `(fixed, repair)` route pairs
/// in order and applies the first accepted notch candidate. Returns whether a
/// route changed. Nothing changes before the accepted candidate, so each
/// repair route's baseline and every route box hold for the whole rescan.
fn repair_first_orthogonal_crossing(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    routed_points: &mut [Vec<(f32, f32)>],
    margin: f32,
) -> bool {
    let boxes: Vec<RouteBox> = routed_points
        .iter()
        .map(|points| route_box(points))
        .collect();
    let mut baselines: Vec<Option<RepairBaseline>> =
        (0..routed_points.len()).map(|_| None).collect();
    for fixed_idx in 0..routed_points.len() {
        for repair_idx in 0..routed_points.len() {
            if fixed_idx == repair_idx || routed_points[repair_idx].len() < 2 {
                continue;
            }
            let Some(edge) = graph.edges.get(repair_idx) else {
                continue;
            };
            if edge.from == edge.to {
                continue;
            }
            if route_boxes_disjoint(boxes[fixed_idx], boxes[repair_idx]) {
                continue;
            }
            let baseline = baselines[repair_idx]
                .get_or_insert_with(|| RepairBaseline::new(routed_points, repair_idx));
            // `best_crossing_notch_candidate` returns `None` for every
            // fixed segment and crossing when the baseline has no crossings.
            if baseline.crossings == 0 {
                continue;
            }
            for fixed_segment in routed_points[fixed_idx].windows(2) {
                for seg_idx in 0..routed_points[repair_idx].len().saturating_sub(1) {
                    let a = routed_points[repair_idx][seg_idx];
                    let b = routed_points[repair_idx][seg_idx + 1];
                    let Some(crossing) =
                        orthogonal_crossing(a, b, fixed_segment[0], fixed_segment[1])
                    else {
                        continue;
                    };
                    if let Some(candidate) = best_crossing_notch_candidate(
                        graph,
                        nodes,
                        subgraphs,
                        routed_points,
                        repair_idx,
                        seg_idx,
                        crossing,
                        (fixed_segment[0], fixed_segment[1]),
                        margin,
                        baseline,
                    ) {
                        routed_points[repair_idx] = candidate;
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[cfg(test)]
pub(super) fn best_pair_priority_crossing_candidate(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    routed_points: &[Vec<(f32, f32)>],
    fixed_idx: usize,
    repair_idx: usize,
    margin: f32,
) -> Option<Vec<(f32, f32)>> {
    pair_priority_crossing_candidate(
        graph,
        nodes,
        subgraphs,
        routed_points,
        fixed_idx,
        repair_idx,
        margin,
        &mut None,
    )
}

/// The pair-priority candidate for `repair_idx` against `fixed_idx`. The
/// repair route's baseline is built on first use into `baseline`, which the
/// caller must clear whenever any route changes.
fn pair_priority_crossing_candidate(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    routed_points: &[Vec<(f32, f32)>],
    fixed_idx: usize,
    repair_idx: usize,
    margin: f32,
    baseline: &mut Option<RepairBaseline>,
) -> Option<Vec<(f32, f32)>> {
    const LONG_EDGE_RATIO: f32 = 1.5;
    const MAX_CROSSING_TRADEOFF: usize = 2;

    let edge = graph.edges.get(repair_idx)?;
    if edge.from == edge.to {
        return None;
    }
    let fixed_points = routed_points.get(fixed_idx)?;
    let repair_points = routed_points.get(repair_idx)?;
    let mut fixed_segments = Vec::new();
    append_path_segments(fixed_points, &mut fixed_segments);
    let baseline_pair_crossings = edge_crossings_with_existing(repair_points, &fixed_segments).0;
    if baseline_pair_crossings == 0 {
        return None;
    }

    let baseline = baseline.get_or_insert_with(|| RepairBaseline::new(routed_points, repair_idx));
    let other_segments = &baseline.other_segments;
    let baseline_crossings = baseline.crossings;
    let baseline_subgraph_hits =
        flowchart_path_foreign_subgraph_hit_count(repair_points, &edge.from, &edge.to, subgraphs);
    let baseline_len = path_length(repair_points);
    let fixed_len = path_length(fixed_points);
    let mut candidates = Vec::new();
    for fixed_segment in fixed_points.windows(2) {
        for (seg_idx, segment) in repair_points.windows(2).enumerate() {
            let Some(crossing) =
                orthogonal_crossing(segment[0], segment[1], fixed_segment[0], fixed_segment[1])
            else {
                continue;
            };
            candidates.extend(crossing_notch_candidates(
                repair_points,
                seg_idx,
                crossing,
                (fixed_segment[0], fixed_segment[1]),
                margin,
            ));
        }
    }
    candidates.extend(outer_crossing_detour_candidates(
        repair_points,
        nodes,
        margin,
    ));

    let mut best: Option<(usize, f32, Vec<(f32, f32)>)> = None;
    for raw_candidate in candidates {
        for candidate in crossing_candidate_clearance_variants(&raw_candidate, edge, nodes, margin)
        {
            if flowchart_endpoint_reentry_count(&candidate, edge, nodes) > 0
                || flowchart_endpoint_direction_violation_count(&candidate, edge, nodes) > 0
                || flowchart_path_foreign_subgraph_hit_count(
                    &candidate, &edge.from, &edge.to, subgraphs,
                ) > baseline_subgraph_hits
            {
                continue;
            }
            let candidate_len = path_length(&candidate);
            if candidate_len > baseline_len * 2.4 {
                continue;
            }
            let pair_crossings = edge_crossings_with_existing(&candidate, &fixed_segments).0;
            if pair_crossings >= baseline_pair_crossings {
                continue;
            }
            let candidate_crossings = edge_crossings_with_existing(&candidate, other_segments).0;
            let bounded_long_edge_tradeoff = baseline_len >= fixed_len * LONG_EDGE_RATIO
                && candidate_len <= baseline_len * LONG_EDGE_RATIO
                && candidate_crossings <= baseline_crossings.saturating_add(MAX_CROSSING_TRADEOFF);
            if candidate_crossings > baseline_crossings && !bounded_long_edge_tradeoff {
                continue;
            }
            let replace = best.as_ref().is_none_or(|(best_crossings, best_len, _)| {
                candidate_crossings < *best_crossings
                    || (candidate_crossings == *best_crossings && candidate_len < *best_len)
            });
            if replace {
                best = Some((candidate_crossings, candidate_len, candidate));
            }
        }
    }
    best.map(|(_, _, candidate)| candidate)
}

pub(super) fn orthogonal_crossing(
    a1: (f32, f32),
    a2: (f32, f32),
    b1: (f32, f32),
    b2: (f32, f32),
) -> Option<(f32, f32)> {
    const EPS: f32 = 1e-3;
    let a_vertical = (a1.0 - a2.0).abs() <= EPS;
    let a_horizontal = (a1.1 - a2.1).abs() <= EPS;
    let b_vertical = (b1.0 - b2.0).abs() <= EPS;
    let b_horizontal = (b1.1 - b2.1).abs() <= EPS;

    let strictly_between =
        |value: f32, p: f32, q: f32| value > p.min(q) + EPS && value < p.max(q) - EPS;

    if a_vertical && b_horizontal {
        let x = a1.0;
        let y = b1.1;
        if strictly_between(x, b1.0, b2.0) && strictly_between(y, a1.1, a2.1) {
            return Some((x, y));
        }
    } else if a_horizontal && b_vertical {
        let x = b1.0;
        let y = a1.1;
        if strictly_between(x, a1.0, a2.0) && strictly_between(y, b1.1, b2.1) {
            return Some((x, y));
        }
    }
    None
}

fn best_crossing_notch_candidate(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    routed_points: &[Vec<(f32, f32)>],
    repair_idx: usize,
    seg_idx: usize,
    crossing: (f32, f32),
    fixed_segment: Segment,
    margin: f32,
    baseline: &RepairBaseline,
) -> Option<Vec<(f32, f32)>> {
    let edge = graph.edges.get(repair_idx)?;
    let other_segments = &baseline.other_segments;
    let baseline_crossings = baseline.crossings;
    if baseline_crossings == 0 {
        return None;
    }

    let baseline_len = path_length(&routed_points[repair_idx]);
    let baseline_subgraph_hits = flowchart_path_foreign_subgraph_hit_count(
        &routed_points[repair_idx],
        &edge.from,
        &edge.to,
        subgraphs,
    );
    let mut best: Option<(usize, f32, Vec<(f32, f32)>)> = None;
    let mut candidates = crossing_notch_candidates(
        &routed_points[repair_idx],
        seg_idx,
        crossing,
        fixed_segment,
        margin,
    );
    candidates.extend(outer_crossing_detour_candidates(
        &routed_points[repair_idx],
        nodes,
        margin,
    ));
    for raw_candidate in candidates {
        for candidate in crossing_candidate_clearance_variants(&raw_candidate, edge, nodes, margin)
        {
            if flowchart_endpoint_reentry_count(&candidate, edge, nodes) > 0
                || flowchart_endpoint_direction_violation_count(&candidate, edge, nodes) > 0
                || flowchart_path_foreign_subgraph_hit_count(
                    &candidate, &edge.from, &edge.to, subgraphs,
                ) > baseline_subgraph_hits
            {
                continue;
            }
            let candidate_len = path_length(&candidate);
            if candidate_len > baseline_len * 2.4 {
                continue;
            }
            let candidate_crossings = edge_crossings_with_existing(&candidate, other_segments).0;
            if candidate_crossings >= baseline_crossings {
                continue;
            }
            let replace = best.as_ref().is_none_or(|(best_crossings, best_len, _)| {
                candidate_crossings < *best_crossings
                    || (candidate_crossings == *best_crossings && candidate_len < *best_len)
            });
            if replace {
                best = Some((candidate_crossings, candidate_len, candidate));
            }
        }
    }
    best.map(|(_, _, candidate)| candidate)
}

pub(super) fn crossing_candidate_clearance_variants(
    candidate: &[(f32, f32)],
    edge: &crate::ir::Edge,
    nodes: &BTreeMap<String, NodeLayout>,
    clearance: f32,
) -> Vec<Vec<(f32, f32)>> {
    let Some((first_seg_idx, last_seg_idx, obstacle)) =
        first_non_endpoint_node_hit(candidate, &edge.from, &edge.to, nodes)
    else {
        return vec![candidate.to_vec()];
    };

    let mut variants =
        node_detour_candidates(candidate, first_seg_idx, last_seg_idx, &obstacle, clearance);
    if first_seg_idx == last_seg_idx {
        let a = candidate[first_seg_idx];
        let b = candidate[first_seg_idx + 1];
        if (a.1 - b.1).abs() <= 1e-3 {
            for y in [
                obstacle.y - clearance,
                obstacle.y + obstacle.height + clearance,
            ] {
                if let Some(variant) = bump_orthogonal_segment(candidate, first_seg_idx, y - a.1) {
                    variants.push(variant);
                }
            }
        } else if (a.0 - b.0).abs() <= 1e-3 {
            for x in [
                obstacle.x - clearance,
                obstacle.x + obstacle.width + clearance,
            ] {
                if let Some(variant) = bump_orthogonal_segment(candidate, first_seg_idx, x - a.0) {
                    variants.push(variant);
                }
            }
        }
    }
    variants.retain(|variant| {
        !flowchart_path_hits_non_endpoint_nodes(variant, &edge.from, &edge.to, nodes)
    });
    variants
}

pub(super) fn crossing_notch_candidates(
    points: &[(f32, f32)],
    seg_idx: usize,
    crossing: (f32, f32),
    fixed_segment: Segment,
    margin: f32,
) -> Vec<Vec<(f32, f32)>> {
    if seg_idx + 1 >= points.len() {
        return Vec::new();
    }
    let a = points[seg_idx];
    let b = points[seg_idx + 1];
    let horizontal = (a.1 - b.1).abs() <= 1e-3;
    let vertical = (a.0 - b.0).abs() <= 1e-3;
    if !horizontal && !vertical {
        return Vec::new();
    }

    let mut out = Vec::new();
    if horizontal {
        let dir = if b.0 >= a.0 { 1.0 } else { -1.0 };
        let before = crossing.0 - dir * margin;
        let after = crossing.0 + dir * margin;
        let fixed_min_y = fixed_segment.0.1.min(fixed_segment.1.1);
        let fixed_max_y = fixed_segment.0.1.max(fixed_segment.1.1);
        if seg_idx > 0 {
            let prev = points[seg_idx - 1];
            let prev_is_vertical = (prev.0 - a.0).abs() <= 1e-3;
            let prev_lane_is_clear = prev.1 < fixed_min_y - 1e-3 || prev.1 > fixed_max_y + 1e-3;
            if prev_is_vertical && prev_lane_is_clear {
                let mut candidate = Vec::with_capacity(points.len());
                candidate.extend_from_slice(&points[..seg_idx]);
                candidate.push((b.0, prev.1));
                candidate.extend_from_slice(&points[(seg_idx + 1)..]);
                out.push(compress_path(&candidate));
            }
        }
        if seg_idx + 2 < points.len() {
            let next = points[seg_idx + 2];
            let next_is_vertical = (next.0 - b.0).abs() <= 1e-3;
            let next_lane_is_clear = next.1 < fixed_min_y - 1e-3 || next.1 > fixed_max_y + 1e-3;
            if next_is_vertical && next_lane_is_clear {
                let mut candidate = Vec::with_capacity(points.len());
                candidate.extend_from_slice(&points[..=seg_idx]);
                candidate.push((a.0, next.1));
                candidate.extend_from_slice(&points[(seg_idx + 2)..]);
                out.push(compress_path(&candidate));
            }
        }
        for detour_y in [fixed_min_y - 1.0, fixed_max_y + 1.0] {
            if let Some(candidate) = bump_orthogonal_segment(points, seg_idx, detour_y - a.1) {
                out.push(candidate);
            }
        }
        for detour_y in [fixed_min_y - margin, fixed_max_y + margin] {
            if let Some(candidate) = bump_orthogonal_segment(points, seg_idx, detour_y - a.1) {
                out.push(candidate);
            }
            let mut candidate = Vec::with_capacity(points.len() + 4);
            candidate.extend_from_slice(&points[..=seg_idx]);
            candidate.push((before, a.1));
            candidate.push((before, detour_y));
            candidate.push((after, detour_y));
            candidate.push((after, a.1));
            candidate.extend_from_slice(&points[(seg_idx + 1)..]);
            out.push(compress_path(&candidate));
        }
    } else if vertical {
        let dir = if b.1 >= a.1 { 1.0 } else { -1.0 };
        let before = crossing.1 - dir * margin;
        let after = crossing.1 + dir * margin;
        let fixed_min_x = fixed_segment.0.0.min(fixed_segment.1.0);
        let fixed_max_x = fixed_segment.0.0.max(fixed_segment.1.0);
        if seg_idx > 0 {
            let prev = points[seg_idx - 1];
            let prev_is_horizontal = (prev.1 - a.1).abs() <= 1e-3;
            let prev_lane_is_clear = prev.0 < fixed_min_x - 1e-3 || prev.0 > fixed_max_x + 1e-3;
            if prev_is_horizontal && prev_lane_is_clear {
                let mut candidate = Vec::with_capacity(points.len());
                candidate.extend_from_slice(&points[..seg_idx]);
                candidate.push((prev.0, b.1));
                candidate.extend_from_slice(&points[(seg_idx + 1)..]);
                out.push(compress_path(&candidate));
            }
        }
        if seg_idx + 2 < points.len() {
            let next = points[seg_idx + 2];
            let next_is_horizontal = (next.1 - b.1).abs() <= 1e-3;
            let next_lane_is_clear = next.0 < fixed_min_x - 1e-3 || next.0 > fixed_max_x + 1e-3;
            if next_is_horizontal && next_lane_is_clear {
                let mut candidate = Vec::with_capacity(points.len());
                candidate.extend_from_slice(&points[..=seg_idx]);
                candidate.push((next.0, a.1));
                candidate.extend_from_slice(&points[(seg_idx + 2)..]);
                out.push(compress_path(&candidate));
            }
        }
        for detour_x in [fixed_min_x - 1.0, fixed_max_x + 1.0] {
            if let Some(candidate) = bump_orthogonal_segment(points, seg_idx, detour_x - a.0) {
                out.push(candidate);
            }
        }
        for detour_x in [fixed_min_x - margin, fixed_max_x + margin] {
            if let Some(candidate) = bump_orthogonal_segment(points, seg_idx, detour_x - a.0) {
                out.push(candidate);
            }
            let mut candidate = Vec::with_capacity(points.len() + 4);
            candidate.extend_from_slice(&points[..=seg_idx]);
            candidate.push((a.0, before));
            candidate.push((detour_x, before));
            candidate.push((detour_x, after));
            candidate.push((a.0, after));
            candidate.extend_from_slice(&points[(seg_idx + 1)..]);
            out.push(compress_path(&candidate));
        }
    }
    out
}

pub(super) fn outer_crossing_detour_candidates(
    points: &[(f32, f32)],
    nodes: &BTreeMap<String, NodeLayout>,
    margin: f32,
) -> Vec<Vec<(f32, f32)>> {
    if points.len() < 4 {
        return Vec::new();
    }
    let visible = nodes
        .values()
        .filter(|node| !node.hidden && node.anchor_subgraph.is_none());
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for node in visible {
        min_x = min_x.min(node.x);
        max_x = max_x.max(node.x + node.width);
        min_y = min_y.min(node.y);
        max_y = max_y.max(node.y + node.height);
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return Vec::new();
    }

    let pad = margin.max(12.0) * 2.0;
    let first = points[0];
    let start_stub = points[1];
    let end_stub = points[points.len() - 2];
    let last = points[points.len() - 1];
    let top = min_y - pad;
    let bottom = max_y + pad;
    let left = min_x - pad;
    let right = max_x + pad;

    [
        vec![
            first,
            start_stub,
            (start_stub.0, top),
            (end_stub.0, top),
            end_stub,
            last,
        ],
        vec![
            first,
            start_stub,
            (start_stub.0, bottom),
            (end_stub.0, bottom),
            end_stub,
            last,
        ],
        vec![
            first,
            start_stub,
            (left, start_stub.1),
            (left, end_stub.1),
            end_stub,
            last,
        ],
        vec![
            first,
            start_stub,
            (right, start_stub.1),
            (right, end_stub.1),
            end_stub,
            last,
        ],
    ]
    .into_iter()
    .map(|candidate| compress_path(&candidate))
    .collect()
}
