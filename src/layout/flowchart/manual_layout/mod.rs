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
mod cross_placement;

use centering::{
    balance_rank_cross_offsets, build_ordering_edges, flowchart_label_main_gap_budgets,
};
use cross_placement::{
    PlaceRankCtx, build_cross_neighbors, initial_cross_positions, sweep_cross_placement,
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
    let (layout_edges, edge_labels, original_edge_indices) =
        filter_layout_edges(layout_edges, layout_set, pre_measured_labels);
    let (mut ranks, mut engine_feedback_edges) =
        compute_manual_ranks(graph, layout_node_ids, &layout_edges, config);
    let relationship_analysis = FlowchartRelationshipAnalysis::analyze(
        graph,
        layout_node_ids,
        &layout_edges,
        &edge_labels,
        &ranks,
    );
    if graph.kind == DiagramKind::Class {
        lift_class_non_hierarchy_ranks(layout_node_ids, &layout_edges, &mut ranks);
    }
    let (max_rank, mut rank_nodes) = bucket_nodes_by_rank(layout_node_ids, &ranks);

    let use_label_dummies = uses_label_dummies(graph);
    let gaps_needing_label_rank: Vec<usize> = if use_label_dummies {
        label_rank_gaps(&layout_edges, &edge_labels, &ranks)
    } else {
        Vec::new()
    };

    let rank_shift =
        shift_rank_buckets_for_label_gaps(&mut rank_nodes, max_rank, &gaps_needing_label_rank);

    let mut label_dummy_ranks: HashSet<usize> = HashSet::new();
    let mut order_map = graph.node_order.clone();
    let mut dummy_counter = 0usize;
    let label_inputs = LabelRankInputs {
        graph,
        config,
        theme,
        layout_edges: &layout_edges,
        edge_labels: &edge_labels,
        ranks: &ranks,
        rank_shift: &rank_shift,
        original_edge_indices: &original_edge_indices,
    };

    if use_label_dummies {
        insert_label_dummy_nodes(
            &label_inputs,
            nodes,
            label_dummy_ids,
            &mut rank_nodes,
            &mut order_map,
            &mut dummy_counter,
            &mut label_dummy_ranks,
        );
    }

    let label_dummy_at_rank = index_label_dummies_by_edge(&label_inputs, label_dummy_ids);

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

    order_rank_buckets(&mut rank_nodes, &ordering_edges, &order_map, config);

    assign_main_axis_positions(
        &rank_nodes,
        &label_dummy_ranks,
        nodes,
        graph,
        config,
        theme,
        &flowchart_label_gap_budgets,
    );

    let neighbors = build_cross_neighbors(&ordering_edges, &relationship_analysis);

    let mut cross_pos = initial_cross_positions(&rank_nodes, nodes, graph);

    let relationship_analysis_ref = relationship_analysis.as_ref();

    let place_ctx = PlaceRankCtx {
        graph,
        config,
        rank_nodes: &rank_nodes,
        neighbors: &neighbors,
        relationship_analysis: relationship_analysis_ref,
    };

    sweep_cross_placement(&place_ctx, &mut cross_pos, nodes);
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
    append_rank_order_feedback_edges(&mut engine_feedback_edges, &rank_nodes, &layout_edges);
    ManualLayoutRanks {
        rank_nodes,
        feedback_edges: engine_feedback_edges,
    }
}

/// Keeps only edges with both endpoints in the layout set, together with each
/// kept edge's pre-measured label and its index in the unfiltered edge list.
fn filter_layout_edges(
    layout_edges: &[crate::ir::Edge],
    layout_set: &HashSet<String>,
    pre_measured_labels: &[Option<TextBlock>],
) -> (Vec<crate::ir::Edge>, Vec<Option<TextBlock>>, Vec<usize>) {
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
    (layout_edges, edge_labels_vec, original_edge_indices)
}

