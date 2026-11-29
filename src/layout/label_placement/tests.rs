use super::anchors::{
    edge_label_anchor, edge_label_anchor_from_point, edge_label_bundle_fractions,
};
use super::center_pose::flowchart_center_label_refine_cost;
use super::endpoint::edge_endpoint_label_position_with_avoid;
use super::geom::{
    clamp_label_center_to_bounds, outside_area, overlap_area, polyline_rect_distance,
};
use super::penalties::label_penalties;
use super::*;

fn test_label_penalty_context<'a>(
    kind: DiagramKind,
    occupied: &'a [Rect],
    occupied_grid: &'a ObstacleGrid,
    node_obstacle_count: usize,
    edge_obstacles: &'a [EdgeObstacle],
    edge_grid: &'a ObstacleGrid,
    edge_idx: usize,
    own_edge_points: &'a [(f32, f32)],
) -> LabelPenaltyContext<'a> {
    LabelPenaltyContext {
        kind,
        occupied,
        occupied_grid,
        node_obstacle_count,
        edge_obstacles,
        edge_grid,
        edge_idx,
        own_edge_points,
        bounds: None,
    }
}

#[test]
fn overlap_area_no_overlap() {
    let a: Rect = (0.0, 0.0, 10.0, 10.0);
    let b: Rect = (20.0, 20.0, 10.0, 10.0);
    assert_eq!(overlap_area(&a, &b), 0.0);
}

#[test]
fn overlap_area_partial_overlap() {
    let a: Rect = (0.0, 0.0, 10.0, 10.0);
    let b: Rect = (5.0, 5.0, 10.0, 10.0);
    assert_eq!(overlap_area(&a, &b), 25.0);
}

#[test]
fn overlap_area_contained() {
    let a: Rect = (0.0, 0.0, 20.0, 20.0);
    let b: Rect = (5.0, 5.0, 5.0, 5.0);
    assert_eq!(overlap_area(&a, &b), 25.0);
}

#[test]
fn outside_area_fully_inside() {
    let rect: Rect = (10.0, 10.0, 20.0, 20.0);
    assert_eq!(outside_area(&rect, (100.0, 100.0)), 0.0);
}

#[test]
fn outside_area_partially_outside() {
    let rect: Rect = (90.0, 0.0, 20.0, 10.0);
    // 10 pixels overhang on x, so 10*10 = 100 pixels outside
    assert_eq!(outside_area(&rect, (100.0, 100.0)), 100.0);
}

#[test]
fn outside_area_fully_outside() {
    let rect: Rect = (200.0, 200.0, 10.0, 10.0);
    assert_eq!(outside_area(&rect, (100.0, 100.0)), 100.0);
}

#[test]
fn polyline_rect_distance_zero_when_segment_crosses_rect() {
    let rect: Rect = (10.0, 10.0, 20.0, 20.0);
    let points = vec![(0.0, 20.0), (40.0, 20.0)];
    let dist = polyline_rect_distance(&points, &rect);
    assert!(
        dist <= 1e-4,
        "expected intersection distance ~0, got {dist}"
    );
}

#[test]
fn polyline_rect_distance_positive_when_clear() {
    let rect: Rect = (10.0, 10.0, 20.0, 20.0);
    let points = vec![(0.0, 40.0), (40.0, 40.0)];
    let dist = polyline_rect_distance(&points, &rect);
    assert!(
        (dist - 10.0).abs() < 1e-3,
        "expected 10px gap below rectangle, got {dist}"
    );
}

