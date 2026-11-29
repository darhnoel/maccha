//! Last flowchart de-overlap pass: force-separate label pairs that still
//! overlap by moving one side of each pair.

use super::{
    DeoverlapCtx, flowchart_entry_label_overlap_score, flowchart_pair_separation_candidates,
    flowchart_path_span,
};
use crate::layout::label_placement::center_pose::{
    flowchart_center_label_obstacle_rect, flowchart_center_label_rect,
    flowchart_center_label_refine_cost, flowchart_pose_center_hard_max, push_center_unique,
};
use crate::layout::label_placement::geom::{
    overlap_area, point_polyline_distance, polyline_rect_distance,
};
use crate::layout::label_placement::penalties::candidate_better;
use crate::layout::label_placement::{
    FLOWCHART_OWN_EDGE_HARD_MAX_GAP, FlowchartCenterLabelEntry, LABEL_OVERLAP_WIDE_THRESHOLD, Rect,
    flowchart_own_gap_allowed,
};

/// Inputs for scoring the candidates of the label moved to separate one pair.
struct PairMoveCtx<'a> {
    ctx: &'a DeoverlapCtx<'a>,
    entry_snapshot: &'a FlowchartCenterLabelEntry,
    candidate_centers: &'a [(f32, f32)],
    others: &'a [Rect],
    rect_area: f32,
}

/// If overlaps still remain, force-separate conflicted pairs by selecting a
/// non-overlapping candidate for one side of the pair.
pub(super) fn separate_overlapping_flowchart_label_pairs(
    entries: &mut [FlowchartCenterLabelEntry],
    ctx: &DeoverlapCtx,
) {
    let residual_overlap =
        flowchart_entry_label_overlap_score(entries, ctx.label_pad_x, ctx.label_pad_y);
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
                    ctx.label_pad_x,
                    ctx.label_pad_y,
                )
            })
            .collect();
        let mut adjusted = false;
        // First pair (in `i`, `j`, then `[i, j]` order) whose separation moves
        // a label; this replaces the former labelled `break 'pair_search`.
        if let Some((move_idx, center)) =
            find_pair_separation_move(entries, &current_rects, use_pair_separation_candidates, ctx)
        {
            entries[move_idx].current_center = center;
            adjusted = true;
        }
        if !adjusted {
            break;
        }
    }
}

/// Scan overlapping pairs in order and return the first `(entry index, new
/// center)` that moves one side of a pair by more than 0.2 px.
fn find_pair_separation_move(
    entries: &[FlowchartCenterLabelEntry],
    current_rects: &[Rect],
    use_pair_separation_candidates: bool,
    ctx: &DeoverlapCtx,
) -> Option<(usize, (f32, f32))> {
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            if overlap_area(&current_rects[i], &current_rects[j]) <= LABEL_OVERLAP_WIDE_THRESHOLD {
                continue;
            }
            for &move_idx in &[i, j] {
                if let Some(center) = pair_separation_move(
                    entries,
                    move_idx,
                    (i, j),
                    current_rects,
                    use_pair_separation_candidates,
                    ctx,
                ) {
                    return Some((move_idx, center));
                }
            }
        }
    }
    None
}

/// Best separating center for `entries[move_idx]` against the other label of
/// the overlapping pair `(i, j)`, or `None` when it would not move the label
/// by more than 0.2 px.
fn pair_separation_move(
    entries: &[FlowchartCenterLabelEntry],
    move_idx: usize,
    (i, j): (usize, usize),
    current_rects: &[Rect],
    use_pair_separation_candidates: bool,
    ctx: &DeoverlapCtx,
) -> Option<(f32, f32)> {
    let entry_snapshot = entries[move_idx].clone();
    let blocking_rect = current_rects[if move_idx == i { j } else { i }];
    let mut candidate_centers = entry_snapshot.candidates.clone();
    if use_pair_separation_candidates {
        for center in flowchart_pair_separation_candidates(
            &entry_snapshot,
            blocking_rect,
            ctx.label_pad_x,
            ctx.label_pad_y,
            ctx.bounds,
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
    let pm = PairMoveCtx {
        ctx,
        entry_snapshot: &entry_snapshot,
        candidate_centers: &candidate_centers,
        others: &others,
        rect_area,
    };
    let mut evaluate =
        |enforce_gap_limit: bool, enforce_no_overlap: bool, enforce_center_band: bool| -> bool {
            evaluate_pair_separation_candidates(
                &pm,
                (enforce_gap_limit, enforce_no_overlap, enforce_center_band),
                &mut best_center,
                &mut best_cost,
            )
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
        return Some(center);
    }
    None
}

/// Score the pair-separation candidates allowed by `(enforce_gap_limit,
/// enforce_no_overlap, enforce_center_band)`, keeping the best in
/// `best_center`/`best_cost`. Returns whether any candidate passed the filters.
fn evaluate_pair_separation_candidates(
    pm: &PairMoveCtx,
    (enforce_gap_limit, enforce_no_overlap, enforce_center_band): (bool, bool, bool),
    best_center: &mut Option<(f32, f32)>,
    best_cost: &mut (f32, f32),
) -> bool {
    let ctx = pm.ctx;
    let entry_snapshot = pm.entry_snapshot;
    let (label_pad_x, label_pad_y) = (ctx.label_pad_x, ctx.label_pad_y);
    let mut considered = false;
    for candidate in pm.candidate_centers.iter().copied() {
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
        for other in pm.others {
            let ov = overlap_area(&obstacle_rect, other);
            if ov > LABEL_OVERLAP_WIDE_THRESHOLD {
                has_overlap = true;
                overlap_penalty += (ov / pm.rect_area) * 140.0;
            }
        }
        for obstacle in ctx.fixed_obstacles {
            let ov = overlap_area(&obstacle_rect, obstacle);
            if ov > LABEL_OVERLAP_WIDE_THRESHOLD {
                has_overlap = true;
                overlap_penalty += (ov / pm.rect_area) * 180.0;
            }
        }
        if enforce_no_overlap && has_overlap {
            continue;
        }
        if enforce_gap_limit {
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
            pm.others,
            ctx.fixed_obstacles,
            ctx.edge_obstacles,
            ctx.edge_grid,
        );
        let cost = (cost.0 + overlap_penalty, cost.1);
        if best_center.is_none() || candidate_better(cost, *best_cost) {
            *best_center = Some(candidate);
            *best_cost = cost;
        }
    }
    considered
}
