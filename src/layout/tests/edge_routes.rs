use super::segment_intersects_rect;
use super::*;

#[test]
fn path_bend_count_tracks_turns() {
    let straight = vec![(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)];
    let orth = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (20.0, 10.0)];
    assert_eq!(path_bend_count(&straight), 0);
    assert_eq!(path_bend_count(&orth), 2);
}

#[test]
fn edge_label_anchor_uses_path_progress_midpoint() {
    let points = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 100.0)];
    let center = edge_label_anchor_from_points(&points).expect("anchor");
    assert!((center.0 - 20.0).abs() <= 1e-3);
    assert!((center.1 - 40.0).abs() <= 1e-3);
}

#[test]
fn rank_edges_prefers_non_dotted_flow_edges_when_coverage_is_good() {
    let graph = Graph::new();
    let nodes = vec![
        "A".to_string(),
        "B".to_string(),
        "C".to_string(),
        "D".to_string(),
    ];
    let edges = vec![
        make_edge("A", "B", crate::ir::EdgeStyle::Solid),
        make_edge("B", "C", crate::ir::EdgeStyle::Solid),
        make_edge("C", "D", crate::ir::EdgeStyle::Solid),
        make_edge("A", "D", crate::ir::EdgeStyle::Dotted),
    ];
    let rank_edges = rank_edges_for_manual_layout(&graph, &nodes, &edges);
    assert_eq!(rank_edges.len(), 3);
    assert!(
        rank_edges
            .iter()
            .all(|edge| edge.style != crate::ir::EdgeStyle::Dotted)
    );
}

#[test]
fn rank_edges_falls_back_when_primary_coverage_is_too_small() {
    let graph = Graph::new();
    let nodes = vec![
        "A".to_string(),
        "B".to_string(),
        "C".to_string(),
        "D".to_string(),
        "E".to_string(),
    ];
    let edges = vec![
        make_edge("A", "B", crate::ir::EdgeStyle::Solid),
        make_edge("C", "D", crate::ir::EdgeStyle::Dotted),
        make_edge("D", "E", crate::ir::EdgeStyle::Dotted),
        make_edge("E", "C", crate::ir::EdgeStyle::Dotted),
    ];
    let rank_edges = rank_edges_for_manual_layout(&graph, &nodes, &edges);
    assert_eq!(rank_edges.len(), edges.len());
}

#[test]
fn routing_avoids_occupied_lane_when_possible() {
    let config = LayoutConfig::default();
    let from = make_node("A", 0.0, 0.0, 40.0, 40.0);
    let to = make_node("B", 200.0, 0.0, 40.0, 40.0);
    let obstacles: Vec<Obstacle> = Vec::new();
    let label_obstacles: Vec<Obstacle> = Vec::new();
    let ctx = RouteContext {
        from_id: &from.id,
        to_id: &to.id,
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &obstacles,
        label_obstacles: &label_obstacles,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        fast_route: false,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: true,
        preferred_label_id: None,
        preferred_label_center: None,
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: true,
        coarse_grid_retry: true,
        allow_exterior_fallback: false,
    };
    let mut occupancy = EdgeOccupancy::new(
        config.node_spacing.max(MIN_NODE_SPACING_FLOOR) * EDGE_OCCUPANCY_CELL_RATIO,
    );
    let start = anchor_point_for_node(&from, EdgeSide::Right, 0.0);
    let end = anchor_point_for_node(&to, EdgeSide::Left, 0.0);
    occupancy.add_path(&[start, end]);

    let points = route_edge_with_avoidance(&ctx, Some(&occupancy), None, None);
    assert!(
        points.len() > 2,
        "expected a detoured path to avoid occupied lane"
    );
}

#[test]
fn routing_handles_tiny_nodes_without_panicking() {
    let config = LayoutConfig::default();
    let from = make_node("A", 0.0, 0.0, 1.0, 1.0);
    let to = make_node("B", 50.0, 0.0, 1.0, 1.0);
    let obstacles: Vec<Obstacle> = Vec::new();
    let label_obstacles: Vec<Obstacle> = Vec::new();
    let ctx = RouteContext {
        from_id: &from.id,
        to_id: &to.id,
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &obstacles,
        label_obstacles: &label_obstacles,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        fast_route: false,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: true,
        preferred_label_id: None,
        preferred_label_center: None,
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: true,
        coarse_grid_retry: true,
        allow_exterior_fallback: false,
    };
    let points = route_edge_with_avoidance(&ctx, None, None, None);
    assert!(!points.is_empty());
}

