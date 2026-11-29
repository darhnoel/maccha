// Label placement and collision avoidance for edge labels.
// Moved from render.rs — all functions here work with pure geometry,
// no SVG dependency.

use super::EdgeLayout;
use crate::config::LayoutConfig;
use crate::ir::DiagramKind;
use crate::theme::Theme;
use center::resolve_center_labels;
use endpoint::resolve_endpoint_labels;
use geom::polyline_rect_distance;
use std::collections::{HashMap, HashSet};

const LABEL_OVERLAP_WIDE_THRESHOLD: f32 = 1e-4;
const LABEL_ANCHOR_FRACTIONS: [f32; 5] = [0.5, 0.35, 0.65, 0.2, 0.8];
const LABEL_ANCHOR_POS_EPS: f32 = 1.0;
const LABEL_ANCHOR_DIR_EPS: f32 = 0.02;
const LABEL_EXTRA_SEGMENT_ANCHORS: usize = 6;
const FLOWCHART_LABEL_CLEARANCE_PAD: f32 = 1.5;
const FLOWCHART_LABEL_SOFT_GAP: f32 = 6.0;

type Rect = (f32, f32, f32, f32);
type EdgeObstacle = (usize, Rect);

#[derive(Clone, Copy, Debug)]
struct CenterLabelOverlapScore {
    count: usize,
    total: f32,
    max: f32,
}

impl CenterLabelOverlapScore {
    fn improved_by(self, other: Self) -> bool {
        self.count < other.count
            || (self.count == other.count && self.max + 0.1 < other.max)
            || (self.count == other.count
                && (self.max - other.max).abs() <= 0.1
                && self.total + 0.1 < other.total)
    }
}

#[derive(Clone)]
struct FlowchartCenterLabelEntry {
    edge_idx: usize,
    label_w: f32,
    label_h: f32,
    initial_center: (f32, f32),
    initial_s_norm: f32,
    initial_d_signed: f32,
    current_center: (f32, f32),
    edge_points: Vec<(f32, f32)>,
    candidates: Vec<(f32, f32)>,
}

#[derive(Clone, Copy)]
struct FlowchartCenterCandidate {
    center: (f32, f32),
    rect: Rect,
    cost: (f32, f32),
    own_gap: f32,
    center_dist: f32,
    center_target: f32,
    center_soft_max: f32,
    center_hard_max: f32,
    fixed_overlap_count: u32,
    fixed_overlap_area: f32,
    s_norm: f32,
    d_signed: f32,
}

#[derive(Clone)]
struct FlowchartBeamState {
    assignments: Vec<(usize, usize)>,
    rects: Vec<Rect>,
    primary: f32,
    drift: f32,
}

fn edge_distance_weight(kind: DiagramKind, overlap_pressure: f32) -> f32 {
    let base = match kind {
        DiagramKind::Flowchart => 0.72,
        DiagramKind::State => 0.38,
        DiagramKind::Class => 0.24,
        _ => 0.16,
    };
    if overlap_pressure <= 0.025 {
        base
    } else if overlap_pressure <= 0.10 {
        match kind {
            DiagramKind::Flowchart => base * 0.92,
            DiagramKind::State => base * 0.80,
            _ => base * 0.55,
        }
    } else {
        match kind {
            DiagramKind::Flowchart => base * 0.68,
            DiagramKind::State => base * 0.55,
            _ => base * 0.2,
        }
    }
}

fn center_label_node_obstacle_pad(
    kind: DiagramKind,
    theme: &Theme,
    label_pad_x: f32,
    label_pad_y: f32,
) -> f32 {
    match kind {
        DiagramKind::Flowchart => (theme.font_size * 0.55)
            .max(label_pad_x.max(label_pad_y + FLOWCHART_LABEL_CLEARANCE_PAD)),
        // State labels often sit in tight transition corridors; large node
        // inflation forces labels unnaturally far from their own edges.
        DiagramKind::State => (theme.font_size * 0.22).max(label_pad_y).max(2.0),
        DiagramKind::Class => (theme.font_size * 0.28).max(label_pad_y).max(2.2),
        _ => (theme.font_size * 0.45).max(label_pad_x.max(label_pad_y)),
    }
}

fn edge_target_distance(kind: DiagramKind, label_h: f32, label_pad_y: f32) -> f32 {
    match kind {
        // For flowcharts we want labels visually attached to the carrying edge.
        // Keep them close, but with enough clearance to avoid path contact.
        DiagramKind::Flowchart => (label_h * 0.52 + label_pad_y * 0.65 + 0.4).max(4.8),
        _ => (label_h * 0.65 + label_pad_y).max(6.0),
    }
}

fn flowchart_own_gap_allowed(gap: f32, max_gap: f32) -> bool {
    gap.is_finite() && (OWN_EDGE_GAP_TARGET_FLOWCHART * 0.5..=max_gap).contains(&gap)
}

fn sweep_bias(kind: DiagramKind, tangent_step: f32, normal_step: f32) -> f32 {
    let (normal_w, tangent_w) = match kind {
        DiagramKind::Flowchart => (0.018, 0.004),
        _ => (0.010, 0.003),
    };
    normal_step.abs() * normal_w + tangent_step.abs() * tangent_w
}

