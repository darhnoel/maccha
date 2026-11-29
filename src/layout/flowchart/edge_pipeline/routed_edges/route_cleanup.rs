//! Post-routing phases of `build_routed_edges`: flowchart global route
//! optimization, path cleanup with route label resync, label dummy anchors,
//! endpoint repairs, and the flowchart plan snapshot.

use super::super::EndpointRerouteRepairContext;
use super::super::endpoint_repair::repair_flowchart_endpoint_reentries_by_rerouting;
use super::super::global::{
    negotiate_flowchart_route_congestion, optimize_flowchart_routes_globally,
};
use super::super::ports::enforce_flowchart_endpoint_ports;
use super::{RouteLanes, RoutedEdgeState, RoutingEnv};
use crate::ir::DiagramKind;
#[cfg(debug_assertions)]
use crate::layout::flowchart::stage_validation;
use crate::layout::flowchart::{path_cleanup, plan, post_route, route_labels};
use crate::layout::routing::EdgePortInfo;

/// Flowcharts only: global route optimization, then negotiated congestion.
pub(super) fn optimize_flowchart_routes(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &[EdgePortInfo],
    state: &mut RoutedEdgeState,
) {
    let RoutingEnv {
        graph,
        nodes,
        config,
        ..
    } = *env;
    if graph.kind == DiagramKind::Flowchart {
        optimize_flowchart_routes_globally(
            graph,
            lanes.routing_performance,
            nodes,
            env.obstacles,
            &mut state.route_label_obstacles,
            env.routing_grid,
            edge_ports,
            lanes.lane_offsets,
            lanes.route_order,
            state.route_labels_via,
            &mut state.route_label_plans,
            &mut state.label_anchors,
            env.edge_route_labels,
            state.edge_label_pad_x,
            state.edge_label_pad_y,
            &mut state.routed_points,
            env.reserved_channels,
            env.endpoint_layouts,
            config,
        );
        negotiate_flowchart_route_congestion(
            graph,
            lanes.routing_performance,
            nodes,
            env.obstacles,
            &mut state.route_label_obstacles,
            env.routing_grid,
            edge_ports,
            lanes.lane_offsets,
            lanes.route_order,
            state.route_labels_via,
            &mut state.route_label_plans,
            &mut state.label_anchors,
            env.edge_route_labels,
            state.edge_label_pad_x,
            state.edge_label_pad_y,
            &mut state.routed_points,
            env.reserved_channels,
            env.endpoint_layouts,
            config,
        );
    }
}

/// Cleans up the routed paths: generic path cleanup, route label resync,
/// flowchart detours, label dummy anchors, then the flowchart repair
/// envelope. Debug builds check the result for hard geometry errors.
pub(super) fn clean_up_routed_paths(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    label_dummy_ids: &[Option<String>],
    edge_ports: &mut [EdgePortInfo],
    state: &mut RoutedEdgeState,
) {
    let RoutingEnv {
        graph,
        nodes,
        subgraphs,
        config,
        ..
    } = *env;
    post_route::apply_edge_path_cleanup(graph, nodes, subgraphs, &mut state.routed_points, config);

    if state.route_labels_via {
        resync_route_labels(env, state);
    }
    if graph.kind == DiagramKind::Flowchart {
        path_cleanup::detour_flowchart_paths_around_non_endpoint_nodes(
            graph,
            nodes,
            &mut state.routed_points,
            config,
        );
        path_cleanup::simplify_flowchart_axis_oscillations(&mut state.routed_points);
        path_cleanup::detour_flowchart_paths_around_non_endpoint_nodes(
            graph,
            nodes,
            &mut state.routed_points,
            config,
        );
    }

    route_labels::apply_label_dummy_anchors(
        nodes,
        label_dummy_ids,
        &mut state.routed_points,
        &mut state.label_anchors,
        graph.direction,
        graph.kind,
    );
    if graph.kind == DiagramKind::Flowchart {
        repair_flowchart_route_geometry(env, lanes, edge_ports, state);
    }
    #[cfg(debug_assertions)]
    if graph.kind == DiagramKind::Flowchart {
        let report = stage_validation::validate_routes(graph, nodes, &state.routed_points);
        stage_validation::debug_assert_no_hard_geometry_errors("post-cleanup", report);
    }
}

/// Re-syncs every route label plan with its cleaned path, without moving
/// the label obstacles.
fn resync_route_labels(env: &RoutingEnv<'_>, state: &mut RoutedEdgeState) {
    let graph = env.graph;
    for idx in 0..state.routed_points.len() {
        let mut sync_ctx = route_labels::RouteLabelSyncContext {
            direction: graph.direction,
            kind: graph.kind,
            route_label_plans: &mut state.route_label_plans,
            label_anchors: &mut state.label_anchors,
            edge_route_labels: env.edge_route_labels,
            route_label_obstacles: &mut state.route_label_obstacles,
            edge_label_pad_x: state.edge_label_pad_x,
            edge_label_pad_y: state.edge_label_pad_y,
            update_obstacle: false,
        };
        route_labels::sync_route_label_plan_with_points(
            idx,
            &mut state.routed_points[idx],
            &mut sync_ctx,
        );
    }
}

