use super::geom::{
    inflate_rect, overlap_area, point_polyline_distance, polyline_path_length,
    polyline_rect_distance, rect_gap,
};
use super::{
    EdgeObstacle, FLOWCHART_LABEL_CLEARANCE_PAD, FLOWCHART_LABEL_SOFT_GAP,
    FLOWCHART_OWN_EDGE_HARD_MAX_GAP, FLOWCHART_OWN_EDGE_HARD_MAX_GAP_WEIGHT,
    FLOWCHART_OWN_EDGE_SOFT_MAX_GAP, FLOWCHART_OWN_EDGE_SOFT_MAX_GAP_WEIGHT,
    FlowchartCenterLabelEntry, OWN_EDGE_GAP_TARGET_FLOWCHART, ObstacleGrid, Rect,
    edge_target_distance,
};
use crate::ir::DiagramKind;

pub(super) fn edge_relative_pose(points: &[(f32, f32)], center: (f32, f32)) -> Option<(f32, f32)> {
    if points.len() < 2 {
        return None;
    }
    let mut seg_lengths = Vec::with_capacity(points.len().saturating_sub(1));
    let mut total_len = 0.0f32;
    for seg in points.windows(2) {
        let dx = seg[1].0 - seg[0].0;
        let dy = seg[1].1 - seg[0].1;
        let len = (dx * dx + dy * dy).sqrt();
        seg_lengths.push(len);
        total_len += len;
    }
    if total_len <= 1e-6 {
        return None;
    }

    let mut best_dist2 = f32::INFINITY;
    let mut best_proj = (center.0, center.1);
    let mut best_t = 0.0f32;
    let mut best_prefix = 0.0f32;
    let mut best_seg_len = 1.0f32;
    let mut best_dx = 1.0f32;
    let mut best_dy = 0.0f32;
    let mut prefix = 0.0f32;
    for (seg_idx, seg) in points.windows(2).enumerate() {
        let p1 = seg[0];
        let p2 = seg[1];
        let dx = p2.0 - p1.0;
        let dy = p2.1 - p1.1;
        let seg_len = seg_lengths[seg_idx];
        if seg_len <= 1e-6 {
            continue;
        }
        let seg_len2 = seg_len * seg_len;
        let t = ((center.0 - p1.0) * dx + (center.1 - p1.1) * dy) / seg_len2;
        let t_clamped = t.clamp(0.0, 1.0);
        let proj = (p1.0 + dx * t_clamped, p1.1 + dy * t_clamped);
        let ddx = center.0 - proj.0;
        let ddy = center.1 - proj.1;
        let dist2 = ddx * ddx + ddy * ddy;
        if dist2 < best_dist2 {
            best_dist2 = dist2;
            best_proj = proj;
            best_t = t_clamped;
            best_prefix = prefix;
            best_seg_len = seg_len;
            best_dx = dx / seg_len;
            best_dy = dy / seg_len;
        }
        prefix += seg_len;
    }

    let s = ((best_prefix + best_t * best_seg_len) / total_len).clamp(0.0, 1.0);
    let nx = -best_dy;
    let ny = best_dx;
    let d = (center.0 - best_proj.0) * nx + (center.1 - best_proj.1) * ny;
    Some((s, d))
}

pub(super) fn flowchart_center_distance_limits(label_h: f32, label_pad_y: f32) -> (f32, f32, f32) {
    let target = edge_target_distance(DiagramKind::Flowchart, label_h, label_pad_y).max(2.0);
    let soft_add = (label_h * 0.18 + label_pad_y * 0.5 + 1.8).clamp(3.0, 6.0);
    let hard_add = (label_h * 0.26 + label_pad_y * 0.8 + 3.2).clamp(5.0, 10.0);
    let soft_max = target + soft_add;
    let hard_max = soft_max + hard_add;
    (target, soft_max, hard_max)
}

