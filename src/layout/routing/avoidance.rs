use super::candidates::{
    enforce_preferred_label_via, own_label_score, push_exterior_fallback_candidates,
    push_preferred_label_detour_candidates, push_reserved_channel_candidates, push_route_candidate,
    route_candidate_better, route_candidate_key,
};
use super::grid::{build_fallback_routing_grid, compress_path, route_edge_with_grid};
use super::metrics::{route_self_loop, route_self_loop_candidates};
use super::sides::{anchor_point_for_node, edge_sides, is_horizontal, port_stub_point};
use super::{
    CHANNEL_CANDIDATE_RATIO, EdgeOccupancy, ORTHO_STEP_MIN_SPACING, OVERLAP_DETOUR_MIN,
    OVERLAP_TRIGGER_MIN, OVERLAP_TRIGGER_RATIO, ROUTE_LENGTH_TIE_EPS, ROUTING_PAD_MIN_SPACING,
    ROUTING_PAD_RATIO, RouteCandidate, RouteContext, RouteEndpoints, RoutingGrid, Segment,
    segment_intersects_rect,
};

fn resolve_route_endpoints(ctx: &RouteContext<'_>) -> RouteEndpoints {
    let start = anchor_point_for_node(ctx.from, ctx.start_side, ctx.start_offset);
    let end = anchor_point_for_node(ctx.to, ctx.end_side, ctx.end_offset);
    let mut route_start = port_stub_point(start, ctx.start_side, ctx.stub_len);
    let mut route_end = port_stub_point(end, ctx.end_side, ctx.stub_len);

    // If a short port stub would immediately cross an unrelated node, collapse
    // only that stub. Keeping this in endpoint resolution prevents every route
    // candidate generator from having to duplicate the same safety check.
    let stub_hits_node = |a: (f32, f32), b: (f32, f32)| {
        ctx.obstacles.iter().any(|obstacle| {
            if obstacle.members.is_some() {
                return false;
            }
            if obstacle.id == ctx.from_id || obstacle.id == ctx.to_id {
                return false;
            }
            segment_intersects_rect(a, b, obstacle)
        })
    };
    if ctx.obstacles.len() <= 10 {
        if stub_hits_node(start, route_start) {
            route_start = start;
        }
        if stub_hits_node(route_end, end) {
            route_end = end;
        }
    }

    RouteEndpoints {
        start,
        end,
        route_start,
        route_end,
    }
}

