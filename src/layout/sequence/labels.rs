use std::collections::BTreeMap;

use super::geom::{
    distance, label_rect, point_to_polyline_distance, polyline_rect_gap, rect_overlap_area,
    sequence_segment_intersects_rect,
};
use super::{
    DiagramData, EdgeLayout, Layout, Lifeline, NodeLayout, Rect, SEQUENCE_CENTER_LABEL_FAR_GAP,
    SEQUENCE_CENTER_LABEL_GAP_MAX, SEQUENCE_CENTER_LABEL_GAP_MIN,
    SEQUENCE_CENTER_LABEL_TANGENT_FAR_WEIGHT, SEQUENCE_CENTER_LABEL_TANGENT_LINEAR_WEIGHT,
    SEQUENCE_CENTER_LABEL_TANGENT_QUAD_WEIGHT, SEQUENCE_CENTER_LABEL_TANGENT_SOFT_LIMIT,
    SEQUENCE_ENDPOINT_LABEL_FAR_GAP, SEQUENCE_ENDPOINT_LABEL_GAP_MAX,
    SEQUENCE_ENDPOINT_LABEL_GAP_MIN, SEQUENCE_ENDPOINT_LABEL_GAP_TARGET,
    SEQUENCE_ENDPOINT_LABEL_PAD_X, SEQUENCE_ENDPOINT_LABEL_PAD_Y, SEQUENCE_LABEL_PAD_X,
    SEQUENCE_LABEL_PAD_Y, SEQUENCE_LABEL_TOUCH_EPS, SequenceActivationLayout, SequenceFrameLayout,
    SequenceLabelPlacementMode, SequenceNoteLayout, SequenceNumberLayout, TextBlock, Theme,
};

pub(in crate::layout) fn resolve_sequence_label_positions(layout: &mut Layout, theme: &Theme) {
    let Layout {
        nodes,
        edges,
        diagram,
        ..
    } = layout;
    let DiagramData::Sequence(seq) = diagram else {
        return;
    };
    place_sequence_label_anchors(
        edges,
        nodes,
        &seq.lifelines,
        &seq.footboxes,
        &seq.frames,
        &seq.notes,
        &seq.activations,
        &seq.numbers,
        theme,
    );
}

