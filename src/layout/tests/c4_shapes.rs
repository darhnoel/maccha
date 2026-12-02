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

fn c4(source: &str) -> crate::layout::types::C4Layout {
    let graph = parse_mermaid(source).unwrap().graph;
    let layout = compute_layout(
        &graph,
        &crate::theme::Theme::modern(),
        &LayoutConfig::default(),
    );
    let DiagramData::C4(c4) = layout.diagram else {
        panic!("not a C4 layout");
    };
    c4
}

fn shape<'a>(
    c4: &'a crate::layout::types::C4Layout,
    id: &str,
) -> &'a crate::layout::types::C4ShapeLayout {
    c4.shapes.iter().find(|s| s.id == id).unwrap()
}

#[test]
fn an_arrow_between_two_shapes_side_by_side_is_level() {
    // A person is taller than a system. The arrow ran from a point worked
    // out from one shape's corner, so it sloped by a few pixels.
    let c4 = c4(
        "C4Context\n  Person(a, \"A\", \"Tall one\")\n  System(b, \"B\")\n  Rel(a, b, \"Uses\")\n",
    );
    let (a, b, rel) = (shape(&c4, "a"), shape(&c4, "b"), &c4.rels[0]);
    assert_eq!(rel.waypoints.len(), 2);
    assert_eq!(rel.start.1, rel.end.1);
    assert_eq!(rel.start.0, a.x + a.width);
    assert_eq!(rel.end.0, b.x);
    // Level with the middle of the height the two shapes share.
    let shared_top = a.y.max(b.y);
    let shared_bottom = (a.y + a.height).min(b.y + b.height);
    assert_eq!(rel.start.1, (shared_top + shared_bottom) / 2.0);
}

#[test]
fn an_arrow_between_two_stacked_shapes_is_upright() {
    // Four shapes fill a row, so the fifth starts the next one, under the first.
    let c4 = c4(
        "C4Context\n  System(a, \"A\")\n  System(x, \"X\")\n  System(y, \"Y\")\n  System(z, \"Z\")\n  System(b, \"B\")\n  Rel(a, b, \"Uses\")\n",
    );
    let (a, b, rel) = (shape(&c4, "a"), shape(&c4, "b"), &c4.rels[0]);
    assert!(b.y > a.y + a.height, "b is under a");
    assert_eq!(rel.start.0, rel.end.0);
    assert_eq!(rel.start.1, a.y + a.height);
    assert_eq!(rel.end.1, b.y);
    // In the middle of the width the two share.
    let shared_left = a.x.max(b.x);
    let shared_right = (a.x + a.width).min(b.x + b.width);
    assert_eq!(rel.start.0, (shared_left + shared_right) / 2.0);
}

#[test]
fn arrows_both_ways_between_two_shapes_do_not_lie_on_each_other() {
    let c4 = c4(
        "C4Context\n  System(a, \"A\")\n  System(b, \"B\")\n  Rel(a, b, \"Asks\")\n  Rel(b, a, \"Answers\")\n",
    );
    let (there, back) = (&c4.rels[0], &c4.rels[1]);
    assert_eq!(there.start.1, there.end.1);
    assert_eq!(back.start.1, back.end.1);
    assert!((there.start.1 - back.start.1).abs() >= 10.0);
}

#[test]
fn an_arrow_around_a_shape_leaves_and_arrives_through_the_top_edges() {
    // It left from the point on the side where a straight arrow would,
    // then ran up along that side, and came down along the target's side
    // with its head pointing along the border.
    let c4 = c4(
        "C4Context\n  System(a, \"A\")\n  System(b, \"B\")\n  System(c, \"C\")\n  Rel(a, c, \"Skips B\")\n",
    );
    let (a, c, rel) = (shape(&c4, "a"), shape(&c4, "c"), &c4.rels[0]);
    let w = &rel.waypoints;
    assert_eq!(w.len(), 4, "{w:?}");
    assert_eq!((rel.start, rel.end), (w[0], w[3]));
    assert_eq!(w[0], (a.x + a.width / 2.0, a.y));
    assert_eq!(w[3], (c.x + c.width / 2.0, c.y));
    // Up, across above every shape, and down.
    assert_eq!(w[1].0, w[0].0);
    assert_eq!(w[2].0, w[3].0);
    assert_eq!(w[1].1, w[2].1);
    assert!(w[1].1 < a.y.min(c.y));
}

#[test]
fn a_slanted_arrow_does_not_clip_the_corner_of_a_shape_it_passes() {
    // docs/comparison_sources/c4_container.mmd: the arrow from the API
    // gateway up to the auth provider, drawn centre to centre, ran through
    // the bottom right corner of the user between them.
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs/comparison_sources/c4_container.mmd"),
    )
    .unwrap();
    let c4 = c4(&source);
    for rel in &c4.rels {
        for leg in rel.waypoints.windows(2) {
            for step in 0..=400 {
                let t = step as f32 / 400.0;
                let x = leg[0].0 + (leg[1].0 - leg[0].0) * t;
                let y = leg[0].1 + (leg[1].1 - leg[0].1) * t;
                for s in c4
                    .shapes
                    .iter()
                    .filter(|s| s.id != rel.from && s.id != rel.to)
                {
                    let inside = x > s.x && x < s.x + s.width && y > s.y && y < s.y + s.height;
                    assert!(
                        !inside,
                        "{} -> {} runs through {} at ({x}, {y})",
                        rel.from, rel.to, s.id
                    );
                }
            }
        }
    }
}

