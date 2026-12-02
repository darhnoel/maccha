use super::geom::{label_rect, polyline_rect_gap, sequence_segments_intersect};
use super::labels::{choose_sequence_center_label_anchor, sequence_center_gap_profile};
use super::*;

#[test]
fn sequence_center_label_prefers_optimal_gap_band() {
    let points = vec![(0.0, 0.0), (140.0, 0.0)];
    let label = TextBlock {
        lines: vec!["msg".to_string()],
        width: 36.0,
        height: 14.0,
    };
    let theme = Theme::mermaid_default();
    let anchor = choose_sequence_center_label_anchor(
        &points,
        &label,
        &[],
        std::slice::from_ref(&points),
        0,
        &theme,
    );
    let rect = label_rect(anchor, &label, SEQUENCE_LABEL_PAD_X, SEQUENCE_LABEL_PAD_Y);
    let gap = polyline_rect_gap(&points, rect);
    let (target_gap, too_close_limit) = sequence_center_gap_profile(label.height);
    assert!(
        gap > too_close_limit,
        "expected center label to keep positive clearance (gap={gap:.3}, too-close={too_close_limit:.3})",
    );
    assert!(
        (gap - target_gap).abs() <= 2.0,
        "expected center label gap near target (gap={gap:.3}, target={target_gap:.3})",
    );
    assert!(
        gap <= SEQUENCE_CENTER_LABEL_GAP_MAX + 1.0,
        "expected center label to stay visually attached, got gap {:.3}",
        gap
    );
}

#[test]
fn sequence_center_label_moves_off_path_when_path_is_blocked() {
    let points = vec![(0.0, 0.0), (140.0, 0.0)];
    let label = TextBlock {
        lines: vec!["msg".to_string()],
        width: 36.0,
        height: 14.0,
    };
    let theme = Theme::mermaid_default();
    let occupied = vec![(-20.0, -10.0, 180.0, 20.0)];
    let anchor = choose_sequence_center_label_anchor(
        &points,
        &label,
        &occupied,
        std::slice::from_ref(&points),
        0,
        &theme,
    );
    assert!(
        anchor.1.abs() > 4.0,
        "expected off-path fallback for blocked corridor, got y={:.2}",
        anchor.1
    );
    assert!(
        (anchor.0 - 70.0).abs() <= 8.0,
        "expected blocked fallback to stay near midpoint, got x={:.2}",
        anchor.0
    );
}

#[test]
fn sequence_segments_intersect_is_strict_on_touching_input() {
    // orient(a, b, c) is exactly 1e-6: geometry's `<= 1e-6` counts c as touching, sequence's `< 1e-6` does not.
    let (a, b, c, d) = ((0.0, 0.0), (1.0, 0.0), (0.5, 1e-6), (0.5, 1.0));
    assert!(!sequence_segments_intersect(a, b, c, d));
    assert!(crate::layout::geometry::segments_intersect(a, b, c, d));
}

fn sequence(source: &str) -> Layout {
    let graph = crate::parser::parse_mermaid(source).unwrap().graph;
    crate::layout::compute_layout(&graph, &Theme::modern(), &LayoutConfig::default())
}

/// The distance between the lifelines of `a` and `b`.
fn lane_span(layout: &Layout, a: &str, b: &str) -> f32 {
    (sequence_lane_center(&layout.nodes[b]) - sequence_lane_center(&layout.nodes[a])).abs()
}

#[test]
fn a_message_of_a_few_words_stays_on_one_line() {
    // Audit row 24: a message was wrapped at 14 characters whatever room
    // the diagram had, so a short sentence became three narrow lines.
    let layout = sequence("sequenceDiagram\n  A->>B: Please confirm the order today\n");
    let label = layout.edges[0].label.as_ref().unwrap();
    assert_eq!(label.lines, ["Please confirm the order today"]);
}

#[test]
fn the_lifelines_part_to_hold_a_message_on_one_line() {
    let layout = sequence("sequenceDiagram\n  A->>B: Please confirm the order today\n");
    let label = layout.edges[0].label.as_ref().unwrap();
    let span = lane_span(&layout, "A", "B");
    assert!(
        label.width + 12.0 <= span,
        "label {} wide between lifelines {span} apart",
        label.width
    );
}

#[test]
fn a_long_message_still_wraps_and_fits_between_its_lifelines() {
    let text = "Please confirm the order today and send the invoice to the customer by mail";
    let layout = sequence(&format!("sequenceDiagram\n  A->>B: {text}\n"));
    let label = layout.edges[0].label.as_ref().unwrap();
    assert!(label.lines.len() > 1, "{:?}", label.lines);
    assert!(label.lines.len() <= 3, "{:?}", label.lines);
    assert!(label.width + 12.0 <= lane_span(&layout, "A", "B"));
}

#[test]
fn a_message_to_oneself_keeps_its_narrow_wrap() {
    // It is drawn beside its loop, where the next lifeline is close.
    let layout =
        sequence("sequenceDiagram\n  A->>A: Please confirm the order today\n  A->>B: ok\n");
    let label = layout.edges[0].label.as_ref().unwrap();
    assert!(label.lines.len() > 1, "{:?}", label.lines);
}

#[test]
fn a_wide_message_across_a_lifeline_keeps_its_label_over_its_arrow() {
    // A label wider than the room between two lifelines found no free
    // place on its arrow and was put beyond the last participant.
    let layout = sequence(
        "sequenceDiagram\n  participant A\n  participant B\n  participant C\n  A->>C: API Request + Access Token\n",
    );
    let edge = &layout.edges[0];
    let label = edge.label.as_ref().unwrap();
    assert_eq!(label.lines.len(), 1);
    let (x, y) = edge.label_anchor.unwrap();
    let left = sequence_lane_center(&layout.nodes["A"]);
    let right = sequence_lane_center(&layout.nodes["C"]);
    assert!(
        x - label.width / 2.0 >= left && x + label.width / 2.0 <= right,
        "label centred at {x}, {} wide, arrow from {left} to {right}",
        label.width
    );
    let arrow_y = edge.points[0].1;
    assert!(
        y < arrow_y && arrow_y - y < label.height + 12.0,
        "label at {y}, arrow at {arrow_y}"
    );
}

fn notes(layout: &Layout) -> Vec<SequenceNoteLayout> {
    let DiagramData::Sequence(seq) = &layout.diagram else {
        panic!("not a sequence layout");
    };
    seq.notes.clone()
}

#[test]
fn a_note_of_a_few_words_stays_on_one_line() {
    // Notes were wrapped at 14 characters, like actor names.
    let layout =
        sequence("sequenceDiagram\n  A->>B: hi\n  Note right of B: Alice starts here today\n");
    assert_eq!(notes(&layout)[0].label.lines, ["Alice starts here today"]);
}

#[test]
fn a_long_note_wraps_like_a_message() {
    let text = "Payment must be completed within twenty four hours or the order is cancelled";
    let layout = sequence(&format!(
        "sequenceDiagram\n  A->>B: hi\n  Note over A,B: {text}\n"
    ));
    let lines = &notes(&layout)[0].label.lines;
    assert!(lines.len() > 1 && lines.len() <= 3, "{lines:?}");
}
