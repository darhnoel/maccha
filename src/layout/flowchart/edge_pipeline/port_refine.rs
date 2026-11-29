use super::side_choice::{
    allow_low_degree_balancing_for_edge, collect_routed_side_candidates,
    is_branching_fan_candidate, node_center,
};
use super::{
    PortRefinementContext, PortRouteCandidateContext, PortRouteScore, RoutedSideSearchProfile,
};
use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::flowchart::{path_cleanup, plan};
use crate::layout::routing::{
    EdgePortInfo, EdgeSide, Obstacle, RouteContext, Segment, anchor_point_for_node,
    edge_crossings_with_existing, edge_sides, edge_sides_balanced, ideal_port_pos, path_bend_count,
    path_label_intersections, path_length, path_obstacle_intersections, port_stub_length,
    route_edge_with_avoidance, routing_cell_size, side_is_vertical,
};
use crate::layout::{NodeLayout, SubgraphLayout, anchor_layout_for_edge_towards};
use std::collections::BTreeMap;

fn port_route_score_is_better(candidate: PortRouteScore, best: PortRouteScore) -> bool {
    if candidate.hard != best.hard {
        return candidate.hard < best.hard;
    }
    if candidate.endpoint_reentries != best.endpoint_reentries {
        return candidate.endpoint_reentries < best.endpoint_reentries;
    }
    if candidate.non_endpoint_hits != best.non_endpoint_hits {
        return candidate.non_endpoint_hits < best.non_endpoint_hits;
    }
    if candidate.bends != best.bends {
        return candidate.bends < best.bends;
    }
    if (candidate.len - best.len).abs() > 1.0 {
        return candidate.len < best.len;
    }
    if (candidate.offset_drift - best.offset_drift).abs() > 0.5 {
        return candidate.offset_drift < best.offset_drift;
    }
    if candidate.label_hits != best.label_hits {
        return candidate.label_hits < best.label_hits;
    }
    if candidate.crossings != best.crossings {
        return candidate.crossings < best.crossings;
    }
    if (candidate.overlap - best.overlap).abs() > 0.05 {
        return candidate.overlap < best.overlap;
    }
    if candidate.port_collisions != best.port_collisions {
        return candidate.port_collisions < best.port_collisions;
    }
    false
}

fn effective_edge_endpoint_layouts(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    edge: &crate::ir::Edge,
) -> Option<(NodeLayout, NodeLayout)> {
    let from_layout = nodes.get(&edge.from)?;
    let to_layout = nodes.get(&edge.to)?;
    let from = from_layout
        .anchor_subgraph
        .and_then(|anchor_idx| {
            subgraphs.get(anchor_idx).map(|sub| {
                anchor_layout_for_edge_towards(from_layout, sub, to_layout, graph.direction, true)
            })
        })
        .unwrap_or_else(|| from_layout.clone());
    let to = to_layout
        .anchor_subgraph
        .and_then(|anchor_idx| {
            subgraphs.get(anchor_idx).map(|sub| {
                anchor_layout_for_edge_towards(to_layout, sub, from_layout, graph.direction, false)
            })
        })
        .unwrap_or_else(|| to_layout.clone());
    Some((from, to))
}

/// `effective_edge_endpoint_layouts` for every edge, indexed by edge index.
/// It is a pure function of `graph`, `nodes` and `subgraphs`, so callers that
/// hold those unchanged can index this once-built vector instead.
pub(super) fn endpoint_layouts_for_edges(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
) -> Vec<Option<(NodeLayout, NodeLayout)>> {
    graph
        .edges
        .iter()
        .map(|edge| effective_edge_endpoint_layouts(graph, nodes, subgraphs, edge))
        .collect()
}

fn port_axis_center(node: &NodeLayout, side: EdgeSide) -> f32 {
    if side_is_vertical(side) {
        node.y + node.height / 2.0
    } else {
        node.x + node.width / 2.0
    }
}

fn max_port_offset_for_side(node: &NodeLayout, side: EdgeSide) -> f32 {
    if side_is_vertical(side) {
        (node.height / 2.0 - 1.0).max(0.0)
    } else {
        (node.width / 2.0 - 1.0).max(0.0)
    }
}

fn clamp_port_offset_for_side(node: &NodeLayout, side: EdgeSide, offset: f32) -> f32 {
    let max_offset = max_port_offset_for_side(node, side);
    if max_offset > 0.0 {
        offset.clamp(-max_offset, max_offset)
    } else {
        0.0
    }
}

