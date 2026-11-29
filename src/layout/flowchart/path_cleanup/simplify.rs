use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use super::append_path_segments;
use super::node_detours::flowchart_path_hits_non_endpoint_nodes;
use super::subgraph_detours::flowchart_path_foreign_subgraph_hit_count;
use crate::ir::Graph;
use crate::layout::NodeLayout;
use crate::layout::routing::{
    Segment, compress_path, edge_crossings_with_existing, path_bend_count, path_length,
};
use crate::layout::types::SubgraphLayout;

pub(in crate::layout) fn collapse_axis_aligned_flowchart_handoffs(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    routed_points: &mut [Vec<(f32, f32)>],
) {
    let mut pair_counts: HashMap<(String, String), usize> = HashMap::new();
    for edge in &graph.edges {
        *pair_counts
            .entry((edge.from.clone(), edge.to.clone()))
            .or_insert(0) += 1;
    }

    for (idx, points) in routed_points.iter_mut().enumerate() {
        if points.len() < 3 {
            continue;
        }
        let Some(edge) = graph.edges.get(idx) else {
            continue;
        };
        if edge.from == edge.to
            || edge.label.is_some()
            || edge.start_label.is_some()
            || edge.end_label.is_some()
            || pair_counts
                .get(&(edge.from.clone(), edge.to.clone()))
                .copied()
                .unwrap_or(0)
                > 1
        {
            continue;
        }
        let (Some(from), Some(to)) = (nodes.get(&edge.from), nodes.get(&edge.to)) else {
            continue;
        };
        if from.hidden
            || to.hidden
            || from.anchor_subgraph.is_some()
            || to.anchor_subgraph.is_some()
        {
            continue;
        }
        let from_center = (from.x + from.width / 2.0, from.y + from.height / 2.0);
        let to_center = (to.x + to.width / 2.0, to.y + to.height / 2.0);
        let candidate = if (from_center.0 - to_center.0).abs() <= 1.0 {
            let x = (from_center.0 + to_center.0) * 0.5;
            let from_y = if to_center.1 >= from_center.1 {
                from.y + from.height
            } else {
                from.y
            };
            let to_y = if to_center.1 >= from_center.1 {
                to.y
            } else {
                to.y + to.height
            };
            Some(vec![(x, from_y), (x, to_y)])
        } else if (from_center.1 - to_center.1).abs() <= 1.0 {
            let y = (from_center.1 + to_center.1) * 0.5;
            let from_x = if to_center.0 >= from_center.0 {
                from.x + from.width
            } else {
                from.x
            };
            let to_x = if to_center.0 >= from_center.0 {
                to.x
            } else {
                to.x + to.width
            };
            Some(vec![(from_x, y), (to_x, y)])
        } else {
            None
        };
        let Some(candidate) = candidate else {
            continue;
        };
        if path_length(&candidate) + 1.0 >= path_length(points) {
            continue;
        }
        if flowchart_path_hits_non_endpoint_nodes(&candidate, &edge.from, &edge.to, nodes) {
            continue;
        }
        let baseline_subgraph_hits =
            flowchart_path_foreign_subgraph_hit_count(points, &edge.from, &edge.to, subgraphs);
        let candidate_subgraph_hits =
            flowchart_path_foreign_subgraph_hit_count(&candidate, &edge.from, &edge.to, subgraphs);
        if candidate_subgraph_hits > baseline_subgraph_hits {
            continue;
        }
        *points = candidate;
    }
}

fn is_axis_aligned_segment(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 1e-3 || (a.1 - b.1).abs() <= 1e-3
}

pub(super) fn collapse_near_axis_aligned_path(points: &[(f32, f32)]) -> Option<Vec<(f32, f32)>> {
    if points.len() < 3 {
        return None;
    }

    let min_x = points.iter().map(|point| point.0).fold(f32::MAX, f32::min);
    let max_x = points.iter().map(|point| point.0).fold(f32::MIN, f32::max);
    let min_y = points.iter().map(|point| point.1).fold(f32::MAX, f32::min);
    let max_y = points.iter().map(|point| point.1).fold(f32::MIN, f32::max);
    let x_span = max_x - min_x;
    let y_span = max_y - min_y;
    let axis_epsilon = 1.0f32;
    let nearly_vertical = points
        .windows(2)
        .all(|segment| (segment[1].0 - segment[0].0).abs() <= axis_epsilon);
    let nearly_horizontal = points
        .windows(2)
        .all(|segment| (segment[1].1 - segment[0].1).abs() <= axis_epsilon);

    if x_span <= axis_epsilon && y_span > axis_epsilon && nearly_vertical {
        let x = (min_x + max_x) * 0.5;
        return Some(vec![(x, points[0].1), (x, points[points.len() - 1].1)]);
    }
    if y_span <= axis_epsilon && x_span > axis_epsilon && nearly_horizontal {
        let y = (min_y + max_y) * 0.5;
        return Some(vec![(points[0].0, y), (points[points.len() - 1].0, y)]);
    }

    None
}

