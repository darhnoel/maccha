use super::{NodeBounds, PortTrack};
use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::geometry::{endpoint_side_for_point, side_points_outward};
use crate::layout::routing::{
    EdgePortInfo, EdgeSide, PortAxis, compress_path, port_axis, port_stub_point, routing_cell_size,
    side_is_vertical, side_slot,
};
use crate::layout::{MIN_NODE_SPACING_FLOOR, NodeLayout};
use std::collections::BTreeMap;

fn is_branching_port_shape(node: &NodeLayout) -> bool {
    matches!(
        node.shape,
        crate::ir::NodeShape::Diamond
            | crate::ir::NodeShape::Hexagon
            | crate::ir::NodeShape::Parallelogram
            | crate::ir::NodeShape::ParallelogramAlt
            | crate::ir::NodeShape::Trapezoid
            | crate::ir::NodeShape::TrapezoidAlt
            | crate::ir::NodeShape::Asymmetric
    )
}

fn opposite_side(side: EdgeSide) -> EdgeSide {
    match side {
        EdgeSide::Left => EdgeSide::Right,
        EdgeSide::Right => EdgeSide::Left,
        EdgeSide::Top => EdgeSide::Bottom,
        EdgeSide::Bottom => EdgeSide::Top,
    }
}

pub(super) fn use_axis_wide_port_track(
    node: &NodeLayout,
    side: EdgeSide,
    degree: usize,
    side_counts: [usize; 4],
) -> bool {
    if degree <= 2 {
        return false;
    }
    let axis_total = side_counts[side_slot(side)] + side_counts[side_slot(opposite_side(side))];
    if axis_total <= 2 {
        return false;
    }
    let side_count = side_counts[side_slot(side)];
    let opposite_count = side_counts[side_slot(opposite_side(side))];
    side_count > 1 || opposite_count > 1 || (is_branching_port_shape(node) && axis_total >= 3)
}

pub(super) fn port_track_for_assignment(
    node: &NodeLayout,
    side: EdgeSide,
    degree: usize,
    side_counts: [usize; 4],
) -> PortTrack {
    if use_axis_wide_port_track(node, side, degree, side_counts) {
        PortTrack::Axis(port_axis(side))
    } else {
        PortTrack::Side(side)
    }
}

pub(super) fn port_track_node_len(node: &NodeLayout, track: PortTrack) -> f32 {
    match track {
        PortTrack::Side(side) => {
            if side_is_vertical(side) {
                node.height
            } else {
                node.width
            }
        }
        PortTrack::Axis(PortAxis::X) => node.width,
        PortTrack::Axis(PortAxis::Y) => node.height,
    }
}

pub(super) fn port_track_node_start(node: &NodeLayout, track: PortTrack) -> f32 {
    match track {
        PortTrack::Side(side) => {
            if side_is_vertical(side) {
                node.y
            } else {
                node.x
            }
        }
        PortTrack::Axis(PortAxis::X) => node.x,
        PortTrack::Axis(PortAxis::Y) => node.y,
    }
}

pub(super) fn visible_node_bounds(nodes: &BTreeMap<String, NodeLayout>) -> Option<NodeBounds> {
    let mut bounds = NodeBounds {
        min_x: f32::MAX,
        max_x: f32::MIN,
        min_y: f32::MAX,
        max_y: f32::MIN,
    };
    let mut any = false;
    for node in nodes.values() {
        if node.hidden || node.anchor_subgraph.is_some() {
            continue;
        }
        any = true;
        bounds.min_x = bounds.min_x.min(node.x);
        bounds.max_x = bounds.max_x.max(node.x + node.width);
        bounds.min_y = bounds.min_y.min(node.y);
        bounds.max_y = bounds.max_y.max(node.y + node.height);
    }
    any.then_some(bounds)
}

pub(super) fn enforce_flowchart_endpoint_ports(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    edge_ports: &[EdgePortInfo],
    routed_points: &mut [Vec<(f32, f32)>],
    config: &LayoutConfig,
) {
    let stub_len = (routing_cell_size(config) * 0.6)
        .max(6.0)
        .min(config.node_spacing.max(MIN_NODE_SPACING_FLOOR) * 0.35);
    for (idx, edge) in graph.edges.iter().enumerate() {
        let Some(points) = routed_points.get_mut(idx) else {
            continue;
        };
        if points.len() < 2 {
            continue;
        }
        if edge.from == edge.to {
            if let Some(node) = nodes.get(&edge.from) {
                let start_side = endpoint_side_for_point(node, points[0]);
                if !side_points_outward(start_side, points[0], points[1]) {
                    let stub = port_stub_point(points[0], start_side, stub_len);
                    if (stub.0 - points[1].0).abs() > 0.5 || (stub.1 - points[1].1).abs() > 0.5 {
                        points.insert(1, stub);
                    }
                }
                let len = points.len();
                if len >= 2 {
                    let end = points[len - 1];
                    let prev = points[len - 2];
                    let end_side = endpoint_side_for_point(node, end);
                    if !side_points_outward(end_side, end, prev) {
                        let stub = port_stub_point(end, end_side, stub_len);
                        if (stub.0 - prev.0).abs() > 0.5 || (stub.1 - prev.1).abs() > 0.5 {
                            points.insert(len - 1, stub);
                        }
                    }
                }
                *points = compress_path(points);
            }
            continue;
        }
        let Some(port) = edge_ports.get(idx).copied() else {
            continue;
        };
        if nodes.get(&edge.from).is_some()
            && !side_points_outward(port.start_side, points[0], points[1])
        {
            let stub = port_stub_point(points[0], port.start_side, stub_len);
            if (stub.0 - points[1].0).abs() > 0.5 || (stub.1 - points[1].1).abs() > 0.5 {
                points.insert(1, stub);
            }
        }
        let len = points.len();
        if len >= 2
            && nodes.get(&edge.to).is_some()
            && !side_points_outward(port.end_side, points[len - 1], points[len - 2])
        {
            let stub = port_stub_point(points[len - 1], port.end_side, stub_len);
            if (stub.0 - points[len - 2].0).abs() > 0.5 || (stub.1 - points[len - 2].1).abs() > 0.5
            {
                points.insert(len - 1, stub);
            }
        }
        *points = compress_path(points);
    }
}
