use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::flowchart::analysis::FlowchartRelationshipAnalysis;
use crate::layout::{NodeLayout, is_horizontal};

use super::centering::{
    bounded_edge_aware_desired_center, median_center, node_cross_spacing_half,
    weighted_median_center,
};

/// Plain and weighted neighbour lists per node, in ordering-edge order.
pub(super) struct CrossNeighbors {
    incoming: HashMap<String, Vec<String>>,
    outgoing: HashMap<String, Vec<String>>,
    incoming_weighted: HashMap<String, Vec<(String, f32)>>,
    outgoing_weighted: HashMap<String, Vec<(String, f32)>>,
}

pub(super) fn build_cross_neighbors(
    ordering_edges: &[crate::ir::Edge],
    relationship_analysis: &Option<FlowchartRelationshipAnalysis>,
) -> CrossNeighbors {
    let mut incoming: HashMap<String, Vec<String>> = HashMap::new();
    let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();
    let mut incoming_weighted: HashMap<String, Vec<(String, f32)>> = HashMap::new();
    let mut outgoing_weighted: HashMap<String, Vec<(String, f32)>> = HashMap::new();
    for edge in ordering_edges {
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
    CrossNeighbors {
        incoming,
        outgoing,
        incoming_weighted,
        outgoing_weighted,
    }
}

/// Each placed node's current cross-axis center, nudged by its bucket index so
/// that ties keep bucket order.
pub(super) fn initial_cross_positions(
    rank_nodes: &[Vec<String>],
    nodes: &BTreeMap<String, NodeLayout>,
    graph: &Graph,
) -> HashMap<String, f32> {
    let mut cross_pos: HashMap<String, f32> = HashMap::new();
    for bucket in rank_nodes {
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
    cross_pos
}

/// Read-only state for the cross-axis placement sweeps.
pub(super) struct PlaceRankCtx<'a> {
    pub(super) graph: &'a Graph,
    pub(super) config: &'a LayoutConfig,
    pub(super) rank_nodes: &'a [Vec<String>],
    pub(super) neighbors: &'a CrossNeighbors,
    pub(super) relationship_analysis: Option<&'a FlowchartRelationshipAnalysis>,
}

/// Runs the cross-axis placement sweeps: each pass places every rank from its
/// incoming neighbours top-down, then from its outgoing neighbours bottom-up.
pub(super) fn sweep_cross_placement(
    ctx: &PlaceRankCtx<'_>,
    cross_pos: &mut HashMap<String, f32>,
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    for _ in 0..ctx.config.flowchart.order_passes.max(1) {
        for rank_idx in 0..ctx.rank_nodes.len() {
            place_rank(ctx, cross_pos, rank_idx, true, nodes);
        }
        for rank_idx in (0..ctx.rank_nodes.len()).rev() {
            place_rank(ctx, cross_pos, rank_idx, false, nodes);
        }
    }
}

/// Places one rank on the cross axis from its neighbours' centers (incoming or
/// outgoing), then records the new centers in `cross_pos`.
fn place_rank(
    ctx: &PlaceRankCtx<'_>,
    cross_pos: &mut HashMap<String, f32>,
    rank_idx: usize,
    use_incoming: bool,
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    let bucket = &ctx.rank_nodes[rank_idx];
    if bucket.is_empty() {
        return;
    }
    let entries = desired_cross_entries(ctx, cross_pos, bucket, use_incoming, nodes);
    pack_rank_entries(ctx, cross_pos, entries, nodes);
}

/// One `(id, desired center, cross half-extent, bucket index)` entry per placed
/// node of the bucket.
fn desired_cross_entries(
    ctx: &PlaceRankCtx<'_>,
    cross_pos: &HashMap<String, f32>,
    bucket: &[String],
    use_incoming: bool,
    nodes: &BTreeMap<String, NodeLayout>,
) -> Vec<(String, f32, f32, usize)> {
    let neighbors = if use_incoming {
        &ctx.neighbors.incoming
    } else {
        &ctx.neighbors.outgoing
    };
    let weighted_neighbors = if use_incoming {
        &ctx.neighbors.incoming_weighted
    } else {
        &ctx.neighbors.outgoing_weighted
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
                    ctx.config.node_spacing,
                );
            } else {
                desired = *current;
            }
        }
        let visual_half = if is_horizontal(ctx.graph.direction) {
            node.height / 2.0
        } else {
            node.width / 2.0
        };
        let half =
            node_cross_spacing_half(node_id, visual_half, ctx.relationship_analysis, ctx.config);
        entries.push((node_id.clone(), desired, half, idx));
    }
    entries
}

/// Packs the entries in desired order with node spacing, shifts the packed
/// rank back to the desired mean, and writes the centers to nodes and
/// `cross_pos`.
fn pack_rank_entries(
    ctx: &PlaceRankCtx<'_>,
    cross_pos: &mut HashMap<String, f32>,
    mut entries: Vec<(String, f32, f32, usize)>,
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    entries.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.3.cmp(&b.3))
    });
    let desired_mean = entries.iter().map(|(_, d, _, _)| *d).sum::<f32>() / entries.len() as f32;
    let mut assigned: Vec<(String, f32, f32)> = Vec::new();
    let mut prev_center: Option<f32> = None;
    let mut prev_half = 0.0;
    for (node_id, desired, half, _idx) in entries {
        let center = if let Some(prev) = prev_center {
            let min_center = prev + prev_half + half + ctx.config.node_spacing;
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
            if is_horizontal(ctx.graph.direction) {
                node.y = center - node.height / 2.0;
            } else {
                node.x = center - node.width / 2.0;
            }
        }
        cross_pos.insert(node_id, center);
    }
}
