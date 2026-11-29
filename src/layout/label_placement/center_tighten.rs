use super::anchors::{
    edge_label_anchor, edge_label_anchor_at_fraction, edge_label_anchor_from_point,
    edge_segment_anchors, edge_terminal_segment_anchors, push_anchor_unique,
};
use super::center_pose::push_center_unique;
use super::geom::{
    build_edge_obstacles, build_label_obstacles, build_node_text_obstacles,
    clamp_label_center_to_bounds, inflate_rect, outside_area, overlap_area,
    point_polyline_distance, polyline_rect_distance,
};
use super::penalties::{candidate_better, label_penalties};
use super::{
    CLASS_OWN_EDGE_HARD_MAX_GAP, DEFAULT_OWN_EDGE_HARD_MAX_GAP, EdgeObstacle,
    FLOWCHART_LABEL_CLEARANCE_PAD, FLOWCHART_OWN_EDGE_HARD_MAX_GAP,
    FLOWCHART_OWN_EDGE_SOFT_MAX_GAP, LABEL_ANCHOR_FRACTIONS, LABEL_EXTRA_SEGMENT_ANCHORS,
    LabelPenaltyContext, OWN_EDGE_GAP_TARGET_FLOWCHART, ObstacleGrid, Rect,
    STATE_OWN_EDGE_HARD_MAX_GAP, center_label_node_obstacle_pad, edge_target_distance,
};
use crate::ir::DiagramKind;
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout, TextBlock};
use crate::theme::Theme;
use std::collections::{BTreeMap, HashSet};

fn center_label_gap_limits(kind: DiagramKind) -> (f32, f32, f32) {
    match kind {
        DiagramKind::Flowchart => (
            OWN_EDGE_GAP_TARGET_FLOWCHART,
            FLOWCHART_OWN_EDGE_SOFT_MAX_GAP,
            FLOWCHART_OWN_EDGE_HARD_MAX_GAP,
        ),
        DiagramKind::State => (1.7, 4.8, STATE_OWN_EDGE_HARD_MAX_GAP),
        DiagramKind::Class => (1.6, 4.6, CLASS_OWN_EDGE_HARD_MAX_GAP),
        _ => (1.5, 5.0, DEFAULT_OWN_EDGE_HARD_MAX_GAP),
    }
}

fn center_label_obstacle_rect(
    kind: DiagramKind,
    center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
) -> Rect {
    let rect = (
        center.0 - label_w / 2.0 - label_pad_x,
        center.1 - label_h / 2.0 - label_pad_y,
        label_w + 2.0 * label_pad_x,
        label_h + 2.0 * label_pad_y,
    );
    if kind == DiagramKind::Flowchart {
        inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD)
    } else {
        rect
    }
}

fn center_label_gap_penalty(
    gap: f32,
    target_gap: f32,
    soft_max_gap: f32,
    hard_max_gap: f32,
) -> f32 {
    if !gap.is_finite() {
        return 120.0;
    }
    let target = target_gap.max(1e-3);
    let mut penalty = 0.0f32;
    if gap <= 0.35 {
        penalty += 28.0;
    }
    let dev = (gap - target) / target;
    penalty += dev * dev * 0.8;
    if gap > soft_max_gap {
        let over = gap - soft_max_gap;
        penalty += over * over * 2.0;
    }
    if gap > hard_max_gap {
        let over = gap - hard_max_gap;
        penalty += over * 10.0;
    }
    penalty
}

