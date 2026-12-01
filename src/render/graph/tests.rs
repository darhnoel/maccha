//! The element wrappers and mermaid.js classes of the graph-family kinds.

use crate::config::LayoutConfig;
use crate::element_ids::ElementIds;
use crate::ir::Graph;
use crate::layout::compute_layout;
use crate::parser::parse_mermaid;
use crate::render::render_svg;
use crate::theme::Theme;
use regex::Regex;
use std::collections::{BTreeSet, HashMap};

/// One source per graph-family kind, each with every element the kind draws.
const KINDS: &[(&str, &str)] = &[
    (
        "flowchart",
        "flowchart LR\nsubgraph S[G]\nA[a]-->|x|B(b)\nend\nB-.->C:::hot\nC==>D{d}\nclassDef hot fill:#f96",
    ),
    (
        "class",
        "classDiagram\nAnimal <|-- Duck : is\nAnimal ..> Food\nclass Duck{\n+swim()\n}",
    ),
    (
        "state",
        "stateDiagram-v2\n[*] --> Still\nStill --> Moving : go\nstate Outer {\nMoving --> Crash\n}\nnote right of Still : resting",
    ),
    (
        "er",
        "erDiagram\nCUSTOMER ||--o{ ORDER : places\nORDER {\nint id\n}",
    ),
    ("block", "block-beta\nA --> B\nB --> C"),
    (
        "kanban",
        "kanban\n  todo[To Do]\n    t1[Spec]\n  done[Done]\n    t4[Test]",
    ),
    ("packet", "packet\n0-3: \"Version\"\n4-7: \"IHL\""),
    (
        "mindmap",
        "mindmap\n  root((Root))\n    Origins\n      Long history\n    Research",
    ),
    (
        "treemap",
        "treemap-beta\n\"Products\"\n    \"Phones\": 40\n    \"Laptops\": 25\n\"Services\"\n    \"Cloud\": 20",
    ),
];

pub(super) fn graph_of(source: &str) -> Graph {
    parse_mermaid(source).unwrap().graph
}

pub(super) fn svg_of(source: &str) -> String {
    let (theme, config) = (Theme::modern(), LayoutConfig::default());
    let layout = compute_layout(&graph_of(source), &theme, &config);
    render_svg(&layout, &theme, &config)
}

