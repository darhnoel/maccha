//! Reference SVG snapshot gate.
//!
//! Every fixture in the corpus is rendered with `mermaidrs::render` and compared
//! byte-for-byte with `tests/snapshots/<flattened path>.snap`. Rendering depends on
//! the installed fonts, so the gate is only enforced on the reference runner
//! (GitHub Actions `ubuntu-24.04`), selected with `MERMAIDRS_SNAPSHOTS`:
//!
//! * `check`  – compare and fail on any missing, orphan or differing snapshot
//! * `update` – rewrite `tests/snapshots/*.snap` from the current renderer;
//!   refused off Linux unless `MERMAIDRS_SNAPSHOTS_FORCE=1`
//!
//! The gate test is `#[ignore]`d, so a plain `cargo test` on another machine
//! reports it as ignored instead of passing it; CI runs it with `-- --ignored`.
//! Fixtures the strict validator rejects are recorded as the error followed by
//! the lenient (CLI-path) SVG, so their output stays guarded too.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const CORPUS_DIRS: [&str; 3] = [
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
];
const CONTEXT_CHARS: usize = 40;
const FORCE_VAR: &str = "MERMAIDRS_SNAPSHOTS_FORCE";
const SNAPSHOT_DIR: &str = "tests/snapshots";
const ENV_VAR: &str = "MERMAIDRS_SNAPSHOTS";
const LENIENT_MARKER: &str = "--- lenient render (strict validation failed) ---\n";

#[derive(Debug)]
enum Mode {
    Skip,
    Check,
    Update,
}

fn mode_from_env(value: Option<&str>) -> Mode {
    match value {
        None => Mode::Skip,
        Some("check") => Mode::Check,
        Some("update") => Mode::Update,
        Some(other) => panic!("{ENV_VAR} must be unset, `check` or `update`, got `{other}`"),
    }
}

fn snapshot_name(rel: &str) -> String {
    let stem = rel.strip_suffix(".mmd").unwrap_or(rel);
    format!("{}.snap", stem.replace(['/', '\\'], "__"))
}

fn render_snapshot(source: &str) -> String {
    match mermaidrs::render(source) {
        Ok(svg) => svg,
        Err(err) => {
            let lenient = match lenient_render(source) {
                Ok(svg) => svg,
                Err(lenient_err) => format!("LENIENT ERROR: {lenient_err:#}\n"),
            };
            format!("ERROR: {err:#}\n{LENIENT_MARKER}{lenient}")
        }
    }
}

/// `mermaidrs::render` without the strict validator: the same parse, init
/// directive merge, layout and SVG steps, through the lenient parser the CLI
/// uses. Keeps fixtures the validator rejects under the snapshot gate.
fn lenient_render(source: &str) -> anyhow::Result<String> {
    let parsed = mermaidrs::__internal::parse_mermaid(source)?;
    let options = mermaidrs::RenderOptions::default();
    let (theme, layout) = match parsed.init_config {
        Some(init) => {
            let config = mermaidrs::__internal::Config {
                theme: options.theme,
                layout: options.layout,
                render: mermaidrs::__internal::RenderConfig::default(),
            };
            let merged = mermaidrs::__internal::merge_init_config(config, init);
            (merged.theme, merged.layout)
        }
        None => (options.theme, options.layout),
    };
    let layout_result = mermaidrs::__internal::compute_layout(&parsed.graph, &theme, &layout);
    Ok(mermaidrs::__internal::render_svg(
        &layout_result,
        &theme,
        &layout,
    ))
}

