//! Initial routing phase of `build_routed_edges`: the route order, the
//! routing state, and one avoidance route per edge in that order.

use super::super::port_refine::effective_edge_endpoint_layouts;
use super::{RouteLanes, RoutedEdgeState, RoutingEnv};
use crate::config::LayoutConfig;
use crate::ir::{DiagramKind, Graph};
use crate::layout::flowchart::route_labels;
#[cfg(debug_assertions)]
use crate::layout::flowchart::stage_validation;
use crate::layout::routing::{
    EdgeOccupancy, EdgePortInfo, EdgeSide, Obstacle, RouteContext, Segment,
    edge_crossings_with_existing, edge_pair_key, edge_sides, is_horizontal,
    path_label_intersections, path_obstacle_intersections, port_stub_length,
    route_edge_with_avoidance,
};
use crate::layout::{
    EDGE_OCCUPANCY_CELL_RATIO, FLOWCHART_EDGE_LABEL_WRAP_TRIGGER_CHARS, MIN_NODE_SPACING_FLOOR,
    MULTI_EDGE_OFFSET_RATIO, NodeLayout, SubgraphLayout, label_placement,
};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Orders the edges for routing: `(priority, cross_axis, main_axis, idx)`
/// tuples sorted by cross axis or by length, depending on the graph.
pub(super) fn compute_route_order(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    layout_node_count: usize,
) -> Vec<(u8, f32, f32, usize)> {
    let mut route_order: Vec<(u8, f32, f32, usize)> = Vec::with_capacity(graph.edges.len());
    let dense_flowchart_routing = graph.kind == DiagramKind::Flowchart
        && graph.edges.len() >= 18
        && graph.edges.len() * 2 >= layout_node_count * 3;
    for (idx, edge) in graph.edges.iter().enumerate() {
        let Some((from, to)) = effective_edge_endpoint_layouts(graph, nodes, subgraphs, edge)
        else {
            continue;
        };
        let from_center = (from.x + from.width / 2.0, from.y + from.height / 2.0);
        let to_center = (to.x + to.width / 2.0, to.y + to.height / 2.0);
        let dx = to_center.0 - from_center.0;
        let dy = to_center.1 - from_center.1;
        let cross_axis = if is_horizontal(graph.direction) {
            dy.abs()
        } else {
            dx.abs()
        };
        let main_axis = if is_horizontal(graph.direction) {
            dx.abs()
        } else {
            dy.abs()
        };
        let (_, _, is_backward) = edge_sides(&from, &to, graph.direction);
        let priority = route_priority(graph.kind, edge, is_backward, dense_flowchart_routing);
        route_order.push((priority, cross_axis, main_axis, idx));
    }
    sort_route_order(&mut route_order, graph.edges.len(), dense_flowchart_routing);
    route_order
}

/// Routing priority of one edge (lower routes first), by diagram kind.
fn route_priority(
    kind: DiagramKind,
    edge: &crate::ir::Edge,
    is_backward: bool,
    dense_flowchart_routing: bool,
) -> u8 {
    let is_dotted = edge.style == crate::ir::EdgeStyle::Dotted;
    let has_label = edge.label.is_some();
    let is_secondary = is_dotted || has_label;
    let has_open_triangle = matches!(
        edge.arrow_start_kind,
        Some(crate::ir::EdgeArrowhead::OpenTriangle)
    ) || matches!(
        edge.arrow_end_kind,
        Some(crate::ir::EdgeArrowhead::OpenTriangle)
    );
    if kind == DiagramKind::Class {
        if has_open_triangle {
            0u8
        } else if is_secondary || is_backward {
            1u8
        } else {
            2u8
        }
    } else if kind == DiagramKind::State {
        if is_backward {
            0u8
        } else if has_label || is_dotted {
            1u8
        } else {
            2u8
        }
    } else if is_dotted {
        if dense_flowchart_routing { 1u8 } else { 2u8 }
    } else if has_label || is_backward {
        1u8
    } else {
        0u8
    }
}

