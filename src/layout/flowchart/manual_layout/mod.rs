use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::config::{FlowchartLayoutEngine, LayoutConfig};
use crate::ir::{DiagramKind, Graph};
use crate::theme::Theme;

use super::super::ranking::{
    compute_ranks_dagre_style, compute_ranks_subset, order_rank_nodes,
    order_rank_nodes_dagre_style, rank_edges_for_manual_layout,
};
use super::super::{NodeLayout, TextBlock, is_horizontal};
use super::analysis::FlowchartRelationshipAnalysis;

const LABEL_RANK_FONT_SCALE: f32 = 0.5;
const LABEL_RANK_MIN_GAP: f32 = 8.0;
const EDGE_AWARE_CENTER_PULL_LIMIT_RATIO: f32 = 0.28;
const EDGE_AWARE_CENTER_PULL_BLEND: f32 = 0.35;
const FLOWCHART_LABEL_MAIN_GAP_PAD_RATIO: f32 = 0.35;
const FLOWCHART_LABEL_MAIN_GAP_MAX_SCALE: f32 = 3.0;

mod centering;

use centering::{
    balance_rank_cross_offsets, bounded_edge_aware_desired_center, build_ordering_edges,
    flowchart_label_main_gap_budgets, median_center, node_cross_spacing_half,
    weighted_median_center,
};

/// Ordered rank buckets produced by [`assign_positions_manual`], exposed so
/// later passes (e.g. the aspect-ratio band fold) can reuse the exact rank
/// structure instead of re-deriving it.
///
/// Buckets are in main-axis order and each bucket is in cross-axis order as
/// established by `order_rank_nodes`. Buckets may contain ordering-dummy ids
/// (`__dummy_*__`) that have no `NodeLayout` entry; consumers must skip ids
/// missing from the node map.
#[derive(Debug, Default)]
pub(in crate::layout) struct ManualLayoutRanks {
    pub(in crate::layout) rank_nodes: Vec<Vec<String>>,
    pub(in crate::layout) feedback_edges: Vec<(String, String)>,
}

