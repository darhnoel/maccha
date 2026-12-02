//! State start and end circles sit before and after the states they join.

use super::*;

fn layout(source: &str) -> Layout {
    let graph = parse_mermaid(source).unwrap().graph;
    compute_layout(
        &graph,
        &crate::theme::Theme::modern(),
        &LayoutConfig::default(),
    )
}

/// `(top, bottom, left, right)` of a node.
fn edges_of(layout: &Layout, id: &str) -> (f32, f32, f32, f32) {
    let n = &layout.nodes[id];
    (n.y, n.y + n.height, n.x, n.x + n.width)
}

#[test]
fn the_end_circle_sits_below_its_state_when_a_label_pushes_the_state_down() {
    // Audit row 21: a long transition label moved the last state down, and
    // the end circle stayed at its old height, beside the state.
    for source in [
        "stateDiagram-v2\n[*] --> A\nA --> B : a long transition label here\nB --> [*]",
        "stateDiagram-v2\n[*] --> Waiting\nWaiting --> Processing : received a new order and checked the stock\nProcessing --> Done : shipped\nDone --> [*]",
    ] {
        let l = layout(source);
        let last = l
            .edges
            .iter()
            .find(|e| e.to == "__end_root__")
            .map(|e| e.from.clone())
            .unwrap();
        let (_, state_bottom, left, right) = edges_of(&l, &last);
        let (end_top, _, end_left, end_right) = edges_of(&l, "__end_root__");
        assert!(
            end_top > state_bottom,
            "{source}: end top {end_top} vs {last} bottom {state_bottom}"
        );
        // Below it, not off to one side.
        let centre = (end_left + end_right) / 2.0;
        assert!(
            left <= centre && centre <= right,
            "{source}: end centre {centre} not under {left}..{right}"
        );
    }
}

#[test]
fn the_start_circle_sits_above_its_state() {
    let l =
        layout("stateDiagram-v2\n[*] --> A : a long label on the very first transition\nA --> [*]");
    let (state_top, _, _, _) = edges_of(&l, "A");
    let (_, start_bottom, _, _) = edges_of(&l, "__start_root__");
    assert!(
        start_bottom < state_top,
        "start bottom {start_bottom} vs A top {state_top}"
    );
}

#[test]
fn an_end_circle_already_clear_of_its_state_does_not_move() {
    let l = layout("stateDiagram-v2\n[*] --> A\nA --> B\nB --> [*]");
    let (_, b_bottom, _, _) = edges_of(&l, "B");
    let (end_top, _, _, _) = edges_of(&l, "__end_root__");
    // The usual rank gap, unchanged by the fix.
    assert!(end_top - b_bottom > 15.0, "{end_top} vs {b_bottom}");
}

#[test]
fn an_end_circle_stays_outside_a_composite_it_does_not_belong_to() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/benches/fixtures/expanded/state_nested_choice.mmd"
    ))
    .unwrap();
    let l = layout(&source);
    let (top, bottom, left, right) = edges_of(&l, "__end_root__");
    for sub in l
        .subgraphs
        .iter()
        .filter(|s| s.id.as_deref() == Some("Processing"))
    {
        let apart =
            bottom < sub.y || top > sub.y + sub.height || right < sub.x || left > sub.x + sub.width;
        assert!(
            apart,
            "end circle {left},{top}..{right},{bottom} overlaps Processing"
        );
    }
}
