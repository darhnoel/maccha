use super::bands::{apply_orthogonal_region_bands, apply_subgraph_bands};
use super::sizing::align_subgraphs_to_anchor_nodes;
use super::state::apply_state_subgraph_layouts;
use super::{SubgraphAnchorInfo, is_region_subgraph};
use crate::config::LayoutConfig;
use crate::ir::{DiagramKind, Direction, Graph};
use crate::layout::STATE_RANK_SPACING_BOOST;
use crate::layout::ranking::compute_ranks_subset;
use crate::layout::types::NodeLayout;
use std::collections::{BTreeMap, HashMap, HashSet};

pub(in crate::layout) fn apply_subgraph_node_layout_passes(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
    anchored_indices: &HashSet<usize>,
    anchor_info: &HashMap<String, SubgraphAnchorInfo>,
) {
    if graph.subgraphs.is_empty() {
        return;
    }

    if graph.kind != DiagramKind::State {
        apply_subgraph_direction_overrides(graph, nodes, config, anchored_indices);
    }
    if !anchor_info.is_empty() {
        let _ = align_subgraphs_to_anchor_nodes(graph, anchor_info, nodes, config);
    }
    if graph.kind == DiagramKind::State && !anchor_info.is_empty() {
        apply_state_subgraph_layouts(graph, nodes, config, anchored_indices);
    }

    apply_orthogonal_region_bands(graph, nodes, config);

    // Flowcharts have their own dedicated subgraph spacing pipeline. Let the
    // flowchart-specific stages own final grouping instead of stacking the
    // generic banding pass on top of them.
    if !matches!(graph.kind, DiagramKind::State | DiagramKind::Flowchart) {
        apply_subgraph_bands(graph, nodes, config);
    }
}

pub(in crate::layout) fn apply_subgraph_direction_overrides(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
    skip_indices: &HashSet<usize>,
) {
    for (idx, sub) in graph.subgraphs.iter().enumerate() {
        if skip_indices.contains(&idx) {
            continue;
        }
        if is_region_subgraph(sub) {
            continue;
        }
        let direction = match sub.direction {
            Some(direction) => direction,
            None => {
                if graph.kind != crate::ir::DiagramKind::Flowchart {
                    continue;
                }
                subgraph_layout_direction(graph, sub)
            }
        };
        if sub.nodes.is_empty() || direction == graph.direction {
            continue;
        }

        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        for node_id in &sub.nodes {
            if let Some(node) = nodes.get(node_id) {
                min_x = min_x.min(node.x);
                min_y = min_y.min(node.y);
            }
        }
        if min_x == f32::MAX {
            continue;
        }

        let mut temp_nodes: BTreeMap<String, NodeLayout> = BTreeMap::new();
        for node_id in &sub.nodes {
            if let Some(node) = nodes.get(node_id) {
                let mut clone = node.clone();
                clone.x = 0.0;
                clone.y = 0.0;
                temp_nodes.insert(node_id.clone(), clone);
            }
        }
        let local_config = subgraph_layout_config(graph, false, config);
        let ranks = compute_ranks_subset(&sub.nodes, &graph.edges, &graph.node_order);
        crate::layout::assign_positions(
            &sub.nodes,
            &ranks,
            direction,
            &local_config,
            &mut temp_nodes,
            0.0,
            0.0,
        );
        let mut temp_min_x = f32::MAX;
        let mut temp_min_y = f32::MAX;
        for node_id in &sub.nodes {
            if let Some(node) = temp_nodes.get(node_id) {
                temp_min_x = temp_min_x.min(node.x);
                temp_min_y = temp_min_y.min(node.y);
            }
        }
        if temp_min_x == f32::MAX {
            continue;
        }
        for node_id in &sub.nodes {
            if let (Some(target), Some(source)) = (nodes.get_mut(node_id), temp_nodes.get(node_id))
            {
                target.x = source.x - temp_min_x + min_x;
                target.y = source.y - temp_min_y + min_y;
            }
        }

        if matches!(direction, Direction::RightLeft | Direction::BottomTop) {
            mirror_subgraph_nodes(&sub.nodes, nodes, direction);
        }
    }
}

pub(super) fn subgraph_layout_direction(graph: &Graph, sub: &crate::ir::Subgraph) -> Direction {
    if graph.kind == crate::ir::DiagramKind::State {
        return graph.direction;
    }
    sub.direction.unwrap_or(graph.direction)
}

pub(super) fn subgraph_layout_config(
    graph: &Graph,
    anchorable: bool,
    config: &LayoutConfig,
) -> LayoutConfig {
    let mut local = config.clone();
    if graph.kind == crate::ir::DiagramKind::Flowchart && anchorable {
        local.rank_spacing = config.rank_spacing + STATE_RANK_SPACING_BOOST;
    }
    local
}

pub(super) fn mirror_subgraph_nodes(
    node_ids: &[String],
    nodes: &mut BTreeMap<String, NodeLayout>,
    direction: Direction,
) {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;

    for node_id in node_ids {
        if let Some(node) = nodes.get(node_id) {
            min_x = min_x.min(node.x);
            min_y = min_y.min(node.y);
            max_x = max_x.max(node.x + node.width);
            max_y = max_y.max(node.y + node.height);
        }
    }

    if min_x == f32::MAX {
        return;
    }

    if matches!(direction, Direction::RightLeft) {
        for node_id in node_ids {
            if let Some(node) = nodes.get_mut(node_id) {
                node.x = min_x + (max_x - (node.x + node.width));
            }
        }
    }
    if matches!(direction, Direction::BottomTop) {
        for node_id in node_ids {
            if let Some(node) = nodes.get_mut(node_id) {
                node.y = min_y + (max_y - (node.y + node.height));
            }
        }
    }
}
