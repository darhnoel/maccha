use super::parse_mermaid;
use crate::ir::{DiagramKind, Graph};
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

fn edge_ids(input: &str) -> Vec<Option<String>> {
    let graph = parse_mermaid(input).unwrap().graph;
    graph.edges.iter().map(|e| e.id.clone()).collect()
}

fn some(id: &str) -> Option<String> {
    Some(id.to_string())
}

#[test]
fn explicit_edge_id_is_stored() {
    assert_eq!(
        edge_ids("flowchart LR\nA e1@--> B\nA --> B"),
        [some("e1"), None]
    );
}

#[test]
fn explicit_edge_id_works_with_every_arrow_form() {
    for arrow in [
        "-->", "---", "-.->", "-.-", "==>", "===", "<-->", "--o", "--x", "o--o",
    ] {
        let input = format!("flowchart LR\nA e1@{arrow} B");
        let graph = parse_mermaid(&input)
            .unwrap_or_else(|e| panic!("{arrow}: {e}"))
            .graph;
        assert_eq!(graph.edges.len(), 1, "{arrow}");
        assert_eq!(graph.edges[0].id.as_deref(), Some("e1"), "{arrow}");
        assert_eq!(graph.edges[0].from, "A", "{arrow}");
        assert_eq!(graph.edges[0].to, "B", "{arrow}");
    }
}

#[test]
fn explicit_edge_id_keeps_the_edge_meaning() {
    for arrow in ["==>", "-.->", "<-->", "--o"] {
        let with = parse_mermaid(&format!("flowchart LR\nA e1@{arrow} B"))
            .unwrap()
            .graph;
        let without = parse_mermaid(&format!("flowchart LR\nA {arrow} B"))
            .unwrap()
            .graph;
        let (a, b) = (&with.edges[0], &without.edges[0]);
        assert_eq!(
            format!("{:?}", (a.style, a.directed, a.arrow_start, a.arrow_end)),
            format!("{:?}", (b.style, b.directed, b.arrow_start, b.arrow_end)),
            "{arrow}"
        );
        assert_eq!(with.nodes.len(), without.nodes.len(), "{arrow}");
    }
}

#[test]
fn explicit_edge_id_with_labels() {
    assert_eq!(edge_ids("flowchart LR\nA e1@-->|yes| B"), [some("e1")]);
    let graph = parse_mermaid("flowchart LR\nA e1@-- yes --> B")
        .unwrap()
        .graph;
    assert_eq!(graph.edges[0].id.as_deref(), Some("e1"));
    assert_eq!(graph.edges[0].label.as_deref(), Some("yes"));
}

#[test]
fn explicit_edge_ids_in_chains_and_with_shapes() {
    assert_eq!(
        edge_ids("flowchart LR\nA e1@--> B e2@--> C"),
        [some("e1"), some("e2")]
    );
    assert_eq!(
        edge_ids("flowchart LR\nA --> B e2@--> C"),
        [None, some("e2")]
    );
    assert_eq!(
        edge_ids("flowchart LR\nA[Start] e-1@--> B(End)"),
        [some("e-1")]
    );
    let graph = parse_mermaid("flowchart LR\nA[Start] e_1@--> B(End)")
        .unwrap()
        .graph;
    assert_eq!(graph.nodes["A"].label, "Start");
    assert_eq!(graph.nodes["B"].label, "End");
    assert_eq!(graph.nodes.len(), 2);
}

#[test]
fn explicit_edge_id_goes_to_one_edge_of_an_ampersand_expansion() {
    // mermaid.js `flowDb.addLink`: only the (last source, first target) edge
    // takes the ID.
    assert_eq!(edge_ids("flowchart LR\nA & B e1@--> C"), [None, some("e1")]);
    assert_eq!(edge_ids("flowchart LR\nA e1@--> B & C"), [some("e1"), None]);
    assert_eq!(
        edge_ids("flowchart LR\nA & B e1@--> C & D"),
        [None, None, some("e1"), None]
    );
}

#[test]
fn at_sign_in_edge_text_is_not_an_edge_id() {
    for (input, label) in [
        ("flowchart LR\nA -- x@-- y --> B", "x@-- y"),
        ("flowchart LR\nA -- hi e1@-x --> B", "hi e1@-x"),
        ("flowchart LR\nA -. hi e1@-x .-> B", "hi e1@-x"),
    ] {
        let graph = parse_mermaid(input).unwrap().graph;
        assert_eq!(graph.edges.len(), 1, "{input:?}");
        assert_eq!(graph.edges[0].id, None, "{input}");
        assert_eq!(graph.edges[0].label.as_deref(), Some(label), "{input}");
        let keys: Vec<&str> = graph.nodes.keys().map(String::as_str).collect();
        assert_eq!(keys, ["A", "B"], "{input}");
    }
    // A lone `-` inside the text does not close it; the arrow does.
    use super::flowchart::in_edge_text;
    assert!(in_edge_text("A -- my e-mail "));
    assert!(in_edge_text("A == to-do "));
    assert!(!in_edge_text("A -- my e-mail --> B "));
    assert!(!in_edge_text("A --- B "));
    assert!(!in_edge_text("A --> B "));
}

