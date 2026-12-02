use std::collections::HashSet;

use crate::layout::geometry::path_intersects_rect_bounds;
use crate::layout::{C4TextLayout, DiagramData, Layout, TextBlock};

use super::{
    EPS, FLOWCHART_LABEL_ROUTE_CLEARANCE, LayoutInvariantError, SEQUENCE_LABEL_LIFELINE_PAD_X,
    SEQUENCE_LABEL_LIFELINE_PAD_Y,
};

pub(super) fn validate_flowchart_invariants(
    layout: &Layout,
    errors: &mut Vec<LayoutInvariantError>,
) {
    for (idx, left) in layout.subgraphs.iter().enumerate() {
        let left_nodes: HashSet<&str> = left.nodes.iter().map(String::as_str).collect();
        for right in layout.subgraphs.iter().skip(idx + 1) {
            if right
                .nodes
                .iter()
                .any(|node| left_nodes.contains(node.as_str()))
            {
                continue;
            }
            if rects_overlap(
                (left.x, left.y, left.width, left.height),
                (right.x, right.y, right.width, right.height),
            ) {
                errors.push(LayoutInvariantError::new(
                    "subgraphs",
                    format!(
                        "flowchart subgraphs '{}' and '{}' overlap",
                        left.label, right.label
                    ),
                ));
            }
        }
    }

    for (edge_idx, edge) in layout.edges.iter().enumerate() {
        let edge_path = format!("edges[{edge_idx}:{}->{}]", edge.from, edge.to);
        if let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) {
            let rect = centered_text_rect(anchor, label, FLOWCHART_LABEL_ROUTE_CLEARANCE);
            if path_intersects_rect(&edge.points, rect) {
                errors.push(LayoutInvariantError::new(
                    format!("{edge_path}.label"),
                    "route overlaps its own center label box",
                ));
            }
        }

        for (node_id, node) in &layout.nodes {
            if node.hidden || node_id == &edge.from || node_id == &edge.to {
                continue;
            }
            let rect = (node.x, node.y, node.width, node.height);
            if path_intersects_rect(&edge.points, rect) {
                errors.push(LayoutInvariantError::new(
                    edge_path.clone(),
                    format!("route intersects non-endpoint node '{node_id}'"),
                ));
            }
        }
    }
}

/// Whether the straight message along `points` runs across the lifeline at
/// `x`. Never for a message to oneself, which is a loop beside its lifeline.
fn message_crosses(points: &[(f32, f32)], x: f32) -> bool {
    let [(x1, _), (x2, _)] = points else {
        return false;
    };
    x > x1.min(*x2) + 1.0 && x < x1.max(*x2) - 1.0
}

pub(super) fn validate_sequence_invariants(
    layout: &Layout,
    errors: &mut Vec<LayoutInvariantError>,
) {
    let DiagramData::Sequence(seq) = &layout.diagram else {
        return;
    };
    for (edge_idx, edge) in layout.edges.iter().enumerate() {
        let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        let label_rect = centered_text_rect(
            anchor,
            label,
            SEQUENCE_LABEL_LIFELINE_PAD_X.max(SEQUENCE_LABEL_LIFELINE_PAD_Y),
        );
        for lifeline in &seq.lifelines {
            if lifeline.id == edge.from || lifeline.id == edge.to {
                continue;
            }
            // A label may lie across a lifeline its own message crosses
            // (mermaid.js draws every message label so): a label too wide
            // for the room between two lifelines has no other place over
            // its arrow. It must still keep clear of every other lifeline.
            if message_crosses(&edge.points, lifeline.x) {
                continue;
            }
            let line_rect = (
                lifeline.x - 1.5,
                lifeline.y1,
                3.0,
                lifeline.y2 - lifeline.y1,
            );
            if rects_overlap(label_rect, line_rect) {
                errors.push(LayoutInvariantError::new(
                    format!("edges[{edge_idx}:{}->{}].label", edge.from, edge.to),
                    format!("sequence label overlaps lifeline '{}'", lifeline.id),
                ));
            }
        }
    }
}