fn unescape(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

/// The attributes of every open tag named `tag`, in document order.
pub(super) fn tags(svg: &str, tag: &str) -> Vec<HashMap<String, String>> {
    let open = Regex::new(&format!(r"<{tag}(\s[^<>]*)?>")).unwrap();
    let attr = Regex::new(r#"([A-Za-z_:][-A-Za-z0-9_:.]*)="([^"]*)""#).unwrap();
    open.find_iter(svg)
        .map(|m| {
            attr.captures_iter(m.as_str())
                .map(|c| (c[1].to_string(), unescape(&c[2])))
                .collect()
        })
        .collect()
}

/// The wrappers of `kind`, as `(data-mmdr-id, attributes)`.
pub(super) fn wrappers(svg: &str, kind: &str) -> Vec<(String, HashMap<String, String>)> {
    tags(svg, "g")
        .into_iter()
        .filter(|a| a.get("data-mmdr-kind").map(String::as_str) == Some(kind))
        .map(|a| (a["data-mmdr-id"].clone(), a))
        .collect()
}

pub(super) fn id_set<'a>(ids: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    ids.into_iter().map(str::to_string).collect()
}

pub(super) fn has_class(svg: &str, tag: &str, class: &str) -> bool {
    tags(svg, tag)
        .iter()
        .any(|a| a.get("class").map(String::as_str) == Some(class))
}

#[test]
fn graph_kinds_tag_every_node_edge_and_cluster() {
    for (name, source) in KINDS {
        let graph = graph_of(source);
        let ids = ElementIds::for_graph(&graph);
        let svg = svg_of(source);

        let nodes = wrappers(&svg, "node");
        assert_eq!(
            id_set(nodes.iter().map(|(id, _)| id.as_str())),
            id_set(ids.node_ids()),
            "{name}: nodes"
        );
        assert_eq!(
            nodes.len(),
            graph.nodes.len(),
            "{name}: one wrapper per node"
        );

        let clusters = wrappers(&svg, "cluster");
        assert_eq!(
            id_set(clusters.iter().map(|(id, _)| id.as_str())),
            id_set(ids.cluster_ids().iter().map(String::as_str)),
            "{name}: clusters"
        );

        let edges = wrappers(&svg, "edge");
        // A treemap draws nesting, not links: its parent links have no element.
        let drawn_edges: &[String] = if *name == "treemap" {
            &[]
        } else {
            ids.edge_ids()
        };
        assert_eq!(
            edges.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(),
            drawn_edges,
            "{name}: edges, in source order"
        );
        for (index, (id, attrs)) in edges.iter().enumerate() {
            let edge = &graph.edges[index];
            assert_eq!(attrs["data-index"], index.to_string(), "{name}: {id}");
            assert_eq!(
                attrs["data-mmdr-source"],
                ids.node(&edge.from),
                "{name}: {id}"
            );
            assert_eq!(
                attrs["data-mmdr-target"],
                ids.node(&edge.to),
                "{name}: {id}"
            );
        }

        for (id, _) in wrappers(&svg, "edge_label") {
            let (edge, part) = id.rsplit_once('/').unwrap();
            assert!(ids.edge_ids().iter().any(|e| e == edge), "{name}: {id}");
            assert!(
                ["label", "start-label", "end-label"].contains(&part),
                "{name}: {id}"
            );
        }
    }
}

#[test]
fn edge_labels_and_membership_are_tagged() {
    let svg = svg_of(KINDS[0].1);
    let labels = wrappers(&svg, "edge_label");
    assert_eq!(
        labels.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        ["A->B/label"]
    );
    let nodes: HashMap<_, _> = wrappers(&svg, "node").into_iter().collect();
    assert_eq!(
        nodes["A"].get("data-mmdr-parent").map(String::as_str),
        Some("S")
    );
    assert_eq!(nodes["C"].get("data-mmdr-parent"), None);

    let nested = svg_of("flowchart TD\nsubgraph Outer\nsubgraph Inner\nA-->B\nend\nC\nend");
    let clusters: HashMap<_, _> = wrappers(&nested, "cluster").into_iter().collect();
    assert_eq!(
        clusters["Inner"]
            .get("data-mmdr-parent")
            .map(String::as_str),
        Some("Outer")
    );
    assert_eq!(clusters["Outer"].get("data-mmdr-parent"), None);
    let nodes: HashMap<_, _> = wrappers(&nested, "node").into_iter().collect();
    assert_eq!(nodes["A"]["data-mmdr-parent"], "Inner");
    assert_eq!(nodes["C"]["data-mmdr-parent"], "Outer");
}

#[test]
fn flowchart_carries_mermaid_classes() {
    let svg = svg_of(KINDS[0].1);
    assert_eq!(tags(&svg, "svg")[0]["class"], "flowchart");
    let nodes: HashMap<_, _> = wrappers(&svg, "node").into_iter().collect();
    assert_eq!(nodes["A"]["class"], "node default");
    assert_eq!(nodes["C"]["class"], "node default hot");
    assert_eq!(wrappers(&svg, "cluster")[0].1["class"], "cluster");
    assert_eq!(wrappers(&svg, "edge_label")[0].1["class"], "edgeLabel");
    for class in [
        "edgePath edge-thickness-normal edge-pattern-solid flowchart-link",
        "edgePath edge-thickness-normal edge-pattern-dotted flowchart-link",
        "edgePath edge-thickness-thick edge-pattern-solid flowchart-link",
    ] {
        assert!(has_class(&svg, "path", class), "{class}");
    }
    assert!(has_class(&svg, "text", "nodeLabel"));
    assert!(has_class(&svg, "text", "cluster-label"));
    assert!(has_class(&svg, "rect", "basic label-container"));
    assert!(has_class(&svg, "polygon", "label-container"));
    assert!(has_class(&svg, "marker", "marker flowchart-v2"));
    assert!(has_class(&svg, "path", "arrowMarkerPath"));
}

#[test]
fn a_class_name_outside_the_identifier_grammar_is_not_written() {
    let svg =
        svg_of("flowchart LR\nA:::hot --> B\nclass B 9x\nclass A hot\nclassDef hot fill:#f96");
    let nodes: HashMap<_, _> = wrappers(&svg, "node").into_iter().collect();
    assert_eq!(nodes["A"]["class"], "node default hot");
    assert_eq!(nodes["B"]["class"], "node default");
}

/// `(diagram, tag, class alternatives)` for every row of the table in
/// `docs/css.md` that names a tag and at least one class.
fn css_table() -> Vec<(String, String, Vec<String>)> {
    // Read at run time: `docs/` is not in the published package, whose
    // tests must still compile.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/css.md");
    let doc = std::fs::read_to_string(&path).expect("docs/css.md");
    let tag = Regex::new(r"`<([a-z]+)>`").unwrap();
    let code = Regex::new(r"`([^`<]+)`").unwrap();
    doc.lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| Diagram"))
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let tag = tag.captures(cells[1])?[1].to_string();
            let classes: Vec<String> = code
                .captures_iter(cells[2])
                .map(|c| c[1].to_string())
                .filter(|c| !c.contains(['=', '.', '>']))
                .collect();
            (!classes.is_empty()).then(|| (cells[0].to_string(), tag, classes))
        })
        .collect()
}

