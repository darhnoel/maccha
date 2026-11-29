use super::*;
use super::{segment_intersects_rect, segments_intersect};

#[test]
fn tiny_flowchart_cycle_routes_around_non_endpoint_nodes() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    A --> B
    B --> C
    C --> A
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    for edge in &layout.edges {
        assert!(
            !flowchart::path_cleanup::flowchart_path_hits_non_endpoint_nodes(
                &edge.points,
                &edge.from,
                &edge.to,
                &layout.nodes,
            ),
            "edge {}->{} should not pass through a non-endpoint node",
            edge.from,
            edge.to
        );
    }
}

#[test]
fn flowchart_candidate_ports_prefer_facing_leaf_ports_without_endpoint_reentry() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    hub{Decision Hub}
    a[Alpha]
    b[Beta]
    c[Gamma]
    d[Delta]
    e[Epsilon]
    f[Zeta]
    a --> hub
    b --> hub
    c --> hub
    d --> hub
    hub --> e
    hub --> f
    e -.-> hub
    f -.-> hub
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let gamma = layout.nodes.get("c").unwrap();
    let gamma_edge = layout
        .edges
        .iter()
        .find(|edge| edge.from == "c" && edge.to == "hub")
        .expect("missing Gamma -> hub edge");
    assert!(
        gamma_edge.points[0].0 >= gamma.x + gamma.width - 1.0,
        "Gamma should use the facing right-side port, got {:?} for node x={} width={}",
        gamma_edge.points,
        gamma.x,
        gamma.width
    );

    let epsilon = layout.nodes.get("e").unwrap();
    let epsilon_return = layout
        .edges
        .iter()
        .find(|edge| edge.from == "e" && edge.to == "hub")
        .expect("missing Epsilon -> hub return edge");
    assert!(
        !endpoint_reenters_node(&epsilon_return.points, epsilon, true),
        "Epsilon return edge should not re-enter the Epsilon node: {:?}",
        epsilon_return.points
    );
}

#[test]
fn flowchart_cycle_places_downstream_after_cycle_block() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    A --> B
    B --> C
    C --> A
    C --> D
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    let c = layout.nodes.get("C").unwrap();
    let d = layout.nodes.get("D").unwrap();

    assert!(
        a.x < b.x,
        "expected cycle nodes to progress on the main axis"
    );
    assert!(
        b.x < c.x,
        "expected cycle nodes to progress on the main axis"
    );
    assert!(
        d.x >= c.x + c.width - 1.0,
        "expected downstream node to appear after the cycle component"
    );
}

#[test]
fn right_left_cycle_places_downstream_before_cycle_block() {
    let parsed = parse_mermaid(
        r#"
flowchart RL
    A --> B
    B --> C
    C --> A
    C --> D
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    let c = layout.nodes.get("C").unwrap();
    let d = layout.nodes.get("D").unwrap();

    assert!(a.x > b.x, "expected mirrored cycle to progress leftward");
    assert!(b.x > c.x, "expected mirrored cycle to progress leftward");
    assert!(
        d.x + d.width <= c.x + 1.0,
        "expected downstream node to appear before the mirrored cycle component"
    );
}

#[test]
fn cycle_fixture_keeps_forward_backbone_edges_reasonably_simple() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_cycles.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    for (from, to) in [("B", "C"), ("C", "D")] {
        let edge = layout
            .edges
            .iter()
            .find(|edge| edge.from == from && edge.to == to)
            .unwrap_or_else(|| panic!("missing edge {from}->{to}"));
        let bends = path_bend_count(&edge.points);
        assert!(
            bends <= 3,
            "expected cycle backbone edge {from}->{to} to stay reasonably direct, got {bends} bends: {:?}",
            edge.points
        );
    }
}

#[test]
fn cycle_fixture_back_edge_uses_outer_side_ports() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_cycles.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let edge = layout
        .edges
        .iter()
        .find(|edge| edge.from == "D" && edge.to == "B")
        .expect("missing D->B back edge");
    assert!(
        edge.points.len() >= 3,
        "expected routed back edge to contain at least one bend"
    );

    let first = edge.points[0];
    let second = edge.points[1];
    let penultimate = edge.points[edge.points.len() - 2];
    let last = edge.points[edge.points.len() - 1];

    assert!(
        (second.1 - first.1).abs() <= 1.0,
        "expected back edge to leave D through a side port, got {:?}",
        edge.points
    );
    assert!(
        (last.1 - penultimate.1).abs() <= 1.0,
        "expected back edge to enter B through a side port, got {:?}",
        edge.points
    );
}

