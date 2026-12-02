use super::candidates::point_segment_distance;
use super::sides::is_horizontal;
use super::{
    LABEL_OBSTACLE_NODE_PAD, LABEL_OBSTACLE_SUB_PAD, OBSTACLE_PAD_MIN, OBSTACLE_PAD_RATIO,
    Obstacle, ROUTING_PAD_MIN_SPACING, ROUTING_PAD_RATIO, Segment, path_point_at_progress,
    segment_intersects_rect, segments_intersect,
};
use crate::config::LayoutConfig;
use crate::ir::Direction;
use crate::layout::{NodeLayout, SubgraphLayout};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(in crate::layout) fn path_obstacle_intersections(
    points: &[(f32, f32)],
    obstacles: &[Obstacle],
    from_id: &str,
    to_id: &str,
) -> usize {
    if points.len() < 2 {
        return 0;
    }
    // A count over every (segment, obstacle) pair: each obstacle is
    // checked against the edge's ends once, not once per segment.
    obstacles
        .iter()
        .filter(|obstacle| blocks_edge(obstacle, from_id, to_id))
        .map(|obstacle| {
            points
                .windows(2)
                .filter(|segment| segment_intersects_rect(segment[0], segment[1], obstacle))
                .count()
        })
        .sum()
}

/// Whether `obstacle` stands in the way of an edge from `from_id` to
/// `to_id`: it is neither end, nor a group holding either.
fn blocks_edge(obstacle: &Obstacle, from_id: &str, to_id: &str) -> bool {
    if obstacle.id == from_id || obstacle.id == to_id {
        return false;
    }
    !obstacle
        .members
        .as_ref()
        .is_some_and(|members| members.contains(from_id) || members.contains(to_id))
}

pub(in crate::layout) fn path_label_intersections(
    points: &[(f32, f32)],
    label_obstacles: &[Obstacle],
    ignore_label_id: Option<&str>,
) -> usize {
    if points.len() < 2 || label_obstacles.is_empty() {
        return 0;
    }
    let mut count = 0usize;
    for segment in points.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        for obstacle in label_obstacles {
            if ignore_label_id.is_some_and(|id| id == obstacle.id) {
                continue;
            }
            if segment_intersects_rect(a, b, obstacle) {
                count += 1;
            }
        }
    }
    count
}

pub(super) fn path_obstacle_near_intersections(
    points: &[(f32, f32)],
    obstacles: &[Obstacle],
    from_id: &str,
    to_id: &str,
    pad: f32,
) -> usize {
    if points.len() < 2 || obstacles.is_empty() || pad <= 0.0 {
        return 0;
    }
    let mut count = 0usize;
    for obstacle in obstacles
        .iter()
        .filter(|obstacle| blocks_edge(obstacle, from_id, to_id))
    {
        let expanded = Obstacle {
            id: String::new(),
            x: obstacle.x - pad,
            y: obstacle.y - pad,
            width: obstacle.width + pad * 2.0,
            height: obstacle.height + pad * 2.0,
            members: None,
        };
        for segment in points.windows(2) {
            let (a, b) = (segment[0], segment[1]);
            if !segment_intersects_rect(a, b, obstacle) && segment_intersects_rect(a, b, &expanded)
            {
                count += 1;
            }
        }
    }
    count
}

pub(super) fn path_label_near_intersections(
    points: &[(f32, f32)],
    label_obstacles: &[Obstacle],
    ignore_label_id: Option<&str>,
    pad: f32,
) -> usize {
    if points.len() < 2 || label_obstacles.is_empty() || pad <= 0.0 {
        return 0;
    }
    let mut count = 0usize;
    for segment in points.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        for obstacle in label_obstacles {
            if ignore_label_id.is_some_and(|id| id == obstacle.id) {
                continue;
            }
            if segment_intersects_rect(a, b, obstacle) {
                continue;
            }
            let expanded = Obstacle {
                id: String::new(),
                x: obstacle.x - pad,
                y: obstacle.y - pad,
                width: obstacle.width + pad * 2.0,
                height: obstacle.height + pad * 2.0,
                members: None,
            };
            if segment_intersects_rect(a, b, &expanded) {
                count += 1;
            }
        }
    }
    count
}