#[test]
fn label_penalties_increase_when_touching_own_edge() {
    let rect_touch: Rect = (10.0, 10.0, 20.0, 10.0);
    let rect_clear: Rect = (10.0, 16.0, 20.0, 10.0);
    let edge_points = vec![(0.0, 15.0), (40.0, 15.0)];
    let occupied: Vec<Rect> = Vec::new();
    let occupied_grid = ObstacleGrid::new(20.0, &occupied);
    let edge_obstacles: Vec<EdgeObstacle> = Vec::new();
    let edge_rects: Vec<Rect> = Vec::new();
    let edge_grid = ObstacleGrid::new(20.0, &edge_rects);
    let ctx = test_label_penalty_context(
        DiagramKind::Flowchart,
        &occupied,
        &occupied_grid,
        0,
        &edge_obstacles,
        &edge_grid,
        0,
        &edge_points,
    );

    let touch = label_penalties(rect_touch, (20.0, 15.0), 20.0, 10.0, &ctx);
    let clear = label_penalties(rect_clear, (20.0, 15.0), 20.0, 10.0, &ctx);

    assert!(
        touch.0 > clear.0,
        "touching own edge should cost more than clear placement"
    );
}

#[test]
fn label_penalties_increase_when_too_far_from_own_edge() {
    let rect_near: Rect = (10.0, 14.0, 20.0, 10.0);
    let rect_far: Rect = (10.0, 44.0, 20.0, 10.0);
    let edge_points = vec![(0.0, 15.0), (40.0, 15.0)];
    let occupied: Vec<Rect> = Vec::new();
    let occupied_grid = ObstacleGrid::new(20.0, &occupied);
    let edge_obstacles: Vec<EdgeObstacle> = Vec::new();
    let edge_rects: Vec<Rect> = Vec::new();
    let edge_grid = ObstacleGrid::new(20.0, &edge_rects);
    let ctx = test_label_penalty_context(
        DiagramKind::Flowchart,
        &occupied,
        &occupied_grid,
        0,
        &edge_obstacles,
        &edge_grid,
        0,
        &edge_points,
    );

    let near = label_penalties(rect_near, (20.0, 15.0), 20.0, 10.0, &ctx);
    let far = label_penalties(rect_far, (20.0, 15.0), 20.0, 10.0, &ctx);

    assert!(
        far.0 > near.0,
        "large own-edge gap should cost more than near-target placement"
    );
}

#[test]
fn label_penalties_increase_when_touching_foreign_edge() {
    let rect_touch_foreign: Rect = (24.0, 10.0, 20.0, 10.0);
    let rect_clear_foreign: Rect = (60.0, 10.0, 20.0, 10.0);
    let own_edge_points = vec![(0.0, 15.0), (100.0, 15.0)];
    let occupied: Vec<Rect> = Vec::new();
    let occupied_grid = ObstacleGrid::new(20.0, &occupied);
    let edge_obstacles: Vec<EdgeObstacle> = vec![(1, (29.5, 0.0, 1.0, 50.0))];
    let edge_rects: Vec<Rect> = edge_obstacles.iter().map(|(_, rect)| *rect).collect();
    let edge_grid = ObstacleGrid::new(20.0, &edge_rects);
    let ctx = test_label_penalty_context(
        DiagramKind::Flowchart,
        &occupied,
        &occupied_grid,
        0,
        &edge_obstacles,
        &edge_grid,
        0,
        &own_edge_points,
    );

    let touch = label_penalties(rect_touch_foreign, (34.0, 15.0), 20.0, 10.0, &ctx);
    let clear = label_penalties(rect_clear_foreign, (70.0, 15.0), 20.0, 10.0, &ctx);

    assert!(
        touch.0 > clear.0,
        "touching a non-owner edge should cost more than a clear placement"
    );
}

#[test]
fn clamp_label_center_stays_inside() {
    // Label 20x10 with 2px padding, bounds 100x100
    let result = clamp_label_center_to_bounds((5.0, 5.0), 20.0, 10.0, 2.0, 2.0, (100.0, 100.0));
    assert!(result.0 >= 12.0, "x should be clamped away from left edge");
    assert!(result.1 >= 7.0, "y should be clamped away from top edge");
}

#[test]
fn clamp_label_center_no_op_when_inside() {
    let result = clamp_label_center_to_bounds((50.0, 50.0), 20.0, 10.0, 2.0, 2.0, (100.0, 100.0));
    assert_eq!(result, (50.0, 50.0));
}

