use super::channels::build_flowchart_reserved_channels;
use super::global::congestion_improves_enough;
use super::ports::{
    enforce_flowchart_endpoint_ports, port_track_for_assignment, use_axis_wide_port_track,
};
use super::profile::flowchart_routing_performance_profile;
use super::side_choice::{
    branching_fan_side_candidates, collect_routed_side_candidates, is_branching_fan_candidate,
};
use super::*;
use crate::ir::DiagramKind;
use crate::ir::{Edge, EdgeStyle, NodeShape, NodeStyle, Subgraph};
use crate::layout::TextBlock;
use crate::layout::geometry::side_points_outward;
use crate::layout::routing::{EdgePortInfo, ReservedRoutingChannelAxis};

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

fn node(shape: NodeShape) -> NodeLayout {
    NodeLayout {
        id: "n".to_string(),
        x: 0.0,
        y: 0.0,
        width: 120.0,
        height: 80.0,
        label: TextBlock {
            lines: Vec::new(),
            width: 0.0,
            height: 0.0,
        },
        shape,
        style: NodeStyle::default(),
        link: None,
        anchor_subgraph: None,
        hidden: false,
        icon: None,
    }
}

#[test]
fn axis_wide_track_skips_simple_pass_through_axis() {
    let counts = [1, 0, 1, 1];
    assert!(!use_axis_wide_port_track(
        &node(NodeShape::Diamond),
        EdgeSide::Top,
        3,
        counts,
    ));
    assert_eq!(
        port_track_for_assignment(&node(NodeShape::Diamond), EdgeSide::Top, 3, counts),
        PortTrack::Side(EdgeSide::Top)
    );
}

#[test]
fn axis_wide_track_engages_for_real_same_axis_contention() {
    let counts = [0, 0, 2, 1];
    assert!(use_axis_wide_port_track(
        &node(NodeShape::Diamond),
        EdgeSide::Top,
        3,
        counts,
    ));
    assert_eq!(
        port_track_for_assignment(&node(NodeShape::Diamond), EdgeSide::Top, 3, counts),
        PortTrack::Axis(PortAxis::X)
    );
}

#[test]
fn decision_diamonds_offer_mixed_axis_fan_ports() {
    let from = node(NodeShape::Diamond);
    let mut to = node(NodeShape::Rectangle);

    to.x = -100.0;
    to.y = 200.0;
    assert_eq!(
        branching_fan_side_candidates(&from, &to, crate::ir::Direction::TopDown),
        [Some((EdgeSide::Left, EdgeSide::Top, false)), None]
    );

    to.x = 200.0;
    to.y = 200.0;
    assert_eq!(
        branching_fan_side_candidates(&from, &to, crate::ir::Direction::TopDown),
        [Some((EdgeSide::Right, EdgeSide::Top, false)), None]
    );

    let rectangle = node(NodeShape::Rectangle);
    assert_eq!(
        branching_fan_side_candidates(&rectangle, &to, crate::ir::Direction::TopDown),
        [None, None]
    );
    let hexagon = node(NodeShape::Hexagon);
    assert_eq!(
        branching_fan_side_candidates(&hexagon, &to, crate::ir::Direction::TopDown),
        [None, None]
    );
    assert_eq!(
        branching_fan_side_candidates(&from, &to, crate::ir::Direction::BottomTop),
        [None, None]
    );

    to.x = 0.0;
    to.y = 200.0;
    assert_eq!(
        branching_fan_side_candidates(&from, &to, crate::ir::Direction::TopDown),
        [
            Some((EdgeSide::Left, EdgeSide::Top, false)),
            Some((EdgeSide::Right, EdgeSide::Top, false)),
        ]
    );
    assert!(!is_branching_fan_candidate(
        &from,
        &to,
        crate::ir::Direction::TopDown,
        1,
        EdgeSide::Left,
        EdgeSide::Top,
    ));
    assert!(is_branching_fan_candidate(
        &from,
        &to,
        crate::ir::Direction::TopDown,
        2,
        EdgeSide::Left,
        EdgeSide::Top,
    ));

    let bounded = collect_routed_side_candidates(
        &from,
        &to,
        2,
        (EdgeSide::Bottom, EdgeSide::Top, false),
        (EdgeSide::Left, EdgeSide::Right, false),
        roles::FlowchartEdgeRole::default(),
        crate::ir::Direction::TopDown,
        None,
        3,
    );
    assert_eq!(bounded.len(), 3);
    assert!(bounded.contains(&(EdgeSide::Left, EdgeSide::Top, false)));
    assert!(bounded.contains(&(EdgeSide::Right, EdgeSide::Top, false)));
}

#[test]
fn routing_profile_uses_exact_search_for_small_compound_flowcharts() {
    let mut graph = Graph::new();
    graph.edges = (0..40).map(|_| edge("a", "b")).collect();
    graph.subgraphs.push(Subgraph {
        id: Some("cluster".to_string()),
        label: "cluster".to_string(),
        nodes: vec!["a".to_string()],
        direction: None,
        icon: None,
    });

    let performance = flowchart_routing_performance_profile(&graph, 12, false);
    let profile = performance
        .side_search
        .expect("compound flowcharts should use route-scored side search");
    assert_eq!(performance.tier, FlowchartRoutingTier::Exact);
    assert_eq!(performance.global_route_passes, 2);
    assert_eq!(performance.negotiated_congestion_passes, 2);
    assert_eq!(profile.max_candidates, 5);
    assert_eq!(profile.port_offset_candidates, 3);
    assert_eq!(profile.max_refined_edges, None);
    assert!(!profile.fast_route);
    assert!(profile.use_grid);
}