/// Sorts the route order by cross axis when many edges are steep, else by
/// priority and length (shortest first on dense flowcharts).
fn sort_route_order(
    route_order: &mut [(u8, f32, f32, usize)],
    edge_count: usize,
    dense_flowchart_routing: bool,
) {
    let steep_count = route_order
        .iter()
        .filter(|(_, cross_axis, main_axis, _)| *cross_axis > *main_axis * 0.8)
        .count();
    let use_cross_axis_order = edge_count >= 10 && steep_count * 4 >= edge_count;
    if use_cross_axis_order {
        route_order.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal))
                .then_with(|| b.2.partial_cmp(&a.2).unwrap_or(Ordering::Equal))
                .then_with(|| a.3.cmp(&b.3))
        });
    } else {
        let use_priority_preorder = edge_count >= 10;
        route_order.sort_by(|a, b| {
            let len_a = a.1 * a.1 + a.2 * a.2;
            let len_b = b.1 * b.1 + b.2 * b.2;
            let by_length = len_b.partial_cmp(&len_a).unwrap_or(Ordering::Equal);
            let dense_by_length = len_a.partial_cmp(&len_b).unwrap_or(Ordering::Equal);
            if use_priority_preorder {
                a.0.cmp(&b.0)
                    .then_with(|| {
                        if dense_flowchart_routing {
                            dense_by_length
                        } else {
                            by_length
                        }
                    })
                    .then_with(|| a.3.cmp(&b.3))
            } else {
                by_length.then_with(|| a.3.cmp(&b.3))
            }
        });
    }
}

/// Creates the routing state: empty routes, the optional occupancy map, the
/// label padding, and the route label plans with their obstacles.
pub(super) fn init_routed_edge_state(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &[EdgePortInfo],
    label_obstacles: Vec<Obstacle>,
) -> RoutedEdgeState {
    let RoutingEnv {
        graph,
        nodes,
        subgraphs,
        config,
        ..
    } = *env;
    let routed_points: Vec<Vec<(f32, f32)>> = vec![Vec::new(); graph.edges.len()];
    let use_occupancy = lanes.routing_performance.use_route_occupancy;
    let edge_occupancy = if use_occupancy {
        Some(EdgeOccupancy::new(
            config.node_spacing.max(MIN_NODE_SPACING_FLOOR) * EDGE_OCCUPANCY_CELL_RATIO,
        ))
    } else {
        None
    };
    let route_labels_via = route_labels::should_route_labels_via(graph, nodes);
    let (edge_label_pad_x, edge_label_pad_y) =
        label_placement::edge_label_padding(graph.kind, config);
    let (route_label_plans, route_label_obstacles) = route_labels::initialize_route_label_plans(
        graph,
        nodes,
        subgraphs,
        edge_ports,
        lanes.pair_index,
        lanes.lane_offsets,
        env.edge_route_labels,
        label_obstacles,
        config,
    );
    let existing_segments: Vec<Segment> = Vec::new();
    let label_anchors: Vec<Option<(f32, f32)>> = vec![None; graph.edges.len()];
    RoutedEdgeState {
        routed_points,
        edge_occupancy,
        route_labels_via,
        edge_label_pad_x,
        edge_label_pad_y,
        route_label_plans,
        route_label_obstacles,
        existing_segments,
        label_anchors,
    }
}

/// Routes every edge in route order, then validates the initial routes in
/// debug builds.
pub(super) fn route_edges_in_order(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &[EdgePortInfo],
    state: &mut RoutedEdgeState,
) {
    for (_, _, _, idx) in lanes.route_order {
        route_one_edge(env, lanes, edge_ports, state, *idx);
    }

    #[cfg(debug_assertions)]
    {
        let report = stage_validation::validate_routes(env.graph, env.nodes, &state.routed_points);
        stage_validation::debug_assert_structural("initial-routing", report);
    }
}

/// Routes one edge, syncs its route label, and records the path in the
/// occupancy map and the existing segments. An edge without endpoint
/// layouts returns before anything is recorded (the original `continue`).
fn route_one_edge(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &[EdgePortInfo],
    state: &mut RoutedEdgeState,
    idx: usize,
) {
    let graph = env.graph;
    let edge = &graph.edges[idx];
    let base_offset = edge_base_offset(graph, env.config, lanes, edge, idx);
    let Some((from, to)) = effective_edge_endpoint_layouts(graph, env.nodes, env.subgraphs, edge)
    else {
        return;
    };
    let target = EdgeToRoute {
        idx,
        edge,
        from: &from,
        to: &to,
        base_offset,
    };
    let mut points = route_edge_points(env, lanes, edge_ports, state, &target);
    if state.route_labels_via {
        let mut sync_ctx = route_labels::RouteLabelSyncContext {
            direction: graph.direction,
            kind: graph.kind,
            route_label_plans: &mut state.route_label_plans,
            label_anchors: &mut state.label_anchors,
            edge_route_labels: env.edge_route_labels,
            route_label_obstacles: &mut state.route_label_obstacles,
            edge_label_pad_x: state.edge_label_pad_x,
            edge_label_pad_y: state.edge_label_pad_y,
            update_obstacle: true,
        };
        route_labels::sync_route_label_plan_with_points(idx, &mut points, &mut sync_ctx);
    }
    if let Some(occ) = state.edge_occupancy.as_mut() {
        occ.add_path(&points);
    }
    if points.len() >= 2 {
        for segment in points.windows(2) {
            state.existing_segments.push((segment[0], segment[1]));
        }
    }
    state.routed_points[idx] = points;
}

