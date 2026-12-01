use super::anchors::{
    anchor_layout_for_edge, anchor_layout_for_edge_towards, apply_subgraph_anchors,
    subgraph_anchor_id,
};
use super::bands::{apply_orthogonal_region_bands, apply_subgraph_bands};
use super::passes::apply_subgraph_direction_overrides;
use super::*;
use crate::ir::{Direction, Edge, EdgeStyle, Graph, NodeShape, Subgraph};
use crate::layout::types::TextBlock;

fn make_node(id: &str, x: f32, y: f32, width: f32, height: f32) -> NodeLayout {
    NodeLayout {
        id: id.to_string(),
        x,
        y,
        width,
        height,
        label: TextBlock {
            lines: vec![id.to_string()],
            width: width * 0.5,
            height: height * 0.4,
        },
        shape: NodeShape::Rectangle,
        style: crate::ir::NodeStyle::default(),
        link: None,
        anchor_subgraph: None,
        hidden: false,
        icon: None,
    }
}

fn add_node(
    graph: &mut Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    id: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    graph.ensure_node(id, Some(id.to_string()), Some(NodeShape::Rectangle));
    nodes.insert(id.to_string(), make_node(id, x, y, width, height));
}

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

#[test]
fn subgraph_anchor_id_prefers_explicit_id_before_label() {
    let mut graph = Graph::new();
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "cluster_1", 0.0, 0.0, 20.0, 20.0);
    add_node(&mut graph, &mut nodes, "Cluster", 30.0, 0.0, 20.0, 20.0);
    let sub = Subgraph {
        id: Some("cluster_1".to_string()),
        label: "Cluster".to_string(),
        nodes: vec!["A".to_string(), "B".to_string()],
        direction: None,
        icon: None,
    };

    assert_eq!(subgraph_anchor_id(&sub, &nodes), Some("cluster_1"));
}

#[test]
fn subgraph_anchor_id_ignores_anchor_when_it_is_a_member() {
    let mut graph = Graph::new();
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "cluster_1", 0.0, 0.0, 20.0, 20.0);
    let sub = Subgraph {
        id: Some("cluster_1".to_string()),
        label: "Cluster".to_string(),
        nodes: vec!["cluster_1".to_string(), "A".to_string()],
        direction: None,
        icon: None,
    };

    assert_eq!(subgraph_anchor_id(&sub, &nodes), None);
}

#[test]
fn apply_subgraph_anchors_marks_external_anchor_nodes() {
    let theme = Theme::modern();
    let config = LayoutConfig::default();
    let mut graph = Graph::new();
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "A", 0.0, 0.0, 40.0, 24.0);
    add_node(&mut graph, &mut nodes, "B", 60.0, 0.0, 40.0, 24.0);
    add_node(
        &mut graph,
        &mut nodes,
        "cluster_anchor",
        160.0,
        80.0,
        24.0,
        24.0,
    );
    graph.subgraphs.push(Subgraph {
        id: Some("cluster_anchor".to_string()),
        label: "Cluster".to_string(),
        nodes: vec!["A".to_string(), "B".to_string()],
        direction: None,
        icon: None,
    });

    let subgraphs = build_subgraph_layouts(&graph, &nodes, &theme, &config);
    apply_subgraph_anchors(&graph, &subgraphs, &mut nodes);

    let anchor = nodes.get("cluster_anchor").expect("anchor node");
    assert_eq!(anchor.anchor_subgraph, Some(0));
    assert!((anchor.width - 2.0).abs() < 1e-3);
    assert!((anchor.height - 2.0).abs() < 1e-3);
}

#[test]
fn anchor_layout_for_edge_uses_expected_perimeter_side() {
    let anchor = make_node("anchor", 0.0, 0.0, 10.0, 10.0);
    let subgraph = SubgraphLayout {
        index: 0,
        id: None,
        label: "Cluster".to_string(),
        label_block: TextBlock {
            lines: vec!["Cluster".to_string()],
            width: 40.0,
            height: 12.0,
        },
        nodes: vec!["A".to_string(), "B".to_string()],
        x: 10.0,
        y: 20.0,
        width: 100.0,
        height: 60.0,
        style: crate::ir::NodeStyle::default(),
        icon: None,
    };

    let lr_from = anchor_layout_for_edge(&anchor, &subgraph, Direction::LeftRight, true);
    assert!((lr_from.x - 108.0).abs() < 1e-3);
    assert!((lr_from.y - 49.0).abs() < 1e-3);

    let td_to = anchor_layout_for_edge(&anchor, &subgraph, Direction::TopDown, false);
    assert!((td_to.x - 59.0).abs() < 1e-3);
    assert!((td_to.y - 20.0).abs() < 1e-3);
}

