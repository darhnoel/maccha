use super::geom::{
    build_edge_obstacles, build_label_obstacles, clamp_label_center_to_bounds, inflate_rect,
};
use super::penalties::{candidate_better, label_penalties};
use super::{
    EndpointLabelAvoidContext, FLOWCHART_LABEL_CLEARANCE_PAD, LabelPenaltyContext, ObstacleGrid,
    Rect, edge_label_padding, endpoint_label_padding,
};
use crate::config::LayoutConfig;
use crate::ir::DiagramKind;
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout};
use crate::theme::Theme;
use std::collections::BTreeMap;

/// Resolve start/end label positions for all edges.
pub(super) fn resolve_endpoint_labels(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    bounds: Option<(f32, f32)>,
    kind: DiagramKind,
    theme: &Theme,
    config: &LayoutConfig,
) {
    let has_endpoint_labels = edges
        .iter()
        .any(|e| e.start_label.is_some() || e.end_label.is_some());
    if !has_endpoint_labels {
        return;
    }

    let (center_pad_x, center_pad_y) = edge_label_padding(kind, config);
    let node_obstacle_pad = match kind {
        DiagramKind::Class => (theme.font_size * 0.12).max(1.5),
        _ => (theme.font_size * 0.45).max(center_pad_x.max(center_pad_y)),
    };
    let edge_obstacle_pad = (theme.font_size * 0.35).max(center_pad_y);
    let subgraph_label_pad = (theme.font_size * 0.35).max(3.0);
    let (endpoint_pad_x, endpoint_pad_y) = endpoint_label_padding(kind);

    let edge_obstacles = build_edge_obstacles(edges, edge_obstacle_pad);
    let edge_obs_rects: Vec<Rect> = edge_obstacles.iter().map(|(_, r)| *r).collect();
    let endpoint_edge_grid = ObstacleGrid::new(48.0, &edge_obs_rects);

    // Start with node/subgraph obstacles + center label positions as obstacles.
    let endpoint_node_obstacle_pad = match kind {
        DiagramKind::Class => node_obstacle_pad * 0.4,
        DiagramKind::State => node_obstacle_pad * 0.65,
        _ => node_obstacle_pad,
    };
    let mut endpoint_occupied = build_label_obstacles(
        nodes,
        subgraphs,
        kind,
        theme,
        endpoint_node_obstacle_pad,
        subgraph_label_pad,
    );
    let endpoint_node_obstacle_count = endpoint_occupied.len();
    for edge in edges.iter() {
        if let (Some(label), Some((ax, ay))) = (&edge.label, edge.label_anchor) {
            let rect = (
                ax - label.width / 2.0 - center_pad_x,
                ay - label.height / 2.0 - center_pad_y,
                label.width + 2.0 * center_pad_x,
                label.height + 2.0 * center_pad_y,
            );
            let occupied_rect = if kind == DiagramKind::Flowchart {
                inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD)
            } else {
                rect
            };
            endpoint_occupied.push(occupied_rect);
        }
    }

    let end_label_offset = match kind {
        DiagramKind::Class => (theme.font_size * 0.18).max(2.8),
        DiagramKind::Flowchart => (theme.font_size * 0.75).max(9.0),
        _ => (theme.font_size * 0.6).max(8.0),
    };
    let state_font_size = if kind == DiagramKind::State {
        theme.font_size * 0.85
    } else {
        theme.font_size
    };
    let endpoint_label_scale = if kind == DiagramKind::State {
        (state_font_size / theme.font_size).min(1.0)
    } else {
        1.0
    };

    let mut endpoint_grid = ObstacleGrid::new(48.0, &endpoint_occupied);

    for idx in 0..edges.len() {
        // Start label
        if let Some(label) = edges[idx].start_label.clone() {
            let label_w = label.width * endpoint_label_scale;
            let label_h = label.height * endpoint_label_scale;
            let endpoint_avoid_ctx = EndpointLabelAvoidContext {
                kind,
                offset: end_label_offset,
                occupied: &endpoint_occupied,
                occupied_grid: &endpoint_grid,
                node_obstacle_count: endpoint_node_obstacle_count,
                edge_obstacles: &edge_obstacles,
                edge_grid: &endpoint_edge_grid,
                bounds,
            };
            if let Some((x, y)) = edge_endpoint_label_position_with_avoid(
                &edges[idx],
                idx,
                true,
                label_w,
                label_h,
                endpoint_pad_x,
                endpoint_pad_y,
                &endpoint_avoid_ctx,
            ) {
                edges[idx].start_label_anchor = Some((x, y));
                let rect = (
                    x - label_w / 2.0 - endpoint_pad_x,
                    y - label_h / 2.0 - endpoint_pad_y,
                    label_w + endpoint_pad_x * 2.0,
                    label_h + endpoint_pad_y * 2.0,
                );
                let occupied_rect = if kind == DiagramKind::Flowchart {
                    inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD)
                } else {
                    rect
                };
                endpoint_grid.insert(endpoint_occupied.len(), &occupied_rect);
                endpoint_occupied.push(occupied_rect);
            }
        }

        // End label
        if let Some(label) = edges[idx].end_label.clone() {
            let label_w = label.width * endpoint_label_scale;
            let label_h = label.height * endpoint_label_scale;
            let endpoint_avoid_ctx = EndpointLabelAvoidContext {
                kind,
                offset: end_label_offset,
                occupied: &endpoint_occupied,
                occupied_grid: &endpoint_grid,
                node_obstacle_count: endpoint_node_obstacle_count,
                edge_obstacles: &edge_obstacles,
                edge_grid: &endpoint_edge_grid,
                bounds,
            };
            if let Some((x, y)) = edge_endpoint_label_position_with_avoid(
                &edges[idx],
                idx,
                false,
                label_w,
                label_h,
                endpoint_pad_x,
                endpoint_pad_y,
                &endpoint_avoid_ctx,
            ) {
                edges[idx].end_label_anchor = Some((x, y));
                let rect = (
                    x - label_w / 2.0 - endpoint_pad_x,
                    y - label_h / 2.0 - endpoint_pad_y,
                    label_w + endpoint_pad_x * 2.0,
                    label_h + endpoint_pad_y * 2.0,
                );
                let occupied_rect = if kind == DiagramKind::Flowchart {
                    inflate_rect(rect, FLOWCHART_LABEL_CLEARANCE_PAD)
                } else {
                    rect
                };
                endpoint_grid.insert(endpoint_occupied.len(), &occupied_rect);
                endpoint_occupied.push(occupied_rect);
            }
        }
    }
}

