use super::anchors::{
    edge_label_anchor, edge_label_anchor_at_fraction, edge_label_anchor_from_point,
    edge_label_bundle_fractions, edge_segment_anchors, edge_terminal_segment_anchors,
    push_anchor_unique,
};
use super::center_deoverlap::deoverlap_flowchart_center_labels;
use super::center_pose::flowchart_center_label_rect;
use super::center_tighten::{enforce_center_label_attachment_caps, tighten_center_label_gaps};
use super::geom::{
    build_edge_obstacles, build_label_obstacles, build_node_text_obstacles,
    clamp_label_center_to_bounds, edge_path_length, inflate_rect, outside_area, overlap_area,
    point_polyline_distance, polyline_rect_distance, segment_intersects_rect,
};
use super::penalties::{candidate_better, center_label_hard_max_gap, label_penalties};
use super::{
    CenterLabelOverlapScore, FLOWCHART_LABEL_CLEARANCE_PAD, LABEL_ANCHOR_FRACTIONS,
    LABEL_EXTRA_SEGMENT_ANCHORS, LABEL_OVERLAP_WIDE_THRESHOLD, LabelPenaltyContext, ObstacleGrid,
    Rect, center_label_node_obstacle_pad, edge_distance_weight, edge_label_padding,
    edge_target_distance, flowchart_own_gap_allowed, sweep_bias,
};
use crate::config::LayoutConfig;
use crate::ir::DiagramKind;
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout, TextBlock};
use crate::theme::Theme;
use std::collections::{BTreeMap, HashSet};

