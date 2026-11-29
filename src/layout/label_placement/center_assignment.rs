use super::center_pose::{
    edge_relative_pose, flowchart_center_distance_limits, flowchart_center_label_obstacle_rect,
    flowchart_center_label_rect, flowchart_center_label_refine_cost, flowchart_pose_center_target,
    push_center_unique,
};
use super::geom::{
    overlap_area, overlap_stats, point_polyline_distance, polyline_rect_distance, rect_gap,
};
use super::{
    EdgeObstacle, FLOWCHART_OWN_EDGE_HARD_MAX_GAP, FlowchartBeamState, FlowchartCenterCandidate,
    FlowchartCenterLabelEntry, LABEL_OVERLAP_WIDE_THRESHOLD, OWN_EDGE_GAP_TARGET_FLOWCHART,
    ObstacleGrid, Rect,
};

pub(super) fn apply_flowchart_component_assignment(
    entries: &mut [FlowchartCenterLabelEntry],
    label_pad_x: f32,
    label_pad_y: f32,
    fixed_obstacles: &[Rect],
    edge_obstacles: &[EdgeObstacle],
    edge_grid: &ObstacleGrid,
) {
    if entries.is_empty() {
        return;
    }
    let candidate_table: Vec<Vec<FlowchartCenterCandidate>> = entries
        .iter()
        .map(|entry| {
            build_flowchart_candidate_set(
                entry,
                label_pad_x,
                label_pad_y,
                fixed_obstacles,
                edge_obstacles,
                edge_grid,
            )
        })
        .collect();
    let components = flowchart_entry_components(entries, label_pad_x, label_pad_y);
    for component in components {
        if component.is_empty() {
            continue;
        }
        // Very large components are better handled by downstream iterative passes.
        if component.len() > 12 {
            continue;
        }
        let assignment = solve_flowchart_component_assignment(
            &component,
            &candidate_table,
            entries,
            false,
            true,
        )
        .or_else(|| {
            solve_flowchart_component_assignment(
                &component,
                &candidate_table,
                entries,
                false,
                false,
            )
        });
        let Some(assignment) = assignment else {
            continue;
        };
        for (entry_idx, center) in assignment {
            entries[entry_idx].current_center = center;
        }
    }
}

