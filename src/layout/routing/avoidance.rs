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
        return route_self_loop_edge(ctx, occupancy, existing);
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
    let candidates: Vec<RouteCandidate> = Vec::new();
    let existing_segments = existing.unwrap_or(&[]);
    let use_existing = !existing_segments.is_empty();
    let mut route = AvoidanceCandidates {
        ctx,
        existing_segments,
        use_existing,
        route_start,
        route_end,
        candidates,
    };

    // For backward edges, try routing around obstacles (both left and right)
    if is_backward {
        route.push_backward_detour_candidates(start, end);
    }

    route.push_direct_candidate(is_backward);
    route.push_label_and_channel_candidates();

    // Fall back to orthogonal routing with control points
    let step = ctx.config.node_spacing.max(ORTHO_STEP_MIN_SPACING) * ROUTING_PAD_RATIO;
    let offsets = orthogonal_offsets(ctx.base_offset, step);
    let use_channel_candidates = route.use_channel_candidates(step, is_backward);
    route.push_orthogonal_offset_candidates(&offsets, use_channel_candidates);

    let min_hits = min_candidate_hits(&route.candidates);
    let mut needs_detour = candidates_need_detour(&route.candidates);
    if min_hits == 0
        && let Some(occ) = occupancy
        && occupancy_overlap_needs_detour(ctx, occ, &route.candidates)
    {
        needs_detour = true;
    }

    if min_hits > 0 || needs_detour {
        route.push_wide_offset_candidates(step);
    }

    let min_hits = min_candidate_hits(&route.candidates);
    if (min_hits > 0 || needs_detour)
        && let Some(grid) = grid
    {
        route.push_grid_candidates(grid, occupancy);
    }

    route.push_exterior_fallback_if_blocked(occupancy);

    if let Some(grid) = occupancy {
        return route.finish_best_with_occupancy(endpoints, grid);
    }

    route.finish_best_without_occupancy(endpoints)
}

/// Routes a self-loop edge (`from == to`): scores the self-loop candidates
/// and returns the inset best one, or a fallback self-loop.
fn route_self_loop_edge(
    ctx: &RouteContext<'_>,
    occupancy: Option<&EdgeOccupancy>,
    existing: Option<&[Segment]>,
) -> Vec<(f32, f32)> {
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
    crate::edge_geometry::apply_endpoint_insets(
        compress_path(&best),
        ctx.start_inset,
        ctx.end_inset,
    )
}

/// Offsets for the orthogonal fallback candidates: the base offset, then
/// `base ± step * i` for `i` in `1..=6`. The index of an offset in this list
/// is its `offset_rank`.
fn orthogonal_offsets(base_offset: f32, step: f32) -> Vec<f32> {
    let mut offsets = vec![base_offset];
    for i in 1..=6 {
        let delta = step * i as f32;
        offsets.push(base_offset + delta);
        offsets.push(base_offset - delta);
    }
    offsets
}

/// Fewest node hits over all candidates (0 when there are none).
fn min_candidate_hits(candidates: &[RouteCandidate]) -> usize {
    candidates
        .iter()
        .map(|candidate| candidate.hits)
        .min()
        .unwrap_or(0)
}

/// Whether even the best candidates cross edges, hit labels or overlap enough
/// that a wider detour is worth trying.
fn candidates_need_detour(candidates: &[RouteCandidate]) -> bool {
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
    min_crossings > 0
        || min_own_label_score > 0
        || min_label_hits > 0
        || (min_overlap.is_finite() && min_overlap >= OVERLAP_DETOUR_MIN)
}

/// Whether the candidate that the occupancy grid likes best still overlaps
/// existing edges often enough to trigger a detour.
fn occupancy_overlap_needs_detour(
    ctx: &RouteContext<'_>,
    occ: &EdgeOccupancy,
    candidates: &[RouteCandidate],
) -> bool {
    let best_idx = best_candidate_by_occupancy(ctx, occ, candidates);
    if let Some(candidate) = candidates.get(best_idx) {
        let overlap = occ.overlap_count(&candidate.points);
        let path_len = candidate.len;
        let overlap_trigger = ((path_len / occ.cell) * OVERLAP_TRIGGER_RATIO)
            .max(OVERLAP_TRIGGER_MIN)
            .ceil() as u32;
        if overlap >= overlap_trigger {
            return true;
        }
    }
    false
}

