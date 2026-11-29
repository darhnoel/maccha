//! Port assignment phases of `build_routed_edges`: node degrees and forward
//! branch counts, side selection with side loads, port candidates, port
//! offsets along each track, and route-candidate port refinement.

use super::super::port_refine::{
    effective_edge_endpoint_layouts, refine_flowchart_ports_with_route_candidates,
};
use super::super::ports::visible_node_bounds;
use super::super::ports::{port_track_for_assignment, port_track_node_len, port_track_node_start};
use super::super::profile::flowchart_routing_performance_profile;
use super::super::side_choice::{
    allow_low_degree_balancing_for_edge, branching_fan_side_candidates,
    choose_outer_back_edge_sides, choose_routed_flowchart_sides,
};
use super::super::{
    FlowchartRoutingPerformanceProfile, NodeBounds, PortRefinementContext, PortTrack,
    RoutedSideChoiceContext, RoutedSideSearchProfile,
};
use super::RoutingEnv;
use crate::config::LayoutConfig;
use crate::ir::{DiagramKind, Graph};
use crate::layout::flowchart::roles;
#[cfg(debug_assertions)]
use crate::layout::flowchart::stage_validation;
use crate::layout::routing::{
    EdgePortInfo, EdgeSide, Obstacle, PortCandidate, Segment, anchor_point_for_node,
    bump_side_load, edge_crossings_with_existing, edge_sides, edge_sides_balanced, ideal_port_pos,
    routing_cell_size,
};
use crate::layout::{NodeLayout, SubgraphLayout};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Mutable state threaded through the side-selection and port-candidate
/// phases. The containers are created in the original order.
struct PortAssignmentState {
    node_degrees: HashMap<String, usize>,
    node_forward_branch_counts: HashMap<String, usize>,
    side_loads: HashMap<String, [usize; 4]>,
    edge_ports: Vec<EdgePortInfo>,
    selected_edge_sides: Vec<(EdgeSide, EdgeSide)>,
    port_candidates: HashMap<(String, PortTrack), Vec<PortCandidate>>,
    side_choice_segments: Vec<Segment>,
}

/// Read-only inputs of the side-selection phase.
struct SideSelectionInputs<'a> {
    env: &'a RoutingEnv<'a>,
    label_obstacles: &'a [Obstacle],
    content_bounds: Option<NodeBounds>,
    edge_roles: &'a [roles::FlowchartEdgeRole],
    routed_side_search_profile: Option<RoutedSideSearchProfile>,
}

/// Assigns sides and offsets to every edge port, then refines them with
/// route candidates when the performance profile allows a side search.
/// Returns the ports and the routing performance profile.
pub(super) fn assign_edge_ports(
    env: &RoutingEnv<'_>,
    label_obstacles: &[Obstacle],
) -> (Vec<EdgePortInfo>, FlowchartRoutingPerformanceProfile) {
    let RoutingEnv {
        graph,
        nodes,
        subgraphs,
        config,
        layout_node_count,
        tiny_graph,
        ..
    } = *env;
    let content_bounds = visible_node_bounds(nodes);
    let (node_degrees, node_forward_branch_counts) =
        count_node_degrees_and_forward_branches(graph, nodes, subgraphs);
    let edge_roles = roles::classify_edge_roles(graph);
    let side_loads: HashMap<String, [usize; 4]> = HashMap::new();
    let routing_performance =
        flowchart_routing_performance_profile(graph, layout_node_count, tiny_graph);
    let routed_side_search_profile = routing_performance.side_search;
    let mut state = PortAssignmentState {
        node_degrees,
        node_forward_branch_counts,
        side_loads,
        edge_ports: vec![
            EdgePortInfo {
                start_side: EdgeSide::Right,
                end_side: EdgeSide::Left,
                start_offset: 0.0,
                end_offset: 0.0,
            };
            graph.edges.len()
        ],
        selected_edge_sides: vec![(EdgeSide::Right, EdgeSide::Left); graph.edges.len()],
        port_candidates: HashMap::new(),
        side_choice_segments: Vec::with_capacity(graph.edges.len()),
    };
    let inputs = SideSelectionInputs {
        env,
        label_obstacles,
        content_bounds,
        edge_roles: &edge_roles,
        routed_side_search_profile,
    };
    select_edge_sides(&inputs, &mut state);
    collect_port_candidates(graph, nodes, subgraphs, &mut state);
    let PortAssignmentState {
        node_degrees,
        node_forward_branch_counts,
        side_loads,
        mut edge_ports,
        port_candidates,
        ..
    } = state;
    assign_port_offsets(graph, nodes, config, port_candidates, &mut edge_ports);
    if let Some(profile) = routed_side_search_profile {
        refine_flowchart_ports_with_route_candidates(
            PortRefinementContext {
                graph,
                nodes,
                subgraphs,
                obstacles: env.obstacles,
                label_obstacles,
                routing_grid: env.routing_grid,
                edge_roles: &edge_roles,
                content_bounds,
                node_degrees: &node_degrees,
                node_forward_branch_counts: &node_forward_branch_counts,
                side_loads: &side_loads,
                config,
                profile,
            },
            &mut edge_ports,
        );
    }
    #[cfg(debug_assertions)]
    {
        let report = stage_validation::validate_port_assignment(graph, &edge_ports);
        stage_validation::debug_assert_structural("port-assignment", report);
    }
    (edge_ports, routing_performance)
}

