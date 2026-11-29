use super::port_refine::effective_edge_endpoint_layouts;
use super::{EndpointRepairScore, EndpointRerouteRepairContext};
use crate::layout::flowchart::path_cleanup;
use crate::layout::routing::{
    EdgePortInfo, EdgeSide, RouteContext, Segment, edge_crossings_with_existing, path_bend_count,
    path_length, port_stub_length, route_edge_with_avoidance,
};
use crate::layout::{NodeLayout, SubgraphLayout};
use std::collections::BTreeMap;

pub(super) fn collect_other_flowchart_segments(
    routed_points: &[Vec<(f32, f32)>],
    excluded_idx: usize,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    for (idx, points) in routed_points.iter().enumerate() {
        if idx == excluded_idx {
            continue;
        }
        for segment in points.windows(2) {
            segments.push((segment[0], segment[1]));
        }
    }
    segments
}

fn endpoint_repair_score(
    points: &[(f32, f32)],
    edge: &crate::ir::Edge,
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    other_segments: &[Segment],
) -> EndpointRepairScore {
    let endpoint_direction_violations =
        path_cleanup::flowchart_endpoint_direction_violation_count(points, edge, nodes);
    let non_endpoint_hits = usize::from(path_cleanup::flowchart_path_hits_non_endpoint_nodes(
        points, &edge.from, &edge.to, nodes,
    ));
    let foreign_subgraph_hits = path_cleanup::flowchart_path_foreign_subgraph_hit_count(
        points, &edge.from, &edge.to, subgraphs,
    );
    let debt = path_cleanup::flowchart_endpoint_reentry_count(points, edge, nodes);
    let (crossings, overlap) = edge_crossings_with_existing(points, other_segments);
    let bends = path_bend_count(points);
    let len = path_length(points);
    EndpointRepairScore {
        hard: endpoint_direction_violations + non_endpoint_hits + foreign_subgraph_hits,
        endpoint_reentries: debt,
        crossings,
        overlap,
        bends,
        len,
    }
}

fn score_is_better(candidate: EndpointRepairScore, best: EndpointRepairScore) -> bool {
    if candidate.hard != best.hard {
        return candidate.hard < best.hard;
    }
    if candidate.endpoint_reentries != best.endpoint_reentries {
        return candidate.endpoint_reentries < best.endpoint_reentries;
    }
    if candidate.crossings != best.crossings {
        return candidate.crossings < best.crossings;
    }
    if (candidate.overlap - best.overlap).abs() > 0.05 {
        return candidate.overlap < best.overlap;
    }
    if candidate.bends != best.bends {
        return candidate.bends < best.bends;
    }
    candidate.len + 1.0 < best.len
}

fn endpoint_score_repairs_baseline(
    candidate: EndpointRepairScore,
    baseline: EndpointRepairScore,
) -> bool {
    candidate.hard < baseline.hard
        || (candidate.hard == baseline.hard
            && candidate.endpoint_reentries < baseline.endpoint_reentries)
}

pub(super) fn repair_flowchart_endpoint_reentries_by_rerouting(
    ctx: EndpointRerouteRepairContext<'_>,
    edge_ports: &mut [EdgePortInfo],
    routed_points: &mut [Vec<(f32, f32)>],
) {
    const SIDES: [EdgeSide; 4] = [
        EdgeSide::Left,
        EdgeSide::Right,
        EdgeSide::Top,
        EdgeSide::Bottom,
    ];
    for idx in 0..routed_points.len() {
        let Some(edge) = ctx.graph.edges.get(idx) else {
            continue;
        };
        if edge.from == edge.to || routed_points[idx].len() < 2 {
            continue;
        }
        let other_segments = collect_other_flowchart_segments(routed_points, idx);
        let baseline_score = endpoint_repair_score(
            &routed_points[idx],
            edge,
            ctx.nodes,
            ctx.subgraphs,
            &other_segments,
        );
        if baseline_score.hard == 0 && baseline_score.endpoint_reentries == 0 {
            continue;
        }

        let Some((from, to)) =
            effective_edge_endpoint_layouts(ctx.graph, ctx.nodes, ctx.subgraphs, edge)
        else {
            continue;
        };
        let current_port = edge_ports.get(idx).copied().unwrap_or(EdgePortInfo {
            start_side: EdgeSide::Right,
            end_side: EdgeSide::Left,
            start_offset: 0.0,
            end_offset: 0.0,
        });
        let stub_len = port_stub_length(ctx.config, &from, &to);
        let mut best_score = baseline_score;
        let mut best_points: Option<Vec<(f32, f32)>> = None;
        let mut best_port = current_port;

        for start_side in SIDES {
            for end_side in SIDES {
                let candidate_port = EdgePortInfo {
                    start_side,
                    end_side,
                    start_offset: if start_side == current_port.start_side {
                        current_port.start_offset
                    } else {
                        0.0
                    },
                    end_offset: if end_side == current_port.end_side {
                        current_port.end_offset
                    } else {
                        0.0
                    },
                };
                let route_ctx = RouteContext {
                    from_id: &edge.from,
                    to_id: &edge.to,
                    from: &from,
                    to: &to,
                    direction: ctx.graph.direction,
                    config: ctx.config,
                    obstacles: ctx.obstacles,
                    label_obstacles: ctx.label_obstacles,
                    fast_route: false,
                    base_offset: ctx.lane_offsets.get(idx).copied().unwrap_or_default(),
                    start_side: candidate_port.start_side,
                    end_side: candidate_port.end_side,
                    start_offset: candidate_port.start_offset,
                    end_offset: candidate_port.end_offset,
                    stub_len,
                    start_inset: if edge.arrow_start {
                        crate::edge_geometry::arrowhead_inset(ctx.graph.kind, edge.arrow_start_kind)
                    } else {
                        0.0
                    },
                    end_inset: if edge.arrow_end {
                        crate::edge_geometry::arrowhead_inset(ctx.graph.kind, edge.arrow_end_kind)
                    } else {
                        0.0
                    },
                    prefer_shorter_ties: true,
                    preferred_label_id: None,
                    preferred_label_center: None,
                    preferred_label_obstacle: None,
                    preferred_label_clearance: 0.0,
                    reserved_channels: ctx.reserved_channels,
                    force_preferred_label_via: false,
                    coarse_grid_retry: true,
                    allow_exterior_fallback: false,
                };
                let candidate = route_edge_with_avoidance(
                    &route_ctx,
                    None,
                    ctx.routing_grid,
                    Some(other_segments.as_slice()),
                );
                let score = endpoint_repair_score(
                    &candidate,
                    edge,
                    ctx.nodes,
                    ctx.subgraphs,
                    &other_segments,
                );
                if !endpoint_score_repairs_baseline(score, baseline_score) {
                    continue;
                }
                if score.len > baseline_score.len * 4.0 + ctx.config.node_spacing * 4.0 {
                    continue;
                }
                if score_is_better(score, best_score) {
                    best_score = score;
                    best_points = Some(candidate);
                    best_port = candidate_port;
                }
            }
        }

        if let Some(points) = best_points {
            routed_points[idx] = points;
            if let Some(port) = edge_ports.get_mut(idx) {
                *port = best_port;
            }
        }
    }
}