/// Lane offset of one edge: the planned lane offset on flowcharts, else the
/// multi-edge spread plus the cross-edge offset.
fn edge_base_offset(
    graph: &Graph,
    config: &LayoutConfig,
    lanes: &RouteLanes<'_>,
    edge: &crate::ir::Edge,
    idx: usize,
) -> f32 {
    let key = edge_pair_key(edge);
    let total = *lanes.pair_counts.get(&key).unwrap_or(&1) as f32;
    let idx_in_pair = lanes.pair_index[idx] as f32;
    if graph.kind == DiagramKind::Flowchart {
        lanes.lane_offsets.get(idx).copied().unwrap_or_default()
    } else if total > 1.0 {
        (idx_in_pair - (total - 1.0) / 2.0) * (config.node_spacing * MULTI_EDGE_OFFSET_RATIO)
            + lanes.cross_edge_offsets[idx]
    } else {
        lanes.cross_edge_offsets[idx]
    }
}

/// One edge about to be routed: its index, its effective endpoint layouts
/// and its lane offset.
struct EdgeToRoute<'e> {
    idx: usize,
    edge: &'e crate::ir::Edge,
    from: &'e NodeLayout,
    to: &'e NodeLayout,
    base_offset: f32,
}

/// Builds the route context of one edge and routes it with avoidance; on
/// class and ER diagrams a fast route replaces it when it is cleaner.
fn route_edge_points(
    env: &RoutingEnv<'_>,
    lanes: &RouteLanes<'_>,
    edge_ports: &[EdgePortInfo],
    state: &RoutedEdgeState,
    target: &EdgeToRoute<'_>,
) -> Vec<(f32, f32)> {
    let RoutingEnv { graph, config, .. } = *env;
    let EdgeToRoute {
        idx,
        edge,
        from,
        to,
        base_offset,
    } = *target;
    let port_info = edge_ports.get(idx).copied().unwrap_or(EdgePortInfo {
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
    });
    let default_stub = port_stub_length(config, from, to);
    let stub_len = match graph.kind {
        DiagramKind::Class | DiagramKind::Er | DiagramKind::Requirement => 0.0,
        _ => default_stub,
    };
    let avoid_short_tie = avoids_short_ties(graph.kind, edge);
    let preferred_label_plan = state
        .route_label_plans
        .get(idx)
        .and_then(|plan| plan.as_ref());
    let preferred_label_id = preferred_label_plan.map(|plan| plan.obstacle_id.as_str());
    let preferred_label_obstacle =
        preferred_label_plan.and_then(|plan| state.route_label_obstacles.get(plan.obstacle_index));
    let preferred_label_clearance = if graph.kind == DiagramKind::Flowchart {
        (state.edge_label_pad_x.max(state.edge_label_pad_y) + config.node_spacing * 0.25).max(8.0)
    } else {
        0.0
    };
    // Class/state/ER/flowchart labels are anchored onto the routed path
    // afterwards, so the route must not be forced through a provisional
    // label center: those centers are computed from pre-refinement ports
    // and routing through them bends otherwise straight edges into hooks.
    let preferred_label_center = if matches!(
        graph.kind,
        DiagramKind::State | DiagramKind::Er | DiagramKind::Flowchart | DiagramKind::Class
    ) {
        None
    } else {
        preferred_label_plan.map(|plan| plan.center)
    };
    let (start_inset, end_inset) = arrowhead_insets(graph.kind, edge);
    let route_ctx = RouteContext {
        from_id: &edge.from,
        to_id: &edge.to,
        from,
        to,
        direction: graph.direction,
        config,
        obstacles: env.obstacles,
        label_obstacles: &state.route_label_obstacles,
        fast_route: env.tiny_graph,
        base_offset,
        start_side: port_info.start_side,
        end_side: port_info.end_side,
        start_offset: port_info.start_offset,
        end_offset: port_info.end_offset,
        stub_len,
        start_inset,
        end_inset,
        prefer_shorter_ties: !avoid_short_tie,
        preferred_label_id,
        preferred_label_center,
        preferred_label_obstacle,
        preferred_label_clearance,
        reserved_channels: env.reserved_channels,
        force_preferred_label_via: graph.kind != DiagramKind::Flowchart,
        coarse_grid_retry: graph.kind == DiagramKind::Flowchart,
        allow_exterior_fallback: lanes.routing_performance.allow_exterior_fallback,
    };
    let use_existing_for_edge = !(matches!(graph.kind, DiagramKind::Class | DiagramKind::Er)
        && edge.style == crate::ir::EdgeStyle::Dotted);
    let existing_for_edge = if use_existing_for_edge {
        Some(state.existing_segments.as_slice())
    } else {
        None
    };
    let mut points = route_edge_with_avoidance(
        &route_ctx,
        state.edge_occupancy.as_ref(),
        env.routing_grid,
        existing_for_edge,
    );
    if matches!(graph.kind, DiagramKind::Class | DiagramKind::Er) {
        points = prefer_clean_fast_route(
            &route_ctx,
            points,
            existing_for_edge,
            &state.existing_segments,
        );
    }
    points
}

