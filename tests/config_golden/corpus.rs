//! Corpus generator for the config-loading golden harness.
//!
//! The per-key inputs are derived from `src/config/file.rs` itself: the
//! generator parses every `ConfigFile` struct definition (honouring
//! `rename_all = "camelCase"`, `rename` and `alias`), walks the nesting from
//! `ConfigFile` down, and emits one input per key and value form. Adding a
//! field to `file.rs` therefore adds inputs automatically, and an unknown
//! field type or serde attribute makes the generator panic instead of
//! silently skipping the field.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

const FILE_RS: &str = include_str!("../../src/config/file.rs");

/// Every theme name `Theme::from_name` accepts, plus spellings that exercise
/// its trim/lower-casing.
/// Each entry is `(input-name label, theme name)`.
pub const THEME_NAMES: &[(&str, &str)] = &[
    ("default", "default"),
    ("base", "base"),
    ("mermaid", "mermaid"),
    ("dark", "dark"),
    ("forest", "forest"),
    ("neutral", "neutral"),
    ("modern", "modern"),
    ("dark_padded_upper", " DARK "),
    ("forest_capitalised", "Forest"),
];

/// A theme name `Theme::from_name` rejects.
pub const UNKNOWN_THEME: &str = "no-such-theme";

/// Every JSON file tracked under `tests/`, `docs/` and `benches/`
/// (`git ls-files '*.json'` at the harness commit).
pub const REAL_JSON_FILES: &[&str] = &[
    "benches/baselines/m0-arm64-Darwin.json",
    "benches/baselines/m0-dense-arm64-Darwin.json",
    "docs/benchmarks/breakdown.vl.json",
    "docs/benchmarks/comparison.vl.json",
    "docs/benchmarks/library.vl.json",
    "docs/comparison_manifest.json",
    "docs/diagrams/mermaid-theme.json",
    "tests/fixtures/modern-config.json",
    "tests/hard_gate_baseline.json",
    "tests/quality_baseline.json",
];

/// What the loader is given as its `path` argument.
pub enum FileSpec {
    /// `path = None`.
    NoFile,
    /// A temp file holding this text.
    Text(String),
    /// A path that does not exist.
    Missing,
}

pub struct Input {
    pub name: String,
    pub file: FileSpec,
    pub cli_theme: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub rust_name: String,
    pub json_key: String,
    pub aliases: Vec<String>,
    /// The type inside `Option<…>`.
    pub ty: String,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Field>,
}

/// A reachable `ConfigFile` field: its Rust path (for the coverage table),
/// its JSON key path, and its definition.
#[derive(Debug, Clone)]
pub struct FieldPath {
    pub rust_path: String,
    pub json_path: Vec<String>,
    pub field: Field,
}