#[test]
fn cycle_fixture_backbone_edges_collapse_to_straight_segments() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_cycles.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    for (from, to) in [("A", "B"), ("B", "C"), ("C", "D"), ("D", "E")] {
        let edge = layout
            .edges
            .iter()
            .find(|edge| edge.from == from && edge.to == to)
            .unwrap_or_else(|| panic!("missing edge {from}->{to}"));
        assert_eq!(
            edge.points.len(),
            2,
            "expected cycle backbone edge {from}->{to} to collapse to a straight segment, got {:?}",
            edge.points
        );
    }
}

#[test]
fn cycle_fixture_subgraph_has_room_for_title_and_return_lane() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_cycles.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let subgraph = layout
        .subgraphs
        .iter()
        .find(|sub| sub.label == "LoopBlock")
        .expect("missing LoopBlock subgraph");
    let member_bounds = subgraph
        .nodes
        .iter()
        .filter_map(|node_id| layout.nodes.get(node_id))
        .fold(None, |bounds, node| match bounds {
            None => Some((node.x, node.y, node.x + node.width, node.y + node.height)),
            Some((min_x, min_y, max_x, max_y)) => Some((
                min_x.min(node.x),
                min_y.min(node.y),
                max_x.max(node.x + node.width),
                max_y.max(node.y + node.height),
            )),
        })
        .expect("expected member bounds");

    let (_min_x, min_y, _max_x, max_y) = member_bounds;
    let top_gap = min_y - subgraph.y;
    let bottom_gap = (subgraph.y + subgraph.height) - max_y;

    assert!(
        top_gap >= 40.0,
        "expected LoopBlock title clearance >= 40px, got {top_gap}"
    );
    assert!(
        bottom_gap >= 40.0,
        "expected LoopBlock bottom clearance >= 40px, got {bottom_gap}"
    );
}

#[test]
fn cycle_fixture_subgraph_entry_aligns_with_spine() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_cycles.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let edge = layout
        .edges
        .iter()
        .find(|edge| edge.from == "E" && edge.to == "F")
        .expect("missing E->F edge");

    assert_eq!(
        edge.points.len(),
        2,
        "expected E->F to collapse to a straight handoff, got {:?}",
        edge.points
    );
    assert!(
        (edge.points[0].0 - edge.points[1].0).abs() <= 1.0,
        "expected E->F to stay vertically aligned, got {:?}",
        edge.points
    );
}

#[test]
fn opaque_flowchart_challenge_edge_has_no_axis_oscillation() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_opaque.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse opaque flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let edge = layout
        .edges
        .iter()
        .find(|edge| {
            edge.from == "Baldr"
                && edge.to == "Forseti"
                && edge
                    .label
                    .as_ref()
                    .map(|label| label.lines.join(" "))
                    .as_deref()
                    == Some("4. Sends challenge")
        })
        .expect("missing Baldr->Forseti challenge edge");

    assert!(
        !has_axis_oscillation(&edge.points),
        "expected challenge edge to avoid same-axis backtracking, got {:?}",
        edge.points
    );
}

#[test]
fn disconnected_flowchart_components_align_on_cross_axis() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    A --> B
    C --> D
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    let c = layout.nodes.get("C").unwrap();
    let d = layout.nodes.get("D").unwrap();

    assert!(
        (a.y - c.y).abs() < 1.0,
        "components should share a cross-axis baseline"
    );
    assert!(
        (b.y - d.y).abs() < 1.0,
        "components should stay aligned after packing"
    );
    assert!(
        c.x >= a.x.max(b.x + b.width) - 1.0,
        "second component should remain after the first on the main axis"
    );
}

