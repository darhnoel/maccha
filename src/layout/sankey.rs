use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::theme::Theme;

use super::text::measure_label;
use position::{SankeyPositions, position_sankey};

mod position;
use super::{
    DiagramData, EdgeLayout, Layout, NodeLayout, SankeyLayout, SankeyLinkLayout, SankeyNodeLayout,
    resolve_node_style,
};

const SANKEY_MIN_WIDTH: f32 = 560.0;
const SANKEY_MAX_WIDTH: f32 = 640.0;
const SANKEY_HEIGHT: f32 = 360.0;
const SANKEY_NODE_WIDTH: f32 = 10.0;
/// The gap between two nodes of a column (mermaid.js: 10, plus 15 when
/// values are shown, as they always are here).
const SANKEY_NODE_GAP: f32 = 24.0;
const SANKEY_PALETTE: [&str; 10] = [
    "#4e79a7", "#f28e2c", "#e15759", "#76b7b2", "#59a14f", "#edc949", "#af7aa1", "#ff9da7",
    "#9c755f", "#bab0ab",
];

#[derive(Debug, Clone)]
struct SankeyEdgeData {
    from_idx: usize,
    to_idx: usize,
    value: f32,
}

/// The flow graph by node index: nodes sorted by declaration order, edges
/// with their parsed values, and per-node edge lists and value totals.
struct SankeyGraph {
    node_ids: Vec<String>,
    node_count: usize,
    node_order_idx: Vec<usize>,
    edges_data: Vec<SankeyEdgeData>,
    incoming: Vec<Vec<usize>>,
    outgoing: Vec<Vec<usize>>,
    in_total: Vec<f32>,
    out_total: Vec<f32>,
}

/// Per-node rank, total and geometry.
struct SankeyNodeGeometry {
    ranks: Vec<usize>,
    totals: Vec<f32>,
    node_x: Vec<f32>,
    node_y: Vec<f32>,
    node_h: Vec<f32>,
}

pub(super) fn compute_sankey_layout(graph: &Graph, theme: &Theme, config: &LayoutConfig) -> Layout {
    let sg = collect_sankey_graph(graph);
    let node_count = sg.node_count;

    let (component_of, components) = condense_components(&sg);
    let ranks = rank_nodes_by_component(&sg, &component_of, &components);

    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    let num_ranks = max_rank + 1;
    let sankey_width = (SANKEY_MIN_WIDTH + num_ranks.saturating_sub(2) as f32 * 25.0)
        .clamp(SANKEY_MIN_WIDTH, SANKEY_MAX_WIDTH);
    let gap_x = if num_ranks > 1 {
        ((sankey_width - SANKEY_NODE_WIDTH * num_ranks as f32) / (num_ranks - 1) as f32).max(0.0)
    } else {
        0.0
    };

    let totals: Vec<f32> = (0..node_count)
        .map(|idx| {
            let total = sg.in_total[idx].max(sg.out_total[idx]);
            if total > 0.0 { total } else { 1.0 }
        })
        .collect();
    let node_x: Vec<f32> = ranks
        .iter()
        .map(|&rank| rank as f32 * (SANKEY_NODE_WIDTH + gap_x))
        .collect();
    let columns = columns_by_rank(&sg, &ranks, num_ranks);
    let positions = position_sankey(
        &sg,
        &ranks,
        &totals,
        &columns,
        SANKEY_HEIGHT,
        SANKEY_NODE_GAP,
    );
    let geom = SankeyNodeGeometry {
        ranks,
        totals,
        node_x,
        node_y: positions.node_y.clone(),
        node_h: positions.node_h.clone(),
    };

    let node_colors = sankey_node_colors(graph, &sg);
    let (nodes, sankey_nodes) = build_sankey_nodes(graph, theme, config, &sg, &geom, &node_colors);
    let (edges, sankey_links) = build_sankey_links(&sg, &geom, &positions, &node_colors);

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes,
        edges,
        subgraphs: Vec::new(),
        width: sankey_width,
        height: SANKEY_HEIGHT,
        diagram: DiagramData::Sankey(SankeyLayout {
            width: sankey_width,
            height: SANKEY_HEIGHT,
            node_width: SANKEY_NODE_WIDTH,
            nodes: sankey_nodes,
            links: sankey_links,
        }),
    }
}