fn camel_case(snake: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for ch in snake.chars() {
        if ch == '_' {
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn quoted(attr: &str, key: &str) -> Option<String> {
    let start = attr.find(&format!("{key} = \""))? + key.len() + 4;
    let end = start + attr[start..].find('"')?;
    Some(attr[start..end].to_string())
}

/// Parse every `pub(super) struct` in `src/config/file.rs`.
pub fn parse_structs() -> BTreeMap<String, StructDef> {
    let body = FILE_RS
        .split("#[cfg(test)]")
        .next()
        .expect("file.rs has content");
    let mut structs = BTreeMap::new();
    let mut current: Option<(StructDef, bool)> = None;
    let mut pending_camel = false;
    let mut pending_rename: Option<String> = None;
    let mut pending_aliases: Vec<String> = Vec::new();
    for raw in body.lines() {
        let line = raw.trim();
        if line.starts_with("#[serde(") {
            if line == "#[serde(rename_all = \"camelCase\")]" {
                pending_camel = true;
            } else if line == "#[serde(untagged)]" {
                // Only on the `NumberOrString` enum.
            } else if let Some(alias) = quoted(line, "alias") {
                pending_aliases.push(alias);
            } else if let Some(rename) = quoted(line, "rename") {
                pending_rename = Some(rename);
            } else {
                panic!("config_golden: unsupported serde attribute in file.rs: {line}");
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("pub(super) struct ") {
            // A `rename`/`alias` pending here belonged to the item, not a field.
            pending_rename = None;
            pending_aliases.clear();
            if rest.ends_with(';') {
                // A tuple struct wraps one value (`EngineName`): no fields.
                pending_camel = false;
                continue;
            }
            let name = rest.trim_end_matches('{').trim().to_string();
            current = Some((
                StructDef {
                    name,
                    fields: Vec::new(),
                },
                pending_camel,
            ));
            pending_camel = false;
            continue;
        }
        let item = line
            .strip_prefix("pub(super) ")
            .or_else(|| line.strip_prefix("pub(crate) "))
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        assert!(
            !item.starts_with("struct "),
            "config_golden: struct with unsupported visibility in file.rs: {line}"
        );
        if item.starts_with("enum ") || item.starts_with("impl ") || item.starts_with("impl<") {
            pending_camel = false;
            pending_rename = None;
            pending_aliases.clear();
            continue;
        }
        if let Some((def, camel)) = current.as_mut() {
            if line == "}" {
                let (def, _) = current.take().expect("current struct");
                structs.insert(def.name.clone(), def);
                continue;
            }
            let Some(rest) = line.strip_prefix("pub(super) ") else {
                assert!(
                    line.is_empty() || line.starts_with("//"),
                    "config_golden: unexpected line in struct {}: {line}",
                    def.name
                );
                continue;
            };
            let (rust_name, ty) = rest
                .trim_end_matches(',')
                .split_once(": ")
                .unwrap_or_else(|| panic!("config_golden: cannot parse field line: {line}"));
            let inner = ty
                .strip_prefix("Option<")
                .and_then(|t| t.strip_suffix('>'))
                .unwrap_or_else(|| panic!("config_golden: field is not Option<…>: {line}"));
            let json_key = pending_rename.take().unwrap_or_else(|| {
                if *camel {
                    camel_case(rust_name)
                } else {
                    rust_name.to_string()
                }
            });
            def.fields.push(Field {
                rust_name: rust_name.to_string(),
                json_key,
                aliases: std::mem::take(&mut pending_aliases),
                ty: inner.to_string(),
            });
        }
    }
    assert!(current.is_none(), "config_golden: unterminated struct");
    structs
}

/// Every field reachable from `ConfigFile`, depth first in declaration order.
pub fn field_paths(structs: &BTreeMap<String, StructDef>) -> Vec<FieldPath> {
    fn walk(
        structs: &BTreeMap<String, StructDef>,
        def: &StructDef,
        rust_prefix: &str,
        json_prefix: &[String],
        out: &mut Vec<FieldPath>,
    ) {
        for field in &def.fields {
            let rust_path = format!("{rust_prefix}.{}", field.rust_name);
            let mut json_path = json_prefix.to_vec();
            json_path.push(field.json_key.clone());
            out.push(FieldPath {
                rust_path: rust_path.clone(),
                json_path: json_path.clone(),
                field: field.clone(),
            });
            if let Some(child) = structs.get(&field.ty) {
                walk(structs, child, &rust_path, &json_path, out);
            }
        }
    }
    let root = structs.get("ConfigFile").expect("ConfigFile struct");
    let mut out = Vec::new();
    walk(structs, root, "ConfigFile", &[], &mut out);
    out
}

/// Labelled JSON values for one field: always `valid1`, `valid2`,
/// `wrongtype` and `null`, plus type-specific extras.
pub fn forms(
    structs: &BTreeMap<String, StructDef>,
    field: &Field,
    json_key: &str,
) -> Vec<(&'static str, Value)> {
    let mut out: Vec<(&'static str, Value)> = match field.ty.as_str() {
        "String" => match json_key {
            "theme" => vec![
                ("valid1", json!("dark")),
                ("valid2", json!("forest")),
                ("unknown", json!(UNKNOWN_THEME)),
                ("wrongtype", json!(42)),
            ],
            "defaultDirection" => vec![
                ("valid1", json!("td")),
                ("valid2", json!("LR")),
                ("wrongtype", json!(42)),
            ],
            "layoutAlgorithm" => vec![
                ("valid1", json!("tidy-tree")),
                ("valid2", json!("cose-bilkent")),
                ("wrongtype", json!(42)),
            ],
            _ => vec![
                ("valid1", json!("#1a2b3c")),
                ("valid2", json!("Golden Value 2")),
                ("empty", json!("")),
                ("wrongtype", json!(42)),
            ],
        },
        "f32" => vec![
            ("valid1", json!(12.5)),
            ("valid2", json!(40)),
            ("negative", json!(-3.25)),
            ("wrongtype", json!("12.5")),
        ],
        "usize" => vec![
            ("valid1", json!(7)),
            ("valid2", json!(0)),
            ("fraction", json!(2.5)),
            ("negative", json!(-1)),
            ("wrongtype", json!("7")),
        ],
        "bool" => vec![
            ("valid1", json!(true)),
            ("valid2", json!(false)),
            ("wrongtype", json!("true")),
        ],
        "NumberOrString" => {
            let mut v = vec![
                ("valid1", json!(18)),
                ("valid2", json!("21.5")),
                ("padded", json!(" 9 ")),
                ("text", json!("bold")),
                ("wrongtype", json!(true)),
            ];
            if json_key == "preferredAspectRatio" {
                v.push(("zero", json!(0)));
                v.push(("negative", json!(-2)));
                v.push(("ratio", json!("16:9")));
            }
            v
        }
        "EngineName" => vec![
            ("valid1", json!("dagre")),
            ("valid2", json!("auto")),
            ("current", json!("current")),
            ("mixedcase", json!("Dagre")),
            ("upper", json!("AUTO")),
            ("badvariant", json!("bogus")),
            ("wrongtype", json!(1)),
        ],
        "NumberOrString<usize>" => vec![
            ("valid1", json!(7)),
            ("valid2", json!("3")),
            ("padded", json!(" 2 ")),
            ("fraction", json!(2.5)),
            ("negative", json!(-1)),
            ("text", json!("many")),
            ("wrongtype", json!(true)),
        ],
        "PieRenderMode" => vec![
            ("valid1", json!("Chart")),
            ("valid2", json!("Error")),
            ("badvariant", json!("chart")),
            ("wrongtype", json!(1)),
        ],
        "TreemapRenderMode" => vec![
            ("valid1", json!("error")),
            ("valid2", json!("flowchart")),
            ("badvariant", json!("Error")),
            ("wrongtype", json!(1)),
        ],
        "Vec<String>" => vec![
            ("valid1", json!(["#111111", "#222222"])),
            ("valid2", json!([])),
            ("badelement", json!([1])),
            ("wrongtype", json!("#111111")),
        ],
        "Vec<FlowchartAutoSpacingBucket>" => vec![
            ("valid1", json!([{"minNodes": 10, "scale": 0.8}])),
            (
                "valid2",
                json!([{"minNodes": 0, "scale": 1.0}, {"minNodes": 50, "scale": 0.5}]),
            ),
            ("missingfield", json!([{"minNodes": 1}])),
            ("wrongtype", json!({"minNodes": 1, "scale": 1.0})),
        ],
        other if structs.contains_key(other) => vec![
            ("valid1", json!({})),
            ("valid2", json!({"unknownGoldenKey": 1})),
            ("wrongtype", json!(5)),
            ("array", json!([])),
        ],
        other => panic!("config_golden: no value forms for field type {other}"),
    };
    out.push(("null", Value::Null));
    out
}

fn nest(path: &[String], value: Value) -> Value {
    path.iter().rev().fold(value, |inner, key| {
        let mut map = Map::new();
        map.insert(key.clone(), inner);
        Value::Object(map)
    })
}

fn insert_path(target: &mut Map<String, Value>, path: &[String], value: Value) {
    let (last, parents) = path.split_last().expect("non-empty path");
    let mut cursor = target;
    for key in parents {
        cursor = cursor
            .entry(key.clone())
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .expect("parent is an object");
    }
    cursor.insert(last.clone(), value);
}

fn safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn text_input(name: String, json_text: String, cli: Option<&str>) -> Input {
    Input {
        name,
        file: FileSpec::Text(json_text),
        cli_theme: cli.map(str::to_string),
    }
}

/// One file setting every leaf field to its `form` value.
pub fn all_fields(
    paths: &[FieldPath],
    structs: &BTreeMap<String, StructDef>,
    form: &str,
) -> String {
    let mut root = Map::new();
    for path in paths {
        if structs.contains_key(&path.field.ty) {
            continue;
        }
        let value = forms(structs, &path.field, path.json_path.last().unwrap())
            .into_iter()
            .find(|(label, _)| *label == form)
            .expect("form exists")
            .1;
        insert_path(&mut root, &path.json_path, value);
    }
    Value::Object(root).to_string()
}

/// The whole corpus, in a stable order with unique (case-insensitively)
/// names. The second value maps each field's Rust path to the number of
/// inputs that set it on its own.
pub fn build() -> (Vec<Input>, Vec<(String, usize)>) {
    let structs = parse_structs();
    let paths = field_paths(&structs);
    let mut inputs = Vec::new();

    // Theme names, no file and with an empty file.
    inputs.push(Input {
        name: "cli__none__nofile".to_string(),
        file: FileSpec::NoFile,
        cli_theme: None,
    });
    for (label, name) in THEME_NAMES
        .iter()
        .copied()
        .chain([("unknown", UNKNOWN_THEME)])
    {
        inputs.push(Input {
            name: format!("cli__{label}__nofile"),
            file: FileSpec::NoFile,
            cli_theme: Some(name.to_string()),
        });
        inputs.push(text_input(
            format!("cli__{label}__emptyobject"),
            "{}".to_string(),
            Some(name),
        ));
    }

    // Real configs.
    let root = env!("CARGO_MANIFEST_DIR");
    for rel in REAL_JSON_FILES {
        let text = std::fs::read_to_string(format!("{root}/{rel}"))
            .unwrap_or_else(|err| panic!("config_golden: cannot read {rel}: {err}"));
        inputs.push(text_input(format!("real__{}", safe(rel)), text, None));
    }
    inputs.push(text_input(
        "real__empty_object".to_string(),
        "{}".to_string(),
        None,
    ));

    // Generated, one key per input.
    let mut coverage = Vec::new();
    for path in &paths {
        let mut count = 0;
        let key = path.json_path.last().unwrap();
        let dotted = path.json_path.join(".");
        for (label, value) in forms(&structs, &path.field, key) {
            inputs.push(text_input(
                format!("key__{}__{label}", safe(&dotted)),
                nest(&path.json_path, value).to_string(),
                None,
            ));
            count += 1;
        }
        for alias in &path.field.aliases {
            let mut alias_path = path.json_path.clone();
            *alias_path.last_mut().unwrap() = alias.clone();
            for (label, value) in forms(&structs, &path.field, key) {
                if label == "valid1" || label == "null" {
                    inputs.push(text_input(
                        format!("alias__{}__{label}", safe(&alias_path.join("."))),
                        nest(&alias_path, value).to_string(),
                        None,
                    ));
                    count += 1;
                }
            }
            // Alias and canonical key together: serde reports a duplicate.
            let valid = |form: &str| {
                forms(&structs, &path.field, key)
                    .into_iter()
                    .find(|(label, _)| *label == form)
                    .expect("form exists")
                    .1
            };
            let mut both = Map::new();
            insert_path(&mut both, &path.json_path, valid("valid1"));
            insert_path(&mut both, &alias_path, valid("valid2"));
            inputs.push(text_input(
                format!("alias__{}__duplicate", safe(&alias_path.join("."))),
                Value::Object(both).to_string(),
                None,
            ));
            count += 1;
        }
        coverage.push((path.rust_path.clone(), count));
    }

    // Combinations.
    let combos: Vec<(&str, Value, Option<&str>)> = vec![
        (
            "theme_plus_vars",
            json!({"theme": "dark", "themeVariables": {"primaryColor": "#ff0000", "background": "#000000", "fontSize": 20}}),
            None,
        ),
        (
            "cli_dark_file_forest",
            json!({"theme": "forest"}),
            Some("dark"),
        ),
        (
            "cli_neutral_file_forest_vars",
            json!({"theme": "forest", "themeVariables": {"lineColor": "#123456", "background": "#fafafa"}}),
            Some("neutral"),
        ),
        (
            "cli_modern_file_unknown_theme",
            json!({"theme": UNKNOWN_THEME}),
            Some("modern"),
        ),
        (
            "cli_unknown_file_valid",
            json!({"theme": "dark"}),
            Some(UNKNOWN_THEME),
        ),
        (
            "border_and_tag_border",
            json!({"themeVariables": {"primaryBorderColor": "#010101", "tagLabelBorder": "#020202"}}),
            None,
        ),
        (
            "border_with_dark_theme",
            json!({"theme": "dark", "themeVariables": {"primaryBorderColor": "#030303"}}),
            None,
        ),
        (
            "gitgraph_step_and_spacing",
            json!({"gitGraph": {"commitStep": 33, "commitSpacing": 70}}),
            None,
        ),
        (
            "gitgraph_spacing_and_offset",
            json!({"gitGraph": {"commitSpacing": 70, "layoutOffset": 15}}),
            None,
        ),
        (
            "gitgraph_spacing_below_offset",
            json!({"gitGraph": {"commitSpacing": 5, "layoutOffset": 15}}),
            None,
        ),
        (
            "aspect_and_fast_text",
            json!({"preferredAspectRatio": "1.5", "fastTextMetrics": true}),
            None,
        ),
        (
            "flowchart_nested_all",
            json!({"flowchart": {"nodeSpacing": 21, "autoSpacing": {"enabled": false, "buckets": []}, "routing": {"gridCell": 9}, "objective": {"enabled": true}}}),
            None,
        ),
        (
            "unknown_top_level_keys",
            json!({"curve": "basis", "flowchart": {"curve": "linear"}}),
            None,
        ),
        (
            "theme_vars_bad_late_field",
            json!({"themeVariables": {"primaryColor": "#ff0000", "pieOpacity": [1]}}),
            None,
        ),
    ];
    for (name, value, cli) in combos {
        inputs.push(text_input(format!("combo__{name}"), value.to_string(), cli));
    }
    let all1 = all_fields(&paths, &structs, "valid1");
    let all2 = all_fields(&paths, &structs, "valid2");
    inputs.push(text_input(
        "combo__all_fields_valid1".to_string(),
        all1.clone(),
        None,
    ));
    inputs.push(text_input(
        "combo__all_fields_valid2".to_string(),
        all2,
        None,
    ));
    inputs.push(text_input(
        "combo__all_fields_valid1_cli_forest".to_string(),
        all1,
        Some("forest"),
    ));

    // Invalid JSON and a missing file.
    for (name, text) in [
        ("malformed", "{ \"theme\": \"dark\", "),
        ("array", "[]"),
        ("empty_text", ""),
        ("null", "null"),
        ("number", "42"),
    ] {
        inputs.push(text_input(
            format!("invalid__{name}"),
            text.to_string(),
            None,
        ));
    }
    inputs.push(Input {
        name: "invalid__missing_file".to_string(),
        file: FileSpec::Missing,
        cli_theme: None,
    });

    let mut seen = BTreeSet::new();
    for input in &inputs {
        assert!(
            seen.insert(input.name.to_ascii_lowercase()),
            "config_golden: duplicate input name {}",
            input.name
        );
    }
    (inputs, coverage)
}