/// The flowchart repair envelope after label anchoring: detours, endpoint
/// port enforcement, endpoint reentry repairs (geometric and by rerouting),
/// handoff collapse and crossing repairs, in a fixed order.
fn repair_flowchart_route_geometry(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &mut [EdgePortInfo],
    state: &mut RoutedEdgeState,
) {
    let RoutingEnv {
        graph,
        nodes,
        subgraphs,
        config,
        ..
    } = *env;
    let routed_points = &mut state.routed_points;
    path_cleanup::detour_flowchart_paths_around_non_endpoint_nodes(
        graph,
        nodes,
        routed_points,
        config,
    );
    // Containment pass: label/anchor sync can drag paths through foreign
    // subgraph boxes. Run before endpoint enforcement/repairs so those
    // final passes own the endpoint geometry.
    path_cleanup::detour_flowchart_paths_around_foreign_subgraphs(
        graph,
        nodes,
        subgraphs,
        routed_points,
        config,
    );
    path_cleanup::simplify_flowchart_axis_oscillations(routed_points);
    enforce_flowchart_endpoint_ports(graph, nodes, edge_ports, routed_points, config);
    path_cleanup::repair_flowchart_endpoint_reentries(graph, nodes, routed_points, config);
    repair_flowchart_endpoint_reentries_by_rerouting(
        EndpointRerouteRepairContext {
            graph,
            nodes,
            subgraphs,
            obstacles: env.obstacles,
            label_obstacles: &state.route_label_obstacles,
            routing_grid: env.routing_grid,
            endpoint_layouts: env.endpoint_layouts,
            lane_offsets: lanes.lane_offsets,
            reserved_channels: env.reserved_channels,
            config,
        },
        edge_ports,
        routed_points,
    );
    // Collapse simple same-axis handoffs before the final geometry passes.
    // The collapse can expose a crossing that the original detoured route
    // avoided, while crossing repair can introduce a short endpoint
    // reentry. Keep both operations inside the final repair envelope.
    path_cleanup::collapse_axis_aligned_flowchart_handoffs(graph, nodes, subgraphs, routed_points);
    path_cleanup::repair_flowchart_endpoint_reentries(graph, nodes, routed_points, config);
    path_cleanup::reduce_orthogonal_path_crossings(graph, nodes, routed_points, config);
    path_cleanup::repair_flowchart_endpoint_reentries(graph, nodes, routed_points, config);
    path_cleanup::repair_flowchart_orthogonal_crossings(
        graph,
        nodes,
        subgraphs,
        routed_points,
        config,
    );
    path_cleanup::simplify_flowchart_axis_oscillations(routed_points);
    enforce_flowchart_endpoint_ports(graph, nodes, edge_ports, routed_points, config);
    path_cleanup::repair_flowchart_endpoint_reentries(graph, nodes, routed_points, config);
    repair_flowchart_endpoint_reentries_by_rerouting(
        EndpointRerouteRepairContext {
            graph,
            nodes,
            subgraphs,
            obstacles: env.obstacles,
            label_obstacles: &state.route_label_obstacles,
            routing_grid: env.routing_grid,
            endpoint_layouts: env.endpoint_layouts,
            lane_offsets: lanes.lane_offsets,
            reserved_channels: env.reserved_channels,
            config,
        },
        edge_ports,
        routed_points,
    );
}

/// Flowcharts only: builds the layout plan snapshot from the current
/// pipeline state and debug-asserts that it is consistent.
pub(super) fn check_flowchart_plan_snapshot(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &[EdgePortInfo],
    state: &RoutedEdgeState,
) {
    let RoutingEnv {
        graph,
        nodes,
        subgraphs,
        config,
        ..
    } = *env;
    if graph.kind == DiagramKind::Flowchart {
        let route_label_centers = route_labels::route_label_centers(&state.route_label_plans);
        let plan_snapshot = plan::FlowchartLayoutPlan::from_current_pipeline(
            graph,
            nodes,
            subgraphs,
            edge_ports,
            lanes.pair_counts,
            lanes.pair_index,
            lanes.cross_edge_offsets,
            &state.routed_points,
            &state.label_anchors,
            &route_label_centers,
            env.edge_route_labels,
            config,
        );
        debug_assert!(plan_snapshot.is_consistent());
    }
}