fn place_sequence_label_anchors(
    edges: &mut [EdgeLayout],
    nodes: &BTreeMap<String, NodeLayout>,
    lifelines: &[Lifeline],
    footboxes: &[NodeLayout],
    frames: &[SequenceFrameLayout],
    notes: &[SequenceNoteLayout],
    activations: &[SequenceActivationLayout],
    numbers: &[SequenceNumberLayout],
    theme: &Theme,
) {
    if edges.is_empty() {
        return;
    }

    let mut occupied: Vec<Rect> = Vec::new();
    for node in nodes.values() {
        occupied.push((node.x, node.y, node.width, node.height));
    }
    for lifeline in lifelines {
        occupied.push((
            lifeline.x - 1.5,
            lifeline.y1,
            3.0,
            (lifeline.y2 - lifeline.y1).max(0.0),
        ));
    }
    for footbox in footboxes {
        occupied.push((footbox.x, footbox.y, footbox.width, footbox.height));
    }
    for frame in frames {
        occupied.push(frame.label_box);
        let line_pad = 1.5;
        occupied.push((
            frame.x - line_pad,
            frame.y - line_pad,
            frame.width + line_pad * 2.0,
            line_pad * 2.0,
        ));
        occupied.push((
            frame.x - line_pad,
            frame.y + frame.height - line_pad,
            frame.width + line_pad * 2.0,
            line_pad * 2.0,
        ));
        occupied.push((
            frame.x - line_pad,
            frame.y - line_pad,
            line_pad * 2.0,
            frame.height + line_pad * 2.0,
        ));
        occupied.push((
            frame.x + frame.width - line_pad,
            frame.y - line_pad,
            line_pad * 2.0,
            frame.height + line_pad * 2.0,
        ));
        let section_pad_x = (theme.font_size * 0.18).max(1.5);
        let section_pad_y = (theme.font_size * 0.15).max(1.2);
        for label in &frame.section_labels {
            occupied.push((
                label.x - label.text.width / 2.0 - section_pad_x,
                label.y - label.text.height / 2.0 - section_pad_y,
                label.text.width + section_pad_x * 2.0,
                label.text.height + section_pad_y * 2.0,
            ));
        }
        for divider in &frame.dividers {
            occupied.push((frame.x, *divider - line_pad, frame.width, line_pad * 2.0));
        }
    }
    for note in notes {
        occupied.push((note.x, note.y, note.width, note.height));
    }
    for activation in activations {
        occupied.push((
            activation.x,
            activation.y,
            activation.width,
            activation.height,
        ));
    }
    let number_r = (theme.font_size * 0.45).max(6.0);
    for number in numbers {
        occupied.push((
            number.x - number_r,
            number.y - number_r,
            number_r * 2.0,
            number_r * 2.0,
        ));
    }

    let edge_paths: Vec<Vec<(f32, f32)>> = edges.iter().map(|edge| edge.points.clone()).collect();
    for idx in 0..edges.len() {
        if let Some(label) = edges[idx].label.clone() {
            let mut anchor = choose_sequence_center_label_anchor(
                &edge_paths[idx],
                &label,
                &occupied,
                &edge_paths,
                idx,
                theme,
            );
            // A label too wide for the room between two lifelines finds no
            // free place on its arrow and ends up beside the diagram. Let
            // it lie across the lifelines its own message crosses instead,
            // as mermaid.js draws every message label.
            if !label_is_over_its_message(anchor, &label, &edge_paths[idx]) {
                let free = without_crossed_lifelines(&occupied, lifelines, &edge_paths[idx]);
                let retry = choose_sequence_center_label_anchor(
                    &edge_paths[idx],
                    &label,
                    &free,
                    &edge_paths,
                    idx,
                    theme,
                );
                if label_is_over_its_message(retry, &label, &edge_paths[idx]) {
                    anchor = retry;
                }
            }
            edges[idx].label_anchor = Some(anchor);
            occupied.push(label_rect(
                anchor,
                &label,
                SEQUENCE_LABEL_PAD_X,
                SEQUENCE_LABEL_PAD_Y,
            ));
        }

        if let Some(label) = edges[idx].start_label.clone() {
            let anchor = choose_sequence_endpoint_label_anchor(
                &edge_paths[idx],
                &label,
                true,
                &occupied,
                &edge_paths,
                idx,
                theme,
            );
            edges[idx].start_label_anchor = anchor;
            if let Some(center) = anchor {
                occupied.push(label_rect(
                    center,
                    &label,
                    SEQUENCE_ENDPOINT_LABEL_PAD_X,
                    SEQUENCE_ENDPOINT_LABEL_PAD_Y,
                ));
            }
        }

        if let Some(label) = edges[idx].end_label.clone() {
            let anchor = choose_sequence_endpoint_label_anchor(
                &edge_paths[idx],
                &label,
                false,
                &occupied,
                &edge_paths,
                idx,
                theme,
            );
            edges[idx].end_label_anchor = anchor;
            if let Some(center) = anchor {
                occupied.push(label_rect(
                    center,
                    &label,
                    SEQUENCE_ENDPOINT_LABEL_PAD_X,
                    SEQUENCE_ENDPOINT_LABEL_PAD_Y,
                ));
            }
        }
    }
}

/// The left and right ends of a straight message between two lifelines;
/// `None` for a message to oneself, which is a loop.
fn message_extent(points: &[(f32, f32)]) -> Option<(f32, f32)> {
    let [(x1, _), (x2, _)] = points else {
        return None;
    };
    Some((x1.min(*x2), x1.max(*x2)))
}

/// Whether a label centred on `anchor` lies between the ends of its
/// message. True for a message to oneself, whose label sits beside it.
fn label_is_over_its_message(anchor: (f32, f32), label: &TextBlock, points: &[(f32, f32)]) -> bool {
    let Some((left, right)) = message_extent(points) else {
        return true;
    };
    let half = label.width / 2.0;
    // A label wider than its message cannot lie inside it: its centre must.
    if label.width > right - left {
        return anchor.0 >= left && anchor.0 <= right;
    }
    anchor.0 - half >= left && anchor.0 + half <= right
}

/// `occupied` without the lifelines the message along `points` crosses.
fn without_crossed_lifelines(
    occupied: &[Rect],
    lifelines: &[Lifeline],
    points: &[(f32, f32)],
) -> Vec<Rect> {
    let Some((left, right)) = message_extent(points) else {
        return occupied.to_vec();
    };
    let crossed = |rect: &Rect| {
        lifelines.iter().any(|lifeline| {
            lifeline.x > left + 1.0
                && lifeline.x < right - 1.0
                && *rect
                    == (
                        lifeline.x - 1.5,
                        lifeline.y1,
                        3.0,
                        (lifeline.y2 - lifeline.y1).max(0.0),
                    )
        })
    };
    occupied
        .iter()
        .copied()
        .filter(|rect| !crossed(rect))
        .collect()
}

