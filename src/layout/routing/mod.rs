use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::config::LayoutConfig;
use crate::ir::Direction;

use super::NodeLayout;

pub(super) use super::geometry::{
    EdgeSide, path_bend_count, path_length, path_point_at_progress, ray_ellipse_intersection,
    ray_polygon_intersection, segment_hits_node_shape_interior, segments_intersect,
    shape_polygon_points,
};

// ── Edge side selection ──────────────────────────────────────────────
/// Aspect-ratio threshold for preferring horizontal vs vertical edge sides.
const DIRECTION_PREF_RATIO: f32 = 1.35;

/// Maximum detour penalty before a non-primary side is rejected.
const ROUTE_DETOUR_THRESHOLD: f32 = 120.0;

/// Soft side load cap used to encourage side diversification on dense hubs.
const SIDE_LOAD_SOFT_CAP: f32 = 6.0;

/// For hub->leaf edges, keep main-axis forcing unless geometric cross-axis
/// separation is clearly stronger and the forced sides are already saturated.
const HUB_DIVERSIFY_GEOM_RATIO: f32 = 1.35;

const HUB_DIVERSIFY_LOAD_SUM: usize = 14;

const LOW_DEGREE_BALANCE_MIN_PRIMARY_LOAD: usize = 4;

// ── Port stub sizing ────────────────────────────────────────────────
/// Ratio of node_spacing used as base port stub length.
const PORT_STUB_RATIO: f32 = 0.35;

/// Ratio of smallest node dimension used to cap stub length.
const PORT_STUB_SIZE_CAP_RATIO: f32 = 0.35;

/// Default max stub length when node size cap is invalid.
const PORT_STUB_DEFAULT_MAX: f32 = 18.0;

/// Hard clamp range for port stub length.
const PORT_STUB_MIN: f32 = 6.0;

const PORT_STUB_MAX: f32 = 22.0;

// ── Routing grid ────────────────────────────────────────────────────
/// Default routing cell size as a ratio of node_spacing.
const ROUTING_CELL_RATIO: f32 = 0.35;

/// Minimum routing cell size.
const ROUTING_CELL_MIN: f32 = 8.0;

/// Fallback routing cell scale when fine grid paths remain obstructed.
const ROUTING_CELL_FALLBACK_SCALE: f32 = 1.45;

/// Minimum node spacing used to compute grid margin.
const GRID_MARGIN_MIN_SPACING: f32 = 24.0;

// ── A* cost scaling ─────────────────────────────────────────────────
/// Integer cost multiplier so A* can use u32 costs with fractional cell sizes.
const ASTAR_COST_SCALE: f32 = 1000.0;

// ── Self-loop / orthogonal routing pad ──────────────────────────────
/// Ratio of node_spacing used for self-loop padding and routing step.
const ROUTING_PAD_RATIO: f32 = 0.6;

/// Minimum node spacing for self-loop / routing pad computations.
const ROUTING_PAD_MIN_SPACING: f32 = 20.0;

/// Minimum node spacing used in orthogonal routing step fallback.
const ORTHO_STEP_MIN_SPACING: f32 = 16.0;

/// Fraction of step used as channel candidate threshold.
const CHANNEL_CANDIDATE_RATIO: f32 = 0.75;

// ── Obstacle construction ───────────────────────────────────────────
/// Ratio of node_spacing used for obstacle padding around nodes/subgraphs.
const OBSTACLE_PAD_RATIO: f32 = 0.35;

/// Minimum obstacle padding.
const OBSTACLE_PAD_MIN: f32 = 6.0;

// ── Occupancy overlap detection ─────────────────────────────────────
/// Fraction of path-length-in-cells used to trigger occupancy detour.
const OVERLAP_TRIGGER_RATIO: f32 = 0.35;

/// Minimum overlap cell count to trigger detour.
const OVERLAP_TRIGGER_MIN: f32 = 4.0;

