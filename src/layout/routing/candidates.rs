use super::grid::insert_label_via_point;
use super::metrics::{
    edge_crossings_with_existing, path_existing_proximity_penalty, path_label_intersections,
    path_label_near_intersections, path_obstacle_intersections, path_obstacle_near_intersections,
};
use super::sides::is_horizontal;
use super::{
    EXTERIOR_FALLBACK_PAD_MIN, EXTERIOR_FALLBACK_PAD_RATIO, Obstacle, PreferredLabelMetrics,
    ROUTE_CROSSING_DETOUR_MIN_SPACING, ROUTE_CROSSING_DETOUR_RATIO, ROUTE_CROSSING_DETOUR_RELATIVE,
    ROUTE_LENGTH_TIE_EPS, ROUTE_OWN_LABEL_HARD_WEIGHT, ROUTE_OWN_LABEL_NEAR_WEIGHT,
    ROUTE_SOFT_EDGE_CLEARANCE, ROUTE_SOFT_LABEL_CLEARANCE, ROUTE_SOFT_NODE_CLEARANCE,
    ROUTE_VIA_TIE_EPS, ReservedRoutingChannel, ReservedRoutingChannelAxis, RouteCandidate,
    RouteCandidateOrderKey, RouteContext, path_bend_count, path_length,
    segment_hits_node_shape_interior,
};
use crate::config::LayoutConfig;
use std::cmp::Ordering;

pub(super) fn expand_obstacle(obstacle: &Obstacle, pad: f32) -> Obstacle {
    Obstacle {
        id: obstacle.id.clone(),
        x: obstacle.x - pad,
        y: obstacle.y - pad,
        width: obstacle.width + pad * 2.0,
        height: obstacle.height + pad * 2.0,
        members: obstacle.members.clone(),
    }
}

fn preferred_label_metrics(points: &[(f32, f32)], ctx: &RouteContext<'_>) -> PreferredLabelMetrics {
    let Some(obstacle) = ctx.preferred_label_obstacle else {
        return PreferredLabelMetrics::default();
    };
    let hard_hits = path_label_intersections(points, std::slice::from_ref(obstacle), None);
    let near_hits = path_label_near_intersections(
        points,
        std::slice::from_ref(obstacle),
        None,
        ctx.preferred_label_clearance.max(0.0),
    );
    PreferredLabelMetrics {
        hard_hits,
        near_hits,
    }
}

pub(super) fn own_label_score(own_label: PreferredLabelMetrics) -> usize {
    own_label
        .hard_hits
        .saturating_mul(ROUTE_OWN_LABEL_HARD_WEIGHT)
        .saturating_add(
            own_label
                .near_hits
                .saturating_mul(ROUTE_OWN_LABEL_NEAR_WEIGHT),
        )
}

pub(super) fn route_candidate_key(
    candidate: &RouteCandidate,
    occupancy_score: Option<u32>,
) -> RouteCandidateOrderKey {
    RouteCandidateOrderKey {
        hits: candidate.hits,
        own_label_score: own_label_score(candidate.own_label),
        cross: candidate.cross,
        label_hits: candidate.label_hits,
        overlap: candidate.overlap,
        via_dist: candidate.via_dist,
        bends: candidate.bends,
        len: candidate.len,
        occupancy_score,
    }
}

