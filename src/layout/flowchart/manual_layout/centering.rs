use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use crate::config::LayoutConfig;
use crate::ir::{DiagramKind, Graph};
use crate::layout::flowchart::analysis::FlowchartRelationshipAnalysis;
use crate::layout::label_placement;
use crate::layout::{NodeLayout, TextBlock, is_horizontal};

use super::{
    EDGE_AWARE_CENTER_PULL_BLEND, EDGE_AWARE_CENTER_PULL_LIMIT_RATIO,
    FLOWCHART_LABEL_MAIN_GAP_MAX_SCALE, FLOWCHART_LABEL_MAIN_GAP_PAD_RATIO,
};

pub(super) fn median_center(values: &mut [f32]) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) * 0.5
    })
}

pub(super) fn weighted_median_center(values: &mut [(f32, f32)]) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    let total_weight = values
        .iter()
        .map(|(_, weight)| weight.max(0.0))
        .sum::<f32>();
    if total_weight <= f32::EPSILON {
        return Some(values[values.len() / 2].0);
    }
    let threshold = total_weight * 0.5;
    let mut cumulative = 0.0;
    for idx in 0..values.len() {
        let (center, weight) = values[idx];
        cumulative += weight.max(0.0);
        if (cumulative - threshold).abs() <= f32::EPSILON {
            let next_center = values
                .iter()
                .skip(idx + 1)
                .find(|(_, next_weight)| *next_weight > 0.0)
                .map(|(next_center, _)| *next_center);
            return Some(next_center.map_or(center, |next| (center + next) * 0.5));
        }
        if cumulative > threshold {
            return Some(center);
        }
    }
    values.last().map(|(center, _)| *center)
}

pub(super) fn bounded_edge_aware_desired_center(
    unweighted: f32,
    weighted: Option<f32>,
    current: f32,
    node_spacing: f32,
) -> f32 {
    let Some(weighted) = weighted else {
        return unweighted;
    };
    let max_pull = (node_spacing * EDGE_AWARE_CENTER_PULL_LIMIT_RATIO).max(4.0);
    let bounded_pull = (weighted - unweighted).clamp(-max_pull, max_pull);
    let relationship_target = unweighted + bounded_pull * EDGE_AWARE_CENTER_PULL_BLEND;
    relationship_target * 0.85 + current * 0.15
}

pub(super) fn node_cross_spacing_half(
    node_id: &str,
    visual_half: f32,
    relationship_analysis: Option<&FlowchartRelationshipAnalysis>,
    config: &LayoutConfig,
) -> f32 {
    visual_half
        + relationship_analysis
            .and_then(|analysis| analysis.node_relation(node_id))
            .map(|relation| relation.extra_cross_padding(config))
            .unwrap_or(0.0)
}

pub(super) fn flowchart_label_main_gap_budgets(
    graph: &Graph,
    layout_edges: &[crate::ir::Edge],
    edge_labels: &[Option<TextBlock>],
    shifted_ranks: &HashMap<String, usize>,
    config: &LayoutConfig,
) -> HashMap<usize, f32> {
    if graph.kind != DiagramKind::Flowchart {
        return HashMap::new();
    }

    let horizontal = is_horizontal(graph.direction);
    let (label_pad_x, label_pad_y) = label_placement::edge_label_padding(graph.kind, config);
    let mut gap_budgets: HashMap<usize, f32> = HashMap::new();
    let mut label_counts: HashMap<usize, usize> = HashMap::new();

    for (idx, edge) in layout_edges.iter().enumerate() {
        let Some(label) = edge_labels.get(idx).and_then(|label| label.as_ref()) else {
            continue;
        };
        if label.width <= 0.0 || label.height <= 0.0 {
            continue;
        }
        let Some(&from_rank) = shifted_ranks.get(&edge.from) else {
            continue;
        };
        let Some(&to_rank) = shifted_ranks.get(&edge.to) else {
            continue;
        };
        let lo = from_rank.min(to_rank);
        let hi = from_rank.max(to_rank);
        if hi <= lo {
            continue;
        }

        let gap_after_rank = lo + (hi - lo - 1) / 2;
        let label_main = if horizontal {
            label.width + 2.0 * label_pad_x
        } else {
            label.height + 2.0 * label_pad_y
        };
        let label_cross = if horizontal {
            label.height + 2.0 * label_pad_y
        } else {
            label.width + 2.0 * label_pad_x
        };
        let stack_index = label_counts.entry(gap_after_rank).or_insert(0);
        let stacked_cross_allowance = *stack_index as f32 * label_cross * 0.35;
        *stack_index += 1;

        let desired_gap = (label_main
            + config.node_spacing * FLOWCHART_LABEL_MAIN_GAP_PAD_RATIO
            + stacked_cross_allowance)
            .min(config.rank_spacing * FLOWCHART_LABEL_MAIN_GAP_MAX_SCALE)
            .max(config.rank_spacing);
        let extra = (desired_gap - config.rank_spacing).max(0.0);
        gap_budgets
            .entry(gap_after_rank)
            .and_modify(|current| *current = current.max(extra))
            .or_insert(extra);
    }

    gap_budgets
}

