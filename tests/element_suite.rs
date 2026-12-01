//! Invariants of the element wrappers and CSS hooks, over every fixture.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const CORPUS_DIRS: [&str; 4] = [
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
    "tests/i18n/fixtures",
];
const KINDS: [&str; 6] = [
    "node",
    "edge",
    "edge_label",
    "cluster",
    "label",
    "decoration",
];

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

fn corpus() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in CORPUS_DIRS {
        collect_mmd(&root.join(dir), &mut files);
    }
    files.sort();
    files
}

/// What is wrong with the wrappers and CSS hooks of `svg`; empty when nothing is.
fn violations(svg: &str) -> Vec<String> {
    let mut found = Vec::new();
    // (a) well-formed.
    let doc = match roxmltree::Document::parse(svg) {
        Ok(doc) => doc,
        Err(error) => return vec![format!("not well-formed: {error}")],
    };
    let is_error_page = doc
        .descendants()
        .any(|node| node.attribute("class") == Some("error-icon"));
    let mut ids = HashSet::new();
    // The `id` attributes one element ID was written under.
    let mut parts: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for node in doc.descendants().filter(roxmltree::Node::is_element) {
        // (b) every `id` is unique.
        if let Some(id) = node.attribute("id")
            && !ids.insert(id.to_string())
        {
            found.push(format!("duplicate id {id:?}"));
        }
        // (c) every wrapper has one of the six kinds, on a <g>, with its ID.
        if let Some(kind) = node.attribute("data-mmdr-kind") {
            let raw = node.attribute("data-mmdr-id").unwrap_or("");
            let id = node.attribute("id").unwrap_or("");
            if !KINDS.contains(&kind) {
                found.push(format!("unknown kind {kind:?}"));
            }
            if !node.has_tag_name("g") || raw.is_empty() {
                found.push(format!(
                    "wrapper <{}> without an ID",
                    node.tag_name().name()
                ));
            }
            if !id.starts_with(&format!("mmdr-{kind}-")) {
                found.push(format!("wrapper id {id:?} does not name its kind {kind:?}"));
            }
            if kind == "edge"
                && (node.attribute("data-mmdr-source").is_none()
                    || node.attribute("data-mmdr-target").is_none()
                    || node.attribute("data-index").is_none())
            {
                found.push(format!("edge {raw:?} without source, target or index"));
            }
            parts
                .entry((kind.to_string(), raw.to_string()))
                .or_default()
                .push(id.to_string());
        } else if node.attribute("data-mmdr-id").is_some() {
            found.push("data-mmdr-id without a kind".to_string());
        }
        // (e) a class attribute is non-empty, single-spaced, without repeats.
        if let Some(class) = node.attribute("class") {
            let tokens: Vec<&str> = class.split(' ').collect();
            let distinct: HashSet<&str> = tokens.iter().copied().collect();
            if tokens.iter().any(|token| token.is_empty()) || distinct.len() != tokens.len() {
                found.push(format!("malformed class {class:?}"));
            }
        }
        // (f) no stylesheet unless the caller gave one.
        if node.has_tag_name("style") && !is_error_page {
            found.push("<style> without themeCSS".to_string());
        }
    }
    if svg.contains("mmdr-css-") {
        found.push("scope class without themeCSS".to_string());
    }
    // (d) an element drawn in several passes is one `/part-N` set: the bare
    // id first, then `.2Fpart-2`, `.2Fpart-3`, … in order.
    for ((kind, raw), written) in &parts {
        let base = &written[0];
        for (index, id) in written.iter().enumerate().skip(1) {
            if !id.starts_with(base.as_str()) || !id[base.len()..].starts_with(".2Fpart-") {
                found.push(format!("{kind} {raw:?}: part {index} has id {id:?}"));
            }
        }
    }
    found
}

#[test]
fn every_fixture_has_unique_ids_and_tags_every_parsed_element() {
    let files = corpus();
    assert!(files.len() >= 290, "only {} fixtures found", files.len());
    let mut rendered = 0;
    let mut wrapped = 0;
    let mut failures = Vec::new();
    for path in &files {
        let source = std::fs::read_to_string(path).unwrap();
        // A fixture the strict pipeline rejects has no SVG to check.
        let Ok(svg) = maccha::render(&source) else {
            continue;
        };
        rendered += 1;
        if svg.contains("data-mmdr-kind=") {
            wrapped += 1;
        }
        for violation in violations(&svg) {
            failures.push(format!("{}: {violation}", path.display()));
        }
    }
    assert!(
        failures.is_empty(),
        "{} violations:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(rendered >= 280, "only {rendered} fixtures rendered");
    assert_eq!(wrapped, rendered, "fixtures with no wrapper at all");
}

#[test]
fn the_checker_catches_each_kind_of_violation() {
    let ok = r#"<svg xmlns="http://www.w3.org/2000/svg"><g id="mmdr-node-A" data-mmdr-id="A" data-mmdr-kind="node" class="node default"><rect/></g><g id="mmdr-node-A.2Fpart-2" data-mmdr-id="A" data-mmdr-kind="node"/></svg>"#;
    assert_eq!(violations(ok), Vec::<String>::new());
    for (bad, expected) in [
        (ok.replace("A.2Fpart-2", "A"), "duplicate id"),
        (ok.replace("A.2Fpart-2", "B"), "part 1 has id"),
        (
            ok.replace("node default", "node  default"),
            "malformed class",
        ),
        (ok.replace("node default", "node node"), "malformed class"),
        (
            ok.replace("kind=\"node\" class", "kind=\"thing\" class"),
            "unknown kind",
        ),
        (
            ok.replace("<rect/>", "<style>a{}</style>"),
            "<style> without themeCSS",
        ),
        (
            ok.replace("node default", "node mmdr-css-12345678"),
            "scope class",
        ),
        (ok.replace("<rect/>", "<rect>"), "not well-formed"),
    ] {
        let found = violations(&bad);
        assert!(
            found.iter().any(|v| v.contains(expected)),
            "{expected}: {found:?}"
        );
    }
}