fn center_label_tighten_candidates(
    edge: &EdgeLayout,
    current_center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
    kind: DiagramKind,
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
    push_candidate(current_center);

    let mut anchors: Vec<(f32, f32, f32, f32)> = Vec::new();
    if let Some(anchor) = edge_label_anchor_from_point(edge, current_center) {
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
    if kind == DiagramKind::Flowchart || kind == DiagramKind::State {
        for anchor in edge_terminal_segment_anchors(edge, 2) {
            push_anchor_unique(&mut anchors, anchor);
        }
    }
    if anchors.is_empty() {
        anchors.push(edge_label_anchor(edge));
    } else {
        push_anchor_unique(&mut anchors, edge_label_anchor(edge));
    }

    let (gap_targets, tangent_steps): (&[f32], &[f32]) = match kind {
        DiagramKind::Flowchart => (
            &[0.9, 1.4, 1.9, 2.6, 3.6, 4.8, 6.2],
            &[
                0.0, 0.25, -0.25, 0.7, -0.7, 1.3, -1.3, 2.1, -2.1, 3.2, -3.2, 4.4, -4.4,
            ],
        ),
        DiagramKind::State => (
            &[0.9, 1.4, 1.9, 2.5, 3.4, 4.4, 5.8],
            &[
                0.0, 0.18, -0.18, 0.5, -0.5, 1.0, -1.0, 1.8, -1.8, 2.8, -2.8, 4.0, -4.0, 5.5, -5.5,
            ],
        ),
        _ => (
            &[0.8, 1.3, 1.8, 2.4, 3.2, 4.2, 5.6],
            &[0.0, 0.2, -0.2, 0.6, -0.6, 1.2, -1.2, 2.0, -2.0, 3.0, -3.0],
        ),
    };
    let local_tangent_steps: &[f32] = &[0.0, 0.35, -0.35, 0.8, -0.8];
    let local_normal_steps: &[f32] = &[0.0, 0.2, -0.2, 0.45, -0.45];

    for (anchor_x, anchor_y, dir_x, dir_y) in anchors {
        let normal_x = -dir_y;
        let normal_y = dir_x;
        let step_n = if normal_x.abs() > normal_y.abs() {
            label_w + label_pad_x
        } else {
            label_h + label_pad_y
        };
        let step_t = if dir_x.abs() > dir_y.abs() {
            label_w + label_pad_x
        } else {
            label_h + label_pad_y
        };
        let half_w = label_w * 0.5 + label_pad_x;
        let half_h = label_h * 0.5 + label_pad_y;
        let normal_extent = normal_x.abs() * half_w + normal_y.abs() * half_h;
        for t in tangent_steps {
            let base_x = anchor_x + dir_x * step_t * *t;
            let base_y = anchor_y + dir_y * step_t * *t;
            for gap in gap_targets {
                let offset = normal_extent + *gap;
                push_candidate((base_x + normal_x * offset, base_y + normal_y * offset));
                push_candidate((base_x - normal_x * offset, base_y - normal_y * offset));
            }
        }
        for t in local_tangent_steps {
            let base_x = anchor_x + dir_x * step_t * *t;
            let base_y = anchor_y + dir_y * step_t * *t;
            for n in local_normal_steps {
                push_candidate((
                    base_x + normal_x * step_n * *n,
                    base_y + normal_y * step_n * *n,
                ));
            }
        }
    }

    candidates
}

/// Inputs shared by every label tightened in one `tighten_center_label_gaps` run.
struct TightenPass<'a> {
    kind: DiagramKind,
    bounds: Option<(f32, f32)>,
    label_pad_x: f32,
    label_pad_y: f32,
    target_gap: f32,
    soft_max_gap: f32,
    hard_max_gap: f32,
    static_obstacles: &'a Vec<Rect>,
    node_obstacle_count: usize,
    edge_obstacles: &'a [EdgeObstacle],
    edge_grid: &'a ObstacleGrid,
}

/// Inputs for scoring one tightening candidate of a single label.
struct TightenCandidateCtx<'a> {
    pass: &'a TightenPass<'a>,
    edge: &'a EdgeLayout,
    label: &'a TextBlock,
    current_center: (f32, f32),
    edge_points: &'a [(f32, f32)],
    penalty_ctx: &'a LabelPenaltyContext<'a>,
}

