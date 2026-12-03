//! How many C4 shapes and boundaries share a row.

use super::*;

const THREE_BOUNDARIES: &str = "C4Context
  Boundary(b1, \"One\") {
    Person(a, \"A\")
    Person(b, \"B\")
  }
  Boundary(b2, \"Two\") {
    Person(c, \"C\")
  }
  Boundary(b3, \"Three\") {
    Person(d, \"D\")
  }
";

/// The boundary and shape boxes of the C4 layout, as `(x, y)` pairs.
fn places(config: &LayoutConfig) -> Vec<(f32, f32)> {
    let graph = parse_mermaid(THREE_BOUNDARIES).unwrap().graph;
    let layout = compute_layout(&graph, &crate::theme::Theme::modern(), config);
    let DiagramData::C4(c4) = layout.diagram else {
        panic!("not a C4 layout");
    };
    let boundaries = c4.boundaries.iter().map(|b| (b.x, b.y));
    let shapes = c4.shapes.iter().map(|s| (s.x, s.y));
    boundaries.chain(shapes).collect()
}

fn with_counts(shapes_in_row: usize, boundaries_in_row: usize) -> LayoutConfig {
    let mut config = LayoutConfig::default();
    config.c4.c4_shape_in_row = shapes_in_row;
    config.c4.c4_boundary_in_row = boundaries_in_row;
    config
}

#[test]
fn zero_boundaries_in_a_row_lays_them_out_one_per_row() {
    assert_eq!(places(&with_counts(4, 0)), places(&with_counts(4, 1)));
}

#[test]
fn zero_shapes_in_a_row_lays_them_out_one_per_row() {
    assert_eq!(places(&with_counts(0, 2)), places(&with_counts(1, 2)));
}
