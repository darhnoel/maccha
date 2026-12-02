use std::collections::{BTreeMap, HashMap};

use super::{
    EdgeLayout, MESSAGE_WRAP_CHARS, NodeLayout, ParticipantMeasures, SequenceCtx,
    SequenceNoteLayout, SequenceState, TextBlock, measure_sequence_message, measure_sequence_text,
    measure_sequence_text_wrapped, sequence_lane_center,
};
use crate::ir::{Graph, SequenceNote};
use crate::layout::nodes::{resolve_edge_style, resolve_node_style};

pub(super) fn collect_sequence_participants(graph: &Graph) -> Vec<String> {
    let mut participants = graph.sequence_participants.clone();
    for id in graph.nodes.keys() {
        if !participants.contains(id) {
            participants.push(id.clone());
        }
    }
    participants
}

pub(super) fn measure_sequence_participants(
    ctx: &SequenceCtx<'_>,
    participants: &[String],
) -> ParticipantMeasures {
    let geometry = ctx.geometry;
    let mut label_blocks: HashMap<String, TextBlock> = HashMap::new();
    let mut participant_widths: HashMap<String, f32> = HashMap::new();
    let mut max_label_height = 0.0f32;

    for id in participants {
        #[expect(
            clippy::expect_used,
            reason = "`id` comes from `collect_sequence_participants`: `graph.nodes` keys plus `sequence_participants`, which `normalize_graph_for_layout` (the only caller path, via `compute_layout_with_metrics`) has inserted into `graph.nodes`"
        )]
        let node = ctx.graph.nodes.get(id).expect("participant missing");
        let label = measure_sequence_text(&node.label, ctx.theme, ctx.config);
        max_label_height = max_label_height.max(label.height);
        let width = geometry.actor_min_width;
        participant_widths.insert(id.clone(), width);
        label_blocks.insert(id.clone(), label);
    }

    ParticipantMeasures {
        label_blocks,
        participant_widths,
        max_label_height,
    }
}

pub(super) fn place_sequence_participant_nodes(
    ctx: &SequenceCtx<'_>,
    participants: &[String],
    measures: &ParticipantMeasures,
    lane_centers: &[f32],
    actor_height: f32,
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    let graph = ctx.graph;
    let geometry = ctx.geometry;
    for (idx, id) in participants.iter().enumerate() {
        #[expect(
            clippy::expect_used,
            reason = "same participants as `measure_sequence_participants`: `graph.nodes` keys plus `sequence_participants`, which `normalize_graph_for_layout` has inserted into `graph.nodes`"
        )]
        let node = graph.nodes.get(id).expect("participant missing");
        let actor_width = measures
            .participant_widths
            .get(id)
            .copied()
            .unwrap_or(geometry.actor_min_width);
        let label = measures
            .label_blocks
            .get(id)
            .cloned()
            .unwrap_or_else(|| TextBlock {
                lines: vec![id.clone()],
                width: 0.0,
                height: 0.0,
            });
        let center_x = lane_centers.get(idx).copied().unwrap_or(actor_width * 0.5);
        nodes.insert(
            id.clone(),
            NodeLayout {
                id: id.clone(),
                x: center_x - actor_width / 2.0,
                y: 0.0,
                width: actor_width,
                height: actor_height,
                label,
                shape: node.shape,
                style: resolve_node_style(id.as_str(), graph),
                link: graph.node_links.get(id).cloned(),
                anchor_subgraph: None,
                hidden: false,
                icon: None,
            },
        );
    }
}

pub(super) fn sequence_message_row_spacing(ctx: &SequenceCtx<'_>, base_spacing: f32) -> Vec<f32> {
    let theme = ctx.theme;
    let config = ctx.config;
    ctx.graph
        .edges
        .iter()
        .map(|edge| {
            let mut row_h = 0.0f32;
            if let Some(label) = &edge.label {
                row_h = row_h.max(measure_sequence_message(edge, label, theme, config).height);
            }
            if let Some(label) = &edge.start_label {
                row_h = row_h.max(measure_sequence_text(label, theme, config).height);
            }
            if let Some(label) = &edge.end_label {
                row_h = row_h.max(measure_sequence_text(label, theme, config).height);
            }
            base_spacing.max(row_h + theme.font_size * 1.25)
        })
        .collect()
}

pub(super) fn sequence_frame_extra_before(graph: &Graph, base_spacing: f32) -> Vec<f32> {
    let mut extra_before = vec![0.0; graph.edges.len()];
    let frame_end_pad = base_spacing * 0.25;
    for frame in &graph.sequence_frames {
        if frame.start_idx < extra_before.len() {
            extra_before[frame.start_idx] += base_spacing;
        }
        for section in frame.sections.iter().skip(1) {
            if section.start_idx < extra_before.len() {
                extra_before[section.start_idx] += base_spacing;
            }
        }
        if frame.end_idx < extra_before.len() {
            extra_before[frame.end_idx] += frame_end_pad;
        }
    }
    extra_before
}

pub(super) fn bucket_sequence_notes(graph: &Graph) -> Vec<Vec<&SequenceNote>> {
    let mut notes_by_index = vec![Vec::new(); graph.edges.len().saturating_add(1)];
    for note in &graph.sequence_notes {
        let idx = note.index.min(graph.edges.len());
        notes_by_index[idx].push(note);
    }
    notes_by_index
}