pub(super) fn route_candidate_better(
    ctx: &RouteContext<'_>,
    candidate: RouteCandidateOrderKey,
    best: Option<RouteCandidateOrderKey>,
) -> bool {
    let Some(best) = best else {
        return true;
    };
    if candidate.hits != best.hits {
        return candidate.hits < best.hits;
    }
    if candidate.own_label_score != best.own_label_score {
        return candidate.own_label_score < best.own_label_score;
    }
    if candidate.cross != best.cross {
        // Avoiding crossings is worth some extra path length, but not an
        // unbounded detour around the diagram (issue #79). The shorter route
        // wins only when the detour is disproportionate: each avoided
        // crossing justifies at most a fixed length premium, and the detour
        // must also be substantially longer than the direct route.
        let (fewer, more) = if candidate.cross < best.cross {
            (&candidate, &best)
        } else {
            (&best, &candidate)
        };
        let crossings_avoided = more.cross.saturating_sub(fewer.cross) as f32;
        let extra_len = fewer.len - more.len;
        let allowance = ctx
            .config
            .node_spacing
            .max(ROUTE_CROSSING_DETOUR_MIN_SPACING)
            * ROUTE_CROSSING_DETOUR_RATIO;
        if extra_len > crossings_avoided * allowance
            && extra_len > more.len * ROUTE_CROSSING_DETOUR_RELATIVE
        {
            return candidate.len < best.len;
        }
        return candidate.cross < best.cross;
    }
    if candidate.label_hits != best.label_hits {
        return candidate.label_hits < best.label_hits;
    }
    if (candidate.overlap - best.overlap).abs() > 1e-4 {
        return candidate.overlap < best.overlap;
    }
    if candidate.via_dist + ROUTE_VIA_TIE_EPS < best.via_dist {
        return true;
    }
    if (candidate.via_dist - best.via_dist).abs() > ROUTE_VIA_TIE_EPS {
        return false;
    }
    if ctx.prefer_shorter_ties {
        if candidate.len + ROUTE_LENGTH_TIE_EPS < best.len {
            return true;
        }
        if (candidate.len - best.len).abs() > ROUTE_LENGTH_TIE_EPS {
            return false;
        }
        if candidate.occupancy_score != best.occupancy_score
            && let (Some(score), Some(best_score)) =
                (candidate.occupancy_score, best.occupancy_score)
            && score != best_score
        {
            return score < best_score;
        }
        candidate.bends < best.bends
    } else {
        if candidate.bends != best.bends {
            return candidate.bends < best.bends;
        }
        if candidate.occupancy_score != best.occupancy_score
            && let (Some(score), Some(best_score)) =
                (candidate.occupancy_score, best.occupancy_score)
            && score != best_score
        {
            return score < best_score;
        }
        candidate.len < best.len
    }
}

pub(super) fn push_route_candidate(
    points: Vec<(f32, f32)>,
    ctx: &RouteContext<'_>,
    existing_segments: &[((f32, f32), (f32, f32))],
    use_existing: bool,
    candidates: &mut Vec<RouteCandidate>,
) {
    if points.len() < 2 || !path_coords_reasonable(&points) {
        return;
    }
    let hard_hits = path_obstacle_intersections(&points, ctx.obstacles, ctx.from_id, ctx.to_id);
    let endpoint_hits = path_endpoint_intrusions(&points, ctx);
    let hard_route_hits = hard_hits.saturating_add(endpoint_hits);
    let soft_hits = path_obstacle_near_intersections(
        &points,
        ctx.obstacles,
        ctx.from_id,
        ctx.to_id,
        ROUTE_SOFT_NODE_CLEARANCE,
    );
    let hits = hard_hits
        .saturating_mul(4)
        .saturating_add(endpoint_hits.saturating_mul(16))
        .saturating_add(soft_hits);
    let own_label = preferred_label_metrics(&points, ctx);
    let hard_labels =
        path_label_intersections(&points, ctx.label_obstacles, ctx.preferred_label_id);
    let soft_labels = path_label_near_intersections(
        &points,
        ctx.label_obstacles,
        ctx.preferred_label_id,
        ROUTE_SOFT_LABEL_CLEARANCE,
    );
    let labels = hard_labels.saturating_mul(4).saturating_add(soft_labels);
    let via_dist = ctx
        .preferred_label_center
        .map(|center| polyline_point_distance(&points, center))
        .unwrap_or(0.0);
    let (cross, mut overlap) = if use_existing {
        edge_crossings_with_existing(&points, existing_segments)
    } else {
        (0, 0.0)
    };
    if use_existing {
        overlap +=
            path_existing_proximity_penalty(&points, existing_segments, ROUTE_SOFT_EDGE_CLEARANCE);
    }
    let bends = path_bend_count(&points);
    let len = path_length(&points);
    candidates.push(RouteCandidate {
        points,
        hard_hits: hard_route_hits,
        hits,
        own_label,
        cross,
        label_hits: labels,
        overlap,
        via_dist,
        bends,
        len,
    });
}

pub(super) fn path_coords_reasonable(points: &[(f32, f32)]) -> bool {
    const LIMIT: f32 = 100_000.0;
    points
        .iter()
        .all(|(x, y)| x.is_finite() && y.is_finite() && x.abs() <= LIMIT && y.abs() <= LIMIT)
}

fn path_endpoint_intrusions(points: &[(f32, f32)], ctx: &RouteContext<'_>) -> usize {
    if points.len() < 2 || ctx.from_id == ctx.to_id {
        return 0;
    }
    // Candidate paths handed to the scorer start at `route_start` and end at
    // `route_end`, which are already outside the endpoint nodes (the true port
    // stubs are glued on later by `RouteEndpoints::finish`). No candidate
    // segment may therefore legitimately pass through either endpoint node,
    // so every segment is checked. Exempting the first/last segment here lets
    // congestion-averse candidates tunnel back through their own source node
    // for free, which later forces ugly orbit-shaped endpoint repairs.
    let mut hits = 0usize;
    for segment in points.windows(2) {
        if segment_hits_node_shape_interior(segment[0], segment[1], ctx.from) {
            hits += 1;
        }
        if segment_hits_node_shape_interior(segment[0], segment[1], ctx.to) {
            hits += 1;
        }
    }
    hits
}