pub(in crate::layout) fn route_edge_with_avoidance(
    ctx: &RouteContext<'_>,
    occupancy: Option<&EdgeOccupancy>,
    grid: Option<&RoutingGrid>,
    existing: Option<&[Segment]>,
) -> Vec<(f32, f32)> {
    if ctx.from_id == ctx.to_id {
        let existing_segments = existing.unwrap_or(&[]);
        let use_existing = !existing_segments.is_empty();
        let mut candidates: Vec<RouteCandidate> = Vec::new();

        let pad = ctx.config.node_spacing.max(ROUTING_PAD_MIN_SPACING) * ROUTING_PAD_RATIO;
        for points in route_self_loop_candidates(ctx.from, pad) {
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
        }
        push_route_candidate(
            route_self_loop(ctx.from, ctx.direction, ctx.config),
            ctx,
            existing_segments,
            use_existing,
            &mut candidates,
        );

        if candidates.is_empty() {
            return route_self_loop(ctx.from, ctx.direction, ctx.config);
        }

        let mut best_idx = None;
        let mut best_key = None;
        for (idx, candidate) in candidates.iter().enumerate() {
            let occupancy_score = occupancy.map(|grid| grid.score_path(&candidate.points));
            let key = route_candidate_key(candidate, occupancy_score);
            let better = route_candidate_better(ctx, key, best_key);
            if better {
                best_key = Some(key);
                best_idx = Some(idx);
            }
        }

        let Some(best_idx) = best_idx else {
            let mut fallback = compress_path(&route_self_loop(ctx.from, ctx.direction, ctx.config));
            enforce_preferred_label_via(&mut fallback, ctx);
            return crate::edge_geometry::apply_endpoint_insets(
                compress_path(&fallback),
                ctx.start_inset,
                ctx.end_inset,
            );
        };
        let mut best = compress_path(&candidates.swap_remove(best_idx).points);
        enforce_preferred_label_via(&mut best, ctx);
        return crate::edge_geometry::apply_endpoint_insets(
            compress_path(&best),
            ctx.start_inset,
            ctx.end_inset,
        );
    }

    let (_, _, is_backward) = edge_sides(ctx.from, ctx.to, ctx.direction);

    let endpoints = resolve_route_endpoints(ctx);
    let start = endpoints.start;
    let end = endpoints.end;
    let route_start = endpoints.route_start;
    let route_end = endpoints.route_end;
    if ctx.fast_route {
        let mut fast = endpoints.direct_path();
        enforce_preferred_label_via(&mut fast, ctx);
        return crate::edge_geometry::apply_endpoint_insets(
            compress_path(&fast),
            ctx.start_inset,
            ctx.end_inset,
        );
    }
    let mut candidates: Vec<RouteCandidate> = Vec::new();
    let existing_segments = existing.unwrap_or(&[]);
    let use_existing = !existing_segments.is_empty();

    // For backward edges, try routing around obstacles (both left and right)
    if is_backward {
        let pad = ctx.config.node_spacing.max(30.0);
        // Find the extents of any obstacle that blocks the direct path
        let mut min_left = f32::MAX;
        let mut max_right = 0.0f32;
        let mut min_top = f32::MAX;
        let mut max_bottom = 0.0f32;
        for obstacle in ctx.obstacles {
            if obstacle.id == ctx.from_id || obstacle.id == ctx.to_id {
                continue;
            }
            if let Some(members) = &obstacle.members
                && (members.contains(ctx.from_id) || members.contains(ctx.to_id))
            {
                continue;
            }
            // Check if obstacle vertically overlaps the edge path
            let obs_top = obstacle.y;
            let obs_bottom = obstacle.y + obstacle.height;
            let path_top = end.1.min(start.1);
            let path_bottom = start.1.max(end.1);
            if obs_top < path_bottom && obs_bottom > path_top {
                min_left = min_left.min(obstacle.x);
                max_right = max_right.max(obstacle.x + obstacle.width);
            }
            // Check if obstacle horizontally overlaps the edge span
            let obs_left = obstacle.x;
            let obs_right = obstacle.x + obstacle.width;
            let path_left = start.0.min(end.0);
            let path_right = start.0.max(end.0);
            if obs_left < path_right && obs_right > path_left {
                min_top = min_top.min(obs_top);
                max_bottom = max_bottom.max(obs_bottom);
            }
        }

        // Try routing around the right side first
        if max_right > 0.0 {
            let route_x = max_right + pad;
            let points = vec![
                route_start,
                (route_x, route_start.1),
                (route_x, route_end.1),
                route_end,
            ];
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
        }

        // Try routing under all blocking obstacles
        if max_bottom > 0.0 {
            let route_y = max_bottom + pad;
            let points = vec![
                route_start,
                (route_start.0, route_y),
                (route_end.0, route_y),
                route_end,
            ];
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
        }

        // Try routing above all blocking obstacles
        if min_top < f32::MAX {
            let route_y = min_top - pad;
            let points = vec![
                route_start,
                (route_start.0, route_y),
                (route_end.0, route_y),
                route_end,
            ];
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
        }

        // Try routing around the left side
        if min_left < f32::MAX {
            let route_x = min_left - pad;
            let points = vec![
                route_start,
                (route_x, route_start.1),
                (route_x, route_end.1),
                route_end,
            ];
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
        }
    }

    // Check if a direct line is possible (no obstacles in the way). Same-side
    // back edges are intentionally excluded from diagonal direct shortcuts:
    // their ports were chosen to route around the outside of the diagram, and a
    // direct diagonal between the two stubs visually cuts back through the flow.
    let direct_axis_aligned =
        (route_start.0 - route_end.0).abs() <= 1e-3 || (route_start.1 - route_end.1).abs() <= 1e-3;
    if direct_axis_aligned || !(is_backward && ctx.start_side == ctx.end_side) {
        let direct_path = vec![route_start, route_end];
        push_route_candidate(
            direct_path,
            ctx,
            existing_segments,
            use_existing,
            &mut candidates,
        );
    }

    push_preferred_label_detour_candidates(
        ctx,
        route_start,
        route_end,
        existing_segments,
        use_existing,
        &mut candidates,
    );

    push_reserved_channel_candidates(
        ctx,
        route_start,
        route_end,
        existing_segments,
        use_existing,
        &mut candidates,
    );

    if let Some(via) = ctx.preferred_label_center {
        let via_mid_x = via.0;
        let via_mid_y = via.1;
        let through_vertical = vec![
            route_start,
            (via_mid_x, route_start.1),
            (via_mid_x, via_mid_y),
            (via_mid_x, route_end.1),
            route_end,
        ];
        push_route_candidate(
            through_vertical,
            ctx,
            existing_segments,
            use_existing,
            &mut candidates,
        );

        let through_horizontal = vec![
            route_start,
            (route_start.0, via_mid_y),
            (via_mid_x, via_mid_y),
            (route_end.0, via_mid_y),
            route_end,
        ];
        push_route_candidate(
            through_horizontal,
            ctx,
            existing_segments,
            use_existing,
            &mut candidates,
        );
    }

    // Fall back to orthogonal routing with control points
    let step = ctx.config.node_spacing.max(ORTHO_STEP_MIN_SPACING) * ROUTING_PAD_RATIO;
    let mut offsets = vec![ctx.base_offset];
    for i in 1..=6 {
        let delta = step * i as f32;
        offsets.push(ctx.base_offset + delta);
        offsets.push(ctx.base_offset - delta);
    }

    let cross_axis_delta = if is_horizontal(ctx.direction) {
        (route_end.1 - route_start.1).abs()
    } else {
        (route_end.0 - route_start.0).abs()
    };
    let use_channel_candidates = (cross_axis_delta > step * CHANNEL_CANDIDATE_RATIO
        && ctx.obstacles.len() > 10)
        || is_backward
        || (ctx.start_side == ctx.end_side && ctx.obstacles.len() > 4);

    for (offset_rank, offset) in offsets.iter().copied().enumerate() {
        if is_horizontal(ctx.direction) {
            let mid_x = (route_start.0 + route_end.0) / 2.0 + offset;
            let points = vec![
                route_start,
                (mid_x, route_start.1),
                (mid_x, route_end.1),
                route_end,
            ];
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );

            let mid_y = (route_start.1 + route_end.1) / 2.0 + offset;
            let alt = vec![
                route_start,
                (route_start.0, mid_y),
                (route_end.0, mid_y),
                route_end,
            ];
            push_route_candidate(alt, ctx, existing_segments, use_existing, &mut candidates);

            if use_channel_candidates && offset_rank <= 3 {
                let near_start_x = route_start.0 + offset;
                let near_start = vec![
                    route_start,
                    (near_start_x, route_start.1),
                    (near_start_x, route_end.1),
                    route_end,
                ];
                push_route_candidate(
                    near_start,
                    ctx,
                    existing_segments,
                    use_existing,
                    &mut candidates,
                );

                let near_end_x = route_end.0 + offset;
                let near_end = vec![
                    route_start,
                    (near_end_x, route_start.1),
                    (near_end_x, route_end.1),
                    route_end,
                ];
                push_route_candidate(
                    near_end,
                    ctx,
                    existing_segments,
                    use_existing,
                    &mut candidates,
                );
            }
        } else {
            let mid_y = (route_start.1 + route_end.1) / 2.0 + offset;
            let points = vec![
                route_start,
                (route_start.0, mid_y),
                (route_end.0, mid_y),
                route_end,
            ];
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );

            let mid_x = (route_start.0 + route_end.0) / 2.0 + offset;
            let alt = vec![
                route_start,
                (mid_x, route_start.1),
                (mid_x, route_end.1),
                route_end,
            ];
            push_route_candidate(alt, ctx, existing_segments, use_existing, &mut candidates);

            if use_channel_candidates && offset_rank <= 3 {
                let near_start_y = route_start.1 + offset;
                let near_start = vec![
                    route_start,
                    (route_start.0, near_start_y),
                    (route_end.0, near_start_y),
                    route_end,
                ];
                push_route_candidate(
                    near_start,
                    ctx,
                    existing_segments,
                    use_existing,
                    &mut candidates,
                );

                let near_end_y = route_end.1 + offset;
                let near_end = vec![
                    route_start,
                    (route_start.0, near_end_y),
                    (route_end.0, near_end_y),
                    route_end,
                ];
                push_route_candidate(
                    near_end,
                    ctx,
                    existing_segments,
                    use_existing,
                    &mut candidates,
                );
            }
        }
    }

    let min_hits = candidates
        .iter()
        .map(|candidate| candidate.hits)
        .min()
        .unwrap_or(0);
    let min_own_label_score = candidates
        .iter()
        .map(|candidate| own_label_score(candidate.own_label))
        .min()
        .unwrap_or(0);
    let min_crossings = candidates
        .iter()
        .map(|candidate| candidate.cross)
        .min()
        .unwrap_or(0);
    let min_label_hits = candidates
        .iter()
        .map(|candidate| candidate.label_hits)
        .min()
        .unwrap_or(0);
    let min_overlap = candidates
        .iter()
        .map(|candidate| candidate.overlap)
        .fold(f32::INFINITY, f32::min);
    let mut needs_detour = min_crossings > 0
        || min_own_label_score > 0
        || min_label_hits > 0
        || (min_overlap.is_finite() && min_overlap >= OVERLAP_DETOUR_MIN);
    if min_hits == 0
        && let Some(occ) = occupancy
    {
        let mut best_idx = 0usize;
        let mut best_score = u32::MAX;
        let mut best_bends = usize::MAX;
        let mut best_len = f32::MAX;
        for (idx, candidate) in candidates.iter().enumerate() {
            let score = occ.score_path(&candidate.points);
            let bends = candidate.bends;
            let len = candidate.len;
            let better = if ctx.prefer_shorter_ties {
                score < best_score
                    || (score == best_score && len + ROUTE_LENGTH_TIE_EPS < best_len)
                    || (score == best_score
                        && (len - best_len).abs() <= ROUTE_LENGTH_TIE_EPS
                        && bends < best_bends)
            } else {
                score < best_score
                    || (score == best_score && bends < best_bends)
                    || (score == best_score && bends == best_bends && len < best_len)
            };
            if better {
                best_score = score;
                best_bends = bends;
                best_len = len;
                best_idx = idx;
            }
        }
        if let Some(candidate) = candidates.get(best_idx) {
            let overlap = occ.overlap_count(&candidate.points);
            let path_len = candidate.len;
            let overlap_trigger = ((path_len / occ.cell) * OVERLAP_TRIGGER_RATIO)
                .max(OVERLAP_TRIGGER_MIN)
                .ceil() as u32;
            if overlap >= overlap_trigger {
                needs_detour = true;
            }
        }
    }

    if min_hits > 0 || needs_detour {
        for i in 7..=9 {
            let delta = step * i as f32;
            for sign in [1.0, -1.0] {
                let offset = ctx.base_offset + sign * delta;
                let points = if is_horizontal(ctx.direction) {
                    let mid_x = (route_start.0 + route_end.0) / 2.0 + offset;
                    vec![
                        route_start,
                        (mid_x, route_start.1),
                        (mid_x, route_end.1),
                        route_end,
                    ]
                } else {
                    let mid_y = (route_start.1 + route_end.1) / 2.0 + offset;
                    vec![
                        route_start,
                        (route_start.0, mid_y),
                        (route_end.0, mid_y),
                        route_end,
                    ]
                };
                push_route_candidate(
                    points,
                    ctx,
                    existing_segments,
                    use_existing,
                    &mut candidates,
                );
            }
        }
    }

    let min_hits = candidates
        .iter()
        .map(|candidate| candidate.hits)
        .min()
        .unwrap_or(0);
    if (min_hits > 0 || needs_detour)
        && let Some(grid) = grid
    {
        let mut coarse_retry = false;
        if let Some(points) = route_edge_with_grid(ctx, grid, occupancy, route_start, route_end) {
            let before = candidates.len();
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
            if candidates.len() > before
                && let Some(candidate) = candidates.last()
            {
                coarse_retry = candidate.hits > 0
                    || own_label_score(candidate.own_label) > 0
                    || candidate.label_hits > 0
                    || candidate.cross > 0
                    || candidate.overlap >= OVERLAP_DETOUR_MIN;
            }
        } else {
            coarse_retry = true;
        }
        if coarse_retry
            && ctx.coarse_grid_retry
            && let Some(coarse) = build_fallback_routing_grid(ctx.obstacles, ctx.config, grid.cell)
            && let Some(points) =
                route_edge_with_grid(ctx, &coarse, occupancy, route_start, route_end)
        {
            push_route_candidate(
                points,
                ctx,
                existing_segments,
                use_existing,
                &mut candidates,
            );
        }
    }

    let min_hard_hits = candidates
        .iter()
        .map(|candidate| candidate.hard_hits)
        .min()
        .unwrap_or(usize::MAX);
    if ctx.allow_exterior_fallback
        && occupancy.is_none()
        && (candidates.is_empty() || min_hard_hits > 0)
    {
        push_exterior_fallback_candidates(
            ctx,
            route_start,
            route_end,
            existing_segments,
            use_existing,
            &mut candidates,
        );
    }

    if let Some(grid) = occupancy {
        let mut best_idx = None;
        let mut best_key = None;
        for (idx, candidate) in candidates.iter().enumerate() {
            let key = route_candidate_key(candidate, Some(grid.score_path(&candidate.points)));
            let better = route_candidate_better(ctx, key, best_key);
            if better {
                best_idx = Some(idx);
                best_key = Some(key);
            }
        }
        let Some(best_idx) = best_idx else {
            return endpoints.finish(ctx, vec![route_start, route_end]);
        };
        let best = candidates.swap_remove(best_idx);
        return endpoints.finish(ctx, best.points);
    }

    let mut best_idx = None;
    let mut best_key = None;
    for (idx, candidate) in candidates.iter().enumerate() {
        let key = route_candidate_key(candidate, None);
        let better = route_candidate_better(ctx, key, best_key);
        if better {
            best_idx = Some(idx);
            best_key = Some(key);
        }
    }
    let Some(best_idx) = best_idx else {
        return endpoints.finish(ctx, vec![route_start, route_end]);
    };
    let best = candidates.swap_remove(best_idx);
    endpoints.finish(ctx, best.points)
}
