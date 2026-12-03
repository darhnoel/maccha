//! Golden behaviour harness for `maccha::__internal::merge_init_config`.
//!
//! Record the base behaviour, then check a refactor against it:
//!
//! ```text
//! MACCHA_MERGE_GOLDEN=record cargo test --locked --test merge_golden -- --ignored
//! MACCHA_MERGE_GOLDEN=check  cargo test --locked --test merge_golden -- --ignored
//! ```
//!
//! Each input is a (base `Config`, init JSON) pair; its merged `{:#?}` goes to
//! `target/m25/merge-golden/<base>__<init>.txt`. The recorded files are not
//! committed. The corpus is built by `config_golden/merge_corpus.rs`, which
//! reuses the config corpus parser in `config_golden/corpus.rs`.
//!
//! The corpus is derived from the source under test, so `record` also saves
//! the inputs (`target/m25/merge-golden-inputs.json`) and `check` replays
//! exactly those: a refactor of the merge code or of `file.rs` cannot change
//! what it is checked against.

#[allow(dead_code)]
#[path = "config_golden/corpus.rs"]
mod corpus;
#[path = "config_golden/merge_corpus.rs"]
mod merge_corpus;

use maccha::__internal::Config;
use merge_corpus::{BaseRecipe, Input, NO_INIT};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const ENV: &str = "MACCHA_MERGE_GOLDEN";

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("target/m25/merge-golden")
}

fn inputs_file() -> PathBuf {
    golden_dir().with_file_name("merge-golden-inputs.json")
}

/// Save the recorded corpus, so `check` replays exactly these inputs.
fn save_inputs(recipes: &[BaseRecipe], inputs: &[Input]) {
    let recipes: Vec<Value> = recipes
        .iter()
        .map(|r| json!({"label": r.label, "theme": r.theme, "file": r.file}))
        .collect();
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|i| json!({"name": i.name, "base": i.base, "init": i.init, "key": i.key}))
        .collect();
    let text = serde_json::to_string(&json!({"bases": recipes, "inputs": inputs}))
        .expect("serialize inputs");
    std::fs::write(inputs_file(), text).expect("write inputs file");
}

/// The corpus saved by the last `record`.
fn load_inputs() -> (Vec<BaseRecipe>, Vec<Input>) {
    let path = inputs_file();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}; record first", path.display()));
    let saved: Value = serde_json::from_str(&text).expect("parse inputs file");
    let text_of = |v: &Value| v.as_str().map(str::to_string);
    let recipes = saved["bases"]
        .as_array()
        .expect("bases")
        .iter()
        .map(|r| BaseRecipe {
            label: text_of(&r["label"]).expect("label"),
            theme: text_of(&r["theme"]),
            file: text_of(&r["file"]),
        })
        .collect();
    let inputs = saved["inputs"]
        .as_array()
        .expect("inputs")
        .iter()
        .map(|i| Input {
            name: text_of(&i["name"]).expect("name"),
            base: i["base"].as_u64().expect("base") as usize,
            init: i["init"].clone(),
            key: text_of(&i["key"]),
        })
        .collect();
    (recipes, inputs)
}

fn evaluate(input: &Input, bases: &[(String, Config)]) -> String {
    let merged =
        maccha::__internal::merge_init_config(bases[input.base].1.clone(), input.init.clone());
    let mut out = format!("{merged:#?}");
    out.push('\n');
    out
}

/// The `MACCHA_MERGE_GOLDEN` mode. These tests only run with `--ignored`,
/// so an unset or unknown value is a mistake, not a skip.
fn mode() -> String {
    match std::env::var(ENV) {
        Ok(mode) if mode == "record" || mode == "check" => mode,
        Ok(other) => panic!("{ENV}={other:?} is not a mode; use record or check"),
        Err(_) => panic!("set {ENV}=record or {ENV}=check"),
    }
}

/// Every generated leaf key must change the merged config, on every base,
/// for at least one of its forms, compared with that base's `{}` init: a key
/// that never changes anything is probably spelled wrong.
fn assert_every_key_has_effect(inputs: &[Input], outputs: &[String], bases: &[(String, Config)]) {
    let mut reference: BTreeMap<usize, &String> = BTreeMap::new();
    for (input, output) in inputs.iter().zip(outputs) {
        if input.name == format!("{}__{NO_INIT}", bases[input.base].0) {
            reference.insert(input.base, output);
        }
    }
    let mut groups: BTreeMap<(usize, &str), bool> = BTreeMap::new();
    for (input, output) in inputs.iter().zip(outputs) {
        if let Some(key) = &input.key {
            *groups.entry((input.base, key.as_str())).or_default() |=
                output != reference[&input.base];
        }
    }
    let inert: Vec<String> = groups
        .iter()
        .filter(|(_, changed)| !**changed)
        .map(|((base, key), _)| format!("{} {key}", bases[*base].0))
        .collect();
    assert!(
        inert.is_empty(),
        "keys whose every form matches the base's `{{}}` output ({}): {inert:#?}",
        inert.len()
    );
}

