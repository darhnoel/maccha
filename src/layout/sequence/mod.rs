use super::*;

mod bounds;
mod frames;
mod geom;
mod labels;
mod overlays;
mod rows;

use frames::layout_sequence_frames;
use overlays::{
    build_sequence_footboxes, build_sequence_lifelines, layout_sequence_activations,
    layout_sequence_boxes, layout_sequence_numbers, sequence_lifeline_end,
};
use rows::{
    bucket_sequence_notes, build_sequence_edges, collect_sequence_participants,
    measure_sequence_participants, place_sequence_participant_nodes, place_sequence_rows,
    sequence_frame_extra_before, sequence_message_row_spacing,
};

pub(super) use bounds::finalize_sequence_layout_bounds;
pub(super) use labels::resolve_sequence_label_positions;

type Rect = (f32, f32, f32, f32);

const SEQUENCE_LABEL_PAD_X: f32 = 3.0;
const SEQUENCE_LABEL_PAD_Y: f32 = 2.0;
const SEQUENCE_ENDPOINT_LABEL_PAD_X: f32 = 2.5;
const SEQUENCE_ENDPOINT_LABEL_PAD_Y: f32 = 1.5;
const SEQUENCE_LABEL_TOUCH_EPS: f32 = 0.5;
const SEQUENCE_CENTER_LABEL_GAP_MIN: f32 = 1.8;
const SEQUENCE_CENTER_LABEL_GAP_MAX: f32 = 7.0;
const SEQUENCE_CENTER_LABEL_FAR_GAP: f32 = 10.5;
const SEQUENCE_ENDPOINT_LABEL_GAP_TARGET: f32 = 2.5;
const SEQUENCE_ENDPOINT_LABEL_GAP_MIN: f32 = 1.0;
const SEQUENCE_ENDPOINT_LABEL_GAP_MAX: f32 = 6.0;
const SEQUENCE_ENDPOINT_LABEL_FAR_GAP: f32 = 10.0;
const SEQUENCE_CENTER_LABEL_TANGENT_LINEAR_WEIGHT: f32 = 0.22;
const SEQUENCE_CENTER_LABEL_TANGENT_QUAD_WEIGHT: f32 = 0.95;
const SEQUENCE_CENTER_LABEL_TANGENT_SOFT_LIMIT: f32 = 1.2;
const SEQUENCE_CENTER_LABEL_TANGENT_FAR_WEIGHT: f32 = 3.2;

#[derive(Clone, Copy)]
enum SequenceLabelPlacementMode {
    Center,
    Endpoint,
}

#[derive(Clone, Copy)]
struct SequenceGeometry {
    actor_min_width: f32,
    actor_min_height: f32,
    actor_pad_y: f32,
    lane_pitch: f32,
    min_lane_gap: f32,
    message_step: f32,
    note_gap_y: f32,
    note_gap_x: f32,
    note_padding_x: f32,
    note_padding_y: f32,
    lane_side_pad_x: f32,
    footbox_gap: f32,
}

impl SequenceGeometry {
    fn from_theme(theme: &Theme) -> Self {
        let font = theme.font_size.max(1.0);
        Self {
            actor_min_width: (font * 9.375).max(150.0),
            actor_min_height: (font * 4.0625).max(65.0),
            actor_pad_y: (font * 0.75).max(12.0),
            lane_pitch: (font * 12.5).max(200.0),
            min_lane_gap: (font * 3.125).max(50.0),
            message_step: (font * 2.875).max(46.0),
            note_gap_y: (font * 0.625).max(10.0),
            note_gap_x: (font * 1.5625).max(25.0),
            note_padding_x: (font * 1.0).max(15.0),
            note_padding_y: (font * 0.55).max(6.0),
            lane_side_pad_x: (font * 1.5625).max(25.0),
            footbox_gap: (font * 1.375).max(22.0),
        }
    }
}