pub(super) fn segment_to_segment_distance(
    a1: (f32, f32),
    a2: (f32, f32),
    b1: (f32, f32),
    b2: (f32, f32),
) -> f32 {
    if segments_intersect(a1, a2, b1, b2) {
        return 0.0;
    }
    let d1 = point_segment_distance(a1, a2, b1);
    let d2 = point_segment_distance(a1, a2, b2);
    let d3 = point_segment_distance(b1, b2, a1);
    let d4 = point_segment_distance(b1, b2, a2);
    d1.min(d2).min(d3).min(d4)
}

pub(super) fn path_existing_proximity_penalty(
    points: &[(f32, f32)],
    existing_segments: &[Segment],
    clearance: f32,
) -> f32 {
    if points.len() < 2 || existing_segments.is_empty() || clearance <= 0.0 {
        return 0.0;
    }
    let margin = clearance * (1.0 + 1e-3) + PAIR_PRUNE_MARGIN;
    let near = segments_near_path(
        points,
        existing_segments.iter().copied(),
        margin,
        PairPruneRule::NeedsAxisAlignedSide,
    );
    let existing_segments = near.as_deref().unwrap_or(existing_segments);
    let mut penalty = 0.0f32;
    for segment in points.windows(2) {
        let a1 = segment[0];
        let a2 = segment[1];
        for &(b1, b2) in existing_segments {
            let dist = segment_to_segment_distance(a1, a2, b1, b2);
            if dist < clearance {
                penalty += (clearance - dist) / clearance;
            }
        }
    }
    penalty
}

pub(in crate::layout) fn edge_label_anchor_from_points(
    points: &[(f32, f32)],
) -> Option<(f32, f32)> {
    // Center labels should stay on the geometric midpoint of the routed path
    // (arc-length progress 0.5), not merely the midpoint of the longest run.
    path_point_at_progress(points, 0.5)
}

pub(super) fn route_self_loop(
    node: &NodeLayout,
    direction: Direction,
    config: &LayoutConfig,
) -> Vec<(f32, f32)> {
    let pad = config.node_spacing.max(ROUTING_PAD_MIN_SPACING) * ROUTING_PAD_RATIO;
    if is_horizontal(direction) {
        let start = (node.x + node.width, node.y + node.height / 2.0);
        let p1 = (node.x + node.width + pad, node.y + node.height / 2.0);
        let p2 = (node.x + node.width + pad, node.y - pad);
        let p3 = (node.x + node.width / 2.0, node.y - pad);
        let end = (node.x + node.width / 2.0, node.y);
        vec![start, p1, p2, p3, end]
    } else {
        let start = (node.x + node.width / 2.0, node.y + node.height);
        let p1 = (node.x + node.width / 2.0, node.y + node.height + pad);
        let p2 = (node.x + node.width + pad, node.y + node.height + pad);
        let p3 = (node.x + node.width + pad, node.y + node.height / 2.0);
        let end = (node.x + node.width, node.y + node.height / 2.0);
        vec![start, p1, p2, p3, end]
    }
}

pub(super) fn route_self_loop_candidates(node: &NodeLayout, pad: f32) -> Vec<Vec<(f32, f32)>> {
    let x = node.x;
    let y = node.y;
    let w = node.width;
    let h = node.height;
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let left = (x, cy);
    let right = (x + w, cy);
    let top = (cx, y);
    let bottom = (cx, y + h);
    let left_x = x - pad;
    let right_x = x + w + pad;
    let top_y = y - pad;
    let bottom_y = y + h + pad;

    vec![
        // Right-side loops
        vec![right, (right_x, cy), (right_x, top_y), (cx, top_y), top],
        vec![
            right,
            (right_x, cy),
            (right_x, bottom_y),
            (cx, bottom_y),
            bottom,
        ],
        // Left-side loops
        vec![left, (left_x, cy), (left_x, top_y), (cx, top_y), top],
        vec![
            left,
            (left_x, cy),
            (left_x, bottom_y),
            (cx, bottom_y),
            bottom,
        ],
        // Top-side loops
        vec![top, (cx, top_y), (right_x, top_y), (right_x, cy), right],
        vec![top, (cx, top_y), (left_x, top_y), (left_x, cy), left],
        // Bottom-side loops
        vec![
            bottom,
            (cx, bottom_y),
            (right_x, bottom_y),
            (right_x, cy),
            right,
        ],
        vec![
            bottom,
            (cx, bottom_y),
            (left_x, bottom_y),
            (left_x, cy),
            left,
        ],
    ]
}