/// Index of the candidate with the lowest occupancy score, ties broken by
/// length then bends (`prefer_shorter_ties`) or by bends then length.
/// Returns 0 when there are no candidates.
fn best_candidate_by_occupancy(
    ctx: &RouteContext<'_>,
    occ: &EdgeOccupancy,
    candidates: &[RouteCandidate],
) -> usize {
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
    best_idx
}

/// Obstacle extents that block a backward edge, as found by
/// [`backward_blocking_extents`].
struct BlockingExtents {
    min_left: f32,
    max_right: f32,
    min_top: f32,
    max_bottom: f32,
}

/// Scans the obstacles (other than the endpoints and their containing
/// subgraphs) that overlap the edge's vertical or horizontal span.
fn backward_blocking_extents(
    ctx: &RouteContext<'_>,
    start: (f32, f32),
    end: (f32, f32),
) -> BlockingExtents {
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
    BlockingExtents {
        min_left,
        max_right,
        min_top,
        max_bottom,
    }
}

/// The growing candidate list of one non-self-loop edge, plus the per-edge
/// inputs every candidate generator shares. Generators push in the order
/// `route_edge_with_avoidance` calls them; that order feeds the tie-breaks
/// of `route_candidate_better`.
struct AvoidanceCandidates<'r, 'a> {
    ctx: &'r RouteContext<'a>,
    existing_segments: &'r [Segment],
    use_existing: bool,
    route_start: (f32, f32),
    route_end: (f32, f32),
    candidates: Vec<RouteCandidate>,
}

impl AvoidanceCandidates<'_, '_> {
    fn push(&mut self, points: Vec<(f32, f32)>) {
        push_route_candidate(
            points,
            self.ctx,
            self.existing_segments,
            self.use_existing,
            &mut self.candidates,
        );
    }

    /// Backward edges: detours right of, under, above and left of the
    /// blocking obstacles, in that order.
    fn push_backward_detour_candidates(&mut self, start: (f32, f32), end: (f32, f32)) {
        let route_start = self.route_start;
        let route_end = self.route_end;
        let pad = self.ctx.config.node_spacing.max(30.0);
        let BlockingExtents {
            min_left,
            max_right,
            min_top,
            max_bottom,
        } = backward_blocking_extents(self.ctx, start, end);

        // Try routing around the right side first
        if max_right > 0.0 {
            let route_x = max_right + pad;
            let points = vec![
                route_start,
                (route_x, route_start.1),
                (route_x, route_end.1),
                route_end,
            ];
            self.push(points);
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
            self.push(points);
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
            self.push(points);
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
            self.push(points);
        }
    }

    /// The straight `route_start -> route_end` candidate.
    fn push_direct_candidate(&mut self, is_backward: bool) {
        let ctx = self.ctx;
        let route_start = self.route_start;
        let route_end = self.route_end;
        // Check if a direct line is possible (no obstacles in the way). Same-side
        // back edges are intentionally excluded from diagonal direct shortcuts:
        // their ports were chosen to route around the outside of the diagram, and a
        // direct diagonal between the two stubs visually cuts back through the flow.
        let direct_axis_aligned = (route_start.0 - route_end.0).abs() <= 1e-3
            || (route_start.1 - route_end.1).abs() <= 1e-3;
        if direct_axis_aligned || !(is_backward && ctx.start_side == ctx.end_side) {
            let direct_path = vec![route_start, route_end];
            self.push(direct_path);
        }
    }

