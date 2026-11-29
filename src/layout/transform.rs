use super::{
    DiagramData, EdgeLayout, LAYOUT_BOUNDARY_PAD, Layout, NodeLayout,
    PREFERRED_ASPECT_MAX_EXPANSION, PREFERRED_ASPECT_MAX_PASSES, PREFERRED_ASPECT_TOLERANCE,
    SubgraphLayout,
};
use crate::config::LayoutConfig;
use crate::ir::Direction;
use std::collections::BTreeMap;

pub(super) fn bounds_without_padding(
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
) -> (f32, f32) {
    bounds_with_edges(nodes, subgraphs, &[])
}

pub(in crate::layout) fn bounds_with_edges(
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    edges: &[EdgeLayout],
) -> (f32, f32) {
    let mut max_x: f32 = 0.0;
    let mut max_y: f32 = 0.0;
    for node in nodes.values() {
        max_x = max_x.max(node.x + node.width);
        max_y = max_y.max(node.y + node.height);
    }
    for sub in subgraphs {
        let invisible_region = sub.label.trim().is_empty()
            && sub.style.stroke.as_deref() == Some("none")
            && sub.style.fill.as_deref() == Some("none");
        if invisible_region {
            continue;
        }
        max_x = max_x.max(sub.x + sub.width);
        max_y = max_y.max(sub.y + sub.height);
    }
    // Also include edge points - routing can place waypoints outside node bounds
    for edge in edges {
        for point in &edge.points {
            max_x = max_x.max(point.0);
            max_y = max_y.max(point.1);
        }
    }
    (max_x, max_y)
}

pub(super) fn apply_preferred_aspect_ratio_layout(layout: &mut Layout, config: &LayoutConfig) {
    let Some(target_ratio) = config
        .preferred_aspect_ratio
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    else {
        return;
    };
    if !matches!(layout.diagram, DiagramData::Graph { .. }) {
        return;
    }

    // Scaling moves node origins but not node sizes, which would detach edge
    // endpoints from their node boundaries. Record each endpoint's offset
    // relative to its node rect so it can be re-anchored after scaling.
    let endpoint_anchors: Vec<(Option<(f32, f32)>, Option<(f32, f32)>)> = layout
        .edges
        .iter()
        .map(|edge| {
            let start = layout.nodes.get(&edge.from).and_then(|node| {
                edge.points
                    .first()
                    .map(|point| (point.0 - node.x, point.1 - node.y))
            });
            let end = layout.nodes.get(&edge.to).and_then(|node| {
                edge.points
                    .last()
                    .map(|point| (point.0 - node.x, point.1 - node.y))
            });
            (start, end)
        })
        .collect();

    let mut total_scale_x = 1.0f32;
    let mut total_scale_y = 1.0f32;
    for _ in 0..PREFERRED_ASPECT_MAX_PASSES {
        let (width, height) = graph_layout_dimensions(layout);
        let current_ratio = width / height;
        if (current_ratio - target_ratio).abs() <= PREFERRED_ASPECT_TOLERANCE {
            break;
        }

        let mut scale_x = 1.0f32;
        let mut scale_y = 1.0f32;
        if current_ratio < target_ratio {
            let remaining = (PREFERRED_ASPECT_MAX_EXPANSION / total_scale_x).max(1.0);
            scale_x = (target_ratio / current_ratio).min(remaining);
        } else {
            let remaining = (PREFERRED_ASPECT_MAX_EXPANSION / total_scale_y).max(1.0);
            scale_y = (current_ratio / target_ratio).min(remaining);
        }
        if (scale_x - 1.0).abs() <= 1e-3 && (scale_y - 1.0).abs() <= 1e-3 {
            break;
        }

        scale_graph_geometry(layout, scale_x, scale_y);
        total_scale_x *= scale_x;
        total_scale_y *= scale_y;
    }

    if total_scale_x != 1.0 || total_scale_y != 1.0 {
        reanchor_edge_endpoints(layout, &endpoint_anchors);
    }

    let (width, height) = graph_layout_dimensions(layout);
    layout.width = width;
    layout.height = height;
}

/// Restore edge endpoints to their pre-scale offsets relative to their node
/// rects so they stay attached to node boundaries after aspect scaling.
/// Adjacent points are nudged to keep the first/last segments axis-aligned
/// when they were axis-aligned before.
fn reanchor_edge_endpoints(
    layout: &mut Layout,
    endpoint_anchors: &[(Option<(f32, f32)>, Option<(f32, f32)>)],
) {
    for (edge_idx, edge) in layout.edges.iter_mut().enumerate() {
        let Some((start_anchor, end_anchor)) = endpoint_anchors.get(edge_idx) else {
            continue;
        };
        let point_count = edge.points.len();
        if point_count < 2 {
            continue;
        }
        if let (Some((dx, dy)), Some(node)) = (start_anchor, layout.nodes.get(&edge.from)) {
            let target = (node.x + dx, node.y + dy);
            let old = edge.points[0];
            edge.points[0] = target;
            // Keep the leading segment axis-aligned. Interior points only:
            // the far endpoint of a 2-point edge is re-anchored separately.
            if point_count > 2 {
                let next = edge.points[1];
                if (next.0 - old.0).abs() <= 1e-3 {
                    edge.points[1].0 = target.0;
                } else if (next.1 - old.1).abs() <= 1e-3 {
                    edge.points[1].1 = target.1;
                }
            }
        }
        if let (Some((dx, dy)), Some(node)) = (end_anchor, layout.nodes.get(&edge.to)) {
            let target = (node.x + dx, node.y + dy);
            let old = edge.points[point_count - 1];
            edge.points[point_count - 1] = target;
            if point_count > 2 {
                let prev = edge.points[point_count - 2];
                if (prev.0 - old.0).abs() <= 1e-3 {
                    edge.points[point_count - 2].0 = target.0;
                } else if (prev.1 - old.1).abs() <= 1e-3 {
                    edge.points[point_count - 2].1 = target.1;
                }
            }
        }
    }
}

