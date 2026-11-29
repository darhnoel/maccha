use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::bump_orthogonal_segment;
use super::node_detours::flowchart_path_hits_non_endpoint_nodes;
use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::NodeLayout;
use crate::layout::routing::{
    PAIR_PRUNE_MARGIN, PairPruneRule, Segment, collinear_overlap_length, segments_near_path,
};

pub(super) fn flowchart_path_overlap_with_prior(
    path: &[(f32, f32)],
    prior: &[Vec<(f32, f32)>],
) -> f32 {
    let prior_segments = || {
        prior
            .iter()
            .flat_map(|other| other.windows(2).map(|segment| (segment[0], segment[1])))
    };
    // A pruned pair adds exactly +-0.0 (see `segments_near_path`), and the
    // kept pairs run in the original order, so the sum is bit-identical.
    let Some(near) = segments_near_path(
        path,
        prior_segments(),
        PAIR_PRUNE_MARGIN,
        PairPruneRule::AnyPair,
    ) else {
        return flowchart_path_overlap_with_segments(path, prior_segments());
    };
    flowchart_path_overlap_with_segments(path, near.iter().copied())
}

fn flowchart_path_overlap_with_segments(
    path: &[(f32, f32)],
    segments: impl Iterator<Item = Segment> + Clone,
) -> f32 {
    let mut overlap = 0.0f32;
    for segment in path.windows(2) {
        let a1 = segment[0];
        let a2 = segment[1];
        for (b1, b2) in segments.clone() {
            overlap += collinear_overlap_length(a1, a2, b1, b2);
        }
    }
    overlap
}

pub(in crate::layout) fn deoverlap_flowchart_paths(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    routed_points: &mut [Vec<(f32, f32)>],
    config: &LayoutConfig,
) {
    if graph.edges.len() < 2 {
        return;
    }
    let overlap_threshold = 0.68f32;
    let base_delta = (config.node_spacing * 0.25).max(8.0);
    let deltas = [
        base_delta,
        -base_delta,
        base_delta * 1.5,
        -base_delta * 1.5,
        base_delta * 2.0,
        -base_delta * 2.0,
        base_delta * 2.8,
        -base_delta * 2.8,
    ];
    let min_segment_len = (base_delta * 1.2).max(6.0);

    for _ in 0..4 {
        let mut changed = false;
        for idx in 1..routed_points.len() {
            if routed_points[idx].len() < 2 {
                continue;
            }
            let from_id = graph.edges[idx].from.as_str();
            let to_id = graph.edges[idx].to.as_str();
            let baseline =
                flowchart_path_overlap_with_prior(&routed_points[idx], &routed_points[..idx]);
            if baseline < overlap_threshold {
                continue;
            }
            let mut best_overlap = baseline;
            let mut best_points = routed_points[idx].clone();
            let mut segment_order: Vec<(usize, f32)> = routed_points[idx]
                .windows(2)
                .enumerate()
                .map(|(seg_idx, seg)| {
                    let dx = seg[1].0 - seg[0].0;
                    let dy = seg[1].1 - seg[0].1;
                    (seg_idx, (dx * dx + dy * dy).sqrt())
                })
                .collect();
            segment_order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
            for (seg_idx, seg_len) in segment_order {
                if seg_len < min_segment_len {
                    continue;
                }
                for delta in deltas {
                    let Some(candidate) =
                        bump_orthogonal_segment(&routed_points[idx], seg_idx, delta)
                    else {
                        continue;
                    };
                    if flowchart_path_hits_non_endpoint_nodes(&candidate, from_id, to_id, nodes) {
                        continue;
                    }
                    let overlap =
                        flowchart_path_overlap_with_prior(&candidate, &routed_points[..idx]);
                    if overlap + 0.03 < best_overlap {
                        best_overlap = overlap;
                        best_points = candidate;
                    }
                }
            }
            if best_overlap + 0.03 < baseline {
                routed_points[idx] = best_points;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}
