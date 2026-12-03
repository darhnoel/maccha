//! Positions and sizes for everything in a parsed diagram, one module per diagram type.

mod architecture;
mod block;
mod c4;
pub(crate) mod dump;
mod error;
mod flowchart;
mod gantt;
mod geometry;
mod gitgraph;
mod graph_layout;
mod invariants;
mod journey;
mod kanban;
pub(crate) mod label_placement;
mod mindmap;
mod nodes;
mod pie;
mod quadrant;
pub(crate) use gantt::{gantt_bar_height, gantt_label_gap, gantt_outside_label, gantt_task_extent};
pub(crate) use quadrant::point_label_centre;
pub(crate) mod radar;
mod ranking;
mod routing;
mod sankey;
mod sequence;
mod subgraphs;
mod text;
mod timeline;
mod transform;
mod treemap;
pub(crate) mod types;
mod xychart;
use architecture::*;
use block::*;
use c4::*;
use error::*;
pub use flowchart::layered_engine::{
    LayeredEdgeSnapshot, LayeredFeedbackEdgeSnapshot, LayeredLayoutMetrics, LayeredLayoutSnapshot,
    LayeredNodeSnapshot, LayeredRankSnapshot, write_layered_layout_dump,
};
use gantt::*;
use gitgraph::*;
pub use invariants::{
    FlowchartQualityMetrics, LayoutInvariantError, flowchart_quality_metrics,
    validate_layout_invariants,
};
use journey::*;
use kanban::*;
use mindmap::*;
use pie::*;
pub(crate) use pie::{pie_label_is_outside, pie_outside_label_bump, pie_outside_label_pad_x};
use quadrant::*;
use radar::*;
use routing::*;
use sankey::*;
use sequence::*;
use subgraphs::*;
use text::*;
use timeline::*;
use treemap::*;
pub use types::*;
use xychart::*;

use crate::config::{LayoutConfig, PieRenderMode, TreemapRenderMode};
use crate::ir::{Direction, Graph};
use crate::text::metrics;
use crate::theme::{Theme, adjust_color, parse_color_to_hsl};
use graph_layout::{assign_positions, compute_flowchart_layout};
use nodes::{
    build_graph_node_layouts, build_node_layout, merge_node_style, resolve_edge_style,
    resolve_node_style,
};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;
use transform::{
    apply_direction_mirror, apply_preferred_aspect_ratio_layout, bounds_with_edges,
    bounds_without_padding, normalize_layout,
};

// Label placement padding (resolved per diagram kind).
// Minimum padding around the entire layout bounding box.
const LAYOUT_BOUNDARY_PAD: f32 = 8.0;
const PREFERRED_ASPECT_TOLERANCE: f32 = 0.02;
const PREFERRED_ASPECT_MAX_EXPANSION: f32 = 24.0;
const PREFERRED_ASPECT_MAX_PASSES: usize = 6;

// ── State diagram constants ───────────────────────────────────────────
// Start/end pseudostate markers use a constant size derived from the font
// size only. Deriving it from neighbor node heights collapsed the markers
// when short fork/join bars dragged the average down.
const STATE_MARKER_SIZE_SCALE: f32 = 0.95;
const STATE_NOTE_PAD_X_SCALE: f32 = 0.75;
const STATE_NOTE_PAD_Y_SCALE: f32 = 0.5;
const STATE_NOTE_GAP_SCALE: f32 = 0.9;
const STATE_NOTE_GAP_MIN: f32 = 10.0;
const STATE_PAD_X_SCALE: f32 = 0.9;
const STATE_PAD_Y_SCALE: f32 = 0.65;
const STATE_PAD_X_LABEL_RATIO: f32 = 0.12;
const STATE_PAD_Y_LABEL_RATIO: f32 = 0.22;

// ── Subgraph padding ─────────────────────────────────────────────────
const FLOWCHART_PAD_MAIN: f32 = 40.0;
const FLOWCHART_PAD_CROSS: f32 = 30.0;
const FLOWCHART_PORT_ROUTE_BIAS_RATIO: f32 = 0.5;
const FLOWCHART_PORT_ROUTE_BIAS_MAX_RATIO: f32 = 0.8;
const KANBAN_SUBGRAPH_PAD: f32 = 8.0;
const STATE_SUBGRAPH_BASE_PAD: f32 = 16.0;
const GENERIC_SUBGRAPH_BASE_PAD: f32 = 24.0;
const SUBGRAPH_LABEL_GAP_FLOWCHART: f32 = 6.0;
const SUBGRAPH_LABEL_GAP_KANBAN: f32 = 4.0;
const SUBGRAPH_LABEL_GAP_GENERIC: f32 = 8.0;
const STATE_SUBGRAPH_TOP_LABEL_SCALE: f32 = 0.75;
const STATE_SUBGRAPH_TOP_MIN_SCALE: f32 = 1.4;

