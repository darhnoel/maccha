use std::collections::BTreeMap;

use crate::config::LayoutConfig;
use crate::ir::{Edge, EdgeStyle, Graph, NodeShape, NodeStyle};
use crate::layout::routing::edge_crossings_with_existing;
use crate::layout::{NodeLayout, SubgraphLayout, TextBlock};

use super::crossing_repair::best_pair_priority_crossing_candidate;
use super::deoverlap::flowchart_path_overlap_with_prior;
use super::simplify::collapse_axis_aligned_runs;
use super::{
    append_path_segments, collapse_axis_aligned_flowchart_handoffs,
    detour_flowchart_paths_around_non_endpoint_nodes, flowchart_endpoint_direction_violation_count,
    flowchart_endpoint_reentry_count, flowchart_path_foreign_subgraph_hit_count,
    flowchart_path_hits_non_endpoint_nodes, repair_flowchart_endpoint_reentries,
    repair_flowchart_orthogonal_crossings,
};

fn edge(from: &str, to: &str) -> Edge {
    Edge {
        id: None,
        from: from.to_string(),
        to: to.to_string(),
        label: None,
        start_label: None,
        end_label: None,
        directed: true,
        arrow_start: false,
        arrow_end: true,
        arrow_start_kind: None,
        arrow_end_kind: None,
        start_decoration: None,
        end_decoration: None,
        style: EdgeStyle::Solid,
    }
}

fn node_layout(id: &str, x: f32, y: f32, width: f32, height: f32) -> NodeLayout {
    NodeLayout {
        id: id.to_string(),
        x,
        y,
        width,
        height,
        label: TextBlock {
            lines: vec![id.to_string()],
            width: 20.0,
            height: 12.0,
        },
        shape: NodeShape::Rectangle,
        style: NodeStyle::default(),
        link: None,
        anchor_subgraph: None,
        hidden: false,
        icon: None,
    }
}

fn subgraph_layout(label: &str, x: f32, y: f32, width: f32, height: f32) -> SubgraphLayout {
    SubgraphLayout {
        index: 0,
        id: Some(label.to_string()),
        label: label.to_string(),
        label_block: TextBlock {
            lines: vec![label.to_string()],
            width: 20.0,
            height: 12.0,
        },
        nodes: vec![format!("{label}-member")],
        x,
        y,
        width,
        height,
        style: NodeStyle::default(),
        icon: None,
    }
}

#[test]
fn endpoint_reentry_repair_expands_past_short_inside_self_loop_segment() {
    let mut graph = Graph::new();
    graph.edges = vec![edge("B", "B")];
    let mut nodes = BTreeMap::new();
    nodes.insert("B".to_string(), node_layout("B", 0.0, 10.0, 120.0, 50.0));
    let mut routed_points = vec![vec![
        (120.0, 35.0),
        (150.0, 35.0),
        (150.0, 12.9),
        (60.0, 12.9),
        (60.0, 0.4),
        (60.0, 10.0),
    ]];

    assert_eq!(
        flowchart_endpoint_direction_violation_count(&routed_points[0], &graph.edges[0], &nodes,),
        0
    );
    assert_eq!(
        flowchart_endpoint_reentry_count(&routed_points[0], &graph.edges[0], &nodes),
        1,
        "the regression path must contain the sampled self-loop re-entry"
    );

    repair_flowchart_endpoint_reentries(
        &graph,
        &nodes,
        &mut routed_points,
        &LayoutConfig::default(),
    );

    assert_eq!(
        flowchart_endpoint_reentry_count(&routed_points[0], &graph.edges[0], &nodes),
        0,
        "repair endpoints must be outside the endpoint shape"
    );
    assert_eq!(
        flowchart_endpoint_direction_violation_count(&routed_points[0], &graph.edges[0], &nodes,),
        0,
        "repair must preserve both self-loop port directions"
    );
}