/// Counts each node's edge degree and how many distinct forward diamond
/// branches leave it. Creates `node_degrees`, `node_forward_branch_counts`
/// and the `forward_branch_targets` set in that order.
fn count_node_degrees_and_forward_branches(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
) -> (HashMap<String, usize>, HashMap<String, usize>) {
    let mut node_degrees: HashMap<String, usize> = HashMap::new();
    let mut node_forward_branch_counts: HashMap<String, usize> = HashMap::new();
    let mut forward_branch_targets: HashSet<(String, String)> = HashSet::new();
    for edge in &graph.edges {
        *node_degrees.entry(edge.from.clone()).or_insert(0) += 1;
        *node_degrees.entry(edge.to.clone()).or_insert(0) += 1;
        let is_forward_diamond_branch = effective_edge_endpoint_layouts(
            graph, nodes, subgraphs, edge,
        )
        .is_some_and(|(from, to)| {
            branching_fan_side_candidates(&from, &to, graph.direction)
                .into_iter()
                .any(|candidate| candidate.is_some())
        });
        if is_forward_diamond_branch
            && forward_branch_targets.insert((edge.from.clone(), edge.to.clone()))
        {
            *node_forward_branch_counts
                .entry(edge.from.clone())
                .or_insert(0) += 1;
        }
    }
    (node_degrees, node_forward_branch_counts)
}

/// Picks the start and end side of every edge in edge order, bumping the
/// side loads and recording the anchor segment each choice implies.
fn select_edge_sides(inputs: &SideSelectionInputs<'_>, state: &mut PortAssignmentState) {
    let RoutingEnv {
        graph,
        nodes,
        subgraphs,
        ..
    } = *inputs.env;
    for (idx, edge) in graph.edges.iter().enumerate() {
        let Some((from, to)) = effective_edge_endpoint_layouts(graph, nodes, subgraphs, edge)
        else {
            continue;
        };
        let use_balanced_sides = !matches!(graph.kind, DiagramKind::Architecture);
        let from_degree = state.node_degrees.get(&edge.from).copied().unwrap_or(0);
        let to_degree = state.node_degrees.get(&edge.to).copied().unwrap_or(0);
        let edge_role = inputs.edge_roles.get(idx).copied().unwrap_or_default();
        let (primary_sides, mut selected_sides) = choose_edge_sides(
            inputs,
            state,
            edge,
            (&from, &to),
            (from_degree, to_degree),
            edge_role,
            use_balanced_sides,
        );
        if use_balanced_sides
            && !edge_role.is_back_edge
            && (selected_sides.0 != primary_sides.0 || selected_sides.1 != primary_sides.1)
        {
            let candidate_points = [
                anchor_point_for_node(&from, selected_sides.0, 0.0),
                anchor_point_for_node(&to, selected_sides.1, 0.0),
            ];
            let primary_points = [
                anchor_point_for_node(&from, primary_sides.0, 0.0),
                anchor_point_for_node(&to, primary_sides.1, 0.0),
            ];
            let (candidate_crossings, _) =
                edge_crossings_with_existing(&candidate_points, &state.side_choice_segments);
            let (primary_crossings, _) =
                edge_crossings_with_existing(&primary_points, &state.side_choice_segments);
            if candidate_crossings > primary_crossings {
                selected_sides = primary_sides;
            }
        }
        let (start_side, end_side, _is_backward) = selected_sides;
        bump_side_load(&mut state.side_loads, &edge.from, start_side);
        bump_side_load(&mut state.side_loads, &edge.to, end_side);
        state.edge_ports[idx] = EdgePortInfo {
            start_side,
            end_side,
            start_offset: 0.0,
            end_offset: 0.0,
        };
        state.selected_edge_sides[idx] = (start_side, end_side);

        let from_anchor = anchor_point_for_node(&from, start_side, 0.0);
        let to_anchor = anchor_point_for_node(&to, end_side, 0.0);
        state.side_choice_segments.push((from_anchor, to_anchor));
    }
}