/// Every row of `docs/css.md` for diagram `name` matches an element of `svg`.
pub(super) fn assert_follows_css_table(name: &str, svg: &str) {
    let table = css_table();
    let rows: Vec<_> = table.iter().filter(|(kind, ..)| kind == name).collect();
    if name != "treemap" {
        assert!(rows.len() >= 2, "{name}: no rows in docs/css.md");
    }
    for (_, tag, classes) in rows {
        let written: Vec<Vec<String>> = tags(svg, tag)
            .iter()
            .filter_map(|a| a.get("class"))
            .map(|c| c.split(' ').map(str::to_string).collect())
            .collect();
        // Every class of the row is written on some element of that tag;
        // the first (the full list) is written as one contiguous run.
        for (i, class) in classes.iter().enumerate() {
            let want: Vec<&str> = class.split(' ').collect();
            let found = written.iter().any(|have| {
                if i == 0 {
                    have.windows(want.len()).any(|w| w == want.as_slice())
                } else {
                    want.iter().all(|t| have.iter().any(|h| h == t))
                }
            });
            assert!(found, "{name}: no <{tag}> with class `{class}`");
        }
    }
}

#[test]
fn graph_kinds_follow_the_css_table() {
    for (name, source) in KINDS {
        assert_follows_css_table(name, &svg_of(source));
    }
}

#[test]
fn sequence_follows_the_css_table() {
    let source =
        "sequenceDiagram\nA->>B: m\nNote over A: n\nalt yes\nB-->>A: r\nelse no\nB->>A: s\nend";
    assert_follows_css_table("sequence", &svg_of(source));
}

const SEQUENCE: &str =
    "sequenceDiagram\nAlice->>Bob: hi\nNote right of Bob: n\nloop l\nBob-->>Alice: ok\nend";

#[test]
fn sequence_participant_parts_share_one_id() {
    let svg = svg_of(SEQUENCE);
    let alice: Vec<String> = wrappers(&svg, "node")
        .into_iter()
        .filter(|(id, _)| id == "Alice")
        .map(|(_, attrs)| attrs["id"].clone())
        .collect();
    // Today's paint order: lifeline, head box, footbox.
    assert_eq!(
        alice,
        [
            "mmdr-node-Alice",
            "mmdr-node-Alice.2Fpart-2",
            "mmdr-node-Alice.2Fpart-3"
        ]
    );
    assert_eq!(wrappers(&svg, "node").len(), 6);
}

#[test]
fn sequence_messages_use_pair_ids() {
    let svg = svg_of("sequenceDiagram\nA->>B: x\nA->>B: y\nB-->>A: z");
    let edges = wrappers(&svg, "edge");
    assert_eq!(
        edges.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        ["A->B", "A->B#1", "B->A"]
    );
    assert_eq!(edges[1].1["data-mmdr-source"], "A");
    assert_eq!(edges[1].1["data-mmdr-target"], "B");
    assert_eq!(edges[1].1["data-index"], "1");
    assert_eq!(
        wrappers(&svg, "edge_label")
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["A->B/label", "A->B#1/label", "B->A/label"]
    );
}