pub(super) fn choose_sequence_center_label_anchor(
    points: &[(f32, f32)],
    label: &TextBlock,
    occupied: &[Rect],
    edge_paths: &[Vec<(f32, f32)>],
    edge_idx: usize,
    theme: &Theme,
) -> (f32, f32) {
    let (anchor, dir) = edge_midpoint_with_direction(points);
    let normal = (-dir.1, dir.0);
    let normal_step = (label.height * 0.5 + SEQUENCE_LABEL_PAD_Y).max(6.0);
    let tangent_step = (label.width + theme.font_size * 0.35).max(10.0) * 0.24;
    // Path-first search: keep center labels on their own message path and slide
    // along the path before moving off-path.
    let tangent_offsets_primary = [
        0.0, -0.25, 0.25, -0.55, 0.55, -0.95, 0.95, -1.45, 1.45, -2.1, 2.1, -2.9, 2.9, -3.8, 3.8,
        -4.9, 4.9, -6.2, 6.2,
    ];
    let tangent_offsets_wide = [
        0.0, -0.35, 0.35, -0.75, 0.75, -1.3, 1.3, -2.0, 2.0, -2.9, 2.9, -4.0, 4.0, -5.3, 5.3, -6.8,
        6.8, -8.4, 8.4,
    ];
    let normal_offsets_optimal = [-1.2, 1.2, -1.35, 1.35, -1.5, 1.5];
    let normal_offsets_near_optimal = [-1.05, 1.05, -1.8, 1.8, -2.25, 2.25];
    let normal_offsets_fallback = [
        -0.9, 0.9, -2.7, 2.7, -3.4, 3.4, -4.4, 4.4, -5.8, 5.8, -7.4, 7.4,
    ];
    let mut best = anchor;
    let mut best_score = f32::INFINITY;

    let mut evaluate_band = |tangent_offsets: &[f32], normal_offsets: &[f32]| {
        for t in tangent_offsets {
            for n in normal_offsets {
                let center = (
                    anchor.0 + dir.0 * tangent_step * *t + normal.0 * normal_step * *n,
                    anchor.1 + dir.1 * tangent_step * *t + normal.1 * normal_step * *n,
                );
                let rect = label_rect(center, label, SEQUENCE_LABEL_PAD_X, SEQUENCE_LABEL_PAD_Y);
                let mut score = sequence_label_penalty(
                    rect,
                    center,
                    anchor,
                    points,
                    label.height,
                    occupied,
                    SequenceLabelPlacementMode::Center,
                );
                score += sequence_edge_overlap_penalty(rect, edge_paths, edge_idx);
                let own_dist = point_to_polyline_distance(center, points);
                score += own_dist * 0.045;
                // Keep center labels near message midpoint. We still allow drift
                // when required to resolve overlaps, but large tangent shifts are
                // strongly discouraged versus vertical escape.
                let tangent_abs = t.abs();
                score += tangent_abs * SEQUENCE_CENTER_LABEL_TANGENT_LINEAR_WEIGHT;
                score += tangent_abs * tangent_abs * SEQUENCE_CENTER_LABEL_TANGENT_QUAD_WEIGHT;
                if tangent_abs > SEQUENCE_CENTER_LABEL_TANGENT_SOFT_LIMIT {
                    score += (tangent_abs - SEQUENCE_CENTER_LABEL_TANGENT_SOFT_LIMIT)
                        * SEQUENCE_CENTER_LABEL_TANGENT_FAR_WEIGHT;
                }
                if dir.0.abs() > dir.1.abs() && center.1 > anchor.1 {
                    // Keep horizontal message labels out of the row below.
                    score += 0.3;
                }
                if score < best_score {
                    best_score = score;
                    best = center;
                }
            }
        }
    };

    evaluate_band(&tangent_offsets_primary, &normal_offsets_optimal);
    evaluate_band(&tangent_offsets_primary, &normal_offsets_near_optimal);
    evaluate_band(&tangent_offsets_wide, &normal_offsets_fallback);

    best
}