/// Characters a message line holds before it wraps. A short sentence stays
/// on one line and the lifelines part to hold it, as in mermaid.js; a long
/// one wraps instead of stretching the diagram.
const MESSAGE_WRAP_CHARS: usize = 32;
/// Characters a line of any other sequence text holds: an actor's name, a
/// note, and a message to oneself, drawn beside its loop.
const TEXT_WRAP_CHARS: usize = 14;
/// Room kept between a message and each of the lifelines it runs between.
const MESSAGE_SIDE_ROOM: f32 = 6.0;

fn measure_sequence_text(text: &str, theme: &Theme, config: &LayoutConfig) -> TextBlock {
    measure_sequence_text_wrapped(text, theme, config, TEXT_WRAP_CHARS)
}

/// The label of the message `edge`, wrapped for the room it has.
fn measure_sequence_message(
    edge: &crate::ir::Edge,
    text: &str,
    theme: &Theme,
    config: &LayoutConfig,
) -> TextBlock {
    let chars = if edge.from == edge.to {
        TEXT_WRAP_CHARS
    } else {
        MESSAGE_WRAP_CHARS
    };
    measure_sequence_text_wrapped(text, theme, config, chars)
}

fn measure_sequence_text_wrapped(
    text: &str,
    theme: &Theme,
    config: &LayoutConfig,
    chars: usize,
) -> TextBlock {
    let mut sequence_config = config.clone();
    // A configured width narrower than any sequence text's still wins.
    sequence_config.max_label_width_chars = if config.max_label_width_chars < TEXT_WRAP_CHARS {
        config.max_label_width_chars
    } else {
        chars
    };
    measure_label_with_font_size(
        text,
        theme.font_size.max(16.0),
        &sequence_config,
        true,
        theme.font_family.as_str(),
    )
}

fn sequence_lane_center(node: &NodeLayout) -> f32 {
    node.x + node.width / 2.0
}

fn compute_sequence_lane_centers(
    participants: &[String],
    participant_widths: &HashMap<String, f32>,
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
    geometry: SequenceGeometry,
) -> Vec<f32> {
    if participants.is_empty() {
        return Vec::new();
    }

    let participant_indices: HashMap<&str, usize> = participants
        .iter()
        .enumerate()
        .map(|(idx, id)| (id.as_str(), idx))
        .collect();

    let mut pitches = participants
        .windows(2)
        .map(|pair| {
            let left_w = participant_widths
                .get(&pair[0])
                .copied()
                .unwrap_or(geometry.actor_min_width);
            let right_w = participant_widths
                .get(&pair[1])
                .copied()
                .unwrap_or(geometry.actor_min_width);
            geometry
                .lane_pitch
                .max((left_w + right_w) * 0.5 + geometry.min_lane_gap)
        })
        .collect::<Vec<_>>();

    for edge in &graph.edges {
        let (Some(&from_idx), Some(&to_idx)) = (
            participant_indices.get(edge.from.as_str()),
            participant_indices.get(edge.to.as_str()),
        ) else {
            continue;
        };

        let left_idx = from_idx.min(to_idx);
        let right_idx = from_idx.max(to_idx);
        if right_idx != left_idx + 1 {
            continue;
        }

        if let Some(label) = edge.label.as_ref() {
            let block = measure_sequence_message(edge, label, theme, config);
            let base_center = if left_idx == 0 {
                geometry.actor_min_width * 0.5
            } else {
                geometry.actor_min_width * 0.5 + pitches.iter().take(left_idx).sum::<f32>()
            };
            let default_mid_x = base_center + geometry.lane_pitch * 0.5;
            let max_label_x = default_mid_x + block.width * 0.5;
            let right_min_center = max_label_x + geometry.note_gap_x;
            let current_right_center = base_center + pitches[left_idx];
            pitches[left_idx] = pitches[left_idx].max(right_min_center - base_center);
            pitches[left_idx] = pitches[left_idx].max(block.width + MESSAGE_SIDE_ROOM * 2.0);
            pitches[left_idx] = pitches[left_idx].max(current_right_center - base_center);
        }
    }

    let first_width = participant_widths
        .get(&participants[0])
        .copied()
        .unwrap_or(geometry.actor_min_width);
    let mut centers = Vec::with_capacity(participants.len());
    centers.push(first_width * 0.5);
    for pitch in pitches {
        let prev = *centers.last().unwrap_or(&0.0);
        centers.push(prev + pitch);
    }
    centers
}