/// Byte offset of the first difference between two strings, backed off to a
/// char boundary so it can be used to slice either one.
fn first_difference(a: &str, b: &str) -> usize {
    let mut offset = a
        .bytes()
        .zip(b.bytes())
        .position(|(x, y)| x != y)
        .unwrap_or_else(|| a.len().min(b.len()));
    while !a.is_char_boundary(offset) || !b.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Up to `CONTEXT_CHARS` characters on each side of `offset`, newlines escaped.
fn context(text: &str, offset: usize) -> String {
    let start = text[..offset]
        .char_indices()
        .rev()
        .take(CONTEXT_CHARS)
        .last()
        .map_or(offset, |(i, _)| i);
    let end = text[offset..]
        .char_indices()
        .nth(CONTEXT_CHARS)
        .map_or(text.len(), |(i, _)| offset + i);
    text[start..end].escape_debug().to_string()
}

/// Recording rewrites the reference snapshots, which only the Linux reference
/// runner may do: other platforms have different fonts.
fn may_record(os: &str, force: bool) -> bool {
    os == "linux" || force
}

fn compare(expected: &BTreeMap<String, String>, actual: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, current) in actual {
        match expected.get(name) {
            None => problems.push(format!("missing snapshot: {name}")),
            Some(recorded) if recorded != current => {
                let offset = first_difference(recorded, current);
                problems.push(format!(
                    "differs: {name} (first difference at byte {offset}: expected `{}`, actual `{}`)",
                    context(recorded, offset),
                    context(current, offset)
                ));
            }
            Some(_) => {}
        }
    }
    for name in expected.keys() {
        if !actual.contains_key(name) {
            problems.push(format!("orphan snapshot: {name}"));
        }
    }
    problems
}

fn collect_mmd(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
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

/// Every corpus fixture path, sorted.
fn corpus_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in CORPUS_DIRS {
        collect_mmd(&root.join(dir), &mut files);
    }
    files.sort();
    files
}

/// Repo-relative, `/`-separated path of a corpus file.
fn corpus_rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("corpus file under the manifest dir")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Snapshot names produced by more than one of `rel_paths`, sorted.
fn duplicate_snapshot_names(rel_paths: &[String]) -> Vec<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for rel in rel_paths {
        *counts.entry(snapshot_name(rel)).or_default() += 1;
    }
    counts
        .into_iter()
        .filter_map(|(name, count)| (count > 1).then_some(name))
        .collect()
}

fn render_corpus(root: &Path) -> BTreeMap<String, String> {
    corpus_files(root)
        .iter()
        .map(|path| {
            let rel = corpus_rel(root, path);
            let source =
                fs::read_to_string(path).unwrap_or_else(|err| panic!("reading {rel}: {err}"));
            (snapshot_name(&rel), render_snapshot(&source))
        })
        .collect()
}

fn load_snapshots(dir: &Path) -> BTreeMap<String, String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("snap"))
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("reading {}: {err}", path.display()));
            (name, content)
        })
        .collect()
}

