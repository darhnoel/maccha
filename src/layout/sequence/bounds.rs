use std::collections::BTreeMap;

use super::geom::extend_bounds;
use super::{
    DiagramData, EdgeLayout, Layout, NodeLayout, SEQUENCE_ENDPOINT_LABEL_PAD_X,
    SEQUENCE_ENDPOINT_LABEL_PAD_Y, SEQUENCE_LABEL_PAD_X, SEQUENCE_LABEL_PAD_Y, SequenceData,
};

pub(in crate::layout) fn finalize_sequence_layout_bounds(layout: &mut Layout) {
    let DiagramData::Sequence(seq) = &mut layout.diagram else {
        return;
    };

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    extend_bounds_with_sequence_shapes(
        &mut min_x,
        &mut min_y,
        &mut max_x,
        &mut max_y,
        &layout.nodes,
        seq,
    );
    extend_bounds_with_sequence_edges(
        &mut min_x,
        &mut min_y,
        &mut max_x,
        &mut max_y,
        &layout.edges,
    );

    if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        layout.width = 1.0;
        layout.height = 1.0;
        return;
    }

    let content_margin = 0.0;
    let shift_x = content_margin - min_x;
    let shift_y = content_margin - min_y;
    if shift_x.abs() > 1e-3 || shift_y.abs() > 1e-3 {
        shift_sequence_nodes_and_edges(&mut layout.nodes, &mut layout.edges, shift_x, shift_y);
        shift_sequence_data(seq, shift_x, shift_y);
        min_x += shift_x;
        min_y += shift_y;
        max_x += shift_x;
        max_y += shift_y;
    }

    layout.width = (max_x - min_x + content_margin * 2.0).max(1.0);
    layout.height = (max_y - min_y + content_margin * 2.0).max(1.0);
}

/// Grows the bounds over every node, footbox, box, frame, note, activation
/// and number of a sequence layout.
fn extend_bounds_with_sequence_shapes(
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
    nodes: &BTreeMap<String, NodeLayout>,
    seq: &SequenceData,
) {
    for node in nodes.values() {
        extend_bounds(
            min_x,
            min_y,
            max_x,
            max_y,
            node.x,
            node.y,
            node.width,
            node.height,
        );
    }
    for footbox in &seq.footboxes {
        extend_bounds(
            min_x,
            min_y,
            max_x,
            max_y,
            footbox.x,
            footbox.y,
            footbox.width,
            footbox.height,
        );
    }
    for seq_box in &seq.boxes {
        extend_bounds(
            min_x,
            min_y,
            max_x,
            max_y,
            seq_box.x,
            seq_box.y,
            seq_box.width,
            seq_box.height,
        );
    }
    for frame in &seq.frames {
        extend_bounds(
            min_x,
            min_y,
            max_x,
            max_y,
            frame.x,
            frame.y,
            frame.width,
            frame.height,
        );
    }
    for note in &seq.notes {
        extend_bounds(
            min_x,
            min_y,
            max_x,
            max_y,
            note.x,
            note.y,
            note.width,
            note.height,
        );
    }
    for activation in &seq.activations {
        extend_bounds(
            min_x,
            min_y,
            max_x,
            max_y,
            activation.x,
            activation.y,
            activation.width,
            activation.height,
        );
    }
    for number in &seq.numbers {
        extend_bounds(min_x, min_y, max_x, max_y, number.x, number.y, 0.0, 0.0);
    }
}

/// Grows the bounds over every edge point and placed edge label.
fn extend_bounds_with_sequence_edges(
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
    edges: &[EdgeLayout],
) {
    for edge in edges {
        for point in &edge.points {
            extend_bounds(min_x, min_y, max_x, max_y, point.0, point.1, 0.0, 0.0);
        }
        if let (Some(label), Some((x, y))) = (&edge.label, edge.label_anchor) {
            extend_bounds(
                min_x,
                min_y,
                max_x,
                max_y,
                x - label.width / 2.0 - SEQUENCE_LABEL_PAD_X,
                y - label.height / 2.0 - SEQUENCE_LABEL_PAD_Y,
                label.width + 2.0 * SEQUENCE_LABEL_PAD_X,
                label.height + 2.0 * SEQUENCE_LABEL_PAD_Y,
            );
        }
        if let (Some(label), Some((x, y))) = (&edge.start_label, edge.start_label_anchor) {
            extend_bounds(
                min_x,
                min_y,
                max_x,
                max_y,
                x - label.width / 2.0 - SEQUENCE_ENDPOINT_LABEL_PAD_X,
                y - label.height / 2.0 - SEQUENCE_ENDPOINT_LABEL_PAD_Y,
                label.width + 2.0 * SEQUENCE_ENDPOINT_LABEL_PAD_X,
                label.height + 2.0 * SEQUENCE_ENDPOINT_LABEL_PAD_Y,
            );
        }
        if let (Some(label), Some((x, y))) = (&edge.end_label, edge.end_label_anchor) {
            extend_bounds(
                min_x,
                min_y,
                max_x,
                max_y,
                x - label.width / 2.0 - SEQUENCE_ENDPOINT_LABEL_PAD_X,
                y - label.height / 2.0 - SEQUENCE_ENDPOINT_LABEL_PAD_Y,
                label.width + 2.0 * SEQUENCE_ENDPOINT_LABEL_PAD_X,
                label.height + 2.0 * SEQUENCE_ENDPOINT_LABEL_PAD_Y,
            );
        }
    }
}

fn shift_sequence_nodes_and_edges(
    nodes: &mut BTreeMap<String, NodeLayout>,
    edges: &mut [EdgeLayout],
    shift_x: f32,
    shift_y: f32,
) {
    for node in nodes.values_mut() {
        node.x += shift_x;
        node.y += shift_y;
    }
    for edge in edges {
        for point in &mut edge.points {
            point.0 += shift_x;
            point.1 += shift_y;
        }
        if let Some((x, y)) = edge.label_anchor {
            edge.label_anchor = Some((x + shift_x, y + shift_y));
        }
        if let Some((x, y)) = edge.start_label_anchor {
            edge.start_label_anchor = Some((x + shift_x, y + shift_y));
        }
        if let Some((x, y)) = edge.end_label_anchor {
            edge.end_label_anchor = Some((x + shift_x, y + shift_y));
        }
    }
}

fn shift_sequence_data(seq: &mut SequenceData, shift_x: f32, shift_y: f32) {
    for lifeline in &mut seq.lifelines {
        lifeline.x += shift_x;
        lifeline.y1 += shift_y;
        lifeline.y2 += shift_y;
    }
    for footbox in &mut seq.footboxes {
        footbox.x += shift_x;
        footbox.y += shift_y;
    }
    for seq_box in &mut seq.boxes {
        seq_box.x += shift_x;
        seq_box.y += shift_y;
    }
    for frame in &mut seq.frames {
        frame.x += shift_x;
        frame.y += shift_y;
        frame.label_box.0 += shift_x;
        frame.label_box.1 += shift_y;
        frame.label.x += shift_x;
        frame.label.y += shift_y;
        for label in &mut frame.section_labels {
            label.x += shift_x;
            label.y += shift_y;
        }
        for divider in &mut frame.dividers {
            *divider += shift_y;
        }
    }
    for note in &mut seq.notes {
        note.x += shift_x;
        note.y += shift_y;
    }
    for activation in &mut seq.activations {
        activation.x += shift_x;
        activation.y += shift_y;
    }
    for number in &mut seq.numbers {
        number.x += shift_x;
        number.y += shift_y;
    }
}