/// Ranks the layout nodes with the configured engine. Returns the ranks and the
/// feedback edges the engine reported (none for the current engine).
fn compute_manual_ranks(
    graph: &Graph,
    layout_node_ids: &[String],
    layout_edges: &[crate::ir::Edge],
    config: &LayoutConfig,
) -> (HashMap<String, usize>, Vec<(String, String)>) {
    let rank_edges = rank_edges_for_manual_layout(graph, layout_node_ids, layout_edges);
    match config.flowchart.engine {
        FlowchartLayoutEngine::Current => (
            compute_ranks_subset(layout_node_ids, &rank_edges, &graph.node_order),
            Vec::new(),
        ),
        FlowchartLayoutEngine::Dagre | FlowchartLayoutEngine::Auto => {
            compute_ranks_dagre_style(layout_node_ids, &rank_edges, &graph.node_order)
        }
    }
}

/// Class diagrams: pushes nodes outside the inheritance hierarchy below the
/// hierarchy's top rank, toward the average rank of their neighbours.
fn lift_class_non_hierarchy_ranks(
    layout_node_ids: &[String],
    layout_edges: &[crate::ir::Edge],
    ranks: &mut HashMap<String, usize>,
) {
    let mut hierarchy_nodes: HashSet<String> = HashSet::new();
    for edge in layout_edges {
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
            for edge in layout_edges {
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

/// Returns the highest rank and one bucket per rank, holding the layout nodes
/// in `layout_node_ids` order.
fn bucket_nodes_by_rank(
    layout_node_ids: &[String],
    ranks: &HashMap<String, usize>,
) -> (usize, Vec<Vec<String>>) {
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
    (max_rank, rank_nodes)
}

/// Whether labelled edges get a dummy node in an extra rank; the graph-like
/// diagram kinds place their labels without one.
fn uses_label_dummies(graph: &Graph) -> bool {
    !matches!(
        graph.kind,
        DiagramKind::Flowchart
            | DiagramKind::Class
            | DiagramKind::Er
            | DiagramKind::Requirement
            | DiagramKind::State
    )
}

/// The sorted rank gaps that need an extra rank for a labelled edge's dummy.
fn label_rank_gaps(
    layout_edges: &[crate::ir::Edge],
    edge_labels: &[Option<TextBlock>],
    ranks: &HashMap<String, usize>,
) -> Vec<usize> {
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
}

/// Computes each original rank's shift for the inserted label ranks and, when
/// any label rank is needed, moves the buckets to their shifted ranks.
fn shift_rank_buckets_for_label_gaps(
    rank_nodes: &mut Vec<Vec<String>>,
    max_rank: usize,
    gaps_needing_label_rank: &[usize],
) -> Vec<usize> {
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
        *rank_nodes = new_rank_nodes;
    }
    rank_shift
}

/// Read-only inputs shared by the label-dummy passes.
struct LabelRankInputs<'a> {
    graph: &'a Graph,
    config: &'a LayoutConfig,
    theme: &'a Theme,
    layout_edges: &'a [crate::ir::Edge],
    edge_labels: &'a [Option<TextBlock>],
    ranks: &'a HashMap<String, usize>,
    rank_shift: &'a [usize],
    original_edge_indices: &'a [usize],
}

/// Inserts one hidden dummy node per labelled, rank-spanning edge into its
/// label rank, and records the dummy id against the edge's original index.
fn insert_label_dummy_nodes(
    inputs: &LabelRankInputs<'_>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    label_dummy_ids: &mut [Option<String>],
    rank_nodes: &mut [Vec<String>],
    order_map: &mut HashMap<String, usize>,
    dummy_counter: &mut usize,
    label_dummy_ranks: &mut HashSet<usize>,
) {
    for (idx, edge) in inputs.layout_edges.iter().enumerate() {
        let Some(label) = &inputs.edge_labels[idx] else {
            continue;
        };
        let from_rank = inputs.ranks.get(&edge.from).copied().unwrap_or(0);
        let to_rank = inputs.ranks.get(&edge.to).copied().unwrap_or(0);
        let lo = from_rank.min(to_rank);
        let hi = from_rank.max(to_rank);
        if hi <= lo {
            continue;
        }
        let mid_gap = lo + (hi - lo - 1) / 2;
        let label_rank = mid_gap + inputs.rank_shift[mid_gap] + 1;
        label_dummy_ranks.insert(label_rank);

        let dummy_id = format!("__elabel_{}_{}_{dummy_counter}__", edge.from, edge.to);
        *dummy_counter += 1;
        let order_idx = order_map.len();
        order_map.insert(dummy_id.clone(), order_idx);

        nodes.insert(
            dummy_id.clone(),
            label_dummy_layout(&dummy_id, label, inputs.graph, inputs.config, inputs.theme),
        );

        if let Some(&orig_idx) = inputs.original_edge_indices.get(idx)
            && orig_idx < label_dummy_ids.len()
        {
            label_dummy_ids[orig_idx] = Some(dummy_id.clone());
        }

        if let Some(bucket) = rank_nodes.get_mut(label_rank) {
            bucket.push(dummy_id);
        }
    }
}

/// The hidden layout of a label dummy: the label's size, with its main-axis
/// extent capped.
fn label_dummy_layout(
    dummy_id: &str,
    label: &TextBlock,
    graph: &Graph,
    config: &LayoutConfig,
    theme: &Theme,
) -> NodeLayout {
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

    NodeLayout {
        id: dummy_id.to_string(),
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
    }
}

/// Maps each labelled, rank-spanning edge (by filtered index) to its label rank
/// and label dummy id.
fn index_label_dummies_by_edge(
    inputs: &LabelRankInputs<'_>,
    label_dummy_ids: &[Option<String>],
) -> HashMap<usize, (usize, String)> {
    let mut label_dummy_at_rank: HashMap<usize, (usize, String)> = HashMap::new();
    for (idx, edge) in inputs.layout_edges.iter().enumerate() {
        if inputs.edge_labels[idx].is_none() {
            continue;
        }
        let from_rank = inputs.ranks.get(&edge.from).copied().unwrap_or(0);
        let to_rank = inputs.ranks.get(&edge.to).copied().unwrap_or(0);
        let lo = from_rank.min(to_rank);
        let hi = from_rank.max(to_rank);
        if hi <= lo {
            continue;
        }
        let mid_gap = lo + (hi - lo - 1) / 2;
        let label_rank = mid_gap + inputs.rank_shift[mid_gap] + 1;
        if let Some(&orig_idx) = inputs.original_edge_indices.get(idx)
            && let Some(Some(dummy_id)) = label_dummy_ids.get(orig_idx)
        {
            label_dummy_at_rank.insert(idx, (label_rank, dummy_id.clone()));
        }
    }
    label_dummy_at_rank
}

/// Seeds each bucket in `order_map` order, then runs the engine's crossing
/// reduction over the buckets.
fn order_rank_buckets(
    rank_nodes: &mut [Vec<String>],
    ordering_edges: &[crate::ir::Edge],
    order_map: &HashMap<String, usize>,
    config: &LayoutConfig,
) {
    for bucket in rank_nodes.iter_mut() {
        bucket.sort_by_key(|id| order_map.get(id).copied().unwrap_or(usize::MAX));
    }
    match config.flowchart.engine {
        FlowchartLayoutEngine::Current => order_rank_nodes(
            rank_nodes,
            ordering_edges,
            order_map,
            config.flowchart.order_passes,
        ),
        FlowchartLayoutEngine::Dagre | FlowchartLayoutEngine::Auto => order_rank_nodes_dagre_style(
            rank_nodes,
            ordering_edges,
            order_map,
            config.flowchart.order_passes,
        ),
    }
}

/// Places every rank along the main axis, advancing a cursor by the rank's
/// largest main extent plus the rank gap.
fn assign_main_axis_positions(
    rank_nodes: &[Vec<String>],
    label_dummy_ranks: &HashSet<usize>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    graph: &Graph,
    config: &LayoutConfig,
    theme: &Theme,
    flowchart_label_gap_budgets: &HashMap<usize, f32>,
) {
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
}

/// Adds every layout edge that does not point to a later rank of the final
/// buckets as a feedback edge, then sorts and dedups the list.
fn append_rank_order_feedback_edges(
    engine_feedback_edges: &mut Vec<(String, String)>,
    rank_nodes: &[Vec<String>],
    layout_edges: &[crate::ir::Edge],
) {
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
}

#[cfg(test)]
mod tests;