// ── Shape size constants ─────────────────────────────────────────────
const DIAMOND_SCALE: f32 = 0.95;
const FORK_JOIN_MIN_WIDTH: f32 = 50.0;
const FORK_JOIN_HEIGHT_SCALE: f32 = 0.4;
const FORK_JOIN_MIN_HEIGHT: f32 = 8.0;
const CIRCLE_EMPTY_HEIGHT_SCALE: f32 = 1.4;
const CIRCLE_EMPTY_MIN_SIZE: f32 = 14.0;
const ROUND_RECT_WIDTH_SCALE: f32 = 1.1;
const ROUND_RECT_HEIGHT_SCALE: f32 = 1.05;
const CYLINDER_SCALE: f32 = 1.1;
const HEXAGON_WIDTH_SCALE: f32 = 1.2;
const HEXAGON_HEIGHT_SCALE: f32 = 1.1;
const TRAPEZOID_WIDTH_SCALE: f32 = 1.2;
const CLASS_MIN_HEIGHT_SCALE: f32 = 6.5;
const REQUIREMENT_MIN_WIDTH_SCALE: f32 = 9.5;
const KANBAN_MIN_WIDTH_SCALE: f32 = 11.0;
const KANBAN_MIN_HEIGHT_SCALE: f32 = 2.6;

// ── Edge label relaxation constants ──────────────────────────────────
const EDGE_LABEL_PAD_SCALE: f32 = 0.35;
const ENDPOINT_LABEL_PAD_SCALE: f32 = 0.2;
const DUAL_ENDPOINT_EXTRA_PAD_SCALE: f32 = 0.45;
const EDGE_RELAX_STEP_MIN: f32 = 24.0;
const EDGE_RELAX_GAP_TOLERANCE: f32 = 0.5;
const MAX_MAIN_GAP_FACTOR: f32 = 6.0;
const FLOWCHART_EDGE_LABEL_WRAP_TRIGGER_CHARS: usize = 34;
const FLOWCHART_EDGE_LABEL_WRAP_MAX_CHARS: usize = 18;

// ── Overlap resolution ───────────────────────────────────────────────
const OVERLAP_RESOLVE_PASSES: u32 = 6;
const OVERLAP_MIN_GAP_RATIO: f32 = 0.2;
const OVERLAP_MIN_GAP_FLOOR: f32 = 4.0;
const OVERLAP_CENTER_THRESHOLD: f32 = 0.5;

// ── Subgraph gap enforcement ─────────────────────────────────────────
const SUBGRAPH_DESIRED_GAP_RATIO: f32 = 1.6;

// ── Edge occupancy / multi-edge offset ───────────────────────────────
const MIN_NODE_SPACING_FLOOR: f32 = 16.0;
const EDGE_OCCUPANCY_CELL_RATIO: f32 = 0.6;
const MULTI_EDGE_OFFSET_RATIO: f32 = 0.35;

// ── State subgraph rank spacing boost ────────────────────────────────
const STATE_RANK_SPACING_BOOST: f32 = 25.0;

#[derive(Debug, Clone, Default)]
pub struct LayoutStageMetrics {
    pub layered_layout_us: u128,
    pub port_assignment_us: u128,
    pub edge_routing_us: u128,
    pub label_placement_us: u128,
    pub layered_layout: Option<LayeredLayoutSnapshot>,
}

impl LayoutStageMetrics {
    pub fn total_us(&self) -> u128 {
        self.layered_layout_us
            + self.port_assignment_us
            + self.edge_routing_us
            + self.label_placement_us
    }
}

pub fn compute_layout(graph: &Graph, theme: &Theme, config: &LayoutConfig) -> Layout {
    compute_layout_with_metrics(graph, theme, config).0
}