#[test]
#[ignore = "run with MACCHA_MERGE_GOLDEN=record"]
fn merge_golden_record() {
    if mode() != "record" {
        eprintln!("skipping: {ENV}=check");
        return;
    }
    let (recipes, inputs, reads) = merge_corpus::build();
    let bases = merge_corpus::bases_from(&recipes);
    let dir = golden_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clear golden dir");
    }
    std::fs::create_dir_all(&dir).expect("create golden dir");
    let mut outputs = Vec::new();
    for input in &inputs {
        let output = evaluate(input, &bases);
        std::fs::write(dir.join(format!("{}.txt", input.name)), &output)
            .expect("write golden file");
        outputs.push(output);
    }
    assert_every_key_has_effect(&inputs, &outputs, &bases);
    save_inputs(&recipes, &inputs);
    let (fixtures, scanned) = merge_corpus::fixture_directives();
    let mut report = format!(
        "inputs: {} ({} bases x {} inits)\nfixture files scanned: {scanned}, with init_config: {}\n",
        inputs.len(),
        bases.len(),
        inputs.len() / bases.len(),
        fixtures.len()
    );
    for (rel, init) in &fixtures {
        report.push_str(&format!("  {rel}: {init}\n"));
    }
    report.push('\n');
    report.push_str(&merge_corpus::key_report(&reads));
    std::fs::write(dir.parent().unwrap().join("merge-golden-keys.txt"), report)
        .expect("write key report");
    eprintln!("recorded {} inputs into {}", inputs.len(), dir.display());
}

#[test]
#[ignore = "run with MACCHA_MERGE_GOLDEN=check"]
fn merge_refactor_matches_golden() {
    if mode() != "check" {
        eprintln!("skipping: {ENV}=record");
        return;
    }
    let (recipes, inputs) = load_inputs();
    let bases = merge_corpus::bases_from(&recipes);
    let dir = golden_dir();
    let actual_dir = dir.with_file_name("merge-golden-actual");
    let _ = std::fs::remove_dir_all(&actual_dir);
    let recorded: BTreeSet<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()))
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let mut expected_names = BTreeSet::new();
    let mut mismatches = Vec::new();
    let mut missing = Vec::new();
    let mut outputs = Vec::new();
    for input in &inputs {
        let file = format!("{}.txt", input.name);
        expected_names.insert(file.clone());
        let actual = evaluate(input, &bases);
        match std::fs::read_to_string(dir.join(&file)) {
            Ok(golden) if golden == actual => {}
            Ok(_) => {
                // Keep what changed beside the recording, to diff against it.
                std::fs::create_dir_all(&actual_dir).expect("create actual dir");
                std::fs::write(actual_dir.join(&file), &actual).expect("write actual file");
                mismatches.push(input.name.clone());
            }
            Err(_) => missing.push(input.name.clone()),
        }
        outputs.push(actual);
    }
    assert_every_key_has_effect(&inputs, &outputs, &bases);
    let extra: Vec<&String> = recorded.difference(&expected_names).collect();
    assert!(
        mismatches.is_empty() && missing.is_empty() && extra.is_empty(),
        "merge golden check failed\nmismatching ({}): {mismatches:#?}\nmissing ({}): {missing:#?}\nextra ({}): {extra:#?}",
        mismatches.len(),
        missing.len(),
        extra.len()
    );
    eprintln!(
        "merge golden: {} inputs, all byte-identical to {}",
        inputs.len(),
        dir.display()
    );
}

/// Always-on guard: the scanner classifies every read in the merge source,
/// every leaf key gets the required forms, and the fixture directives parse.
#[test]
fn merge_corpus_covers_every_read_key() {
    let structs = corpus::parse_structs();
    let reads = merge_corpus::scan_reads(&structs);
    let tops: BTreeSet<&str> = reads.iter().map(|r| r.path[0].as_str()).collect();
    assert_eq!(
        tops,
        BTreeSet::from([
            "theme",
            "themeCSS",
            "themeVariables",
            "preferredAspectRatio",
            "pie",
            "flowchart",
            "timeline",
            "gitGraph",
            "c4",
            "mindmap",
        ]),
        "top-level init sections changed; check the scanner"
    );
    for read in &reads {
        let labels: BTreeSet<String> = merge_corpus::forms(&structs, read)
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        let required: &[&str] = if read.kind.is_container() {
            &["emptyobject", "number", "array", "null"]
        } else {
            &["valid1", "valid2", "wrongtype", "null"]
        };
        for label in required {
            assert!(
                labels.contains(*label),
                "{} has no {label} form",
                read.dotted()
            );
        }
    }
    let (fixtures, scanned) = merge_corpus::fixture_directives();
    assert!(
        scanned > 0 && !fixtures.is_empty(),
        "no fixture directives found"
    );
}