pub(super) fn collapse_axis_aligned_runs(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if points.len() <= 2 {
        return points.to_vec();
    }

    let mut collapsed = Vec::with_capacity(points.len());
    let mut idx = 0usize;
    collapsed.push(points[0]);

    while idx + 1 < points.len() {
        let current = points[idx];
        let next = points[idx + 1];
        let same_x = (next.0 - current.0).abs() <= 1e-3;
        let same_y = (next.1 - current.1).abs() <= 1e-3;

        if !same_x && !same_y {
            if (next.0 - collapsed[collapsed.len() - 1].0).abs() > 1e-3
                || (next.1 - collapsed[collapsed.len() - 1].1).abs() > 1e-3
            {
                collapsed.push(next);
            }
            idx += 1;
            continue;
        }

        let mut end_idx = idx + 1;
        while end_idx + 1 < points.len() {
            let candidate = points[end_idx + 1];
            let continues_run = if same_x {
                (candidate.0 - current.0).abs() <= 1e-3
            } else {
                (candidate.1 - current.1).abs() <= 1e-3
            };
            if !continues_run {
                break;
            }
            end_idx += 1;
        }

        let terminal = points[end_idx];
        if (terminal.0 - collapsed[collapsed.len() - 1].0).abs() > 1e-3
            || (terminal.1 - collapsed[collapsed.len() - 1].1).abs() > 1e-3
        {
            collapsed.push(terminal);
        }
        idx = end_idx;
    }

    compress_path(&collapsed)
}

pub(in crate::layout) fn simplify_flowchart_axis_oscillations(
    routed_points: &mut [Vec<(f32, f32)>],
) {
    for path in routed_points.iter_mut() {
        let collapsed = collapse_axis_aligned_runs(path);
        *path = collapse_near_axis_aligned_path(&collapsed).unwrap_or(collapsed);
    }
}

fn detour_rectangle_simplification_candidates(points: &[(f32, f32)]) -> Vec<Vec<(f32, f32)>> {
    if points.len() != 6 {
        return Vec::new();
    }
    if !points
        .windows(2)
        .all(|segment| is_axis_aligned_segment(segment[0], segment[1]))
    {
        return Vec::new();
    }
    let vertical_first = (points[0].0 - points[1].0).abs() <= 1e-3;
    let vertical_pattern = [
        vertical_first,
        !vertical_first,
        vertical_first,
        !vertical_first,
        vertical_first,
    ];
    for (idx, segment) in points.windows(2).enumerate() {
        let is_vertical = (segment[0].0 - segment[1].0).abs() <= 1e-3;
        if is_vertical != vertical_pattern[idx] {
            return Vec::new();
        }
    }

    let mut candidates = Vec::new();
    if vertical_first {
        for &cross_y in &[points[1].1, points[3].1] {
            candidates.push(compress_path(&[
                points[0],
                (points[0].0, cross_y),
                (points[5].0, cross_y),
                points[5],
            ]));
        }
    } else {
        for &cross_x in &[points[1].0, points[3].0] {
            candidates.push(compress_path(&[
                points[0],
                (cross_x, points[0].1),
                (cross_x, points[5].1),
                points[5],
            ]));
        }
    }
    candidates
}