fn ideal_offset_for_side(remote: (f32, f32), node: &NodeLayout, side: EdgeSide) -> f32 {
    clamp_port_offset_for_side(
        node,
        side,
        ideal_port_pos(remote, node, side) - port_axis_center(node, side),
    )
}

fn push_unique_offset(candidates: &mut Vec<f32>, value: f32, limit: usize) {
    if candidates
        .iter()
        .any(|existing| (*existing - value).abs() <= 0.75)
    {
        return;
    }
    if candidates.len() < limit.max(1) {
        candidates.push(value);
    }
}

fn port_offset_candidates(
    node: &NodeLayout,
    side: EdgeSide,
    current_offset: f32,
    remote: (f32, f32),
    config: &LayoutConfig,
    limit: usize,
) -> Vec<f32> {
    let mut offsets = Vec::with_capacity(limit.max(1));
    let current = clamp_port_offset_for_side(node, side, current_offset);
    let ideal = ideal_offset_for_side(remote, node, side);
    let step = routing_cell_size(config)
        .max(config.node_spacing * 0.18)
        .min(max_port_offset_for_side(node, side).max(1.0));

    push_unique_offset(&mut offsets, current, limit);
    push_unique_offset(&mut offsets, ideal, limit);
    push_unique_offset(&mut offsets, 0.0, limit);
    if limit > 3 && step > 0.5 {
        push_unique_offset(
            &mut offsets,
            clamp_port_offset_for_side(node, side, ideal + step),
            limit,
        );
        push_unique_offset(
            &mut offsets,
            clamp_port_offset_for_side(node, side, ideal - step),
            limit,
        );
    }
    offsets
}

fn port_refinement_offset_limit(_graph: &Graph, profile: RoutedSideSearchProfile) -> usize {
    profile.port_offset_candidates.max(1)
}

fn route_points_for_port_candidate(
    ctx: &PortRouteCandidateContext<'_>,
    port: EdgePortInfo,
    base_offset: f32,
) -> Vec<(f32, f32)> {
    let stub_len = port_stub_length(ctx.config, ctx.from, ctx.to);
    let route_ctx = RouteContext {
        from_id: &ctx.edge.from,
        to_id: &ctx.edge.to,
        from: ctx.from,
        to: ctx.to,
        direction: ctx.graph.direction,
        config: ctx.config,
        obstacles: ctx.obstacles,
        label_obstacles: ctx.label_obstacles,
        fast_route: ctx.profile.fast_route,
        base_offset,
        start_side: port.start_side,
        end_side: port.end_side,
        start_offset: port.start_offset,
        end_offset: port.end_offset,
        stub_len,
        start_inset: if ctx.edge.arrow_start {
            crate::edge_geometry::arrowhead_inset(ctx.graph.kind, ctx.edge.arrow_start_kind)
        } else {
            0.0
        },
        end_inset: if ctx.edge.arrow_end {
            crate::edge_geometry::arrowhead_inset(ctx.graph.kind, ctx.edge.arrow_end_kind)
        } else {
            0.0
        },
        prefer_shorter_ties: true,
        preferred_label_id: None,
        preferred_label_center: None,
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: false,
        coarse_grid_retry: true,
        allow_exterior_fallback: false,
    };
    let grid = ctx.profile.use_grid.then_some(ctx.routing_grid).flatten();
    // For full port refinement, generate the candidate's natural path first and
    // score crossings/overlap against provisional segments afterward. Feeding the
    // provisional segments into the router here makes straight backbone edges bend
    // just to avoid a preview-only conflict, which then defeats later straight-line
    // cleanup and produces visibly worse ports.
    route_edge_with_avoidance(&route_ctx, None, grid, None)
}

fn collect_port_choice_segments(
    graph: &Graph,
    endpoint_layouts: &[Option<(NodeLayout, NodeLayout)>],
    edge_ports: &[EdgePortInfo],
    excluded_idx: usize,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    for (idx, edge) in graph.edges.iter().enumerate() {
        if idx == excluded_idx || edge.from == edge.to {
            continue;
        }
        let Some(port) = edge_ports.get(idx).copied() else {
            continue;
        };
        let Some((from, to)) = endpoint_layouts[idx].as_ref() else {
            continue;
        };
        segments.push((
            anchor_point_for_node(from, port.start_side, port.start_offset),
            anchor_point_for_node(to, port.end_side, port.end_offset),
        ));
    }
    segments
}