fn solve_flowchart_component_assignment(
    component: &[usize],
    candidate_table: &[Vec<FlowchartCenterCandidate>],
    entries: &[FlowchartCenterLabelEntry],
    enforce_no_fixed_overlap: bool,
    enforce_center_band: bool,
) -> Option<Vec<(usize, (f32, f32))>> {
    let mut order: Vec<usize> = component.to_vec();
    order.sort_by(|&a, &b| {
        let a_center = candidate_table[a]
            .iter()
            .filter(|cand| cand.center_dist <= cand.center_hard_max)
            .count();
        let b_center = candidate_table[b]
            .iter()
            .filter(|cand| cand.center_dist <= cand.center_hard_max)
            .count();
        let a_strict = candidate_table[a]
            .iter()
            .filter(|cand| cand.fixed_overlap_count == 0)
            .count();
        let b_strict = candidate_table[b]
            .iter()
            .filter(|cand| cand.fixed_overlap_count == 0)
            .count();
        a_center
            .cmp(&b_center)
            .then_with(|| a_strict.cmp(&b_strict))
            .then_with(|| {
                let a_central_strict = candidate_table[a]
                    .iter()
                    .filter(|cand| {
                        cand.fixed_overlap_count == 0 && cand.center_dist <= cand.center_hard_max
                    })
                    .count();
                let b_central_strict = candidate_table[b]
                    .iter()
                    .filter(|cand| {
                        cand.fixed_overlap_count == 0 && cand.center_dist <= cand.center_hard_max
                    })
                    .count();
                a_central_strict.cmp(&b_central_strict)
            })
            .then_with(|| candidate_table[a].len().cmp(&candidate_table[b].len()))
            .then_with(|| {
                let area_a = entries[a].label_w * entries[a].label_h;
                let area_b = entries[b].label_w * entries[b].label_h;
                area_b
                    .partial_cmp(&area_a)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| entries[a].edge_idx.cmp(&entries[b].edge_idx))
    });

    let beam_width = match component.len() {
        0 | 1 => 1,
        2 => 36,
        3..=4 => 64,
        5..=6 => 84,
        _ => 108,
    };
    let cand_limit = match component.len() {
        0 | 1 => 48,
        2..=4 => 72,
        5..=7 => 92,
        _ => 112,
    };

    let mut beam: Vec<FlowchartBeamState> = vec![FlowchartBeamState {
        assignments: Vec::new(),
        rects: Vec::new(),
        primary: 0.0,
        drift: 0.0,
    }];

    for &entry_idx in &order {
        let candidates = &candidate_table[entry_idx];
        if candidates.is_empty() {
            return None;
        }
        let mut next: Vec<FlowchartBeamState> = Vec::new();
        for state in &beam {
            for (cand_idx, cand) in candidates.iter().enumerate().take(cand_limit) {
                if enforce_no_fixed_overlap && cand.fixed_overlap_count > 0 {
                    continue;
                }
                if enforce_center_band
                    && cand.center_dist.is_finite()
                    && cand.center_dist > cand.center_hard_max
                {
                    continue;
                }
                if state
                    .rects
                    .iter()
                    .any(|rect| overlap_area(rect, &cand.rect) > LABEL_OVERLAP_WIDE_THRESHOLD)
                {
                    continue;
                }

                let mut primary = state.primary + cand.cost.0;
                let drift = state.drift + cand.cost.1;

                if cand.own_gap.is_finite() {
                    if cand.own_gap > 3.5 {
                        let over = cand.own_gap - 3.5;
                        primary += over * over * 1.2;
                    }
                    if cand.own_gap < 1.1 {
                        let under = 1.1 - cand.own_gap;
                        primary += under * under * 16.0;
                    }
                    if cand.own_gap <= 0.35 {
                        primary += 48.0;
                    }
                }
                if cand.center_dist.is_finite() {
                    let norm = (cand.center_dist / cand.center_target.max(1e-3)).max(0.0);
                    if norm < 0.92 {
                        let shortage = 0.92 - norm;
                        primary += shortage * shortage * 4.5;
                    }
                    if cand.center_dist > cand.center_soft_max {
                        let over = cand.center_dist - cand.center_soft_max;
                        primary += over * over * 2.0;
                    }
                    if cand.center_dist > cand.center_hard_max {
                        let over = cand.center_dist - cand.center_hard_max;
                        primary += over * 14.0;
                    }
                    if norm > 1.0 {
                        let excess = norm - 1.0;
                        primary += excess * excess * 0.75;
                    }
                }
                let s_shift = (cand.s_norm - entries[entry_idx].initial_s_norm).abs();
                let d_shift = (cand.d_signed - entries[entry_idx].initial_d_signed).abs();
                primary += s_shift * 0.26;
                primary += d_shift * 0.02;

                if !enforce_no_fixed_overlap && cand.fixed_overlap_count > 0 {
                    primary += cand.fixed_overlap_count as f32 * 2.0;
                    primary += cand.fixed_overlap_area * 0.005;
                }
                for rect in &state.rects {
                    let gap = rect_gap(rect, &cand.rect);
                    if gap < 4.0 {
                        let shortage = 4.0 - gap;
                        primary += shortage * shortage * 0.08;
                    }
                }

                let mut assignments = state.assignments.clone();
                assignments.push((entry_idx, cand_idx));
                assignments.sort_unstable_by_key(|a| a.0);
                let mut rects = state.rects.clone();
                rects.push(cand.rect);
                next.push(FlowchartBeamState {
                    assignments,
                    rects,
                    primary,
                    drift,
                });
            }
        }
        if next.is_empty() {
            return None;
        }
        next.sort_by(|a, b| {
            a.primary
                .partial_cmp(&b.primary)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.drift
                        .partial_cmp(&b.drift)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.assignments.cmp(&b.assignments))
        });
        next.truncate(beam_width);
        beam = next;
    }

    let best = beam.into_iter().next()?;
    let resolved: Vec<(usize, (f32, f32))> = best
        .assignments
        .into_iter()
        .map(|(entry_idx, cand_idx)| {
            let center = candidate_table[entry_idx][cand_idx].center;
            (entry_idx, center)
        })
        .collect();
    Some(resolved)
}

