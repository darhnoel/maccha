use super::*;

mod bounds;
mod geom;
mod labels;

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

fn measure_sequence_text(text: &str, theme: &Theme, config: &LayoutConfig) -> TextBlock {
    let mut sequence_config = config.clone();
    sequence_config.max_label_width_chars = sequence_config.max_label_width_chars.min(14);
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
            let block = measure_sequence_text(label, theme, config);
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

pub(super) fn compute_sequence_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> Layout {
    let mut nodes = BTreeMap::new();
    let mut edges = Vec::new();
    let subgraphs = Vec::new();

    let mut participants = graph.sequence_participants.clone();
    for id in graph.nodes.keys() {
        if !participants.contains(id) {
            participants.push(id.clone());
        }
    }

    let geometry = SequenceGeometry::from_theme(theme);
    let mut label_blocks: HashMap<String, TextBlock> = HashMap::new();
    let mut participant_widths: HashMap<String, f32> = HashMap::new();
    let mut max_label_height = 0.0f32;

    for id in &participants {
        let node = graph.nodes.get(id).expect("participant missing");
        let label = measure_sequence_text(&node.label, theme, config);
        max_label_height = max_label_height.max(label.height);
        let width = geometry.actor_min_width;
        participant_widths.insert(id.clone(), width);
        label_blocks.insert(id.clone(), label);
    }

    let actor_height =
        (max_label_height + geometry.actor_pad_y * 2.0).max(geometry.actor_min_height);
    let lane_centers = compute_sequence_lane_centers(
        &participants,
        &participant_widths,
        graph,
        theme,
        config,
        geometry,
    );

    for (idx, id) in participants.iter().enumerate() {
        let node = graph.nodes.get(id).expect("participant missing");
        let actor_width = participant_widths
            .get(id)
            .copied()
            .unwrap_or(geometry.actor_min_width);
        let label = label_blocks.get(id).cloned().unwrap_or_else(|| TextBlock {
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

    let base_spacing = geometry.message_step.max(18.0);
    let message_row_spacing: Vec<f32> = graph
        .edges
        .iter()
        .map(|edge| {
            let mut row_h = 0.0f32;
            if let Some(label) = &edge.label {
                row_h = row_h.max(measure_sequence_text(label, theme, config).height);
            }
            if let Some(label) = &edge.start_label {
                row_h = row_h.max(measure_sequence_text(label, theme, config).height);
            }
            if let Some(label) = &edge.end_label {
                row_h = row_h.max(measure_sequence_text(label, theme, config).height);
            }
            base_spacing.max(row_h + theme.font_size * 1.25)
        })
        .collect();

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

    let mut notes_by_index = vec![Vec::new(); graph.edges.len().saturating_add(1)];
    for note in &graph.sequence_notes {
        let idx = note.index.min(graph.edges.len());
        notes_by_index[idx].push(note);
    }

    let mut message_cursor = actor_height;
    let mut message_ys = Vec::new();
    let mut sequence_notes = Vec::new();
    for idx in 0..=graph.edges.len() {
        if let Some(bucket) = notes_by_index.get(idx) {
            for note in bucket {
                message_cursor += geometry.note_gap_y;
                let label = measure_sequence_text(&note.label, theme, config);
                let mut width =
                    (label.width + geometry.note_padding_x * 2.0).max(geometry.actor_min_width);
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
                if note.position == crate::ir::SequenceNotePosition::Over
                    && note.participants.len() > 1
                {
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
                    y: message_cursor,
                    width,
                    height,
                    label,
                    position: note.position,
                    participants: note.participants.clone(),
                    index: note.index,
                });
                message_cursor += height;
            }
        }
        if idx < graph.edges.len() {
            message_cursor += extra_before[idx] + message_row_spacing[idx];
            message_ys.push(message_cursor);
        }
    }

    for (idx, edge) in graph.edges.iter().enumerate() {
        let from = nodes.get(&edge.from).expect("from node missing");
        let to = nodes.get(&edge.to).expect("to node missing");
        let y = message_ys.get(idx).copied().unwrap_or(message_cursor);
        let label = edge
            .label
            .as_ref()
            .map(|l| measure_sequence_text(l, theme, config));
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

    let mut sequence_frames = Vec::new();
    if !graph.sequence_frames.is_empty() && !message_ys.is_empty() {
        let mut frames = graph.sequence_frames.clone();
        frames.sort_by(|a, b| {
            a.start_idx
                .cmp(&b.start_idx)
                .then_with(|| b.end_idx.cmp(&a.end_idx))
        });
        for frame in frames {
            if frame.start_idx >= frame.end_idx || frame.start_idx >= message_ys.len() {
                continue;
            }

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
                continue;
            }

            let frame_pad_x = (theme.font_size * 0.7).max(11.0);
            let frame_x = min_center_x - frame_pad_x;
            let frame_width = (max_center_x - min_center_x) + frame_pad_x + theme.font_size * 1.05;

            let first_y = message_ys
                .get(frame.start_idx)
                .copied()
                .unwrap_or(message_cursor);
            let last_y = message_ys
                .get(frame.end_idx.saturating_sub(1))
                .copied()
                .unwrap_or(first_y);
            let mut min_y = first_y;
            let mut max_y = last_y;
            for note in &sequence_notes {
                if note.index >= frame.start_idx && note.index <= frame.end_idx {
                    min_y = min_y.min(note.y);
                    max_y = max_y.max(note.y + note.height);
                }
            }
            let top_offset = (base_spacing * 1.8).max(theme.font_size * 3.9);
            let bottom_offset = (theme.font_size * 0.85).max(12.0);
            let frame_y = min_y - top_offset;
            let frame_height = (max_y - min_y).max(0.0) + top_offset + bottom_offset;

            let frame_label_text = match frame.kind {
                crate::ir::SequenceFrameKind::Alt => "alt",
                crate::ir::SequenceFrameKind::Opt => "opt",
                crate::ir::SequenceFrameKind::Loop => "loop",
                crate::ir::SequenceFrameKind::Par => "par",
                crate::ir::SequenceFrameKind::Rect => "rect",
                crate::ir::SequenceFrameKind::Critical => "critical",
                crate::ir::SequenceFrameKind::Break => "break",
            };
            let label_block = measure_sequence_text(frame_label_text, theme, config);
            let label_box_w =
                (label_block.width + theme.font_size * 1.2).max(theme.font_size * 3.1);
            let label_box_h = (theme.font_size * 1.25).max(20.0);
            let label_box_x = frame_x;
            let label_box_y = frame_y;
            let label = SequenceLabel {
                x: label_box_x + label_box_w / 2.0,
                y: label_box_y + label_box_h / 2.0,
                text: label_block,
            };

            let mut dividers = Vec::new();
            let divider_offset = theme.font_size * 0.9;
            for window in frame.sections.windows(2) {
                let prev_end = window[0].end_idx;
                let base_y = message_ys
                    .get(prev_end.saturating_sub(1))
                    .copied()
                    .unwrap_or(first_y);
                dividers.push(base_y + divider_offset);
            }

            let mut section_labels = Vec::new();
            let label_offset = theme.font_size * 0.7;
            for (section_idx, section) in frame.sections.iter().enumerate() {
                if let Some(label) = &section.label {
                    let display = format!("[{}]", label);
                    let block = measure_sequence_text(&display, theme, config);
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
                        let preferred =
                            frame_x + label_box_w + theme.font_size * 3.0 + block.width / 2.0;
                        let min_x = frame_x + block.width / 2.0 + theme.font_size * 0.4;
                        let max_x =
                            frame_x + frame_width - block.width / 2.0 - theme.font_size * 0.4;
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

            sequence_frames.push(SequenceFrameLayout {
                kind: frame.kind,
                x: frame_x,
                y: frame_y,
                width: frame_width,
                height: frame_height,
                label_box: (label_box_x, label_box_y, label_box_w, label_box_h),
                label,
                section_labels,
                dividers,
            });
        }
    }

    let lifeline_start = actor_height;
    let mut last_message_y = message_ys
        .last()
        .copied()
        .unwrap_or(lifeline_start + base_spacing);
    for note in &sequence_notes {
        last_message_y = last_message_y.max(note.y + note.height);
    }
    let lifeline_end = last_message_y + geometry.footbox_gap;
    let lifelines = participants
        .iter()
        .filter_map(|id| nodes.get(id))
        .map(|node| Lifeline {
            id: node.id.clone(),
            x: sequence_lane_center(node),
            y1: lifeline_start,
            y2: lifeline_end,
        })
        .collect::<Vec<_>>();

    let sequence_footboxes = participants
        .iter()
        .filter_map(|id| nodes.get(id))
        .map(|node| {
            let mut foot = node.clone();
            foot.y = lifeline_end;
            foot
        })
        .collect::<Vec<_>>();

    let mut sequence_boxes = Vec::new();
    if !graph.sequence_boxes.is_empty() {
        let pad_x = geometry.lane_side_pad_x;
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
                .map(|text| measure_sequence_text(text, theme, config));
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

    let activation_width = (theme.font_size * 0.625).max(10.0);
    let activation_offset = (activation_width * 0.6).max(4.0);
    let activation_end_default = message_ys
        .last()
        .copied()
        .unwrap_or(lifeline_start + base_spacing * 0.5)
        + base_spacing * 0.6;
    let mut sequence_activations = Vec::new();
    let mut activation_stacks: HashMap<String, Vec<(f32, usize)>> = HashMap::new();
    let mut events = graph
        .sequence_activations
        .iter()
        .cloned()
        .enumerate()
        .map(|(order, event)| (event.index, order, event))
        .collect::<Vec<_>>();
    events.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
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

    let mut sequence_numbers = Vec::new();
    if let Some(start) = graph.sequence_autonumber {
        let mut value = start;
        for (idx, edge) in graph.edges.iter().enumerate() {
            if let (Some(from), Some(y)) = (nodes.get(&edge.from), message_ys.get(idx).copied()) {
                let from_x = sequence_lane_center(from);
                let to_x = nodes
                    .get(&edge.to)
                    .map(sequence_lane_center)
                    .unwrap_or(from_x);
                let offset = if to_x >= from_x { 16.0 } else { -16.0 };
                let number_y = y - (theme.font_size * 0.85).max(10.0);
                sequence_numbers.push(SequenceNumberLayout {
                    x: from_x + offset,
                    y: number_y,
                    value,
                });
                value += 1;
            }
        }
    }

    let mut layout = Layout {
        kind: graph.kind,
        nodes,
        edges,
        subgraphs,
        width: 1.0,
        height: 1.0,
        diagram: DiagramData::Sequence(SequenceData {
            lifelines,
            footboxes: sequence_footboxes,
            boxes: sequence_boxes,
            frames: sequence_frames,
            notes: sequence_notes,
            activations: sequence_activations,
            numbers: sequence_numbers,
        }),
    };
    finalize_sequence_layout_bounds(&mut layout);
    layout
}

#[cfg(test)]
mod tests;
