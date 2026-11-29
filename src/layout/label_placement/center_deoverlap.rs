use super::anchors::{
    edge_label_anchor, edge_label_anchor_at_fraction, edge_label_anchor_from_point,
    edge_segment_anchors, edge_terminal_segment_anchors, push_anchor_unique,
};
use super::center_assignment::apply_flowchart_component_assignment;
use super::center_pose::{
    edge_relative_pose, flowchart_center_label_obstacle_rect, flowchart_center_label_rect,
    flowchart_center_label_refine_cost, flowchart_pose_center_hard_max, push_center_unique,
};
use super::geom::{
    build_edge_obstacles, build_label_obstacles, build_node_text_obstacles,
    clamp_label_center_to_bounds, inflate_rect, overlap_area, point_polyline_distance,
    polyline_rect_distance,
};
use super::penalties::candidate_better;
use super::{
    CenterLabelOverlapScore, FLOWCHART_LABEL_CLEARANCE_PAD, FLOWCHART_OWN_EDGE_HARD_MAX_GAP,
    FlowchartCenterLabelEntry, LABEL_ANCHOR_FRACTIONS, LABEL_EXTRA_SEGMENT_ANCHORS,
    LABEL_OVERLAP_WIDE_THRESHOLD, ObstacleGrid, Rect, flowchart_own_gap_allowed,
};
use crate::ir::DiagramKind;
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout};
use crate::theme::Theme;
use std::collections::{BTreeMap, HashSet};

