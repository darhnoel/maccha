use std::collections::{BTreeMap, HashMap, HashSet};

use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::theme::Theme;

use crate::layout::routing::is_horizontal;
use crate::layout::{
    MIN_NODE_SPACING_FLOOR, NodeLayout, build_subgraph_layouts, top_level_subgraph_indices,
};

mod alignment;
mod gaps;

pub(in crate::layout) use gaps::{enforce_top_level_subgraph_gap, separate_sibling_subgraphs};

use alignment::{
    align_disconnected_components, align_disconnected_top_level_subgraphs,
    align_single_entry_top_level_subgraphs,
};

fn is_region_subgraph(sub: &crate::ir::Subgraph) -> bool {
    sub.label.trim().is_empty()
        && sub
            .id
            .as_deref()
            .map(|id| id.starts_with("__region_"))
            .unwrap_or(false)
}

pub(in crate::layout) fn apply_flowchart_node_layout_cleanup(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    theme: &Theme,
    config: &LayoutConfig,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart {
        return;
    }

    compress_linear_subgraphs(graph, nodes, config);

    if graph.subgraphs.is_empty() {
        align_disconnected_components(graph, nodes, config);
        return;
    }

    enforce_top_level_subgraph_gap(graph, nodes, theme, config);
    separate_sibling_subgraphs(graph, nodes, theme, config);
    align_single_entry_top_level_subgraphs(graph, nodes, config);
    align_disconnected_top_level_subgraphs(graph, nodes);
    evict_non_member_nodes_from_subgraphs(graph, nodes, theme, config);
    debug_assert_flowchart_node_layout_invariants(graph, nodes);
}