/// Index the nodes in declaration order and collect every edge between two
/// known nodes with its value (the edge label parsed as a number, default 1).
fn collect_sankey_graph(graph: &Graph) -> SankeyGraph {
    let mut node_ids: Vec<String> = graph.nodes.keys().cloned().collect();
    node_ids.sort_by(|a, b| {
        let order_a = graph.node_order.get(a).copied().unwrap_or(usize::MAX);
        let order_b = graph.node_order.get(b).copied().unwrap_or(usize::MAX);
        order_a.cmp(&order_b).then_with(|| a.cmp(b))
    });

    let node_count = node_ids.len();
    let mut id_to_idx: HashMap<String, usize> = HashMap::new();
    for (idx, id) in node_ids.iter().enumerate() {
        id_to_idx.insert(id.clone(), idx);
    }

    let node_order_idx: Vec<usize> = node_ids
        .iter()
        .map(|id| graph.node_order.get(id).copied().unwrap_or(usize::MAX))
        .collect();

    let mut edges_data: Vec<SankeyEdgeData> = Vec::new();
    let mut incoming: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    let mut in_total: Vec<f32> = vec![0.0; node_count];
    let mut out_total: Vec<f32> = vec![0.0; node_count];

    for edge in &graph.edges {
        let Some(&from_idx) = id_to_idx.get(&edge.from) else {
            continue;
        };
        let Some(&to_idx) = id_to_idx.get(&edge.to) else {
            continue;
        };
        let raw_value = edge
            .label
            .as_deref()
            .and_then(|text| text.parse::<f32>().ok())
            .unwrap_or(1.0);
        let value = if raw_value.is_finite() {
            raw_value.max(0.0)
        } else {
            0.0
        };
        let edge_idx = edges_data.len();
        edges_data.push(SankeyEdgeData {
            from_idx,
            to_idx,
            value,
        });
        outgoing[from_idx].push(edge_idx);
        incoming[to_idx].push(edge_idx);
        out_total[from_idx] += value;
        in_total[to_idx] += value;
    }

    SankeyGraph {
        node_ids,
        node_count,
        node_order_idx,
        edges_data,
        incoming,
        outgoing,
        in_total,
        out_total,
    }
}

// Condense strongly connected components into a DAG. Component ranks use
// longest paths, just like ordinary acyclic Sankey ranking. A component
// occupies one column per member so cycles remain visible without making
// unrelated or disconnected nodes consume columns.
fn visit(
    node: usize,
    outgoing: &[Vec<usize>],
    edges: &[SankeyEdgeData],
    seen: &mut [bool],
    finish: &mut Vec<usize>,
) {
    if seen[node] {
        return;
    }
    seen[node] = true;
    for &edge_idx in &outgoing[node] {
        visit(edges[edge_idx].to_idx, outgoing, edges, seen, finish);
    }
    finish.push(node);
}

fn assign_component(
    node: usize,
    incoming: &[Vec<usize>],
    edges: &[SankeyEdgeData],
    component: usize,
    component_of: &mut [usize],
    members: &mut Vec<usize>,
) {
    if component_of[node] != usize::MAX {
        return;
    }
    component_of[node] = component;
    members.push(node);
    for &edge_idx in &incoming[node] {
        assign_component(
            edges[edge_idx].from_idx,
            incoming,
            edges,
            component,
            component_of,
            members,
        );
    }
}