pub(crate) fn edge_endpoint_label_position(
    edge: &EdgeLayout,
    start: bool,
    offset: f32,
) -> Option<(f32, f32)> {
    if edge.points.len() < 2 {
        return None;
    }
    let (p0, p1) = if start {
        (edge.points[0], edge.points[1])
    } else {
        (
            edge.points[edge.points.len() - 1],
            edge.points[edge.points.len() - 2],
        )
    };
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        return None;
    }
    let dir_x = dx / len;
    let dir_y = dy / len;
    let base_x = p0.0 + dir_x * offset * 1.4;
    let base_y = p0.1 + dir_y * offset * 1.4;
    let perp_x = -dir_y;
    let perp_y = dir_x;
    Some((base_x + perp_x * offset, base_y + perp_y * offset))
}

pub(super) fn edge_endpoint_label_position_with_avoid(
    edge: &EdgeLayout,
    edge_idx: usize,
    start: bool,
    label_w: f32,
    label_h: f32,
    pad_x: f32,
    pad_y: f32,
    ctx: &EndpointLabelAvoidContext<'_>,
) -> Option<(f32, f32)> {
    if edge.points.len() < 2 {
        return None;
    }
    let (p0, p1) = if start {
        (edge.points[0], edge.points[1])
    } else {
        (
            edge.points[edge.points.len() - 1],
            edge.points[edge.points.len() - 2],
        )
    };
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        return None;
    }
    let kind = ctx.kind;
    let offset = ctx.offset;
    let dir_x = dx / len;
    let dir_y = dy / len;
    let perp_x = -dir_y;
    let perp_y = dir_x;
    let anchor_along_factor = match kind {
        DiagramKind::Class => 0.55,
        DiagramKind::Flowchart => 1.4,
        DiagramKind::Requirement => 1.1,
        _ => 1.0,
    };
    let anchor_x = p0.0 + dir_x * offset * anchor_along_factor;
    let anchor_y = p0.1 + dir_y * offset * anchor_along_factor;
    let along_steps: &[f32] = match kind {
        DiagramKind::Class => &[0.0, 0.15, -0.15, 0.35, -0.35, 0.55, -0.55],
        _ => &[0.0, 0.8, -0.8, 1.6, -1.6],
    };
    let perp_steps: &[f32] = match kind {
        DiagramKind::Class => &[0.0, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.5, -1.5],
        _ => &[
            1.0, -1.0, 1.7, -1.7, 2.4, -2.4, 3.2, -3.2, 3.9, -3.9, 4.6, -4.6,
        ],
    };
    let mut best_pos = (anchor_x, anchor_y);
    let mut best_penalty = (f32::INFINITY, f32::INFINITY);
    let penalty_ctx = LabelPenaltyContext {
        kind,
        occupied: ctx.occupied,
        occupied_grid: ctx.occupied_grid,
        node_obstacle_count: ctx.node_obstacle_count,
        edge_obstacles: ctx.edge_obstacles,
        edge_grid: ctx.edge_grid,
        edge_idx,
        own_edge_points: &edge.points,
        bounds: ctx.bounds,
    };
    for &along in along_steps {
        let base_x = p0.0 + dir_x * offset * (1.4 + along);
        let base_y = p0.1 + dir_y * offset * (1.4 + along);
        for &step in perp_steps {
            let x = base_x + perp_x * offset * step;
            let y = base_y + perp_y * offset * step;
            let rect = (
                x - label_w / 2.0 - pad_x,
                y - label_h / 2.0 - pad_y,
                label_w + pad_x * 2.0,
                label_h + pad_y * 2.0,
            );
            let mut penalty =
                label_penalties(rect, (anchor_x, anchor_y), label_w, label_h, &penalty_ctx);
            // Keep endpoint labels near the endpoint along their carrying edge.
            // This prevents class/state endpoint labels from drifting deep into
            // the middle of long edges when nearby obstacles are sparse.
            let along = (x - p0.0) * dir_x + (y - p0.1) * dir_y;
            let (soft_max, under_weight, over_weight) = match kind {
                DiagramKind::Class => (offset * 0.9, 0.45, 1.2),
                DiagramKind::State => (offset * 1.3, 0.28, 0.7),
                DiagramKind::Flowchart => (offset * 2.6, 0.14, 0.28),
                _ => (offset * 1.7, 0.22, 0.45),
            };
            let under = (0.0 - along).max(0.0);
            let over = (along - soft_max).max(0.0);
            if under > 0.0 || over > 0.0 {
                let endpoint_drift_penalty = (under * under * under_weight
                    + over * over * over_weight)
                    / (label_w + label_h + 1.0).max(1.0);
                penalty.0 += endpoint_drift_penalty;
            }
            if candidate_better(penalty, best_penalty) {
                best_penalty = penalty;
                best_pos = (x, y);
            }
        }
    }
    if let Some(bound) = ctx.bounds {
        let clamped = clamp_label_center_to_bounds(best_pos, label_w, label_h, pad_x, pad_y, bound);
        return Some(clamped);
    }
    Some(best_pos)
}
