//! Golden behaviour harness for `maccha::__internal::config::load_config_with_theme`.
//!
//! Record the base behaviour, then check a refactor against it:
//!
//! ```text
//! MACCHA_CONFIG_GOLDEN=record cargo test --locked --test config_golden -- --ignored
//! MACCHA_CONFIG_GOLDEN=check  cargo test --locked --test config_golden -- --ignored
//! ```
//!
//! Each input's `{:#?}` result (the `Config`, or the error chain's `Display`
//! texts) goes to `target/m25/config-golden/<input>.txt`. The recorded files
//! are not committed. The corpus is built by `config_golden/corpus.rs`.
//!
//! The corpus is derived from `file.rs`, which a refactor may change, so
//! `record` also saves the inputs (`target/m25/config-golden-inputs.json`)
//! and `check` replays exactly those.

#[path = "config_golden/corpus.rs"]
mod corpus;

use corpus::{FileSpec, Input};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const ENV: &str = "MACCHA_CONFIG_GOLDEN";

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("target/m25/config-golden")
}

fn scratch_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("maccha-config-golden-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn inputs_file() -> PathBuf {
    golden_dir().with_file_name("config-golden-inputs.json")
}

/// Save the recorded corpus, so `check` replays exactly these inputs.
fn save_inputs(inputs: &[Input]) {
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|input| {
            let file = match &input.file {
                FileSpec::NoFile => json!(null),
                FileSpec::Text(text) => json!({"text": text}),
                FileSpec::Missing => json!("missing"),
            };
            json!({"name": input.name, "file": file, "cli_theme": input.cli_theme})
        })
        .collect();
    let text = serde_json::to_string(&inputs).expect("serialize inputs");
    std::fs::write(inputs_file(), text).expect("write inputs file");
}

/// The corpus saved by the last `record`.
fn load_inputs() -> Vec<Input> {
    let path = inputs_file();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}; record first", path.display()));
    let saved: Vec<Value> = serde_json::from_str(&text).expect("parse inputs file");
    saved
        .iter()
        .map(|input| {
            let file = match &input["file"] {
                Value::Null => FileSpec::NoFile,
                Value::String(missing) if missing == "missing" => FileSpec::Missing,
                spec => FileSpec::Text(spec["text"].as_str().expect("file text").to_string()),
            };
            Input {
                name: input["name"].as_str().expect("name").to_string(),
                file,
                cli_theme: input["cli_theme"].as_str().map(str::to_string),
            }
        })
        .collect()
}

/// Run one input through the loader and render the outcome.
fn evaluate(input: &Input, scratch: &Path) -> String {
    let path = match &input.file {
        FileSpec::NoFile => None,
        FileSpec::Text(text) => {
            let path = scratch.join(format!("{}.json", input.name));
            std::fs::write(&path, text).expect("write input file");
            Some(path)
        }
        FileSpec::Missing => Some(scratch.join("does-not-exist.json")),
    };
    let result = maccha::__internal::config::load_config_with_theme(
        path.as_deref(),
        input.cli_theme.as_deref(),
    )
    .map_err(|err| err.chain().map(|e| e.to_string()).collect::<Vec<_>>());
    let mut out = format!("{result:#?}");
    out.push('\n');
    out
}

/// The `MACCHA_CONFIG_GOLDEN` mode. These tests only run with
/// `--ignored`, so an unset or unknown value is a mistake, not a skip.
fn mode() -> String {
    match std::env::var(ENV) {
        Ok(mode) if mode == "record" || mode == "check" => mode,
        Ok(other) => panic!("{ENV}={other:?} is not a mode; use record or check"),
        Err(_) => panic!("set {ENV}=record or {ENV}=check"),
    }
}

