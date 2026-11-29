use crate::ir::{Direction, Graph};
use crate::layout::geometry::EdgeSide;
use crate::layout::routing::is_horizontal;
use crate::layout::types::{NodeLayout, SubgraphLayout};
use std::collections::{BTreeMap, HashMap, HashSet};

fn subgraph_is_anchorable(
    sub: &crate::ir::Subgraph,
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
) -> bool {
    if sub.nodes.is_empty() {
        return false;
    }
    let anchor_id = subgraph_anchor_id(sub, nodes);
    let set: HashSet<&str> = sub.nodes.iter().map(|id| id.as_str()).collect();
    for edge in &graph.edges {
        if let Some(anchor) = anchor_id
            && (edge.from == anchor || edge.to == anchor)
        {
            return false;
        }
        let from_in = set.contains(edge.from.as_str());
        let to_in = set.contains(edge.to.as_str());
        if from_in ^ to_in {
            return false;
        }
    }
    true
}

pub(super) fn subgraph_should_anchor(
    sub: &crate::ir::Subgraph,
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
) -> bool {
    if sub.nodes.is_empty() {
        return false;
    }
    if graph.kind == crate::ir::DiagramKind::Flowchart
        || graph.kind == crate::ir::DiagramKind::State
    {
        return subgraph_anchor_id(sub, nodes).is_some();
    }
    subgraph_is_anchorable(sub, graph, nodes)
}

pub(in crate::layout) fn subgraph_anchor_id<'a>(
    sub: &'a crate::ir::Subgraph,
    nodes: &BTreeMap<String, NodeLayout>,
) -> Option<&'a str> {
    if let Some(id) = sub.id.as_deref()
        && nodes.contains_key(id)
        && !sub.nodes.iter().any(|node_id| node_id == id)
    {
        return Some(id);
    }
    let label = sub.label.as_str();
    if nodes.contains_key(label) && !sub.nodes.iter().any(|node_id| node_id == label) {
        return Some(label);
    }
    None
}

pub(in crate::layout) fn mark_subgraph_anchor_nodes_hidden(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
) -> HashSet<String> {
    let mut anchor_ids = HashSet::new();
    for sub in &graph.subgraphs {
        let Some(anchor_id) = subgraph_anchor_id(sub, nodes) else {
            continue;
        };
        anchor_ids.insert(anchor_id.to_string());
        if let Some(node) = nodes.get_mut(anchor_id) {
            node.hidden = true;
        }
    }
    anchor_ids
}

pub(in crate::layout) fn pick_subgraph_anchor_child(
    sub: &crate::ir::Subgraph,
    graph: &Graph,
    anchor_ids: &HashSet<String>,
) -> Option<String> {
    let mut candidates: Vec<&String> = sub
        .nodes
        .iter()
        .filter(|id| !anchor_ids.contains(*id))
        .collect();
    if candidates.is_empty() {
        candidates = sub.nodes.iter().collect();
    }
    candidates.sort_by_key(|id| graph.node_order.get(*id).copied().unwrap_or(usize::MAX));
    candidates.first().map(|id| (*id).clone())
}

pub(in crate::layout) fn apply_subgraph_anchors(
    graph: &Graph,
    subgraphs: &[SubgraphLayout],
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    if subgraphs.is_empty() {
        return;
    }

    let mut label_to_index: HashMap<&str, usize> = HashMap::new();
    for (idx, sub) in subgraphs.iter().enumerate() {
        label_to_index.insert(sub.label.as_str(), idx);
    }

    for sub in &graph.subgraphs {
        let Some(&layout_idx) = label_to_index.get(sub.label.as_str()) else {
            continue;
        };
        let layout = &subgraphs[layout_idx];
        let mut anchor_ids: HashSet<&str> = HashSet::new();
        if let Some(id) = &sub.id {
            anchor_ids.insert(id.as_str());
        }
        anchor_ids.insert(sub.label.as_str());

        for anchor_id in anchor_ids {
            if sub.nodes.iter().any(|node_id| node_id == anchor_id) {
                continue;
            }
            let Some(node) = nodes.get_mut(anchor_id) else {
                continue;
            };
            node.anchor_subgraph = Some(layout_idx);
            let size = 2.0;
            node.width = size;
            node.height = size;
            node.x = layout.x + layout.width / 2.0 - size / 2.0;
            node.y = layout.y + layout.height / 2.0 - size / 2.0;
        }
    }
}