fn build_flowchart_candidate_set(
    entry: &FlowchartCenterLabelEntry,
    label_pad_x: f32,
    label_pad_y: f32,
    fixed_obstacles: &[Rect],
    edge_obstacles: &[EdgeObstacle],
    edge_grid: &ObstacleGrid,
) -> Vec<FlowchartCenterCandidate> {
    let mut centers = entry.candidates.clone();
    push_center_unique(&mut centers, entry.current_center);
    push_center_unique(&mut centers, entry.initial_center);
    let (base_center_target, base_center_soft_max, base_center_hard_max) =
        flowchart_center_distance_limits(entry.label_h, label_pad_y);
    let center_soft_delta = (base_center_soft_max - base_center_target).max(0.0);
    let center_hard_delta = (base_center_hard_max - base_center_soft_max).max(0.0);

    let mut scored: Vec<FlowchartCenterCandidate> = Vec::new();
    for center in centers {
        let core_rect = flowchart_center_label_rect(
            center,
            entry.label_w,
            entry.label_h,
            label_pad_x,
            label_pad_y,
        );
        let obstacle_rect = flowchart_center_label_obstacle_rect(
            center,
            entry.label_w,
            entry.label_h,
            label_pad_x,
            label_pad_y,
        );
        let own_gap = polyline_rect_distance(&entry.edge_points, &core_rect);
        if own_gap.is_finite() && own_gap > FLOWCHART_OWN_EDGE_HARD_MAX_GAP + 4.0 {
            continue;
        }
        let center_dist = point_polyline_distance(center, &entry.edge_points);
        let center_target = flowchart_pose_center_target(
            &entry.edge_points,
            center,
            entry.label_w,
            entry.label_h,
            label_pad_x,
            label_pad_y,
        )
        .unwrap_or(base_center_target);
        let center_soft_max = center_target + center_soft_delta;
        let center_hard_max = center_soft_max + center_hard_delta;
        let (fixed_overlap_count, fixed_overlap_area) =
            overlap_stats(obstacle_rect, fixed_obstacles, LABEL_OVERLAP_WIDE_THRESHOLD);
        let mut cost = flowchart_center_label_refine_cost(
            entry,
            center,
            label_pad_x,
            label_pad_y,
            &[],
            fixed_obstacles,
            edge_obstacles,
            edge_grid,
        );
        if own_gap.is_finite() && own_gap > 4.0 {
            let over = own_gap - 4.0;
            cost.0 += over * over * 2.0;
        }
        if center_dist.is_finite() {
            if center_dist > center_soft_max {
                let over = center_dist - center_soft_max;
                cost.0 += over * over * 2.2;
            }
            if center_dist > center_hard_max {
                let over = center_dist - center_hard_max;
                cost.0 += over * 18.0;
            }
        }
        cost.0 += fixed_overlap_count as f32 * 1.5 + fixed_overlap_area * 0.002;
        let (s_norm, d_signed) =
            edge_relative_pose(&entry.edge_points, center).unwrap_or((0.5, 0.0));
        let s_shift = (s_norm - entry.initial_s_norm).abs();
        let d_shift = (d_signed - entry.initial_d_signed).abs();
        cost.0 += s_shift * 0.045 + d_shift * 0.012;
        scored.push(FlowchartCenterCandidate {
            center,
            rect: obstacle_rect,
            cost,
            own_gap,
            center_dist,
            center_target,
            center_soft_max,
            center_hard_max,
            fixed_overlap_count,
            fixed_overlap_area,
            s_norm,
            d_signed,
        });
    }
    scored.sort_by(|a, b| {
        a.cost
            .0
            .partial_cmp(&b.cost.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                let a_gap = (a.own_gap - OWN_EDGE_GAP_TARGET_FLOWCHART).abs();
                let b_gap = (b.own_gap - OWN_EDGE_GAP_TARGET_FLOWCHART).abs();
                a_gap
                    .partial_cmp(&b_gap)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.cost
                    .1
                    .partial_cmp(&b.cost.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.center
                    .0
                    .partial_cmp(&b.center.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.center
                    .1
                    .partial_cmp(&b.center.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    if scored.len() > 220 {
        scored.truncate(220);
    }
    scored
}

fn flowchart_entry_components(
    entries: &[FlowchartCenterLabelEntry],
    label_pad_x: f32,
    label_pad_y: f32,
) -> Vec<Vec<usize>> {
    if entries.is_empty() {
        return Vec::new();
    }
    let rects: Vec<Rect> = entries
        .iter()
        .map(|entry| {
            flowchart_center_label_obstacle_rect(
                entry.current_center,
                entry.label_w,
                entry.label_h,
                label_pad_x,
                label_pad_y,
            )
        })
        .collect();

    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); entries.len()];
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            let overlap = overlap_area(&rects[i], &rects[j]) > LABEL_OVERLAP_WIDE_THRESHOLD;
            let near = rect_gap(&rects[i], &rects[j]) <= 24.0;
            if !overlap && !near {
                continue;
            }
            neighbors[i].push(j);
            neighbors[j].push(i);
        }
    }

    let mut components: Vec<Vec<usize>> = Vec::new();
    let mut seen = vec![false; entries.len()];
    for start in 0..entries.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let mut comp = vec![start];
        while let Some(idx) = stack.pop() {
            for &next in &neighbors[idx] {
                if seen[next] {
                    continue;
                }
                seen[next] = true;
                stack.push(next);
                comp.push(next);
            }
        }
        comp.sort_unstable();
        components.push(comp);
    }
    components
}