/// Push nodes that belong to no subgraph (or to a different subgraph chain)
/// out of subgraph boxes they visually landed in. A non-member node rendered
/// inside a subgraph box misstates containment semantics, which is worse than
/// slightly longer edges.
pub(in crate::layout) fn evict_non_member_nodes_from_subgraphs(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    theme: &Theme,
    config: &LayoutConfig,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart || graph.subgraphs.is_empty() {
        return;
    }

    let horizontal = is_horizontal(graph.direction);
    let clearance = (config.node_spacing * 0.5).max(MIN_NODE_SPACING_FLOOR);

    // Materialize subgraph rects exactly the way rendering will (including
    // nested-child expansion), so eviction sees the true boxes.
    let compute_rects = |nodes: &BTreeMap<String, NodeLayout>| -> Vec<[f32; 4]> {
        build_subgraph_layouts(graph, nodes, theme, config)
            .into_iter()
            .filter(|sub| sub.width > 0.0 && sub.height > 0.0)
            .map(|sub| [sub.x, sub.y, sub.x + sub.width, sub.y + sub.height])
            .collect()
    };

    // Only move nodes that are members of no subgraph: nodes in *other*
    // subgraphs are handled by the sibling-separation pass, and moving them
    // here would tear their own box apart.
    let mut all_members: HashSet<&str> = HashSet::new();
    for sub in &graph.subgraphs {
        for node_id in &sub.nodes {
            all_members.insert(node_id.as_str());
        }
    }
    let free_ids: Vec<String> = nodes
        .values()
        .filter(|node| !node.hidden && node.anchor_subgraph.is_none())
        .filter(|node| !all_members.contains(node.id.as_str()))
        .map(|node| node.id.clone())
        .collect();
    if free_ids.is_empty() {
        return;
    }

    for _ in 0..4 {
        let rects = compute_rects(nodes);
        let mut moved = false;
        for id in &free_ids {
            let Some(node) = nodes.get(id) else {
                continue;
            };
            let nx1 = node.x;
            let ny1 = node.y;
            let nx2 = node.x + node.width;
            let ny2 = node.y + node.height;
            let overlaps_any = |x1: f32, y1: f32, x2: f32, y2: f32| -> usize {
                rects
                    .iter()
                    .filter(|[rx1, ry1, rx2, ry2]| {
                        x2.min(*rx2) - x1.max(*rx1) > 0.0 && y2.min(*ry2) - y1.max(*ry1) > 0.0
                    })
                    .count()
            };
            if overlaps_any(nx1, ny1, nx2, ny2) == 0 {
                continue;
            }
            // Candidate pushes: escape each overlapped rect on all four
            // sides, then pick the candidate that clears the most boxes with
            // the least displacement (cross-axis moves preferred slightly).
            let mut best: Option<(usize, f32, f32, f32)> = None;
            for [rx1, ry1, rx2, ry2] in &rects {
                let overlap_x = nx2.min(*rx2) - nx1.max(*rx1);
                let overlap_y = ny2.min(*ry2) - ny1.max(*ry1);
                if overlap_x <= 0.0 || overlap_y <= 0.0 {
                    continue;
                }
                let candidates = [
                    (-(nx2 - rx1 + clearance), 0.0),
                    (rx2 - nx1 + clearance, 0.0),
                    (0.0, -(ny2 - ry1 + clearance)),
                    (0.0, ry2 - ny1 + clearance),
                ];
                for (dx, dy) in candidates {
                    let remaining = overlaps_any(nx1 + dx, ny1 + dy, nx2 + dx, ny2 + dy);
                    let displacement = dx.abs() + dy.abs();
                    // Cross-axis moves keep rank ordering intact; give
                    // main-axis moves a mild penalty rather than a veto.
                    let main_axis_move = if horizontal { dx != 0.0 } else { dy != 0.0 };
                    let score = displacement * if main_axis_move { 1.25 } else { 1.0 };
                    let better = match &best {
                        None => true,
                        Some((best_remaining, best_score, _, _)) => {
                            remaining < *best_remaining
                                || (remaining == *best_remaining && score < *best_score)
                        }
                    };
                    if better {
                        best = Some((remaining, score, dx, dy));
                    }
                }
            }
            if let Some((_, _, dx, dy)) = best
                && let Some(node) = nodes.get_mut(id)
            {
                node.x += dx;
                node.y += dy;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

pub(in crate::layout) fn debug_assert_flowchart_node_layout_invariants(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart {
        return;
    }

    for node in nodes.values() {
        debug_assert!(
            node.x.is_finite(),
            "flowchart node {} has non-finite x",
            node.id
        );
        debug_assert!(
            node.y.is_finite(),
            "flowchart node {} has non-finite y",
            node.id
        );
        debug_assert!(
            node.width.is_finite(),
            "flowchart node {} has non-finite width",
            node.id
        );
        debug_assert!(
            node.height.is_finite(),
            "flowchart node {} has non-finite height",
            node.id
        );
    }

    if graph.subgraphs.len() < 2 {
        return;
    }

    let mut seen = HashSet::new();
    for idx in top_level_subgraph_indices(graph) {
        for node_id in &graph.subgraphs[idx].nodes {
            if !seen.insert(node_id.as_str()) {
                return;
            }
        }
    }

    #[derive(Clone, Copy)]
    struct Bounds<'a> {
        label: &'a str,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
    }

    let mut bounds = Vec::new();
    for idx in top_level_subgraph_indices(graph) {
        let sub = &graph.subgraphs[idx];
        if is_region_subgraph(sub) {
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
        if min_x == f32::MAX {
            continue;
        }
        bounds.push(Bounds {
            label: sub.label.as_str(),
            min_x,
            min_y,
            max_x,
            max_y,
        });
    }

    for (idx, left) in bounds.iter().enumerate() {
        for right in bounds.iter().skip(idx + 1) {
            let overlaps_x = left.min_x < right.max_x && right.min_x < left.max_x;
            let overlaps_y = left.min_y < right.max_y && right.min_y < left.max_y;
            debug_assert!(
                !(overlaps_x && overlaps_y),
                "top-level flowchart subgraphs overlap after node cleanup: {} vs {}",
                left.label,
                right.label
            );
        }
    }
}

pub(in crate::layout) fn compress_linear_subgraphs(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) {
    if graph.kind != crate::ir::DiagramKind::Flowchart || graph.subgraphs.is_empty() {
        return;
    }
    let gap = config.flowchart.auto_spacing.min_spacing;
    let horizontal = is_horizontal(graph.direction);

    for sub in &graph.subgraphs {
        if sub.nodes.len() < 3 {
            continue;
        }
        let sub_set: HashSet<&str> = sub.nodes.iter().map(|id| id.as_str()).collect();
        let mut in_deg: HashMap<String, usize> = HashMap::new();
        let mut out_deg: HashMap<String, usize> = HashMap::new();
        let mut next_map: HashMap<String, String> = HashMap::new();
        let mut edges_in_sub = 0usize;

        for node_id in &sub.nodes {
            in_deg.insert(node_id.clone(), 0);
            out_deg.insert(node_id.clone(), 0);
        }

        for edge in &graph.edges {
            if !sub_set.contains(edge.from.as_str()) || !sub_set.contains(edge.to.as_str()) {
                continue;
            }
            edges_in_sub += 1;
            let out = out_deg.entry(edge.from.clone()).or_insert(0);
            *out += 1;
            if *out == 1 {
                next_map.insert(edge.from.clone(), edge.to.clone());
            } else {
                next_map.remove(&edge.from);
            }
            let entry = in_deg.entry(edge.to.clone()).or_insert(0);
            *entry += 1;
        }

        if edges_in_sub + 1 != sub.nodes.len() {
            continue;
        }
        if in_deg.values().any(|&d| d > 1) || out_deg.values().any(|&d| d > 1) {
            continue;
        }

        let starts: Vec<&String> = sub
            .nodes
            .iter()
            .filter(|id| *in_deg.get(*id).unwrap_or(&0) == 0)
            .collect();
        if starts.len() != 1 {
            continue;
        }

        let mut order: Vec<String> = Vec::with_capacity(sub.nodes.len());
        let mut visited: HashSet<String> = HashSet::new();
        let mut current = starts[0].clone();
        while visited.insert(current.clone()) {
            order.push(current.clone());
            if let Some(next) = next_map.get(&current) {
                current = next.clone();
            } else {
                break;
            }
        }
        if order.len() != sub.nodes.len() {
            continue;
        }

        let min_main = order
            .iter()
            .filter_map(|id| nodes.get(id))
            .map(|node| if horizontal { node.x } else { node.y })
            .fold(f32::MAX, f32::min);
        let mut cursor = min_main;
        for node_id in order {
            if let Some(node) = nodes.get_mut(&node_id) {
                if horizontal {
                    node.x = cursor;
                    cursor += node.width + gap;
                } else {
                    node.y = cursor;
                    cursor += node.height + gap;
                }
            }
        }
    }
}
