use std::collections::BTreeMap;

use super::{
    NodeLayout, Rect, SequenceCtx, SequenceFrameLayout, SequenceLabel, SequenceState,
    measure_sequence_text, sequence_lane_center,
};
use crate::ir::{Graph, SequenceFrame, SequenceFrameKind, SequenceFrameSection};

pub(super) fn layout_sequence_frames(
    ctx: &SequenceCtx<'_>,
    state: &SequenceState,
) -> Vec<SequenceFrameLayout> {
    let graph = ctx.graph;
    let mut sequence_frames = Vec::new();
    if !graph.sequence_frames.is_empty() && !state.message_ys.is_empty() {
        let mut frames: Vec<(usize, &SequenceFrame)> =
            graph.sequence_frames.iter().enumerate().collect();
        frames.sort_by(|(_, a), (_, b)| {
            a.start_idx
                .cmp(&b.start_idx)
                .then_with(|| b.end_idx.cmp(&a.end_idx))
        });
        for (source, frame) in frames {
            if let Some(mut frame_layout) = layout_sequence_frame(ctx, state, frame) {
                frame_layout.source = source;
                sequence_frames.push(frame_layout);
            }
        }
    }
    sequence_frames
}

/// Lays out one frame; `None` is the original loop's `continue` (an empty or
/// out-of-range frame, or one with no finite lane centre).
fn layout_sequence_frame(
    ctx: &SequenceCtx<'_>,
    state: &SequenceState,
    frame: &SequenceFrame,
) -> Option<SequenceFrameLayout> {
    let theme = ctx.theme;
    if frame.start_idx >= frame.end_idx || frame.start_idx >= state.message_ys.len() {
        return None;
    }

    let (min_center_x, max_center_x) = sequence_frame_center_range(ctx.graph, &state.nodes, frame)?;

    let frame_pad_x = (theme.font_size * 0.7).max(11.0);
    let frame_x = min_center_x - frame_pad_x;
    let frame_width = (max_center_x - min_center_x) + frame_pad_x + theme.font_size * 1.05;

    let (first_y, min_y, max_y) = sequence_frame_y_span(state, frame);
    let top_offset = (state.base_spacing * 1.8).max(theme.font_size * 3.9);
    let bottom_offset = (theme.font_size * 0.85).max(12.0);
    let frame_y = min_y - top_offset;
    let frame_height = (max_y - min_y).max(0.0) + top_offset + bottom_offset;

    let (label_box, label) = sequence_frame_label(ctx, frame.kind, frame_x, frame_y);

    let dividers = sequence_frame_dividers(ctx, state, &frame.sections, first_y);

    let section_labels = sequence_frame_section_labels(
        ctx,
        &frame.sections,
        (frame_x, frame_y, frame_width, frame_height),
        label_box,
        &dividers,
    );

    Some(SequenceFrameLayout {
        source: 0,
        kind: frame.kind,
        x: frame_x,
        y: frame_y,
        width: frame_width,
        height: frame_height,
        label_box,
        label,
        section_labels,
        dividers,
    })
}

/// The min / max lane centre of the frame's messages, falling back to every
/// lane when none is finite; `None` when even the fallback is not finite.
fn sequence_frame_center_range(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    frame: &SequenceFrame,
) -> Option<(f32, f32)> {
    let mut min_center_x = f32::INFINITY;
    let mut max_center_x = f32::NEG_INFINITY;
    for edge in graph
        .edges
        .iter()
        .skip(frame.start_idx)
        .take(frame.end_idx.saturating_sub(frame.start_idx))
    {
        if let Some(node) = nodes.get(&edge.from) {
            let center = sequence_lane_center(node);
            min_center_x = min_center_x.min(center);
            max_center_x = max_center_x.max(center);
        }
        if let Some(node) = nodes.get(&edge.to) {
            let center = sequence_lane_center(node);
            min_center_x = min_center_x.min(center);
            max_center_x = max_center_x.max(center);
        }
    }
    if !min_center_x.is_finite() || !max_center_x.is_finite() {
        for node in nodes.values() {
            let center = sequence_lane_center(node);
            min_center_x = min_center_x.min(center);
            max_center_x = max_center_x.max(center);
        }
    }
    if !min_center_x.is_finite() || !max_center_x.is_finite() {
        return None;
    }
    Some((min_center_x, max_center_x))
}

