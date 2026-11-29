use std::collections::{BTreeMap, HashMap};

use super::{
    Lifeline, NodeLayout, SequenceActivationLayout, SequenceBoxLayout, SequenceCtx,
    SequenceGeometry, SequenceNumberLayout, SequenceState, measure_sequence_text,
    sequence_lane_center,
};
use crate::ir::{Graph, SequenceActivation};

/// The y where lifelines end: below the last message and the last note,
/// plus the footbox gap.
pub(super) fn sequence_lifeline_end(
    state: &SequenceState,
    geometry: SequenceGeometry,
    lifeline_start: f32,
) -> f32 {
    let mut last_message_y = state
        .message_ys
        .last()
        .copied()
        .unwrap_or(lifeline_start + state.base_spacing);
    for note in &state.notes {
        last_message_y = last_message_y.max(note.y + note.height);
    }
    last_message_y + geometry.footbox_gap
}

pub(super) fn build_sequence_lifelines(
    participants: &[String],
    nodes: &BTreeMap<String, NodeLayout>,
    lifeline_start: f32,
    lifeline_end: f32,
) -> Vec<Lifeline> {
    participants
        .iter()
        .filter_map(|id| nodes.get(id))
        .map(|node| Lifeline {
            id: node.id.clone(),
            x: sequence_lane_center(node),
            y1: lifeline_start,
            y2: lifeline_end,
        })
        .collect::<Vec<_>>()
}

pub(super) fn build_sequence_footboxes(
    participants: &[String],
    nodes: &BTreeMap<String, NodeLayout>,
    lifeline_end: f32,
) -> Vec<NodeLayout> {
    participants
        .iter()
        .filter_map(|id| nodes.get(id))
        .map(|node| {
            let mut foot = node.clone();
            foot.y = lifeline_end;
            foot
        })
        .collect::<Vec<_>>()
}

pub(super) fn layout_sequence_boxes(
    ctx: &SequenceCtx<'_>,
    nodes: &BTreeMap<String, NodeLayout>,
    sequence_footboxes: &[NodeLayout],
    lifeline_end: f32,
) -> Vec<SequenceBoxLayout> {
    let graph = ctx.graph;
    let theme = ctx.theme;
    let mut sequence_boxes = Vec::new();
    if !graph.sequence_boxes.is_empty() {
        let pad_x = ctx.geometry.lane_side_pad_x;
        let pad_y = theme.font_size * 0.6;
        let bottom = sequence_footboxes
            .iter()
            .map(|foot| foot.y + foot.height)
            .fold(lifeline_end, f32::max);
        for seq_box in &graph.sequence_boxes {
            let mut min_center_x = f32::INFINITY;
            let mut max_center_x = f32::NEG_INFINITY;
            for participant in &seq_box.participants {
                if let Some(node) = nodes.get(participant) {
                    let center = sequence_lane_center(node);
                    min_center_x = min_center_x.min(center);
                    max_center_x = max_center_x.max(center);
                }
            }
            if !min_center_x.is_finite() || !max_center_x.is_finite() {
                continue;
            }
            let x = min_center_x - pad_x;
            let width = (max_center_x - min_center_x) + pad_x * 2.0;
            let label = seq_box
                .label
                .as_ref()
                .map(|text| measure_sequence_text(text, theme, ctx.config));
            sequence_boxes.push(SequenceBoxLayout {
                x,
                y: 0.0,
                width,
                height: bottom + pad_y,
                label,
                color: seq_box.color.clone(),
            });
        }
    }
    sequence_boxes
}

/// Activation events in `(index, declaration order)` order, each tagged with
/// both sort keys.
fn sorted_sequence_activation_events(graph: &Graph) -> Vec<(usize, usize, SequenceActivation)> {
    let mut events = graph
        .sequence_activations
        .iter()
        .cloned()
        .enumerate()
        .map(|(order, event)| (event.index, order, event))
        .collect::<Vec<_>>();
    events.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    events
}