fn choose_sequence_endpoint_label_anchor(
    points: &[(f32, f32)],
    label: &TextBlock,
    start: bool,
    occupied: &[Rect],
    edge_paths: &[Vec<(f32, f32)>],
    edge_idx: usize,
    theme: &Theme,
) -> Option<(f32, f32)> {
    let ((anchor_x, anchor_y), dir) = sequence_endpoint_base(points, start, theme)?;
    let normal = (-dir.1, dir.0);
    let base_step = (theme.font_size * 0.45).max(6.0);
    let tangent_offsets = [0.0, 0.6, -0.6, 1.2, -1.2, 2.0, -2.0, 2.9, -2.9];
    let normal_offsets = [0.35, -0.35, 0.75, -0.75, 1.1, -1.1, 1.45, -1.45, 1.8, -1.8];
    let anchor = (anchor_x, anchor_y);
    let mut best = anchor;
    let mut best_score = f32::INFINITY;

    for t in tangent_offsets {
        for n in normal_offsets {
            let center = (
                anchor.0 + dir.0 * base_step * t + normal.0 * base_step * n,
                anchor.1 + dir.1 * base_step * t + normal.1 * base_step * n,
            );
            let rect = label_rect(
                center,
                label,
                SEQUENCE_ENDPOINT_LABEL_PAD_X,
                SEQUENCE_ENDPOINT_LABEL_PAD_Y,
            );
            let mut score = sequence_label_penalty(
                rect,
                center,
                anchor,
                points,
                label.height,
                occupied,
                SequenceLabelPlacementMode::Endpoint,
            );
            score += sequence_edge_overlap_penalty(rect, edge_paths, edge_idx);
            score += distance(center, anchor) * 0.05;
            if score < best_score {
                best_score = score;
                best = center;
            }
        }
    }

    Some(best)
}

fn sequence_endpoint_base(
    points: &[(f32, f32)],
    start: bool,
    theme: &Theme,
) -> Option<((f32, f32), (f32, f32))> {
    if points.len() < 2 {
        return None;
    }
    let (p0, p1) = if start {
        (points[0], points[1])
    } else {
        (points[points.len() - 1], points[points.len() - 2])
    };
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        return None;
    }
    let dir = (dx / len, dy / len);
    let offset = (theme.font_size * 0.45).max(6.0);
    let anchor = (p0.0 + dir.0 * offset * 1.4, p0.1 + dir.1 * offset * 1.4);
    Some((anchor, dir))
}

fn edge_midpoint_with_direction(points: &[(f32, f32)]) -> ((f32, f32), (f32, f32)) {
    if points.len() < 2 {
        let point = points.first().copied().unwrap_or((0.0, 0.0));
        return (point, (1.0, 0.0));
    }
    let mut lengths = Vec::with_capacity(points.len().saturating_sub(1));
    let mut total = 0.0f32;
    for segment in points.windows(2) {
        let len = distance(segment[0], segment[1]);
        lengths.push(len);
        total += len;
    }
    if total <= f32::EPSILON {
        let dx = points[1].0 - points[0].0;
        let dy = points[1].1 - points[0].1;
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        return (points[0], (dx / len, dy / len));
    }
    let target = total * 0.5;
    let mut acc = 0.0f32;
    for (idx, len) in lengths.iter().copied().enumerate() {
        if acc + len >= target {
            let seg = (points[idx], points[idx + 1]);
            let local_t = ((target - acc) / len.max(1e-6)).clamp(0.0, 1.0);
            let point = (
                seg.0.0 + (seg.1.0 - seg.0.0) * local_t,
                seg.0.1 + (seg.1.1 - seg.0.1) * local_t,
            );
            let dx = seg.1.0 - seg.0.0;
            let dy = seg.1.1 - seg.0.1;
            let dlen = (dx * dx + dy * dy).sqrt().max(1e-6);
            return (point, (dx / dlen, dy / dlen));
        }
        acc += len;
    }
    let last = points[points.len() - 1];
    let prev = points[points.len() - 2];
    let dx = last.0 - prev.0;
    let dy = last.1 - prev.1;
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    (last, (dx / len, dy / len))
}

