//! The mermaid.js class names of the graph-family kinds. `docs/css.md` is
//! the contract: every name here is a row of its table, copied from
//! `tests/css/mermaid-11.16.0-classes.txt`.

use crate::element_ids::ElementMeta;
use crate::ir::{DiagramKind, EdgeStyle, EdgeStyleOverride, NodeShape, NodeStyle};
use crate::layout::NodeLayout;
use crate::render::element::{important_style, valid_class_name};

/// The class list of a node's wrapper.
pub(super) fn node_class(
    kind: DiagramKind,
    node: &NodeLayout,
    meta: &ElementMeta,
) -> Option<String> {
    let base = match kind {
        DiagramKind::Flowchart | DiagramKind::Class | DiagramKind::Er => "node default",
        DiagramKind::State if is_state_pseudo_node(node) => "node default",
        DiagramKind::State => "node statediagram-state",
        DiagramKind::Block => "node default flowchart-label",
        DiagramKind::Kanban => "node",
        DiagramKind::Mindmap => "node mindmap-node",
        _ => return None,
    };
    let mut class = base.to_string();
    if kind == DiagramKind::Flowchart {
        for name in meta.node_classes(&node.id) {
            let repeated = class.split(' ').any(|token| token == name);
            if valid_class_name(name) && !repeated {
                class.push(' ');
                class.push_str(name);
            }
        }
    }
    Some(class)
}

/// The start and end circles of a state diagram.
fn is_state_pseudo_node(node: &NodeLayout) -> bool {
    node.id.starts_with("__start_") || node.id.starts_with("__end_")
}

/// The class of the element(s) that draw a node's shape.
pub(super) fn shape_class(kind: DiagramKind, node: &NodeLayout) -> Option<&'static str> {
    let basic = matches!(
        node.shape,
        NodeShape::Rectangle | NodeShape::RoundRect | NodeShape::Stadium | NodeShape::Circle
    );
    match kind {
        DiagramKind::Flowchart if basic => Some("basic label-container"),
        DiagramKind::Flowchart => Some("label-container"),
        DiagramKind::State if node.id.starts_with("__start_") => Some("state-start"),
        DiagramKind::State if node.id.starts_with("__end_") => None,
        DiagramKind::Class | DiagramKind::State | DiagramKind::Block | DiagramKind::Kanban => {
            Some("basic label-container")
        }
        DiagramKind::Mindmap => match node.shape {
            NodeShape::Circle => Some("basic label-container"),
            NodeShape::MindmapDefault => Some("node-bkg"),
            _ => None,
        },
        DiagramKind::Packet => Some("packetBlock"),
        _ => None,
    }
}

/// The class of a node's label `<text>`.
pub(super) fn label_class(kind: DiagramKind) -> Option<&'static str> {
    match kind {
        DiagramKind::Flowchart
        | DiagramKind::Class
        | DiagramKind::Er
        | DiagramKind::State
        | DiagramKind::Block
        | DiagramKind::Kanban
        | DiagramKind::Mindmap => Some("nodeLabel"),
        DiagramKind::Packet => Some("packetLabel"),
        _ => None,
    }
}

/// The classes of a cluster's wrapper and of its title `<text>`.
pub(super) fn cluster_classes(kind: DiagramKind) -> (Option<&'static str>, Option<&'static str>) {
    match kind {
        DiagramKind::Flowchart | DiagramKind::Kanban => (Some("cluster"), Some("cluster-label")),
        DiagramKind::State => (
            Some("statediagram-state statediagram-cluster"),
            Some("cluster-label"),
        ),
        _ => (None, None),
    }
}

/// The class list of an edge's `<path>`: `edgePath` (ours, from before the
/// mermaid.js names), then mermaid's.
pub(super) fn edge_path_class(kind: DiagramKind, style: EdgeStyle) -> String {
    let link = match kind {
        DiagramKind::Flowchart | DiagramKind::Block => "flowchart-link",
        DiagramKind::Class => "relation",
        DiagramKind::Er => "relationshipLine",
        DiagramKind::State => "transition",
        DiagramKind::Mindmap => "edge",
        _ => return "edgePath".to_string(),
    };
    let thickness = match style {
        EdgeStyle::Thick => "thick",
        EdgeStyle::Solid | EdgeStyle::Dotted => "normal",
    };
    let pattern = match style {
        EdgeStyle::Dotted => "dotted",
        EdgeStyle::Solid | EdgeStyle::Thick => "solid",
    };
    format!("edgePath edge-thickness-{thickness} edge-pattern-{pattern} {link}")
}

/// The class of an edge label's wrapper.
pub(super) fn edge_label_class(kind: DiagramKind) -> Option<&'static str> {
    match kind {
        DiagramKind::Flowchart
        | DiagramKind::Class
        | DiagramKind::Er
        | DiagramKind::State
        | DiagramKind::Mindmap => Some("edgeLabel"),
        _ => None,
    }
}

/// The classes of an arrow `<marker>` and of the shape inside it.
pub(super) fn marker_classes(kind: DiagramKind) -> (Option<&'static str>, Option<&'static str>) {
    match kind {
        DiagramKind::Flowchart => (Some("marker flowchart-v2"), Some("arrowMarkerPath")),
        DiagramKind::Block => (Some("marker block"), Some("arrowMarkerPath")),
        DiagramKind::Mindmap => (Some("marker mindmap"), Some("arrowMarkerPath")),
        DiagramKind::Class => (Some("marker class"), None),
        DiagramKind::Er => (Some("marker er"), None),
        _ => (None, None),
    }
}

/// The `!important` style of a shape drawn from the user style `style`:
/// the properties the source set, in the order the attributes are written.
pub(super) fn shape_style(style: &NodeStyle) -> String {
    let width = style.stroke_width.map(|width| width.to_string());
    let pairs: Vec<(&str, &str)> = [
        ("fill", style.fill.as_deref()),
        ("stroke", style.stroke.as_deref()),
        ("stroke-width", width.as_deref()),
        ("stroke-dasharray", style.stroke_dasharray.as_deref()),
    ]
    .into_iter()
    .filter_map(|(property, value)| Some((property, value?)))
    .collect();
    important_style(&pairs)
}

/// The `!important` style of text whose colour the source set.
pub(super) fn text_style(color: Option<&str>) -> String {
    match color {
        Some(color) => important_style(&[("fill", color)]),
        None => String::new(),
    }
}

/// The `!important` style of an edge path drawn from the `linkStyle`
/// override `style`.
pub(super) fn edge_style(style: &EdgeStyleOverride) -> String {
    let width = style.stroke_width.map(|width| width.to_string());
    let pairs: Vec<(&str, &str)> = [
        ("stroke", style.stroke.as_deref()),
        ("stroke-width", width.as_deref()),
        ("stroke-dasharray", style.dasharray.as_deref()),
    ]
    .into_iter()
    .filter_map(|(property, value)| Some((property, value?)))
    .collect();
    important_style(&pairs)
}
