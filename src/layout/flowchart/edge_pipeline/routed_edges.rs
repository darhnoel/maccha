use super::channels::build_flowchart_reserved_channels;
use super::port_refine::endpoint_layouts_for_edges;
use super::{FlowchartRoutingPerformanceProfile, RoutedEdgeBuildContext};
use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::flowchart::{plan, post_route, route_labels};
use crate::layout::routing::{
    EdgeOccupancy, Obstacle, ReservedRoutingChannel, RoutingGrid, Segment,
    build_label_obstacles_for_routing, build_obstacles, build_routing_grid,
};
use crate::layout::{EdgeLayout, NodeLayout, SubgraphLayout, TextBlock};
use edge_routing::{compute_route_order, init_routed_edge_state, route_edges_in_order};
use port_assignment::assign_edge_ports;
use route_cleanup::{
    check_flowchart_plan_snapshot, clean_up_routed_paths, optimize_flowchart_routes,
};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

mod edge_routing;
mod port_assignment;
mod route_cleanup;

/// Read-only inputs shared by every phase of `build_routed_edges`.
#[derive(Clone, Copy)]
struct RoutingEnv<'a> {
    graph: &'a Graph,
    nodes: &'a BTreeMap<String, NodeLayout>,
    subgraphs: &'a [SubgraphLayout],
    config: &'a LayoutConfig,
    layout_node_count: usize,
    tiny_graph: bool,
    edge_route_labels: &'a [Option<TextBlock>],
    obstacles: &'a [Obstacle],
    routing_grid: Option<&'a RoutingGrid>,
    reserved_channels: &'a [ReservedRoutingChannel],
    /// `effective_edge_endpoint_layouts` per edge index, built once.
    endpoint_layouts: &'a [Option<(NodeLayout, NodeLayout)>],
}

/// Lane plan, route order and performance profile fixed before routing.
struct RouteLanes<'a> {
    lane_offsets: &'a [f32],
    pair_counts: &'a HashMap<(String, String), usize>,
    pair_index: &'a [usize],
    cross_edge_offsets: &'a [f32],
    route_order: &'a [(u8, f32, f32, usize)],
    routing_performance: FlowchartRoutingPerformanceProfile,
}

/// Mutable state threaded through the routing, cleanup and label phases.
struct RoutedEdgeState {
    routed_points: Vec<Vec<(f32, f32)>>,
    edge_occupancy: Option<EdgeOccupancy>,
    route_labels_via: bool,
    edge_label_pad_x: f32,
    edge_label_pad_y: f32,
    route_label_plans: Vec<Option<route_labels::RouteLabelPlan>>,
    route_label_obstacles: Vec<Obstacle>,
    existing_segments: Vec<Segment>,
    label_anchors: Vec<Option<(f32, f32)>>,
}

pub(in crate::layout) fn build_routed_edges(ctx: RoutedEdgeBuildContext<'_>) -> Vec<EdgeLayout> {
    let RoutedEdgeBuildContext {
        graph,
        nodes,
        subgraphs,
        config,
        layout_node_count,
        edge_route_labels,
        edge_start_labels,
        edge_end_labels,
        label_dummy_ids,
        tiny_graph,
        stage_metrics,
    } = ctx;
    let obstacles = build_obstacles(nodes, subgraphs, config);
    let label_obstacles = build_label_obstacles_for_routing(nodes, subgraphs);
    let routing_grid = if config.flowchart.routing.enable_grid_router && !tiny_graph {
        build_routing_grid(&obstacles, config)
    } else {
        None
    };
    let reserved_channels = build_flowchart_reserved_channels(graph, nodes, config);
    let endpoint_layouts = endpoint_layouts_for_edges(graph, nodes, subgraphs);
    let mut stage_metrics = stage_metrics;
    let env = RoutingEnv {
        graph,
        nodes,
        subgraphs,
        config,
        layout_node_count,
        tiny_graph,
        edge_route_labels,
        obstacles: &obstacles,
        routing_grid: routing_grid.as_ref(),
        reserved_channels: &reserved_channels,
        endpoint_layouts: &endpoint_layouts,
    };

    let port_assignment_start = Instant::now();
    let (mut edge_ports, routing_performance) = assign_edge_ports(&env, &label_obstacles);
    if let Some(metrics) = stage_metrics.as_mut() {
        metrics.port_assignment_us = metrics
            .port_assignment_us
            .saturating_add(port_assignment_start.elapsed().as_micros());
    }

    let edge_routing_start = Instant::now();
    let lane_assignments = plan::plan_edge_lanes(graph, nodes, subgraphs, config);
    let lane_offsets = lane_assignments.effective_offsets(&edge_ports, graph.kind, config);
    let pair_counts = lane_assignments.pair_counts;
    let pair_index = lane_assignments.pair_index;
    let cross_edge_offsets = lane_assignments.cross_edge_offsets;

    let route_order = compute_route_order(graph, &endpoint_layouts, layout_node_count);
    let lanes = RouteLanes {
        lane_offsets: &lane_offsets,
        pair_counts: &pair_counts,
        pair_index: &pair_index,
        cross_edge_offsets: &cross_edge_offsets,
        route_order: &route_order,
        routing_performance,
    };
    let mut state = init_routed_edge_state(&env, &lanes, &edge_ports, label_obstacles);
    route_edges_in_order(&env, &lanes, &edge_ports, &mut state);
    optimize_flowchart_routes(&env, &lanes, &edge_ports, &mut state);
    clean_up_routed_paths(&env, &lanes, label_dummy_ids, &mut edge_ports, &mut state);
    check_flowchart_plan_snapshot(&env, &lanes, &edge_ports, &state);
    if let Some(metrics) = stage_metrics {
        metrics.edge_routing_us = metrics
            .edge_routing_us
            .saturating_add(edge_routing_start.elapsed().as_micros());
    }

    post_route::build_edge_layouts(
        graph,
        &state.routed_points,
        edge_route_labels,
        edge_start_labels,
        edge_end_labels,
        &state.label_anchors,
        config,
    )
}