pub fn compute_layout_with_metrics(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> (Layout, LayoutStageMetrics) {
    // Layouts copy theme colours into the styles the renderer writes out.
    let theme = theme.attr_safe();
    let theme: &Theme = &theme;
    let config = config.attr_safe();
    let config: &LayoutConfig = &config;
    let graph = normalize_graph_for_layout(graph);
    let graph = graph.as_ref();
    let mut stage_metrics = LayoutStageMetrics::default();
    let mut layout = match graph.kind {
        crate::ir::DiagramKind::Sequence | crate::ir::DiagramKind::ZenUML => {
            compute_sequence_layout(graph, theme, config)
        }
        crate::ir::DiagramKind::Pie => {
            if config.pie.render_mode == PieRenderMode::Error {
                compute_pie_error_layout(graph, config)
            } else {
                compute_pie_layout(graph, theme, config)
            }
        }
        crate::ir::DiagramKind::Quadrant => compute_quadrant_layout(graph, theme, config),
        crate::ir::DiagramKind::Gantt => compute_gantt_layout(graph, theme, config),
        crate::ir::DiagramKind::Kanban => {
            compute_kanban_layout(graph, theme, config, Some(&mut stage_metrics))
        }
        crate::ir::DiagramKind::Block => compute_block_layout(graph, theme, config),
        crate::ir::DiagramKind::Sankey => compute_sankey_layout(graph, theme, config),
        crate::ir::DiagramKind::Architecture => compute_architecture_layout(graph, theme, config),
        crate::ir::DiagramKind::Radar => compute_radar_layout(graph, theme, config),
        crate::ir::DiagramKind::Treemap => {
            if config.treemap.render_mode == TreemapRenderMode::Error {
                compute_error_layout(graph, config)
            } else {
                compute_treemap_layout(graph, theme, config)
            }
        }
        crate::ir::DiagramKind::GitGraph => compute_gitgraph_layout(graph, theme, config),
        crate::ir::DiagramKind::C4 => compute_c4_layout(graph, config),
        crate::ir::DiagramKind::Mindmap => compute_mindmap_layout(graph, theme, config),
        crate::ir::DiagramKind::XYChart => compute_xychart_layout(graph, theme, config),
        crate::ir::DiagramKind::Timeline => compute_timeline_layout(graph, theme, config),
        crate::ir::DiagramKind::Journey => compute_journey_layout(graph, theme, config),
        crate::ir::DiagramKind::Class
        | crate::ir::DiagramKind::State
        | crate::ir::DiagramKind::Er
        | crate::ir::DiagramKind::Requirement
        | crate::ir::DiagramKind::Packet
        | crate::ir::DiagramKind::Flowchart => {
            compute_flowchart_layout(graph, theme, config, Some(&mut stage_metrics))
        }
    };

    layout.elements = crate::element_ids::ElementMeta::for_graph(graph);

    apply_preferred_aspect_ratio_layout(&mut layout, config);

    // Final pass: resolve all edge label positions using collision avoidance.
    let label_start = Instant::now();
    label_placement::resolve_all_label_positions(&mut layout, theme, config);
    if matches!(layout.diagram, DiagramData::Sequence(_)) {
        sequence::finalize_sequence_layout_bounds(&mut layout);
    } else if matches!(layout.diagram, DiagramData::Graph { .. }) {
        finalize_graph_label_bounds(&mut layout, config);
    }
    stage_metrics.label_placement_us = stage_metrics
        .label_placement_us
        .saturating_add(label_start.elapsed().as_micros());

    #[cfg(debug_assertions)]
    if layout.kind == crate::ir::DiagramKind::Flowchart {
        let report = flowchart::stage_validation::validate_final_layout(&layout);
        flowchart::stage_validation::debug_assert_no_geometry_debt("render-final", report);
    }

    (layout, stage_metrics)
}

fn normalize_graph_for_layout(graph: &Graph) -> Cow<'_, Graph> {
    let needs_edge_nodes = graph
        .edges
        .iter()
        .any(|edge| !graph.nodes.contains_key(&edge.from) || !graph.nodes.contains_key(&edge.to));
    let needs_sequence_nodes = matches!(
        graph.kind,
        crate::ir::DiagramKind::Sequence | crate::ir::DiagramKind::ZenUML
    ) && graph
        .sequence_participants
        .iter()
        .any(|id| !graph.nodes.contains_key(id));

    if !needs_edge_nodes && !needs_sequence_nodes {
        return Cow::Borrowed(graph);
    }

    let mut normalized = graph.clone();
    for edge in &graph.edges {
        normalized.ensure_node(&edge.from, None, None);
        normalized.ensure_node(&edge.to, None, None);
    }
    if matches!(
        graph.kind,
        crate::ir::DiagramKind::Sequence | crate::ir::DiagramKind::ZenUML
    ) {
        for id in &graph.sequence_participants {
            normalized.ensure_node(id, None, None);
        }
    }
    Cow::Owned(normalized)
}