/// Every generated key must change the result for at least one of its
/// forms, compared with the `{}` file: a key that never changes anything is
/// probably spelled wrong.
fn assert_every_key_has_effect(outputs: &[(String, String)]) {
    let reference = &outputs
        .iter()
        .find(|(name, _)| name == "real__empty_object")
        .expect("real__empty_object input")
        .1;
    let mut groups: std::collections::BTreeMap<String, bool> = Default::default();
    for (name, output) in outputs {
        let Some(rest) = name
            .strip_prefix("key__")
            .or_else(|| name.strip_prefix("alias__"))
        else {
            continue;
        };
        let (key, _label) = rest.rsplit_once("__").expect("key__<path>__<form>");
        let group = format!("{}{key}", &name[..name.len() - rest.len()]);
        *groups.entry(group).or_default() |= output != reference;
    }
    let inert: Vec<&String> = groups
        .iter()
        .filter(|(_, changed)| !**changed)
        .map(|(group, _)| group)
        .collect();
    assert!(
        inert.is_empty(),
        "keys whose every form matches the `{{}}` output ({}): {inert:#?}",
        inert.len()
    );
}

#[test]
#[ignore = "run with MACCHA_CONFIG_GOLDEN=record"]
fn config_golden_record() {
    if mode() != "record" {
        eprintln!("skipping: {ENV}=check");
        return;
    }
    let (inputs, coverage) = corpus::build();
    let dir = golden_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clear golden dir");
    }
    std::fs::create_dir_all(&dir).expect("create golden dir");
    let scratch = scratch_dir();
    let mut outputs = Vec::new();
    for input in &inputs {
        let output = evaluate(input, &scratch);
        std::fs::write(dir.join(format!("{}.txt", input.name)), &output)
            .expect("write golden file");
        outputs.push((input.name.clone(), output));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert_every_key_has_effect(&outputs);
    save_inputs(&inputs);

    let mut table = format!(
        "inputs: {}\nfield paths: {}\n\n",
        inputs.len(),
        coverage.len()
    );
    for (path, count) in &coverage {
        table.push_str(&format!("{count:>3}  {path}\n"));
    }
    std::fs::write(
        dir.parent().unwrap().join("config-golden-coverage.txt"),
        table,
    )
    .expect("write coverage table");
    eprintln!("recorded {} inputs into {}", inputs.len(), dir.display());
}

#[test]
#[ignore = "run with MACCHA_CONFIG_GOLDEN=check"]
fn config_refactor_matches_golden() {
    if mode() != "check" {
        eprintln!("skipping: {ENV}=record");
        return;
    }
    let inputs = load_inputs();
    let dir = golden_dir();
    let actual_dir = dir.with_file_name("config-golden-actual");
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
    let scratch = scratch_dir();
    let mut expected_names = BTreeSet::new();
    let mut mismatches = Vec::new();
    let mut missing = Vec::new();
    let mut outputs = Vec::new();
    for input in &inputs {
        let file = format!("{}.txt", input.name);
        expected_names.insert(file.clone());
        let actual = evaluate(input, &scratch);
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
        outputs.push((input.name.clone(), actual));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert_every_key_has_effect(&outputs);
    let extra: Vec<&String> = recorded.difference(&expected_names).collect();
    assert!(
        mismatches.is_empty() && missing.is_empty() && extra.is_empty(),
        "config golden check failed\nmismatching ({}): {mismatches:#?}\nmissing ({}): {missing:#?}\nextra ({}): {extra:#?}",
        mismatches.len(),
        missing.len(),
        extra.len()
    );
    eprintln!(
        "config golden: {} inputs, all byte-identical to {}",
        inputs.len(),
        dir.display()
    );
}

/// Always-on guard: the generator must reach every `ConfigFile` struct and
/// give every field at least the four required forms.
#[test]
fn corpus_covers_every_config_file_field() {
    let structs = corpus::parse_structs();
    let paths = corpus::field_paths(&structs);
    let (_, coverage) = corpus::build();
    assert_eq!(
        structs["ConfigFile"].fields.len(),
        13,
        "ConfigFile field count changed; check the generator"
    );
    let reached: BTreeSet<&str> = std::iter::once("ConfigFile")
        .chain(paths.iter().map(|p| p.field.ty.as_str()))
        .collect();
    for name in structs.keys() {
        assert!(
            reached.contains(name.as_str()),
            "struct {name} is not reachable from ConfigFile"
        );
    }
    let declared: usize = structs.values().map(|s| s.fields.len()).sum();
    assert_eq!(declared, paths.len(), "every declared field has one path");
    for (path, count) in &coverage {
        assert!(*count >= 4, "{path} has only {count} inputs");
    }
}