pub(super) fn anchor_layout_for_edge(
    anchor: &NodeLayout,
    subgraph: &SubgraphLayout,
    direction: Direction,
    is_from: bool,
) -> NodeLayout {
    let size = 2.0;
    let mut node = anchor.clone();
    node.width = size;
    node.height = size;

    if is_horizontal(direction) {
        let x = if is_from {
            subgraph.x + subgraph.width - size
        } else {
            subgraph.x
        };
        let y = subgraph.y + subgraph.height / 2.0 - size / 2.0;
        node.x = x;
        node.y = y;
    } else {
        let x = subgraph.x + subgraph.width / 2.0 - size / 2.0;
        let y = if is_from {
            subgraph.y + subgraph.height - size
        } else {
            subgraph.y
        };
        node.x = x;
        node.y = y;
    }

    node
}

pub(in crate::layout) fn anchor_layout_for_edge_towards(
    anchor: &NodeLayout,
    subgraph: &SubgraphLayout,
    remote: &NodeLayout,
    direction: Direction,
    is_from: bool,
) -> NodeLayout {
    let remote_center = (
        remote.x + remote.width * 0.5,
        remote.y + remote.height * 0.5,
    );
    let inside_x = remote_center.0 >= subgraph.x && remote_center.0 <= subgraph.x + subgraph.width;
    let inside_y = remote_center.1 >= subgraph.y && remote_center.1 <= subgraph.y + subgraph.height;
    if inside_x && inside_y {
        return anchor_layout_for_edge(anchor, subgraph, direction, is_from);
    }

    let size = 2.0;
    let min_x = subgraph.x;
    let max_x = subgraph.x + subgraph.width;
    let min_y = subgraph.y;
    let max_y = subgraph.y + subgraph.height;
    let pad = (subgraph.width.min(subgraph.height) * 0.08).clamp(0.0, 18.0);
    let clamp_x = |x: f32| x.clamp(min_x + pad, max_x - pad);
    let clamp_y = |y: f32| y.clamp(min_y + pad, max_y - pad);
    let preferred_side = match (is_horizontal(direction), is_from) {
        (true, true) => EdgeSide::Right,
        (true, false) => EdgeSide::Left,
        (false, true) => EdgeSide::Bottom,
        (false, false) => EdgeSide::Top,
    };

    let candidates = [
        (EdgeSide::Left, (min_x, clamp_y(remote_center.1))),
        (EdgeSide::Right, (max_x, clamp_y(remote_center.1))),
        (EdgeSide::Top, (clamp_x(remote_center.0), min_y)),
        (EdgeSide::Bottom, (clamp_x(remote_center.0), max_y)),
    ];
    let mut best = candidates[0];
    let mut best_score = f32::INFINITY;
    for (side, point) in candidates {
        let manhattan = (point.0 - remote_center.0).abs() + (point.1 - remote_center.1).abs();
        let tie_bias = if side == preferred_side { -0.01 } else { 0.0 };
        let score = manhattan + tie_bias;
        if score < best_score {
            best = (side, point);
            best_score = score;
        }
    }

    let mut node = anchor.clone();
    node.width = size;
    node.height = size;
    match best.0 {
        EdgeSide::Left => {
            node.x = min_x;
            node.y = best.1.1 - size * 0.5;
        }
        EdgeSide::Right => {
            node.x = max_x - size;
            node.y = best.1.1 - size * 0.5;
        }
        EdgeSide::Top => {
            node.x = best.1.0 - size * 0.5;
            node.y = min_y;
        }
        EdgeSide::Bottom => {
            node.x = best.1.0 - size * 0.5;
            node.y = max_y - size;
        }
    }
    node
}
