//! The element wrappers and mermaid.js classes of the chart kinds.

use super::tests::{assert_follows_css_table, graph_of, has_class, id_set, svg_of, tags, wrappers};
use crate::element_ids::{ElementIds, ItemGroup};

const PIE: &str = "pie title Pets\n\"Dogs\": 3\n\"Cats\": 2\n\"Dogs\": 1";
const QUADRANT: &str = "quadrantChart\ntitle Reach\nx-axis Low --> High\ny-axis Bad --> Good\nP1: [0.2, 0.8]\nP2: [0.7, 0.6]";
const RADAR: &str =
    "radar-beta\ntitle Skills\naxis Speed, Quality, Cost\ncurve Alpha {3,4,2}\ncurve Beta {2,3,5}";
const XYCHART: &str =
    "xychart-beta\ntitle \"T\"\nx-axis [a, b]\ny-axis \"v\" 0 --> 10\nbar [3, 7]\nline [2, 5]";
const SANKEY: &str = "sankey\nA, B, 10\nA, C, 5\nB, D, 3\nC, D, 7";

fn ids_of(source: &str) -> ElementIds {
    ElementIds::for_graph(&graph_of(source))
}

fn wrapper_ids(svg: &str, kind: &str) -> Vec<String> {
    wrappers(svg, kind).into_iter().map(|(id, _)| id).collect()
}

#[test]
fn chart_kinds_tag_every_data_element() {
    // Pie: a slice and its label are two parts of one node, in paint order
    // (largest slice first); legend entries and the title are labels.
    let svg = svg_of(PIE);
    let ids = ids_of(PIE);
    assert_eq!(
        ids.item_ids(ItemGroup::PieSlice),
        ["Dogs", "Cats", "Dogs#1"]
    );
    assert_eq!(
        wrapper_ids(&svg, "node"),
        ["Dogs", "Cats", "Dogs#1", "Dogs", "Cats", "Dogs#1"]
    );
    assert_eq!(
        wrapper_ids(&svg, "label"),
        ["Dogs/legend", "Cats/legend", "Dogs#1/legend", "title"]
    );

    let svg = svg_of(QUADRANT);
    assert_eq!(wrapper_ids(&svg, "node"), ["P1", "P2"]);
    assert_eq!(wrapper_ids(&svg, "label"), ["title"]);

    let svg = svg_of(RADAR);
    assert_eq!(wrapper_ids(&svg, "node"), ["Alpha", "Beta"]);
    assert_eq!(
        wrapper_ids(&svg, "label"),
        ["Alpha/legend", "Beta/legend", "title"]
    );

    // XYChart: each bar and each line vertex is `<series>/<x>`; a line is
    // its series.
    let svg = svg_of(XYCHART);
    assert_eq!(
        wrapper_ids(&svg, "node"),
        ["bar/a", "bar/b", "line", "line/a", "line/b"]
    );
    assert_eq!(wrapper_ids(&svg, "label"), ["title"]);

    // Sankey: node boxes, then their labels (part 2), then the links.
    let svg = svg_of(SANKEY);
    let ids = ids_of(SANKEY);
    let nodes = wrapper_ids(&svg, "node");
    assert_eq!(nodes.len(), 8);
    assert_eq!(
        id_set(nodes.iter().map(String::as_str)),
        id_set(ids.node_ids())
    );
    let edges = wrappers(&svg, "edge");
    assert_eq!(
        id_set(edges.iter().map(|(id, _)| id.as_str())),
        id_set(["A->B", "A->C", "B->D", "C->D"])
    );
    for (id, attrs) in &edges {
        let (from, to) = id.split_once("->").unwrap();
        assert_eq!(attrs["data-mmdr-source"], from);
        assert_eq!(attrs["data-mmdr-target"], to);
        assert_eq!(ids.edge(attrs["data-index"].parse().unwrap()), id);
    }
}

#[test]
fn duplicate_sankey_flows_and_xy_categories_stay_distinct() {
    let svg = svg_of("sankey\nA, B, 10\nA, B, 5");
    let mut edges = wrapper_ids(&svg, "edge");
    edges.sort();
    assert_eq!(edges, ["A->B", "A->B#1"]);

    let svg = svg_of("xychart-beta\nx-axis [a, a]\nbar [3, 7]\nbar [1, 2]");
    assert_eq!(
        wrapper_ids(&svg, "node"),
        ["bar/a", "bar/a#1", "bar#1/a", "bar#1/a#1"]
    );
}

#[test]
fn chart_kinds_follow_the_css_table() {
    for (name, source) in [
        ("pie", PIE),
        ("quadrant", QUADRANT),
        ("radar", RADAR),
        ("xychart", XYCHART),
        ("sankey", SANKEY),
    ] {
        assert_follows_css_table(name, &svg_of(source));
    }
}

#[test]
fn chart_classes_are_numbered_like_mermaid() {
    let svg = svg_of(RADAR);
    for class in ["radarCurve-0", "radarCurve-1"] {
        assert!(has_class(&svg, "path", class), "{class}");
    }
    for class in ["radarLegendBox-0", "radarLegendBox-1"] {
        assert!(has_class(&svg, "rect", class), "{class}");
    }
    // The plot number is the series' position among all series.
    let svg = svg_of("xychart-beta\nx-axis [p, q]\nline [2, 5]\nbar [3, 7]\nbar [1, 2]");
    let classes: Vec<String> = tags(&svg, "g")
        .iter()
        .filter_map(|a| a.get("class").cloned())
        .filter(|c| c.contains("-plot-"))
        .collect();
    assert_eq!(
        classes,
        [
            "bar-plot-1",
            "bar-plot-1",
            "bar-plot-2",
            "bar-plot-2",
            "line-plot-0"
        ]
    );
}
