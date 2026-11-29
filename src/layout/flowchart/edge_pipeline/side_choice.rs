use super::{BRANCHING_FAN_READABILITY_BONUS, NodeBounds, RoutedSideChoiceContext};
use crate::layout::NodeLayout;
use crate::layout::flowchart::roles;
use crate::layout::routing::{
    EdgeSide, RouteContext, edge_axis_is_horizontal, edge_crossings_with_existing, is_horizontal,
    path_bend_count, path_label_intersections, path_length, path_obstacle_intersections,
    port_stub_length, route_edge_with_avoidance, side_load_for_node,
};

pub(super) fn choose_outer_back_edge_sides(
    from: &NodeLayout,
    to: &NodeLayout,
    direction: crate::ir::Direction,
    bounds: Option<NodeBounds>,
    fallback: (EdgeSide, EdgeSide, bool),
) -> (EdgeSide, EdgeSide, bool) {
    let Some(bounds) = bounds else {
        return fallback;
    };

    if is_horizontal(direction) {
        let upper_clearance = from.y.min(to.y) - bounds.min_y;
        let lower_clearance = bounds.max_y - (from.y + from.height).max(to.y + to.height);
        let side = if (upper_clearance - lower_clearance).abs() <= 1.0 {
            let avg_y = (from.y + from.height * 0.5 + to.y + to.height * 0.5) * 0.5;
            if avg_y <= (bounds.min_y + bounds.max_y) * 0.5 {
                EdgeSide::Top
            } else {
                EdgeSide::Bottom
            }
        } else if upper_clearance <= lower_clearance {
            EdgeSide::Top
        } else {
            EdgeSide::Bottom
        };
        (side, side, fallback.2)
    } else {
        let left_clearance = from.x.min(to.x) - bounds.min_x;
        let right_clearance = bounds.max_x - (from.x + from.width).max(to.x + to.width);
        let side = if (left_clearance - right_clearance).abs() <= 1.0 {
            let avg_x = (from.x + from.width * 0.5 + to.x + to.width * 0.5) * 0.5;
            if avg_x <= (bounds.min_x + bounds.max_x) * 0.5 {
                EdgeSide::Left
            } else {
                EdgeSide::Right
            }
        } else if left_clearance <= right_clearance {
            EdgeSide::Left
        } else {
            EdgeSide::Right
        };
        (side, side, fallback.2)
    }
}

fn side_direction(side: EdgeSide) -> (f32, f32) {
    match side {
        EdgeSide::Left => (-1.0, 0.0),
        EdgeSide::Right => (1.0, 0.0),
        EdgeSide::Top => (0.0, -1.0),
        EdgeSide::Bottom => (0.0, 1.0),
    }
}

pub(super) fn node_center(node: &NodeLayout) -> (f32, f32) {
    (node.x + node.width * 0.5, node.y + node.height * 0.5)
}

fn side_alignment_penalty(side: EdgeSide, from: &NodeLayout, to: &NodeLayout) -> f32 {
    let (fx, fy) = node_center(from);
    let (tx, ty) = node_center(to);
    let dx = tx - fx;
    let dy = ty - fy;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let dir = side_direction(side);
    let dot = (dir.0 * dx + dir.1 * dy) / len;
    // Ports that point away from the opposite endpoint are visually surprising,
    // especially for low-degree leaves around diamonds and hubs. Keep the
    // penalty continuous so a route with much better hard geometry can still win.
    (1.0 - dot).max(0.0)
}

fn candidate_horizontal_sides(from: &NodeLayout, to: &NodeLayout) -> (EdgeSide, EdgeSide, bool) {
    let from_c = node_center(from);
    let to_c = node_center(to);
    if to_c.0 >= from_c.0 {
        (EdgeSide::Right, EdgeSide::Left, to.x + to.width < from.x)
    } else {
        (EdgeSide::Left, EdgeSide::Right, to.x > from.x + from.width)
    }
}

fn candidate_vertical_sides(from: &NodeLayout, to: &NodeLayout) -> (EdgeSide, EdgeSide, bool) {
    let from_c = node_center(from);
    let to_c = node_center(to);
    if to_c.1 >= from_c.1 {
        (EdgeSide::Bottom, EdgeSide::Top, to.y + to.height < from.y)
    } else {
        (EdgeSide::Top, EdgeSide::Bottom, to.y > from.y + from.height)
    }
}