pub(crate) fn edge_label_padding(kind: DiagramKind, config: &LayoutConfig) -> (f32, f32) {
    match kind {
        DiagramKind::Requirement => (
            config.requirement.edge_label_padding_x,
            config.requirement.edge_label_padding_y,
        ),
        DiagramKind::State => (3.0, 1.6),
        DiagramKind::Flowchart => (4.5, 2.2),
        _ => (4.0, 2.0),
    }
}

pub(crate) fn endpoint_label_padding(kind: DiagramKind) -> (f32, f32) {
    match kind {
        DiagramKind::State => (2.6, 1.4),
        DiagramKind::Flowchart => (3.4, 1.8),
        DiagramKind::Class => (3.2, 1.6),
        _ => (3.0, 1.6),
    }
}

/// Resolve all edge label positions using collision avoidance.
///
/// After this function returns, every edge that has a label will have
/// `label_anchor` set to `Some(...)`. Edges with `start_label` or
/// `end_label` will have `start_label_anchor`/`end_label_anchor` set.
pub fn resolve_all_label_positions(
    layout: &mut super::Layout,
    theme: &Theme,
    config: &LayoutConfig,
) {
    if layout.kind == DiagramKind::Sequence || layout.kind == DiagramKind::ZenUML {
        super::sequence::resolve_sequence_label_positions(layout, theme);
        return;
    }

    let bounds = Some((layout.width, layout.height));

    // Step 1: Resolve center labels (label_anchor).
    //
    // Flowchart center labels may need to stack outside the initial routing
    // rectangle, especially for multiple long parallel edge labels.  A graph
    // bounds finalization pass runs after label placement and grows/translates
    // the layout to include labels, so do not clamp flowchart center-label
    // candidates to the pre-label bounds here.  Endpoint labels remain bounded
    // because they are visually tied to node sides and do not benefit from
    // expanding the canvas.
    let center_bounds = if layout.kind == DiagramKind::Flowchart {
        None
    } else {
        bounds
    };
    resolve_center_labels(
        &mut layout.edges,
        &layout.nodes,
        &layout.subgraphs,
        center_bounds,
        layout.kind,
        theme,
        config,
    );
    if layout.kind == DiagramKind::Flowchart {
        move_flowchart_labels_off_own_edges(&mut layout.edges);
    }

    // Step 2: Resolve endpoint labels (start_label_anchor, end_label_anchor).
    resolve_endpoint_labels(
        &mut layout.edges,
        &layout.nodes,
        &layout.subgraphs,
        bounds,
        layout.kind,
        theme,
        config,
    );
}

fn move_flowchart_labels_off_own_edges(edges: &mut [EdgeLayout]) {
    for edge in edges {
        let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        let rect = (
            anchor.0 - label.width / 2.0,
            anchor.1 - label.height / 2.0,
            label.width,
            label.height,
        );
        if polyline_rect_distance(&edge.points, &rect) > 0.0 {
            continue;
        }
        let dy = label.height + 24.0;
        let dx = label.width * 0.5 + 24.0;
        for candidate in [
            (anchor.0, anchor.1 - dy),
            (anchor.0, anchor.1 + dy),
            (anchor.0 - dx, anchor.1),
            (anchor.0 + dx, anchor.1),
            (anchor.0 - dx, anchor.1 - dy),
            (anchor.0 + dx, anchor.1 - dy),
            (anchor.0 - dx, anchor.1 + dy),
            (anchor.0 + dx, anchor.1 + dy),
        ] {
            let candidate_rect = (
                candidate.0 - label.width / 2.0,
                candidate.1 - label.height / 2.0,
                label.width,
                label.height,
            );
            if polyline_rect_distance(&edge.points, &candidate_rect) > 0.0 {
                edge.label_anchor = Some(candidate);
                break;
            }
        }
    }
}

/// Spatial index for fast overlap queries during label placement.
struct ObstacleGrid {
    cell: f32,
    /// Maps grid cell (ix, iy) to indices into the obstacle list.
    cells: HashMap<(i32, i32), Vec<usize>>,
}