pub(super) fn build_ordering_edges(
    layout_edges: &[crate::ir::Edge],
    shifted_ranks: &HashMap<String, usize>,
    rank_nodes: &mut [Vec<String>],
    order_map: &mut HashMap<String, usize>,
    label_dummy_at_rank: &HashMap<usize, (usize, String)>,
    dummy_counter: &mut usize,
) -> Vec<crate::ir::Edge> {
    let mut ordering_edges: Vec<crate::ir::Edge> = Vec::new();

    for (edge_idx, edge) in layout_edges.iter().enumerate() {
        let Some(&from_rank) = shifted_ranks.get(&edge.from) else {
            continue;
        };
        let Some(&to_rank) = shifted_ranks.get(&edge.to) else {
            continue;
        };
        if to_rank <= from_rank {
            ordering_edges.push(edge.clone());
            continue;
        }
        let span = to_rank - from_rank;
        if span <= 1 {
            ordering_edges.push(edge.clone());
            continue;
        }
        let label_dummy_info = label_dummy_at_rank.get(&edge_idx);
        let mut prev = edge.from.clone();
        for step in 1..span {
            let current_rank = from_rank + step;
            let dummy_id = if let Some((lr, lid)) = label_dummy_info {
                if current_rank == *lr {
                    lid.clone()
                } else {
                    let id = format!("__dummy_{}__", *dummy_counter);
                    *dummy_counter += 1;
                    let order_idx = order_map.len();
                    order_map.insert(id.clone(), order_idx);
                    if let Some(bucket) = rank_nodes.get_mut(current_rank) {
                        bucket.push(id.clone());
                    }
                    id
                }
            } else {
                let id = format!("__dummy_{}__", *dummy_counter);
                *dummy_counter += 1;
                let order_idx = order_map.len();
                order_map.insert(id.clone(), order_idx);
                if let Some(bucket) = rank_nodes.get_mut(current_rank) {
                    bucket.push(id.clone());
                }
                id
            };
            ordering_edges.push(crate::ir::Edge {
                id: None,
                from: prev.clone(),
                to: dummy_id.clone(),
                label: None,
                start_label: None,
                end_label: None,
                directed: true,
                arrow_start: false,
                arrow_end: false,
                arrow_start_kind: None,
                arrow_end_kind: None,
                start_decoration: None,
                end_decoration: None,
                style: crate::ir::EdgeStyle::Solid,
            });
            prev = dummy_id;
        }
        ordering_edges.push(crate::ir::Edge {
            id: None,
            from: prev,
            to: edge.to.clone(),
            label: None,
            start_label: None,
            end_label: None,
            directed: true,
            arrow_start: false,
            arrow_end: false,
            arrow_start_kind: None,
            arrow_end_kind: None,
            start_decoration: None,
            end_decoration: None,
            style: crate::ir::EdgeStyle::Solid,
        });
    }

    ordering_edges
}

/// Balance whole-rank offsets toward adjacent-rank neighbors without changing
/// within-rank order or spacing. This is a conservative Brandes-Kopf-inspired
/// coordinate refinement: ranks translate as rigid blocks, so it can improve
/// alignment and centerline length without introducing node overlap.
pub(super) fn balance_rank_cross_offsets(
    rank_nodes: &[Vec<String>],
    ordering_edges: &[crate::ir::Edge],
    nodes: &mut BTreeMap<String, NodeLayout>,
    direction: crate::ir::Direction,
    node_spacing: f32,
    passes: usize,
) {
    if rank_nodes.len() <= 1 {
        return;
    }
    let mut rank_by_id = HashMap::new();
    for (rank, bucket) in rank_nodes.iter().enumerate() {
        for id in bucket {
            rank_by_id.insert(id.as_str(), rank);
        }
    }
    let cross_center = |node: &NodeLayout| {
        if is_horizontal(direction) {
            node.y + node.height / 2.0
        } else {
            node.x + node.width / 2.0
        }
    };
    let max_shift = (node_spacing * 1.5).max(12.0);
    for pass in 0..passes.max(2) {
        let ranks: Vec<usize> = if pass % 2 == 0 {
            (1..rank_nodes.len()).collect()
        } else {
            (1..rank_nodes.len()).rev().collect()
        };
        for rank in ranks {
            let mut deltas = Vec::new();
            for edge in ordering_edges {
                let Some(&from_rank) = rank_by_id.get(edge.from.as_str()) else {
                    continue;
                };
                let Some(&to_rank) = rank_by_id.get(edge.to.as_str()) else {
                    continue;
                };
                if from_rank == to_rank {
                    continue;
                }
                if from_rank == rank {
                    if let (Some(from), Some(to)) = (nodes.get(&edge.from), nodes.get(&edge.to)) {
                        deltas.push(cross_center(to) - cross_center(from));
                    }
                } else if to_rank == rank
                    && let (Some(from), Some(to)) = (nodes.get(&edge.from), nodes.get(&edge.to))
                {
                    deltas.push(cross_center(from) - cross_center(to));
                }
            }
            let Some(desired_shift) = median_center(&mut deltas) else {
                continue;
            };
            let shift = (desired_shift * 0.5).clamp(-max_shift, max_shift);
            if shift.abs() <= 1e-3 {
                continue;
            }
            for id in &rank_nodes[rank] {
                if let Some(node) = nodes.get_mut(id) {
                    if is_horizontal(direction) {
                        node.y += shift;
                    } else {
                        node.x += shift;
                    }
                }
            }
        }
    }
}