#[test]
fn obstacle_grid_query_finds_nearby_rect() {
    let rects = vec![(10.0, 10.0, 30.0, 30.0)];
    let grid = ObstacleGrid::new(20.0, &rects);
    let hits: Vec<usize> = grid.query(&(15.0, 15.0, 5.0, 5.0)).collect();
    assert!(hits.contains(&0), "grid should find overlapping rect");
}

#[test]
fn obstacle_grid_query_misses_distant_rect() {
    let rects = vec![(10.0, 10.0, 30.0, 30.0)];
    let grid = ObstacleGrid::new(20.0, &rects);
    let hits: Vec<usize> = grid.query(&(200.0, 200.0, 5.0, 5.0)).collect();
    assert!(hits.is_empty(), "grid should not find distant rect");
}

#[test]
fn obstacle_grid_insert_finds_new_item() {
    let initial: Vec<Rect> = vec![];
    let mut grid = ObstacleGrid::new(20.0, &initial);
    let new_rect: Rect = (50.0, 50.0, 10.0, 10.0);
    grid.insert(0, &new_rect);
    let hits: Vec<usize> = grid.query(&(55.0, 55.0, 1.0, 1.0)).collect();
    assert!(hits.contains(&0));
}

#[test]
fn edge_label_anchor_midpoint() {
    let edge = EdgeLayout {
        from: "A".into(),
        to: "B".into(),
        points: vec![(0.0, 0.0), (100.0, 0.0)],
        label: None,
        start_label: None,
        end_label: None,
        label_anchor: None,
        start_label_anchor: None,
        end_label_anchor: None,
        directed: true,
        arrow_end: true,
        arrow_start: false,
        arrow_end_kind: None,
        arrow_start_kind: None,
        end_decoration: None,
        start_decoration: None,
        style: crate::ir::EdgeStyle::Solid,
        override_style: crate::ir::EdgeStyleOverride::default(),
    };
    let (x, y, _dx, _dy) = edge_label_anchor(&edge);
    assert!(
        (x - 50.0).abs() < 1.0,
        "midpoint x should be ~50, got {}",
        x
    );
    assert!((y - 0.0).abs() < 1.0, "midpoint y should be ~0, got {}", y);
}

#[test]
fn edge_label_anchor_from_point_uses_nearest_segment() {
    let edge = EdgeLayout {
        from: "A".into(),
        to: "B".into(),
        points: vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)],
        label: None,
        start_label: None,
        end_label: None,
        label_anchor: None,
        start_label_anchor: None,
        end_label_anchor: None,
        directed: true,
        arrow_end: true,
        arrow_start: false,
        arrow_end_kind: None,
        arrow_start_kind: None,
        end_decoration: None,
        start_decoration: None,
        style: crate::ir::EdgeStyle::Solid,
        override_style: crate::ir::EdgeStyleOverride::default(),
    };
    let (_x, _y, dx, dy) =
        edge_label_anchor_from_point(&edge, (100.0, 60.0)).expect("anchor should resolve");
    assert!(
        dx.abs() < 0.1,
        "dx should be ~0 for vertical segment, got {}",
        dx
    );
    assert!(
        dy > 0.9,
        "dy should be positive for vertical segment, got {}",
        dy
    );
}