fn port_collision_count(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    edge_ports: &[EdgePortInfo],
    edge_idx: usize,
    candidate: EdgePortInfo,
    config: &LayoutConfig,
) -> usize {
    let Some(edge) = graph.edges.get(edge_idx) else {
        return 0;
    };
    let min_sep = routing_cell_size(config)
        .max(config.node_spacing * 0.22)
        .min(28.0);
    let mut collisions = 0usize;
    for (other_idx, other_edge) in graph.edges.iter().enumerate() {
        if other_idx == edge_idx {
            continue;
        }
        let Some(other) = edge_ports.get(other_idx).copied() else {
            continue;
        };
        for (node_id, side, offset) in [
            (&edge.from, candidate.start_side, candidate.start_offset),
            (&edge.to, candidate.end_side, candidate.end_offset),
        ] {
            let Some(node) = nodes.get(node_id) else {
                continue;
            };
            let candidate_axis =
                port_axis_center(node, side) + clamp_port_offset_for_side(node, side, offset);
            for (other_node_id, other_side, other_offset) in [
                (&other_edge.from, other.start_side, other.start_offset),
                (&other_edge.to, other.end_side, other.end_offset),
            ] {
                if other_node_id == node_id && other_side == side {
                    let other_axis = port_axis_center(node, other_side)
                        + clamp_port_offset_for_side(node, other_side, other_offset);
                    if (candidate_axis - other_axis).abs() < min_sep {
                        collisions += 1;
                    }
                }
            }
        }
    }
    collisions
}

fn score_port_route_candidate(
    points: &[(f32, f32)],
    edge: &crate::ir::Edge,
    nodes: &BTreeMap<String, NodeLayout>,
    obstacles: &[Obstacle],
    label_obstacles: &[Obstacle],
    existing_segments: &[Segment],
    current: EdgePortInfo,
    candidate: EdgePortInfo,
    port_collisions: usize,
) -> PortRouteScore {
    let direction_violations =
        path_cleanup::flowchart_endpoint_direction_violation_count(points, edge, nodes);
    let obstacle_hits = path_obstacle_intersections(points, obstacles, &edge.from, &edge.to);
    let non_endpoint_hits = usize::from(path_cleanup::flowchart_path_hits_non_endpoint_nodes(
        points, &edge.from, &edge.to, nodes,
    ));
    let endpoint_reentries = path_cleanup::flowchart_endpoint_reentry_count(points, edge, nodes);
    let label_hits = path_label_intersections(points, label_obstacles, None);
    let (crossings, overlap) = if existing_segments.is_empty() {
        (0usize, 0.0)
    } else {
        edge_crossings_with_existing(points, existing_segments)
    };
    let side_drift = if candidate.start_side == current.start_side {
        (candidate.start_offset - current.start_offset).abs()
    } else {
        32.0 + candidate.start_offset.abs() * 0.25
    } + if candidate.end_side == current.end_side {
        (candidate.end_offset - current.end_offset).abs()
    } else {
        32.0 + candidate.end_offset.abs() * 0.25
    };
    PortRouteScore {
        hard: direction_violations + obstacle_hits,
        endpoint_reentries,
        non_endpoint_hits,
        label_hits,
        port_collisions,
        crossings,
        overlap,
        bends: path_bend_count(points),
        len: path_length(points),
        offset_drift: side_drift,
    }
}