#[test]
fn long_crossing_route_can_take_bounded_local_detour_around_short_route() {
    let mut graph = Graph::new();
    graph.edges = vec![
        edge("fixed", "fixed-target"),
        edge("repair", "repair-target"),
        edge("top-a", "top-a-target"),
        edge("top-b", "top-b-target"),
        edge("bottom-a", "bottom-a-target"),
        edge("bottom-b", "bottom-b-target"),
    ];
    let routed_points = vec![
        vec![(10.0, -10.0), (10.0, 10.0)],
        vec![(0.0, -20.0), (0.0, 0.0), (20.0, 0.0), (20.0, 20.0)],
        vec![(5.0, -30.0), (5.0, -5.0)],
        vec![(7.0, -30.0), (7.0, -5.0)],
        vec![(13.0, 5.0), (13.0, 30.0)],
        vec![(15.0, 5.0), (15.0, 30.0)],
    ];
    let nodes = BTreeMap::new();
    let candidate =
        best_pair_priority_crossing_candidate(&graph, &nodes, &[], &routed_points, 0, 1, 10.0)
            .expect("the longer route should take a bounded detour around the short route");

    let mut fixed_segments = Vec::new();
    append_path_segments(&routed_points[0], &mut fixed_segments);
    assert_eq!(
        edge_crossings_with_existing(&candidate, &fixed_segments).0,
        0,
        "the neutral candidate should remove the selected pairwise crossing"
    );

    let mut other_segments = Vec::new();
    for (idx, points) in routed_points.iter().enumerate() {
        if idx != 1 {
            append_path_segments(points, &mut other_segments);
        }
    }
    let baseline_crossings = edge_crossings_with_existing(&routed_points[1], &other_segments).0;
    let candidate_crossings = edge_crossings_with_existing(&candidate, &other_segments).0;
    assert!(
        candidate_crossings > baseline_crossings,
        "the fixture should exercise the bounded long-edge tradeoff"
    );
    assert!(candidate_crossings <= baseline_crossings + 2);
}

#[test]
fn crossing_repair_rejects_detours_through_foreign_subgraphs() {
    let mut graph = Graph::new();
    graph.edges = vec![
        edge("fixed", "fixed-target"),
        edge("repair", "repair-target"),
        edge("top-a", "top-a-target"),
        edge("top-b", "top-b-target"),
        edge("bottom-a", "bottom-a-target"),
        edge("bottom-b", "bottom-b-target"),
    ];
    let routed_points = vec![
        vec![(10.0, -10.0), (10.0, 10.0)],
        vec![(0.0, -20.0), (0.0, 0.0), (20.0, 0.0), (20.0, 20.0)],
        vec![(5.0, -30.0), (5.0, -5.0)],
        vec![(7.0, -30.0), (7.0, -5.0)],
        vec![(13.0, 5.0), (13.0, 30.0)],
        vec![(15.0, 5.0), (15.0, 30.0)],
    ];
    let subgraphs = vec![
        subgraph_layout("top-lane", 1.0, -21.0, 18.0, 12.0),
        subgraph_layout("bottom-lane", 1.0, 9.0, 18.0, 12.0),
    ];

    assert_eq!(
        flowchart_path_foreign_subgraph_hit_count(
            &routed_points[1],
            "repair",
            "repair-target",
            &subgraphs,
        ),
        0,
        "the baseline route must be containment-clean"
    );
    assert!(
        best_pair_priority_crossing_candidate(
            &graph,
            &BTreeMap::new(),
            &subgraphs,
            &routed_points,
            0,
            1,
            10.0,
        )
        .is_none(),
        "crossing repair must not trade a crossing for a foreign-subgraph intrusion"
    );
}

#[test]
fn axis_aligned_handoff_collapse_preserves_foreign_subgraph_detour() {
    let mut graph = Graph::new();
    graph.edges = vec![edge("A", "B")];
    let mut nodes = BTreeMap::new();
    nodes.insert("A".to_string(), node_layout("A", 0.0, 0.0, 20.0, 20.0));
    nodes.insert("B".to_string(), node_layout("B", 100.0, 0.0, 20.0, 20.0));
    let subgraphs = vec![subgraph_layout("foreign", 40.0, 0.0, 40.0, 20.0)];
    let original = vec![(20.0, 10.0), (20.0, -20.0), (100.0, -20.0), (100.0, 10.0)];
    let mut routed_points = vec![original.clone()];

    collapse_axis_aligned_flowchart_handoffs(&graph, &nodes, &subgraphs, &mut routed_points);

    assert_eq!(
        routed_points[0], original,
        "a shorter direct handoff must not cut through an unrelated subgraph"
    );
}