#[test]
fn flowchart_subgraph_direction_fixture_keeps_lr_members_horizontal() {
    let source =
        include_str!("../../../tests/fixtures/layout_regressions/flowchart_subgraph_dir.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    let c = layout.nodes.get("C").unwrap();

    assert!(
        a.x < b.x && b.x < c.x,
        "LR subgraph should progress horizontally"
    );
    assert!(
        (a.y - b.y).abs() < 1.0 && (b.y - c.y).abs() < 1.0,
        "LR subgraph should stay aligned on the cross-axis"
    );
}

#[test]
fn dense_flowchart_avoids_crossing_between_middle_and_far_edges() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_dense.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let be = layout
        .edges
        .iter()
        .find(|edge| edge.from == "B" && edge.to == "E")
        .expect("B->E edge");
    let dh = layout
        .edges
        .iter()
        .find(|edge| edge.from == "D" && edge.to == "H")
        .expect("D->H edge");

    for a in be.points.windows(2) {
        for b in dh.points.windows(2) {
            assert!(
                !segments_intersect(a[0], a[1], b[0], b[1]),
                "dense routing should avoid B->E crossing D->H"
            );
        }
    }
}

#[test]
fn dense_flowchart_keeps_mid_span_edge_reasonably_direct() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_dense.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let be = layout
        .edges
        .iter()
        .find(|edge| edge.from == "B" && edge.to == "E")
        .expect("B->E edge");

    let path_len: f32 = be
        .points
        .windows(2)
        .map(|segment| {
            let dx = segment[1].0 - segment[0].0;
            let dy = segment[1].1 - segment[0].1;
            (dx * dx + dy * dy).sqrt()
        })
        .sum();
    let manhattan = match (be.points.first(), be.points.last()) {
        (Some(start), Some(end)) => (end.0 - start.0).abs() + (end.1 - start.1).abs(),
        _ => 0.0,
    };

    assert!(
        manhattan > 0.0 && path_len / manhattan <= 2.5,
        "dense routing should keep B->E reasonably direct (path={path_len:.1}, manhattan={manhattan:.1})"
    );
}

#[test]
fn dense_flowchart_mid_span_edge_stays_direct_under_fast_metrics() {
    // Issue #79: with the fallback (font-independent) text metrics the
    // dense layout is slightly different and the router used to spend a
    // ~2.4x detour around the whole graph just to avoid two crossings.
    // Fast metrics make this reproducible on any host regardless of the
    // installed fonts.
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_dense.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let config = LayoutConfig {
        fast_text_metrics: true,
        ..LayoutConfig::default()
    };
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &config);

    let be = layout
        .edges
        .iter()
        .find(|edge| edge.from == "B" && edge.to == "E")
        .expect("B->E edge");

    let path_len: f32 = be
        .points
        .windows(2)
        .map(|segment| {
            let dx = segment[1].0 - segment[0].0;
            let dy = segment[1].1 - segment[0].1;
            (dx * dx + dy * dy).sqrt()
        })
        .sum();
    let manhattan = match (be.points.first(), be.points.last()) {
        (Some(start), Some(end)) => (end.0 - start.0).abs() + (end.1 - start.1).abs(),
        _ => 0.0,
    };

    assert!(
        manhattan > 0.0 && path_len / manhattan <= 2.5,
        "dense routing should keep B->E reasonably direct under fast metrics \
             (path={path_len:.1}, manhattan={manhattan:.1})"
    );
}

#[test]
fn opaque_flowchart_satisfies_invariants_under_fast_metrics() {
    // Issue #105: the Baldr->Ke2 route used to cut through its own center
    // label box in this fixture. The invariant suite covers the default
    // (host-font) metrics; this variant pins the same guarantee with the
    // font-independent fallback metrics so it reproduces on any host.
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_opaque.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let config = LayoutConfig {
        fast_text_metrics: true,
        ..LayoutConfig::default()
    };
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &config);
    crate::layout::invariants::validate_layout_invariants(&layout)
        .expect("opaque fixture should satisfy layout invariants under fast metrics");
}

#[test]
fn opaque_flowchart_routes_around_large_label_boxes() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/flowchart_opaque.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let edge = layout
        .edges
        .iter()
        .find(|edge| {
            edge.from == "Forseti"
                && edge.to == "Baldr"
                && edge
                    .label
                    .as_ref()
                    .is_some_and(|label| label.lines.join(" ").contains("Check connectivity"))
        })
        .expect("Forseti->Baldr connectivity edge");
    let label = edge.label.as_ref().expect("edge label");
    let anchor = edge.label_anchor.expect("edge label anchor");
    let label_box = Obstacle {
        id: "label".to_string(),
        x: anchor.0 - label.width / 2.0,
        y: anchor.1 - label.height / 2.0,
        width: label.width,
        height: label.height,
        members: None,
    };

    let intersects = edge
        .points
        .windows(2)
        .any(|segment| segment_intersects_rect(segment[0], segment[1], &label_box));
    assert!(
        !intersects,
        "expected routed path to avoid its own large label box"
    );
}