pub(super) fn deoverlap_flowchart_center_labels(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    bounds: Option<(f32, f32)>,
    theme: &Theme,
    label_pad_x: f32,
    label_pad_y: f32,
    locked_indices: &HashSet<usize>,
) {
    let step_normal_pad = (theme.font_size * 0.25).max(label_pad_y);
    let step_tangent_pad = (theme.font_size * 0.35).max(label_pad_x);
    let mut entries: Vec<FlowchartCenterLabelEntry> = Vec::new();
    for (idx, edge) in edges.iter().enumerate() {
        if locked_indices.contains(&idx) {
            continue;
        }
        let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        let current_center = if let Some(bound) = bounds {
            clamp_label_center_to_bounds(
                anchor,
                label.width,
                label.height,
                label_pad_x,
                label_pad_y,
                bound,
            )
        } else {
            anchor
        };
        let initial_center = edge_label_anchor_from_point(edge, current_center)
            .map(|(x, y, _, _)| (x, y))
            .unwrap_or_else(|| {
                let (x, y, _, _) = edge_label_anchor(edge);
                (x, y)
            });
        let (initial_s_norm, initial_d_signed) =
            edge_relative_pose(&edge.points, initial_center).unwrap_or((0.5, 0.0));
        let candidates = flowchart_center_label_candidates(
            edge,
            current_center,
            label.width,
            label.height,
            label_pad_x,
            label_pad_y,
            step_normal_pad,
            step_tangent_pad,
            bounds,
        );
        entries.push(FlowchartCenterLabelEntry {
            edge_idx: idx,
            label_w: label.width,
            label_h: label.height,
            initial_center,
            initial_s_norm,
            initial_d_signed,
            current_center,
            edge_points: edge.points.clone(),
            candidates,
        });
    }
    if entries.len() < 2 {
        return;
    }

    let node_obstacle_pad =
        (theme.font_size * 0.55).max(label_pad_x.max(label_pad_y + FLOWCHART_LABEL_CLEARANCE_PAD));
    let subgraph_label_pad = (theme.font_size * 0.35).max(3.0);
    let mut fixed_obstacles = build_label_obstacles(
        nodes,
        subgraphs,
        DiagramKind::Flowchart,
        theme,
        node_obstacle_pad,
        subgraph_label_pad,
    );
    fixed_obstacles.extend(build_node_text_obstacles(
        nodes,
        (theme.font_size * 0.2).max(2.0),
    ));
    for (idx, edge) in edges.iter().enumerate() {
        if !locked_indices.contains(&idx) {
            continue;
        }
        let (Some(label), Some(center)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        let rect = (
            center.0 - label.width / 2.0 - label_pad_x,
            center.1 - label.height / 2.0 - label_pad_y,
            label.width + 2.0 * label_pad_x,
            label.height + 2.0 * label_pad_y,
        );
        fixed_obstacles.push(inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD));
    }
    let edge_obstacle_pad = (theme.font_size * 0.35).max(label_pad_y);
    let edge_obstacles = build_edge_obstacles(edges, edge_obstacle_pad);
    let edge_obs_rects: Vec<Rect> = edge_obstacles.iter().map(|(_, r)| *r).collect();
    let edge_grid = ObstacleGrid::new(48.0, &edge_obs_rects);

    // Deterministic global assignment pass: solve per conflict component so
    // labels stay close to owning paths while honoring non-overlap constraints.
    apply_flowchart_component_assignment(
        &mut entries,
        label_pad_x,
        label_pad_y,
        &fixed_obstacles,
        &edge_obstacles,
        &edge_grid,
    );

    // Iterative global refinement: resolve the most conflicted labels first and
    // re-score against all other current placements.
    for _ in 0..10 {
        let current_rects: Vec<Rect> = entries
            .iter()
            .map(|entry| {
                flowchart_center_label_obstacle_rect(
                    entry.current_center,
                    entry.label_w,
                    entry.label_h,
                    label_pad_x,
                    label_pad_y,
                )
            })
            .collect();
        let mut conflict_order: Vec<(f32, usize)> = Vec::new();
        for (i, rect) in current_rects.iter().enumerate() {
            let mut conflict_score = 0.0;
            for (j, other) in current_rects.iter().enumerate() {
                if i == j {
                    continue;
                }
                let ov = overlap_area(rect, other);
                if ov > 0.0 {
                    conflict_score += ov + 1.0;
                }
            }
            for obstacle in &fixed_obstacles {
                let ov = overlap_area(rect, obstacle);
                if ov > 0.0 {
                    conflict_score += ov * 1.6 + 1.0;
                }
            }
            if conflict_score > 0.0 {
                conflict_order.push((conflict_score, i));
            }
        }
        if conflict_order.is_empty() {
            break;
        }
        conflict_order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut moved = false;
        for (_, entry_idx) in conflict_order {
            let entry_snapshot = entries[entry_idx].clone();
            let others: Vec<Rect> = entries
                .iter()
                .enumerate()
                .filter_map(|(i, entry)| {
                    if i == entry_idx {
                        None
                    } else {
                        Some(flowchart_center_label_obstacle_rect(
                            entry.current_center,
                            entry.label_w,
                            entry.label_h,
                            label_pad_x,
                            label_pad_y,
                        ))
                    }
                })
                .collect();
            let mut best_center = entry_snapshot.current_center;
            let mut best_cost = flowchart_center_label_refine_cost(
                &entry_snapshot,
                entry_snapshot.current_center,
                label_pad_x,
                label_pad_y,
                &others,
                &fixed_obstacles,
                &edge_obstacles,
                &edge_grid,
            );
            let mut evaluate = |enforce_gap_limit: bool, enforce_center_band: bool| -> bool {
                let mut considered = false;
                for candidate in entry_snapshot.candidates.iter().copied() {
                    if (candidate.0 - entry_snapshot.current_center.0).abs() <= 0.2
                        && (candidate.1 - entry_snapshot.current_center.1).abs() <= 0.2
                    {
                        continue;
                    }
                    if enforce_center_band {
                        let center_dist =
                            point_polyline_distance(candidate, &entry_snapshot.edge_points);
                        let center_hard_max = flowchart_pose_center_hard_max(
                            &entry_snapshot.edge_points,
                            candidate,
                            entry_snapshot.label_w,
                            entry_snapshot.label_h,
                            label_pad_x,
                            label_pad_y,
                        );
                        if center_dist.is_finite() && center_dist > center_hard_max {
                            continue;
                        }
                    }
                    if enforce_gap_limit {
                        let rect = flowchart_center_label_rect(
                            candidate,
                            entry_snapshot.label_w,
                            entry_snapshot.label_h,
                            label_pad_x,
                            label_pad_y,
                        );
                        let own_gap = polyline_rect_distance(&entry_snapshot.edge_points, &rect);
                        if !flowchart_own_gap_allowed(own_gap, FLOWCHART_OWN_EDGE_HARD_MAX_GAP) {
                            continue;
                        }
                    }
                    considered = true;
                    let cost = flowchart_center_label_refine_cost(
                        &entry_snapshot,
                        candidate,
                        label_pad_x,
                        label_pad_y,
                        &others,
                        &fixed_obstacles,
                        &edge_obstacles,
                        &edge_grid,
                    );
                    if candidate_better(cost, best_cost) {
                        best_cost = cost;
                        best_center = candidate;
                    }
                }
                considered
            };
            let considered_strict = evaluate(true, true);
            if !considered_strict {
                let considered_center_relaxed = evaluate(true, false);
                if !considered_center_relaxed {
                    let _ = evaluate(false, false);
                }
            }
            if (best_center.0 - entries[entry_idx].current_center.0).abs() > 0.2
                || (best_center.1 - entries[entry_idx].current_center.1).abs() > 0.2
            {
                entries[entry_idx].current_center = best_center;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }

    // If overlaps still remain, force-separate conflicted pairs by selecting a
    // non-overlapping candidate for one side of the pair.
    let residual_overlap = flowchart_entry_label_overlap_score(&entries, label_pad_x, label_pad_y);
    let use_pair_separation_candidates = entries
        .iter()
        .filter(|entry| {
            let (span_x, span_y) = flowchart_path_span(&entry.edge_points);
            span_x >= span_y
        })
        .count()
        * 2
        >= entries.len()
        && residual_overlap.count > 0
        && residual_overlap.total >= 10.0;
    for _ in 0..6 {
        let current_rects: Vec<Rect> = entries
            .iter()
            .map(|entry| {
                flowchart_center_label_obstacle_rect(
                    entry.current_center,
                    entry.label_w,
                    entry.label_h,
                    label_pad_x,
                    label_pad_y,
                )
            })
            .collect();
        let mut adjusted = false;
        'pair_search: for i in 0..entries.len() {
            for j in (i + 1)..entries.len() {
                if overlap_area(&current_rects[i], &current_rects[j])
                    <= LABEL_OVERLAP_WIDE_THRESHOLD
                {
                    continue;
                }
                for &move_idx in &[i, j] {
                    let entry_snapshot = entries[move_idx].clone();
                    let blocking_rect = current_rects[if move_idx == i { j } else { i }];
                    let mut candidate_centers = entry_snapshot.candidates.clone();
                    if use_pair_separation_candidates {
                        for center in flowchart_pair_separation_candidates(
                            &entry_snapshot,
                            blocking_rect,
                            label_pad_x,
                            label_pad_y,
                            bounds,
                        ) {
                            push_center_unique(&mut candidate_centers, center);
                        }
                    }
                    let others: Vec<Rect> = current_rects
                        .iter()
                        .enumerate()
                        .filter_map(|(k, rect)| if k == move_idx { None } else { Some(*rect) })
                        .collect();
                    let mut best_center: Option<(f32, f32)> = None;
                    let mut best_cost = (f32::INFINITY, f32::INFINITY);
                    let rect_area = (entry_snapshot.label_w * entry_snapshot.label_h).max(1.0);
                    let mut evaluate = |enforce_gap_limit: bool,
                                        enforce_no_overlap: bool,
                                        enforce_center_band: bool|
                     -> bool {
                        let mut considered = false;
                        for candidate in candidate_centers.iter().copied() {
                            if enforce_center_band {
                                let center_dist =
                                    point_polyline_distance(candidate, &entry_snapshot.edge_points);
                                let center_hard_max = flowchart_pose_center_hard_max(
                                    &entry_snapshot.edge_points,
                                    candidate,
                                    entry_snapshot.label_w,
                                    entry_snapshot.label_h,
                                    label_pad_x,
                                    label_pad_y,
                                );
                                if center_dist.is_finite() && center_dist > center_hard_max {
                                    continue;
                                }
                            }
                            let rect = flowchart_center_label_rect(
                                candidate,
                                entry_snapshot.label_w,
                                entry_snapshot.label_h,
                                label_pad_x,
                                label_pad_y,
                            );
                            let obstacle_rect = flowchart_center_label_obstacle_rect(
                                candidate,
                                entry_snapshot.label_w,
                                entry_snapshot.label_h,
                                label_pad_x,
                                label_pad_y,
                            );
                            let mut overlap_penalty = 0.0f32;
                            let mut has_overlap = false;
                            for other in &others {
                                let ov = overlap_area(&obstacle_rect, other);
                                if ov > LABEL_OVERLAP_WIDE_THRESHOLD {
                                    has_overlap = true;
                                    overlap_penalty += (ov / rect_area) * 140.0;
                                }
                            }
                            for obstacle in &fixed_obstacles {
                                let ov = overlap_area(&obstacle_rect, obstacle);
                                if ov > LABEL_OVERLAP_WIDE_THRESHOLD {
                                    has_overlap = true;
                                    overlap_penalty += (ov / rect_area) * 180.0;
                                }
                            }
                            if enforce_no_overlap && has_overlap {
                                continue;
                            }
                            if enforce_gap_limit {
                                let own_gap =
                                    polyline_rect_distance(&entry_snapshot.edge_points, &rect);
                                if !flowchart_own_gap_allowed(
                                    own_gap,
                                    FLOWCHART_OWN_EDGE_HARD_MAX_GAP,
                                ) {
                                    continue;
                                }
                            }
                            considered = true;
                            let cost = flowchart_center_label_refine_cost(
                                &entry_snapshot,
                                candidate,
                                label_pad_x,
                                label_pad_y,
                                &others,
                                &fixed_obstacles,
                                &edge_obstacles,
                                &edge_grid,
                            );
                            let cost = (cost.0 + overlap_penalty, cost.1);
                            if best_center.is_none() || candidate_better(cost, best_cost) {
                                best_center = Some(candidate);
                                best_cost = cost;
                            }
                        }
                        considered
                    };
                    let considered_strict = evaluate(true, true, true);
                    if !considered_strict && use_pair_separation_candidates {
                        let considered_no_overlap_center_relaxed = evaluate(true, true, false);
                        if !considered_no_overlap_center_relaxed {
                            let considered_no_overlap_gap_relaxed = evaluate(false, true, false);
                            if !considered_no_overlap_gap_relaxed {
                                let considered_soft = evaluate(true, false, true);
                                if !considered_soft {
                                    let considered_center_relaxed = evaluate(true, false, false);
                                    if !considered_center_relaxed {
                                        let _ = evaluate(false, false, false);
                                    }
                                }
                            }
                        }
                    } else if !considered_strict {
                        let considered_soft = evaluate(true, false, true);
                        if !considered_soft {
                            let considered_center_relaxed = evaluate(true, false, false);
                            if !considered_center_relaxed {
                                let _ = evaluate(false, false, false);
                            }
                        }
                    }
                    if let Some(center) = best_center
                        && ((center.0 - entries[move_idx].current_center.0).abs() > 0.2
                            || (center.1 - entries[move_idx].current_center.1).abs() > 0.2)
                    {
                        entries[move_idx].current_center = center;
                        adjusted = true;
                        break 'pair_search;
                    }
                }
            }
        }
        if !adjusted {
            break;
        }
    }

    for entry in entries {
        edges[entry.edge_idx].label_anchor = Some(entry.current_center);
    }
}

fn flowchart_path_span(points: &[(f32, f32)]) -> (f32, f32) {
    if points.is_empty() {
        return (0.0, 0.0);
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(x, y) in points {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    ((max_x - min_x).max(0.0), (max_y - min_y).max(0.0))
}

fn flowchart_entry_label_overlap_score(
    entries: &[FlowchartCenterLabelEntry],
    label_pad_x: f32,
    label_pad_y: f32,
) -> CenterLabelOverlapScore {
    let rects: Vec<Rect> = entries
        .iter()
        .map(|entry| {
            flowchart_center_label_rect(
                entry.current_center,
                entry.label_w,
                entry.label_h,
                label_pad_x,
                label_pad_y,
            )
        })
        .collect();
    let mut count = 0;
    let mut total = 0.0f32;
    let mut max = 0.0f32;
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let overlap = overlap_area(&rects[i], &rects[j]);
            if overlap > LABEL_OVERLAP_WIDE_THRESHOLD {
                count += 1;
                total += overlap;
                max = max.max(overlap);
            }
        }
    }
    CenterLabelOverlapScore { count, total, max }
}

fn flowchart_pair_separation_candidates(
    entry: &FlowchartCenterLabelEntry,
    blocking_rect: Rect,
    label_pad_x: f32,
    label_pad_y: f32,
    bounds: Option<(f32, f32)>,
) -> Vec<(f32, f32)> {
    let mut candidates = Vec::new();
    let obstacle_half_w = entry.label_w * 0.5 + label_pad_x + FLOWCHART_LABEL_CLEARANCE_PAD;
    let obstacle_half_h = entry.label_h * 0.5 + label_pad_y + FLOWCHART_LABEL_CLEARANCE_PAD;
    let gap = 2.0;
    let left_x = blocking_rect.0 - gap - obstacle_half_w;
    let right_x = blocking_rect.0 + blocking_rect.2 + gap + obstacle_half_w;
    let above_y = blocking_rect.1 - gap - obstacle_half_h;
    let below_y = blocking_rect.1 + blocking_rect.3 + gap + obstacle_half_h;
    let x_refs = [entry.current_center.0, entry.initial_center.0];
    let y_refs = [entry.current_center.1, entry.initial_center.1];

    let mut push_candidate = |mut center: (f32, f32)| {
        if let Some(bound) = bounds {
            center = clamp_label_center_to_bounds(
                center,
                entry.label_w,
                entry.label_h,
                label_pad_x,
                label_pad_y,
                bound,
            );
        }
        push_center_unique(&mut candidates, center);
    };

    for y in y_refs {
        push_candidate((left_x, y));
        push_candidate((right_x, y));
    }
    for x in x_refs {
        push_candidate((x, above_y));
        push_candidate((x, below_y));
    }

    candidates
}

fn flowchart_center_label_candidates(
    edge: &EdgeLayout,
    initial_center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
    step_normal_pad: f32,
    step_tangent_pad: f32,
    bounds: Option<(f32, f32)>,
) -> Vec<(f32, f32)> {
    let mut candidates = Vec::new();
    let mut push_candidate = |mut center: (f32, f32)| {
        if let Some(bound) = bounds {
            center = clamp_label_center_to_bounds(
                center,
                label_w,
                label_h,
                label_pad_x,
                label_pad_y,
                bound,
            );
        }
        push_center_unique(&mut candidates, center);
    };
    push_candidate(initial_center);

    let mut anchors: Vec<(f32, f32, f32, f32)> = Vec::new();
    if let Some(anchor) = edge_label_anchor_from_point(edge, initial_center) {
        push_anchor_unique(&mut anchors, anchor);
    }
    for frac in LABEL_ANCHOR_FRACTIONS {
        if let Some(anchor) = edge_label_anchor_at_fraction(edge, frac) {
            push_anchor_unique(&mut anchors, anchor);
        }
    }
    for anchor in edge_segment_anchors(edge, LABEL_EXTRA_SEGMENT_ANCHORS) {
        push_anchor_unique(&mut anchors, anchor);
    }
    for anchor in edge_terminal_segment_anchors(edge, 2) {
        push_anchor_unique(&mut anchors, anchor);
    }
    if anchors.is_empty() {
        anchors.push(edge_label_anchor(edge));
    } else {
        push_anchor_unique(&mut anchors, edge_label_anchor(edge));
    }
    if let Some((initial_s, _)) = edge_relative_pose(&edge.points, initial_center) {
        let mut scored_anchors: Vec<((f32, f32, f32, f32), f32)> = anchors
            .iter()
            .copied()
            .map(|anchor| {
                let s = edge_relative_pose(&edge.points, (anchor.0, anchor.1))
                    .map(|(value, _)| value)
                    .unwrap_or(initial_s);
                (anchor, (s - initial_s).abs())
            })
            .collect();
        scored_anchors.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut filtered = Vec::new();
        for (anchor, s_delta) in scored_anchors {
            if s_delta <= 0.18 || filtered.len() < 3 {
                filtered.push(anchor);
            }
            if filtered.len() >= 6 {
                break;
            }
        }
        if !filtered.is_empty() {
            anchors = filtered;
        }
    }

    let normal_steps: &[f32] = &[
        0.45, -0.45, 0.8, -0.8, 1.2, -1.2, 0.25, -0.25, 1.8, -1.8, 2.5, -2.5, 3.4, -3.4, 4.4, -4.4,
        5.6, -5.6, 7.0, -7.0, 0.0,
    ];
    let tangent_steps: &[f32] = &[
        0.0, 0.22, -0.22, 0.55, -0.55, 1.0, -1.0, 1.6, -1.6, 2.3, -2.3, 2.8, -2.8,
    ];
    for (anchor_x, anchor_y, dir_x, dir_y) in anchors {
        let normal_x = -dir_y;
        let normal_y = dir_x;
        let step_n = if normal_x.abs() > normal_y.abs() {
            label_w + label_pad_x + step_normal_pad
        } else {
            label_h + label_pad_y + step_normal_pad
        };
        let step_t = if dir_x.abs() > dir_y.abs() {
            label_w + label_pad_x + step_tangent_pad
        } else {
            label_h + label_pad_y + step_tangent_pad
        };
        for t in tangent_steps {
            let base_x = anchor_x + dir_x * step_t * *t;
            let base_y = anchor_y + dir_y * step_t * *t;
            for n in normal_steps {
                let center = (
                    base_x + normal_x * step_n * *n,
                    base_y + normal_y * step_n * *n,
                );
                push_candidate(center);
            }
        }
    }
    candidates
}
