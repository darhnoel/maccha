use super::centering::{
    balance_rank_cross_offsets, build_ordering_edges, node_cross_spacing_half,
    weighted_median_center,
};
use super::*;

fn make_node_layout(id: &str) -> NodeLayout {
    NodeLayout {
        id: id.to_string(),
        x: 0.0,
        y: 0.0,
        width: 60.0,
        height: 36.0,
        label: TextBlock {
            lines: vec![id.to_string()],
            width: 20.0,
            height: 14.0,
        },
        shape: crate::ir::NodeShape::Rectangle,
        style: crate::ir::NodeStyle::default(),
        link: None,
        anchor_subgraph: None,
        hidden: false,
        icon: None,
    }
}

fn make_graph_node(id: &str) -> crate::ir::Node {
    crate::ir::Node {
        id: id.to_string(),
        label: id.to_string(),
        shape: crate::ir::NodeShape::Rectangle,
        value: None,
        icon: None,
    }
}

fn make_edge(from: &str, to: &str, label: Option<&str>) -> crate::ir::Edge {
    crate::ir::Edge {
        id: None,
        from: from.to_string(),
        to: to.to_string(),
        label: label.map(str::to_string),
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
    }
}

#[test]
fn dagre_balance_translates_rank_toward_neighbors_without_changing_spacing() {
    let mut nodes = BTreeMap::new();
    let mut a = make_node_layout("A");
    a.x = 0.0;
    let mut b = make_node_layout("B");
    b.x = 120.0;
    let mut c = make_node_layout("C");
    c.x = 230.0;
    nodes.insert("A".into(), a);
    nodes.insert("B".into(), b);
    nodes.insert("C".into(), c);
    let ranks = vec![vec!["A".into()], vec!["B".into(), "C".into()]];
    let edges = vec![make_edge("A", "B", None)];
    let before_gap = nodes["C"].x - nodes["B"].x;
    let before_alignment = (nodes["B"].x - nodes["A"].x).abs();

    balance_rank_cross_offsets(
        &ranks,
        &edges,
        &mut nodes,
        crate::ir::Direction::TopDown,
        50.0,
        4,
    );

    assert!((nodes["C"].x - nodes["B"].x - before_gap).abs() < 1e-4);
    assert!((nodes["B"].x - nodes["A"].x).abs() < before_alignment);
}

#[test]
fn weighted_median_center_preserves_equal_weight_median() {
    let mut two = [(0.0, 1.0), (100.0, 1.0)];
    assert_eq!(weighted_median_center(&mut two), Some(50.0));

    let mut four = [(0.0, 1.0), (40.0, 1.0), (80.0, 1.0), (120.0, 1.0)];
    assert_eq!(weighted_median_center(&mut four), Some(60.0));

    let mut weighted = [(0.0, 1.0), (100.0, 4.0)];
    assert_eq!(weighted_median_center(&mut weighted), Some(100.0));
}

#[test]
fn flowchart_hub_relation_expands_cross_axis_spacing_half() {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Flowchart;
    for (idx, id) in ["A", "B", "H", "C", "D"].iter().enumerate() {
        graph.nodes.insert((*id).to_string(), make_graph_node(id));
        graph.node_order.insert((*id).to_string(), idx);
    }
    let edges = vec![
        make_edge("A", "H", None),
        make_edge("B", "H", None),
        make_edge("H", "C", Some("important label")),
        make_edge("H", "D", None),
    ];
    graph.edges = edges.clone();
    let labels = vec![
        None,
        None,
        Some(TextBlock {
            lines: vec!["important label".to_string()],
            width: 120.0,
            height: 20.0,
        }),
        None,
    ];
    let ranks: HashMap<String, usize> = [
        ("A".to_string(), 0),
        ("B".to_string(), 0),
        ("H".to_string(), 1),
        ("C".to_string(), 2),
        ("D".to_string(), 2),
    ]
    .into_iter()
    .collect();
    let node_ids = vec!["A", "B", "H", "C", "D"]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let analysis =
        FlowchartRelationshipAnalysis::analyze(&graph, &node_ids, &edges, &labels, &ranks)
            .expect("flowchart analysis should run");
    let config = LayoutConfig::default();

    let hub_half = node_cross_spacing_half("H", 20.0, Some(&analysis), &config);
    let leaf_half = node_cross_spacing_half("A", 20.0, Some(&analysis), &config);
    assert!(
        hub_half > 20.0,
        "hub should reserve extra routing clearance"
    );
    assert_eq!(
        leaf_half, 20.0,
        "low-degree leaves should keep compact spacing"
    );
}

