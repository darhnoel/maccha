use super::{geometry::segments_intersect, routing::segment_intersects_rect, *};
use crate::ir::{Direction, Graph, NodeShape};
use crate::layout::ranking::rank_edges_for_manual_layout;
use crate::parser::parse_mermaid;

mod basics;
mod c4_rows;
mod c4_shapes;
mod edge_routes;
mod fixtures;
mod gitgraph;
pub(in crate::layout) mod pair_prune_cases;
mod quadrant;
mod sankey;
mod state_markers;

fn point_inside_node_strict(node: &NodeLayout, point: (f32, f32)) -> bool {
    let eps = 0.5;
    if node.shape == NodeShape::Diamond {
        let cx = node.x + node.width * 0.5;
        let cy = node.y + node.height * 0.5;
        let rx = (node.width * 0.5 - eps).max(1.0);
        let ry = (node.height * 0.5 - eps).max(1.0);
        (point.0 - cx).abs() / rx + (point.1 - cy).abs() / ry < 1.0
    } else {
        point.0 > node.x + eps
            && point.0 < node.x + node.width - eps
            && point.1 > node.y + eps
            && point.1 < node.y + node.height - eps
    }
}

fn segment_hits_node_interior(a: (f32, f32), b: (f32, f32), node: &NodeLayout) -> bool {
    let steps = (((b.0 - a.0).hypot(b.1 - a.1) / 4.0).ceil() as usize).max(1);
    (1..steps).any(|i| {
        let t = i as f32 / steps as f32;
        point_inside_node_strict(node, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
    })
}

fn endpoint_reenters_node(points: &[(f32, f32)], node: &NodeLayout, is_source: bool) -> bool {
    if points.len() < 3 {
        return false;
    }
    let last_segment_idx = points.len().saturating_sub(2);
    points.windows(2).enumerate().any(|(idx, segment)| {
        let allowed_endpoint_stub = if is_source {
            idx == 0
        } else {
            idx == last_segment_idx
        };
        !allowed_endpoint_stub && segment_hits_node_interior(segment[0], segment[1], node)
    })
}

fn labeled_layout_edge() -> EdgeLayout {
    let label = || TextBlock {
        lines: vec!["long measured label".to_string()],
        width: 120.0,
        height: 20.0,
    };
    EdgeLayout {
        from: "A".to_string(),
        to: "B".to_string(),
        label: Some(label()),
        start_label: Some(label()),
        end_label: Some(label()),
        label_anchor: Some((10.0, 20.0)),
        start_label_anchor: Some((-30.0, -20.0)),
        end_label_anchor: Some((70.0, 60.0)),
        points: vec![(0.0, 0.0), (40.0, 40.0)],
        directed: true,
        arrow_start: false,
        arrow_end: true,
        arrow_start_kind: None,
        arrow_end_kind: None,
        start_decoration: None,
        end_decoration: None,
        style: crate::ir::EdgeStyle::Solid,
        override_style: crate::ir::EdgeStyleOverride::default(),
    }
}

fn has_axis_oscillation(points: &[(f32, f32)]) -> bool {
    if points.len() < 4 {
        return false;
    }

    let mut idx = 0usize;
    while idx + 2 < points.len() {
        let a = points[idx];
        let b = points[idx + 1];
        let c = points[idx + 2];
        let same_x = (a.0 - b.0).abs() <= 1.0 && (b.0 - c.0).abs() <= 1.0;
        let same_y = (a.1 - b.1).abs() <= 1.0 && (b.1 - c.1).abs() <= 1.0;
        if same_x || same_y {
            let delta1 = if same_x { b.1 - a.1 } else { b.0 - a.0 };
            let delta2 = if same_x { c.1 - b.1 } else { c.0 - b.0 };
            if delta1.abs() > 1.0 && delta2.abs() > 1.0 && delta1.signum() != delta2.signum() {
                return true;
            }
        }
        idx += 1;
    }
    false
}

fn make_node(id: &str, x: f32, y: f32, width: f32, height: f32) -> NodeLayout {
    NodeLayout {
        id: id.to_string(),
        x,
        y,
        width,
        height,
        label: TextBlock {
            lines: vec![String::new()],
            width: 0.0,
            height: 0.0,
        },
        shape: crate::ir::NodeShape::Rectangle,
        style: crate::ir::NodeStyle::default(),
        link: None,
        anchor_subgraph: None,
        hidden: false,
        icon: None,
    }
}

fn make_edge(from: &str, to: &str, style: crate::ir::EdgeStyle) -> crate::ir::Edge {
    crate::ir::Edge {
        id: None,
        from: from.to_string(),
        to: to.to_string(),
        label: None,
        start_label: None,
        end_label: None,
        directed: true,
        arrow_start: false,
        arrow_end: true,
        arrow_start_kind: None,
        arrow_end_kind: None,
        start_decoration: None,
        end_decoration: None,
        style,
    }
}

/// Copy of the dense-graph generator in `benches/renderer.rs`, shared by the
/// equivalence tests of the dense routing work.
#[cfg(test)]
pub(in crate::layout) fn dense_flowchart_source(nodes: usize, extra_edges: usize) -> String {
    let mut out = String::from("flowchart LR\n");
    if nodes == 0 {
        return out;
    }
    for i in 0..nodes {
        out.push_str(&format!("  N{}[Node {}]\n", i, i));
    }
    for i in 0..nodes.saturating_sub(1) {
        out.push_str(&format!("  N{} --> N{}\n", i, i + 1));
    }
    let mut count = 0usize;
    for i in 0..nodes {
        for j in (i + 2)..nodes {
            if count >= extra_edges {
                break;
            }
            out.push_str(&format!("  N{} --> N{}\n", i, j));
            count += 1;
        }
        if count >= extra_edges {
            break;
        }
    }
    out
}

#[test]
fn dense_flowchart_source_matches_bench_shape() {
    let src = dense_flowchart_source(80, 320);
    assert_eq!(src.matches(" --> ").count(), 399);
    assert!(src.ends_with("  N4 --> N19\n"));
}
