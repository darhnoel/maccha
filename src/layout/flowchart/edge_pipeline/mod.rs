use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::flowchart::roles;
use crate::layout::routing::{
    EdgeSide, Obstacle, PortAxis, ReservedRoutingChannel, RoutingGrid, Segment,
};
use crate::layout::{LayoutStageMetrics, NodeLayout, SubgraphLayout, TextBlock};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PortTrack {
    Side(EdgeSide),
    Axis(PortAxis),
}

#[derive(Debug, Clone, Copy)]
struct NodeBounds {
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
}

const MAX_RESERVED_ROUTING_CHANNELS: usize = 36;
const RANK_CHANNEL_MIN_GAP_RATIO: f32 = 0.70;
const HUB_CHANNEL_MIN_DEGREE: usize = 4;
const HUB_CHANNEL_PAD_RATIO: f32 = 0.78;

#[derive(Debug, Clone, Copy)]
struct EndpointRepairScore {
    hard: usize,
    endpoint_reentries: usize,
    crossings: usize,
    overlap: f32,
    bends: usize,
    len: f32,
}

// Stronger than three bend penalties plus low-degree primary deviation, while
// remaining far below the cost of a crossing or any obstacle intersection.
const BRANCHING_FAN_READABILITY_BONUS: f32 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RoutedSideSearchProfile {
    max_candidates: usize,
    port_offset_candidates: usize,
    max_refined_edges: Option<usize>,
    fast_route: bool,
    use_grid: bool,
    use_existing_segments: bool,
}

#[derive(Clone, Copy)]
struct RoutedSideChoiceContext<'a> {
    graph_direction: crate::ir::Direction,
    content_bounds: Option<NodeBounds>,
    node_degrees: &'a HashMap<String, usize>,
    node_forward_branch_counts: &'a HashMap<String, usize>,
    side_loads: &'a HashMap<String, [usize; 4]>,
    obstacles: &'a [Obstacle],
    label_obstacles: &'a [Obstacle],
    routing_grid: Option<&'a RoutingGrid>,
    existing_segments: &'a [Segment],
    config: &'a LayoutConfig,
    profile: RoutedSideSearchProfile,
}

struct PortRouteCandidateContext<'a> {
    graph: &'a Graph,
    edge: &'a crate::ir::Edge,
    from: &'a NodeLayout,
    to: &'a NodeLayout,
    obstacles: &'a [Obstacle],
    label_obstacles: &'a [Obstacle],
    routing_grid: Option<&'a RoutingGrid>,
    config: &'a LayoutConfig,
    profile: RoutedSideSearchProfile,
}

struct PortRefinementContext<'a> {
    graph: &'a Graph,
    nodes: &'a BTreeMap<String, NodeLayout>,
    subgraphs: &'a [SubgraphLayout],
    obstacles: &'a [Obstacle],
    label_obstacles: &'a [Obstacle],
    routing_grid: Option<&'a RoutingGrid>,
    endpoint_layouts: &'a [Option<(NodeLayout, NodeLayout)>],
    edge_roles: &'a [roles::FlowchartEdgeRole],
    content_bounds: Option<NodeBounds>,
    node_degrees: &'a HashMap<String, usize>,
    node_forward_branch_counts: &'a HashMap<String, usize>,
    side_loads: &'a HashMap<String, [usize; 4]>,
    config: &'a LayoutConfig,
    profile: RoutedSideSearchProfile,
}

struct EndpointRerouteRepairContext<'a> {
    graph: &'a Graph,
    nodes: &'a BTreeMap<String, NodeLayout>,
    subgraphs: &'a [SubgraphLayout],
    obstacles: &'a [Obstacle],
    label_obstacles: &'a [Obstacle],
    routing_grid: Option<&'a RoutingGrid>,
    endpoint_layouts: &'a [Option<(NodeLayout, NodeLayout)>],
    lane_offsets: &'a [f32],
    reserved_channels: &'a [ReservedRoutingChannel],
    config: &'a LayoutConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowchartRoutingTier {
    Disabled,
    Exact,
    Bounded,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FlowchartRoutingPerformanceProfile {
    tier: FlowchartRoutingTier,
    side_search: Option<RoutedSideSearchProfile>,
    global_route_passes: usize,
    negotiated_congestion_passes: usize,
    use_route_occupancy: bool,
    allow_exterior_fallback: bool,
}

#[derive(Debug, Clone, Copy)]
struct PortRouteScore {
    hard: usize,
    endpoint_reentries: usize,
    non_endpoint_hits: usize,
    label_hits: usize,
    port_collisions: usize,
    crossings: usize,
    overlap: f32,
    bends: usize,
    len: f32,
    offset_drift: f32,
}

#[derive(Debug, Clone, Copy)]
struct GlobalRouteScore {
    hard: usize,
    endpoint_reentries: usize,
    non_endpoint_hits: usize,
    label_hits: usize,
    crossings: usize,
    overlap: f32,
    bends: usize,
    len: f32,
}

pub(in crate::layout) struct RoutedEdgeBuildContext<'a> {
    pub(in crate::layout) graph: &'a Graph,
    pub(in crate::layout) nodes: &'a BTreeMap<String, NodeLayout>,
    pub(in crate::layout) subgraphs: &'a [SubgraphLayout],
    pub(in crate::layout) config: &'a LayoutConfig,
    pub(in crate::layout) layout_node_count: usize,
    pub(in crate::layout) edge_route_labels: &'a [Option<TextBlock>],
    pub(in crate::layout) edge_start_labels: &'a [Option<TextBlock>],
    pub(in crate::layout) edge_end_labels: &'a [Option<TextBlock>],
    pub(in crate::layout) label_dummy_ids: &'a [Option<String>],
    pub(in crate::layout) tiny_graph: bool,
    pub(in crate::layout) stage_metrics: Option<&'a mut LayoutStageMetrics>,
}

mod channels;
mod endpoint_repair;
mod global;
mod port_refine;
mod ports;
mod profile;
mod routed_edges;
mod side_choice;

pub(in crate::layout) use routed_edges::build_routed_edges;

#[cfg(test)]
mod tests;