/// Walks the message rows top to bottom, stacking each row's notes above it
/// and recording the y of every message in `state.message_ys`.
pub(super) fn place_sequence_rows(
    ctx: &SequenceCtx<'_>,
    state: &mut SequenceState,
    notes_by_index: &[Vec<&SequenceNote>],
    extra_before: &[f32],
    message_row_spacing: &[f32],
) {
    let graph = ctx.graph;
    for idx in 0..=graph.edges.len() {
        if let Some(bucket) = notes_by_index.get(idx) {
            for note in bucket {
                place_sequence_note(
                    ctx,
                    &state.nodes,
                    note,
                    &mut state.message_cursor,
                    &mut state.notes,
                );
            }
        }
        if idx < graph.edges.len() {
            state.message_cursor += extra_before[idx] + message_row_spacing[idx];
            state.message_ys.push(state.message_cursor);
        }
    }
}

fn place_sequence_note(
    ctx: &SequenceCtx<'_>,
    nodes: &BTreeMap<String, NodeLayout>,
    note: &SequenceNote,
    message_cursor: &mut f32,
    sequence_notes: &mut Vec<SequenceNoteLayout>,
) {
    let geometry = ctx.geometry;
    *message_cursor += geometry.note_gap_y;
    // A note wraps as wide as a message: mermaid.js draws it over the
    // lifelines it passes.
    let label =
        measure_sequence_text_wrapped(&note.label, ctx.theme, ctx.config, MESSAGE_WRAP_CHARS);
    let mut width = (label.width + geometry.note_padding_x * 2.0).max(geometry.actor_min_width);
    let height = label.height + geometry.note_padding_y * 2.0;
    let mut lifeline_xs = note
        .participants
        .iter()
        .filter_map(|id| nodes.get(id))
        .map(sequence_lane_center)
        .collect::<Vec<_>>();
    if lifeline_xs.is_empty() {
        lifeline_xs.push(0.0);
    }
    let base_x = lifeline_xs[0];
    let min_x = lifeline_xs.iter().copied().fold(f32::INFINITY, f32::min);
    let max_x = lifeline_xs
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    if note.position == crate::ir::SequenceNotePosition::Over && note.participants.len() > 1 {
        let span = (max_x - min_x).abs();
        width = width.max(span + geometry.note_gap_x * 2.0);
    }
    let x = match note.position {
        crate::ir::SequenceNotePosition::LeftOf => base_x - geometry.note_gap_x - width,
        crate::ir::SequenceNotePosition::RightOf => base_x + geometry.note_gap_x,
        crate::ir::SequenceNotePosition::Over => (min_x + max_x) / 2.0 - width / 2.0,
    };
    sequence_notes.push(SequenceNoteLayout {
        x,
        y: *message_cursor,
        width,
        height,
        label,
        position: note.position,
        participants: note.participants.clone(),
        index: note.index,
    });
    *message_cursor += height;
}

pub(super) fn build_sequence_edges(
    ctx: &SequenceCtx<'_>,
    state: &SequenceState,
) -> Vec<EdgeLayout> {
    let graph = ctx.graph;
    let theme = ctx.theme;
    let config = ctx.config;
    let geometry = ctx.geometry;
    let nodes = &state.nodes;
    let mut edges = Vec::new();
    for (idx, edge) in graph.edges.iter().enumerate() {
        #[expect(
            clippy::expect_used,
            reason = "`normalize_graph_for_layout` inserts every edge endpoint into `graph.nodes`, `collect_sequence_participants` lists every `graph.nodes` key, and `place_sequence_participant_nodes` inserts one `state.nodes` entry per participant"
        )]
        let from = nodes.get(&edge.from).expect("from node missing");
        #[expect(
            clippy::expect_used,
            reason = "same as `from`: every edge endpoint is a placed participant"
        )]
        let to = nodes.get(&edge.to).expect("to node missing");
        let y = state
            .message_ys
            .get(idx)
            .copied()
            .unwrap_or(state.message_cursor);
        let label = edge
            .label
            .as_ref()
            .map(|l| measure_sequence_message(edge, l, theme, config));
        let start_label = edge
            .start_label
            .as_ref()
            .map(|l| measure_sequence_text(l, theme, config));
        let end_label = edge
            .end_label
            .as_ref()
            .map(|l| measure_sequence_text(l, theme, config));

        let points = if edge.from == edge.to {
            let pad = geometry.note_gap_x * 1.4;
            let x = sequence_lane_center(from);
            vec![(x, y), (x + pad, y), (x + pad, y + pad), (x, y + pad)]
        } else {
            vec![
                (sequence_lane_center(from), y),
                (sequence_lane_center(to), y),
            ]
        };

        let mut override_style = resolve_edge_style(idx, graph);
        if edge.style == crate::ir::EdgeStyle::Dotted && override_style.dasharray.is_none() {
            override_style.dasharray = Some("3 3".to_string());
        }
        edges.push(EdgeLayout {
            from: edge.from.clone(),
            to: edge.to.clone(),
            label,
            start_label,
            end_label,
            label_anchor: None,
            start_label_anchor: None,
            end_label_anchor: None,
            points,
            directed: edge.directed,
            arrow_start: edge.arrow_start,
            arrow_end: edge.arrow_end,
            arrow_start_kind: edge.arrow_start_kind,
            arrow_end_kind: edge.arrow_end_kind,
            start_decoration: edge.start_decoration,
            end_decoration: edge.end_decoration,
            style: edge.style,
            override_style,
        });
    }
    edges
}