/// The inputs every sequence layout phase reads.
struct SequenceCtx<'a> {
    graph: &'a Graph,
    theme: &'a Theme,
    config: &'a LayoutConfig,
    geometry: SequenceGeometry,
}

/// Per-participant label measures, keyed by participant id.
struct ParticipantMeasures {
    label_blocks: HashMap<String, TextBlock>,
    participant_widths: HashMap<String, f32>,
    max_label_height: f32,
}

/// The state threaded through the sequence layout phases once the actors are
/// placed: the actor nodes, the row cursor, the message ys and the notes.
struct SequenceState {
    nodes: BTreeMap<String, NodeLayout>,
    base_spacing: f32,
    message_cursor: f32,
    message_ys: Vec<f32>,
    notes: Vec<SequenceNoteLayout>,
}

pub(super) fn compute_sequence_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> Layout {
    let mut nodes = BTreeMap::new();
    let subgraphs = Vec::new();

    let participants = collect_sequence_participants(graph);

    let geometry = SequenceGeometry::from_theme(theme);
    let ctx = SequenceCtx {
        graph,
        theme,
        config,
        geometry,
    };
    let measures = measure_sequence_participants(&ctx, &participants);

    let actor_height =
        (measures.max_label_height + geometry.actor_pad_y * 2.0).max(geometry.actor_min_height);
    let lane_centers = compute_sequence_lane_centers(
        &participants,
        &measures.participant_widths,
        graph,
        theme,
        config,
        geometry,
    );

    place_sequence_participant_nodes(
        &ctx,
        &participants,
        &measures,
        &lane_centers,
        actor_height,
        &mut nodes,
    );

    let base_spacing = geometry.message_step.max(18.0);
    let message_row_spacing = sequence_message_row_spacing(&ctx, base_spacing);
    let extra_before = sequence_frame_extra_before(graph, base_spacing);
    let notes_by_index = bucket_sequence_notes(graph);

    let mut state = SequenceState {
        nodes,
        base_spacing,
        message_cursor: actor_height,
        message_ys: Vec::new(),
        notes: Vec::new(),
    };
    place_sequence_rows(
        &ctx,
        &mut state,
        &notes_by_index,
        &extra_before,
        &message_row_spacing,
    );

    let edges = build_sequence_edges(&ctx, &state);
    let sequence_frames = layout_sequence_frames(&ctx, &state);

    let lifeline_start = actor_height;
    let lifeline_end = sequence_lifeline_end(&state, geometry, lifeline_start);
    let lifelines =
        build_sequence_lifelines(&participants, &state.nodes, lifeline_start, lifeline_end);
    let sequence_footboxes = build_sequence_footboxes(&participants, &state.nodes, lifeline_end);
    let sequence_boxes =
        layout_sequence_boxes(&ctx, &state.nodes, &sequence_footboxes, lifeline_end);
    let sequence_activations = layout_sequence_activations(&ctx, &state, lifeline_start);
    let sequence_numbers = layout_sequence_numbers(&ctx, &state);

    let mut layout = Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes: state.nodes,
        edges,
        subgraphs,
        width: 1.0,
        height: 1.0,
        diagram: DiagramData::Sequence(SequenceData {
            lifelines,
            footboxes: sequence_footboxes,
            boxes: sequence_boxes,
            frames: sequence_frames,
            notes: state.notes,
            activations: sequence_activations,
            numbers: sequence_numbers,
        }),
    };
    finalize_sequence_layout_bounds(&mut layout);
    layout
}

#[cfg(test)]
mod tests;