/// `(left, top, right, bottom)` of a relation's label, where the renderer
/// draws it: centred on the middle of its two ends, moved by its offset.
fn label_box(rel: &crate::layout::types::C4RelLayout) -> (f32, f32, f32, f32) {
    let cx = rel.start.0.min(rel.end.0) + (rel.start.0 - rel.end.0).abs() / 2.0 + rel.offset_x;
    let cy = rel.start.1.min(rel.end.1) + (rel.start.1 - rel.end.1).abs() / 2.0 + rel.offset_y;
    let (w, h) = (rel.label.width, rel.label.height);
    (cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0)
}

fn boxes_overlap(a: (f32, f32, f32, f32), s: &crate::layout::types::C4ShapeLayout) -> bool {
    a.0 < s.x + s.width && a.2 > s.x && a.1 < s.y + s.height && a.3 > s.y
}

#[test]
fn a_relation_label_fits_beside_its_arrow_between_two_shapes() {
    // A label wider than the 64px gap was drawn over the shapes, or pushed
    // far from its arrow.
    let c4 = c4(
        "C4Context\n  Person(a, \"A\")\n  System(b, \"B\")\n  Rel(a, b, \"Uses the system every single day\")\n",
    );
    let (a, b, rel) = (shape(&c4, "a"), shape(&c4, "b"), &c4.rels[0]);
    let label = label_box(rel);
    assert!(
        !boxes_overlap(label, a) && !boxes_overlap(label, b),
        "{label:?}"
    );
    assert!(
        label.0 >= a.x + a.width && label.2 <= b.x,
        "{label:?} between {} and {}",
        a.x + a.width,
        b.x
    );
    let arrow_y = rel.start.1;
    assert!(
        label.3 <= arrow_y && arrow_y - label.3 <= 8.0,
        "label {label:?}, arrow at {arrow_y}"
    );
}

#[test]
fn a_detour_label_sits_on_its_middle_leg() {
    let c4 = c4(
        "C4Context\n  System(a, \"A\")\n  System(b, \"B\")\n  System(c, \"C\")\n  Rel(a, c, \"Skips B\")\n",
    );
    let rel = &c4.rels[0];
    let w = &rel.waypoints;
    assert_eq!(w.len(), 4);
    let label = label_box(rel);
    let leg_y = w[1].1;
    assert!(
        label.0 >= w[1].0.min(w[2].0) && label.2 <= w[1].0.max(w[2].0),
        "{label:?} {w:?}"
    );
    assert!(
        label.3 <= leg_y && leg_y - label.3 <= 8.0,
        "label {label:?}, leg at {leg_y}"
    );
}

#[test]
fn relation_labels_do_not_cross_other_arrows_or_shapes() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs/comparison_sources/c4_container.mmd"),
    )
    .unwrap();
    let c4 = c4(&source);
    for rel in &c4.rels {
        let label = label_box(rel);
        for s in &c4.shapes {
            assert!(
                !boxes_overlap(label, s),
                "label of {}->{} over {}",
                rel.from,
                rel.to,
                s.id
            );
        }
        // A boundary's name and type, centred under its top edge.
        for b in &c4.boundaries {
            for text in [Some(&b.label), b.boundary_type.as_ref()]
                .into_iter()
                .flatten()
            {
                let cx = b.x + b.width / 2.0;
                let (left, right) = (cx - text.width / 2.0, cx + text.width / 2.0);
                let (top, bottom) = (
                    b.y + text.y - text.height / 2.0,
                    b.y + text.y + text.height / 2.0,
                );
                let apart =
                    label.2 <= left || label.0 >= right || label.3 <= top || label.1 >= bottom;
                assert!(
                    apart,
                    "label of {}->{} over the title of {}",
                    rel.from, rel.to, b.id
                );
            }
        }
        for other in c4.rels.iter().filter(|o| !std::ptr::eq(*o, rel)) {
            for leg in other.waypoints.windows(2) {
                let crosses = (0..=50).any(|i| {
                    let t = i as f32 / 50.0;
                    let (x, y) = (
                        leg[0].0 + (leg[1].0 - leg[0].0) * t,
                        leg[0].1 + (leg[1].1 - leg[0].1) * t,
                    );
                    x > label.0 && x < label.2 && y > label.1 && y < label.3
                });
                assert!(
                    !crosses,
                    "label of {}->{} crosses the arrow {}->{}",
                    rel.from, rel.to, other.from, other.to
                );
            }
        }
    }
}
