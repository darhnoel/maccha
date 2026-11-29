use crate::layout::routing::{Segment, compress_path};

mod crossing_repair;
mod crossing_sweep;
mod deoverlap;
mod endpoint_reentry;
mod node_detours;
mod simplify;
mod subgraph_detours;

pub(in crate::layout) use crossing_repair::repair_flowchart_orthogonal_crossings;
pub(in crate::layout) use crossing_sweep::reduce_orthogonal_path_crossings;
pub(in crate::layout) use deoverlap::deoverlap_flowchart_paths;
pub(in crate::layout) use endpoint_reentry::{
    flowchart_endpoint_direction_violation_count, flowchart_endpoint_reentry_count,
    repair_flowchart_endpoint_reentries,
};
pub(in crate::layout) use node_detours::{
    detour_flowchart_paths_around_non_endpoint_nodes, flowchart_path_hits_non_endpoint_nodes,
};
pub(in crate::layout) use simplify::{
    collapse_axis_aligned_flowchart_handoffs, simplify_flowchart_axis_oscillations,
    simplify_flowchart_detour_rectangles,
};
pub(in crate::layout) use subgraph_detours::{
    detour_flowchart_paths_around_foreign_subgraphs, flowchart_path_foreign_subgraph_hit_count,
};

fn append_path_segments(path: &[(f32, f32)], segments: &mut Vec<Segment>) {
    if path.len() < 2 {
        return;
    }
    for window in path.windows(2) {
        segments.push((window[0], window[1]));
    }
}

fn perimeter_route_candidates(
    start: (f32, f32),
    end: (f32, f32),
    outer_left: f32,
    outer_right: f32,
    outer_top: f32,
    outer_bottom: f32,
) -> Vec<Vec<(f32, f32)>> {
    vec![
        vec![
            start,
            (outer_right, start.1),
            (outer_right, outer_bottom),
            (outer_left, outer_bottom),
            (outer_left, end.1),
            end,
        ],
        vec![
            start,
            (outer_right, start.1),
            (outer_right, outer_top),
            (outer_left, outer_top),
            (outer_left, end.1),
            end,
        ],
        vec![
            start,
            (outer_left, start.1),
            (outer_left, outer_bottom),
            (outer_right, outer_bottom),
            (outer_right, end.1),
            end,
        ],
        vec![
            start,
            (outer_left, start.1),
            (outer_left, outer_top),
            (outer_right, outer_top),
            (outer_right, end.1),
            end,
        ],
    ]
}

fn bump_orthogonal_segment(
    points: &[(f32, f32)],
    seg_idx: usize,
    delta: f32,
) -> Option<Vec<(f32, f32)>> {
    if seg_idx + 1 >= points.len() {
        return None;
    }
    let a = points[seg_idx];
    let b = points[seg_idx + 1];
    let horizontal = (a.1 - b.1).abs() < 1e-3;
    let vertical = (a.0 - b.0).abs() < 1e-3;
    if !horizontal && !vertical {
        return None;
    }
    let mut bumped = Vec::with_capacity(points.len() + 2);
    bumped.extend_from_slice(&points[..=seg_idx]);
    if horizontal {
        let y = a.1 + delta;
        bumped.push((a.0, y));
        bumped.push((b.0, y));
    } else {
        let x = a.0 + delta;
        bumped.push((x, a.1));
        bumped.push((x, b.1));
    }
    bumped.extend_from_slice(&points[(seg_idx + 1)..]);
    Some(compress_path(&bumped))
}

#[cfg(test)]
use simplify::collapse_near_axis_aligned_path;

#[cfg(test)]
mod tests;