/// Returns the primary sides and the sides chosen for one edge: the routed
/// side search when a profile allows it, else the balanced (or outer
/// back-edge) sides, else the primary sides.
fn choose_edge_sides(
    inputs: &SideSelectionInputs<'_>,
    state: &PortAssignmentState,
    edge: &crate::ir::Edge,
    (from, to): (&NodeLayout, &NodeLayout),
    (from_degree, to_degree): (usize, usize),
    edge_role: roles::FlowchartEdgeRole,
    use_balanced_sides: bool,
) -> ((EdgeSide, EdgeSide, bool), (EdgeSide, EdgeSide, bool)) {
    let graph = inputs.env.graph;
    let allow_low_degree_balancing =
        allow_low_degree_balancing_for_edge(edge, edge_role, from_degree, to_degree);
    let primary_sides = edge_sides(from, to, graph.direction);
    let balanced = edge_sides_balanced(
        &edge.from,
        &edge.to,
        from,
        to,
        allow_low_degree_balancing,
        edge_role.is_back_edge,
        graph.direction,
        &state.node_degrees,
        &state.side_loads,
    );
    let selected_sides = if use_balanced_sides
        && edge.from != edge.to
        && let Some(profile) = inputs.routed_side_search_profile
    {
        let side_choice_ctx = RoutedSideChoiceContext {
            graph_direction: graph.direction,
            content_bounds: inputs.content_bounds,
            node_degrees: &state.node_degrees,
            node_forward_branch_counts: &state.node_forward_branch_counts,
            side_loads: &state.side_loads,
            obstacles: inputs.env.obstacles,
            label_obstacles: inputs.label_obstacles,
            routing_grid: inputs.env.routing_grid,
            existing_segments: &state.side_choice_segments,
            config: inputs.env.config,
            profile,
        };
        choose_routed_flowchart_sides(
            &edge.from,
            &edge.to,
            from,
            to,
            primary_sides,
            balanced,
            edge_role,
            &side_choice_ctx,
        )
    } else if use_balanced_sides {
        if edge_role.is_back_edge {
            choose_outer_back_edge_sides(from, to, graph.direction, inputs.content_bounds, balanced)
        } else {
            balanced
        }
    } else {
        primary_sides
    };
    (primary_sides, selected_sides)
}