#[test]
fn non_endpoint_detour_repairs_diagonal_state_terminal_leg() {
    let mut graph = Graph::new();
    graph.edges = vec![edge("Published", "End")];
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "Published".to_string(),
        node_layout("Published", 128.0, 326.0, 120.0, 47.0),
    );
    nodes.insert(
        "Archived".to_string(),
        node_layout("Archived", 133.0, 417.0, 111.0, 47.0),
    );
    nodes.insert(
        "End".to_string(),
        node_layout("End", 245.0, 440.0, 15.0, 15.0),
    );
    let mut routed_points = vec![vec![(220.0, 373.0), (220.0, 379.0), (250.0, 440.0)]];

    assert!(flowchart_path_hits_non_endpoint_nodes(
        &routed_points[0],
        "Published",
        "End",
        &nodes,
    ));
    detour_flowchart_paths_around_non_endpoint_nodes(
        &graph,
        &nodes,
        &mut routed_points,
        &LayoutConfig::default(),
    );
    assert!(
        !flowchart_path_hits_non_endpoint_nodes(&routed_points[0], "Published", "End", &nodes,),
        "state terminal legs must route around sibling state boxes"
    );
}

#[test]
fn collapse_axis_aligned_runs_removes_redundant_backtracking() {
    let points = vec![
        (10.0, 10.0),
        (10.0, 20.0),
        (10.0, 32.0),
        (10.0, 24.0),
        (10.0, 32.0),
        (10.0, 24.0),
        (50.0, 24.0),
        (50.0, 18.0),
    ];

    let collapsed = collapse_axis_aligned_runs(&points);

    assert_eq!(
        collapsed,
        vec![(10.0, 10.0), (10.0, 24.0), (50.0, 24.0), (50.0, 18.0)]
    );
}

#[test]
fn collapse_near_axis_aligned_path_reduces_vertical_jitter() {
    let points = vec![(20.0, 10.0), (20.0, 18.0), (20.4, 25.0), (20.2, 40.0)];

    let collapsed =
        super::collapse_near_axis_aligned_path(&points).expect("expected simplification");

    assert_eq!(collapsed.len(), 2);
    assert!((collapsed[0].0 - collapsed[1].0).abs() <= 1e-3);
    assert!((collapsed[0].1 - 10.0).abs() <= 1e-3);
    assert!((collapsed[1].1 - 40.0).abs() <= 1e-3);
}

/// Verbatim copies of the crossing repair entry points before Task B3, kept as
/// the equivalence reference for the hoisted baselines and pruned pairs.
#[cfg(test)]
mod reference {
    use std::collections::{BTreeMap, HashSet};

    use super::super::append_path_segments;
    use super::super::crossing_repair::{
        crossing_candidate_clearance_variants, crossing_notch_candidates, orthogonal_crossing,
        outer_crossing_detour_candidates,
    };
    use super::super::endpoint_reentry::{
        flowchart_endpoint_direction_violation_count, flowchart_endpoint_reentry_count,
    };
    use super::super::subgraph_detours::flowchart_path_foreign_subgraph_hit_count;
    use crate::config::LayoutConfig;
    use crate::ir::Graph;
    use crate::layout::NodeLayout;
    use crate::layout::routing::{Segment, edge_crossings_with_existing, path_length};
    use crate::layout::types::SubgraphLayout;