#[test]
fn at_sign_in_a_label_is_not_an_edge_id() {
    for input in [
        "flowchart LR\nA[user@example] --> B",
        "flowchart LR\nA[\"mail e1@--> x\"] --> B",
        "flowchart LR\nA(x e1@--> y) --> B",
        "flowchart LR\nA -->|mail e1@--> x| B",
        "flowchart LR\nA[user@example.com] e2@--> B",
    ] {
        let graph = parse_mermaid(input).unwrap().graph;
        assert_eq!(graph.edges.len(), 1, "{input}");
        let expected = input.contains(" e2@").then_some("e2");
        assert_eq!(graph.edges[0].id.as_deref(), expected, "{input}");
        assert_eq!(graph.nodes.len(), 2, "{input}");
    }
    let graph = parse_mermaid("flowchart LR\nA[user@example] --> B")
        .unwrap()
        .graph;
    assert_eq!(graph.nodes["A"].label, "user@example");
}

#[test]
fn edge_metadata_line_keeps_todays_behaviour() {
    // `e1@{ ... }` metadata is not parsed yet: the line is read as a node
    // statement exactly as before explicit IDs existed.
    let graph = parse_mermaid("flowchart LR\nA --> B\ne1@{ animate: true }")
        .unwrap()
        .graph;
    let keys: Vec<&str> = graph.nodes.keys().map(String::as_str).collect();
    assert_eq!(keys, ["A", "B", "e1@"]);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.edges[0].id, None);
}

#[test]
fn edge_syntax_without_id_is_unchanged() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/flowchart_parse_hashes.txt");
    let current: Vec<String> = fixture_sources()
        .into_iter()
        .filter_map(|(rel, source)| {
            // The recorded names use `/`; on Windows the walk gives `\`.
            // The order is the walk's (by path component) on both.
            let rel = rel.replace('\\', "/");
            let dump = match parse_mermaid(&source) {
                Ok(parsed) if parsed.graph.kind == DiagramKind::Flowchart => dump(&parsed.graph),
                Ok(_) => return None,
                Err(_) => "parse error".to_string(),
            };
            Some(format!("{rel} {:016x}", fnv1a(dump.as_bytes())))
        })
        .collect();
    assert!(
        current.len() >= 60,
        "found only {} flowchart fixtures",
        current.len()
    );
    if std::env::var_os("MACCHA_RECORD_PARSE_GOLDEN").is_some() {
        std::fs::write(&path, current.join("\n") + "\n").unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    let expected: Vec<&str> = expected.lines().collect();
    let current: Vec<&str> = current.iter().map(String::as_str).collect();
    assert_eq!(
        current, expected,
        "a flowchart fixture parses differently from css-base (Edge.id ignored)"
    );
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn sorted<K: Ord + Debug, V: Debug>(map: &std::collections::HashMap<K, V>) -> String {
    format!("{:?}", map.iter().collect::<BTreeMap<_, _>>())
}

/// Deterministic `Debug` of everything a flowchart parse produces, with the
/// new `Edge.id` (always `None` for ID-less syntax) left out.
fn dump(g: &Graph) -> String {
    let edges = format!("{:?}", g.edges).replace("id: None, ", "");
    let order: BTreeMap<_, _> = g.node_order.iter().collect();
    format!(
        "{:?}|{:?}|{:?}|{edges}|{:?}|{}|{:?}|{}|{}|{}|{}|{}|{}",
        g.direction,
        g.nodes,
        order,
        g.subgraphs,
        sorted(&g.edge_styles),
        g.edge_style_default,
        sorted(&g.class_defs),
        sorted(&g.node_classes),
        sorted(&g.node_styles),
        sorted(&g.subgraph_styles),
        sorted(&g.subgraph_classes),
        sorted(&g.node_links),
    )
}

/// `(repo-relative path, source)` of every `.mmd` under the fixture roots.
fn fixture_sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "mmd") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in [
        "tests/fixtures",
        "docs/comparison_sources",
        "benches/fixtures",
        "tests/i18n/fixtures",
    ] {
        walk(&root.join(dir), &mut files);
    }
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(root).ok()?.to_string_lossy().into_owned();
            Some((rel, std::fs::read_to_string(&path).ok()?))
        })
        .collect()
}