#[test]
fn grid_router_avoids_blocking_obstacle() {
    let mut config = LayoutConfig::default();
    config.flowchart.routing.enable_grid_router = true;
    config.flowchart.routing.grid_cell = 10.0;
    let from = make_node("A", 0.0, 0.0, 40.0, 40.0);
    let to = make_node("B", 220.0, 0.0, 40.0, 40.0);
    let obstacles = vec![Obstacle {
        id: "blocker".to_string(),
        x: 90.0,
        y: -10.0,
        width: 80.0,
        height: 60.0,
        members: None,
    }];
    let label_obstacles: Vec<Obstacle> = Vec::new();
    let grid = build_routing_grid(&obstacles, &config).expect("routing grid");
    let ctx = RouteContext {
        from_id: &from.id,
        to_id: &to.id,
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &obstacles,
        label_obstacles: &label_obstacles,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        fast_route: false,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: true,
        preferred_label_id: None,
        preferred_label_center: None,
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: true,
        coarse_grid_retry: true,
        allow_exterior_fallback: false,
    };
    let start = anchor_point_for_node(&from, EdgeSide::Right, 0.0);
    let end = anchor_point_for_node(&to, EdgeSide::Left, 0.0);
    let stub_len = port_stub_length(&config, &from, &to);
    let start_stub = port_stub_point(start, EdgeSide::Right, stub_len);
    let end_stub = port_stub_point(end, EdgeSide::Left, stub_len);
    let points = route_edge_with_grid(&ctx, &grid, None, start_stub, end_stub).expect("grid route");
    let hits = path_obstacle_intersections(&points, &obstacles, &from.id, &to.id);
    assert_eq!(hits, 0, "grid path should avoid obstacle");
}

#[test]
fn path_label_intersections_can_ignore_owned_reservation() {
    let path = vec![(0.0, 0.0), (100.0, 0.0)];
    let labels = vec![
        Obstacle {
            id: "edge-label-reserved:0".to_string(),
            x: 40.0,
            y: -5.0,
            width: 20.0,
            height: 10.0,
            members: None,
        },
        Obstacle {
            id: "edge-label-reserved:1".to_string(),
            x: 70.0,
            y: -5.0,
            width: 20.0,
            height: 10.0,
            members: None,
        },
    ];
    let all_hits = path_label_intersections(&path, &labels, None);
    assert_eq!(all_hits, 2);
    let own_ignored = path_label_intersections(&path, &labels, Some("edge-label-reserved:0"));
    assert_eq!(own_ignored, 1);
}

#[test]
fn routing_prefers_path_through_preferred_label_center() {
    let config = LayoutConfig::default();
    let from = make_node("A", 0.0, 0.0, 40.0, 40.0);
    let to = make_node("B", 220.0, 0.0, 40.0, 40.0);
    let obstacles: Vec<Obstacle> = Vec::new();
    let label_obstacles: Vec<Obstacle> = Vec::new();
    let preferred = (120.0, 84.0);
    let ctx = RouteContext {
        from_id: &from.id,
        to_id: &to.id,
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &obstacles,
        label_obstacles: &label_obstacles,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        fast_route: false,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: true,
        preferred_label_id: Some("edge-label-reserved:0"),
        preferred_label_center: Some(preferred),
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: true,
        coarse_grid_retry: true,
        allow_exterior_fallback: false,
    };
    let points = route_edge_with_avoidance(&ctx, None, None, None);
    let dist = polyline_point_distance(&points, preferred);
    assert!(
        dist <= 0.51,
        "expected routed path to pass through preferred label center, got distance {dist:.3}"
    );
}

#[test]
fn flowchart_routing_avoids_reserved_label_corridor_during_route_selection() {
    let config = LayoutConfig::default();
    let from = make_node("A", 0.0, 0.0, 40.0, 40.0);
    let to = make_node("B", 220.0, 0.0, 40.0, 40.0);
    let obstacles: Vec<Obstacle> = Vec::new();
    let label_obstacles = vec![Obstacle {
        id: "edge-label-reserved:0".to_string(),
        x: 95.0,
        y: -12.0,
        width: 70.0,
        height: 24.0,
        members: None,
    }];
    let clearance = 10.0;
    let ctx = RouteContext {
        from_id: &from.id,
        to_id: &to.id,
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &obstacles,
        label_obstacles: &label_obstacles,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        fast_route: false,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: false,
        preferred_label_id: Some("edge-label-reserved:0"),
        preferred_label_center: None,
        preferred_label_obstacle: Some(&label_obstacles[0]),
        preferred_label_clearance: clearance,
        reserved_channels: &[],
        force_preferred_label_via: false,
        coarse_grid_retry: true,
        allow_exterior_fallback: false,
    };
    let points = route_edge_with_avoidance(&ctx, None, None, None);
    let label_corridor = Obstacle {
        id: "expanded".to_string(),
        x: label_obstacles[0].x - clearance,
        y: label_obstacles[0].y - clearance,
        width: label_obstacles[0].width + clearance * 2.0,
        height: label_obstacles[0].height + clearance * 2.0,
        members: None,
    };
    let intersects = points
        .windows(2)
        .any(|segment| segment_intersects_rect(segment[0], segment[1], &label_corridor));
    assert!(
        !intersects,
        "expected routed path to avoid reserved label corridor, got {points:?}"
    );
}
