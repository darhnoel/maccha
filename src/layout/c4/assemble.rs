//! Assembly steps of the C4 layout: the lookup indexes, the relationship
//! pass and the generic nodes and edges derived from the result.

use super::super::{C4RelLayout, C4ShapeLayout, EdgeLayout, NodeLayout, TextBlock};
use super::text::{c4_text_layout, c4_text_line_height, estimate_text_width};
use super::{c4_intersect_points, c4_route_around_shapes};
use crate::text::measure::css_font_weight;
use std::collections::BTreeMap;

/// Lookup indexes over the shapes and boundaries. The maps are only read by
/// key, and the `Vec` values keep source order.
pub(super) struct C4Index<'a> {
    pub(super) shapes_by_boundary: std::collections::HashMap<String, Vec<String>>,
    pub(super) shape_map: std::collections::HashMap<String, &'a crate::ir::C4Shape>,
    pub(super) boundaries_by_parent: std::collections::HashMap<String, Vec<String>>,
    pub(super) boundary_map: std::collections::HashMap<String, &'a crate::ir::C4Boundary>,
}

pub(super) fn build_c4_index(c4: &crate::ir::C4Data) -> C4Index<'_> {
    let mut shapes_by_boundary: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let mut shape_map: std::collections::HashMap<String, &crate::ir::C4Shape> =
        std::collections::HashMap::new();
    for shape in &c4.shapes {
        shapes_by_boundary
            .entry(shape.parent_boundary.clone())
            .or_default()
            .push(shape.id.clone());
        shape_map.insert(shape.id.clone(), shape);
    }

    let mut boundaries_by_parent: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let mut boundary_map: std::collections::HashMap<String, &crate::ir::C4Boundary> =
        std::collections::HashMap::new();
    for boundary in &c4.boundaries {
        boundaries_by_parent
            .entry(boundary.parent_boundary.clone())
            .or_default()
            .push(boundary.id.clone());
        boundary_map.insert(boundary.id.clone(), boundary);
    }
    C4Index {
        shapes_by_boundary,
        shape_map,
        boundaries_by_parent,
        boundary_map,
    }
}

/// Routes every relationship whose endpoints were both laid out, in source
/// order.
pub(super) fn layout_c4_rels(
    c4: &crate::ir::C4Data,
    conf: &crate::config::C4Config,
    shapes_out: &[C4ShapeLayout],
    fast_metrics: bool,
) -> Vec<C4RelLayout> {
    let mut rels_out = Vec::new();
    for (index, rel) in c4.rels.iter().enumerate() {
        let Some(from_shape) = shapes_out.iter().find(|s| s.id == rel.from) else {
            continue;
        };
        let Some(to_shape) = shapes_out.iter().find(|s| s.id == rel.to) else {
            continue;
        };
        // Arrows between one pair of shapes, either way, share the room
        // between the two: the k-th of n sits k/(n+1) of the way along it.
        let joins_pair = |other: &crate::ir::C4Rel| {
            (other.from == rel.from && other.to == rel.to)
                || (other.from == rel.to && other.to == rel.from)
        };
        let of_pair = c4.rels.iter().filter(|other| joins_pair(other)).count();
        let nth = c4.rels[..index]
            .iter()
            .filter(|other| joins_pair(other))
            .count();
        let fraction = (nth + 1) as f32 / (of_pair + 1) as f32;
        let (start, end) = c4_intersect_points(from_shape, to_shape, fraction);
        let label_font_size = conf.message_font_size;
        let rel_font_family = conf.message_font_family.as_str();
        let rel_weight = css_font_weight(&conf.message_font_weight);
        let rel_width = |text: &str| {
            estimate_text_width(
                text,
                label_font_size,
                rel_font_family,
                rel_weight,
                fast_metrics,
            )
        };
        let label_layout = c4_text_layout(
            &rel.label,
            label_font_size,
            0.0,
            conf.wrap,
            rel_width(&rel.label),
            c4_text_line_height(conf, label_font_size),
            rel_font_family,
            rel_weight,
            fast_metrics,
        );
        let techn_layout = rel.techn.as_ref().map(|t| {
            c4_text_layout(
                t,
                label_font_size,
                0.0,
                conf.wrap,
                rel_width(t),
                c4_text_line_height(conf, label_font_size),
                rel_font_family,
                rel_weight,
                fast_metrics,
            )
        });
        let waypoints = c4_route_around_shapes(start, end, from_shape, to_shape, shapes_out);
        // A detour leaves and arrives elsewhere than the straight arrow.
        let start = waypoints.first().copied().unwrap_or(start);
        let end = waypoints.last().copied().unwrap_or(end);
        rels_out.push(C4RelLayout {
            index,
            kind: rel.kind,
            from: rel.from.clone(),
            to: rel.to.clone(),
            label: label_layout,
            techn: techn_layout,
            start,
            end,
            waypoints,
            offset_x: rel.offset_x,
            offset_y: rel.offset_y,
            line_color: rel.line_color.clone(),
            text_color: rel.text_color.clone(),
        });
    }
    rels_out
}

/// One generic rectangular node per laid-out shape.
pub(super) fn c4_shape_nodes(shapes_out: &[C4ShapeLayout]) -> BTreeMap<String, NodeLayout> {
    let mut nodes: BTreeMap<String, NodeLayout> = BTreeMap::new();
    for shape in shapes_out {
        nodes.insert(
            shape.id.clone(),
            NodeLayout {
                id: shape.id.clone(),
                x: shape.x,
                y: shape.y,
                width: shape.width,
                height: shape.height,
                label: TextBlock {
                    lines: shape.label.lines.clone(),
                    width: shape.label.width,
                    height: shape.label.height,
                },
                shape: crate::ir::NodeShape::Rectangle,
                style: crate::ir::NodeStyle::default(),
                link: None,
                anchor_subgraph: None,
                hidden: false,
                icon: None,
            },
        );
    }
    nodes
}

/// One generic edge per laid-out relationship.
pub(super) fn c4_rel_edges(rels_out: &[C4RelLayout]) -> Vec<EdgeLayout> {
    let mut edges: Vec<EdgeLayout> = Vec::new();
    for rel in rels_out {
        edges.push(EdgeLayout {
            from: rel.from.clone(),
            to: rel.to.clone(),
            label: None,
            start_label: None,
            end_label: None,
            label_anchor: None,
            start_label_anchor: None,
            end_label_anchor: None,
            points: rel.waypoints.clone(),
            directed: rel.kind != crate::ir::C4RelKind::BiRel,
            arrow_start: false,
            arrow_end: rel.kind != crate::ir::C4RelKind::BiRel,
            arrow_start_kind: None,
            arrow_end_kind: None,
            start_decoration: None,
            end_decoration: None,
            style: crate::ir::EdgeStyle::Solid,
            override_style: crate::ir::EdgeStyleOverride::default(),
        });
    }
    edges
}
