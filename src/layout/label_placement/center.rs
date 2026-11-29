use super::anchors::edge_label_bundle_fractions;
use super::center_deoverlap::deoverlap_flowchart_center_labels;
use super::center_pose::flowchart_center_label_rect;
use super::center_tighten::{enforce_center_label_attachment_caps, tighten_center_label_gaps};
use super::geom::{
    build_edge_obstacles, build_label_obstacles, build_node_text_obstacles,
    clamp_label_center_to_bounds, edge_path_length, inflate_rect, outside_area, overlap_area,
    segment_intersects_rect,
};
use super::{
    CenterLabelOverlapScore, FLOWCHART_LABEL_CLEARANCE_PAD, LABEL_OVERLAP_WIDE_THRESHOLD,
    ObstacleGrid, Rect, center_label_node_obstacle_pad, edge_label_padding,
};
use crate::config::LayoutConfig;
use crate::ir::DiagramKind;
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout, TextBlock};
use crate::theme::Theme;
use movable::{CenterLabelSetup, place_movable_center_label};
use std::collections::{BTreeMap, HashSet};

mod movable;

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
    let fixed_center_indices = seed_fixed_center_labels(
        edges,
        kind,
        bounds,
        label_pad_x,
        label_pad_y,
        &mut occupied,
        &mut occupied_grid,
    );

    let order = movable_center_label_order(edges, &fixed_center_indices);
    let setup = CenterLabelSetup {
        kind,
        bounds,
        label_pad_x,
        label_pad_y,
        step_normal_pad,
        step_tangent_pad,
        node_obstacle_count,
        edge_obstacles: &edge_obstacles,
        edge_grid: &edge_grid,
        bundle_fractions: &bundle_fractions,
    };
    for idx in order {
        place_movable_center_label(edges, idx, &setup, &mut occupied, &mut occupied_grid);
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
        finish_flowchart_center_labels(
            edges,
            nodes,
            subgraphs,
            bounds,
            theme,
            (label_pad_x, label_pad_y),
            &fixed_center_indices,
        );
    }
}

/// Final flowchart passes: clear labels off their own paths, keep a second
/// de-overlap result only when it lowers inter-label overlap, then clear again.
fn finish_flowchart_center_labels(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    bounds: Option<(f32, f32)>,
    theme: &Theme,
    (label_pad_x, label_pad_y): (f32, f32),
    fixed_center_indices: &HashSet<usize>,
) {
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
        fixed_center_indices,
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

/// Clamp every preset label anchor to the bounds. For non-flowchart kinds the
/// preset center becomes a fixed obstacle; returns the indices of those edges.
fn seed_fixed_center_labels(
    edges: &mut [EdgeLayout],
    kind: DiagramKind,
    bounds: Option<(f32, f32)>,
    label_pad_x: f32,
    label_pad_y: f32,
    occupied: &mut Vec<Rect>,
    occupied_grid: &mut ObstacleGrid,
) -> HashSet<usize> {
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
    fixed_center_indices
}

/// Sort movable edges by constraint level: larger labels and shorter edges
/// get first pick of placement spots.
fn movable_center_label_order(
    edges: &[EdgeLayout],
    fixed_center_indices: &HashSet<usize>,
) -> Vec<usize> {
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
    order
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