#[test]
fn non_flowchart_layouts_can_insert_label_dummy_nodes() {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Packet;
    graph.direction = crate::ir::Direction::TopDown;
    for (idx, id) in ["A", "B", "C"].iter().enumerate() {
        graph.nodes.insert((*id).to_string(), make_graph_node(id));
        graph.node_order.insert((*id).to_string(), idx);
    }
    let edges = vec![
        make_edge("A", "B", None),
        make_edge("B", "C", Some("label")),
    ];

    let layout_node_ids = vec!["A".to_string(), "B".to_string(), "C".to_string()];
    let layout_set: HashSet<String> = layout_node_ids.iter().cloned().collect();
    let mut nodes = BTreeMap::new();
    for id in &layout_node_ids {
        nodes.insert(id.clone(), make_node_layout(id));
    }
    let pre_measured_labels = vec![
        None,
        Some(TextBlock {
            lines: vec!["label".to_string()],
            width: 44.0,
            height: 14.0,
        }),
    ];
    let mut label_dummy_ids = vec![None; edges.len()];

    assign_positions_manual(
        &graph,
        &layout_node_ids,
        &layout_set,
        &mut nodes,
        &LayoutConfig::default(),
        &edges,
        &Theme::modern(),
        &pre_measured_labels,
        &mut label_dummy_ids,
    );

    let dummy_id = label_dummy_ids[1].as_ref().expect("label dummy id");
    let dummy = nodes.get(dummy_id).expect("dummy node present");
    assert!(dummy.hidden);
}

#[test]
fn flowchart_center_labels_expand_main_rank_gap_before_routing() {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Flowchart;
    graph.direction = crate::ir::Direction::LeftRight;
    for (idx, id) in ["A", "B"].iter().enumerate() {
        graph.nodes.insert((*id).to_string(), make_graph_node(id));
        graph.node_order.insert((*id).to_string(), idx);
    }
    let edges = vec![make_edge("A", "B", Some("long label"))];

    let layout_node_ids = vec!["A".to_string(), "B".to_string()];
    let layout_set: HashSet<String> = layout_node_ids.iter().cloned().collect();
    let mut nodes = BTreeMap::new();
    for id in &layout_node_ids {
        nodes.insert(id.clone(), make_node_layout(id));
    }
    let pre_measured_labels = vec![Some(TextBlock {
        lines: vec!["long label".to_string()],
        width: 180.0,
        height: 20.0,
    })];
    let mut label_dummy_ids = vec![None; edges.len()];
    let config = LayoutConfig::default();

    assign_positions_manual(
        &graph,
        &layout_node_ids,
        &layout_set,
        &mut nodes,
        &config,
        &edges,
        &Theme::modern(),
        &pre_measured_labels,
        &mut label_dummy_ids,
    );

    let a = nodes.get("A").expect("A layout");
    let b = nodes.get("B").expect("B layout");
    let gap = b.x - (a.x + a.width);
    assert_eq!(label_dummy_ids[0], None);
    assert!(
        gap > config.rank_spacing + 40.0,
        "flowchart label should reserve main-axis space before routing, gap={gap}"
    );
}

#[test]
fn build_ordering_edges_retains_non_forward_edges() {
    let edges = vec![make_edge("A", "B", None), make_edge("B", "A", None)];
    let shifted_ranks = HashMap::from([("A".to_string(), 0usize), ("B".to_string(), 1usize)]);
    let mut rank_nodes = vec![vec!["A".to_string()], vec!["B".to_string()]];
    let mut order_map = HashMap::from([("A".to_string(), 0usize), ("B".to_string(), 1usize)]);
    let mut dummy_counter = 0usize;

    let ordering_edges = build_ordering_edges(
        &edges,
        &shifted_ranks,
        &mut rank_nodes,
        &mut order_map,
        &HashMap::new(),
        &mut dummy_counter,
    );

    assert!(
        ordering_edges
            .iter()
            .any(|edge| edge.from == "A" && edge.to == "B")
    );
    assert!(
        ordering_edges
            .iter()
            .any(|edge| edge.from == "B" && edge.to == "A")
    );
}
