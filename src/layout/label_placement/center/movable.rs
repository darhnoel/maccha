//! Center label search for one movable edge label: candidate anchors, step
//! bands, per-candidate scoring and recording the chosen center.

use crate::ir::DiagramKind;
use crate::layout::label_placement::anchors::{
    edge_label_anchor, edge_label_anchor_at_fraction, edge_label_anchor_from_point,
    edge_segment_anchors, edge_terminal_segment_anchors, push_anchor_unique,
};
use crate::layout::label_placement::geom::{
    clamp_label_center_to_bounds, inflate_rect, point_polyline_distance, polyline_rect_distance,
};
use crate::layout::label_placement::penalties::{
    candidate_better, center_label_hard_max_gap, label_penalties,
};
use crate::layout::label_placement::{
    EdgeObstacle, FLOWCHART_LABEL_CLEARANCE_PAD, LABEL_ANCHOR_FRACTIONS,
    LABEL_EXTRA_SEGMENT_ANCHORS, LABEL_OVERLAP_WIDE_THRESHOLD, LabelPenaltyContext, ObstacleGrid,
    Rect, edge_distance_weight, edge_target_distance, flowchart_own_gap_allowed, sweep_bias,
};
use crate::layout::{EdgeLayout, TextBlock};

/// Shared, read-only inputs of the per-edge center label search.
pub(super) struct CenterLabelSetup<'a> {
    pub(super) kind: DiagramKind,
    pub(super) bounds: Option<(f32, f32)>,
    pub(super) label_pad_x: f32,
    pub(super) label_pad_y: f32,
    pub(super) step_normal_pad: f32,
    pub(super) step_tangent_pad: f32,
    pub(super) node_obstacle_count: usize,
    pub(super) edge_obstacles: &'a [EdgeObstacle],
    pub(super) edge_grid: &'a ObstacleGrid,
    pub(super) bundle_fractions: &'a [Option<f32>],
}

/// Inputs for scoring candidate centers of one label around one edge.
struct CenterCandidateCtx<'a> {
    kind: DiagramKind,
    bounds: Option<(f32, f32)>,
    label: &'a TextBlock,
    label_pad_x: f32,
    label_pad_y: f32,
    pad_w: f32,
    pad_h: f32,
    step_normal_pad: f32,
    step_tangent_pad: f32,
    edge_points: &'a [(f32, f32)],
    penalty_ctx: &'a LabelPenaltyContext<'a>,
}