fn edge_nearest_segment_tangent(points: &[(f32, f32)], center: (f32, f32)) -> Option<(f32, f32)> {
    if points.len() < 2 {
        return None;
    }
    let mut best_dist2 = f32::INFINITY;
    let mut best_tangent: Option<(f32, f32)> = None;
    for seg in points.windows(2) {
        let p1 = seg[0];
        let p2 = seg[1];
        let dx = p2.0 - p1.0;
        let dy = p2.1 - p1.1;
        let seg_len2 = dx * dx + dy * dy;
        if seg_len2 <= 1e-6 {
            continue;
        }
        let t = ((center.0 - p1.0) * dx + (center.1 - p1.1) * dy) / seg_len2;
        let t_clamped = t.clamp(0.0, 1.0);
        let proj_x = p1.0 + dx * t_clamped;
        let proj_y = p1.1 + dy * t_clamped;
        let dist2 =
            (center.0 - proj_x) * (center.0 - proj_x) + (center.1 - proj_y) * (center.1 - proj_y);
        if dist2 < best_dist2 {
            best_dist2 = dist2;
            let seg_len = seg_len2.sqrt().max(1e-3);
            best_tangent = Some((dx / seg_len, dy / seg_len));
        }
    }
    best_tangent
}

pub(super) fn flowchart_pose_center_target(
    points: &[(f32, f32)],
    center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
) -> Option<f32> {
    let (tx, ty) = edge_nearest_segment_tangent(points, center)?;
    let nx = -ty;
    let ny = tx;
    let half_w = label_w * 0.5 + label_pad_x;
    let half_h = label_h * 0.5 + label_pad_y;
    let oriented_extent = nx.abs() * half_w + ny.abs() * half_h;
    let base_extent = half_h;
    let anisotropy_bonus = (oriented_extent - base_extent).max(0.0) * 0.45;
    Some(edge_target_distance(DiagramKind::Flowchart, label_h, label_pad_y) + anisotropy_bonus)
}

pub(super) fn flowchart_pose_center_hard_max(
    points: &[(f32, f32)],
    center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
) -> f32 {
    let (base_target, base_soft_max, base_hard_max) =
        flowchart_center_distance_limits(label_h, label_pad_y);
    let soft_delta = (base_soft_max - base_target).max(0.0);
    let hard_delta = (base_hard_max - base_soft_max).max(0.0);
    let target =
        flowchart_pose_center_target(points, center, label_w, label_h, label_pad_x, label_pad_y)
            .unwrap_or(base_target);
    target + soft_delta + hard_delta
}

pub(super) fn flowchart_center_label_rect(
    center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
) -> Rect {
    (
        center.0 - label_w / 2.0 - label_pad_x,
        center.1 - label_h / 2.0 - label_pad_y,
        label_w + 2.0 * label_pad_x,
        label_h + 2.0 * label_pad_y,
    )
}

pub(super) fn flowchart_center_label_obstacle_rect(
    center: (f32, f32),
    label_w: f32,
    label_h: f32,
    label_pad_x: f32,
    label_pad_y: f32,
) -> Rect {
    inflate_rect(
        flowchart_center_label_rect(center, label_w, label_h, label_pad_x, label_pad_y),
        FLOWCHART_LABEL_CLEARANCE_PAD,
    )
}

pub(super) fn push_center_unique(centers: &mut Vec<(f32, f32)>, candidate: (f32, f32)) {
    let duplicate = centers.iter().any(|center| {
        (center.0 - candidate.0).abs() <= 0.35 && (center.1 - candidate.1).abs() <= 0.35
    });
    if !duplicate {
        centers.push(candidate);
    }
}