#[test]
fn er_labels_stay_attached_after_path_postprocess() {
    let source = include_str!("../../../tests/fixtures/layout_regressions/er_blog.mmd");
    let parsed = parse_mermaid(source).expect("failed to parse ER fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let mut labeled_edges = 0usize;
    for edge in &layout.edges {
        let (Some(_label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        labeled_edges += 1;
        let dist = polyline_point_distance(&edge.points, anchor);
        assert!(
            dist <= 12.0,
            "edge {}->{} label anchor drifted {:.2}px from own path",
            edge.from,
            edge.to,
            dist
        );
    }
    assert!(
        labeled_edges > 0,
        "fixture must contain at least one labeled edge"
    );
}

#[test]
fn flowchart_labels_stay_attached_after_path_postprocess() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    A[Client] -->|Request payload| B[Gateway]
    B -->|Route lookup| C[Service]
    C -->|Response body| A
"#,
    )
    .expect("failed to parse flowchart fixture");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    let mut labeled_edges = 0usize;
    for edge in &layout.edges {
        let (Some(label), Some(anchor)) = (&edge.label, edge.label_anchor) else {
            continue;
        };
        labeled_edges += 1;
        let label_box = Obstacle {
            id: "label".to_string(),
            x: anchor.0 - label.width / 2.0,
            y: anchor.1 - label.height / 2.0,
            width: label.width,
            height: label.height,
            members: None,
        };
        let intersects = edge
            .points
            .windows(2)
            .any(|segment| segment_intersects_rect(segment[0], segment[1], &label_box));
        assert!(
            !intersects,
            "flowchart edge {}->{} should avoid its own label box",
            edge.from, edge.to
        );
    }
    assert!(
        labeled_edges > 0,
        "fixture must contain at least one labeled edge"
    );
}

#[test]
fn compact_large_flowchart_whitespace_reduces_main_axis_spread() {
    let mut graph = Graph::new();
    graph.kind = crate::ir::DiagramKind::Flowchart;
    graph.direction = Direction::LeftRight;

    let mut nodes = BTreeMap::new();
    for idx in 0..16 {
        let id = format!("N{idx}");
        let row = idx / 8;
        let col = idx % 8;
        let x = 24.0 + col as f32 * 140.0;
        let y = 16.0 + row as f32 * 110.0;
        nodes.insert(id.clone(), make_node(&id, x, y, 60.0, 36.0));
    }

    for idx in 0..16 {
        let from = format!("N{idx}");
        let to = format!("N{}", (idx + 1) % 16);
        graph
            .edges
            .push(make_edge(&from, &to, crate::ir::EdgeStyle::Solid));
    }
    for idx in 0..8 {
        let from = format!("N{idx}");
        let to = format!("N{}", idx + 8);
        graph
            .edges
            .push(make_edge(&from, &to, crate::ir::EdgeStyle::Solid));
    }

    let mut config = LayoutConfig::default();
    config.flowchart.objective.max_aspect_ratio = 4.0;
    let before_min_x = nodes.values().map(|node| node.x).fold(f32::MAX, f32::min);
    let before_max_x = nodes
        .values()
        .map(|node| node.x + node.width)
        .fold(f32::MIN, f32::max);
    let before_span = before_max_x - before_min_x;
    let before_cross: std::collections::HashMap<String, f32> = nodes
        .iter()
        .map(|(id, node)| (id.clone(), node.y))
        .collect();

    flowchart::objectives::compact_large_flowchart_whitespace(&graph, &mut nodes, &config);

    let after_min_x = nodes.values().map(|node| node.x).fold(f32::MAX, f32::min);
    let after_max_x = nodes
        .values()
        .map(|node| node.x + node.width)
        .fold(f32::MIN, f32::max);
    let after_span = after_max_x - after_min_x;

    assert!(
        after_span + 1e-3 < before_span,
        "expected whitespace compaction to reduce horizontal spread (before={before_span:.2}, after={after_span:.2})"
    );
    for (id, before_y) in before_cross {
        let after_y = nodes.get(&id).map(|node| node.y).unwrap_or(before_y);
        assert!(
            (after_y - before_y).abs() <= 1e-3,
            "expected compaction to preserve row/cross placement for {id}: before={before_y:.3} after={after_y:.3}"
        );
    }
}