/// Counts the selected sides per node, then groups every edge endpoint
/// into `port_candidates` by node and port track, in edge order.
fn collect_port_candidates(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    state: &mut PortAssignmentState,
) {
    let mut node_side_counts: HashMap<String, [usize; 4]> = HashMap::new();
    for (idx, edge) in graph.edges.iter().enumerate() {
        let (start_side, end_side) = state.selected_edge_sides[idx];
        bump_side_load(&mut node_side_counts, &edge.from, start_side);
        bump_side_load(&mut node_side_counts, &edge.to, end_side);
    }
    for (idx, edge) in graph.edges.iter().enumerate() {
        let Some((from, to)) = effective_edge_endpoint_layouts(graph, nodes, subgraphs, edge)
        else {
            continue;
        };
        let from_degree = state.node_degrees.get(&edge.from).copied().unwrap_or(0);
        let to_degree = state.node_degrees.get(&edge.to).copied().unwrap_or(0);
        let (start_side, end_side) = state.selected_edge_sides[idx];
        let start_counts = node_side_counts.get(&edge.from).copied().unwrap_or([0; 4]);
        let end_counts = node_side_counts.get(&edge.to).copied().unwrap_or([0; 4]);
        let from_anchor = anchor_point_for_node(&from, start_side, 0.0);
        let to_anchor = anchor_point_for_node(&to, end_side, 0.0);
        let start_other = ideal_port_pos((to_anchor.0, to_anchor.1), &from, start_side);
        let end_other = ideal_port_pos((from_anchor.0, from_anchor.1), &to, end_side);
        let start_track = port_track_for_assignment(&from, start_side, from_degree, start_counts);
        let end_track = port_track_for_assignment(&to, end_side, to_degree, end_counts);
        state
            .port_candidates
            .entry((edge.from.clone(), start_track))
            .or_default()
            .push(PortCandidate {
                edge_idx: idx,
                is_start: true,
                other_pos: start_other,
            });
        state
            .port_candidates
            .entry((edge.to.clone(), end_track))
            .or_default()
            .push(PortCandidate {
                edge_idx: idx,
                is_start: false,
                other_pos: end_other,
            });
    }
}

/// Spreads the candidates of every (node, track) group along the track and
/// writes the resulting start/end offsets into `edge_ports`.
fn assign_port_offsets(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
    port_candidates: HashMap<(String, PortTrack), Vec<PortCandidate>>,
    edge_ports: &mut [EdgePortInfo],
) {
    let routing_cell = routing_cell_size(config);
    for ((node_id, track), candidates) in port_candidates {
        let Some(node) = nodes.get(&node_id) else {
            continue;
        };
        assign_track_port_offsets(
            graph,
            config,
            routing_cell,
            node,
            track,
            &candidates,
            edge_ports,
        );
    }
}

/// Places the candidates of one (node, track) group: orders them by the
/// position of the far endpoint, blends that position with the rank, keeps
/// a minimum separation, then writes each offset (snapped and side-biased).
fn assign_track_port_offsets(
    graph: &Graph,
    config: &LayoutConfig,
    routing_cell: f32,
    node: &NodeLayout,
    track: PortTrack,
    candidates: &[PortCandidate],
    edge_ports: &mut [EdgePortInfo],
) {
    let mut min_other = f32::MAX;
    let mut max_other = f32::MIN;
    for candidate in candidates {
        min_other = min_other.min(candidate.other_pos);
        max_other = max_other.max(candidate.other_pos);
    }
    let span = (max_other - min_other).max(0.0);
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by(|&a, &b| {
        candidates[a]
            .other_pos
            .partial_cmp(&candidates[b].other_pos)
            .unwrap_or(Ordering::Equal)
    });
    let node_len = port_track_node_len(node, track);
    let pad = (node_len * config.flowchart.port_pad_ratio)
        .min(config.flowchart.port_pad_max)
        .max(config.flowchart.port_pad_min);
    let usable = (node_len - 2.0 * pad).max(1.0);
    let nominal_sep = usable / (candidates.len() as f32 + 1.0);
    let labeled_edges = count_labeled_candidates(graph, candidates);
    let min_sep = track_min_separation(
        candidates.len(),
        labeled_edges,
        nominal_sep,
        usable,
        routing_cell,
    );
    let snap_to_grid = config.flowchart.routing.snap_ports_to_grid
        && routing_cell > 0.0
        && min_sep >= routing_cell * 0.75;
    let node_start = port_track_node_start(node, track);
    let desired = desired_track_positions(candidates, &order, node_start, pad, usable, span);
    let assigned = separate_track_positions(&desired, candidates.len(), pad, usable, min_sep);
    for (rank, &cand_idx) in order.iter().enumerate() {
        let candidate = &candidates[cand_idx];
        let mut offset = assigned[cand_idx] - node_len / 2.0;
        if snap_to_grid {
            offset = (offset / routing_cell).round() * routing_cell;
        }
        if config.flowchart.port_side_bias != 0.0 {
            let side_bias_scale = if candidates.len() > 2 {
                1.0 + ((candidates.len() as f32 - 2.0) * 0.08).min(0.6)
            } else {
                1.0
            };
            offset += config.flowchart.port_side_bias
                * side_bias_scale
                * (rank as f32 - (candidates.len() as f32 - 1.0) / 2.0);
        }
        if let Some(info) = edge_ports.get_mut(candidate.edge_idx) {
            if candidate.is_start {
                info.start_offset = offset;
            } else {
                info.end_offset = offset;
            }
        }
    }
}