pub(super) fn branching_fan_side_candidates(
    from: &NodeLayout,
    to: &NodeLayout,
    direction: crate::ir::Direction,
) -> [Option<(EdgeSide, EdgeSide, bool)>; 2] {
    if !matches!(from.shape, crate::ir::NodeShape::Diamond) {
        return [None, None];
    }

    let from_c = node_center(from);
    let to_c = node_center(to);
    let dx = to_c.0 - from_c.0;
    let dy = to_c.1 - from_c.1;
    const AXIS_EPSILON: f32 = 1.0;

    if !matches!(direction, crate::ir::Direction::TopDown) || dy <= AXIS_EPSILON {
        return [None, None];
    }

    match dx {
        x if x < -AXIS_EPSILON => [Some((EdgeSide::Left, EdgeSide::Top, false)), None],
        x if x > AXIS_EPSILON => [Some((EdgeSide::Right, EdgeSide::Top, false)), None],
        _ => [
            Some((EdgeSide::Left, EdgeSide::Top, false)),
            Some((EdgeSide::Right, EdgeSide::Top, false)),
        ],
    }
}

pub(super) fn is_branching_fan_candidate(
    from: &NodeLayout,
    to: &NodeLayout,
    direction: crate::ir::Direction,
    from_forward_branch_count: usize,
    start_side: EdgeSide,
    end_side: EdgeSide,
) -> bool {
    from_forward_branch_count >= 2
        && branching_fan_side_candidates(from, to, direction)
            .into_iter()
            .flatten()
            .any(|(candidate_start, candidate_end, _)| {
                candidate_start == start_side && candidate_end == end_side
            })
}

fn push_unique_side_candidate_limited(
    candidates: &mut Vec<(EdgeSide, EdgeSide, bool)>,
    candidate: (EdgeSide, EdgeSide, bool),
    limit: usize,
) {
    if candidates
        .iter()
        .any(|(start, end, _)| *start == candidate.0 && *end == candidate.1)
    {
        return;
    }
    if candidates.len() < limit.max(1) {
        candidates.push(candidate);
    }
}

fn push_priority_side_candidate_limited(
    candidates: &mut Vec<(EdgeSide, EdgeSide, bool)>,
    candidate: (EdgeSide, EdgeSide, bool),
    limit: usize,
) {
    if candidates
        .iter()
        .any(|(start, end, _)| *start == candidate.0 && *end == candidate.1)
    {
        return;
    }
    let limit = limit.max(1);
    if candidates.len() < limit {
        candidates.push(candidate);
    } else if let Some(slot) = candidates.last_mut() {
        *slot = candidate;
    }
}

pub(super) fn collect_routed_side_candidates(
    from: &NodeLayout,
    to: &NodeLayout,
    from_forward_branch_count: usize,
    primary: (EdgeSide, EdgeSide, bool),
    balanced: (EdgeSide, EdgeSide, bool),
    edge_role: roles::FlowchartEdgeRole,
    graph_direction: crate::ir::Direction,
    content_bounds: Option<NodeBounds>,
    limit: usize,
) -> Vec<(EdgeSide, EdgeSide, bool)> {
    let mut candidates = Vec::with_capacity(limit.max(1));
    push_unique_side_candidate_limited(&mut candidates, primary, limit);

    // Decision diamonds read more clearly when lateral forward branches fan
    // out through their lower side boundary while targets still receive the
    // edge on the diagram's main axis. Without this mixed-axis candidate, a TD
    // diamond can only choose Bottom/Top or Left/Right, forcing both branches
    // through the bottom apex before hooking sideways near their targets.
    if from_forward_branch_count >= 2 {
        for branching in branching_fan_side_candidates(from, to, graph_direction)
            .into_iter()
            .flatten()
        {
            push_unique_side_candidate_limited(&mut candidates, branching, limit);
        }
    }
    push_unique_side_candidate_limited(&mut candidates, balanced, limit);

    let horizontal = candidate_horizontal_sides(from, to);
    let vertical = candidate_vertical_sides(from, to);
    let from_c = node_center(from);
    let to_c = node_center(to);
    if (to_c.0 - from_c.0).abs() >= (to_c.1 - from_c.1).abs() {
        push_unique_side_candidate_limited(&mut candidates, horizontal, limit);
        push_unique_side_candidate_limited(&mut candidates, vertical, limit);
    } else {
        push_unique_side_candidate_limited(&mut candidates, vertical, limit);
        push_unique_side_candidate_limited(&mut candidates, horizontal, limit);
    }
    if edge_role.is_back_edge {
        push_priority_side_candidate_limited(
            &mut candidates,
            choose_outer_back_edge_sides(from, to, graph_direction, content_bounds, balanced),
            limit,
        );
    }
    candidates
}

pub(super) fn allow_low_degree_balancing_for_edge(
    edge: &crate::ir::Edge,
    edge_role: roles::FlowchartEdgeRole,
    from_degree: usize,
    to_degree: usize,
) -> bool {
    from_degree <= 4
        && to_degree <= 4
        && (edge.style == crate::ir::EdgeStyle::Dotted
            || edge_role.is_back_edge
            || edge_role.crosses_subgraph_boundary)
}