    /// Preferred-label detours, reserved channels, then the two routes
    /// through the preferred label centre (vertical first).
    fn push_label_and_channel_candidates(&mut self) {
        let ctx = self.ctx;
        let route_start = self.route_start;
        let route_end = self.route_end;
        push_preferred_label_detour_candidates(
            ctx,
            route_start,
            route_end,
            self.existing_segments,
            self.use_existing,
            &mut self.candidates,
        );

        push_reserved_channel_candidates(
            ctx,
            route_start,
            route_end,
            self.existing_segments,
            self.use_existing,
            &mut self.candidates,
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
            self.push(through_vertical);

            let through_horizontal = vec![
                route_start,
                (route_start.0, via_mid_y),
                (via_mid_x, via_mid_y),
                (route_end.0, via_mid_y),
                route_end,
            ];
            self.push(through_horizontal);
        }
    }

    /// Whether the orthogonal fallback also tries channels next to the start
    /// and end stubs.
    fn use_channel_candidates(&self, step: f32, is_backward: bool) -> bool {
        let ctx = self.ctx;
        let route_start = self.route_start;
        let route_end = self.route_end;
        let cross_axis_delta = if is_horizontal(ctx.direction) {
            (route_end.1 - route_start.1).abs()
        } else {
            (route_end.0 - route_start.0).abs()
        };
        (cross_axis_delta > step * CHANNEL_CANDIDATE_RATIO && ctx.obstacles.len() > 10)
            || is_backward
            || (ctx.start_side == ctx.end_side && ctx.obstacles.len() > 4)
    }

    /// Orthogonal fallback candidates, one group per offset, in offset order.
    fn push_orthogonal_offset_candidates(&mut self, offsets: &[f32], use_channel_candidates: bool) {
        for (offset_rank, offset) in offsets.iter().copied().enumerate() {
            if is_horizontal(self.ctx.direction) {
                self.push_horizontal_offset_candidates(offset_rank, offset, use_channel_candidates);
            } else {
                self.push_vertical_offset_candidates(offset_rank, offset, use_channel_candidates);
            }
        }
    }

    /// Horizontal layouts: mid-x, mid-y, then (for the first four offsets)
    /// the near-start and near-end channels.
    fn push_horizontal_offset_candidates(
        &mut self,
        offset_rank: usize,
        offset: f32,
        use_channel_candidates: bool,
    ) {
        let route_start = self.route_start;
        let route_end = self.route_end;
        let mid_x = (route_start.0 + route_end.0) / 2.0 + offset;
        let points = vec![
            route_start,
            (mid_x, route_start.1),
            (mid_x, route_end.1),
            route_end,
        ];
        self.push(points);

        let mid_y = (route_start.1 + route_end.1) / 2.0 + offset;
        let alt = vec![
            route_start,
            (route_start.0, mid_y),
            (route_end.0, mid_y),
            route_end,
        ];
        self.push(alt);

        if use_channel_candidates && offset_rank <= 3 {
            let near_start_x = route_start.0 + offset;
            let near_start = vec![
                route_start,
                (near_start_x, route_start.1),
                (near_start_x, route_end.1),
                route_end,
            ];
            self.push(near_start);

            let near_end_x = route_end.0 + offset;
            let near_end = vec![
                route_start,
                (near_end_x, route_start.1),
                (near_end_x, route_end.1),
                route_end,
            ];
            self.push(near_end);
        }
    }

    /// Vertical layouts: mid-y, mid-x, then (for the first four offsets)
    /// the near-start and near-end channels.
    fn push_vertical_offset_candidates(
        &mut self,
        offset_rank: usize,
        offset: f32,
        use_channel_candidates: bool,
    ) {
        let route_start = self.route_start;
        let route_end = self.route_end;
        let mid_y = (route_start.1 + route_end.1) / 2.0 + offset;
        let points = vec![
            route_start,
            (route_start.0, mid_y),
            (route_end.0, mid_y),
            route_end,
        ];
        self.push(points);

        let mid_x = (route_start.0 + route_end.0) / 2.0 + offset;
        let alt = vec![
            route_start,
            (mid_x, route_start.1),
            (mid_x, route_end.1),
            route_end,
        ];
        self.push(alt);

        if use_channel_candidates && offset_rank <= 3 {
            let near_start_y = route_start.1 + offset;
            let near_start = vec![
                route_start,
                (route_start.0, near_start_y),
                (route_end.0, near_start_y),
                route_end,
            ];
            self.push(near_start);

            let near_end_y = route_end.1 + offset;
            let near_end = vec![
                route_start,
                (route_start.0, near_end_y),
                (route_end.0, near_end_y),
                route_end,
            ];
            self.push(near_end);
        }
    }