#[test]
fn anchor_layout_for_edge_towards_uses_nearest_boundary_port() {
    let anchor = make_node("anchor", 0.0, 0.0, 10.0, 10.0);
    let subgraph = SubgraphLayout {
        index: 0,
        id: None,
        label: "Cluster".to_string(),
        label_block: TextBlock {
            lines: vec!["Cluster".to_string()],
            width: 40.0,
            height: 12.0,
        },
        nodes: vec!["A".to_string(), "B".to_string()],
        x: 10.0,
        y: 20.0,
        width: 100.0,
        height: 60.0,
        style: crate::ir::NodeStyle::default(),
        icon: None,
    };
    let remote_left = make_node("remote", -80.0, 45.0, 20.0, 20.0);
    let remote_bottom = make_node("remote", 58.0, 140.0, 20.0, 20.0);

    let left = anchor_layout_for_edge_towards(
        &anchor,
        &subgraph,
        &remote_left,
        Direction::LeftRight,
        true,
    );
    assert!((left.x - 10.0).abs() < 1e-3);
    assert!((left.y + left.height * 0.5 - 55.0).abs() < 1.0);

    let bottom = anchor_layout_for_edge_towards(
        &anchor,
        &subgraph,
        &remote_bottom,
        Direction::LeftRight,
        false,
    );
    assert!((bottom.y + bottom.height - 80.0).abs() < 1e-3);
    assert!((bottom.x + bottom.width * 0.5 - 68.0).abs() < 1.0);
}

#[test]
fn build_subgraph_layouts_expands_parent_to_contain_nested_child_layout() {
    let theme = Theme::modern();
    let config = LayoutConfig::default();
    let mut graph = Graph::new();
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "A", 0.0, 0.0, 30.0, 24.0);
    add_node(&mut graph, &mut nodes, "B", 40.0, 0.0, 30.0, 24.0);
    add_node(&mut graph, &mut nodes, "C", 160.0, 0.0, 30.0, 24.0);
    graph.subgraphs.push(Subgraph {
        id: Some("parent".to_string()),
        label: "Parent".to_string(),
        nodes: vec!["A".to_string(), "B".to_string(), "C".to_string()],
        direction: None,
        icon: None,
    });
    graph.subgraphs.push(Subgraph {
        id: Some("child".to_string()),
        label: "A very wide child label".to_string(),
        nodes: vec!["A".to_string(), "B".to_string()],
        direction: None,
        icon: None,
    });

    let subgraphs = build_subgraph_layouts(&graph, &nodes, &theme, &config);
    let parent = subgraphs
        .iter()
        .find(|sub| sub.label == "Parent")
        .expect("parent layout");
    let child = subgraphs
        .iter()
        .find(|sub| sub.label == "A very wide child label")
        .expect("child layout");

    assert!(
        parent.x <= child.x - 11.5,
        "parent should expand left to contain child layout padding"
    );
    assert!(
        parent.x + parent.width >= child.x + child.width + 11.5,
        "parent should expand right to contain child layout padding"
    );
}