fn scale_graph_geometry(layout: &mut Layout, scale_x: f32, scale_y: f32) {
    for node in layout.nodes.values_mut() {
        node.x *= scale_x;
        node.y *= scale_y;
    }
    for edge in &mut layout.edges {
        for point in &mut edge.points {
            point.0 *= scale_x;
            point.1 *= scale_y;
        }
        if let Some(anchor) = edge.label_anchor.as_mut() {
            anchor.0 *= scale_x;
            anchor.1 *= scale_y;
        }
        if let Some(anchor) = edge.start_label_anchor.as_mut() {
            anchor.0 *= scale_x;
            anchor.1 *= scale_y;
        }
        if let Some(anchor) = edge.end_label_anchor.as_mut() {
            anchor.0 *= scale_x;
            anchor.1 *= scale_y;
        }
    }
    for sub in &mut layout.subgraphs {
        sub.x *= scale_x;
        sub.y *= scale_y;
        sub.width *= scale_x;
        sub.height *= scale_y;
    }
    if let DiagramData::Graph { state_notes } = &mut layout.diagram {
        for note in state_notes {
            note.x *= scale_x;
            note.y *= scale_y;
        }
    }
}

fn graph_layout_dimensions(layout: &Layout) -> (f32, f32) {
    let (mut max_x, mut max_y) = bounds_with_edges(&layout.nodes, &layout.subgraphs, &layout.edges);
    if let DiagramData::Graph { state_notes } = &layout.diagram {
        for note in state_notes {
            max_x = max_x.max(note.x + note.width);
            max_y = max_y.max(note.y + note.height);
        }
    }
    (
        (max_x + LAYOUT_BOUNDARY_PAD).max(1.0),
        (max_y + LAYOUT_BOUNDARY_PAD).max(1.0),
    )
}

pub(in crate::layout) fn apply_direction_mirror(
    direction: Direction,
    nodes: &mut BTreeMap<String, NodeLayout>,
    edges: &mut [EdgeLayout],
    subgraphs: &mut [SubgraphLayout],
) {
    let (max_x, max_y) = bounds_without_padding(nodes, subgraphs);
    if matches!(direction, Direction::RightLeft) {
        for node in nodes.values_mut() {
            node.x = max_x - node.x - node.width;
        }
        for edge in edges.iter_mut() {
            for point in edge.points.iter_mut() {
                point.0 = max_x - point.0;
            }
            if let Some(anchor) = edge.label_anchor.as_mut() {
                anchor.0 = max_x - anchor.0;
            }
            if let Some(anchor) = edge.start_label_anchor.as_mut() {
                anchor.0 = max_x - anchor.0;
            }
            if let Some(anchor) = edge.end_label_anchor.as_mut() {
                anchor.0 = max_x - anchor.0;
            }
        }
        for sub in subgraphs.iter_mut() {
            sub.x = max_x - sub.x - sub.width;
        }
    }
    if matches!(direction, Direction::BottomTop) {
        for node in nodes.values_mut() {
            node.y = max_y - node.y - node.height;
        }
        for edge in edges.iter_mut() {
            for point in edge.points.iter_mut() {
                point.1 = max_y - point.1;
            }
            if let Some(anchor) = edge.label_anchor.as_mut() {
                anchor.1 = max_y - anchor.1;
            }
            if let Some(anchor) = edge.start_label_anchor.as_mut() {
                anchor.1 = max_y - anchor.1;
            }
            if let Some(anchor) = edge.end_label_anchor.as_mut() {
                anchor.1 = max_y - anchor.1;
            }
        }
        for sub in subgraphs.iter_mut() {
            sub.y = max_y - sub.y - sub.height;
        }
    }
}

pub(in crate::layout) fn normalize_layout(
    nodes: &mut BTreeMap<String, NodeLayout>,
    edges: &mut [EdgeLayout],
    subgraphs: &mut [SubgraphLayout],
) {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    for node in nodes.values() {
        min_x = min_x.min(node.x);
        min_y = min_y.min(node.y);
    }
    for sub in subgraphs.iter() {
        min_x = min_x.min(sub.x);
        min_y = min_y.min(sub.y);
    }
    // Also check edge points - routing can place waypoints outside node bounds
    for edge in edges.iter() {
        for point in &edge.points {
            min_x = min_x.min(point.0);
            min_y = min_y.min(point.1);
        }
    }

    if !min_x.is_finite() || !min_y.is_finite() {
        return;
    }
    let padding = LAYOUT_BOUNDARY_PAD;
    let shift_x = padding - min_x;
    let shift_y = padding - min_y;

    if shift_x.abs() < 1e-3 && shift_y.abs() < 1e-3 {
        return;
    }

    for node in nodes.values_mut() {
        node.x += shift_x;
        node.y += shift_y;
    }
    for edge in edges.iter_mut() {
        for point in edge.points.iter_mut() {
            point.0 += shift_x;
            point.1 += shift_y;
        }
        if let Some(anchor) = edge.label_anchor.as_mut() {
            anchor.0 += shift_x;
            anchor.1 += shift_y;
        }
        if let Some(anchor) = edge.start_label_anchor.as_mut() {
            anchor.0 += shift_x;
            anchor.1 += shift_y;
        }
        if let Some(anchor) = edge.end_label_anchor.as_mut() {
            anchor.0 += shift_x;
            anchor.1 += shift_y;
        }
    }
    for sub in subgraphs.iter_mut() {
        sub.x += shift_x;
        sub.y += shift_y;
    }
}
