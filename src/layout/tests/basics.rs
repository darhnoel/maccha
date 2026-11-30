use super::*;

#[test]
fn wraps_long_labels() {
    let theme = Theme::modern();
    let mut config = LayoutConfig::default();
    config.max_label_width_chars = 8;
    let block = measure_label("this is a long label", &theme, &config);
    assert!(block.lines.len() > 1);
}

#[test]
fn normalize_layout_shifts_all_edge_label_anchors() {
    let mut nodes = BTreeMap::new();
    nodes.insert("A".to_string(), make_node("A", 0.0, 0.0, 20.0, 20.0));
    let mut edges = vec![labeled_layout_edge()];
    let original = edges[0].clone();

    normalize_layout(&mut nodes, &mut edges, &mut []);

    let edge = &edges[0];
    let original_center = original.label_anchor.unwrap();
    let center = edge.label_anchor.unwrap();
    let shift = (center.0 - original_center.0, center.1 - original_center.1);

    for (before, after) in [
        (original.label_anchor, edge.label_anchor),
        (original.start_label_anchor, edge.start_label_anchor),
        (original.end_label_anchor, edge.end_label_anchor),
    ] {
        let (before, after) = (before.unwrap(), after.unwrap());
        assert!((after.0 - before.0 - shift.0).abs() < 1e-3);
        assert!((after.1 - before.1 - shift.1).abs() < 1e-3);
    }
    for (before, after) in original.points.iter().zip(&edge.points) {
        assert!((after.0 - before.0 - shift.0).abs() < 1e-3);
        assert!((after.1 - before.1 - shift.1).abs() < 1e-3);
    }
}

#[test]
fn direction_mirror_transforms_all_edge_label_anchors() {
    for direction in [
        Direction::LeftRight,
        Direction::RightLeft,
        Direction::TopDown,
        Direction::BottomTop,
    ] {
        let mut nodes = BTreeMap::new();
        nodes.insert("A".to_string(), make_node("A", 0.0, 0.0, 100.0, 80.0));
        let mut edges = vec![labeled_layout_edge()];
        apply_direction_mirror(direction, &mut nodes, &mut edges, &mut []);
        let edge = &edges[0];
        match direction {
            Direction::RightLeft => {
                assert_eq!(edge.start_label_anchor, Some((130.0, -20.0)));
                assert_eq!(edge.end_label_anchor, Some((30.0, 60.0)));
            }
            Direction::BottomTop => {
                assert_eq!(edge.start_label_anchor, Some((-30.0, 100.0)));
                assert_eq!(edge.end_label_anchor, Some((70.0, 20.0)));
            }
            _ => {
                assert_eq!(edge.start_label_anchor, Some((-30.0, -20.0)));
                assert_eq!(edge.end_label_anchor, Some((70.0, 60.0)));
            }
        }
    }
}

#[test]
fn layout_places_nodes() {
    let mut graph = Graph::new();
    graph.direction = Direction::LeftRight;
    graph.ensure_node("A", Some("Alpha".to_string()), Some(NodeShape::Rectangle));
    graph.ensure_node("B", Some("Beta".to_string()), Some(NodeShape::Rectangle));
    graph.edges.push(crate::ir::Edge {
        id: None,
        from: "A".to_string(),
        to: "B".to_string(),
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
        style: crate::ir::EdgeStyle::Solid,
    });
    let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());
    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    assert!(b.x >= a.x);
}

#[test]
fn layout_normalizes_missing_edge_endpoint_nodes() {
    let mut graph = Graph::new();
    graph.direction = Direction::LeftRight;
    graph.ensure_node("A", Some("Alpha".to_string()), Some(NodeShape::Rectangle));
    graph.edges.push(crate::ir::Edge {
        id: None,
        from: "A".to_string(),
        to: "B".to_string(),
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
        style: crate::ir::EdgeStyle::Solid,
    });

    let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());

    assert!(layout.nodes.contains_key("A"));
    assert!(layout.nodes.contains_key("B"));
    assert_eq!(layout.edges.len(), 1);
}

#[test]
fn sequence_layout_normalizes_missing_participants() {
    let mut graph = Graph::new();
    graph.kind = crate::ir::DiagramKind::Sequence;
    graph.sequence_participants.push("Alice".to_string());
    graph.sequence_participants.push("Bob".to_string());

    let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());

    assert!(layout.nodes.contains_key("Alice"));
    assert!(layout.nodes.contains_key("Bob"));
}

#[test]
fn right_left_layout_places_successor_to_left() {
    let parsed = parse_mermaid(
        r#"
flowchart RL
    A --> B
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());
    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    assert!(
        b.x + b.width <= a.x + 1.0,
        "expected successor to be laid out to the left in RL mode"
    );
}

#[test]
fn bottom_top_layout_places_successor_above() {
    let parsed = parse_mermaid(
        r#"
flowchart BT
    A --> B
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());
    let a = layout.nodes.get("A").unwrap();
    let b = layout.nodes.get("B").unwrap();
    assert!(
        b.y + b.height <= a.y + 1.0,
        "expected successor to be laid out above in BT mode"
    );
}

