//! Every fixture: the wrappers name exactly what `ElementIds` names.

use super::tests::wrappers;
use crate::config::LayoutConfig;
use crate::element_ids::ElementIds;
use crate::ir::DiagramKind;
use crate::layout::compute_layout;
use crate::parser::parse_mermaid;
use crate::render::render_svg;
use crate::theme::Theme;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn collect_mmd(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_mmd(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("mmd") {
            out.push(path);
        }
    }
}

#[test]
fn every_fixture_names_its_elements_from_element_ids() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in [
        "tests/fixtures",
        "docs/comparison_sources",
        "benches/fixtures",
        "tests/i18n/fixtures",
    ] {
        collect_mmd(&root.join(dir), &mut files);
    }
    files.sort();
    let (theme, config) = (Theme::modern(), LayoutConfig::default());
    let mut failures = Vec::new();
    let mut checked = 0;
    for path in &files {
        let source = std::fs::read_to_string(path).unwrap();
        let Ok(parsed) = parse_mermaid(&source) else {
            continue;
        };
        let graph = parsed.graph;
        let layout = compute_layout(&graph, &theme, &config);
        let svg = render_svg(&layout, &theme, &config);
        let ids: &ElementIds = &layout.elements.ids;
        let name = path.strip_prefix(root).unwrap().display().to_string();
        checked += 1;

        // No invented names: a node is a graph node, an item, or an XY point.
        let known: BTreeSet<&str> = ids.node_ids().chain(ids.all_item_ids()).collect();
        for (id, _) in wrappers(&svg, "node") {
            let xy_point = graph.kind == DiagramKind::XYChart
                && id
                    .split_once('/')
                    .is_some_and(|(series, _)| known.contains(series));
            if !known.contains(id.as_str()) && !xy_point {
                failures.push(format!("{name}: node {id:?} is not in ElementIds"));
            }
        }
        // An edge is the edge `ElementIds` has at its index.
        let mut drawn_edges = BTreeSet::new();
        for (id, attrs) in wrappers(&svg, "edge") {
            let index: usize = attrs["data-index"].parse().unwrap();
            if ids.edge(index) != id {
                failures.push(format!("{name}: edge {id:?} at index {index}"));
            }
            if !drawn_edges.insert(index) {
                failures.push(format!("{name}: edge {id:?} drawn twice"));
            }
        }
        // An edge label belongs to a drawn edge.
        let edge_ids: BTreeSet<&str> = ids.edge_ids().iter().map(String::as_str).collect();
        for (id, _) in wrappers(&svg, "edge_label") {
            let edge = id.rsplit_once('/').map_or("", |(edge, _)| edge);
            if !edge_ids.contains(edge) {
                failures.push(format!("{name}: edge label {id:?} without its edge"));
            }
        }
        // A cluster is a cluster of `ElementIds`, or a gitgraph branch.
        let clusters: BTreeSet<&str> = ids.cluster_ids().iter().map(String::as_str).collect();
        for (id, _) in wrappers(&svg, "cluster") {
            if !clusters.contains(id.as_str()) && graph.kind != DiagramKind::GitGraph {
                failures.push(format!("{name}: cluster {id:?} is not in ElementIds"));
            }
        }
    }
    assert!(checked >= 280, "only {checked} fixtures parsed");
    assert!(
        failures.is_empty(),
        "{} violations:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