#[test]
fn routing_profile_bounds_large_flowcharts() {
    let mut graph = Graph::new();
    graph.edges = (0..200).map(|_| edge("a", "b")).collect();

    let performance = flowchart_routing_performance_profile(&graph, 200, false);
    let profile = performance
        .side_search
        .expect("large flowcharts should still get bounded side search");
    assert_eq!(performance.tier, FlowchartRoutingTier::Linear);
    assert_eq!(performance.global_route_passes, 0);
    assert_eq!(performance.negotiated_congestion_passes, 0);
    assert_eq!(profile.max_candidates, 3);
    assert_eq!(profile.port_offset_candidates, 2);
    assert_eq!(profile.max_refined_edges, Some(320));
    assert!(profile.fast_route);
    assert!(!profile.use_grid);
    assert!(!profile.use_existing_segments);
}

#[test]
fn endpoint_port_enforcement_repairs_inward_segments() {
    let mut graph = Graph::new();
    graph.edges.push(edge("a", "b"));

    let mut nodes = BTreeMap::new();
    let mut a = node(NodeShape::Rectangle);
    a.id = "a".to_string();
    let mut b = node(NodeShape::Rectangle);
    b.id = "b".to_string();
    b.x = 240.0;
    nodes.insert("a".to_string(), a);
    nodes.insert("b".to_string(), b);

    let ports = vec![EdgePortInfo {
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
    }];
    let mut routed_points = vec![vec![
        (120.0, 40.0),
        (100.0, 40.0),
        (260.0, 40.0),
        (240.0, 40.0),
    ]];

    enforce_flowchart_endpoint_ports(
        &graph,
        &nodes,
        &ports,
        &mut routed_points,
        &LayoutConfig::default(),
    );

    let points = &routed_points[0];
    assert!(side_points_outward(EdgeSide::Right, points[0], points[1]));
    assert!(side_points_outward(
        EdgeSide::Left,
        *points.last().unwrap(),
        points[points.len() - 2]
    ));
}

#[test]
fn endpoint_port_enforcement_repairs_self_loop_final_leg() {
    let mut graph = Graph::new();
    graph.edges.push(edge("a", "a"));

    let mut nodes = BTreeMap::new();
    let mut a = node(NodeShape::Rectangle);
    a.id = "a".to_string();
    nodes.insert("a".to_string(), a);

    let mut routed_points = vec![vec![
        (120.0, 40.0),
        (140.0, 40.0),
        (140.0, 100.0),
        (10.0, 100.0),
        (10.0, 40.0),
        (0.0, 40.0),
    ]];

    enforce_flowchart_endpoint_ports(
        &graph,
        &nodes,
        &[],
        &mut routed_points,
        &LayoutConfig::default(),
    );

    let points = &routed_points[0];
    assert!(side_points_outward(EdgeSide::Right, points[0], points[1]));
    assert!(side_points_outward(
        EdgeSide::Left,
        *points.last().unwrap(),
        points[points.len() - 2]
    ));
}

#[test]
fn flowchart_reserved_channels_cover_rank_gaps_and_hubs() {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Flowchart;
    graph.direction = crate::ir::Direction::LeftRight;
    graph.edges = vec![
        edge("a", "hub"),
        edge("b", "hub"),
        edge("hub", "c"),
        edge("hub", "d"),
    ];

    let mut nodes = BTreeMap::new();
    for (id, x, y) in [
        ("a", 0.0, 0.0),
        ("b", 0.0, 140.0),
        ("hub", 240.0, 70.0),
        ("c", 500.0, 0.0),
        ("d", 500.0, 140.0),
    ] {
        let mut layout = node(NodeShape::Rectangle);
        layout.id = id.to_string();
        layout.x = x;
        layout.y = y;
        nodes.insert(id.to_string(), layout);
    }

    let channels = build_flowchart_reserved_channels(&graph, &nodes, &LayoutConfig::default());

    assert!(
        channels.iter().any(
            |channel| channel.axis == ReservedRoutingChannelAxis::Vertical
                && channel.coord > 120.0
                && channel.coord < 240.0
        ),
        "expected a reserved vertical channel in the first rank gap: {channels:?}"
    );
    assert!(
        channels.iter().any(
            |channel| channel.axis == ReservedRoutingChannelAxis::Horizontal
                && channel.span_min < 240.0
                && channel.span_max > 360.0
        ),
        "expected hub-side horizontal channels around the dense hub: {channels:?}"
    );
}

#[test]
fn congestion_acceptance_requires_no_hard_regression() {
    let config = LayoutConfig::default();
    let baseline = GlobalRouteScore {
        hard: 0,
        endpoint_reentries: 0,
        non_endpoint_hits: 0,
        label_hits: 0,
        crossings: 1,
        overlap: 5.0,
        bends: 3,
        len: 240.0,
    };
    let mut candidate = baseline;
    candidate.hard = 1;
    candidate.overlap = 0.0;
    assert!(!congestion_improves_enough(
        candidate, baseline, 0, 100, &config
    ));

    candidate = baseline;
    candidate.overlap = 2.0;
    candidate.len = 260.0;
    assert!(congestion_improves_enough(
        candidate, baseline, 20, 100, &config
    ));

    candidate = baseline;
    candidate.overlap = 0.0;
    candidate.bends += 1;
    assert!(!congestion_improves_enough(
        candidate, baseline, 0, 100, &config
    ));
}