pub(super) fn refine_flowchart_ports_with_route_candidates(
    ctx: PortRefinementContext<'_>,
    edge_ports: &mut [EdgePortInfo],
) {
    let offset_limit = port_refinement_offset_limit(ctx.graph, ctx.profile);
    let predicted_lane_assignments =
        plan::plan_edge_lanes(ctx.graph, ctx.nodes, ctx.subgraphs, ctx.config);
    let predicted_lane_offsets =
        predicted_lane_assignments.effective_offsets(edge_ports, ctx.graph.kind, ctx.config);
    let mut refined_edges = 0usize;
    for (idx, edge) in ctx.graph.edges.iter().enumerate() {
        if edge.from == edge.to {
            continue;
        }
        if ctx
            .profile
            .max_refined_edges
            .is_some_and(|limit| refined_edges >= limit)
        {
            break;
        }
        let Some(current) = edge_ports.get(idx).copied() else {
            continue;
        };
        let Some((from, to)) = ctx.endpoint_layouts[idx].as_ref() else {
            continue;
        };
        let base_offset = predicted_lane_offsets.get(idx).copied().unwrap_or_default();
        let (from_forward_branch_count, side_candidates) =
            refinement_side_candidates(&ctx, idx, edge, from, to, current);
        let existing_segments = if ctx.profile.use_existing_segments {
            collect_port_choice_segments(ctx.graph, ctx.endpoint_layouts, edge_ports, idx)
        } else {
            Vec::new()
        };
        let route_candidate_ctx = PortRouteCandidateContext {
            graph: ctx.graph,
            edge,
            from,
            to,
            obstacles: ctx.obstacles,
            label_obstacles: ctx.label_obstacles,
            routing_grid: ctx.routing_grid,
            config: ctx.config,
            profile: ctx.profile,
        };
        let search = PortCandidateSearch {
            ctx: &ctx,
            route_ctx: &route_candidate_ctx,
            edge_ports,
            existing_segments: &existing_segments,
            idx,
            current,
            base_offset,
            offset_limit,
            from_forward_branch_count,
        };
        let best_port = search.best_port(side_candidates);

        if let Some(port) = edge_ports.get_mut(idx) {
            *port = best_port;
        }
        refined_edges += 1;
    }
}

/// The side pairs to try for one edge, and the source node's forward branch
/// count. Back edges and branching fans keep only their current side pair.
fn refinement_side_candidates(
    ctx: &PortRefinementContext<'_>,
    idx: usize,
    edge: &crate::ir::Edge,
    from: &NodeLayout,
    to: &NodeLayout,
    current: EdgePortInfo,
) -> (usize, Vec<(EdgeSide, EdgeSide, bool)>) {
    let from_degree = ctx.node_degrees.get(&edge.from).copied().unwrap_or(0);
    let from_forward_branch_count = ctx
        .node_forward_branch_counts
        .get(&edge.from)
        .copied()
        .unwrap_or(0);
    let to_degree = ctx.node_degrees.get(&edge.to).copied().unwrap_or(0);
    let edge_role = ctx.edge_roles.get(idx).copied().unwrap_or_default();
    let primary = edge_sides(from, to, ctx.graph.direction);
    let balanced = edge_sides_balanced(
        &edge.from,
        &edge.to,
        from,
        to,
        allow_low_degree_balancing_for_edge(edge, edge_role, from_degree, to_degree),
        edge_role.is_back_edge,
        ctx.graph.direction,
        ctx.node_degrees,
        ctx.side_loads,
    );
    let mut side_candidates = collect_routed_side_candidates(
        from,
        to,
        from_forward_branch_count,
        primary,
        balanced,
        edge_role,
        ctx.graph.direction,
        ctx.content_bounds,
        ctx.profile.max_candidates,
    );
    // Back edges have their sides chosen deliberately so they exit into an
    // outer routing lane instead of cutting back through the forward flow.
    // Refinement here exists to tune the port *offset*, not to trade that
    // outer lane for a shorter mid-diagram shortcut, so keep only the
    // already-selected side pair for back edges.
    if edge_role.is_back_edge {
        side_candidates.retain(|(start_side, end_side, _)| {
            *start_side == current.start_side && *end_side == current.end_side
        });
        if side_candidates.is_empty() {
            side_candidates.push((current.start_side, current.end_side, true));
        }
    } else if is_branching_fan_candidate(
        from,
        to,
        ctx.graph.direction,
        from_forward_branch_count,
        current.start_side,
        current.end_side,
    ) {
        // Once route scoring selects a fan-out port pair, refinement should
        // tune the route around those semantic ports instead of collapsing
        // the branch back onto the main-axis apex.
        side_candidates.retain(|(start_side, end_side, _)| {
            *start_side == current.start_side && *end_side == current.end_side
        });
        if side_candidates.is_empty() {
            side_candidates.push((current.start_side, current.end_side, false));
        }
    }
    (from_forward_branch_count, side_candidates)
}

/// Per-edge state of the port offset search.
struct PortCandidateSearch<'a> {
    ctx: &'a PortRefinementContext<'a>,
    route_ctx: &'a PortRouteCandidateContext<'a>,
    edge_ports: &'a [EdgePortInfo],
    existing_segments: &'a [Segment],
    idx: usize,
    current: EdgePortInfo,
    base_offset: f32,
    offset_limit: usize,
    from_forward_branch_count: usize,
}