/// The strongly connected components (Kosaraju): each node's component and
/// each component's members in declaration order.
fn condense_components(sg: &SankeyGraph) -> (Vec<usize>, Vec<Vec<usize>>) {
    let node_count = sg.node_count;
    let mut seen = vec![false; node_count];
    let mut finish = Vec::with_capacity(node_count);
    for node in 0..node_count {
        visit(node, &sg.outgoing, &sg.edges_data, &mut seen, &mut finish);
    }

    let mut component_of = vec![usize::MAX; node_count];
    let mut components: Vec<Vec<usize>> = Vec::new();
    for &node in finish.iter().rev() {
        if component_of[node] != usize::MAX {
            continue;
        }
        let component = components.len();
        let mut members = Vec::new();
        assign_component(
            node,
            &sg.incoming,
            &sg.edges_data,
            component,
            &mut component_of,
            &mut members,
        );
        members.sort_by(|a, b| {
            sg.node_order_idx[*a]
                .cmp(&sg.node_order_idx[*b])
                .then_with(|| sg.node_ids[*a].cmp(&sg.node_ids[*b]))
        });
        components.push(members);
    }
    (component_of, components)
}

/// Each node's rank: its component's longest-path rank on the condensed DAG
/// plus the node's offset within its component.
fn rank_nodes_by_component(
    sg: &SankeyGraph,
    component_of: &[usize],
    components: &[Vec<usize>],
) -> Vec<usize> {
    let component_count = components.len();
    let mut component_outgoing = vec![BTreeSet::new(); component_count];
    let mut component_indegree = vec![0usize; component_count];
    for edge in &sg.edges_data {
        let from = component_of[edge.from_idx];
        let to = component_of[edge.to_idx];
        if from != to && component_outgoing[from].insert(to) {
            component_indegree[to] += 1;
        }
    }

    let component_key = |component: usize| components[component][0];
    let mut ready = BTreeSet::new();
    for (component, &degree) in component_indegree.iter().enumerate() {
        if degree == 0 {
            ready.insert((component_key(component), component));
        }
    }
    let mut component_rank = vec![0usize; component_count];
    while let Some(&(key, component)) = ready.iter().next() {
        ready.remove(&(key, component));
        let next_rank = component_rank[component] + components[component].len();
        for &target in &component_outgoing[component] {
            component_rank[target] = component_rank[target].max(next_rank);
            component_indegree[target] -= 1;
            if component_indegree[target] == 0 {
                ready.insert((component_key(target), target));
            }
        }
    }

    let mut ranks = vec![0usize; sg.node_count];
    for (component, members) in components.iter().enumerate() {
        for (offset, &node) in members.iter().enumerate() {
            ranks[node] = component_rank[component] + offset;
        }
    }
    ranks
}

/// The nodes of each rank, in declaration order.
fn columns_by_rank(sg: &SankeyGraph, ranks: &[usize], num_ranks: usize) -> Vec<Vec<usize>> {
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); num_ranks];
    for idx in 0..sg.node_count {
        columns[ranks[idx]].push(idx);
    }
    for column in &mut columns {
        column.sort_by(|a, b| {
            sg.node_order_idx[*a]
                .cmp(&sg.node_order_idx[*b])
                .then_with(|| sg.node_ids[*a].cmp(&sg.node_ids[*b]))
        });
    }
    columns
}

/// Each node's colour (its fill, else the palette's) and resolved style.
fn sankey_node_colors(graph: &Graph, sg: &SankeyGraph) -> Vec<(String, crate::ir::NodeStyle)> {
    let mut node_colors = Vec::with_capacity(sg.node_count);
    for idx in 0..sg.node_count {
        let default_color = SANKEY_PALETTE[idx % SANKEY_PALETTE.len()].to_string();
        let mut style = resolve_node_style(sg.node_ids[idx].as_str(), graph);
        let color = style.fill.clone().unwrap_or(default_color);
        if style.fill.is_none() {
            style.fill = Some(color.clone());
        }
        if style.stroke.is_none() {
            style.stroke = Some("none".to_string());
        }
        if style.stroke_width.is_none() {
            style.stroke_width = Some(0.0);
        }
        node_colors.push((color, style));
    }
    node_colors
}

