use super::candidates::route_candidate_better;
use super::*;
use crate::ir::{Direction, NodeShape, NodeStyle};
use crate::layout::TextBlock;

fn node(id: &str, x: f32, y: f32, width: f32, height: f32) -> NodeLayout {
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

fn obstacle(id: &str, x: f32, y: f32, width: f32, height: f32) -> Obstacle {
    Obstacle {
        id: id.to_string(),
        x,
        y,
        width,
        height,
        members: None,
    }
}

#[test]
fn offscreen_route_falls_back_to_straight_line_instead_of_panicking() {
    // Regression for issue #37: when layout coordinates exceed the
    // router's sanity limit (see `path_coords_reasonable`), every route
    // candidate is rejected and the candidate list ends up empty. Older
    // builds indexed `candidates[best_idx]` unconditionally and panicked
    // with "index out of bounds: the len is 0 but the index is 0"
    // (routing.rs:1994 in v0.2.1). The router must return a straight-line
    // fallback route instead.
    let config = LayoutConfig::default();
    let from = node("a", 150_000.0, 0.0, 60.0, 40.0);
    let to = node("b", 150_300.0, 0.0, 60.0, 40.0);
    let ctx = RouteContext {
        from_id: "a",
        to_id: "b",
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &[],
        label_obstacles: &[],
        fast_route: false,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        stub_len: port_stub_length(&config, &from, &to),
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
        allow_exterior_fallback: true,
    };

    // No-occupancy branch.
    let points = route_edge_with_avoidance(&ctx, None, None, None);
    assert!(
        points.len() >= 2,
        "expected a straight-line fallback route, got {points:?}"
    );

    // Occupancy branch takes a separate selection path; it must fall back
    // the same way when the candidate list is empty.
    let mut occupancy = EdgeOccupancy::new(20.0);
    occupancy.add_path(&[(150_000.0, 20.0), (150_300.0, 20.0)]);
    let points = route_edge_with_avoidance(&ctx, Some(&occupancy), None, None);
    assert!(
        points.len() >= 2,
        "expected a straight-line fallback route with occupancy, got {points:?}"
    );
}

#[test]
fn exterior_fallback_routes_around_overconstrained_corridor() {
    let mut config = LayoutConfig::default();
    config.flowchart.routing.enable_grid_router = false;
    let from = node("a", 0.0, 0.0, 60.0, 40.0);
    let to = node("b", 300.0, 0.0, 60.0, 40.0);
    let obstacles = vec![obstacle("blocker", 90.0, -400.0, 180.0, 800.0)];
    let ctx = RouteContext {
        from_id: "a",
        to_id: "b",
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &obstacles,
        label_obstacles: &[],
        fast_route: false,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: true,
        preferred_label_id: None,
        preferred_label_center: None,
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: false,
        coarse_grid_retry: false,
        allow_exterior_fallback: true,
    };

    let points = route_edge_with_avoidance(&ctx, None, None, None);

    assert_eq!(
        path_obstacle_intersections(&points, &obstacles, "a", "b"),
        0,
        "fallback route should avoid the blocking corridor: {points:?}"
    );
    assert!(
        points.iter().any(|(_, y)| *y < -430.0 || *y > 430.0),
        "expected route to use an exterior rail outside the obstacle hull: {points:?}"
    );
}

fn crossing_key(cross: usize, len: f32) -> RouteCandidateOrderKey {
    RouteCandidateOrderKey {
        hits: 0,
        own_label_score: 0,
        cross,
        label_hits: 0,
        overlap: 0.0,
        via_dist: 0.0,
        bends: 2,
        len,
        occupancy_score: None,
    }
}

#[test]
fn crossing_avoidance_does_not_justify_disproportionate_detours() {
    let config = LayoutConfig::default();
    let from = node("a", 0.0, 0.0, 60.0, 40.0);
    let to = node("b", 300.0, 0.0, 60.0, 40.0);
    let ctx = RouteContext {
        from_id: "a",
        to_id: "b",
        from: &from,
        to: &to,
        direction: Direction::LeftRight,
        config: &config,
        obstacles: &[],
        label_obstacles: &[],
        fast_route: false,
        base_offset: 0.0,
        start_side: EdgeSide::Right,
        end_side: EdgeSide::Left,
        start_offset: 0.0,
        end_offset: 0.0,
        stub_len: port_stub_length(&config, &from, &to),
        start_inset: 0.0,
        end_inset: 0.0,
        prefer_shorter_ties: true,
        preferred_label_id: None,
        preferred_label_center: None,
        preferred_label_obstacle: None,
        preferred_label_clearance: 0.0,
        reserved_channels: &[],
        force_preferred_label_via: false,
        coarse_grid_retry: false,
        allow_exterior_fallback: true,
    };

    // A short route with a couple of crossings should beat a huge orbit
    // that merely avoids them (issue #79: 147px direct vs 383px orbit
    // avoiding two crossings).
    let short_with_crossings = crossing_key(2, 147.0);
    let long_orbit = crossing_key(0, 383.0);
    assert!(
        route_candidate_better(&ctx, short_with_crossings, Some(long_orbit)),
        "shorter route should win over a disproportionate crossing-free orbit"
    );
    assert!(
        !route_candidate_better(&ctx, long_orbit, Some(short_with_crossings)),
        "orbit should not displace the shorter route"
    );

    // A modest detour that removes a crossing is still worth taking.
    let direct_with_crossing = crossing_key(1, 150.0);
    let modest_detour = crossing_key(0, 190.0);
    assert!(
        route_candidate_better(&ctx, modest_detour, Some(direct_with_crossing)),
        "modest detours that remove crossings should still be preferred"
    );
}