pub(super) fn layout_sequence_activations(
    ctx: &SequenceCtx<'_>,
    state: &SequenceState,
    lifeline_start: f32,
) -> Vec<SequenceActivationLayout> {
    let theme = ctx.theme;
    let nodes = &state.nodes;
    let message_ys = &state.message_ys;
    let base_spacing = state.base_spacing;
    let activation_width = (theme.font_size * 0.625).max(10.0);
    let activation_offset = (activation_width * 0.6).max(4.0);
    let activation_end_default = message_ys
        .last()
        .copied()
        .unwrap_or(lifeline_start + base_spacing * 0.5)
        + base_spacing * 0.6;
    let mut sequence_activations = Vec::new();
    let mut activation_stacks: HashMap<String, Vec<(f32, usize)>> = HashMap::new();
    let events = sorted_sequence_activation_events(ctx.graph);
    let activation_y_for = |idx: usize| {
        if idx < message_ys.len() {
            message_ys[idx]
        } else {
            activation_end_default
        }
    };
    for (_, _, event) in events {
        let y = activation_y_for(event.index);
        let stack = activation_stacks
            .entry(event.participant.clone())
            .or_default();
        match event.kind {
            crate::ir::SequenceActivationKind::Activate => {
                let depth = stack.len();
                stack.push((y, depth));
            }
            crate::ir::SequenceActivationKind::Deactivate => {
                if let Some((start_y, depth)) = stack.pop()
                    && let Some(node) = nodes.get(&event.participant)
                {
                    let base_x = sequence_lane_center(node) - activation_width / 2.0;
                    let x = base_x + depth as f32 * activation_offset;
                    let mut y0 = start_y.min(y);
                    let mut height = (y - start_y).abs();
                    if height < base_spacing * 0.6 {
                        height = base_spacing * 0.6;
                    }
                    if y0 < lifeline_start {
                        y0 = lifeline_start;
                    }
                    sequence_activations.push(SequenceActivationLayout {
                        x,
                        y: y0,
                        width: activation_width,
                        height,
                        participant: event.participant.clone(),
                        depth,
                    });
                }
            }
        }
    }
    for (participant, stack) in activation_stacks {
        for (start_y, depth) in stack {
            if let Some(node) = nodes.get(&participant) {
                let base_x = sequence_lane_center(node) - activation_width / 2.0;
                let x = base_x + depth as f32 * activation_offset;
                let mut y0 = start_y.min(activation_end_default);
                let mut height = (activation_end_default - start_y).abs();
                if height < base_spacing * 0.6 {
                    height = base_spacing * 0.6;
                }
                if y0 < lifeline_start {
                    y0 = lifeline_start;
                }
                sequence_activations.push(SequenceActivationLayout {
                    x,
                    y: y0,
                    width: activation_width,
                    height,
                    participant: participant.clone(),
                    depth,
                });
            }
        }
    }
    sequence_activations
}

pub(super) fn layout_sequence_numbers(
    ctx: &SequenceCtx<'_>,
    state: &SequenceState,
) -> Vec<SequenceNumberLayout> {
    let graph = ctx.graph;
    let nodes = &state.nodes;
    let mut sequence_numbers = Vec::new();
    if let Some(start) = graph.sequence_autonumber {
        let mut value = start;
        for (idx, edge) in graph.edges.iter().enumerate() {
            if let (Some(from), Some(y)) =
                (nodes.get(&edge.from), state.message_ys.get(idx).copied())
            {
                let from_x = sequence_lane_center(from);
                let to_x = nodes
                    .get(&edge.to)
                    .map(sequence_lane_center)
                    .unwrap_or(from_x);
                let offset = if to_x >= from_x { 16.0 } else { -16.0 };
                let number_y = y - (ctx.theme.font_size * 0.85).max(10.0);
                sequence_numbers.push(SequenceNumberLayout {
                    x: from_x + offset,
                    y: number_y,
                    value,
                });
                value += 1;
            }
        }
    }
    sequence_numbers
}