/// Resolve center label positions for all edges, writing into `edge.label_anchor`.
pub(super) fn resolve_center_labels(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    bounds: Option<(f32, f32)>,
    kind: DiagramKind,
    theme: &Theme,
    config: &LayoutConfig,
) {
    let (label_pad_x, label_pad_y) = edge_label_padding(kind, config);
    let node_obstacle_pad = center_label_node_obstacle_pad(kind, theme, label_pad_x, label_pad_y);
    let edge_obstacle_pad = (theme.font_size * 0.35).max(label_pad_y);
    let step_normal_pad = (theme.font_size * 0.22).max(label_pad_y);
    let step_tangent_pad = (theme.font_size * 0.28).max(label_pad_x);
    let subgraph_label_pad = (theme.font_size * 0.35).max(3.0);

    let mut occupied: Vec<Rect> = build_label_obstacles(
        nodes,
        subgraphs,
        kind,
        theme,
        node_obstacle_pad,
        subgraph_label_pad,
    );
    if kind == DiagramKind::Flowchart {
        occupied.extend(build_node_text_obstacles(
            nodes,
            (theme.font_size * 0.2).max(2.0),
        ));
    }
    let node_obstacle_count = occupied.len();
    let edge_obstacles = build_edge_obstacles(edges, edge_obstacle_pad);
    let edge_obs_rects: Vec<Rect> = edge_obstacles.iter().map(|(_, r)| *r).collect();
    let edge_grid = ObstacleGrid::new(48.0, &edge_obs_rects);
    let mut occupied_grid = ObstacleGrid::new(48.0, &occupied);
    let bundle_fractions = if kind == DiagramKind::Flowchart {
        edge_label_bundle_fractions(edges)
    } else {
        vec![None; edges.len()]
    };
    let mut fixed_center_indices: HashSet<usize> = HashSet::new();
    for (idx, edge) in edges.iter_mut().enumerate() {
        let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        let clamped = if let Some(bound) = bounds {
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
        let rect = (
            clamped.0 - label.width / 2.0 - label_pad_x,
            clamped.1 - label.height / 2.0 - label_pad_y,
            label.width + 2.0 * label_pad_x,
            label.height + 2.0 * label_pad_y,
        );
        let occupied_rect = if kind == DiagramKind::Flowchart {
            inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD)
        } else {
            rect
        };
        edge.label_anchor = Some(clamped);
        if kind == DiagramKind::Flowchart {
            // Flowchart routing can seed labels with a reserved/preferred center so
            // the path router avoids the label area. That seed is a good starting
            // point, but it must not become an immovable constraint. Dense
            // bidirectional graphs can produce overlapping reserved centers, and
            // the flowchart-specific de-overlap pass below needs freedom to move
            // them to nearby clear positions.
            continue;
        }
        occupied_grid.insert(occupied.len(), &occupied_rect);
        occupied.push(occupied_rect);
        fixed_center_indices.insert(idx);
    }

    // Sort movable edges by constraint level: larger labels and shorter edges
    // get first pick of placement spots.
    let mut order: Vec<usize> = (0..edges.len())
        .filter(|&i| edges[i].label.is_some() && !fixed_center_indices.contains(&i))
        .collect();
    order.sort_by(|&a, &b| {
        let a_fixed = edges[a].label_anchor.is_some();
        let b_fixed = edges[b].label_anchor.is_some();
        // Pre-set anchors go first (they get first pick near their preferred spot).
        match (a_fixed, b_fixed) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }
        // Larger labels are harder to place; give them first pick.
        let area_a = edges[a]
            .label
            .as_ref()
            .map(|label| label.width * label.height)
            .unwrap_or(0.0);
        let area_b = edges[b]
            .label
            .as_ref()
            .map(|label| label.width * label.height)
            .unwrap_or(0.0);
        if (area_a - area_b).abs() > 1e-3 {
            return area_b
                .partial_cmp(&area_a)
                .unwrap_or(std::cmp::Ordering::Equal);
        }
        // Then by edge path length ascending (shorter = more constrained).
        let len_a = edge_path_length(&edges[a]);
        let len_b = edge_path_length(&edges[b]);
        len_a
            .partial_cmp(&len_b)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for idx in order {
        let label = match edges[idx].label.clone() {
            Some(l) => l,
            None => continue,
        };
        let pad_w = label.width + 2.0 * label_pad_x;
        let pad_h = label.height + 2.0 * label_pad_y;

        let edge = &edges[idx];
        let mut anchors: Vec<(f32, f32, f32, f32)> = Vec::new();

        if let Some((ax, ay)) = edges[idx].label_anchor
            && let Some(candidate) = edge_label_anchor_from_point(edge, (ax, ay))
        {
            push_anchor_unique(&mut anchors, candidate);
        }
        if let Some(bundle_fraction) = bundle_fractions.get(idx).and_then(|fraction| *fraction) {
            let side_bias = [0.0, -0.08, 0.08];
            for delta in side_bias {
                let frac = (bundle_fraction + delta).clamp(0.05, 0.95);
                if let Some(candidate) = edge_label_anchor_at_fraction(edge, frac) {
                    push_anchor_unique(&mut anchors, candidate);
                }
            }
        }
        for frac in LABEL_ANCHOR_FRACTIONS {
            if let Some(candidate) = edge_label_anchor_at_fraction(edge, frac) {
                push_anchor_unique(&mut anchors, candidate);
            }
        }
        for candidate in edge_segment_anchors(edge, LABEL_EXTRA_SEGMENT_ANCHORS) {
            push_anchor_unique(&mut anchors, candidate);
        }
        if kind == DiagramKind::Flowchart {
            for candidate in edge_terminal_segment_anchors(edge, 2) {
                push_anchor_unique(&mut anchors, candidate);
            }
        }
        if anchors.is_empty() {
            anchors.push(edge_label_anchor(edge));
        } else {
            push_anchor_unique(&mut anchors, edge_label_anchor(edge));
        }
        let (normal_steps, tangent_steps): (&[f32], &[f32]) = if kind == DiagramKind::Flowchart {
            // For flowcharts, prioritize candidate bands that keep labels clear of
            // their own edge while spreading along the edge before collapsing to
            // touching placements.
            (
                &[
                    0.6, -0.6, 1.0, -1.0, 1.4, -1.4, 0.35, -0.35, 2.0, -2.0, 2.8, -2.8, 0.0,
                ],
                &[0.0, 0.3, -0.3, 0.8, -0.8, 1.4, -1.4, 2.2, -2.2, 3.2, -3.2],
            )
        } else if kind == DiagramKind::State {
            (
                &[
                    0.0, 0.12, -0.12, 0.22, -0.22, 0.35, -0.35, 0.45, -0.45, 0.5, -0.5, 0.55,
                    -0.55, 0.6, -0.6, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0,
                ],
                &[
                    0.0, 0.12, -0.12, 0.2, -0.2, 0.35, -0.35, 0.6, -0.6, 1.2, -1.2, 2.0, -2.0, 3.0,
                    -3.0,
                ],
            )
        } else {
            (
                &[
                    0.0, 0.15, -0.15, 0.35, -0.35, 0.6, -0.6, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0,
                ],
                &[0.0, 0.2, -0.2, 0.6, -0.6, 1.2, -1.2, 2.0, -2.0, 3.0, -3.0],
            )
        };
        let mut best_pos = (anchors[0].0, anchors[0].1);
        let mut best_penalty = (f32::INFINITY, f32::INFINITY);
        let center_max_gap = center_label_hard_max_gap(kind);
        let penalty_ctx = LabelPenaltyContext {
            kind,
            occupied: &occupied,
            occupied_grid: &occupied_grid,
            node_obstacle_count,
            edge_obstacles: &edge_obstacles,
            edge_grid: &edge_grid,
            edge_idx: idx,
            own_edge_points: &edge.points,
            bounds,
        };
        let evaluate_candidates = |anchor: (f32, f32, f32, f32),
                                   tangents: &[f32],
                                   normals: &[f32],
                                   max_own_gap: Option<f32>,
                                   best_penalty: &mut (f32, f32),
                                   best_pos: &mut (f32, f32)|
         -> bool {
            let mut evaluated = false;
            let (anchor_x, anchor_y, dir_x, dir_y) = anchor;
            let normal_x = -dir_y;
            let normal_y = dir_x;
            let step_n = if normal_x.abs() > normal_y.abs() {
                label.width + label_pad_x + step_normal_pad
            } else {
                label.height + label_pad_y + step_normal_pad
            };
            let step_t = if dir_x.abs() > dir_y.abs() {
                label.width + label_pad_x + step_tangent_pad
            } else {
                label.height + label_pad_y + step_tangent_pad
            };
            let half_w = label.width * 0.5 + label_pad_x;
            let half_h = label.height * 0.5 + label_pad_y;
            let normal_extent = normal_x.abs() * half_w + normal_y.abs() * half_h;
            let mut score_center = |x: f32, y: f32, tangent_metric: f32, normal_metric: f32| {
                let center = if let Some(bound) = bounds {
                    clamp_label_center_to_bounds(
                        (x, y),
                        label.width,
                        label.height,
                        label_pad_x,
                        label_pad_y,
                        bound,
                    )
                } else {
                    (x, y)
                };
                let rect = (
                    center.0 - label.width / 2.0 - label_pad_x,
                    center.1 - label.height / 2.0 - label_pad_y,
                    pad_w,
                    pad_h,
                );
                if let Some(max_gap) = max_own_gap {
                    let own_gap = polyline_rect_distance(&edge.points, &rect);
                    if kind == DiagramKind::Flowchart {
                        if !flowchart_own_gap_allowed(own_gap, max_gap) {
                            return;
                        }
                    } else if own_gap.is_finite() && own_gap > max_gap {
                        return;
                    }
                }
                evaluated = true;
                let penalty = label_penalties(
                    rect,
                    (anchor_x, anchor_y),
                    label.width,
                    label.height,
                    &penalty_ctx,
                );
                let overlap_pressure = penalty.0;
                let edge_dist = point_polyline_distance(center, &edge.points);
                let edge_target = edge_target_distance(kind, label.height, label_pad_y);
                let edge_dist_weight = edge_distance_weight(kind, overlap_pressure);
                let edge_dist_penalty =
                    ((edge_dist - edge_target).max(0.0) / edge_target) * edge_dist_weight;
                let sweep_penalty = sweep_bias(kind, tangent_metric, normal_metric);
                let penalty = (penalty.0 + edge_dist_penalty + sweep_penalty, penalty.1);
                if candidate_better(penalty, *best_penalty) {
                    *best_penalty = penalty;
                    *best_pos = center;
                }
            };

            // Geometry-aware bands: place labels by explicit edge-clearance gaps,
            // independent of label dimensions, so large labels can still hug paths.
            let (gap_targets, tangent_focus): (&[f32], &[f32]) = match kind {
                DiagramKind::Flowchart => (
                    &[0.8, 1.4, 2.0, 3.0, 4.4, 6.2],
                    &[0.0, 0.3, -0.3, 0.8, -0.8, 1.4, -1.4],
                ),
                DiagramKind::State => (
                    &[0.8, 1.3, 1.9, 2.8, 3.9, 5.3],
                    &[0.0, 0.12, -0.12, 0.35, -0.35, 0.8, -0.8],
                ),
                _ => (
                    &[0.8, 1.4, 2.1, 3.0, 4.1, 5.6],
                    &[0.0, 0.2, -0.2, 0.6, -0.6, 1.2, -1.2],
                ),
            };
            for t in tangent_focus {
                let base_x = anchor_x + dir_x * step_t * *t;
                let base_y = anchor_y + dir_y * step_t * *t;
                for gap in gap_targets {
                    let offset = normal_extent + *gap;
                    let approx_normal = offset / step_n.max(1.0);
                    score_center(
                        base_x + normal_x * offset,
                        base_y + normal_y * offset,
                        *t,
                        approx_normal,
                    );
                    score_center(
                        base_x - normal_x * offset,
                        base_y - normal_y * offset,
                        *t,
                        -approx_normal,
                    );
                }
            }

            for t in tangents {
                let base_x = anchor_x + dir_x * step_t * *t;
                let base_y = anchor_y + dir_y * step_t * *t;
                for n in normals {
                    score_center(
                        base_x + normal_x * step_n * *n,
                        base_y + normal_y * step_n * *n,
                        *t,
                        *n,
                    );
                }
            }
            evaluated
        };
        let mut evaluated = false;
        for anchor in &anchors {
            if evaluate_candidates(
                *anchor,
                tangent_steps,
                normal_steps,
                center_max_gap,
                &mut best_penalty,
                &mut best_pos,
            ) {
                evaluated = true;
            }
        }
        if !evaluated && center_max_gap.is_some() {
            for anchor in &anchors {
                evaluate_candidates(
                    *anchor,
                    tangent_steps,
                    normal_steps,
                    None,
                    &mut best_penalty,
                    &mut best_pos,
                );
            }
        }
        if best_penalty.0 > LABEL_OVERLAP_WIDE_THRESHOLD {
            let (normal_steps_wide, tangent_steps_wide): (&[f32], &[f32]) =
                if kind == DiagramKind::Flowchart {
                    (
                        &[
                            0.6, -0.6, 1.2, -1.2, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.2, -5.2, 6.5,
                            -6.5, 0.0,
                        ],
                        &[
                            0.0, 0.8, -0.8, 1.6, -1.6, 2.6, -2.6, 3.8, -3.8, 5.2, -5.2, 6.6, -6.6,
                            8.0, -8.0, 10.0, -10.0,
                        ],
                    )
                } else if kind == DiagramKind::State {
                    (
                        &[
                            0.0, 0.45, -0.45, 0.5, -0.5, 0.55, -0.55, 1.0, -1.0, 2.0, -2.0, 3.0,
                            -3.0, 4.0, -4.0, 5.0, -5.0,
                        ],
                        &[
                            0.0, 0.12, -0.12, 0.35, -0.35, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.2,
                            -3.2, 4.2, -4.2, 5.4, -5.4,
                        ],
                    )
                } else {
                    (
                        &[0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.0, -5.0],
                        &[
                            0.0, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.2, -3.2, 4.2, -4.2, 5.4, -5.4,
                        ],
                    )
                };
            let mut evaluated_wide = false;
            for anchor in &anchors {
                if evaluate_candidates(
                    *anchor,
                    tangent_steps_wide,
                    normal_steps_wide,
                    center_max_gap,
                    &mut best_penalty,
                    &mut best_pos,
                ) {
                    evaluated_wide = true;
                }
            }
            if !evaluated_wide && center_max_gap.is_some() {
                for anchor in &anchors {
                    evaluate_candidates(
                        *anchor,
                        tangent_steps_wide,
                        normal_steps_wide,
                        None,
                        &mut best_penalty,
                        &mut best_pos,
                    );
                }
            }
        }
        let clamped_pos = if let Some(bound) = bounds {
            clamp_label_center_to_bounds(
                best_pos,
                label.width,
                label.height,
                label_pad_x,
                label_pad_y,
                bound,
            )
        } else {
            best_pos
        };
        let rect = (
            clamped_pos.0 - label.width / 2.0 - label_pad_x,
            clamped_pos.1 - label.height / 2.0 - label_pad_y,
            pad_w,
            pad_h,
        );
        let occupied_rect = if kind == DiagramKind::Flowchart {
            inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD)
        } else {
            rect
        };
        occupied_grid.insert(occupied.len(), &occupied_rect);
        occupied.push(occupied_rect);
        edges[idx].label_anchor = Some(clamped_pos);
    }

    if kind == DiagramKind::Flowchart {
        deoverlap_flowchart_center_labels(
            edges,
            nodes,
            subgraphs,
            bounds,
            theme,
            label_pad_x,
            label_pad_y,
            &fixed_center_indices,
        );
    }

    tighten_center_label_gaps(
        edges,
        nodes,
        subgraphs,
        bounds,
        kind,
        theme,
        label_pad_x,
        label_pad_y,
        &fixed_center_indices,
    );
    enforce_center_label_attachment_caps(
        edges,
        nodes,
        subgraphs,
        bounds,
        kind,
        theme,
        label_pad_x,
        label_pad_y,
        &fixed_center_indices,
    );
    if kind == DiagramKind::Flowchart {
        nudge_flowchart_labels_clear_of_own_paths(edges, bounds);
        let before_score = center_label_overlap_score(edges, label_pad_x, label_pad_y);
        let mut candidate_edges = edges.to_vec();
        deoverlap_flowchart_center_labels(
            &mut candidate_edges,
            nodes,
            subgraphs,
            bounds,
            theme,
            label_pad_x,
            label_pad_y,
            &fixed_center_indices,
        );
        let after_score = center_label_overlap_score(&candidate_edges, label_pad_x, label_pad_y);
        if after_score.improved_by(before_score) {
            edges.clone_from_slice(&candidate_edges);
        }
        // The final de-overlap candidate can trade a little own-edge clearance
        // for lower inter-label overlap. Finish with the dedicated route-clearance
        // nudge so labels do not end up sitting on top of their carrying paths.
        nudge_flowchart_labels_clear_of_own_paths(edges, bounds);
    }
}