pub(super) fn point_segment_distance(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let wx = p.0 - a.0;
    let wy = p.1 - a.1;
    let vv = vx * vx + vy * vy;
    if vv <= 1e-6 {
        let dx = p.0 - a.0;
        let dy = p.1 - a.1;
        return (dx * dx + dy * dy).sqrt();
    }
    let t = ((wx * vx + wy * vy) / vv).clamp(0.0, 1.0);
    let proj_x = a.0 + t * vx;
    let proj_y = a.1 + t * vy;
    let dx = p.0 - proj_x;
    let dy = p.1 - proj_y;
    (dx * dx + dy * dy).sqrt()
}

pub(in crate::layout) fn polyline_point_distance(points: &[(f32, f32)], point: (f32, f32)) -> f32 {
    if points.is_empty() {
        return f32::INFINITY;
    }
    if points.len() == 1 {
        let dx = points[0].0 - point.0;
        let dy = points[0].1 - point.1;
        return (dx * dx + dy * dy).sqrt();
    }
    let mut best = f32::INFINITY;
    for segment in points.windows(2) {
        best = best.min(point_segment_distance(segment[0], segment[1], point));
    }
    best
}

pub(super) fn enforce_preferred_label_via(points: &mut Vec<(f32, f32)>, ctx: &RouteContext<'_>) {
    if !ctx.force_preferred_label_via {
        return;
    }
    let Some(via) = ctx.preferred_label_center else {
        return;
    };
    if points.len() < 2 {
        return;
    }
    if polyline_point_distance(points, via) <= 0.6 {
        return;
    }
    insert_label_via_point(points, via, ctx.direction);
}

pub(super) fn push_preferred_label_detour_candidates(
    ctx: &RouteContext<'_>,
    route_start: (f32, f32),
    route_end: (f32, f32),
    existing_segments: &[((f32, f32), (f32, f32))],
    use_existing: bool,
    candidates: &mut Vec<RouteCandidate>,
) {
    let Some(obstacle) = ctx.preferred_label_obstacle else {
        return;
    };
    let expanded = expand_obstacle(obstacle, ctx.preferred_label_clearance.max(0.0));
    let left = expanded.x;
    let right = expanded.x + expanded.width;
    let top = expanded.y;
    let bottom = expanded.y + expanded.height;

    if is_horizontal(ctx.direction) {
        let forward = route_end.0 >= route_start.0;
        let (near_x, far_x) = if forward {
            (left, right)
        } else {
            (right, left)
        };
        for y in [top, bottom] {
            push_route_candidate(
                vec![
                    route_start,
                    (near_x, route_start.1),
                    (near_x, y),
                    (far_x, y),
                    (far_x, route_end.1),
                    route_end,
                ],
                ctx,
                existing_segments,
                use_existing,
                candidates,
            );
        }
    } else {
        let forward = route_end.1 >= route_start.1;
        let (near_y, far_y) = if forward {
            (top, bottom)
        } else {
            (bottom, top)
        };
        for x in [left, right] {
            push_route_candidate(
                vec![
                    route_start,
                    (route_start.0, near_y),
                    (x, near_y),
                    (x, far_y),
                    (route_end.0, far_y),
                    route_end,
                ],
                ctx,
                existing_segments,
                use_existing,
                candidates,
            );
        }
    }
}

fn channel_candidate_score(
    channel: &ReservedRoutingChannel,
    route_start: (f32, f32),
    route_end: (f32, f32),
    config: &LayoutConfig,
) -> Option<f32> {
    let channel_pad = (config.node_spacing * 1.2).max(24.0);
    let (span_min, span_max, mid_coord) = match channel.axis {
        ReservedRoutingChannelAxis::Vertical => (
            route_start.1.min(route_end.1),
            route_start.1.max(route_end.1),
            (route_start.0 + route_end.0) * 0.5,
        ),
        ReservedRoutingChannelAxis::Horizontal => (
            route_start.0.min(route_end.0),
            route_start.0.max(route_end.0),
            (route_start.1 + route_end.1) * 0.5,
        ),
    };

    let span_miss = if span_max < channel.span_min - channel_pad {
        channel.span_min - channel_pad - span_max
    } else if span_min > channel.span_max + channel_pad {
        span_min - channel.span_max - channel_pad
    } else {
        0.0
    };
    if span_miss > channel_pad * 2.0 {
        return None;
    }

    Some((channel.coord - mid_coord).abs() + span_miss * 1.5)
}

