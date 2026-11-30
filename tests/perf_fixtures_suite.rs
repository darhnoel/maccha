//! The instruction-budget fixtures (`tests/perf/`) must parse strictly, so a
//! broken fixture fails here rather than in the valgrind CI job.

use std::path::Path;

fn parse(name: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/perf")
        .join(name);
    let input = std::fs::read_to_string(&path).unwrap();
    mermaidrs::__internal::parse_mermaid_strict(&input)
        .unwrap_or_else(|err| panic!("{} does not parse: {err}", path.display()));
}

#[test]
fn ascii_perf_fixture_parses_strictly() {
    parse("flowchart_ascii_40.mmd");
}

#[test]
fn khmer_perf_fixture_parses_strictly() {
    parse("flowchart_km_40.mmd");
}