/// Whether a flowchart edge must not prefer shorter ties: it has an
/// endpoint label or a label long enough to wrap.
fn avoids_short_ties(kind: DiagramKind, edge: &crate::ir::Edge) -> bool {
    let max_edge_label_chars = [
        edge.label.as_deref(),
        edge.start_label.as_deref(),
        edge.end_label.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(crate::text::segment::label_len)
    .max()
    .unwrap_or(0);
    let has_endpoint_label = edge.start_label.is_some() || edge.end_label.is_some();
    kind == DiagramKind::Flowchart
        && (has_endpoint_label || max_edge_label_chars >= FLOWCHART_EDGE_LABEL_WRAP_TRIGGER_CHARS)
}

/// Start and end arrowhead insets of an edge (0 where it has no arrow).
fn arrowhead_insets(kind: DiagramKind, edge: &crate::ir::Edge) -> (f32, f32) {
    let start_inset = if edge.arrow_start {
        crate::edge_geometry::arrowhead_inset(kind, edge.arrow_start_kind)
    } else {
        0.0
    };
    let end_inset = if edge.arrow_end {
        crate::edge_geometry::arrowhead_inset(kind, edge.arrow_end_kind)
    } else {
        0.0
    };
    (start_inset, end_inset)
}

/// Class/ER retry: routes again with the fast router (no occupancy, no
/// grid, no exterior fallback) and returns that route instead of `points`
/// when it hits nothing and crosses less (or overlaps clearly less).
fn prefer_clean_fast_route(
    route_ctx: &RouteContext<'_>,
    mut points: Vec<(f32, f32)>,
    existing_for_edge: Option<&[Segment]>,
    existing_segments: &[Segment],
) -> Vec<(f32, f32)> {
    let fast_ctx = RouteContext {
        from_id: route_ctx.from_id,
        to_id: route_ctx.to_id,
        from: route_ctx.from,
        to: route_ctx.to,
        direction: route_ctx.direction,
        config: route_ctx.config,
        obstacles: route_ctx.obstacles,
        label_obstacles: route_ctx.label_obstacles,
        fast_route: true,
        base_offset: route_ctx.base_offset,
        start_side: route_ctx.start_side,
        end_side: route_ctx.end_side,
        start_offset: route_ctx.start_offset,
        end_offset: route_ctx.end_offset,
        stub_len: route_ctx.stub_len,
        start_inset: route_ctx.start_inset,
        end_inset: route_ctx.end_inset,
        prefer_shorter_ties: route_ctx.prefer_shorter_ties,
        preferred_label_id: route_ctx.preferred_label_id,
        preferred_label_center: route_ctx.preferred_label_center,
        preferred_label_obstacle: route_ctx.preferred_label_obstacle,
        preferred_label_clearance: route_ctx.preferred_label_clearance,
        reserved_channels: route_ctx.reserved_channels,
        force_preferred_label_via: route_ctx.force_preferred_label_via,
        coarse_grid_retry: route_ctx.coarse_grid_retry,
        allow_exterior_fallback: false,
    };
    let fast_points = route_edge_with_avoidance(&fast_ctx, None, None, existing_for_edge);
    let fast_hits = path_obstacle_intersections(
        &fast_points,
        route_ctx.obstacles,
        route_ctx.from_id,
        route_ctx.to_id,
    );
    let fast_label_hits = path_label_intersections(
        &fast_points,
        route_ctx.label_obstacles,
        route_ctx.preferred_label_id,
    );
    if fast_hits == 0 && fast_label_hits == 0 {
        let (fast_cross, fast_overlap) =
            edge_crossings_with_existing(&fast_points, existing_segments);
        let (cur_cross, cur_overlap) = edge_crossings_with_existing(&points, existing_segments);
        if fast_cross < cur_cross || (fast_cross == cur_cross && fast_overlap + 0.25 < cur_overlap)
        {
            points = fast_points;
        }
    }
    points
}
