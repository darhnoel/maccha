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
    CenterLabelOverlapScore, EdgeObstacle, FLOWCHART_LABEL_CLEARANCE_PAD,
    FLOWCHART_OWN_EDGE_HARD_MAX_GAP, FlowchartCenterLabelEntry, LABEL_ANCHOR_FRACTIONS,
    LABEL_EXTRA_SEGMENT_ANCHORS, LABEL_OVERLAP_WIDE_THRESHOLD, ObstacleGrid, Rect,
    flowchart_own_gap_allowed,
};
use crate::ir::DiagramKind;
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout};
use crate::theme::Theme;
use pairs::separate_overlapping_flowchart_label_pairs;
use std::collections::{BTreeMap, HashSet};

mod pairs;

/// Obstacles and padding shared by the flowchart center label de-overlap passes.
struct DeoverlapCtx<'a> {
    label_pad_x: f32,
    label_pad_y: f32,
    bounds: Option<(f32, f32)>,
    fixed_obstacles: &'a [Rect],
    edge_obstacles: &'a [EdgeObstacle],
    edge_grid: &'a ObstacleGrid,
}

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
    let mut entries = collect_flowchart_center_label_entries(
        edges,
        bounds,
        label_pad_x,
        label_pad_y,
        step_normal_pad,
        step_tangent_pad,
        locked_indices,
    );
    if entries.len() < 2 {
        return;
    }

    let fixed_obstacles = flowchart_fixed_label_obstacles(
        edges,
        nodes,
        subgraphs,
        theme,
        label_pad_x,
        label_pad_y,
        locked_indices,
    );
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
    let ctx = DeoverlapCtx {
        label_pad_x,
        label_pad_y,
        bounds,
        fixed_obstacles: &fixed_obstacles,
        edge_obstacles: &edge_obstacles,
        edge_grid: &edge_grid,
    };

    // Iterative global refinement: resolve the most conflicted labels first and
    // re-score against all other current placements.
    for _ in 0..10 {
        let mut conflict_order = flowchart_conflict_order(&entries, &ctx);
        if conflict_order.is_empty() {
            break;
        }
        conflict_order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut moved = false;
        for (_, entry_idx) in conflict_order {
            if refine_flowchart_center_label(&mut entries, entry_idx, &ctx) {
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }

    separate_overlapping_flowchart_label_pairs(&mut entries, &ctx);

    for entry in entries {
        edges[entry.edge_idx].label_anchor = Some(entry.current_center);
    }
}

/// One de-overlap entry (with its candidate centers) per unlocked labelled edge.
fn collect_flowchart_center_label_entries(
    edges: &[EdgeLayout],
    bounds: Option<(f32, f32)>,
    label_pad_x: f32,
    label_pad_y: f32,
    step_normal_pad: f32,
    step_tangent_pad: f32,
    locked_indices: &HashSet<usize>,
) -> Vec<FlowchartCenterLabelEntry> {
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
    entries
}

/// Node, node-text and subgraph-label obstacles plus the inflated rects of
/// every locked label.
fn flowchart_fixed_label_obstacles(
    edges: &[EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    theme: &Theme,
    label_pad_x: f32,
    label_pad_y: f32,
    locked_indices: &HashSet<usize>,
) -> Vec<Rect> {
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
    fixed_obstacles
}

/// `(conflict score, entry index)` for every entry that overlaps another
/// label or a fixed obstacle, in entry order (unsorted).
fn flowchart_conflict_order(
    entries: &[FlowchartCenterLabelEntry],
    ctx: &DeoverlapCtx,
) -> Vec<(f32, usize)> {
    let current_rects: Vec<Rect> = entries
        .iter()
        .map(|entry| {
            flowchart_center_label_obstacle_rect(
                entry.current_center,
                entry.label_w,
                entry.label_h,
                ctx.label_pad_x,
                ctx.label_pad_y,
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
        for obstacle in ctx.fixed_obstacles {
            let ov = overlap_area(rect, obstacle);
            if ov > 0.0 {
                conflict_score += ov * 1.6 + 1.0;
            }
        }
        if conflict_score > 0.0 {
            conflict_order.push((conflict_score, i));
        }
    }
    conflict_order
}

/// Re-score one entry's candidates against all other current placements.
/// Returns `true` when its center moved by more than 0.2 px.
fn refine_flowchart_center_label(
    entries: &mut [FlowchartCenterLabelEntry],
    entry_idx: usize,
    ctx: &DeoverlapCtx,
) -> bool {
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
                    ctx.label_pad_x,
                    ctx.label_pad_y,
                ))
            }
        })
        .collect();
    let mut best_center = entry_snapshot.current_center;
    let mut best_cost = flowchart_center_label_refine_cost(
        &entry_snapshot,
        entry_snapshot.current_center,
        ctx.label_pad_x,
        ctx.label_pad_y,
        &others,
        ctx.fixed_obstacles,
        ctx.edge_obstacles,
        ctx.edge_grid,
    );
    let considered_strict = evaluate_refine_candidates(
        ctx,
        &entry_snapshot,
        &others,
        (true, true),
        &mut best_center,
        &mut best_cost,
    );
    if !considered_strict {
        let considered_center_relaxed = evaluate_refine_candidates(
            ctx,
            &entry_snapshot,
            &others,
            (true, false),
            &mut best_center,
            &mut best_cost,
        );
        if !considered_center_relaxed {
            let _ = evaluate_refine_candidates(
                ctx,
                &entry_snapshot,
                &others,
                (false, false),
                &mut best_center,
                &mut best_cost,
            );
        }
    }
    if (best_center.0 - entries[entry_idx].current_center.0).abs() > 0.2
        || (best_center.1 - entries[entry_idx].current_center.1).abs() > 0.2
    {
        entries[entry_idx].current_center = best_center;
        return true;
    }
    false
}

/// Score the refinement candidates allowed by `(enforce_gap_limit,
/// enforce_center_band)`, keeping the best in `best_center`/`best_cost`.
/// Returns whether any candidate passed the filters.
fn evaluate_refine_candidates(
    ctx: &DeoverlapCtx,
    entry_snapshot: &FlowchartCenterLabelEntry,
    others: &[Rect],
    (enforce_gap_limit, enforce_center_band): (bool, bool),
    best_center: &mut (f32, f32),
    best_cost: &mut (f32, f32),
) -> bool {
    let (label_pad_x, label_pad_y) = (ctx.label_pad_x, ctx.label_pad_y);
    let mut considered = false;
    for candidate in entry_snapshot.candidates.iter().copied() {
        if (candidate.0 - entry_snapshot.current_center.0).abs() <= 0.2
            && (candidate.1 - entry_snapshot.current_center.1).abs() <= 0.2
        {
            continue;
        }
        if enforce_center_band {
            let center_dist = point_polyline_distance(candidate, &entry_snapshot.edge_points);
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
            entry_snapshot,
            candidate,
            label_pad_x,
            label_pad_y,
            others,
            ctx.fixed_obstacles,
            ctx.edge_obstacles,
            ctx.edge_grid,
        );
        if candidate_better(cost, *best_cost) {
            *best_cost = cost;
            *best_center = candidate;
        }
    }
    considered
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
