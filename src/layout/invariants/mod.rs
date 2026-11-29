use std::fmt;

use crate::ir::DiagramKind;

use super::Layout;

mod checks;
mod diagrams;
mod quality;

use checks::{
    check_anchor, check_finite_positive, check_inside_layout, check_point, check_rect,
    check_text_block, validate_flowchart_invariants, validate_sequence_invariants,
};
use diagrams::check_diagram_data;
pub use quality::{FlowchartQualityMetrics, flowchart_quality_metrics};

const EPS: f32 = 0.1;
const FLOWCHART_LABEL_ROUTE_CLEARANCE: f32 = 0.0;
const SEQUENCE_LABEL_LIFELINE_PAD_X: f32 = 4.0;
const SEQUENCE_LABEL_LIFELINE_PAD_Y: f32 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutInvariantError {
    pub path: String,
    pub message: String,
}

impl LayoutInvariantError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for LayoutInvariantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// Validate cross-cutting layout invariants that renderers rely on.
///
/// This is intentionally independent from tests so parser, CLI, fuzzers, and
/// future fallible layout APIs can share the same contract checks.
pub fn validate_layout_invariants(layout: &Layout) -> Result<(), Vec<LayoutInvariantError>> {
    let mut errors = Vec::new();

    check_finite_positive(&mut errors, "layout.width", layout.width);
    check_finite_positive(&mut errors, "layout.height", layout.height);

    check_layout_nodes(&mut errors, layout);
    check_layout_subgraphs(&mut errors, layout);
    check_layout_edges(&mut errors, layout);
    check_diagram_data(&mut errors, &layout.diagram);

    if layout.kind == DiagramKind::Flowchart {
        validate_flowchart_invariants(layout, &mut errors);
    }
    validate_sequence_invariants(layout, &mut errors);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_layout_nodes(errors: &mut Vec<LayoutInvariantError>, layout: &Layout) {
    for (id, node) in &layout.nodes {
        let path = format!("nodes[{id}]");
        check_rect(errors, &path, node.x, node.y, node.width, node.height);
        check_text_block(errors, &format!("{path}.label"), &node.label);
        if !node.hidden {
            check_inside_layout(
                errors,
                &path,
                node.x,
                node.y,
                node.width,
                node.height,
                layout,
            );
        }
    }
}

fn check_layout_subgraphs(errors: &mut Vec<LayoutInvariantError>, layout: &Layout) {
    for (idx, subgraph) in layout.subgraphs.iter().enumerate() {
        let path = format!("subgraphs[{idx}:{}]", subgraph.label);
        check_rect(
            errors,
            &path,
            subgraph.x,
            subgraph.y,
            subgraph.width,
            subgraph.height,
        );
        check_text_block(errors, &format!("{path}.label"), &subgraph.label_block);
        check_inside_layout(
            errors,
            &path,
            subgraph.x,
            subgraph.y,
            subgraph.width,
            subgraph.height,
            layout,
        );
    }
}

fn check_layout_edges(errors: &mut Vec<LayoutInvariantError>, layout: &Layout) {
    for (idx, edge) in layout.edges.iter().enumerate() {
        let path = format!("edges[{idx}:{}->{}]", edge.from, edge.to);
        if edge.points.len() < 2 {
            errors.push(LayoutInvariantError::new(
                format!("{path}.points"),
                "must contain at least two points",
            ));
        }
        for (point_idx, (x, y)) in edge.points.iter().copied().enumerate() {
            check_point(errors, &format!("{path}.points[{point_idx}]"), (x, y));
        }
        if let Some(label) = &edge.label {
            check_text_block(errors, &format!("{path}.label"), label);
            check_anchor(errors, &format!("{path}.label_anchor"), edge.label_anchor);
        }
        if let Some(label) = &edge.start_label {
            check_text_block(errors, &format!("{path}.start_label"), label);
            check_anchor(
                errors,
                &format!("{path}.start_label_anchor"),
                edge.start_label_anchor,
            );
        }
        if let Some(label) = &edge.end_label {
            check_text_block(errors, &format!("{path}.end_label"), label);
            check_anchor(
                errors,
                &format!("{path}.end_label_anchor"),
                edge.end_label_anchor,
            );
        }
    }
}