fn routed_side_candidate_score(
    from_id: &str,
    to_id: &str,
    from: &NodeLayout,
    to: &NodeLayout,
    candidate: (EdgeSide, EdgeSide, bool),
    primary: (EdgeSide, EdgeSide, bool),
    edge_role: roles::FlowchartEdgeRole,
    ctx: &RoutedSideChoiceContext<'_>,
) -> f32 {
    let route_ctx = RouteContext {
        from_id,
        to_id,
        from,
        to,
        direction: ctx.graph_direction,
        config: ctx.config,
        obstacles: ctx.obstacles,
        label_obstacles: ctx.label_obstacles,
        fast_route: ctx.profile.fast_route,
        base_offset: 0.0,
        start_side: candidate.0,
        end_side: candidate.1,
        start_offset: 0.0,
        end_offset: 0.0,
        stub_len: port_stub_length(ctx.config, from, to),
        start_inset: 0.0,
        end_inset: 0.0,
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
    let existing = (!ctx.existing_segments.is_empty()).then_some(ctx.existing_segments);
    let grid = ctx.profile.use_grid.then_some(ctx.routing_grid).flatten();
    let points = route_edge_with_avoidance(&route_ctx, None, grid, existing);
    let hard_hits = path_obstacle_intersections(&points, ctx.obstacles, from_id, to_id) as f32;
    let label_hits = path_label_intersections(&points, ctx.label_obstacles, None) as f32;
    let (crossings, overlap) = if ctx.existing_segments.is_empty() {
        (0usize, 0.0)
    } else {
        edge_crossings_with_existing(&points, ctx.existing_segments)
    };
    let bends = path_bend_count(&points) as f32;
    let len = path_length(&points);
    let from_load = side_load_for_node(ctx.side_loads, from_id, candidate.0) as f32;
    let to_load = side_load_for_node(ctx.side_loads, to_id, candidate.1) as f32;
    let congestion = from_load * from_load + to_load * to_load + (from_load + to_load) * 0.5;
    let from_degree = ctx.node_degrees.get(from_id).copied().unwrap_or(0);
    let to_degree = ctx.node_degrees.get(to_id).copied().unwrap_or(0);
    let low_degree_edge = from_degree <= 4 && to_degree <= 4;
    let primary_deviation = if candidate.0 == primary.0 && candidate.1 == primary.1 {
        0.0
    } else if low_degree_edge {
        24.0
    } else {
        8.0
    };
    let alignment = side_alignment_penalty(candidate.0, from, to)
        + side_alignment_penalty(candidate.1, to, from);
    let backward_penalty = if candidate.2 && !primary.2 { 8.0 } else { 0.0 };
    let back_edge_outer_bonus = if edge_role.is_back_edge
        && candidate.0 == candidate.1
        && edge_axis_is_horizontal(candidate.0) != edge_axis_is_horizontal(primary.0)
    {
        -10.0
    } else {
        0.0
    };
    let from_forward_branch_count = ctx
        .node_forward_branch_counts
        .get(from_id)
        .copied()
        .unwrap_or(0);
    let branching_fan_bonus = if is_branching_fan_candidate(
        from,
        to,
        ctx.graph_direction,
        from_forward_branch_count,
        candidate.0,
        candidate.1,
    ) {
        -BRANCHING_FAN_READABILITY_BONUS
    } else {
        0.0
    };

    hard_hits * 100_000.0
        + label_hits * 20_000.0
        + crossings as f32 * 1_600.0
        + overlap * 70.0
        + bends * 42.0
        + len * 0.09
        + congestion * 5.5
        + alignment * 34.0
        + primary_deviation
        + backward_penalty
        + back_edge_outer_bonus
        + branching_fan_bonus
}

pub(super) fn choose_routed_flowchart_sides(
    from_id: &str,
    to_id: &str,
    from: &NodeLayout,
    to: &NodeLayout,
    primary: (EdgeSide, EdgeSide, bool),
    balanced: (EdgeSide, EdgeSide, bool),
    edge_role: roles::FlowchartEdgeRole,
    ctx: &RoutedSideChoiceContext<'_>,
) -> (EdgeSide, EdgeSide, bool) {
    let candidates = collect_routed_side_candidates(
        from,
        to,
        ctx.node_forward_branch_counts
            .get(from_id)
            .copied()
            .unwrap_or(0),
        primary,
        balanced,
        edge_role,
        ctx.graph_direction,
        ctx.content_bounds,
        ctx.profile.max_candidates,
    );

    let scored_existing_segments = if ctx.profile.use_existing_segments {
        ctx.existing_segments
    } else {
        &[]
    };
    let scoring_ctx = RoutedSideChoiceContext {
        existing_segments: scored_existing_segments,
        ..*ctx
    };
    let mut best = primary;
    let mut best_score = f32::INFINITY;
    for candidate in candidates {
        let score = routed_side_candidate_score(
            from_id,
            to_id,
            from,
            to,
            candidate,
            primary,
            edge_role,
            &scoring_ctx,
        );
        if score < best_score {
            best_score = score;
            best = candidate;
        }
    }
    best
}
