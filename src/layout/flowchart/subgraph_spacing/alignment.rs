use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::config::LayoutConfig;
use crate::ir::Graph;

use super::is_region_subgraph;
use crate::layout::routing::is_horizontal;
use crate::layout::{
    MIN_NODE_SPACING_FLOOR, NodeLayout, subgraph_anchor_id, top_level_subgraph_indices,
};

pub(in crate::layout) fn align_disconnected_top_level_subgraphs(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart || graph.subgraphs.len() < 2 {
        return;
    }

    let top_level = top_level_subgraph_indices(graph);
    if top_level.len() < 2 {
        return;
    }

    let mut seen: HashSet<&str> = HashSet::new();
    let mut union_count = 0usize;
    for &idx in &top_level {
        let sub = &graph.subgraphs[idx];
        for node_id in &sub.nodes {
            if !seen.insert(node_id.as_str()) {
                return;
            }
            union_count += 1;
        }
        if let Some(anchor_id) = subgraph_anchor_id(sub, nodes) {
            if !seen.insert(anchor_id) {
                return;
            }
            union_count += 1;
        }
    }
    if union_count != graph.nodes.len() {
        return;
    }

    let mut node_to_top_level: HashMap<&str, usize> = HashMap::new();
    for &idx in &top_level {
        let sub = &graph.subgraphs[idx];
        for node_id in &sub.nodes {
            node_to_top_level.insert(node_id.as_str(), idx);
        }
        if let Some(anchor_id) = subgraph_anchor_id(sub, nodes) {
            node_to_top_level.insert(anchor_id, idx);
        }
    }
    let has_cross_edges = graph.edges.iter().any(|edge| {
        let from = node_to_top_level.get(edge.from.as_str());
        let to = node_to_top_level.get(edge.to.as_str());
        matches!((from, to), (Some(a), Some(b)) if a != b)
    });
    if has_cross_edges {
        return;
    }

    #[derive(Clone)]
    struct Bounds {
        idx: usize,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
        anchor_id: Option<String>,
    }

    let mut bounds: Vec<Bounds> = Vec::new();
    for &idx in &top_level {
        let sub = &graph.subgraphs[idx];
        if sub.nodes.is_empty() {
            continue;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for node_id in &sub.nodes {
            if let Some(node) = nodes.get(node_id) {
                min_x = min_x.min(node.x);
                min_y = min_y.min(node.y);
                max_x = max_x.max(node.x + node.width);
                max_y = max_y.max(node.y + node.height);
            }
        }
        let anchor_id = subgraph_anchor_id(sub, nodes).map(|id| id.to_string());
        if let Some(anchor) = anchor_id.as_deref().and_then(|id| nodes.get(id)) {
            min_x = min_x.min(anchor.x);
            min_y = min_y.min(anchor.y);
            max_x = max_x.max(anchor.x + anchor.width);
            max_y = max_y.max(anchor.y + anchor.height);
        }
        if min_x == f32::MAX {
            continue;
        }
        bounds.push(Bounds {
            idx,
            min_x,
            min_y,
            max_x,
            max_y,
            anchor_id,
        });
    }

    if bounds.len() < 2 {
        return;
    }

    let horizontal = is_horizontal(graph.direction);
    bounds.sort_by(|a, b| {
        let a_key = if horizontal { a.min_x } else { a.min_y };
        let b_key = if horizontal { b.min_x } else { b.min_y };
        a_key
            .partial_cmp(&b_key)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.idx.cmp(&b.idx))
    });

    let mut prev_max: Option<f32> = None;
    for bound in &bounds {
        let min_main = if horizontal { bound.min_x } else { bound.min_y };
        let max_main = if horizontal { bound.max_x } else { bound.max_y };
        if let Some(prev) = prev_max
            && min_main < prev
        {
            return;
        }
        prev_max = Some(max_main);
    }

    let target_cross = bounds
        .iter()
        .map(|bound| if horizontal { bound.min_y } else { bound.min_x })
        .fold(f32::MAX, f32::min);

    for bound in bounds {
        let current_cross = if horizontal { bound.min_y } else { bound.min_x };
        let delta = target_cross - current_cross;
        if delta.abs() < 0.5 {
            continue;
        }
        let sub = &graph.subgraphs[bound.idx];
        for node_id in &sub.nodes {
            if let Some(node) = nodes.get_mut(node_id) {
                if horizontal {
                    node.y += delta;
                } else {
                    node.x += delta;
                }
            }
        }
        if let Some(anchor_id) = bound.anchor_id.as_deref()
            && let Some(node) = nodes.get_mut(anchor_id)
        {
            if horizontal {
                node.y += delta;
            } else {
                node.x += delta;
            }
        }
    }
}