#[test]
fn flowchart_subgraph_layouts_enclose_member_nodes() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    subgraph API
        A[Gateway]
        B[Worker]
    end
    subgraph Data
        C[Store]
    end
    A --> B
    B --> C
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    for sub in &layout.subgraphs {
        for node_id in &sub.nodes {
            let node = layout
                .nodes
                .get(node_id)
                .unwrap_or_else(|| panic!("missing node {node_id} for subgraph {}", sub.label));
            assert!(
                node.x >= sub.x - 1.0,
                "node {node_id} should stay inside subgraph {} on the left edge",
                sub.label
            );
            assert!(
                node.y >= sub.y - 1.0,
                "node {node_id} should stay inside subgraph {} on the top edge",
                sub.label
            );
            assert!(
                node.x + node.width <= sub.x + sub.width + 1.0,
                "node {node_id} should stay inside subgraph {} on the right edge",
                sub.label
            );
            assert!(
                node.y + node.height <= sub.y + sub.height + 1.0,
                "node {node_id} should stay inside subgraph {} on the bottom edge",
                sub.label
            );
        }
    }
}

#[test]
fn flowchart_top_level_subgraphs_do_not_overlap_after_layout() {
    let parsed = parse_mermaid(
        r#"
flowchart LR
    subgraph API
        A[Gateway]
        B[Worker]
    end
    subgraph Data
        C[Store]
        D[Replica]
    end
    A --> C
    B --> D
"#,
    )
    .expect("parse failed");
    let layout = compute_layout(&parsed.graph, &Theme::modern(), &LayoutConfig::default());

    assert!(
        layout.subgraphs.len() >= 2,
        "expected at least two subgraphs in layout"
    );

    for (idx, left) in layout.subgraphs.iter().enumerate() {
        for right in layout.subgraphs.iter().skip(idx + 1) {
            let overlaps_x = left.x < right.x + right.width && right.x < left.x + left.width;
            let overlaps_y = left.y < right.y + right.height && right.y < left.y + left.height;
            assert!(
                !(overlaps_x && overlaps_y),
                "subgraphs {} and {} should not overlap",
                left.label,
                right.label
            );
        }
    }
}

#[test]
fn assign_positions_preserves_input_order_within_rank() {
    let node_ids = vec!["B".to_string(), "A".to_string()];
    let ranks = HashMap::from([("A".to_string(), 0usize), ("B".to_string(), 0usize)]);
    let mut nodes = BTreeMap::from([
        (
            "A".to_string(),
            NodeLayout {
                id: "A".to_string(),
                x: 0.0,
                y: 0.0,
                width: 60.0,
                height: 36.0,
                label: TextBlock {
                    lines: vec!["A".to_string()],
                    width: 10.0,
                    height: 10.0,
                },
                shape: NodeShape::Rectangle,
                style: crate::ir::NodeStyle::default(),
                link: None,
                anchor_subgraph: None,
                hidden: false,
                icon: None,
            },
        ),
        (
            "B".to_string(),
            NodeLayout {
                id: "B".to_string(),
                x: 0.0,
                y: 0.0,
                width: 60.0,
                height: 36.0,
                label: TextBlock {
                    lines: vec!["B".to_string()],
                    width: 10.0,
                    height: 10.0,
                },
                shape: NodeShape::Rectangle,
                style: crate::ir::NodeStyle::default(),
                link: None,
                anchor_subgraph: None,
                hidden: false,
                icon: None,
            },
        ),
    ]);

    assign_positions(
        &node_ids,
        &ranks,
        Direction::TopDown,
        &LayoutConfig::default(),
        &mut nodes,
        0.0,
        0.0,
    );

    let a = nodes.get("A").unwrap();
    let b = nodes.get("B").unwrap();
    assert!(
        b.x < a.x,
        "shared placement should preserve caller ordering within a rank"
    );
}

#[test]
fn edge_style_merges_default_and_override() {
    let mut graph = Graph::new();
    graph.ensure_node("A", Some("Alpha".to_string()), Some(NodeShape::Rectangle));
    graph.ensure_node("B", Some("Beta".to_string()), Some(NodeShape::Rectangle));
    graph.edges.push(crate::ir::Edge {
        id: None,
        from: "A".to_string(),
        to: "B".to_string(),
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
        style: crate::ir::EdgeStyle::Solid,
    });

    graph.edge_style_default = Some(crate::ir::EdgeStyleOverride {
        stroke: Some("#111111".to_string()),
        stroke_width: None,
        dasharray: None,
        label_color: Some("#222222".to_string()),
    });
    graph.edge_styles.insert(
        0,
        crate::ir::EdgeStyleOverride {
            stroke: None,
            stroke_width: Some(4.0),
            dasharray: None,
            label_color: None,
        },
    );

    let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());
    let edge = &layout.edges[0];
    assert_eq!(edge.override_style.stroke.as_deref(), Some("#111111"));
    assert_eq!(edge.override_style.stroke_width, Some(4.0));
    assert_eq!(edge.override_style.label_color.as_deref(), Some("#222222"));
}