fn include_rect_bounds(
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    *min_x = (*min_x).min(x);
    *min_y = (*min_y).min(y);
    *max_x = (*max_x).max(x + width);
    *max_y = (*max_y).max(y + height);
}

fn translate_graph_layout(layout: &mut Layout, dx: f32, dy: f32) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    for node in layout.nodes.values_mut() {
        node.x += dx;
        node.y += dy;
    }
    for subgraph in &mut layout.subgraphs {
        subgraph.x += dx;
        subgraph.y += dy;
    }
    for edge in &mut layout.edges {
        for point in &mut edge.points {
            point.0 += dx;
            point.1 += dy;
        }
        if let Some(anchor) = &mut edge.label_anchor {
            anchor.0 += dx;
            anchor.1 += dy;
        }
        if let Some(anchor) = &mut edge.start_label_anchor {
            anchor.0 += dx;
            anchor.1 += dy;
        }
        if let Some(anchor) = &mut edge.end_label_anchor {
            anchor.0 += dx;
            anchor.1 += dy;
        }
    }
    if let DiagramData::Graph { state_notes } = &mut layout.diagram {
        for note in state_notes {
            note.x += dx;
            note.y += dy;
        }
    }
}

fn finalize_graph_label_bounds(layout: &mut Layout, config: &LayoutConfig) {
    let mut min_x = 0.0f32;
    let mut min_y = 0.0f32;
    let mut max_x = layout.width;
    let mut max_y = layout.height;
    let (label_pad_x, label_pad_y) = label_placement::edge_label_padding(layout.kind, config);

    for node in layout.nodes.values() {
        include_rect_bounds(
            &mut min_x,
            &mut min_y,
            &mut max_x,
            &mut max_y,
            node.x,
            node.y,
            node.width,
            node.height,
        );
    }
    for subgraph in &layout.subgraphs {
        include_rect_bounds(
            &mut min_x,
            &mut min_y,
            &mut max_x,
            &mut max_y,
            subgraph.x,
            subgraph.y,
            subgraph.width,
            subgraph.height,
        );
    }
    for edge in &layout.edges {
        for point in &edge.points {
            min_x = min_x.min(point.0);
            min_y = min_y.min(point.1);
            max_x = max_x.max(point.0);
            max_y = max_y.max(point.1);
        }
        if let (Some(label), Some((x, y))) = (&edge.label, edge.label_anchor) {
            include_rect_bounds(
                &mut min_x,
                &mut min_y,
                &mut max_x,
                &mut max_y,
                x - label.width / 2.0 - label_pad_x,
                y - label.height / 2.0 - label_pad_y,
                label.width + label_pad_x * 2.0,
                label.height + label_pad_y * 2.0,
            );
        }
        if let (Some(label), Some((x, y))) = (&edge.start_label, edge.start_label_anchor) {
            include_rect_bounds(
                &mut min_x,
                &mut min_y,
                &mut max_x,
                &mut max_y,
                x - label.width / 2.0 - label_pad_x,
                y - label.height / 2.0 - label_pad_y,
                label.width + label_pad_x * 2.0,
                label.height + label_pad_y * 2.0,
            );
        }
        if let (Some(label), Some((x, y))) = (&edge.end_label, edge.end_label_anchor) {
            include_rect_bounds(
                &mut min_x,
                &mut min_y,
                &mut max_x,
                &mut max_y,
                x - label.width / 2.0 - label_pad_x,
                y - label.height / 2.0 - label_pad_y,
                label.width + label_pad_x * 2.0,
                label.height + label_pad_y * 2.0,
            );
        }
    }
    if let DiagramData::Graph { state_notes } = &layout.diagram {
        for note in state_notes {
            include_rect_bounds(
                &mut min_x,
                &mut min_y,
                &mut max_x,
                &mut max_y,
                note.x,
                note.y,
                note.width,
                note.height,
            );
        }
    }

    let dx = if min_x < 0.0 {
        -min_x + LAYOUT_BOUNDARY_PAD
    } else {
        0.0
    };
    let dy = if min_y < 0.0 {
        -min_y + LAYOUT_BOUNDARY_PAD
    } else {
        0.0
    };
    translate_graph_layout(layout, dx, dy);
    layout.width = (max_x + dx + LAYOUT_BOUNDARY_PAD).max(layout.width + dx);
    layout.height = (max_y + dy + LAYOUT_BOUNDARY_PAD).max(layout.height + dy);
}

#[cfg(test)]
mod tests;