pub(super) fn flowchart_center_label_refine_cost(
    entry: &FlowchartCenterLabelEntry,
    center: (f32, f32),
    label_pad_x: f32,
    label_pad_y: f32,
    others: &[Rect],
    fixed_obstacles: &[Rect],
    edge_obstacles: &[EdgeObstacle],
    edge_grid: &ObstacleGrid,
) -> (f32, f32) {
    let core_rect = flowchart_center_label_rect(
        center,
        entry.label_w,
        entry.label_h,
        label_pad_x,
        label_pad_y,
    );
    let obstacle_rect = flowchart_center_label_obstacle_rect(
        center,
        entry.label_w,
        entry.label_h,
        label_pad_x,
        label_pad_y,
    );
    let area = (entry.label_w * entry.label_h).max(1.0);

    let mut overlap_area_sum = 0.0f32;
    let mut overlap_count = 0u32;
    let mut near_overlap_gap_sum = 0.0f32;
    for other in others {
        let ov = overlap_area(&obstacle_rect, other);
        if ov > 0.0 {
            overlap_area_sum += ov;
            overlap_count += 1;
            continue;
        }
        let gap = rect_gap(&obstacle_rect, other);
        if gap < FLOWCHART_LABEL_SOFT_GAP {
            near_overlap_gap_sum += FLOWCHART_LABEL_SOFT_GAP - gap;
        }
    }

    let mut fixed_overlap_area = 0.0f32;
    let mut fixed_overlap_count = 0u32;
    let mut fixed_near_gap_sum = 0.0f32;
    for obstacle in fixed_obstacles {
        let ov = overlap_area(&obstacle_rect, obstacle);
        if ov > 0.0 {
            fixed_overlap_area += ov;
            fixed_overlap_count += 1;
            continue;
        }
        let gap = rect_gap(&obstacle_rect, obstacle);
        if gap < FLOWCHART_LABEL_SOFT_GAP {
            fixed_near_gap_sum += FLOWCHART_LABEL_SOFT_GAP - gap;
        }
    }

    let own_edge_dist = polyline_rect_distance(&entry.edge_points, &core_rect);
    let mut own_edge_penalty = 0.0f32;
    if let Some((s_norm, d_signed)) = edge_relative_pose(&entry.edge_points, center) {
        let s_drift = (s_norm - entry.initial_s_norm).abs();
        own_edge_penalty += s_drift * s_drift * 2.2;
        let normal_scale = (entry.label_h + 2.0 * label_pad_y).max(1.0);
        let normal_drift = (d_signed - entry.initial_d_signed).abs() / normal_scale;
        own_edge_penalty += normal_drift * normal_drift * 1.6;
    }
    if own_edge_dist.is_finite() {
        let target_gap = OWN_EDGE_GAP_TARGET_FLOWCHART.max(1e-3);
        if own_edge_dist < target_gap {
            let shortage = (target_gap - own_edge_dist) / target_gap;
            own_edge_penalty += shortage * shortage * 7.8;
            if own_edge_dist < 1.0 {
                let under = 1.0 - own_edge_dist;
                own_edge_penalty += under * under * 8.0;
            }
        } else {
            let excess = (own_edge_dist - target_gap) / target_gap;
            own_edge_penalty += excess * excess * 1.35;
            if excess > 2.0 {
                own_edge_penalty += (excess - 2.0) * 2.8;
            }
        }
        if own_edge_dist > FLOWCHART_OWN_EDGE_SOFT_MAX_GAP {
            let over = own_edge_dist - FLOWCHART_OWN_EDGE_SOFT_MAX_GAP;
            own_edge_penalty += over * over * FLOWCHART_OWN_EDGE_SOFT_MAX_GAP_WEIGHT;
        }
        if own_edge_dist > FLOWCHART_OWN_EDGE_HARD_MAX_GAP {
            let over = own_edge_dist - FLOWCHART_OWN_EDGE_HARD_MAX_GAP;
            own_edge_penalty += over * FLOWCHART_OWN_EDGE_HARD_MAX_GAP_WEIGHT;
        }
        if own_edge_dist <= 0.35 {
            own_edge_penalty += 80.0;
        }
    }
    let mut foreign_edge_overlap_area = 0.0f32;
    let mut foreign_edge_touch = false;
    let mut foreign_edge_near_gap_sum = 0.0f32;
    for edge_obs_idx in edge_grid.query(&obstacle_rect) {
        let (obs_edge_idx, obs) = edge_obstacles[edge_obs_idx];
        if obs_edge_idx == entry.edge_idx {
            continue;
        }
        let ov = overlap_area(&obstacle_rect, &obs);
        if ov > 0.0 {
            foreign_edge_overlap_area += ov;
            foreign_edge_touch = true;
            continue;
        }
        let gap = rect_gap(&obstacle_rect, &obs);
        if gap < FLOWCHART_LABEL_SOFT_GAP {
            foreign_edge_near_gap_sum += FLOWCHART_LABEL_SOFT_GAP - gap;
        }
    }
    let foreign_edge_penalty = (foreign_edge_overlap_area / area) * 48.0
        + if foreign_edge_touch { 130.0 } else { 0.0 }
        + foreign_edge_near_gap_sum * 6.5;
    let edge_center_dist = point_polyline_distance(center, &entry.edge_points);
    let (base_target, base_soft_max, base_hard_max) =
        flowchart_center_distance_limits(entry.label_h, label_pad_y);
    let edge_target = flowchart_pose_center_target(
        &entry.edge_points,
        center,
        entry.label_w,
        entry.label_h,
        label_pad_x,
        label_pad_y,
    )
    .unwrap_or(base_target);
    let center_soft_max = edge_target + (base_soft_max - base_target).max(0.0);
    let center_hard_max = center_soft_max + (base_hard_max - base_soft_max).max(0.0);
    let mut edge_center_penalty = 0.0f32;
    if edge_center_dist < edge_target {
        let shortage = (edge_target - edge_center_dist) / edge_target.max(1e-3);
        edge_center_penalty += shortage * shortage * 2.4;
    }
    if edge_center_dist > edge_target {
        let excess = (edge_center_dist - edge_target) / edge_target.max(1e-3);
        edge_center_penalty += excess * excess * 1.3;
    }
    if edge_center_dist > center_soft_max {
        let over = edge_center_dist - center_soft_max;
        edge_center_penalty += over * over * 2.8;
    }
    if edge_center_dist > center_hard_max {
        let over = edge_center_dist - center_hard_max;
        edge_center_penalty += over * 20.0;
    }
    if let Some((s_norm, d_signed)) = edge_relative_pose(&entry.edge_points, center) {
        let path_len = polyline_path_length(&entry.edge_points).max(1.0);
        let tangent_shift_px = (s_norm - entry.initial_s_norm).abs() * path_len;
        let tangent_soft_px = (entry.label_w * 0.95 + entry.label_h * 0.35 + 8.0)
            .clamp(10.0, 28.0)
            .min(path_len * 0.28 + 2.0);
        let tangent_hard_px = (tangent_soft_px * 2.2).max(tangent_soft_px + 10.0);
        if tangent_shift_px > tangent_soft_px {
            let over = tangent_shift_px - tangent_soft_px;
            edge_center_penalty += (over / tangent_soft_px.max(1.0)).powi(2) * 12.0;
        }
        if tangent_shift_px > tangent_hard_px {
            let over = tangent_shift_px - tangent_hard_px;
            edge_center_penalty += over * 0.45;
        }
        let d_shift = (d_signed - entry.initial_d_signed).abs();
        edge_center_penalty += d_shift * 0.03;
    }
    let primary = fixed_overlap_count as f32 * 130.0
        + (fixed_overlap_area / area) * 48.0
        + fixed_near_gap_sum * 6.0
        + overlap_count as f32 * 115.0
        + (overlap_area_sum / area) * 42.0
        + near_overlap_gap_sum * 5.0
        + own_edge_penalty
        + foreign_edge_penalty
        + edge_center_penalty;
    let dx = center.0 - entry.initial_center.0;
    let dy = center.1 - entry.initial_center.1;
    let drift = (dx * dx + dy * dy).sqrt() / (entry.label_w + entry.label_h + 1.0);
    (primary, drift)
}