/// Minimum collinear overlap length (px) that should trigger extra detour search.
const OVERLAP_DETOUR_MIN: f32 = 3.0;

/// Path-length epsilon used when preferring shorter routes in tie-breaks.
const ROUTE_LENGTH_TIE_EPS: f32 = 2.0;

/// Max extra path length (in units of node spacing) a route may spend to
/// avoid one edge crossing before the shorter route is preferred instead.
const ROUTE_CROSSING_DETOUR_RATIO: f32 = 2.0;

/// Lower bound on the node-spacing value used for the crossing detour budget.
const ROUTE_CROSSING_DETOUR_MIN_SPACING: f32 = 40.0;

/// A crossing-avoiding detour must also exceed this fraction of the shorter
/// route's length before the shorter route is preferred.
const ROUTE_CROSSING_DETOUR_RELATIVE: f32 = 1.0;

/// Tie-break epsilon for path distance to the preferred label center.
const ROUTE_VIA_TIE_EPS: f32 = 0.4;

/// Soft clearance around node/subgraph obstacles used when scoring candidates.
const ROUTE_SOFT_NODE_CLEARANCE: f32 = 3.0;

/// Soft clearance around label obstacles used when scoring candidates.
const ROUTE_SOFT_LABEL_CLEARANCE: f32 = 4.0;

/// Soft clearance against already-routed edge segments.
const ROUTE_SOFT_EDGE_CLEARANCE: f32 = 4.0;

/// Extra weight for an edge cutting through its own reserved label corridor.
const ROUTE_OWN_LABEL_HARD_WEIGHT: usize = 6;

/// Extra weight for an edge running too close to its own reserved label corridor.
const ROUTE_OWN_LABEL_NEAR_WEIGHT: usize = 3;

/// Extra clearance used by the final outside-hull fallback router.
const EXTERIOR_FALLBACK_PAD_RATIO: f32 = 1.35;

const EXTERIOR_FALLBACK_PAD_MIN: f32 = 36.0;

// ── Label obstacle padding ──────────────────────────────────────────
/// Padding around node labels when building label obstacles.
const LABEL_OBSTACLE_NODE_PAD: f32 = 2.0;

/// Padding around subgraph labels when building label obstacles.
const LABEL_OBSTACLE_SUB_PAD: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum PortAxis {
    X,
    Y,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct EdgePortInfo {
    pub(super) start_side: EdgeSide,
    pub(super) end_side: EdgeSide,
    pub(super) start_offset: f32,
    pub(super) end_offset: f32,
}

#[derive(Debug, Clone)]
pub(super) struct PortCandidate {
    pub(super) edge_idx: usize,
    pub(super) is_start: bool,
    pub(super) other_pos: f32,
}

#[derive(Debug, Clone)]
pub(super) struct Obstacle {
    pub(super) id: String,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) members: Option<HashSet<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReservedRoutingChannelAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ReservedRoutingChannel {
    pub(super) axis: ReservedRoutingChannelAxis,
    /// `x` for vertical channels, `y` for horizontal channels.
    pub(super) coord: f32,
    /// Inclusive span on the opposite axis where this corridor is useful.
    pub(super) span_min: f32,
    pub(super) span_max: f32,
}

pub(super) struct RouteContext<'a> {
    pub(super) from_id: &'a str,
    pub(super) to_id: &'a str,
    pub(super) from: &'a NodeLayout,
    pub(super) to: &'a NodeLayout,
    pub(super) direction: Direction,
    pub(super) config: &'a LayoutConfig,
    pub(super) obstacles: &'a [Obstacle],
    pub(super) label_obstacles: &'a [Obstacle],
    pub(super) fast_route: bool,
    pub(super) base_offset: f32,
    pub(super) start_side: EdgeSide,
    pub(super) end_side: EdgeSide,
    pub(super) start_offset: f32,
    pub(super) end_offset: f32,
    pub(super) stub_len: f32,
    pub(super) start_inset: f32,
    pub(super) end_inset: f32,
    pub(super) prefer_shorter_ties: bool,
    pub(super) preferred_label_id: Option<&'a str>,
    pub(super) preferred_label_center: Option<(f32, f32)>,
    pub(super) preferred_label_obstacle: Option<&'a Obstacle>,
    pub(super) preferred_label_clearance: f32,
    pub(super) reserved_channels: &'a [ReservedRoutingChannel],
    pub(super) force_preferred_label_via: bool,
    pub(super) coarse_grid_retry: bool,
    pub(super) allow_exterior_fallback: bool,
}

