//! The i18n fixture set: every language × diagram file exists, parses, and
//! carries real non-ASCII text. Rendering assertions arrive in M2's i18n suite.

use std::fs;
use std::path::PathBuf;

const LANGS: [&str; 6] = ["ja", "km", "km-en", "zh", "ko", "th"];
const DIAGRAMS: [&str; 6] = ["flowchart", "sequence", "class", "state", "mindmap", "pie"];
/// Khmer-only fixtures for the other 17 diagram types, so `km` covers all 23.
const KM_EXTRA: [&str; 17] = [
    "er",
    "journey",
    "timeline",
    "gantt",
    "requirement",
    "gitgraph",
    "c4",
    "sankey",
    "quadrant",
    "zenuml",
    "block",
    "packet",
    "kanban",
    "architecture",
    "radar",
    "treemap",
    "xychart",
];

fn fixture_path(lang: &str, diagram: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/i18n/fixtures")
        .join(lang)
        .join(format!("{diagram}.mmd"))
}

fn all_fixtures() -> Vec<(String, Result<String, String>)> {
    let mut out = Vec::new();
    for lang in LANGS {
        for diagram in DIAGRAMS {
            let path = fixture_path(lang, diagram);
            let name = format!("{lang}/{diagram}.mmd");
            out.push((name, fs::read_to_string(&path).map_err(|e| e.to_string())));
        }
    }
    for diagram in KM_EXTRA {
        let path = fixture_path("km", diagram);
        let name = format!("km/{diagram}.mmd");
        out.push((name, fs::read_to_string(&path).map_err(|e| e.to_string())));
    }
    out
}

#[test]
fn every_i18n_fixture_exists_and_parses() {
    let mut failures = Vec::new();
    for (name, source) in all_fixtures() {
        match source {
            Err(err) => failures.push(format!("{name}: cannot read: {err}")),
            Ok(src) => {
                if let Err(err) = mermaidrs::__internal::parse_mermaid_strict(&src) {
                    failures.push(format!("{name}: does not parse: {err}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} fixture problem(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn every_i18n_fixture_has_visible_non_ascii_text() {
    let mut failures = Vec::new();
    for (name, source) in all_fixtures() {
        let Ok(src) = source else { continue };
        let count = src
            .chars()
            .filter(|c| !c.is_ascii() && !c.is_whitespace())
            .count();
        if count < 20 {
            failures.push(format!("{name}: only {count} non-ASCII characters"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn i18n_fixtures_contain_no_zero_width_space() {
    let offenders: Vec<String> = all_fixtures()
        .into_iter()
        .filter_map(|(name, source)| source.ok().filter(|s| s.contains('\u{200B}')).map(|_| name))
        .collect();
    assert!(offenders.is_empty(), "U+200B found in: {offenders:?}");
}