impl ObstacleGrid {
    fn new(cell: f32, rects: &[Rect]) -> Self {
        let cell = cell.max(16.0);
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, rect) in rects.iter().enumerate() {
            let x0 = (rect.0 / cell).floor() as i32;
            let y0 = (rect.1 / cell).floor() as i32;
            let x1 = ((rect.0 + rect.2) / cell).floor() as i32;
            let y1 = ((rect.1 + rect.3) / cell).floor() as i32;
            for ix in x0..=x1 {
                for iy in y0..=y1 {
                    cells.entry((ix, iy)).or_default().push(i);
                }
            }
        }
        Self { cell, cells }
    }

    /// Add a new obstacle at the given index to the grid.
    fn insert(&mut self, idx: usize, rect: &Rect) {
        let x0 = (rect.0 / self.cell).floor() as i32;
        let y0 = (rect.1 / self.cell).floor() as i32;
        let x1 = ((rect.0 + rect.2) / self.cell).floor() as i32;
        let y1 = ((rect.1 + rect.3) / self.cell).floor() as i32;
        for ix in x0..=x1 {
            for iy in y0..=y1 {
                self.cells.entry((ix, iy)).or_default().push(idx);
            }
        }
    }

    /// Return indices of obstacles that could overlap with `rect`.
    fn query(&self, rect: &Rect) -> impl Iterator<Item = usize> + '_ {
        let x0 = (rect.0 / self.cell).floor() as i32;
        let y0 = (rect.1 / self.cell).floor() as i32;
        let x1 = ((rect.0 + rect.2) / self.cell).floor() as i32;
        let y1 = ((rect.1 + rect.3) / self.cell).floor() as i32;
        let mut seen = HashSet::new();
        (x0..=x1)
            .flat_map(move |ix| (y0..=y1).map(move |iy| (ix, iy)))
            .flat_map(move |key| {
                self.cells
                    .get(&key)
                    .map(|v| v.as_slice())
                    .unwrap_or(&[])
                    .iter()
                    .copied()
            })
            .filter(move |idx| seen.insert(*idx))
    }
}

// Overlap penalty weights: node/subgraph overlap is worst, label overlap is
// moderate, edge overlap is mild (labels on edges is common and often acceptable).
const WEIGHT_NODE_OVERLAP: f32 = 1.6;
const WEIGHT_NODE_OVERLAP_FLOWCHART: f32 = 2.6;
const WEIGHT_LABEL_OVERLAP: f32 = 1.0;
const WEIGHT_FLOWCHART_LABEL_OVERLAP: f32 = 1.5;
const WEIGHT_EDGE_OVERLAP: f32 = 0.45;
const WEIGHT_FLOWCHART_EDGE_OVERLAP: f32 = 1.15;
const WEIGHT_OUTSIDE: f32 = 1.2;
const OWN_EDGE_GAP_TARGET: f32 = 1.2;
const OWN_EDGE_GAP_TARGET_FLOWCHART: f32 = 1.8;
const OWN_EDGE_GAP_TARGET_CLASS: f32 = 0.35;
const OWN_EDGE_GAP_UNDER_WEIGHT: f32 = 0.7;
const OWN_EDGE_GAP_UNDER_WEIGHT_FLOWCHART: f32 = 1.6;
const OWN_EDGE_GAP_UNDER_WEIGHT_CLASS: f32 = 0.08;
const OWN_EDGE_GAP_OVER_WEIGHT: f32 = 0.06;
const OWN_EDGE_GAP_OVER_WEIGHT_FLOWCHART: f32 = 0.65;
const OWN_EDGE_GAP_OVER_WEIGHT_CLASS: f32 = 0.18;
const OWN_EDGE_TOUCH_HARD_PENALTY: f32 = 0.25;
const OWN_EDGE_TOUCH_HARD_PENALTY_FLOWCHART: f32 = 1.25;
const OWN_EDGE_TOUCH_HARD_PENALTY_CLASS: f32 = 0.02;
const FLOWCHART_OWN_EDGE_SOFT_MAX_GAP: f32 = 6.0;
const FLOWCHART_OWN_EDGE_HARD_MAX_GAP: f32 = 10.0;
const FLOWCHART_OWN_EDGE_SOFT_MAX_GAP_WEIGHT: f32 = 0.85;
const FLOWCHART_OWN_EDGE_HARD_MAX_GAP_WEIGHT: f32 = 4.5;
const FLOWCHART_FOREIGN_EDGE_OVERLAP_WEIGHT: f32 = 0.9;
const FLOWCHART_FOREIGN_EDGE_TOUCH_HARD_PENALTY: f32 = 2.0;
const STATE_OWN_EDGE_HARD_MAX_GAP: f32 = 7.0;
const CLASS_OWN_EDGE_HARD_MAX_GAP: f32 = 7.0;
const DEFAULT_OWN_EDGE_HARD_MAX_GAP: f32 = 8.0;

struct LabelPenaltyContext<'a> {
    kind: DiagramKind,
    occupied: &'a [Rect],
    occupied_grid: &'a ObstacleGrid,
    node_obstacle_count: usize,
    edge_obstacles: &'a [EdgeObstacle],
    edge_grid: &'a ObstacleGrid,
    edge_idx: usize,
    own_edge_points: &'a [(f32, f32)],
    bounds: Option<(f32, f32)>,
}

struct EndpointLabelAvoidContext<'a> {
    kind: DiagramKind,
    offset: f32,
    occupied: &'a [Rect],
    occupied_grid: &'a ObstacleGrid,
    node_obstacle_count: usize,
    edge_obstacles: &'a [EdgeObstacle],
    edge_grid: &'a ObstacleGrid,
    bounds: Option<(f32, f32)>,
}

mod anchors;
mod center;
mod center_assignment;
mod center_deoverlap;
mod center_pose;
mod center_tighten;
mod endpoint;
mod geom;
mod penalties;

pub(crate) use endpoint::edge_endpoint_label_position;

#[cfg(test)]
mod tests;