fn center_label_overlap_score(
    edges: &[EdgeLayout],
    label_pad_x: f32,
    label_pad_y: f32,
) -> CenterLabelOverlapScore {
    let rects: Vec<Rect> = edges
        .iter()
        .filter_map(|edge| {
            let label = edge.label.as_ref()?;
            let center = edge.label_anchor?;
            Some(flowchart_center_label_rect(
                center,
                label.width,
                label.height,
                label_pad_x,
                label_pad_y,
            ))
        })
        .collect();

    let mut count = 0usize;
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

fn label_core_rect(center: (f32, f32), label: &TextBlock) -> Rect {
    (
        center.0 - label.width / 2.0,
        center.1 - label.height / 2.0,
        label.width,
        label.height,
    )
}

fn path_intersects_rect(points: &[(f32, f32)], rect: &Rect) -> bool {
    points
        .windows(2)
        .any(|segment| segment_intersects_rect(segment[0], segment[1], rect))
}

fn nudge_flowchart_labels_clear_of_own_paths(edges: &mut [EdgeLayout], bounds: Option<(f32, f32)>) {
    let mut label_rects: Vec<Option<Rect>> = edges
        .iter()
        .map(|edge| {
            let label = edge.label.as_ref()?;
            let center = edge.label_anchor?;
            Some(label_core_rect(center, label))
        })
        .collect();

    for idx in 0..edges.len() {
        let Some(label) = edges[idx].label.as_ref() else {
            continue;
        };
        let Some(center) = edges[idx].label_anchor else {
            continue;
        };
        let current_rect = label_core_rect(center, label);
        if !path_intersects_rect(&edges[idx].points, &current_rect) {
            continue;
        }

        let mut best_center = None;
        let mut best_cost = f32::INFINITY;
        let directions = [
            (0.0, -1.0),
            (0.0, 1.0),
            (-1.0, 0.0),
            (1.0, 0.0),
            (-0.707, -0.707),
            (0.707, -0.707),
            (-0.707, 0.707),
            (0.707, 0.707),
        ];
        for step in [2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0] {
            for (dx, dy) in directions {
                let mut candidate = (center.0 + dx * step, center.1 + dy * step);
                if let Some(bound) = bounds {
                    candidate = clamp_label_center_to_bounds(
                        candidate,
                        label.width,
                        label.height,
                        0.0,
                        0.0,
                        bound,
                    );
                }
                let rect = label_core_rect(candidate, label);
                if path_intersects_rect(&edges[idx].points, &rect) {
                    continue;
                }
                let mut overlap = 0.0f32;
                for (other_idx, other) in label_rects.iter().enumerate() {
                    if other_idx == idx {
                        continue;
                    }
                    if let Some(other) = other {
                        overlap += overlap_area(&rect, other);
                    }
                }
                let outside = bounds
                    .map(|bound| outside_area(&rect, bound))
                    .unwrap_or(0.0);
                let cost = step + overlap * 10.0 + outside * 20.0;
                if cost < best_cost {
                    best_cost = cost;
                    best_center = Some(candidate);
                }
            }
            if best_center.is_some() {
                break;
            }
        }

        if let Some(center) = best_center {
            edges[idx].label_anchor = Some(center);
            label_rects[idx] = Some(label_core_rect(center, label));
        }
    }
}
