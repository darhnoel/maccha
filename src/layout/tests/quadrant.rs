//! Quadrant chart point labels keep to their quadrant, and the title wraps
//! only when it is wider than the chart.

use super::*;

const HEADER: &str = "quadrantChart\n  title Reach\n  x-axis Low --> High\n  y-axis Small --> Large\n  quadrant-1 Expand\n  quadrant-2 Promote\n  quadrant-3 Re-evaluate\n  quadrant-4 Improve\n";

fn quadrant(source: &str) -> QuadrantLayout {
    let graph = parse_mermaid(source).unwrap().graph;
    let layout = compute_layout(
        &graph,
        &crate::theme::Theme::modern(),
        &LayoutConfig::default(),
    );
    let DiagramData::Quadrant(quadrant) = layout.diagram else {
        panic!("not a quadrant layout");
    };
    quadrant
}

/// A chart with one point, as `(chart, point, centre of the point's label)`.
fn one_point(point: &str) -> (QuadrantLayout, QuadrantPointLayout, (f32, f32)) {
    let q = quadrant(&format!("{HEADER}  {point}\n"));
    let p = q.points[0].clone();
    let at = crate::layout::point_label_centre(&q, &p);
    (q, p, at)
}

/// `(left, right, top, bottom)` of a block centred on `(x, y)`.
fn rect(x: f32, y: f32, block: &TextBlock) -> (f32, f32, f32, f32) {
    (
        x - block.width / 2.0,
        x + block.width / 2.0,
        y - block.height / 2.0,
        y + block.height / 2.0,
    )
}

#[test]
fn a_point_far_from_the_dividers_keeps_its_label_centred_below_it() {
    let (_, p, at) = one_point("A: [0.75, 0.25]");
    assert_eq!(at, (p.x, p.y + 15.0));
}

#[test]
fn a_point_label_stays_on_its_side_of_the_vertical_divider() {
    // Audit row 20: the label was centred under its point whatever lay
    // there, so it ran across the line between two quadrants.
    let (q, p, at) = one_point("Campaign Alpha Long: [0.45, 0.8]");
    let divider = q.grid_x + q.grid_width / 2.0;
    let (_, right, _, _) = rect(at.0, at.1, &p.label);
    assert!(p.x < divider);
    assert!(right < divider, "label ends at {right}, divider {divider}");

    let (q, p, at) = one_point("Campaign Alpha Long: [0.55, 0.8]");
    let divider = q.grid_x + q.grid_width / 2.0;
    let (left, _, _, _) = rect(at.0, at.1, &p.label);
    assert!(left > divider, "label starts at {left}, divider {divider}");
}

#[test]
fn a_point_just_above_the_horizontal_divider_has_its_label_above_it() {
    let (q, p, at) = one_point("A: [0.25, 0.52]");
    let divider = q.grid_y + q.grid_height / 2.0;
    let (_, _, _, bottom) = rect(at.0, at.1, &p.label);
    assert!(p.y < divider);
    assert!(
        bottom < divider,
        "label ends at {bottom}, divider {divider}"
    );
    assert!(at.1 < p.y);
}

#[test]
fn a_point_label_does_not_cover_the_name_of_its_quadrant() {
    // Quadrant 3's name is drawn at the top of the lower left quadrant.
    let (q, p, at) = one_point("Campaign C: [0.25, 0.47]");
    let name = q.quadrant_labels[2].as_ref().unwrap();
    let name_rect = rect(
        q.grid_x + q.grid_width / 4.0,
        q.grid_y + q.grid_height / 2.0 + 15.0,
        name,
    );
    let label = rect(at.0, at.1, &p.label);
    let apart = label.1 <= name_rect.0
        || label.0 >= name_rect.1
        || label.3 <= name_rect.2
        || label.2 >= name_rect.3;
    assert!(apart, "label {label:?} over quadrant name {name_rect:?}");
}

#[test]
fn a_title_narrower_than_the_chart_stays_on_one_line() {
    let q = quadrant(
        "quadrantChart\n  title Reach and engagement of every campaign\n  x-axis Low --> High\n",
    );
    assert_eq!(q.title.unwrap().lines.len(), 1);
}

#[test]
fn a_title_wider_than_the_chart_wraps() {
    let title = "Reach and engagement ".repeat(8);
    let q = quadrant(&format!(
        "quadrantChart\n  title {title}\n  x-axis Low --> High\n"
    ));
    assert!(q.title.unwrap().lines.len() > 1);
}