pub(in crate::layout) fn assign_positions_manual(
    graph: &Graph,
    layout_node_ids: &[String],
    layout_set: &HashSet<String>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
    layout_edges: &[crate::ir::Edge],
    theme: &Theme,
    pre_measured_labels: &[Option<TextBlock>],
    label_dummy_ids: &mut [Option<String>],
) -> ManualLayoutRanks {
    let mut edge_labels_vec: Vec<Option<TextBlock>> = Vec::new();
    let mut original_edge_indices: Vec<usize> = Vec::new();
    let layout_edges: Vec<crate::ir::Edge> = layout_edges
        .iter()
        .enumerate()
        .filter(|(_, edge)| layout_set.contains(&edge.from) && layout_set.contains(&edge.to))
        .map(|(i, edge)| {
            edge_labels_vec.push(pre_measured_labels.get(i).cloned().unwrap_or(None));
            original_edge_indices.push(i);
            edge.clone()
        })
        .collect();
    let edge_labels = edge_labels_vec;
    let rank_edges = rank_edges_for_manual_layout(graph, layout_node_ids, &layout_edges);
    let (mut ranks, mut engine_feedback_edges) = match config.flowchart.engine {
        FlowchartLayoutEngine::Current => (
            compute_ranks_subset(layout_node_ids, &rank_edges, &graph.node_order),
            Vec::new(),
        ),
        FlowchartLayoutEngine::Dagre | FlowchartLayoutEngine::Auto => {
            compute_ranks_dagre_style(layout_node_ids, &rank_edges, &graph.node_order)
        }
    };
    let relationship_analysis = FlowchartRelationshipAnalysis::analyze(
        graph,
        layout_node_ids,
        &layout_edges,
        &edge_labels,
        &ranks,
    );
    if graph.kind == DiagramKind::Class {
        let mut hierarchy_nodes: HashSet<String> = HashSet::new();
        for edge in &layout_edges {
            let has_open_triangle = matches!(
                edge.arrow_start_kind,
                Some(crate::ir::EdgeArrowhead::OpenTriangle)
            ) || matches!(
                edge.arrow_end_kind,
                Some(crate::ir::EdgeArrowhead::OpenTriangle)
            );
            if has_open_triangle {
                hierarchy_nodes.insert(edge.from.clone());
                hierarchy_nodes.insert(edge.to.clone());
            }
        }
        if !hierarchy_nodes.is_empty() {
            let min_hierarchy_rank = hierarchy_nodes
                .iter()
                .filter_map(|id| ranks.get(id).copied())
                .min()
                .unwrap_or(0);
            let mut pending_updates: Vec<(String, usize)> = Vec::new();
            for node_id in layout_node_ids {
                if hierarchy_nodes.contains(node_id) {
                    continue;
                }
                let mut sum = 0.0f32;
                let mut count = 0usize;
                for edge in &layout_edges {
                    if edge.from == *node_id {
                        if let Some(rank) = ranks.get(&edge.to) {
                            sum += *rank as f32;
                            count += 1;
                        }
                    } else if edge.to == *node_id
                        && let Some(rank) = ranks.get(&edge.from)
                    {
                        sum += *rank as f32;
                        count += 1;
                    }
                }
                if count == 0 {
                    continue;
                }
                let avg_neighbor_rank = (sum / count as f32).round().max(0.0) as usize;
                let target_rank = avg_neighbor_rank.max(min_hierarchy_rank + 1);
                let current_rank = ranks.get(node_id).copied().unwrap_or(0);
                if target_rank > current_rank {
                    pending_updates.push((node_id.clone(), target_rank));
                }
            }
            for (node_id, rank) in pending_updates {
                ranks.insert(node_id, rank);
            }
        }
    }
    let mut max_rank = 0usize;
    for rank in ranks.values() {
        max_rank = max_rank.max(*rank);
    }
    let mut rank_nodes: Vec<Vec<String>> = vec![Vec::new(); max_rank + 1];
    for node_id in layout_node_ids {
        let rank = *ranks.get(node_id).unwrap_or(&0);
        if let Some(bucket) = rank_nodes.get_mut(rank) {
            bucket.push(node_id.clone());
        }
    }

    let use_label_dummies = !matches!(
        graph.kind,
        DiagramKind::Flowchart
            | DiagramKind::Class
            | DiagramKind::Er
            | DiagramKind::Requirement
            | DiagramKind::State
    );
    let gaps_needing_label_rank: Vec<usize> = if use_label_dummies {
        let mut gap_set: HashSet<usize> = HashSet::new();
        for (idx, edge) in layout_edges.iter().enumerate() {
            if edge_labels[idx].is_none() {
                continue;
            }
            let from_rank = ranks.get(&edge.from).copied().unwrap_or(0);
            let to_rank = ranks.get(&edge.to).copied().unwrap_or(0);
            let lo = from_rank.min(to_rank);
            let hi = from_rank.max(to_rank);
            if hi > lo {
                let mid_gap = lo + (hi - lo - 1) / 2;
                gap_set.insert(mid_gap);
            }
        }
        let mut v: Vec<usize> = gap_set.into_iter().collect();
        v.sort();
        v
    } else {
        Vec::new()
    };

    let mut rank_shift: Vec<usize> = vec![0; max_rank + 2];
    {
        let mut cumulative = 0;
        for r in 0..=max_rank {
            rank_shift[r] = cumulative;
            if gaps_needing_label_rank.contains(&r) {
                cumulative += 1;
            }
        }
        rank_shift[max_rank + 1] = cumulative;
    }
    let total_new_ranks = if gaps_needing_label_rank.is_empty() {
        0
    } else {
        rank_shift[max_rank + 1]
    };

    if total_new_ranks > 0 {
        let new_max_rank = max_rank + total_new_ranks;
        let mut new_rank_nodes: Vec<Vec<String>> = vec![Vec::new(); new_max_rank + 1];
        for (old_rank, bucket) in rank_nodes.iter().enumerate() {
            let new_rank = old_rank + rank_shift[old_rank];
            new_rank_nodes[new_rank] = bucket.clone();
        }
        rank_nodes = new_rank_nodes;
    }

    let mut label_dummy_ranks: HashSet<usize> = HashSet::new();
    let mut order_map = graph.node_order.clone();
    let mut dummy_counter = 0usize;

    if use_label_dummies {
        for (idx, edge) in layout_edges.iter().enumerate() {
            let Some(label) = &edge_labels[idx] else {
                continue;
            };
            let from_rank = ranks.get(&edge.from).copied().unwrap_or(0);
            let to_rank = ranks.get(&edge.to).copied().unwrap_or(0);
            let lo = from_rank.min(to_rank);
            let hi = from_rank.max(to_rank);
            if hi <= lo {
                continue;
            }
            let mid_gap = lo + (hi - lo - 1) / 2;
            let label_rank = mid_gap + rank_shift[mid_gap] + 1;
            label_dummy_ranks.insert(label_rank);

            let dummy_id = format!("__elabel_{}_{}_{dummy_counter}__", edge.from, edge.to);
            dummy_counter += 1;
            let order_idx = order_map.len();
            order_map.insert(dummy_id.clone(), order_idx);

            let label_main_cap = (theme.font_size * 8.0).max(config.node_spacing * 1.3);
            let (raw_main, raw_cross) = if is_horizontal(graph.direction) {
                (label.width, label.height)
            } else {
                (label.height, label.width)
            };
            let main_dim = if raw_main > 0.0 {
                raw_main.min(label_main_cap)
            } else {
                raw_main
            };
            let cross_dim = raw_cross;

            nodes.insert(
                dummy_id.clone(),
                NodeLayout {
                    id: dummy_id.clone(),
                    x: 0.0,
                    y: 0.0,
                    width: if is_horizontal(graph.direction) {
                        main_dim
                    } else {
                        cross_dim
                    },
                    height: if is_horizontal(graph.direction) {
                        cross_dim
                    } else {
                        main_dim
                    },
                    label: TextBlock {
                        lines: vec![],
                        width: 0.0,
                        height: 0.0,
                    },
                    shape: crate::ir::NodeShape::Rectangle,
                    style: crate::ir::NodeStyle::default(),
                    link: None,
                    anchor_subgraph: None,
                    hidden: true,
                    icon: None,
                },
            );

            if let Some(&orig_idx) = original_edge_indices.get(idx)
                && orig_idx < label_dummy_ids.len()
            {
                label_dummy_ids[orig_idx] = Some(dummy_id.clone());
            }

            if let Some(bucket) = rank_nodes.get_mut(label_rank) {
                bucket.push(dummy_id);
            }
        }
    }

    let mut label_dummy_at_rank: HashMap<usize, (usize, String)> = HashMap::new();
    for (idx, edge) in layout_edges.iter().enumerate() {
        if edge_labels[idx].is_none() {
            continue;
        }
        let from_rank = ranks.get(&edge.from).copied().unwrap_or(0);
        let to_rank = ranks.get(&edge.to).copied().unwrap_or(0);
        let lo = from_rank.min(to_rank);
        let hi = from_rank.max(to_rank);
        if hi <= lo {
            continue;
        }
        let mid_gap = lo + (hi - lo - 1) / 2;
        let label_rank = mid_gap + rank_shift[mid_gap] + 1;
        if let Some(&orig_idx) = original_edge_indices.get(idx)
            && let Some(Some(dummy_id)) = label_dummy_ids.get(orig_idx)
        {
            label_dummy_at_rank.insert(idx, (label_rank, dummy_id.clone()));
        }
    }

    let shifted_ranks: HashMap<String, usize> = ranks
        .iter()
        .map(|(id, &r)| (id.clone(), r + rank_shift[r]))
        .collect();
    let flowchart_label_gap_budgets = flowchart_label_main_gap_budgets(
        graph,
        &layout_edges,
        &edge_labels,
        &shifted_ranks,
        config,
    );

    let ordering_edges = build_ordering_edges(
        &layout_edges,
        &shifted_ranks,
        &mut rank_nodes,
        &mut order_map,
        &label_dummy_at_rank,
        &mut dummy_counter,
    );

    for bucket in &mut rank_nodes {
        bucket.sort_by_key(|id| order_map.get(id).copied().unwrap_or(usize::MAX));
    }
    match config.flowchart.engine {
        FlowchartLayoutEngine::Current => order_rank_nodes(
            &mut rank_nodes,
            &ordering_edges,
            &order_map,
            config.flowchart.order_passes,
        ),
        FlowchartLayoutEngine::Dagre | FlowchartLayoutEngine::Auto => order_rank_nodes_dagre_style(
            &mut rank_nodes,
            &ordering_edges,
            &order_map,
            config.flowchart.order_passes,
        ),
    }

    let mut main_cursor = 0.0;
    for (rank_idx, bucket) in rank_nodes.iter().enumerate() {
        let mut max_main: f32 = 0.0;
        let is_label_rank = label_dummy_ranks.contains(&rank_idx);
        for node_id in bucket {
            if let Some(node_layout) = nodes.get_mut(node_id) {
                if is_horizontal(graph.direction) {
                    node_layout.x = main_cursor;
                    max_main = max_main.max(node_layout.width);
                } else {
                    node_layout.y = main_cursor;
                    max_main = max_main.max(node_layout.height);
                }
            }
        }
        if max_main > 0.0 {
            let gap = if is_label_rank {
                (theme.font_size * LABEL_RANK_FONT_SCALE).max(LABEL_RANK_MIN_GAP)
            } else {
                config.rank_spacing
            } + flowchart_label_gap_budgets
                .get(&rank_idx)
                .copied()
                .unwrap_or(0.0);
            main_cursor += max_main + gap;
        }
    }

    let mut incoming: HashMap<String, Vec<String>> = HashMap::new();
    let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();
    let mut incoming_weighted: HashMap<String, Vec<(String, f32)>> = HashMap::new();
    let mut outgoing_weighted: HashMap<String, Vec<(String, f32)>> = HashMap::new();
    for edge in &ordering_edges {
        incoming
            .entry(edge.to.clone())
            .or_default()
            .push(edge.from.clone());
        outgoing
            .entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
        let weight = relationship_analysis
            .as_ref()
            .map(|analysis| analysis.edge_weight_between(&edge.from, &edge.to))
            .unwrap_or(1.0);
        incoming_weighted
            .entry(edge.to.clone())
            .or_default()
            .push((edge.from.clone(), weight));
        outgoing_weighted
            .entry(edge.from.clone())
            .or_default()
            .push((edge.to.clone(), weight));
    }

    let mut cross_pos: HashMap<String, f32> = HashMap::new();
    for bucket in &rank_nodes {
        for (idx, node_id) in bucket.iter().enumerate() {
            if let Some(node) = nodes.get(node_id) {
                let center = if is_horizontal(graph.direction) {
                    node.y + node.height / 2.0
                } else {
                    node.x + node.width / 2.0
                };
                cross_pos.insert(node_id.clone(), center + idx as f32 * 0.01);
            }
        }
    }

    let relationship_analysis_ref = relationship_analysis.as_ref();

    let mut place_rank = |rank_idx: usize,
                          use_incoming: bool,
                          nodes: &mut BTreeMap<String, NodeLayout>| {
        let bucket = &rank_nodes[rank_idx];
        if bucket.is_empty() {
            return;
        }
        let neighbors = if use_incoming { &incoming } else { &outgoing };
        let weighted_neighbors = if use_incoming {
            &incoming_weighted
        } else {
            &outgoing_weighted
        };
        let mut entries: Vec<(String, f32, f32, usize)> = Vec::new();
        for (idx, node_id) in bucket.iter().enumerate() {
            let Some(node) = nodes.get(node_id) else {
                continue;
            };
            let mut neighbor_centers: Vec<f32> = Vec::new();
            let mut weighted_neighbor_centers: Vec<(f32, f32)> = Vec::new();
            if let Some(list) = neighbors.get(node_id) {
                for neighbor_id in list {
                    if let Some(center) = cross_pos.get(neighbor_id) {
                        neighbor_centers.push(*center);
                    }
                }
            }
            if let Some(list) = weighted_neighbors.get(node_id) {
                for (neighbor_id, weight) in list {
                    if let Some(center) = cross_pos.get(neighbor_id) {
                        weighted_neighbor_centers.push((*center, *weight));
                    }
                }
            }
            let mut desired = if neighbor_centers.is_empty() {
                cross_pos.get(node_id).copied().unwrap_or(0.0)
            } else {
                median_center(&mut neighbor_centers)
                    .unwrap_or_else(|| cross_pos.get(node_id).copied().unwrap_or(0.0))
            };
            if let Some(current) = cross_pos.get(node_id) {
                if !neighbor_centers.is_empty() {
                    let weighted = weighted_median_center(&mut weighted_neighbor_centers);
                    desired = bounded_edge_aware_desired_center(
                        desired,
                        weighted,
                        *current,
                        config.node_spacing,
                    );
                } else {
                    desired = *current;
                }
            }
            let visual_half = if is_horizontal(graph.direction) {
                node.height / 2.0
            } else {
                node.width / 2.0
            };
            let half =
                node_cross_spacing_half(node_id, visual_half, relationship_analysis_ref, config);
            entries.push((node_id.clone(), desired, half, idx));
        }
        entries.sort_by(|a, b| {
            a.1.partial_cmp(&b.1)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.3.cmp(&b.3))
        });
        let desired_mean =
            entries.iter().map(|(_, d, _, _)| *d).sum::<f32>() / entries.len() as f32;
        let mut assigned: Vec<(String, f32, f32)> = Vec::new();
        let mut prev_center: Option<f32> = None;
        let mut prev_half = 0.0;
        for (node_id, desired, half, _idx) in entries {
            let center = if let Some(prev) = prev_center {
                let min_center = prev + prev_half + half + config.node_spacing;
                if desired < min_center {
                    min_center
                } else {
                    desired
                }
            } else {
                desired
            };
            assigned.push((node_id, center, half));
            prev_center = Some(center);
            prev_half = half;
        }
        let actual_mean = assigned.iter().map(|(_, c, _)| *c).sum::<f32>() / assigned.len() as f32;
        let delta = desired_mean - actual_mean;
        for (node_id, center, _half) in assigned {
            let center = center + delta;
            if let Some(node) = nodes.get_mut(&node_id) {
                if is_horizontal(graph.direction) {
                    node.y = center - node.height / 2.0;
                } else {
                    node.x = center - node.width / 2.0;
                }
            }
            cross_pos.insert(node_id, center);
        }
    };

    for _ in 0..config.flowchart.order_passes.max(1) {
        for rank_idx in 0..rank_nodes.len() {
            place_rank(rank_idx, true, nodes);
        }
        for rank_idx in (0..rank_nodes.len()).rev() {
            place_rank(rank_idx, false, nodes);
        }
    }
    if matches!(
        config.flowchart.engine,
        FlowchartLayoutEngine::Dagre | FlowchartLayoutEngine::Auto
    ) {
        balance_rank_cross_offsets(
            &rank_nodes,
            &ordering_edges,
            nodes,
            graph.direction,
            config.node_spacing,
            config.flowchart.order_passes,
        );
    }
    let mut rank_by_id: HashMap<&str, usize> = HashMap::new();
    for (rank, bucket) in rank_nodes.iter().enumerate() {
        for id in bucket {
            rank_by_id.insert(id.as_str(), rank);
        }
    }
    engine_feedback_edges.extend(layout_edges.iter().filter_map(|edge| {
        let from_rank = rank_by_id.get(edge.from.as_str())?;
        let to_rank = rank_by_id.get(edge.to.as_str())?;
        (*to_rank <= *from_rank).then(|| (edge.from.clone(), edge.to.clone()))
    }));
    engine_feedback_edges.sort();
    engine_feedback_edges.dedup();
    ManualLayoutRanks {
        rank_nodes,
        feedback_edges: engine_feedback_edges,
    }
}

#[cfg(test)]
mod tests;
