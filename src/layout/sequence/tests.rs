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