pub(in crate::layout) fn build_obstacles(
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
    config: &LayoutConfig,
) -> Vec<Obstacle> {
    let mut obstacles = Vec::new();
    let pad = (config.node_spacing * OBSTACLE_PAD_RATIO).max(OBSTACLE_PAD_MIN);
    for node in nodes.values() {
        if node.hidden {
            continue;
        }
        if node.anchor_subgraph.is_some() {
            continue;
        }
        obstacles.push(Obstacle {
            id: node.id.clone(),
            x: node.x - pad,
            y: node.y - pad,
            width: node.width + pad * 2.0,
            height: node.height + pad * 2.0,
            members: None,
        });
    }

    for (idx, sub) in subgraphs.iter().enumerate() {
        let invisible_region = sub.label.trim().is_empty()
            && sub.style.stroke.as_deref() == Some("none")
            && sub.style.fill.as_deref() == Some("none");
        if invisible_region {
            continue;
        }
        let mut members: HashSet<String> = sub.nodes.iter().cloned().collect();
        for node in nodes.values() {
            if node.anchor_subgraph == Some(idx) {
                members.insert(node.id.clone());
            }
        }
        obstacles.push(Obstacle {
            id: format!("subgraph:{}", sub.label),
            x: sub.x - pad,
            y: sub.y - pad,
            width: sub.width + pad * 2.0,
            height: sub.height + pad * 2.0,
            members: Some(members),
        });
    }
    obstacles
}

pub(in crate::layout) fn build_label_obstacles_for_routing(
    nodes: &BTreeMap<String, NodeLayout>,
    subgraphs: &[SubgraphLayout],
) -> Vec<Obstacle> {
    let mut obstacles = Vec::new();

    let node_pad = LABEL_OBSTACLE_NODE_PAD;
    for node in nodes.values() {
        if node.hidden || node.anchor_subgraph.is_some() {
            continue;
        }
        if node.label.width <= 0.0
            || node.label.height <= 0.0
            || node.label.lines.iter().all(|line| line.trim().is_empty())
        {
            continue;
        }
        let x = node.x + (node.width - node.label.width) / 2.0 - node_pad;
        let y = node.y + (node.height - node.label.height) / 2.0 - node_pad;
        obstacles.push(Obstacle {
            id: format!("node-label:{}", node.id),
            x,
            y,
            width: node.label.width + node_pad * 2.0,
            height: node.label.height + node_pad * 2.0,
            members: None,
        });
    }

    let sub_pad = LABEL_OBSTACLE_SUB_PAD;
    for sub in subgraphs {
        if sub.label.trim().is_empty()
            || sub.label_block.width <= 0.0
            || sub.label_block.height <= 0.0
        {
            continue;
        }
        // Approximate the header label box as rendered in flowchart/subgraph mode.
        let x = sub.x + 12.0 - sub_pad;
        let y = sub.y + 6.0 - sub_pad;
        obstacles.push(Obstacle {
            id: format!("subgraph-label:{}", sub.label),
            x,
            y,
            width: sub.label_block.width + sub_pad * 2.0,
            height: sub.label_block.height + sub_pad * 2.0,
            members: None,
        });
    }

    obstacles
}

pub(in crate::layout) fn edge_pair_key(edge: &crate::ir::Edge) -> (String, String) {
    if edge.from <= edge.to {
        (edge.from.clone(), edge.to.clone())
    } else {
        (edge.to.clone(), edge.from.clone())
    }
}