pub(super) fn check_rect(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    check_finite(errors, &format!("{path}.x"), x);
    check_finite(errors, &format!("{path}.y"), y);
    check_finite(errors, &format!("{path}.width"), width);
    check_finite(errors, &format!("{path}.height"), height);
    if width < 0.0 {
        errors.push(LayoutInvariantError::new(
            format!("{path}.width"),
            "must be non-negative",
        ));
    }
    if height < 0.0 {
        errors.push(LayoutInvariantError::new(
            format!("{path}.height"),
            "must be non-negative",
        ));
    }
}

pub(super) fn check_rect_tuple(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    rect: (f32, f32, f32, f32),
) {
    check_rect(errors, path, rect.0, rect.1, rect.2, rect.3);
}

pub(super) fn check_point(errors: &mut Vec<LayoutInvariantError>, path: &str, point: (f32, f32)) {
    check_finite(errors, &format!("{path}.x"), point.0);
    check_finite(errors, &format!("{path}.y"), point.1);
}

pub(super) fn check_sequence_label(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    label: &crate::layout::SequenceLabel,
) {
    check_point(errors, path, (label.x, label.y));
    check_text_block(errors, &format!("{path}.text"), &label.text);
}

pub(super) fn check_git_transform(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    transform: Option<&crate::layout::GitGraphTransform>,
) {
    if let Some(transform) = transform {
        for (field, value) in [
            ("translate_x", transform.translate_x),
            ("translate_y", transform.translate_y),
            ("rotate_deg", transform.rotate_deg),
            ("rotate_cx", transform.rotate_cx),
            ("rotate_cy", transform.rotate_cy),
        ] {
            check_finite(errors, &format!("{path}.{field}"), value);
        }
    }
}

pub(super) fn check_c4_text(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    text: &C4TextLayout,
) {
    check_finite(errors, &format!("{path}.width"), text.width);
    check_finite(errors, &format!("{path}.height"), text.height);
    check_finite(errors, &format!("{path}.y"), text.y);
    if text.width < 0.0 {
        errors.push(LayoutInvariantError::new(
            format!("{path}.width"),
            "must be non-negative",
        ));
    }
    if text.height < 0.0 {
        errors.push(LayoutInvariantError::new(
            format!("{path}.height"),
            "must be non-negative",
        ));
    }
}

pub(super) fn check_inside_layout(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    layout: &Layout,
) {
    if x < -EPS || y < -EPS || x + width > layout.width + EPS || y + height > layout.height + EPS {
        errors.push(LayoutInvariantError::new(
            path,
            "rectangle exceeds layout bounds",
        ));
    }
}

pub(super) fn check_text_block(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    text: &TextBlock,
) {
    check_finite(errors, &format!("{path}.width"), text.width);
    check_finite(errors, &format!("{path}.height"), text.height);
    if text.width < 0.0 {
        errors.push(LayoutInvariantError::new(
            format!("{path}.width"),
            "must be non-negative",
        ));
    }
    if text.height < 0.0 {
        errors.push(LayoutInvariantError::new(
            format!("{path}.height"),
            "must be non-negative",
        ));
    }
}

pub(super) fn check_anchor(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    anchor: Option<(f32, f32)>,
) {
    match anchor {
        Some((x, y)) => {
            check_finite(errors, &format!("{path}.x"), x);
            check_finite(errors, &format!("{path}.y"), y);
        }
        None => errors.push(LayoutInvariantError::new(
            path,
            "label is missing its anchor",
        )),
    }
}

pub(super) fn check_finite_positive(
    errors: &mut Vec<LayoutInvariantError>,
    path: &str,
    value: f32,
) {
    check_finite(errors, path, value);
    if value <= 0.0 {
        errors.push(LayoutInvariantError::new(path, "must be positive"));
    }
}

pub(super) fn check_finite(errors: &mut Vec<LayoutInvariantError>, path: &str, value: f32) {
    if !value.is_finite() {
        errors.push(LayoutInvariantError::new(path, "must be finite"));
    }
}

fn centered_text_rect(anchor: (f32, f32), text: &TextBlock, pad: f32) -> (f32, f32, f32, f32) {
    (
        anchor.0 - text.width / 2.0 - pad,
        anchor.1 - text.height / 2.0 - pad,
        text.width + pad * 2.0,
        text.height + pad * 2.0,
    )
}

fn path_intersects_rect(points: &[(f32, f32)], rect: (f32, f32, f32, f32)) -> bool {
    path_intersects_rect_bounds(points, rect)
}

fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}