pub(super) fn push_reserved_channel_candidates(
    ctx: &RouteContext<'_>,
    route_start: (f32, f32),
    route_end: (f32, f32),
    existing_segments: &[((f32, f32), (f32, f32))],
    use_existing: bool,
    candidates: &mut Vec<RouteCandidate>,
) {
    if ctx.reserved_channels.is_empty() {
        return;
    }

    let direct_manhattan =
        (route_end.0 - route_start.0).abs() + (route_end.1 - route_start.1).abs();
    let max_detour = direct_manhattan * 2.4 + ctx.config.node_spacing * 5.0;
    let mut channels: Vec<(f32, ReservedRoutingChannel)> = ctx
        .reserved_channels
        .iter()
        .filter_map(|channel| {
            channel_candidate_score(channel, route_start, route_end, ctx.config)
                .map(|score| (score, *channel))
        })
        .collect();
    channels.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));

    for (_, channel) in channels.into_iter().take(8) {
        let points = match channel.axis {
            ReservedRoutingChannelAxis::Vertical => {
                let x = channel.coord;
                vec![route_start, (x, route_start.1), (x, route_end.1), route_end]
            }
            ReservedRoutingChannelAxis::Horizontal => {
                let y = channel.coord;
                vec![route_start, (route_start.0, y), (route_end.0, y), route_end]
            }
        };
        if path_length(&points) > max_detour {
            continue;
        }
        push_route_candidate(points, ctx, existing_segments, use_existing, candidates);
    }
}

fn obstacle_bounds_for_exterior_fallback(
    ctx: &RouteContext<'_>,
    route_start: (f32, f32),
    route_end: (f32, f32),
) -> Option<(f32, f32, f32, f32)> {
    let mut min_x = route_start.0.min(route_end.0);
    let mut max_x = route_start.0.max(route_end.0);
    let mut min_y = route_start.1.min(route_end.1);
    let mut max_y = route_start.1.max(route_end.1);
    let mut any = false;

    for obstacle in ctx.obstacles.iter().chain(ctx.label_obstacles.iter()) {
        if !obstacle.x.is_finite()
            || !obstacle.y.is_finite()
            || !obstacle.width.is_finite()
            || !obstacle.height.is_finite()
            || obstacle.width <= 0.0
            || obstacle.height <= 0.0
        {
            continue;
        }
        min_x = min_x.min(obstacle.x);
        max_x = max_x.max(obstacle.x + obstacle.width);
        min_y = min_y.min(obstacle.y);
        max_y = max_y.max(obstacle.y + obstacle.height);
        any = true;
    }

    any.then_some((min_x, max_x, min_y, max_y))
}

pub(super) fn push_exterior_fallback_candidates(
    ctx: &RouteContext<'_>,
    route_start: (f32, f32),
    route_end: (f32, f32),
    existing_segments: &[((f32, f32), (f32, f32))],
    use_existing: bool,
    candidates: &mut Vec<RouteCandidate>,
) {
    let Some((min_x, max_x, min_y, max_y)) =
        obstacle_bounds_for_exterior_fallback(ctx, route_start, route_end)
    else {
        return;
    };
    let pad =
        (ctx.config.node_spacing * EXTERIOR_FALLBACK_PAD_RATIO).max(EXTERIOR_FALLBACK_PAD_MIN);
    let left = min_x - pad;
    let right = max_x + pad;
    let top = min_y - pad;
    let bottom = max_y + pad;

    for x in [left, right] {
        push_route_candidate(
            vec![route_start, (x, route_start.1), (x, route_end.1), route_end],
            ctx,
            existing_segments,
            use_existing,
            candidates,
        );
    }
    for y in [top, bottom] {
        push_route_candidate(
            vec![route_start, (route_start.0, y), (route_end.0, y), route_end],
            ctx,
            existing_segments,
            use_existing,
            candidates,
        );
    }
    for x in [left, right] {
        for y in [top, bottom] {
            push_route_candidate(
                vec![
                    route_start,
                    (x, route_start.1),
                    (x, y),
                    (route_end.0, y),
                    route_end,
                ],
                ctx,
                existing_segments,
                use_existing,
                candidates,
            );
            push_route_candidate(
                vec![
                    route_start,
                    (route_start.0, y),
                    (x, y),
                    (x, route_end.1),
                    route_end,
                ],
                ctx,
                existing_segments,
                use_existing,
                candidates,
            );
        }
    }
}