#[derive(Clone, Copy, Debug)]
struct RouteEndpoints {
    /// Exact point on the source node perimeter.
    start: (f32, f32),
    /// Exact point on the target node perimeter.
    end: (f32, f32),
    /// Point after the source port stub, used by the router search.
    route_start: (f32, f32),
    /// Point before the target port stub, used by the router search.
    route_end: (f32, f32),
}

impl RouteEndpoints {
    fn direct_path(&self) -> Vec<(f32, f32)> {
        compress_path(&[self.start, self.route_start, self.route_end, self.end])
    }

    fn finish(self, ctx: &RouteContext<'_>, routed: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
        let mut combined = Vec::with_capacity(routed.len() + 2);
        combined.push(self.start);
        combined.extend(routed);
        combined.push(self.end);
        enforce_preferred_label_via(&mut combined, ctx);
        crate::edge_geometry::apply_endpoint_insets(
            compress_path(&combined),
            ctx.start_inset,
            ctx.end_inset,
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PreferredLabelMetrics {
    hard_hits: usize,
    near_hits: usize,
}

#[derive(Clone, Debug)]
struct RouteCandidate {
    points: Vec<(f32, f32)>,
    hard_hits: usize,
    hits: usize,
    own_label: PreferredLabelMetrics,
    cross: usize,
    label_hits: usize,
    overlap: f32,
    via_dist: f32,
    bends: usize,
    len: f32,
}

#[derive(Clone, Copy, Debug)]
struct RouteCandidateOrderKey {
    hits: usize,
    own_label_score: usize,
    cross: usize,
    label_hits: usize,
    overlap: f32,
    via_dist: f32,
    bends: usize,
    len: f32,
    occupancy_score: Option<u32>,
}

#[derive(Debug, Clone)]
pub(super) struct EdgeOccupancy {
    cell: f32,
    weights: HashMap<(i32, i32), u16, CellHashBuilder>,
}

/// A fast hash for grid cells. The standard hasher resists hash flooding,
/// which keys computed from a diagram's own geometry do not need, and it
/// cost a large share of routing time.
#[derive(Clone, Copy, Default)]
pub(super) struct CellHashBuilder;

impl std::hash::BuildHasher for CellHashBuilder {
    type Hasher = CellHasher;
    fn build_hasher(&self) -> CellHasher {
        CellHasher(0)
    }
}

/// Multiply-rotate mixing (as in FxHash) of each integer written.
#[derive(Default)]
pub(super) struct CellHasher(u64);

impl std::hash::Hasher for CellHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }
    fn write_i32(&mut self, value: i32) {
        // Through u32 so -1 and u32::MAX hash alike only by mixing.
        self.write_u64(u64::from(value as u32));
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

impl EdgeOccupancy {
    pub(super) fn new(cell: f32) -> Self {
        let cell = cell.max(8.0);
        Self {
            cell,
            weights: HashMap::default(),
        }
    }

    pub(super) fn cell_index(&self, x: f32, y: f32) -> (i32, i32) {
        (
            (x / self.cell).floor() as i32,
            (y / self.cell).floor() as i32,
        )
    }

    pub(super) fn score_path(&self, points: &[(f32, f32)]) -> u32 {
        let mut score = 0u32;
        for segment in points.windows(2) {
            let (x1, y1) = segment[0];
            let (x2, y2) = segment[1];
            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = (dx * dx + dy * dy).sqrt();
            let steps = ((len / self.cell).ceil() as usize).max(1);
            let stride = if steps > 32 { (steps / 32).max(1) } else { 1 };
            for i in (0..=steps).step_by(stride) {
                let t = i as f32 / steps as f32;
                let x = x1 + dx * t;
                let y = y1 + dy * t;
                if let Some(weight) = self.weights.get(&self.cell_index(x, y)) {
                    score += *weight as u32;
                }
            }
        }
        score
    }

    pub(super) fn overlap_count(&self, points: &[(f32, f32)]) -> u32 {
        let mut count = 0u32;
        for segment in points.windows(2) {
            let (x1, y1) = segment[0];
            let (x2, y2) = segment[1];
            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = (dx * dx + dy * dy).sqrt();
            let steps = ((len / self.cell).ceil() as usize).max(1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = x1 + dx * t;
                let y = y1 + dy * t;
                if let Some(weight) = self.weights.get(&self.cell_index(x, y))
                    && *weight > 0
                {
                    count = count.saturating_add(1);
                }
            }
        }
        count
    }

    pub(super) fn add_path(&mut self, points: &[(f32, f32)]) {
        self.add_path_with_weight(points, 1);
    }

    pub(super) fn add_path_with_weight(&mut self, points: &[(f32, f32)], multiplier: u16) {
        let multiplier = multiplier.max(1);
        for segment in points.windows(2) {
            let (x1, y1) = segment[0];
            let (x2, y2) = segment[1];
            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = (dx * dx + dy * dy).sqrt();
            let steps = ((len / self.cell).ceil() as usize).max(1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = x1 + dx * t;
                let y = y1 + dy * t;
                let (ix, iy) = self.cell_index(x, y);
                for dx_cell in -1i32..=1 {
                    for dy_cell in -1i32..=1 {
                        let weight = match (dx_cell.abs(), dy_cell.abs()) {
                            (0, 0) => 3u16,
                            (1, 0) | (0, 1) => 2u16,
                            _ => 1u16,
                        }
                        .saturating_mul(multiplier);
                        let idx = (ix + dx_cell, iy + dy_cell);
                        let entry = self.weights.entry(idx).or_insert(0);
                        *entry = entry.saturating_add(weight);
                    }
                }
            }
        }
    }

    pub(super) fn merge_from(&mut self, other: &EdgeOccupancy) {
        for (cell, weight) in &other.weights {
            let entry = self.weights.entry(*cell).or_insert(0);
            *entry = entry.saturating_add(*weight);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.weights.is_empty()
    }

    pub(super) fn cell_size(&self) -> f32 {
        self.cell
    }

    pub(super) fn weight_at(&self, x: f32, y: f32) -> u16 {
        self.weights
            .get(&self.cell_index(x, y))
            .copied()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub(super) struct RoutingGrid {
    cell: f32,
    min_x: f32,
    min_y: f32,
    cols: i32,
    rows: i32,
    cell_obstacles: Vec<Vec<usize>>,
}

impl RoutingGrid {
    fn new(obstacles: &[Obstacle], cell: f32, margin: f32, max_cells: usize) -> Option<Self> {
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for obs in obstacles {
            min_x = min_x.min(obs.x);
            min_y = min_y.min(obs.y);
            max_x = max_x.max(obs.x + obs.width);
            max_y = max_y.max(obs.y + obs.height);
        }
        if min_x == f32::MAX {
            return None;
        }
        min_x -= margin;
        min_y -= margin;
        max_x += margin;
        max_y += margin;
        let cell = cell.max(6.0);
        let cols = ((max_x - min_x) / cell).ceil() as i32 + 1;
        let rows = ((max_y - min_y) / cell).ceil() as i32 + 1;
        if cols <= 1 || rows <= 1 {
            return None;
        }
        let total_cells = (cols as usize).saturating_mul(rows as usize);
        if total_cells > max_cells {
            return None;
        }
        let mut cell_obstacles = vec![Vec::new(); (cols * rows) as usize];
        for (idx, obs) in obstacles.iter().enumerate() {
            let start_x = ((obs.x - min_x) / cell).floor().max(0.0) as i32;
            let end_x = ((obs.x + obs.width - min_x) / cell)
                .floor()
                .min((cols - 1) as f32) as i32;
            let start_y = ((obs.y - min_y) / cell).floor().max(0.0) as i32;
            let end_y = ((obs.y + obs.height - min_y) / cell)
                .floor()
                .min((rows - 1) as f32) as i32;
            for iy in start_y..=end_y {
                for ix in start_x..=end_x {
                    let cell_idx = (iy * cols + ix) as usize;
                    cell_obstacles[cell_idx].push(idx);
                }
            }
        }
        Some(Self {
            cell,
            min_x,
            min_y,
            cols,
            rows,
            cell_obstacles,
        })
    }

    fn index(&self, ix: i32, iy: i32) -> usize {
        (iy * self.cols + ix) as usize
    }

    fn cell_for_point(&self, x: f32, y: f32) -> Option<(i32, i32)> {
        let ix = ((x - self.min_x) / self.cell).floor() as i32;
        let iy = ((y - self.min_y) / self.cell).floor() as i32;
        if ix < 0 || iy < 0 || ix >= self.cols || iy >= self.rows {
            return None;
        }
        Some((ix, iy))
    }

    fn cell_center(&self, ix: i32, iy: i32) -> (f32, f32) {
        (
            self.min_x + (ix as f32 + 0.5) * self.cell,
            self.min_y + (iy as f32 + 0.5) * self.cell,
        )
    }

    fn cell_obstacle_indices(&self, ix: i32, iy: i32) -> &[usize] {
        &self.cell_obstacles[self.index(ix, iy)]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GridState {
    x: i32,
    y: i32,
    dir: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GridEntry {
    est: u32,
    cost: u32,
    state: GridState,
}

impl Ord for GridEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .est
            .cmp(&self.est)
            .then_with(|| other.cost.cmp(&self.cost))
            .then_with(|| self.state.y.cmp(&other.state.y))
            .then_with(|| self.state.x.cmp(&other.state.x))
            .then_with(|| self.state.dir.cmp(&other.state.dir))
    }
}

impl PartialOrd for GridEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub(super) fn segment_intersects_rect(a: (f32, f32), b: (f32, f32), rect: &Obstacle) -> bool {
    super::geometry::segment_intersects_rect_bounds(a, b, (rect.x, rect.y, rect.width, rect.height))
}

pub(super) type Segment = ((f32, f32), (f32, f32));

mod avoidance;
mod candidates;
mod grid;
mod metrics;
mod sides;

pub(super) use avoidance::route_edge_with_avoidance;
use candidates::enforce_preferred_label_via;
#[cfg(test)]
pub(super) use candidates::polyline_point_distance;
#[cfg(test)]
pub(super) use grid::route_edge_with_grid;
pub(super) use grid::{
    build_routing_grid, compress_path, insert_label_via_point, routing_cell_size,
};
pub(super) use metrics::{
    PAIR_PRUNE_MARGIN, PairPruneRule, build_edge_pair_counts, build_label_obstacles_for_routing,
    build_obstacles, collinear_overlap_length, edge_crossings_with_existing,
    edge_label_anchor_from_points, edge_pair_key, path_label_intersections,
    path_obstacle_intersections, segments_near_path,
};
pub(super) use sides::{
    anchor_point_for_node, bump_side_load, edge_axis_is_horizontal, edge_sides,
    edge_sides_balanced, ideal_port_pos, is_horizontal, port_axis, port_stub_length,
    port_stub_point, side_is_vertical, side_load_for_node, side_slot,
};

#[cfg(test)]
mod tests;