#[test]
fn apply_subgraph_bands_aligns_path_like_groups_on_cross_axis() {
    let mut graph = Graph::new();
    graph.kind = crate::ir::DiagramKind::Flowchart;
    graph.direction = Direction::LeftRight;
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "A", 0.0, 10.0, 30.0, 20.0);
    add_node(&mut graph, &mut nodes, "B", 40.0, 10.0, 30.0, 20.0);
    add_node(&mut graph, &mut nodes, "C", 120.0, 90.0, 30.0, 20.0);
    add_node(&mut graph, &mut nodes, "D", 160.0, 90.0, 30.0, 20.0);
    graph.subgraphs.push(Subgraph {
        id: Some("sg1".to_string()),
        label: "One".to_string(),
        nodes: vec!["A".to_string(), "B".to_string()],
        direction: None,
        icon: None,
    });
    graph.subgraphs.push(Subgraph {
        id: Some("sg2".to_string()),
        label: "Two".to_string(),
        nodes: vec!["C".to_string(), "D".to_string()],
        direction: None,
        icon: None,
    });
    graph.edges.push(edge("B", "C"));

    apply_subgraph_bands(&graph, &mut nodes, &LayoutConfig::default());

    let a = nodes.get("A").unwrap();
    let c = nodes.get("C").unwrap();
    assert!((a.y - c.y).abs() < 1.0);
}

#[test]
fn apply_orthogonal_region_bands_separates_sibling_regions() {
    let mut graph = Graph::new();
    graph.kind = crate::ir::DiagramKind::Flowchart;
    graph.direction = Direction::LeftRight;
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "A", 0.0, 0.0, 30.0, 20.0);
    add_node(&mut graph, &mut nodes, "B", 35.0, 0.0, 30.0, 20.0);
    add_node(&mut graph, &mut nodes, "C", 10.0, 40.0, 30.0, 20.0);
    add_node(&mut graph, &mut nodes, "D", 45.0, 40.0, 30.0, 20.0);
    graph.subgraphs.push(Subgraph {
        id: Some("parent".to_string()),
        label: "Parent".to_string(),
        nodes: vec![
            "A".to_string(),
            "B".to_string(),
            "C".to_string(),
            "D".to_string(),
        ],
        direction: None,
        icon: None,
    });
    graph.subgraphs.push(Subgraph {
        id: Some("__region_1".to_string()),
        label: "".to_string(),
        nodes: vec!["A".to_string(), "B".to_string()],
        direction: None,
        icon: None,
    });
    graph.subgraphs.push(Subgraph {
        id: Some("__region_2".to_string()),
        label: "".to_string(),
        nodes: vec!["C".to_string(), "D".to_string()],
        direction: None,
        icon: None,
    });
    let mut config = LayoutConfig::default();
    config.rank_spacing = 40.0;

    apply_orthogonal_region_bands(&graph, &mut nodes, &config);

    let region1_max_x = ["A", "B"]
        .iter()
        .filter_map(|id| nodes.get(*id))
        .map(|node| node.x + node.width)
        .fold(f32::MIN, f32::max);
    let region2_min_x = ["C", "D"]
        .iter()
        .filter_map(|id| nodes.get(*id))
        .map(|node| node.x)
        .fold(f32::MAX, f32::min);

    assert!(
        region2_min_x >= region1_max_x + config.rank_spacing * 0.6 - 1.0,
        "region bands should separate sibling regions along the main axis"
    );
}

#[test]
fn apply_subgraph_direction_overrides_honors_explicit_lr_direction() {
    let mut graph = Graph::new();
    graph.kind = crate::ir::DiagramKind::Flowchart;
    graph.direction = Direction::TopDown;
    let mut nodes = BTreeMap::new();
    add_node(&mut graph, &mut nodes, "A", 0.0, 0.0, 60.0, 36.0);
    add_node(&mut graph, &mut nodes, "B", 0.0, 80.0, 60.0, 36.0);
    add_node(&mut graph, &mut nodes, "C", 0.0, 160.0, 60.0, 36.0);
    graph.edges.push(edge("A", "B"));
    graph.edges.push(edge("B", "C"));
    graph.subgraphs.push(Subgraph {
        id: Some("sg".to_string()),
        label: "Loop".to_string(),
        nodes: vec!["A".to_string(), "B".to_string(), "C".to_string()],
        direction: Some(Direction::LeftRight),
        icon: None,
    });

    apply_subgraph_direction_overrides(
        &graph,
        &mut nodes,
        &LayoutConfig::default(),
        &HashSet::new(),
    );

    let a = nodes.get("A").unwrap();
    let b = nodes.get("B").unwrap();
    let c = nodes.get("C").unwrap();
    assert!(a.x < b.x && b.x < c.x);
    assert!((a.y - b.y).abs() < 1.0);
    assert!((b.y - c.y).abs() < 1.0);
}
