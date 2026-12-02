//! A C4 shape is tall enough for its text, drawn first line at the top.

use super::*;

fn person(descr: &str) -> crate::layout::types::C4ShapeLayout {
    let source = format!("C4Context\n  Person(user, \"User\", \"{descr}\")\n");
    let graph = parse_mermaid(&source).unwrap().graph;
    let layout = compute_layout(
        &graph,
        &crate::theme::Theme::modern(),
        &LayoutConfig::default(),
    );
    let DiagramData::C4(c4) = layout.diagram else {
        panic!("not a C4 layout");
    };
    c4.shapes.into_iter().next().unwrap()
}

/// Room from the last description line's place to the bottom of the shape.
fn room_under_last_line(shape: &crate::layout::types::C4ShapeLayout, pitch: f32) -> f32 {
    let descr = shape.descr.as_ref().unwrap();
    shape.height - (descr.y + (descr.lines.len() as f32 - 1.0) * pitch)
}

#[test]
fn a_description_of_several_lines_keeps_the_room_one_line_has_under_it() {
    // The renderer draws the first line at the description's `y` and the
    // next ones a font size apart, so the shape must grow by that much.
    let font_size = LayoutConfig::default()
        .c4
        .shape_font_size(crate::ir::C4ShapeKind::Person);
    let one = person("Alpha");
    let three = person("Alpha<br>Beta<br>Gamma");
    assert_eq!(three.descr.as_ref().unwrap().lines.len(), 3);
    assert_eq!(
        room_under_last_line(&three, font_size),
        room_under_last_line(&one, font_size)
    );
}

#[test]
fn a_khmer_description_of_several_lines_keeps_the_room_one_line_has_under_it() {
    let one = person("អ្នកប្រើ");
    let two = person("អ្នកប្រើ<br>ប្រព័ន្ធ");
    let pitch = |s: &crate::layout::types::C4ShapeLayout| {
        let d = s.descr.as_ref().unwrap();
        d.height / d.lines.len() as f32
    };
    let gap = room_under_last_line(&two, pitch(&two)) - room_under_last_line(&one, pitch(&one));
    assert!(gap.abs() < 0.01, "{gap}");
}