pub(in crate::layout) fn build_edge_pair_counts(
    edges: &[crate::ir::Edge],
) -> HashMap<(String, String), usize> {
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    for edge in edges {
        let key = edge_pair_key(edge);
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

pub(in crate::layout) fn collinear_overlap_length(
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
    d: (f32, f32),
) -> f32 {
    let cross1 = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let cross2 = (b.0 - a.0) * (d.1 - a.1) - (b.1 - a.1) * (d.0 - a.0);
    if cross1.abs() > 1e-6 || cross2.abs() > 1e-6 {
        return 0.0;
    }
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let seg_len_sq = dx * dx + dy * dy;
    if seg_len_sq < 1e-6 {
        return 0.0;
    }
    let proj = |p: (f32, f32)| ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / seg_len_sq;
    let t1 = proj(c);
    let t2 = proj(d);
    let tmin = t1.min(t2);
    let tmax = t1.max(t2);
    let overlap = (tmax.min(1.0) - tmin.max(0.0)).max(0.0);
    overlap * seg_len_sq.sqrt()
}

/// Gap, in layout units, by which a segment's box must clear the query path's
/// box before the pair is pruned from the crossing, overlap and proximity
/// sums. See `segments_near_path` for why this margin and
/// `PAIR_PRUNE_COORD_LIMIT` make every pruned pair contribute exactly nothing.
pub(in crate::layout) const PAIR_PRUNE_MARGIN: f32 = 1.0;

/// Pruning is skipped for any coordinate whose magnitude exceeds this
/// (2^17), and for NaN and infinities. It bounds the f32 rounding error
/// `u * L` (u = 2^-24) to 2^-7 in the pruning proofs below.
const PAIR_PRUNE_COORD_LIMIT: f32 = 131_072.0;

/// A box as `(min_x, min_y, max_x, max_y)`.
pub(super) type PruneBox = (f32, f32, f32, f32);

/// Which pairs a pruning proof covers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::layout) enum PairPruneRule {
    /// Only `collinear_overlap_length` reads the pair: any far pair is pruned.
    AnyPair,
    /// `segments_intersect` also reads the pair: a far pair is pruned only
    /// when one of its two segments is exactly axis-aligned.
    NeedsAxisAlignedSide,
}

fn within_prune_limit(p: (f32, f32)) -> bool {
    p.0.abs() <= PAIR_PRUNE_COORD_LIMIT && p.1.abs() <= PAIR_PRUNE_COORD_LIMIT
}

fn segment_axis_aligned(a: (f32, f32), b: (f32, f32)) -> bool {
    a.0 == b.0 || a.1 == b.1
}

/// Whether segment `a1`-`a2` lies more than `margin` away from box `b` along
/// one axis. False for a segment outside the coordinate limit, and for NaN
/// (every comparison with NaN is false), so such a segment is never pruned.
pub(super) fn boxes_apart(a1: (f32, f32), a2: (f32, f32), b: PruneBox, margin: f32) -> bool {
    within_prune_limit(a1)
        && within_prune_limit(a2)
        && ((a1.0 + margin < b.0 && a2.0 + margin < b.0)
            || (a1.0 - margin > b.2 && a2.0 - margin > b.2)
            || (a1.1 + margin < b.1 && a2.1 + margin < b.1)
            || (a1.1 - margin > b.3 && a2.1 - margin > b.3))
}

/// The box of `points`, or `None` when any point is outside the coordinate
/// limit (or NaN), which turns pruning off for the whole query.
fn path_prune_box(points: &[(f32, f32)]) -> Option<PruneBox> {
    let mut bounds = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    for &p in points {
        if !within_prune_limit(p) {
            return None;
        }
        bounds = (
            bounds.0.min(p.0),
            bounds.1.min(p.1),
            bounds.2.max(p.0),
            bounds.3.max(p.1),
        );
    }
    Some(bounds)
}

/// The segments, in their original order, that may still contribute to a
/// pairwise sum against the query path `points`; `None` means "keep all".
/// Callers then run their original nested loops (query segment outer, kept
/// segment inner), so every surviving pair is evaluated with the same float
/// operations in the same accumulation order, and f32 sums stay bit-equal.
///
/// A segment is dropped only when its box clears the path box by more than
/// `margin` along one axis, so the gap `g` to every query segment satisfies
/// `g > margin - 2uL` after the rounding of `x + margin`, with all
/// coordinates within `L = 2^17` (`u = 2^-24`, `uL = 2^-7`). For such a pair:
///
/// - `collinear_overlap_length` is `+-0.0`. A computed `|cross| <= 1e-6`
///   puts both far points within `1e-3 + 17uL` of the query line, so both
///   project beyond the same endpoint by at least `g - 1e-3 - 17uL`; the
///   computed projection error is below `29uL`, so both computed `t` stay
///   `>= 1` (or `<= 0`) whenever `g > 1e-3 + 46uL`, and the clamped overlap is
///   `max(<= 0, 0)`. Adding `+-0.0` leaves a sum that starts at `+0.0`
///   unchanged.
/// - `segments_intersect` is false. Its `on_segment` tests need a point
///   within `1e-6` of the other box. Its proper-crossing test needs strictly
///   opposite `orient` signs on both sides. Against an exactly axis-aligned
///   segment `orient` reduces to one product of two rounded differences, so
///   its sign is exact (or zero), which forces the other segment to straddle
///   that axis line: the gap is then along the other axis, where the true
///   `orient` values of the far segment's endpoints share one sign with
///   magnitude at least `|delta| * g` against a rounding error of at most
///   `|delta| * 12uL`. So `g > 13uL` suffices. Two diagonal segments have no
///   such bound, hence `PairPruneRule::NeedsAxisAlignedSide`.
/// - `segment_to_segment_distance` is at least `g - 3uL`, since every
///   clamped projection stays within `3uL` of its segment's box; with
///   `margin = clearance * (1 + 1e-3) + PAIR_PRUNE_MARGIN` that is never
///   below `clearance`, so `dist < clearance` is false.
///
/// `PAIR_PRUNE_MARGIN = 1.0` clears every bound above (the largest is
/// `1e-3 + 48uL < 0.38`).
pub(in crate::layout) fn segments_near_path(
    points: &[(f32, f32)],
    segments: impl Iterator<Item = Segment>,
    margin: f32,
    rule: PairPruneRule,
) -> Option<Vec<Segment>> {
    let path_box = path_prune_box(points)?;
    let path_axis_aligned = rule == PairPruneRule::AnyPair
        || points
            .windows(2)
            .all(|segment| segment_axis_aligned(segment[0], segment[1]));
    Some(
        segments
            .filter(|&(b1, b2)| {
                !(boxes_apart(b1, b2, path_box, margin)
                    && (path_axis_aligned || segment_axis_aligned(b1, b2)))
            })
            .collect(),
    )
}

pub(in crate::layout) fn edge_crossings_with_existing(
    points: &[(f32, f32)],
    existing: &[Segment],
) -> (usize, f32) {
    if points.len() < 2 || existing.is_empty() {
        return (0, 0.0);
    }
    let near = segments_near_path(
        points,
        existing.iter().copied(),
        PAIR_PRUNE_MARGIN,
        PairPruneRule::NeedsAxisAlignedSide,
    );
    let existing = near.as_deref().unwrap_or(existing);
    let mut crossings = 0usize;
    let mut overlap = 0.0f32;
    for segment in points.windows(2) {
        let a1 = segment[0];
        let a2 = segment[1];
        for &(b1, b2) in existing {
            if (a1.0 - b1.0).abs() < 1e-6 && (a1.1 - b1.1).abs() < 1e-6
                || (a1.0 - b2.0).abs() < 1e-6 && (a1.1 - b2.1).abs() < 1e-6
                || (a2.0 - b1.0).abs() < 1e-6 && (a2.1 - b1.1).abs() < 1e-6
                || (a2.0 - b2.0).abs() < 1e-6 && (a2.1 - b2.1).abs() < 1e-6
            {
                continue;
            }
            overlap += collinear_overlap_length(a1, a2, b1, b2);
            if segments_intersect(a1, a2, b1, b2) {
                crossings += 1;
            }
        }
    }
    (crossings, overlap)
}