    pub(super) fn repair_flowchart_orthogonal_crossings(
        graph: &Graph,
        nodes: &BTreeMap<String, NodeLayout>,
        subgraphs: &[SubgraphLayout],
        routed_points: &mut [Vec<(f32, f32)>],
        config: &LayoutConfig,
    ) {
        if graph.edges.len() < 2 {
            return;
        }
        let margin = (config.node_spacing * 0.24).clamp(10.0, 24.0);

        // Each accepted candidate strictly reduces this route's crossings against
        // the current set, so let the pass drain dense graphs instead of stopping
        // after an arbitrary four repairs. Keep a defensive cap for pathological
        // inputs while scaling the budget with the number of edges.
        let repair_budget = graph.edges.len().saturating_mul(2).clamp(4, 64);
        for _ in 0..repair_budget {
            let mut changed = false;
            'pairs: for fixed_idx in 0..routed_points.len() {
                for repair_idx in 0..routed_points.len() {
                    if fixed_idx == repair_idx || routed_points[repair_idx].len() < 2 {
                        continue;
                    }
                    let Some(edge) = graph.edges.get(repair_idx) else {
                        continue;
                    };
                    if edge.from == edge.to {
                        continue;
                    }
                    for fixed_segment in routed_points[fixed_idx].windows(2) {
                        for seg_idx in 0..routed_points[repair_idx].len().saturating_sub(1) {
                            let a = routed_points[repair_idx][seg_idx];
                            let b = routed_points[repair_idx][seg_idx + 1];
                            let Some(crossing) =
                                orthogonal_crossing(a, b, fixed_segment[0], fixed_segment[1])
                            else {
                                continue;
                            };
                            if let Some(candidate) = best_crossing_notch_candidate(
                                graph,
                                nodes,
                                subgraphs,
                                routed_points,
                                repair_idx,
                                seg_idx,
                                crossing,
                                (fixed_segment[0], fixed_segment[1]),
                                margin,
                            ) {
                                routed_points[repair_idx] = candidate;
                                changed = true;
                                break 'pairs;
                            }
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }

        // Dense orthogonal layouts can reach a local minimum where removing one
        // specific pairwise crossing merely exchanges it for different crossings.
        // Make one deterministic pair-priority repair per edge. Prefer candidates
        // that do not increase the global count, but let a substantially longer
        // edge take a tightly bounded tradeoff to preserve a short interior edge.
        // Consider local notches before outer lanes to avoid graph-wide detours.
        let mut pair_priority_repaired = HashSet::new();
        for fixed_idx in 0..routed_points.len() {
            for repair_idx in 0..routed_points.len() {
                if fixed_idx == repair_idx
                    || pair_priority_repaired.contains(&repair_idx)
                    || routed_points[repair_idx].len() < 4
                {
                    continue;
                }
                if let Some(candidate) = best_pair_priority_crossing_candidate(
                    graph,
                    nodes,
                    subgraphs,
                    routed_points,
                    fixed_idx,
                    repair_idx,
                    margin,
                ) {
                    routed_points[repair_idx] = candidate;
                    pair_priority_repaired.insert(repair_idx);
                }
            }
        }
    }

    pub(super) fn best_pair_priority_crossing_candidate(
        graph: &Graph,
        nodes: &BTreeMap<String, NodeLayout>,
        subgraphs: &[SubgraphLayout],
        routed_points: &[Vec<(f32, f32)>],
        fixed_idx: usize,
        repair_idx: usize,
        margin: f32,
    ) -> Option<Vec<(f32, f32)>> {
        const LONG_EDGE_RATIO: f32 = 1.5;
        const MAX_CROSSING_TRADEOFF: usize = 2;

        let edge = graph.edges.get(repair_idx)?;
        if edge.from == edge.to {
            return None;
        }
        let fixed_points = routed_points.get(fixed_idx)?;
        let repair_points = routed_points.get(repair_idx)?;
        let mut fixed_segments = Vec::new();
        append_path_segments(fixed_points, &mut fixed_segments);
        let baseline_pair_crossings =
            edge_crossings_with_existing(repair_points, &fixed_segments).0;
        if baseline_pair_crossings == 0 {
            return None;
        }

        let mut other_segments = Vec::new();
        for (idx, points) in routed_points.iter().enumerate() {
            if idx != repair_idx {
                append_path_segments(points, &mut other_segments);
            }
        }
        let baseline_crossings = edge_crossings_with_existing(repair_points, &other_segments).0;
        let baseline_subgraph_hits = flowchart_path_foreign_subgraph_hit_count(
            repair_points,
            &edge.from,
            &edge.to,
            subgraphs,
        );
        let baseline_len = path_length(repair_points);
        let fixed_len = path_length(fixed_points);
        let mut candidates = Vec::new();
        for fixed_segment in fixed_points.windows(2) {
            for (seg_idx, segment) in repair_points.windows(2).enumerate() {
                let Some(crossing) =
                    orthogonal_crossing(segment[0], segment[1], fixed_segment[0], fixed_segment[1])
                else {
                    continue;
                };
                candidates.extend(crossing_notch_candidates(
                    repair_points,
                    seg_idx,
                    crossing,
                    (fixed_segment[0], fixed_segment[1]),
                    margin,
                ));
            }
        }
        candidates.extend(outer_crossing_detour_candidates(
            repair_points,
            nodes,
            margin,
        ));

        let mut best: Option<(usize, f32, Vec<(f32, f32)>)> = None;
        for raw_candidate in candidates {
            for candidate in
                crossing_candidate_clearance_variants(&raw_candidate, edge, nodes, margin)
            {
                if flowchart_endpoint_reentry_count(&candidate, edge, nodes) > 0
                    || flowchart_endpoint_direction_violation_count(&candidate, edge, nodes) > 0
                    || flowchart_path_foreign_subgraph_hit_count(
                        &candidate, &edge.from, &edge.to, subgraphs,
                    ) > baseline_subgraph_hits
                {
                    continue;
                }
                let candidate_len = path_length(&candidate);
                if candidate_len > baseline_len * 2.4 {
                    continue;
                }
                let pair_crossings = edge_crossings_with_existing(&candidate, &fixed_segments).0;
                if pair_crossings >= baseline_pair_crossings {
                    continue;
                }
                let candidate_crossings =
                    edge_crossings_with_existing(&candidate, &other_segments).0;
                let bounded_long_edge_tradeoff = baseline_len >= fixed_len * LONG_EDGE_RATIO
                    && candidate_len <= baseline_len * LONG_EDGE_RATIO
                    && candidate_crossings
                        <= baseline_crossings.saturating_add(MAX_CROSSING_TRADEOFF);
                if candidate_crossings > baseline_crossings && !bounded_long_edge_tradeoff {
                    continue;
                }
                let replace = best.as_ref().is_none_or(|(best_crossings, best_len, _)| {
                    candidate_crossings < *best_crossings
                        || (candidate_crossings == *best_crossings && candidate_len < *best_len)
                });
                if replace {
                    best = Some((candidate_crossings, candidate_len, candidate));
                }
            }
        }
        best.map(|(_, _, candidate)| candidate)
    }

    fn best_crossing_notch_candidate(
        graph: &Graph,
        nodes: &BTreeMap<String, NodeLayout>,
        subgraphs: &[SubgraphLayout],
        routed_points: &[Vec<(f32, f32)>],
        repair_idx: usize,
        seg_idx: usize,
        crossing: (f32, f32),
        fixed_segment: Segment,
        margin: f32,
    ) -> Option<Vec<(f32, f32)>> {
        let edge = graph.edges.get(repair_idx)?;
        let mut other_segments = Vec::new();
        for (idx, points) in routed_points.iter().enumerate() {
            if idx == repair_idx {
                continue;
            }
            append_path_segments(points, &mut other_segments);
        }
        let baseline_crossings =
            edge_crossings_with_existing(&routed_points[repair_idx], &other_segments).0;
        if baseline_crossings == 0 {
            return None;
        }

        let baseline_len = path_length(&routed_points[repair_idx]);
        let baseline_subgraph_hits = flowchart_path_foreign_subgraph_hit_count(
            &routed_points[repair_idx],
            &edge.from,
            &edge.to,
            subgraphs,
        );
        let mut best: Option<(usize, f32, Vec<(f32, f32)>)> = None;
        let mut candidates = crossing_notch_candidates(
            &routed_points[repair_idx],
            seg_idx,
            crossing,
            fixed_segment,
            margin,
        );
        candidates.extend(outer_crossing_detour_candidates(
            &routed_points[repair_idx],
            nodes,
            margin,
        ));
        for raw_candidate in candidates {
            for candidate in
                crossing_candidate_clearance_variants(&raw_candidate, edge, nodes, margin)
            {
                if flowchart_endpoint_reentry_count(&candidate, edge, nodes) > 0
                    || flowchart_endpoint_direction_violation_count(&candidate, edge, nodes) > 0
                    || flowchart_path_foreign_subgraph_hit_count(
                        &candidate, &edge.from, &edge.to, subgraphs,
                    ) > baseline_subgraph_hits
                {
                    continue;
                }
                let candidate_len = path_length(&candidate);
                if candidate_len > baseline_len * 2.4 {
                    continue;
                }
                let candidate_crossings =
                    edge_crossings_with_existing(&candidate, &other_segments).0;
                if candidate_crossings >= baseline_crossings {
                    continue;
                }
                let replace = best.as_ref().is_none_or(|(best_crossings, best_len, _)| {
                    candidate_crossings < *best_crossings
                        || (candidate_crossings == *best_crossings && candidate_len < *best_len)
                });
                if replace {
                    best = Some((candidate_crossings, candidate_len, candidate));
                }
            }
        }
        best.map(|(_, _, candidate)| candidate)
    }
}

/// The parsed graph and the laid-out nodes and subgraphs of `source`.
fn parsed_layout(source: &str) -> (Graph, BTreeMap<String, NodeLayout>, Vec<SubgraphLayout>) {
    let parsed = crate::parser::parse_mermaid(source).expect("parse failed");
    let layout = crate::layout::compute_layout(
        &parsed.graph,
        &crate::theme::Theme::modern(),
        &LayoutConfig::default(),
    );
    (parsed.graph, layout.nodes, layout.subgraphs)
}

/// One route per edge between the node centers. `[(fx, fy), (tx, fy), (tx, ty)]`
/// L routes stay on the single row of an LR dense layout and never cross
/// orthogonally, so each route first leaves its source on a lane of its own,
/// `[(fx, fy), (fx, fy + lane), (tx, fy + lane), (tx, ty)]`: the lanes' legs
/// cross each other, and four-point routes also reach the pair-priority pass.
fn lane_routes(graph: &Graph, nodes: &BTreeMap<String, NodeLayout>) -> Vec<Vec<(f32, f32)>> {
    graph
        .edges
        .iter()
        .enumerate()
        .map(|(idx, edge)| {
            let center = |id: &str| {
                let node = &nodes[id];
                (node.x + node.width / 2.0, node.y + node.height / 2.0)
            };
            let (fx, fy) = center(&edge.from);
            let (tx, ty) = center(&edge.to);
            let lane = ((idx % 7) as f32 - 3.0) * 23.0 + 11.0;
            vec![(fx, fy), (fx, fy + lane), (tx, fy + lane), (tx, ty)]
        })
        .collect()
}

fn bits(routes: &[Vec<(f32, f32)>]) -> Vec<Vec<(u32, u32)>> {
    routes
        .iter()
        .map(|route| {
            route
                .iter()
                .map(|p| (p.0.to_bits(), p.1.to_bits()))
                .collect()
        })
        .collect()
}

#[test]
fn crossing_repair_matches_reference_on_dense_l_routes() {
    for (n, e) in [(12, 16), (20, 30)] {
        let (graph, nodes, subgraphs) =
            parsed_layout(&crate::layout::tests::dense_flowchart_source(n, e));
        let mut fast = lane_routes(&graph, &nodes);
        let mut slow = fast.clone();
        let config = LayoutConfig::default();
        repair_flowchart_orthogonal_crossings(&graph, &nodes, &subgraphs, &mut fast, &config);
        reference::repair_flowchart_orthogonal_crossings(
            &graph, &nodes, &subgraphs, &mut slow, &config,
        );
        assert_ne!(
            bits(&slow),
            bits(&lane_routes(&graph, &nodes)),
            "dense_{n}_{e} repairs nothing"
        );
        assert_eq!(bits(&fast), bits(&slow), "dense_{n}_{e}");
    }
}

/// Verbatim copy of `flowchart_path_overlap_with_prior` before Task B4.
fn reference_path_overlap_with_prior(path: &[(f32, f32)], prior: &[Vec<(f32, f32)>]) -> f32 {
    let mut overlap = 0.0f32;
    for segment in path.windows(2) {
        let a1 = segment[0];
        let a2 = segment[1];
        for other in prior {
            for other_segment in other.windows(2) {
                overlap += crate::layout::routing::collinear_overlap_length(
                    a1,
                    a2,
                    other_segment[0],
                    other_segment[1],
                );
            }
        }
    }
    overlap
}

#[test]
fn pruned_prior_overlap_matches_reference_bitwise() {
    let mut cases = crate::layout::tests::pair_prune_cases::PruneCaseGen::new(0x5eed_b4c2);
    let mut nonzero = 0usize;
    for case in 0..20_000 {
        let path = cases.path();
        // Prior routes: the generated segments, chained into polylines of
        // one to three segments where consecutive ones share an endpoint.
        let mut prior: Vec<Vec<(f32, f32)>> = Vec::new();
        for (idx, (b1, b2)) in cases.segments(&path).into_iter().enumerate() {
            match prior.last_mut() {
                Some(route) if idx % 3 != 0 && route.last() == Some(&b1) => route.push(b2),
                Some(route) if idx % 3 != 0 => route.extend([b1, b2]),
                _ => prior.push(vec![b1, b2]),
            }
        }
        let overlap = flowchart_path_overlap_with_prior(&path, &prior);
        let reference = reference_path_overlap_with_prior(&path, &prior);
        assert_eq!(
            overlap.to_bits(),
            reference.to_bits(),
            "case {case}: {path:?} vs {prior:?}"
        );
        nonzero += usize::from(reference != 0.0);
    }
    assert!(nonzero > 1_000, "only {nonzero} cases overlap");
}
