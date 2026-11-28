//! Reference SVG snapshot gate.
//!
//! Every fixture in the corpus is rendered with `mermaidrs::render` and compared
//! byte-for-byte with `tests/snapshots/<flattened path>.snap`. Rendering depends on
//! the installed fonts, so the gate is only enforced on the reference runner
//! (GitHub Actions `ubuntu-24.04`), selected with `MERMAIDRS_SNAPSHOTS`:
//!
//! * unset    – skip (local development on other machines)
//! * `check`  – compare and fail on any missing, orphan or differing snapshot
//! * `update` – rewrite `tests/snapshots/*.snap` from the current renderer

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const CORPUS_DIRS: [&str; 3] = [
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
];
const SNAPSHOT_DIR: &str = "tests/snapshots";
const ENV_VAR: &str = "MERMAIDRS_SNAPSHOTS";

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
        Err(err) => format!("ERROR: {err:#}\n"),
    }
}

fn compare(expected: &BTreeMap<String, String>, actual: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, current) in actual {
        match expected.get(name) {
            None => problems.push(format!("missing snapshot: {name}")),
            Some(recorded) if recorded != current => {
                let line = recorded
                    .lines()
                    .zip(current.lines())
                    .position(|(a, b)| a != b)
                    .unwrap_or_else(|| recorded.lines().count().min(current.lines().count()))
                    + 1;
                problems.push(format!("differs: {name} (first difference at line {line})"));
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

fn render_corpus(root: &Path) -> BTreeMap<String, String> {
    let mut files = Vec::new();
    for dir in CORPUS_DIRS {
        collect_mmd(&root.join(dir), &mut files);
    }
    files.sort();
    files
        .iter()
        .map(|path| {
            let rel = path
                .strip_prefix(root)
                .expect("corpus file under the manifest dir")
                .to_string_lossy()
                .replace('\\', "/");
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
fn fixture_svgs_match_reference_snapshots() {
    let mode = mode_from_env(std::env::var(ENV_VAR).ok().as_deref());
    if matches!(mode, Mode::Skip) {
        println!(
            "snapshot gate skipped: set {ENV_VAR}=check on the reference runner (ubuntu-24.04)"
        );
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let actual = render_corpus(root);
    assert!(
        !actual.is_empty(),
        "snapshot corpus is empty: no .mmd files under {CORPUS_DIRS:?}"
    );
    let snapshot_dir = root.join(SNAPSHOT_DIR);
    match mode {
        Mode::Update => {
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