impl PortCandidateSearch<'_> {
    /// Scores the current port, then every side pair and offset pair in order,
    /// and returns the first best-scoring port (the current one unless a
    /// candidate beats it).
    fn best_port(&self, side_candidates: Vec<(EdgeSide, EdgeSide, bool)>) -> EdgePortInfo {
        let ctx = self.ctx;
        let edge = self.route_ctx.edge;
        let from = self.route_ctx.from;
        let to = self.route_ctx.to;
        let current = self.current;
        let baseline_points =
            route_points_for_port_candidate(self.route_ctx, current, self.base_offset);
        let baseline_collisions = port_collision_count(
            ctx.graph,
            ctx.nodes,
            self.edge_ports,
            self.idx,
            current,
            ctx.config,
        );
        let mut best_score = score_port_route_candidate(
            &baseline_points,
            edge,
            ctx.nodes,
            ctx.obstacles,
            ctx.label_obstacles,
            self.existing_segments,
            current,
            current,
            baseline_collisions,
        );
        let mut best_port = current;
        let remote_to = node_center(to);
        let remote_from = node_center(from);

        for (start_side, end_side, _) in side_candidates {
            let (start_offsets, end_offsets) =
                self.side_pair_offsets(start_side, end_side, remote_to, remote_from);
            for start_offset in &start_offsets {
                for end_offset in &end_offsets {
                    let candidate_port = EdgePortInfo {
                        start_side,
                        end_side,
                        start_offset: *start_offset,
                        end_offset: *end_offset,
                    };
                    let score = self.score_candidate(candidate_port);
                    if best_score.hard == 0 && score.hard > 0 {
                        continue;
                    }
                    if best_score.non_endpoint_hits == 0 && score.non_endpoint_hits > 0 {
                        continue;
                    }
                    if score.endpoint_reentries > best_score.endpoint_reentries {
                        continue;
                    }
                    if score.len > best_score.len * 3.0 + ctx.config.node_spacing * 4.0 {
                        continue;
                    }
                    if port_route_score_is_better(score, best_score) {
                        best_score = score;
                        best_port = candidate_port;
                    }
                }
            }
        }
        best_port
    }

    /// The start and end offsets to try for one side pair. A branching fan
    /// keeps its start port centred.
    fn side_pair_offsets(
        &self,
        start_side: EdgeSide,
        end_side: EdgeSide,
        remote_to: (f32, f32),
        remote_from: (f32, f32),
    ) -> (Vec<f32>, Vec<f32>) {
        let ctx = self.ctx;
        let from = self.route_ctx.from;
        let to = self.route_ctx.to;
        let current = self.current;
        let start_current = if start_side == current.start_side {
            current.start_offset
        } else {
            ideal_offset_for_side(remote_to, from, start_side)
        };
        let end_current = if end_side == current.end_side {
            current.end_offset
        } else {
            ideal_offset_for_side(remote_from, to, end_side)
        };
        let start_offsets = if is_branching_fan_candidate(
            from,
            to,
            ctx.graph.direction,
            self.from_forward_branch_count,
            start_side,
            end_side,
        ) {
            vec![0.0]
        } else {
            port_offset_candidates(
                from,
                start_side,
                start_current,
                remote_to,
                ctx.config,
                self.offset_limit,
            )
        };
        let end_offsets = port_offset_candidates(
            to,
            end_side,
            end_current,
            remote_from,
            ctx.config,
            self.offset_limit,
        );
        (start_offsets, end_offsets)
    }

    /// Routes and scores one candidate port against the current one.
    fn score_candidate(&self, candidate_port: EdgePortInfo) -> PortRouteScore {
        let ctx = self.ctx;
        let points =
            route_points_for_port_candidate(self.route_ctx, candidate_port, self.base_offset);
        let collisions = port_collision_count(
            ctx.graph,
            ctx.nodes,
            self.edge_ports,
            self.idx,
            candidate_port,
            ctx.config,
        );
        score_port_route_candidate(
            &points,
            self.route_ctx.edge,
            ctx.nodes,
            ctx.obstacles,
            ctx.label_obstacles,
            self.existing_segments,
            self.current,
            candidate_port,
            collisions,
        )
    }
}