#[test]
#[ignore = "reference runner only (ubuntu-24.04): MERMAIDRS_SNAPSHOTS=check cargo test --test snapshot_suite -- --ignored"]
fn fixture_svgs_match_reference_snapshots() {
    let mode = mode_from_env(std::env::var(ENV_VAR).ok().as_deref());
    assert!(
        !matches!(mode, Mode::Skip),
        "the snapshot gate was run without a mode: set {ENV_VAR}=check (or update) on the reference runner"
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let actual = render_corpus(root);
    assert!(
        !actual.is_empty(),
        "snapshot corpus is empty: no .mmd files under {CORPUS_DIRS:?}"
    );
    let snapshot_dir = root.join(SNAPSHOT_DIR);
    match mode {
        Mode::Update => {
            let os = std::env::consts::OS;
            let force = std::env::var(FORCE_VAR).as_deref() == Ok("1");
            assert!(
                may_record(os, force),
                "refusing to record snapshots on {os} (set {FORCE_VAR}=1 to override)"
            );
            fs::create_dir_all(&snapshot_dir).expect("creating tests/snapshots");
            for name in load_snapshots(&snapshot_dir).keys() {
                fs::remove_file(snapshot_dir.join(name)).expect("removing old snapshot");
            }
            for (name, content) in &actual {
                fs::write(snapshot_dir.join(name), content).expect("writing snapshot");
            }
            println!("recorded {} snapshots", actual.len());
        }
        Mode::Check => {
            let problems = compare(&load_snapshots(&snapshot_dir), &actual);
            assert!(
                problems.is_empty(),
                "{} snapshot problem(s):\n{}",
                problems.len(),
                problems.join("\n")
            );
        }
        Mode::Skip => unreachable!(),
    }
}

#[test]
fn snapshot_name_flattens_relative_path() {
    assert_eq!(
        snapshot_name("tests/fixtures/flowchart/basic.mmd"),
        "tests__fixtures__flowchart__basic.snap"
    );
    assert_eq!(
        snapshot_name("docs/comparison_sources/flowchart_basic.mmd"),
        "docs__comparison_sources__flowchart_basic.snap"
    );
}

#[test]
fn render_snapshot_keeps_lenient_svg_when_strict_validation_fails() {
    // The strict validator in `mermaidrs::render` rejects class annotations
    // that the lenient parser (used by the CLI) renders; the snapshot must
    // still guard that SVG.
    let source = "classDiagram\n  class Shape {\n    <<interface>>\n    +area() double\n  }\n";
    let snapshot = render_snapshot(source);
    assert!(snapshot.starts_with("ERROR: "), "{snapshot}");
    assert!(snapshot.contains(LENIENT_MARKER), "{snapshot}");
    assert!(snapshot.contains("<svg"), "{snapshot}");
}

#[test]
fn render_snapshot_records_errors_instead_of_panicking() {
    assert!(render_snapshot("this is not mermaid").starts_with("ERROR: "));
    assert!(render_snapshot("flowchart TD; A-->B").starts_with("<svg"));
}

#[test]
fn check_mode_reports_missing_and_orphan_snapshots() {
    let expected: BTreeMap<String, String> = BTreeMap::from([
        ("a.snap".into(), "x".into()),
        ("gone.snap".into(), "y".into()),
    ]);
    let actual: BTreeMap<String, String> = BTreeMap::from([
        ("a.snap".into(), "x2".into()),
        ("new.snap".into(), "z".into()),
    ]);
    let problems = compare(&expected, &actual);
    assert!(problems.contains(&"missing snapshot: new.snap".to_string()));
    assert!(problems.contains(&"orphan snapshot: gone.snap".to_string()));
    assert!(problems.iter().any(|p| p.starts_with("differs: a.snap")));
    assert_eq!(problems.len(), 3);
}

#[test]
fn differs_reports_first_difference_byte_offset_with_context() {
    let expected = BTreeMap::from([("a.snap".to_string(), "abcdefgX".to_string())]);
    let actual = BTreeMap::from([("a.snap".to_string(), "abcdefgY".to_string())]);
    let problems = compare(&expected, &actual);
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].starts_with("differs: a.snap (first difference at byte 7: "),
        "{}",
        problems[0]
    );
    assert!(
        problems[0].contains("expected `abcdefgX`"),
        "{}",
        problems[0]
    );
    assert!(problems[0].contains("actual `abcdefgY`"), "{}", problems[0]);
}

#[test]
fn duplicate_snapshot_names_reports_flattening_collisions() {
    let rels = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // `x__y/z.mmd` and `x/y__z.mmd` both flatten to `x__y__z.snap`.
    assert_eq!(
        duplicate_snapshot_names(&rels(&["x__y/z.mmd", "x/y__z.mmd", "other/ok.mmd"])),
        vec!["x__y__z.snap".to_string()]
    );
    assert!(duplicate_snapshot_names(&rels(&["a/b.mmd", "a/c.mmd"])).is_empty());
}

#[test]
fn snapshot_names_are_unique() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rels = corpus_files(root)
        .iter()
        .map(|path| corpus_rel(root, path))
        .collect::<Vec<_>>();
    assert!(!rels.is_empty(), "corpus is empty");
    assert_eq!(
        duplicate_snapshot_names(&rels),
        Vec::<String>::new(),
        "corpus files flatten to the same snapshot name"
    );
}

#[test]
fn recording_is_refused_off_linux_unless_forced() {
    assert!(may_record("linux", false));
    assert!(!may_record("macos", false));
    assert!(!may_record("windows", false));
    assert!(may_record("macos", true));
}

#[test]
fn unset_mode_skips_with_message() {
    assert!(matches!(mode_from_env(None), Mode::Skip));
    assert!(matches!(mode_from_env(Some("check")), Mode::Check));
    assert!(matches!(mode_from_env(Some("update")), Mode::Update));
}

#[test]
#[should_panic(expected = "MERMAIDRS_SNAPSHOTS")]
fn unknown_mode_panics() {
    mode_from_env(Some("chek"));
}