/// Returns `(first_y, min_y, max_y)`: the first message row and the vertical
/// span of the frame's messages and notes.
fn sequence_frame_y_span(state: &SequenceState, frame: &SequenceFrame) -> (f32, f32, f32) {
    let message_ys = &state.message_ys;
    let first_y = message_ys
        .get(frame.start_idx)
        .copied()
        .unwrap_or(state.message_cursor);
    let last_y = message_ys
        .get(frame.end_idx.saturating_sub(1))
        .copied()
        .unwrap_or(first_y);
    let mut min_y = first_y;
    let mut max_y = last_y;
    for note in &state.notes {
        if note.index >= frame.start_idx && note.index <= frame.end_idx {
            min_y = min_y.min(note.y);
            max_y = max_y.max(note.y + note.height);
        }
    }
    (first_y, min_y, max_y)
}

/// Returns the frame's label box `(x, y, w, h)` and the kind label centred in it.
fn sequence_frame_label(
    ctx: &SequenceCtx<'_>,
    kind: SequenceFrameKind,
    frame_x: f32,
    frame_y: f32,
) -> (Rect, SequenceLabel) {
    let theme = ctx.theme;
    let frame_label_text = match kind {
        crate::ir::SequenceFrameKind::Alt => "alt",
        crate::ir::SequenceFrameKind::Opt => "opt",
        crate::ir::SequenceFrameKind::Loop => "loop",
        crate::ir::SequenceFrameKind::Par => "par",
        crate::ir::SequenceFrameKind::Rect => "rect",
        crate::ir::SequenceFrameKind::Critical => "critical",
        crate::ir::SequenceFrameKind::Break => "break",
    };
    let label_block = measure_sequence_text(frame_label_text, theme, ctx.config);
    let label_box_w = (label_block.width + theme.font_size * 1.2).max(theme.font_size * 3.1);
    let label_box_h = (theme.font_size * 1.25).max(20.0);
    let label_box_x = frame_x;
    let label_box_y = frame_y;
    let label = SequenceLabel {
        x: label_box_x + label_box_w / 2.0,
        y: label_box_y + label_box_h / 2.0,
        text: label_block,
    };
    ((label_box_x, label_box_y, label_box_w, label_box_h), label)
}

fn sequence_frame_dividers(
    ctx: &SequenceCtx<'_>,
    state: &SequenceState,
    sections: &[SequenceFrameSection],
    first_y: f32,
) -> Vec<f32> {
    let mut dividers = Vec::new();
    let divider_offset = ctx.theme.font_size * 0.9;
    for window in sections.windows(2) {
        let prev_end = window[0].end_idx;
        let base_y = state
            .message_ys
            .get(prev_end.saturating_sub(1))
            .copied()
            .unwrap_or(first_y);
        dividers.push(base_y + divider_offset);
    }
    dividers
}

/// `frame_rect` is the frame's `(x, y, width, height)`; `label_box` comes from
/// `sequence_frame_label`.
fn sequence_frame_section_labels(
    ctx: &SequenceCtx<'_>,
    sections: &[SequenceFrameSection],
    frame_rect: Rect,
    label_box: Rect,
    dividers: &[f32],
) -> Vec<SequenceLabel> {
    let theme = ctx.theme;
    let (frame_x, frame_y, frame_width, _) = frame_rect;
    let (_, _, label_box_w, label_box_h) = label_box;
    let mut section_labels = Vec::new();
    let label_offset = theme.font_size * 0.7;
    for (section_idx, section) in sections.iter().enumerate() {
        if let Some(label) = &section.label {
            let display = format!("[{}]", label);
            let block = measure_sequence_text(&display, theme, ctx.config);
            let label_y = if section_idx == 0 {
                frame_y + label_box_h - theme.font_size * 0.15
            } else {
                dividers
                    .get(section_idx - 1)
                    .copied()
                    .unwrap_or(frame_y + label_offset)
                    + theme.font_size * 0.9
            };
            let side_pad = theme.font_size * 0.45;
            let frame_center_x = frame_x + frame_width / 2.0;
            let clamp_or_midpoint = |preferred: f32, min_x: f32, max_x: f32| {
                if min_x <= max_x {
                    preferred.clamp(min_x, max_x)
                } else {
                    (min_x + max_x) / 2.0
                }
            };
            let label_x = if section_idx == 0 {
                let preferred = frame_x + label_box_w + theme.font_size * 3.0 + block.width / 2.0;
                let min_x = frame_x + block.width / 2.0 + theme.font_size * 0.4;
                let max_x = frame_x + frame_width - block.width / 2.0 - theme.font_size * 0.4;
                clamp_or_midpoint(preferred, min_x, max_x)
            } else {
                let preferred = frame_center_x;
                let min_x = frame_x + block.width / 2.0 + side_pad;
                let max_x = frame_x + frame_width - block.width / 2.0 - side_pad;
                clamp_or_midpoint(preferred, min_x, max_x)
            };
            section_labels.push(SequenceLabel {
                x: label_x,
                y: label_y,
                text: block,
            });
        }
    }
    section_labels
}
