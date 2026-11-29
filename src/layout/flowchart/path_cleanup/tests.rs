use std::collections::BTreeMap;

use crate::config::LayoutConfig;
use crate::ir::{Edge, EdgeStyle, Graph, NodeShape, NodeStyle};
use crate::layout::routing::edge_crossings_with_existing;
use crate::layout::{NodeLayout, SubgraphLayout, TextBlock};

use super::crossing_repair::best_pair_priority_crossing_candidate;
use super::simplify::collapse_axis_aligned_runs;
use super::{
    append_path_segments, collapse_axis_aligned_flowchart_handoffs,
    detour_flowchart_paths_around_non_endpoint_nodes, flowchart_endpoint_direction_violation_count,
    flowchart_endpoint_reentry_count, flowchart_path_foreign_subgraph_hit_count,
    flowchart_path_hits_non_endpoint_nodes, repair_flowchart_endpoint_reentries,
};

fn edge(from: &str, to: &str) -> Edge {
    Edge {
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