fn sequence_label_penalty(
    rect: Rect,
    center: (f32, f32),
    anchor: (f32, f32),
    own_points: &[(f32, f32)],
    label_height: f32,
    occupied: &[Rect],
    mode: SequenceLabelPlacementMode,
) -> f32 {
    let mut overlap_area_sum = 0.0f32;
    let mut overlap_count = 0usize;
    for obstacle in occupied {
        let area = rect_overlap_area(rect, *obstacle);
        if area > 0.0 {
            overlap_count += 1;
            overlap_area_sum += area;
        }
    }
    let own_gap = polyline_rect_gap(own_points, rect);
    let gap_penalty = match mode {
        SequenceLabelPlacementMode::Center => {
            let (target_gap, too_close_limit) = sequence_center_gap_profile(label_height);
            if !own_gap.is_finite() {
                150.0
            } else if own_gap <= too_close_limit {
                140.0 + (too_close_limit - own_gap).max(0.0) * 28.0
            } else if own_gap < SEQUENCE_CENTER_LABEL_GAP_MIN {
                let delta =
                    (SEQUENCE_CENTER_LABEL_GAP_MIN - own_gap) / SEQUENCE_CENTER_LABEL_GAP_MIN;
                delta * delta * 22.0
            } else if own_gap <= SEQUENCE_CENTER_LABEL_GAP_MAX {
                let delta = (own_gap - target_gap) / target_gap.max(1e-3);
                delta * delta * 0.85
            } else {
                let far = own_gap - SEQUENCE_CENTER_LABEL_GAP_MAX;
                let mut penalty = far * far * 1.7 + far * 0.35;
                if own_gap > SEQUENCE_CENTER_LABEL_FAR_GAP {
                    penalty += (own_gap - SEQUENCE_CENTER_LABEL_FAR_GAP) * 0.7;
                }
                penalty
            }
        }
        SequenceLabelPlacementMode::Endpoint => {
            let mut penalty = 0.0f32;
            if own_gap <= SEQUENCE_LABEL_TOUCH_EPS {
                penalty += 120.0 + (SEQUENCE_LABEL_TOUCH_EPS - own_gap).max(0.0) * 30.0;
            } else if own_gap < SEQUENCE_ENDPOINT_LABEL_GAP_MIN {
                let delta = (SEQUENCE_ENDPOINT_LABEL_GAP_MIN - own_gap)
                    / SEQUENCE_ENDPOINT_LABEL_GAP_MIN.max(1e-3);
                penalty += delta * delta * 14.0;
            } else if own_gap <= SEQUENCE_ENDPOINT_LABEL_GAP_MAX {
                let delta = (own_gap - SEQUENCE_ENDPOINT_LABEL_GAP_TARGET)
                    / SEQUENCE_ENDPOINT_LABEL_GAP_TARGET.max(1e-3);
                penalty += delta * delta * 0.9;
            } else {
                let far = own_gap - SEQUENCE_ENDPOINT_LABEL_GAP_MAX;
                penalty += far * far * 2.4 + far * 0.4;
                if own_gap > SEQUENCE_ENDPOINT_LABEL_FAR_GAP {
                    penalty += (own_gap - SEQUENCE_ENDPOINT_LABEL_FAR_GAP) * 0.9;
                }
            }
            penalty
        }
    };
    let anchor_weight = match mode {
        SequenceLabelPlacementMode::Center => 0.018,
        SequenceLabelPlacementMode::Endpoint => 0.025,
    };
    let overlap_penalty = if overlap_count == 0 {
        0.0
    } else {
        10_000.0 + overlap_count as f32 * 1_000.0 + overlap_area_sum * 4.0
    };
    overlap_penalty + gap_penalty + distance(center, anchor) * anchor_weight
}

pub(super) fn sequence_center_gap_profile(label_height: f32) -> (f32, f32) {
    let h = label_height.max(1.0);
    let target = (h * 0.16).clamp(2.8, 4.8);
    let too_close = (h * 0.10).clamp(1.2, 2.6);
    (target, too_close)
}

fn sequence_edge_overlap_penalty(
    rect: Rect,
    edge_paths: &[Vec<(f32, f32)>],
    edge_idx: usize,
) -> f32 {
    let mut hits = 0usize;
    for (idx, points) in edge_paths.iter().enumerate() {
        if idx == edge_idx || points.len() < 2 {
            continue;
        }
        if points
            .windows(2)
            .any(|segment| sequence_segment_intersects_rect(segment[0], segment[1], rect))
        {
            hits += 1;
        }
    }
    if hits == 0 {
        0.0
    } else {
        1.0 + hits as f32 * 4.0
    }
}