/// Search the best center for one movable label, then record it as an
/// obstacle for the labels placed after it.
pub(super) fn place_movable_center_label(
    edges: &mut [EdgeLayout],
    idx: usize,
    setup: &CenterLabelSetup,
    occupied: &mut Vec<Rect>,
    occupied_grid: &mut ObstacleGrid,
) {
    let kind = setup.kind;
    let label = match edges[idx].label.clone() {
        Some(l) => l,
        None => return,
    };
    let pad_w = label.width + 2.0 * setup.label_pad_x;
    let pad_h = label.height + 2.0 * setup.label_pad_y;

    let edge = &edges[idx];
    let anchors = collect_center_label_anchors(edge, idx, setup.bundle_fractions, kind);
    let (normal_steps, tangent_steps) = center_label_step_bands(kind);
    let mut best_pos = (anchors[0].0, anchors[0].1);
    let mut best_penalty = (f32::INFINITY, f32::INFINITY);
    let center_max_gap = center_label_hard_max_gap(kind);
    let penalty_ctx = LabelPenaltyContext {
        kind,
        occupied: &*occupied,
        occupied_grid: &*occupied_grid,
        node_obstacle_count: setup.node_obstacle_count,
        edge_obstacles: setup.edge_obstacles,
        edge_grid: setup.edge_grid,
        edge_idx: idx,
        own_edge_points: &edge.points,
        bounds: setup.bounds,
    };
    let ctx = CenterCandidateCtx {
        kind,
        bounds: setup.bounds,
        label: &label,
        label_pad_x: setup.label_pad_x,
        label_pad_y: setup.label_pad_y,
        pad_w,
        pad_h,
        step_normal_pad: setup.step_normal_pad,
        step_tangent_pad: setup.step_tangent_pad,
        edge_points: &edge.points,
        penalty_ctx: &penalty_ctx,
    };
    let mut evaluated = false;
    for anchor in &anchors {
        if evaluate_center_candidates(
            &ctx,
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
            evaluate_center_candidates(
                &ctx,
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
        search_center_label_wide_bands(
            &ctx,
            &anchors,
            center_max_gap,
            &mut best_penalty,
            &mut best_pos,
        );
    }
    occupy_center_label(
        &mut edges[idx],
        &label,
        best_pos,
        setup,
        (pad_w, pad_h),
        occupied,
        occupied_grid,
    );
}

/// Candidate anchors (point plus direction) along the edge for its center label.
fn collect_center_label_anchors(
    edge: &EdgeLayout,
    idx: usize,
    bundle_fractions: &[Option<f32>],
    kind: DiagramKind,
) -> Vec<(f32, f32, f32, f32)> {
    let mut anchors: Vec<(f32, f32, f32, f32)> = Vec::new();

    if let Some((ax, ay)) = edge.label_anchor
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
    anchors
}

/// Normal and tangent step multipliers of the first search pass.
fn center_label_step_bands(kind: DiagramKind) -> (&'static [f32], &'static [f32]) {
    if kind == DiagramKind::Flowchart {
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
                0.0, 0.12, -0.12, 0.22, -0.22, 0.35, -0.35, 0.45, -0.45, 0.5, -0.5, 0.55, -0.55,
                0.6, -0.6, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0,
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
    }
}

/// Wider second search pass, run when the first pass left overlap pressure.
fn search_center_label_wide_bands(
    ctx: &CenterCandidateCtx,
    anchors: &[(f32, f32, f32, f32)],
    center_max_gap: Option<f32>,
    best_penalty: &mut (f32, f32),
    best_pos: &mut (f32, f32),
) {
    let kind = ctx.kind;
    let (normal_steps_wide, tangent_steps_wide): (&[f32], &[f32]) = if kind
        == DiagramKind::Flowchart
    {
        (
            &[
                0.6, -0.6, 1.2, -1.2, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.2, -5.2, 6.5, -6.5, 0.0,
            ],
            &[
                0.0, 0.8, -0.8, 1.6, -1.6, 2.6, -2.6, 3.8, -3.8, 5.2, -5.2, 6.6, -6.6, 8.0, -8.0,
                10.0, -10.0,
            ],
        )
    } else if kind == DiagramKind::State {
        (
            &[
                0.0, 0.45, -0.45, 0.5, -0.5, 0.55, -0.55, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0,
                -4.0, 5.0, -5.0,
            ],
            &[
                0.0, 0.12, -0.12, 0.35, -0.35, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.2, -3.2, 4.2,
                -4.2, 5.4, -5.4,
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
    for anchor in anchors {
        if evaluate_center_candidates(
            ctx,
            *anchor,
            tangent_steps_wide,
            normal_steps_wide,
            center_max_gap,
            best_penalty,
            best_pos,
        ) {
            evaluated_wide = true;
        }
    }
    if !evaluated_wide && center_max_gap.is_some() {
        for anchor in anchors {
            evaluate_center_candidates(
                ctx,
                *anchor,
                tangent_steps_wide,
                normal_steps_wide,
                None,
                best_penalty,
                best_pos,
            );
        }
    }
}

/// Score every candidate center around one anchor, keeping the best in
/// `best_penalty`/`best_pos`. Returns whether any candidate passed the
/// own-edge gap guard.
fn evaluate_center_candidates(
    ctx: &CenterCandidateCtx,
    anchor: (f32, f32, f32, f32),
    tangents: &[f32],
    normals: &[f32],
    max_own_gap: Option<f32>,
    best_penalty: &mut (f32, f32),
    best_pos: &mut (f32, f32),
) -> bool {
    let kind = ctx.kind;
    let label = ctx.label;
    let (label_pad_x, label_pad_y) = (ctx.label_pad_x, ctx.label_pad_y);
    let mut evaluated = false;
    let (anchor_x, anchor_y, dir_x, dir_y) = anchor;
    let normal_x = -dir_y;
    let normal_y = dir_x;
    let step_n = if normal_x.abs() > normal_y.abs() {
        label.width + label_pad_x + ctx.step_normal_pad
    } else {
        label.height + label_pad_y + ctx.step_normal_pad
    };
    let step_t = if dir_x.abs() > dir_y.abs() {
        label.width + label_pad_x + ctx.step_tangent_pad
    } else {
        label.height + label_pad_y + ctx.step_tangent_pad
    };
    let half_w = label.width * 0.5 + label_pad_x;
    let half_h = label.height * 0.5 + label_pad_y;
    let normal_extent = normal_x.abs() * half_w + normal_y.abs() * half_h;
    let mut score_center = |x: f32, y: f32, tangent_metric: f32, normal_metric: f32| {
        if score_center_candidate(
            ctx,
            (anchor_x, anchor_y),
            max_own_gap,
            (x, y, tangent_metric, normal_metric),
            best_penalty,
            best_pos,
        ) {
            evaluated = true;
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
}

/// Score one candidate center `(x, y, tangent_metric, normal_metric)`.
/// Returns `false` when the own-edge gap guard rejects the candidate (it is
/// then not scored), `true` once it has been scored.
fn score_center_candidate(
    ctx: &CenterCandidateCtx,
    anchor_xy: (f32, f32),
    max_own_gap: Option<f32>,
    probe: (f32, f32, f32, f32),
    best_penalty: &mut (f32, f32),
    best_pos: &mut (f32, f32),
) -> bool {
    let kind = ctx.kind;
    let label = ctx.label;
    let (label_pad_x, label_pad_y) = (ctx.label_pad_x, ctx.label_pad_y);
    let (anchor_x, anchor_y) = anchor_xy;
    let (x, y, tangent_metric, normal_metric) = probe;
    let center = if let Some(bound) = ctx.bounds {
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
        ctx.pad_w,
        ctx.pad_h,
    );
    if let Some(max_gap) = max_own_gap {
        let own_gap = polyline_rect_distance(ctx.edge_points, &rect);
        if kind == DiagramKind::Flowchart {
            if !flowchart_own_gap_allowed(own_gap, max_gap) {
                return false;
            }
        } else if own_gap.is_finite() && own_gap > max_gap {
            return false;
        }
    }
    let penalty = label_penalties(
        rect,
        (anchor_x, anchor_y),
        label.width,
        label.height,
        ctx.penalty_ctx,
    );
    let overlap_pressure = penalty.0;
    let edge_dist = point_polyline_distance(center, ctx.edge_points);
    let edge_target = edge_target_distance(kind, label.height, label_pad_y);
    let edge_dist_weight = edge_distance_weight(kind, overlap_pressure);
    let edge_dist_penalty = ((edge_dist - edge_target).max(0.0) / edge_target) * edge_dist_weight;
    let sweep_penalty = sweep_bias(kind, tangent_metric, normal_metric);
    let penalty = (penalty.0 + edge_dist_penalty + sweep_penalty, penalty.1);
    if candidate_better(penalty, *best_penalty) {
        *best_penalty = penalty;
        *best_pos = center;
    }
    true
}

/// Clamp the chosen center, store it on the edge and add its rect to the
/// occupied obstacles.
fn occupy_center_label(
    edge: &mut EdgeLayout,
    label: &TextBlock,
    best_pos: (f32, f32),
    setup: &CenterLabelSetup,
    (pad_w, pad_h): (f32, f32),
    occupied: &mut Vec<Rect>,
    occupied_grid: &mut ObstacleGrid,
) {
    let (kind, label_pad_x, label_pad_y) = (setup.kind, setup.label_pad_x, setup.label_pad_y);
    let clamped_pos = if let Some(bound) = setup.bounds {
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
    edge.label_anchor = Some(clamped_pos);
}