    /// Wider mid-line detours at `base ± step * i` for `i` in `7..=9`.
    fn push_wide_offset_candidates(&mut self, step: f32) {
        let ctx = self.ctx;
        let route_start = self.route_start;
        let route_end = self.route_end;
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
                self.push(points);
            }
        }
    }

    /// Grid-routed candidate, plus a coarse-grid retry when the grid finds
    /// no route or its route is still poor.
    fn push_grid_candidates(&mut self, grid: &RoutingGrid, occupancy: Option<&EdgeOccupancy>) {
        let ctx = self.ctx;
        let route_start = self.route_start;
        let route_end = self.route_end;
        let mut coarse_retry = false;
        if let Some(points) = route_edge_with_grid(ctx, grid, occupancy, route_start, route_end) {
            let before = self.candidates.len();
            self.push(points);
            if self.candidates.len() > before
                && let Some(candidate) = self.candidates.last()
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
            self.push(points);
        }
    }

    /// Exterior fallback routes, when allowed, there is no occupancy grid and
    /// every candidate (if any) hits a hard obstacle.
    fn push_exterior_fallback_if_blocked(&mut self, occupancy: Option<&EdgeOccupancy>) {
        let ctx = self.ctx;
        let min_hard_hits = self
            .candidates
            .iter()
            .map(|candidate| candidate.hard_hits)
            .min()
            .unwrap_or(usize::MAX);
        if ctx.allow_exterior_fallback
            && occupancy.is_none()
            && (self.candidates.is_empty() || min_hard_hits > 0)
        {
            push_exterior_fallback_candidates(
                ctx,
                self.route_start,
                self.route_end,
                self.existing_segments,
                self.use_existing,
                &mut self.candidates,
            );
        }
    }

    /// Picks the best candidate scored with the occupancy grid and finishes
    /// it, or finishes the straight stub-to-stub line when there is none.
    /// Kept separate from `finish_best_without_occupancy` on purpose.
    fn finish_best_with_occupancy(
        mut self,
        endpoints: RouteEndpoints,
        grid: &EdgeOccupancy,
    ) -> Vec<(f32, f32)> {
        let ctx = self.ctx;
        let mut best_idx = None;
        let mut best_key = None;
        for (idx, candidate) in self.candidates.iter().enumerate() {
            let key = route_candidate_key(candidate, Some(grid.score_path(&candidate.points)));
            let better = route_candidate_better(ctx, key, best_key);
            if better {
                best_idx = Some(idx);
                best_key = Some(key);
            }
        }
        let Some(best_idx) = best_idx else {
            return endpoints.finish(ctx, vec![self.route_start, self.route_end]);
        };
        let best = self.candidates.swap_remove(best_idx);
        endpoints.finish(ctx, best.points)
    }

    /// Picks the best candidate without occupancy scores and finishes it, or
    /// finishes the straight stub-to-stub line when there is none.
    /// Kept separate from `finish_best_with_occupancy` on purpose.
    fn finish_best_without_occupancy(mut self, endpoints: RouteEndpoints) -> Vec<(f32, f32)> {
        let ctx = self.ctx;
        let mut best_idx = None;
        let mut best_key = None;
        for (idx, candidate) in self.candidates.iter().enumerate() {
            let key = route_candidate_key(candidate, None);
            let better = route_candidate_better(ctx, key, best_key);
            if better {
                best_idx = Some(idx);
                best_key = Some(key);
            }
        }
        let Some(best_idx) = best_idx else {
            return endpoints.finish(ctx, vec![self.route_start, self.route_end]);
        };
        let best = self.candidates.swap_remove(best_idx);
        endpoints.finish(ctx, best.points)
    }
}