pub(in crate::layout) fn align_single_entry_top_level_subgraphs(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart || graph.subgraphs.is_empty() {
        return;
    }

    let outer_horizontal = is_horizontal(graph.direction);
    let shift_limit = (config.node_spacing * 0.75).max(10.0);

    for idx in top_level_subgraph_indices(graph) {
        let sub = &graph.subgraphs[idx];
        if sub.nodes.is_empty() || is_region_subgraph(sub) {
            continue;
        }

        let inner_direction = sub.direction.unwrap_or(graph.direction);
        let inner_horizontal = is_horizontal(inner_direction);
        if inner_horizontal == outer_horizontal {
            continue;
        }

        let node_set: HashSet<&str> = sub.nodes.iter().map(String::as_str).collect();
        let external_incoming: Vec<_> = graph
            .edges
            .iter()
            .filter(|edge| {
                !node_set.contains(edge.from.as_str()) && node_set.contains(edge.to.as_str())
            })
            .collect();
        let external_outgoing: Vec<_> = graph
            .edges
            .iter()
            .filter(|edge| {
                node_set.contains(edge.from.as_str()) && !node_set.contains(edge.to.as_str())
            })
            .collect();

        if external_incoming.len() != 1 || !external_outgoing.is_empty() {
            continue;
        }

        let feeder = external_incoming[0];
        let Some(source) = nodes.get(&feeder.from) else {
            continue;
        };
        let Some(target) = nodes.get(&feeder.to) else {
            continue;
        };

        let source_center = if outer_horizontal {
            source.y + source.height * 0.5
        } else {
            source.x + source.width * 0.5
        };
        let target_center = if outer_horizontal {
            target.y + target.height * 0.5
        } else {
            target.x + target.width * 0.5
        };
        let delta = source_center - target_center;
        if delta.abs() < 0.5 || delta.abs() > shift_limit {
            continue;
        }

        let is_edge_member = if inner_horizontal {
            let extreme = sub
                .nodes
                .iter()
                .filter_map(|node_id| nodes.get(node_id))
                .map(|node| node.x)
                .fold(f32::MAX, f32::min);
            (target.x - extreme).abs() <= 1.0
        } else {
            let extreme = sub
                .nodes
                .iter()
                .filter_map(|node_id| nodes.get(node_id))
                .map(|node| node.y)
                .fold(f32::MAX, f32::min);
            (target.y - extreme).abs() <= 1.0
        };
        if !is_edge_member {
            continue;
        }

        for node_id in &sub.nodes {
            if let Some(node) = nodes.get_mut(node_id) {
                if outer_horizontal {
                    node.y += delta;
                } else {
                    node.x += delta;
                }
            }
        }
        if let Some(anchor_id) = subgraph_anchor_id(sub, nodes)
            && let Some(anchor) = nodes.get_mut(anchor_id)
        {
            if outer_horizontal {
                anchor.y += delta;
            } else {
                anchor.x += delta;
            }
        }
    }
}

pub(in crate::layout) fn align_disconnected_components(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart || !graph.subgraphs.is_empty() {
        return;
    }

    let mut visible_nodes: Vec<String> = nodes
        .values()
        .filter(|node| !node.hidden)
        .map(|node| node.id.clone())
        .collect();
    if visible_nodes.len() < 2 {
        return;
    }
    visible_nodes.sort();

    let mut adjacency: HashMap<String, Vec<String>> = HashMap::new();
    for node_id in &visible_nodes {
        adjacency.entry(node_id.clone()).or_default();
    }
    for edge in &graph.edges {
        if !adjacency.contains_key(&edge.from) || !adjacency.contains_key(&edge.to) {
            continue;
        }
        adjacency
            .entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
        adjacency
            .entry(edge.to.clone())
            .or_default()
            .push(edge.from.clone());
    }

    let mut visited: HashSet<String> = HashSet::new();
    let mut components: Vec<Vec<String>> = Vec::new();
    for node_id in &visible_nodes {
        if visited.contains(node_id) {
            continue;
        }
        let mut stack = vec![node_id.clone()];
        let mut component = Vec::new();
        visited.insert(node_id.clone());
        while let Some(current) = stack.pop() {
            component.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if visited.insert(next.clone()) {
                        stack.push(next.clone());
                    }
                }
            }
        }
        if !component.is_empty() {
            components.push(component);
        }
    }

    if components.len() < 2 {
        return;
    }

    #[derive(Clone)]
    struct ComponentBounds {
        nodes: Vec<String>,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
    }

    let mut bounds: Vec<ComponentBounds> = Vec::new();
    for component in components {
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for node_id in &component {
            if let Some(node) = nodes.get(node_id) {
                min_x = min_x.min(node.x);
                min_y = min_y.min(node.y);
                max_x = max_x.max(node.x + node.width);
                max_y = max_y.max(node.y + node.height);
            }
        }
        if min_x == f32::MAX {
            continue;
        }
        bounds.push(ComponentBounds {
            nodes: component,
            min_x,
            min_y,
            max_x,
            max_y,
        });
    }

    if bounds.len() < 2 {
        return;
    }

    let horizontal = is_horizontal(graph.direction);
    bounds.sort_by(|a, b| {
        let a_key = if horizontal { a.min_x } else { a.min_y };
        let b_key = if horizontal { b.min_x } else { b.min_y };
        a_key.partial_cmp(&b_key).unwrap_or(Ordering::Equal)
    });

    let target_cross = bounds
        .iter()
        .map(|bound| if horizontal { bound.min_y } else { bound.min_x })
        .fold(f32::MAX, f32::min);
    let spacing = config.node_spacing.max(MIN_NODE_SPACING_FLOOR);
    let mut cursor = if horizontal {
        bounds
            .iter()
            .map(|bound| bound.min_x)
            .fold(f32::MAX, f32::min)
    } else {
        bounds
            .iter()
            .map(|bound| bound.min_y)
            .fold(f32::MAX, f32::min)
    };

    for bound in bounds {
        let min_main = if horizontal { bound.min_x } else { bound.min_y };
        let max_main = if horizontal { bound.max_x } else { bound.max_y };
        let current_cross = if horizontal { bound.min_y } else { bound.min_x };
        let delta_main = cursor - min_main;
        let delta_cross = target_cross - current_cross;
        for node_id in &bound.nodes {
            if let Some(node) = nodes.get_mut(node_id) {
                if horizontal {
                    node.x += delta_main;
                    node.y += delta_cross;
                } else {
                    node.x += delta_cross;
                    node.y += delta_main;
                }
            }
        }
        cursor += (max_main - min_main).max(1.0) + spacing;
    }
}