#[test]
fn sequence_frames_and_notes_are_tagged() {
    let source = "sequenceDiagram\nA->>B: m\nNote over A: first\nloop outer\nalt yes\nB->>A: r\nelse no\nB->>A: s\nend\nopt\nA->>B: t\nend\nend\nNote over B: second";
    let graph = graph_of(source);
    let ids = ElementIds::for_graph(&graph);
    let svg = svg_of(source);
    let clusters = wrappers(&svg, "cluster");
    assert_eq!(
        id_set(clusters.iter().map(|(id, _)| id.as_str())),
        id_set(["outer", "yes", "opt"])
    );
    assert_eq!(
        id_set(clusters.iter().map(|(id, _)| id.as_str())),
        id_set(ids.cluster_ids().iter().map(String::as_str))
    );
    let labels = wrappers(&svg, "label");
    assert_eq!(
        labels.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        ["note/0", "note/1"]
    );
    // Each note wrapper holds its own text.
    let first = svg.find(r#"data-mmdr-id="note/0""#).unwrap();
    let second = svg.find(r#"data-mmdr-id="note/1""#).unwrap();
    assert!(svg[first..second].contains(">first<"));
    assert!(svg[second..].contains(">second<"));
}

#[test]
fn zenuml_is_tagged_like_a_sequence_diagram() {
    let svg = svg_of("zenuml\n  Alice->Bob: Hello\n  Bob-->Alice: Reply");
    assert_eq!(
        wrappers(&svg, "edge")
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["Alice->Bob", "Bob->Alice"]
    );
    assert!(wrappers(&svg, "node").iter().any(|(id, _)| id == "Alice"));
}

#[test]
fn sequence_carries_mermaid_classes() {
    let svg = svg_of(SEQUENCE);
    for (tag, class) in [
        ("rect", "actor actor-top"),
        ("rect", "actor actor-bottom"),
        ("text", "actor actor-box"),
        ("line", "actor-line"),
        ("text", "messageText"),
        ("path", "note"),
        ("text", "noteText"),
        ("rect", "loopLine"),
        ("text", "loopText"),
        ("polygon", "labelBox"),
        ("text", "labelText"),
        ("rect", "edgeLabel sequenceEdgeLabel"),
    ] {
        assert!(has_class(&svg, tag, class), "<{tag} class=\"{class}\">");
    }
    for line in ["messageLine0", "messageLine1"] {
        let class = format!("edgePath {line}");
        let count = tags(&svg, "path")
            .iter()
            .filter(|a| a.get("class") == Some(&class))
            .count();
        assert_eq!(count, 1, "{class}");
    }
    assert_eq!(tags(&svg, "svg")[0].get("class"), None);
}

#[test]
fn parents_follow_the_nesting_even_when_a_cluster_only_holds_another() {
    let svg = svg_of("flowchart TD\nsubgraph Outer\nsubgraph Inner\nC\nend\nend");
    let clusters: HashMap<_, _> = wrappers(&svg, "cluster").into_iter().collect();
    assert_eq!(clusters["Inner"]["data-mmdr-parent"], "Outer");
    assert_eq!(clusters["Outer"].get("data-mmdr-parent"), None);
    let nodes: HashMap<_, _> = wrappers(&svg, "node").into_iter().collect();
    assert_eq!(nodes["C"]["data-mmdr-parent"], "Inner");

    let svg = svg_of("stateDiagram-v2\nstate Outer {\nstate Inner {\nC --> D\n}\n}");
    let clusters: HashMap<_, _> = wrappers(&svg, "cluster").into_iter().collect();
    assert_eq!(clusters["Inner"]["data-mmdr-parent"], "Outer");
    let nodes: HashMap<_, _> = wrappers(&svg, "node").into_iter().collect();
    assert_eq!(nodes["C"]["data-mmdr-parent"], "Inner");
}

#[test]
fn a_parent_is_always_a_drawn_cluster() {
    // Concurrent regions draw nothing: their states belong to the composite.
    let svg = svg_of("stateDiagram-v2\nstate Active {\nA --> B\n--\nC --> D\n}");
    let clusters: BTreeSet<String> = wrappers(&svg, "cluster")
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let nodes = wrappers(&svg, "node");
    assert!(nodes.len() >= 4);
    for (id, attrs) in nodes.iter().chain(wrappers(&svg, "cluster").iter()) {
        if let Some(parent) = attrs.get("data-mmdr-parent") {
            assert!(
                clusters.contains(parent),
                "{id}: parent {parent} is not drawn"
            );
        }
    }
    let nodes: HashMap<_, _> = nodes.into_iter().collect();
    assert_eq!(nodes["A"]["data-mmdr-parent"], "Active");
    assert_eq!(nodes["C"]["data-mmdr-parent"], "Active");
}