/// Number of candidates whose edge carries a non-blank center, start or end
/// label, as `f32`.
fn count_labeled_candidates(graph: &Graph, candidates: &[PortCandidate]) -> f32 {
    candidates
        .iter()
        .filter(|candidate| {
            graph.edges.get(candidate.edge_idx).is_some_and(|edge| {
                edge.label
                    .as_deref()
                    .is_some_and(|label| !label.trim().is_empty())
                    || edge
                        .start_label
                        .as_deref()
                        .is_some_and(|label| !label.trim().is_empty())
                    || edge
                        .end_label
                        .as_deref()
                        .is_some_and(|label| !label.trim().is_empty())
            })
        })
        .count() as f32
}

/// Minimum separation between neighbouring ports on a track: the nominal
/// separation boosted by labels and congestion, floored by the routing
/// grid, capped by what the usable length can hold.
fn track_min_separation(
    candidate_count: usize,
    labeled_edges: f32,
    nominal_sep: f32,
    usable: f32,
    routing_cell: f32,
) -> f32 {
    let congestion = candidate_count as f32;
    let sep_boost =
        1.0 + (labeled_edges * 0.07).min(0.35) + ((congestion - 3.0).max(0.0) * 0.03).min(0.25);
    let grid_floor = if routing_cell > 0.0 {
        routing_cell * 0.85
    } else {
        0.0
    };
    let desired_sep = (nominal_sep * sep_boost).max(grid_floor);
    let feasible_sep = if candidate_count <= 1 {
        usable
    } else {
        usable / (candidate_count as f32 - 0.15)
    };
    desired_sep.min(feasible_sep.max(nominal_sep))
}

/// Desired position of each candidate along the track, in `order`: a blend
/// of the far endpoint's position and the candidate's rank.
fn desired_track_positions(
    candidates: &[PortCandidate],
    order: &[usize],
    node_start: f32,
    pad: f32,
    usable: f32,
    span: f32,
) -> Vec<(usize, f32)> {
    let ideal_span = span;
    let span_frac = if usable > 1.0 {
        (ideal_span / usable).min(2.0)
    } else {
        1.0
    };
    let position_weight = (0.5 + 0.35 * span_frac).clamp(0.50, 0.85);
    let rank_weight = 1.0 - position_weight;
    order
        .iter()
        .enumerate()
        .map(|(rank, &idx)| {
            let candidate = &candidates[idx];
            let pos_in_node = candidate.other_pos - node_start;
            let t_pos = ((pos_in_node - pad) / usable).clamp(0.0, 1.0);
            let t_rank = (rank as f32 + 0.5) / candidates.len() as f32;
            let t = t_pos * position_weight + t_rank * rank_weight;
            let pos = pad + t * usable;
            (idx, pos)
        })
        .collect()
}

/// Pushes the desired positions apart by `min_sep`, forward from `pad` and
/// then backward from the track end. Returns positions by candidate index.
fn separate_track_positions(
    desired: &[(usize, f32)],
    candidate_count: usize,
    pad: f32,
    usable: f32,
    min_sep: f32,
) -> Vec<f32> {
    let mut assigned = vec![0.0; candidate_count];
    let mut prev = pad;
    for (order_idx, (cand_idx, pos)) in desired.iter().enumerate() {
        let mut p = *pos;
        if order_idx == 0 {
            p = p.max(pad);
        } else {
            p = p.max(prev + min_sep);
        }
        assigned[*cand_idx] = p;
        prev = p;
    }
    let mut next = pad + usable;
    for (order_idx, (cand_idx, _pos)) in desired.iter().enumerate().rev() {
        let mut p = assigned[*cand_idx];
        if order_idx + 1 == desired.len() {
            p = p.min(next);
        } else {
            p = p.min(next - min_sep);
        }
        assigned[*cand_idx] = p;
        next = p;
    }
    assigned
}