fn shoulder_simplification_candidates(points: &[(f32, f32)]) -> Vec<Vec<(f32, f32)>> {
    if points.len() != 6 {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    let vertical_pattern = points
        .windows(2)
        .map(|segment| (segment[0].0 - segment[1].0).abs() <= 1e-3)
        .collect::<Vec<_>>();
    if vertical_pattern == [true, false, true, false, true] {
        candidates.push(compress_path(&[
            points[0],
            points[1],
            points[2],
            (points[2].0, points[5].1),
            points[5],
        ]));
        candidates.push(compress_path(&[
            points[0],
            (points[0].0, points[3].1),
            points[3],
            points[4],
            points[5],
        ]));
    } else if vertical_pattern == [false, true, false, true, false] {
        candidates.push(compress_path(&[
            points[0],
            points[1],
            points[2],
            (points[5].0, points[2].1),
            points[5],
        ]));
        candidates.push(compress_path(&[
            points[0],
            (points[3].0, points[0].1),
            points[3],
            points[4],
            points[5],
        ]));
    }
    candidates
}

fn point_on_vertical_edge(point: (f32, f32), node: &NodeLayout) -> bool {
    let on_top = (point.1 - node.y).abs() <= 3.0;
    let on_bottom = (point.1 - (node.y + node.height)).abs() <= 3.0;
    (on_top || on_bottom) && point.0 >= node.x - 3.0 && point.0 <= node.x + node.width + 3.0
}

fn point_on_horizontal_edge(point: (f32, f32), node: &NodeLayout) -> bool {
    let on_left = (point.0 - node.x).abs() <= 3.0;
    let on_right = (point.0 - (node.x + node.width)).abs() <= 3.0;
    (on_left || on_right) && point.1 >= node.y - 3.0 && point.1 <= node.y + node.height + 3.0
}

fn spine_simplification_candidates(
    points: &[(f32, f32)],
    from: &NodeLayout,
    to: &NodeLayout,
) -> Vec<Vec<(f32, f32)>> {
    if points.len() < 4 {
        return Vec::new();
    }
    let from_center = (from.x + from.width * 0.5, from.y + from.height * 0.5);
    let to_center = (to.x + to.width * 0.5, to.y + to.height * 0.5);
    let dominant_vertical =
        (to_center.1 - from_center.1).abs() >= (to_center.0 - from_center.0).abs();
    let first_on_vertical = point_on_vertical_edge(points[0], from);
    let last_on_vertical = point_on_vertical_edge(points[points.len() - 1], to);
    let first_on_horizontal = point_on_horizontal_edge(points[0], from);
    let last_on_horizontal = point_on_horizontal_edge(points[points.len() - 1], to);
    let first_vertical = first_on_vertical || (!first_on_horizontal && dominant_vertical);
    let last_vertical = last_on_vertical || (!last_on_horizontal && dominant_vertical);
    let first_horizontal = first_on_horizontal || (!first_on_vertical && !dominant_vertical);
    let last_horizontal = last_on_horizontal || (!last_on_vertical && !dominant_vertical);
    let mut candidates = Vec::new();

    if first_vertical && last_vertical {
        let mut cross_levels: Vec<f32> = points[1..points.len() - 1].iter().map(|p| p.1).collect();
        cross_levels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        cross_levels.dedup_by(|a, b| (*a - *b).abs() <= 1e-3);
        for cross_y in cross_levels {
            candidates.push(compress_path(&[
                points[0],
                (points[0].0, cross_y),
                (points[points.len() - 1].0, cross_y),
                points[points.len() - 1],
            ]));
        }
    } else if first_horizontal && last_horizontal {
        let mut cross_levels: Vec<f32> = points[1..points.len() - 1].iter().map(|p| p.0).collect();
        cross_levels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        cross_levels.dedup_by(|a, b| (*a - *b).abs() <= 1e-3);
        for cross_x in cross_levels {
            candidates.push(compress_path(&[
                points[0],
                (cross_x, points[0].1),
                (cross_x, points[points.len() - 1].1),
                points[points.len() - 1],
            ]));
        }
    }

    candidates
}

pub(in crate::layout) fn simplify_flowchart_detour_rectangles(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    routed_points: &mut [Vec<(f32, f32)>],
) {
    if graph.edges.len() < 2 {
        return;
    }

    for idx in 0..routed_points.len() {
        let baseline = routed_points[idx].clone();
        let baseline_bends = path_bend_count(&baseline);
        if baseline_bends < 4 {
            continue;
        }

        let from_id = graph.edges[idx].from.as_str();
        let to_id = graph.edges[idx].to.as_str();
        let mut other_segments: Vec<Segment> = Vec::new();
        for (other_idx, path) in routed_points.iter().enumerate() {
            if other_idx == idx {
                continue;
            }
            append_path_segments(path, &mut other_segments);
        }
        let (baseline_cross, baseline_overlap) =
            edge_crossings_with_existing(&baseline, &other_segments);
        let baseline_len = path_length(&baseline);
        let mut best = baseline.clone();
        let mut best_bends = baseline_bends;
        let mut best_cross = baseline_cross;
        let mut best_overlap = baseline_overlap;
        let mut best_len = baseline_len;

        let Some(from) = nodes.get(from_id) else {
            continue;
        };
        let Some(to) = nodes.get(to_id) else {
            continue;
        };
        let mut candidates = detour_rectangle_simplification_candidates(&baseline);
        candidates.extend(shoulder_simplification_candidates(&baseline));
        candidates.extend(spine_simplification_candidates(&baseline, from, to));
        for candidate in candidates {
            if candidate.len() >= baseline.len() {
                continue;
            }
            if flowchart_path_hits_non_endpoint_nodes(&candidate, from_id, to_id, nodes) {
                continue;
            }
            let bends = path_bend_count(&candidate);
            if bends >= best_bends {
                continue;
            }
            let (crossings, overlap) = edge_crossings_with_existing(&candidate, &other_segments);
            let len = path_length(&candidate);
            let better = crossings < best_cross
                || (crossings == best_cross
                    && overlap <= best_overlap + 0.05
                    && bends < best_bends)
                || (crossings == best_cross
                    && (overlap - best_overlap).abs() <= 0.05
                    && bends == best_bends
                    && len + 1.0 < best_len);
            if better {
                best = candidate;
                best_bends = bends;
                best_cross = crossings;
                best_overlap = overlap;
                best_len = len;
            }
        }

        if best_bends < baseline_bends && best_cross <= baseline_cross {
            routed_points[idx] = best;
        }
    }
}