pub(super) fn tighten_center_label_gaps(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    bounds: Option<(f32, f32)>,
    kind: DiagramKind,
    theme: &Theme,
    label_pad_x: f32,
    label_pad_y: f32,
    locked_indices: &HashSet<usize>,
) {
    if edges
        .iter()
        .all(|edge| edge.label.is_none() || edge.label_anchor.is_none())
    {
        return;
    }

    let (target_gap, soft_max_gap, hard_max_gap) = center_label_gap_limits(kind);
    let iterations = match kind {
        DiagramKind::Flowchart => 4,
        DiagramKind::State | DiagramKind::Class => 6,
        _ => 4,
    };
    let node_obstacle_pad = center_label_node_obstacle_pad(kind, theme, label_pad_x, label_pad_y);
    let subgraph_label_pad = (theme.font_size * 0.35).max(3.0);
    let mut static_obstacles = build_label_obstacles(
        nodes,
        subgraphs,
        kind,
        theme,
        node_obstacle_pad,
        subgraph_label_pad,
    );
    if kind == DiagramKind::Flowchart {
        static_obstacles.extend(build_node_text_obstacles(
            nodes,
            (theme.font_size * 0.2).max(2.0),
        ));
    }
    let node_obstacle_count = static_obstacles.len();
    let edge_obstacle_pad = (theme.font_size * 0.35).max(label_pad_y);
    let edge_obstacles = build_edge_obstacles(edges, edge_obstacle_pad);
    let edge_obs_rects: Vec<Rect> = edge_obstacles.iter().map(|(_, r)| *r).collect();
    let edge_grid = ObstacleGrid::new(48.0, &edge_obs_rects);
    let pass = TightenPass {
        kind,
        bounds,
        label_pad_x,
        label_pad_y,
        target_gap,
        soft_max_gap,
        hard_max_gap,
        static_obstacles: &static_obstacles,
        node_obstacle_count,
        edge_obstacles: &edge_obstacles,
        edge_grid: &edge_grid,
    };

    for _ in 0..iterations {
        let mut order =
            loose_center_labels(edges, locked_indices, label_pad_x, label_pad_y, target_gap);
        if order.is_empty() {
            break;
        }
        order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut moved = false;
        for (idx, _) in order {
            if tighten_one_center_label(edges, idx, &pass) {
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

/// Unlocked labels whose own-edge gap exceeds the target, as `(edge index, gap)`.
fn loose_center_labels(
    edges: &[EdgeLayout],
    locked_indices: &HashSet<usize>,
    label_pad_x: f32,
    label_pad_y: f32,
    target_gap: f32,
) -> Vec<(usize, f32)> {
    edges
        .iter()
        .enumerate()
        .filter_map(|(idx, edge)| {
            if locked_indices.contains(&idx) {
                return None;
            }
            let (Some(label), Some(center)) = (&edge.label, edge.label_anchor) else {
                return None;
            };
            let rect = (
                center.0 - label.width * 0.5 - label_pad_x,
                center.1 - label.height * 0.5 - label_pad_y,
                label.width + 2.0 * label_pad_x,
                label.height + 2.0 * label_pad_y,
            );
            let gap = polyline_rect_distance(&edge.points, &rect);
            if gap.is_finite() && gap > target_gap + 0.3 {
                Some((idx, gap))
            } else {
                None
            }
        })
        .collect()
}

/// Try to move one label closer to its own edge. Returns `true` when the
/// label's anchor was moved (the loop's `moved = true`), `false` when the
/// label was skipped or kept (the loop's `continue` cases and no-move exit).
fn tighten_one_center_label(edges: &mut [EdgeLayout], idx: usize, pass: &TightenPass) -> bool {
    let (label_pad_x, label_pad_y) = (pass.label_pad_x, pass.label_pad_y);
    let (target_gap, soft_max_gap, hard_max_gap) =
        (pass.target_gap, pass.soft_max_gap, pass.hard_max_gap);
    let (label, current_center, edge_points) = {
        let edge = &edges[idx];
        let (Some(label), Some(center)) = (&edge.label, edge.label_anchor) else {
            return false;
        };
        (label.clone(), center, edge.points.clone())
    };
    if edge_points.len() < 2 {
        return false;
    }

    let occupied = tighten_occupied_obstacles(edges, idx, pass);
    let occupied_grid = ObstacleGrid::new(48.0, &occupied);
    let current_rect = (
        current_center.0 - label.width * 0.5 - label_pad_x,
        current_center.1 - label.height * 0.5 - label_pad_y,
        label.width + 2.0 * label_pad_x,
        label.height + 2.0 * label_pad_y,
    );
    let current_anchor = edge_label_anchor_from_point(&edges[idx], current_center)
        .unwrap_or_else(|| edge_label_anchor(&edges[idx]));
    let current_gap = polyline_rect_distance(&edge_points, &current_rect);
    let penalty_ctx = LabelPenaltyContext {
        kind: pass.kind,
        occupied: &occupied,
        occupied_grid: &occupied_grid,
        node_obstacle_count: pass.node_obstacle_count,
        edge_obstacles: pass.edge_obstacles,
        edge_grid: pass.edge_grid,
        edge_idx: idx,
        own_edge_points: &edge_points,
        bounds: pass.bounds,
    };
    let mut current_cost = label_penalties(
        current_rect,
        (current_anchor.0, current_anchor.1),
        label.width,
        label.height,
        &penalty_ctx,
    );
    current_cost.0 += center_label_gap_penalty(current_gap, target_gap, soft_max_gap, hard_max_gap);

    let candidates = center_label_tighten_candidates(
        &edges[idx],
        current_center,
        label.width,
        label.height,
        label_pad_x,
        label_pad_y,
        pass.kind,
        pass.bounds,
    );
    let mut best_center = current_center;
    let mut best_cost = current_cost;
    let mut best_gap = current_gap;
    let candidate_ctx = TightenCandidateCtx {
        pass,
        edge: &edges[idx],
        label: &label,
        current_center,
        edge_points: &edge_points,
        penalty_ctx: &penalty_ctx,
    };

    for center in candidates.iter().copied() {
        evaluate_tighten_candidate(
            &candidate_ctx,
            center,
            false,
            &mut best_center,
            &mut best_cost,
            &mut best_gap,
        );
    }
    if (best_center.0 - current_center.0).abs() <= 0.2
        && (best_center.1 - current_center.1).abs() <= 0.2
    {
        for center in candidates {
            evaluate_tighten_candidate(
                &candidate_ctx,
                center,
                true,
                &mut best_center,
                &mut best_cost,
                &mut best_gap,
            );
        }
    }

    if (best_center.0 - current_center.0).abs() <= 0.2
        && (best_center.1 - current_center.1).abs() <= 0.2
    {
        return false;
    }
    let gap_improved = best_gap + 0.05 < current_gap;
    let needs_tightening = current_gap > soft_max_gap + 0.2;
    let cost_improved = candidate_better(best_cost, current_cost);
    let acceptable = if gap_improved {
        best_cost.0 <= current_cost.0 + 0.35
    } else {
        false
    };
    if (cost_improved && (gap_improved || needs_tightening)) || acceptable {
        edges[idx].label_anchor = Some(best_center);
        return true;
    }
    false
}

/// Static obstacles plus the obstacle rects of every other placed label.
fn tighten_occupied_obstacles(edges: &[EdgeLayout], idx: usize, pass: &TightenPass) -> Vec<Rect> {
    let mut occupied = pass.static_obstacles.clone();
    for (other_idx, other) in edges.iter().enumerate() {
        if other_idx == idx {
            continue;
        }
        let (Some(other_label), Some(other_center)) = (&other.label, other.label_anchor) else {
            continue;
        };
        occupied.push(center_label_obstacle_rect(
            pass.kind,
            other_center,
            other_label.width,
            other_label.height,
            pass.label_pad_x,
            pass.label_pad_y,
        ));
    }
    occupied
}

/// Score one tightening candidate and keep it in `best_*` when it is better.
/// Candidates at the current center, or past the hard gap limit unless
/// `allow_above_hard`, are skipped.
fn evaluate_tighten_candidate(
    ctx: &TightenCandidateCtx,
    center: (f32, f32),
    allow_above_hard: bool,
    best_center: &mut (f32, f32),
    best_cost: &mut (f32, f32),
    best_gap: &mut f32,
) {
    let pass = ctx.pass;
    let label = ctx.label;
    let current_center = ctx.current_center;
    let (label_pad_x, label_pad_y) = (pass.label_pad_x, pass.label_pad_y);
    if (center.0 - current_center.0).abs() <= 0.2 && (center.1 - current_center.1).abs() <= 0.2 {
        return;
    }
    let rect = (
        center.0 - label.width * 0.5 - label_pad_x,
        center.1 - label.height * 0.5 - label_pad_y,
        label.width + 2.0 * label_pad_x,
        label.height + 2.0 * label_pad_y,
    );
    let gap = polyline_rect_distance(ctx.edge_points, &rect);
    if !allow_above_hard && gap.is_finite() && gap > pass.hard_max_gap {
        return;
    }
    let anchor = edge_label_anchor_from_point(ctx.edge, center)
        .unwrap_or_else(|| edge_label_anchor(ctx.edge));
    let mut cost = label_penalties(
        rect,
        (anchor.0, anchor.1),
        label.width,
        label.height,
        ctx.penalty_ctx,
    );
    cost.0 += center_label_gap_penalty(gap, pass.target_gap, pass.soft_max_gap, pass.hard_max_gap);
    let dx = center.0 - current_center.0;
    let dy = center.1 - current_center.1;
    cost.1 += (dx * dx + dy * dy).sqrt() / (label.width + label.height + 1.0) * 0.35;
    if candidate_better(cost, *best_cost) {
        *best_center = center;
        *best_cost = cost;
        *best_gap = gap;
    }
}

fn center_label_attachment_cap(kind: DiagramKind) -> Option<f32> {
    match kind {
        DiagramKind::Flowchart | DiagramKind::Sequence | DiagramKind::ZenUML => None,
        DiagramKind::Er => Some(12.0),
        DiagramKind::Class => Some(10.0),
        DiagramKind::State => Some(11.0),
        _ => Some(12.0),
    }
}

pub(super) fn enforce_center_label_attachment_caps(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    bounds: Option<(f32, f32)>,
    kind: DiagramKind,
    theme: &Theme,
    label_pad_x: f32,
    label_pad_y: f32,
    locked_indices: &HashSet<usize>,
) {
    let Some(max_gap) = center_label_attachment_cap(kind) else {
        return;
    };
    if edges
        .iter()
        .all(|edge| edge.label.is_none() || edge.label_anchor.is_none())
    {
        return;
    }

    let node_obstacle_pad = center_label_node_obstacle_pad(kind, theme, label_pad_x, label_pad_y);
    let subgraph_label_pad = (theme.font_size * 0.35).max(3.0);
    let static_obstacles = build_label_obstacles(
        nodes,
        subgraphs,
        kind,
        theme,
        node_obstacle_pad,
        subgraph_label_pad,
    );
    let nudge_weight = if kind == DiagramKind::Er { 0.04 } else { 0.06 };

    for _ in 0..2 {
        let current_label_rects: Vec<Option<Rect>> = edges
            .iter()
            .map(|edge| {
                let (Some(label), Some(center)) = (&edge.label, edge.label_anchor) else {
                    return None;
                };
                Some((
                    center.0 - label.width * 0.5 - label_pad_x,
                    center.1 - label.height * 0.5 - label_pad_y,
                    label.width + 2.0 * label_pad_x,
                    label.height + 2.0 * label_pad_y,
                ))
            })
            .collect();

        for (idx, edge) in edges.iter_mut().enumerate() {
            if locked_indices.contains(&idx) {
                continue;
            }
            let (Some(label), Some(center)) = (&edge.label, edge.label_anchor) else {
                continue;
            };
            let current_rect = (
                center.0 - label.width * 0.5 - label_pad_x,
                center.1 - label.height * 0.5 - label_pad_y,
                label.width + 2.0 * label_pad_x,
                label.height + 2.0 * label_pad_y,
            );
            let current_gap = polyline_rect_distance(&edge.points, &current_rect);
            let current_center_dist = point_polyline_distance(center, &edge.points);
            if !current_gap.is_finite() || !current_center_dist.is_finite() {
                continue;
            }
            if current_gap <= max_gap + 0.05 && current_center_dist <= max_gap + 0.05 {
                continue;
            }
            let Some((anchor_x, anchor_y, dir_x, dir_y)) =
                edge_label_anchor_from_point(edge, center).or(Some(edge_label_anchor(edge)))
            else {
                continue;
            };
            let normal_x = -dir_y;
            let normal_y = dir_x;
            let sign = {
                let rel_x = center.0 - anchor_x;
                let rel_y = center.1 - anchor_y;
                if rel_x * normal_x + rel_y * normal_y >= 0.0 {
                    1.0
                } else {
                    -1.0
                }
            };
            let target_gap =
                edge_target_distance(kind, label.height, label_pad_y).clamp(1.2, max_gap * 0.75);
            let offsets = [
                target_gap,
                (target_gap * 0.72).max(0.9),
                (target_gap * 1.24).min(max_gap * 0.92),
                0.0,
            ];

            let mut candidates: Vec<(f32, f32)> = Vec::new();
            for offset in offsets {
                for side in [sign, -sign] {
                    let mut cand = (
                        anchor_x + normal_x * offset * side,
                        anchor_y + normal_y * offset * side,
                    );
                    if let Some(bound) = bounds {
                        cand = clamp_label_center_to_bounds(
                            cand,
                            label.width,
                            label.height,
                            label_pad_x,
                            label_pad_y,
                            bound,
                        );
                    }
                    push_center_unique(&mut candidates, cand);
                }
            }
            push_center_unique(&mut candidates, center);
            if candidates.is_empty() {
                continue;
            }

            let mut best = center;
            let mut best_score = f32::INFINITY;
            for cand in candidates {
                let rect = (
                    cand.0 - label.width * 0.5 - label_pad_x,
                    cand.1 - label.height * 0.5 - label_pad_y,
                    label.width + 2.0 * label_pad_x,
                    label.height + 2.0 * label_pad_y,
                );
                let gap = polyline_rect_distance(&edge.points, &rect);
                let center_dist = point_polyline_distance(cand, &edge.points);
                if !gap.is_finite() {
                    continue;
                }
                let mut overlap = 0.0f32;
                for obstacle in &static_obstacles {
                    overlap += overlap_area(&rect, obstacle);
                }
                for (other_idx, other_rect_opt) in current_label_rects.iter().enumerate() {
                    if other_idx == idx {
                        continue;
                    }
                    if let Some(other_rect) = other_rect_opt {
                        overlap += overlap_area(&rect, other_rect);
                    }
                }
                if let Some(bound) = bounds {
                    overlap += outside_area(&rect, bound);
                }
                let gap_over = (gap - max_gap).max(0.0);
                let move_dx = cand.0 - center.0;
                let move_dy = cand.1 - center.1;
                let move_dist = (move_dx * move_dx + move_dy * move_dy).sqrt();
                let center_over = (center_dist - max_gap).max(0.0);
                let score = gap_over * 32.0
                    + center_over * 40.0
                    + (gap - target_gap).abs() * 0.9
                    + overlap * 0.06
                    + move_dist * nudge_weight;
                if score < best_score {
                    best_score = score;
                    best = cand;
                }
            }
            edge.label_anchor = Some(best);
        }
    }
}