/// The node layouts and their Sankey node records.
fn build_sankey_nodes(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
    sg: &SankeyGraph,
    geom: &SankeyNodeGeometry,
    node_colors: &[(String, crate::ir::NodeStyle)],
) -> (BTreeMap<String, NodeLayout>, Vec<SankeyNodeLayout>) {
    let mut nodes = BTreeMap::new();
    let mut sankey_nodes = Vec::with_capacity(sg.node_count);
    for idx in 0..sg.node_count {
        let id = sg.node_ids[idx].clone();
        let label = graph
            .nodes
            .get(&id)
            .map(|node| node.label.clone())
            .unwrap_or_else(|| id.clone());
        let (color, style) = &node_colors[idx];
        let label_block = measure_label(&label, theme, config);
        nodes.insert(
            id.clone(),
            NodeLayout {
                id: id.clone(),
                x: geom.node_x[idx],
                y: geom.node_y[idx],
                width: SANKEY_NODE_WIDTH,
                height: geom.node_h[idx],
                label: label_block,
                shape: crate::ir::NodeShape::Rectangle,
                style: style.clone(),
                link: graph.node_links.get(&id).cloned(),
                anchor_subgraph: None,
                hidden: false,
                icon: None,
            },
        );
        sankey_nodes.push(SankeyNodeLayout {
            id: id.clone(),
            label,
            total: geom.totals[idx],
            rank: geom.ranks[idx],
            x: geom.node_x[idx],
            y: geom.node_y[idx],
            width: SANKEY_NODE_WIDTH,
            height: geom.node_h[idx],
            color: color.clone(),
        });
    }
    (nodes, sankey_nodes)
}

/// The edge layouts and Sankey link records of every link with a positive
/// thickness.
fn build_sankey_links(
    sg: &SankeyGraph,
    geom: &SankeyNodeGeometry,
    positions: &SankeyPositions,
    node_colors: &[(String, crate::ir::NodeStyle)],
) -> (Vec<EdgeLayout>, Vec<SankeyLinkLayout>) {
    let node_x = &geom.node_x;
    let mut edges = Vec::with_capacity(sg.edges_data.len());
    let mut sankey_links = Vec::with_capacity(sg.edges_data.len());
    for (edge_idx, edge) in sg.edges_data.iter().enumerate() {
        let from_id = sg.node_ids[edge.from_idx].clone();
        let to_id = sg.node_ids[edge.to_idx].clone();
        let thickness = positions.link_width[edge_idx];
        if thickness <= 0.0 {
            continue;
        }
        let start_x = node_x[edge.from_idx] + SANKEY_NODE_WIDTH;
        let end_x = node_x[edge.to_idx];
        let start_y = positions.link_start_y[edge_idx];
        let end_y = positions.link_end_y[edge_idx];
        let (color_start, _) = &node_colors[edge.from_idx];
        let (color_end, _) = &node_colors[edge.to_idx];
        let gradient_id = format!("sankey-grad-{edge_idx}");

        edges.push(EdgeLayout {
            from: from_id.clone(),
            to: to_id.clone(),
            label: None,
            start_label: None,
            end_label: None,
            label_anchor: None,
            start_label_anchor: None,
            end_label_anchor: None,
            points: vec![(start_x, start_y), (end_x, end_y)],
            directed: false,
            arrow_start: false,
            arrow_end: false,
            arrow_start_kind: None,
            arrow_end_kind: None,
            start_decoration: None,
            end_decoration: None,
            style: crate::ir::EdgeStyle::Solid,
            override_style: crate::ir::EdgeStyleOverride {
                stroke: Some(color_start.clone()),
                stroke_width: Some(thickness),
                dasharray: None,
                label_color: None,
            },
        });
        sankey_links.push(SankeyLinkLayout {
            index: edge_idx,
            source: from_id,
            target: to_id,
            value: edge.value,
            thickness,
            start: (start_x, start_y),
            end: (end_x, end_y),
            color_start: color_start.clone(),
            color_end: color_end.clone(),
            gradient_id,
        });
    }
    (edges, sankey_links)
}