#[test]
fn class_endpoint_label_anchor_stays_near_endpoint() {
    let edge = EdgeLayout {
        from: "A".into(),
        to: "B".into(),
        label: None,
        start_label: Some(crate::layout::TextBlock {
            lines: vec!["1".into()],
            width: 12.0,
            height: 16.0,
        }),
        end_label: None,
        label_anchor: None,
        start_label_anchor: None,
        end_label_anchor: None,
        points: vec![(0.0, 0.0), (0.0, 120.0)],
        directed: true,
        arrow_start: false,
        arrow_end: true,
        arrow_start_kind: None,
        arrow_end_kind: None,
        start_decoration: None,
        end_decoration: None,
        style: crate::ir::EdgeStyle::Solid,
        override_style: crate::ir::EdgeStyleOverride::default(),
    };
    let occupied: Vec<Rect> = Vec::new();
    let occupied_grid = ObstacleGrid::new(48.0, &occupied);
    let edge_obstacles: Vec<EdgeObstacle> = Vec::new();
    let edge_grid = ObstacleGrid::new(48.0, &[]);
    let offset = 3.8;
    let ctx = EndpointLabelAvoidContext {
        kind: DiagramKind::Class,
        offset,
        occupied: &occupied,
        occupied_grid: &occupied_grid,
        node_obstacle_count: 0,
        edge_obstacles: &edge_obstacles,
        edge_grid: &edge_grid,
        bounds: None,
    };
    let pos = edge_endpoint_label_position_with_avoid(&edge, 0, true, 12.0, 16.0, 3.2, 1.6, &ctx)
        .expect("expected endpoint anchor");
    assert!(
        pos.1 <= offset * 1.4 + 0.25,
        "expected class endpoint label near endpoint, got y={}",
        pos.1
    );
}

#[test]
fn edge_label_bundle_fractions_spread_parallel_edges() {
    let mk_edge = |to: &str| EdgeLayout {
        from: "S".into(),
        to: to.into(),
        points: vec![(0.0, 0.0), (100.0, 0.0)],
        label: Some(crate::layout::TextBlock {
            lines: vec!["x".into()],
            width: 8.0,
            height: 8.0,
        }),
        start_label: None,
        end_label: None,
        label_anchor: None,
        start_label_anchor: None,
        end_label_anchor: None,
        directed: true,
        arrow_end: true,
        arrow_start: false,
        arrow_end_kind: None,
        arrow_start_kind: None,
        end_decoration: None,
        start_decoration: None,
        style: crate::ir::EdgeStyle::Solid,
        override_style: crate::ir::EdgeStyleOverride::default(),
    };
    let mut edges = vec![mk_edge("G"), mk_edge("G"), mk_edge("G"), mk_edge("X")];
    edges[3].label = None;
    let fractions = edge_label_bundle_fractions(&edges);
    let f0 = fractions[0].expect("first parallel edge fraction");
    let f1 = fractions[1].expect("second parallel edge fraction");
    let f2 = fractions[2].expect("third parallel edge fraction");
    assert!(
        f0 < f1 && f1 < f2,
        "fractions should be strictly increasing"
    );
    assert!(
        fractions[3].is_none(),
        "non-labeled edge should not get a fraction"
    );
}

#[test]
fn flowchart_refine_cost_penalizes_along_edge_drift() {
    let entry = FlowchartCenterLabelEntry {
        edge_idx: 0,
        label_w: 18.0,
        label_h: 10.0,
        initial_center: (50.0, 12.0),
        initial_s_norm: 0.5,
        initial_d_signed: 12.0,
        current_center: (50.0, 12.0),
        edge_points: vec![(0.0, 0.0), (100.0, 0.0)],
        candidates: Vec::new(),
    };
    let edge_obstacles: Vec<EdgeObstacle> = Vec::new();
    let edge_rects: Vec<Rect> = Vec::new();
    let edge_grid = ObstacleGrid::new(20.0, &edge_rects);
    let fixed: Vec<Rect> = Vec::new();

    let near = flowchart_center_label_refine_cost(
        &entry,
        (54.0, 12.0),
        2.0,
        1.5,
        &[],
        &fixed,
        &edge_obstacles,
        &edge_grid,
    );
    let far = flowchart_center_label_refine_cost(
        &entry,
        (90.0, 12.0),
        2.0,
        1.5,
        &[],
        &fixed,
        &edge_obstacles,
        &edge_grid,
    );

    assert!(
        far.0 > near.0,
        "moving far along edge direction should cost more (near={}, far={})",
        near.0,
        far.0
    );
}
