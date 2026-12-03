//! Corpus generator for the init-directive merge golden harness.
//!
//! The per-key inputs are derived from the merge source itself
//! (`src/config/merge.rs`, or every file under `src/config/merge/` once it is
//! a directory). The scanner finds every key `merge_init_config` reads, with
//! its nesting and the way it reads the value, and panics on any read
//! pattern or string literal it cannot classify. Keys read through a
//! `serde_json::from_value::<T>` (the `pie` section) are expanded from `T`'s
//! definition in `src/config/file.rs`, via the config corpus parser.

use crate::corpus::{self, Field, StructDef};
use maccha::__internal::Config;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// How `merge_init_config` reads one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A JSON value whose children are read (`if let Some(x) = init.get(…)`
    /// or `.and_then(|x| x.get(…))`).
    Section,
    /// `.and_then(|v| v.as_object())`, children read from the map.
    ObjectSection,
    /// Deserialized as a `file.rs` struct with `serde_json::from_value`.
    SerdeSection(String),
    /// `.and_then(|v| v.as_str())`.
    Str,
    /// `.and_then(|v| v.as_f64())`.
    F64,
    /// `.and_then(|v| v.as_u64())`.
    U64,
    /// `.and_then(|v| v.as_bool())`.
    Bool,
    /// `.and_then(parse_aspect_ratio_json)`.
    AspectRatio,
    /// A `get_*(map, "key")` closure call, by closure name.
    Getter(String),
    /// A field of a [`Kind::SerdeSection`], by its `file.rs` type.
    Field(String),
}

impl Kind {
    pub fn is_container(&self) -> bool {
        matches!(
            self,
            Kind::Section | Kind::ObjectSection | Kind::SerdeSection(_)
        )
    }
}

/// One key read by `merge_init_config`.
#[derive(Debug, Clone)]
pub struct KeyRead {
    pub path: Vec<String>,
    pub kind: Kind,
    /// String literals matched against the value (`"dagre" => …`).
    pub arms: Vec<String>,
    /// The `file.rs` field, for [`Kind::Field`].
    pub field: Option<Field>,
}

impl KeyRead {
    pub fn dotted(&self) -> String {
        self.path.join(".")
    }
}

/// The getter closures the `c4` section defines.
const GETTERS: &[&str] = &[
    "get_f32",
    "get_usize",
    "get_bool",
    "get_string",
    "get_num_or_string_f32",
    "get_num_or_string_string",
];

/// The source files of the merge module, in a stable order.
pub fn merge_files() -> Vec<PathBuf> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/config");
    let single = config.join("merge.rs");
    let dir = config.join("merge");
    match (single.exists(), dir.exists()) {
        (true, false) => vec![single],
        (false, true) => {
            fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
                let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
                    .expect("read merge dir")
                    .map(|e| e.expect("dir entry").path())
                    .collect();
                entries.sort();
                for path in entries {
                    if path.is_dir() {
                        walk(&path, out);
                    } else if path.extension().is_some_and(|ext| ext == "rs") {
                        out.push(path);
                    }
                }
            }
            let mut out = Vec::new();
            walk(&dir, &mut out);
            out
        }
        other => panic!("merge_golden: expected exactly one of merge.rs / merge/, got {other:?}"),
    }
}

/// The merge source, without its unit tests, with comment lines dropped and
/// all whitespace removed, so rustfmt's line breaks do not matter.
fn compact_source() -> String {
    let mut out = String::new();
    for path in merge_files() {
        let text = std::fs::read_to_string(&path).expect("read merge source");
        // The unit tests at the end are not merge code.
        let code = text.split("#[cfg(test)]").next().expect("merge source");
        for raw in code.lines() {
            let line = raw.trim();
            if line.starts_with("//") {
                continue;
            }
            assert!(
                !line.contains("//"),
                "merge_golden: trailing comment or `//` in code, cannot classify: {line}"
            );
            out.extend(line.chars().filter(|c| !c.is_whitespace()));
        }
    }
    out
}

struct Literal {
    start: usize,
    end: usize,
    text: String,
}

fn literals(s: &str) -> Vec<Literal> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while bytes[i] != b'"' {
                assert!(bytes[i] != b'\\', "merge_golden: escaped string literal");
                i += 1;
            }
            out.push(Literal {
                start,
                end: i + 1,
                text: s[start + 1..i].to_string(),
            });
        } else {
            assert!(
                bytes[i] != b'\'',
                "merge_golden: char literal or lifetime in merge source"
            );
        }
        i += 1;
    }
    out
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn ident_before(s: &str, end: usize) -> &str {
    let bytes = s.as_bytes();
    let mut start = end;
    while start > 0 && is_ident(bytes[start - 1]) {
        start -= 1;
    }
    &s[start..end]
}

fn ident_after(s: &str, start: usize) -> &str {
    let bytes = s.as_bytes();
    let mut end = start;
    while end < bytes.len() && is_ident(bytes[end]) {
        end += 1;
    }
    &s[start..end]
}

/// `Some(VAR)=` ending at `pos`.
fn some_binding_before(s: &str, pos: usize) -> Option<&str> {
    let head = s[..pos].strip_suffix(")=")?;
    let var = ident_before(head, head.len());
    head[..head.len() - var.len()]
        .ends_with("Some(")
        .then_some(var)
}

/// `.and_then(|VAR|VAR.get(` starting at `pos`.
fn closure_binding_after(s: &str, pos: usize) -> Option<&str> {
    let rest = s[pos..].strip_prefix(".and_then(|")?;
    let var = ident_after(rest, 0);
    rest[var.len()..]
        .starts_with(&format!("|{var}.get("))
        .then_some(var)
}

struct Site {
    recv: String,
    lit: usize,
    kind: Kind,
    binds: Option<String>,
}

/// Every key the merge reads, in source order, deduplicated by path.
pub fn scan_reads(structs: &BTreeMap<String, StructDef>) -> Vec<KeyRead> {
    let s = compact_source();
    let lits = literals(&s);
    let lit_at: BTreeMap<usize, usize> =
        lits.iter().enumerate().map(|(i, l)| (l.start, i)).collect();
    let mut consumed = vec![false; lits.len()];
    let context = |pos: usize| {
        let lo = pos.saturating_sub(40);
        let hi = (pos + 60).min(s.len());
        s[lo..hi].to_string()
    };

    // `from_value::<TYPE>(VAR.clone())`: VAR is deserialized as TYPE.
    let mut serde_vars = BTreeMap::new();
    for (pos, _) in s.match_indices("from_value::<") {
        let rest = &s[pos + "from_value::<".len()..];
        let ty = ident_after(rest, 0);
        let var = rest[ty.len()..]
            .strip_prefix(">(")
            .map(|r| ident_after(r, 0))
            .filter(|var| rest[ty.len() + 2 + var.len()..].starts_with(".clone())"))
            .unwrap_or_else(|| panic!("merge_golden: unclassified from_value: {}", context(pos)));
        assert!(
            structs.contains_key(ty),
            "merge_golden: from_value target {ty} is not a file.rs struct"
        );
        serde_vars.insert(var.to_string(), ty.to_string());
    }

    // Every `.get(` read.
    let mut sites = Vec::new();
    for (pos, _) in s.match_indices(".get(") {
        let recv = ident_before(&s, pos).to_string();
        let arg = pos + ".get(".len();
        if s[arg..].starts_with("key)") && (recv == "map" || recv == "init") {
            // Inside a getter closure or the `section` reader: the key is
            // the function's argument.
            continue;
        }
        let Some(&lit) = lit_at.get(&arg) else {
            panic!("merge_golden: unclassified .get( read: {}", context(pos));
        };
        let after = lits[lit].end;
        assert!(
            s[after..].starts_with(')'),
            "merge_golden: unclassified .get( read: {}",
            context(pos)
        );
        let recv_start = pos - recv.len();
        // In `.and_then(|x|x.get("k"))` the read continues after the
        // closure's closing parenthesis.
        let in_closure = s[..recv_start].ends_with(&format!(".and_then(|{recv}|"));
        let rest = if in_closure {
            s[after + 1..].strip_prefix(')').unwrap_or_else(|| {
                panic!("merge_golden: unclassified closure read: {}", context(pos))
            })
        } else {
            &s[after + 1..]
        };
        let (kind, binds) = if rest.starts_with(".and_then(|v|v.as_str())") {
            (Kind::Str, None)
        } else if rest.starts_with(".and_then(|v|v.as_f64())") {
            (Kind::F64, None)
        } else if rest.starts_with(".and_then(|v|v.as_u64())") {
            (Kind::U64, None)
        } else if rest.starts_with(".and_then(|v|v.as_bool())") {
            (Kind::Bool, None)
        } else if rest.starts_with(".and_then(parse_aspect_ratio_json)") {
            (Kind::AspectRatio, None)
        } else if rest.starts_with(".and_then(|v|v.as_object())") {
            let var = some_binding_before(&s, recv_start)
                .unwrap_or_else(|| panic!("merge_golden: as_object() not bound: {}", context(pos)));
            (Kind::ObjectSection, Some(var.to_string()))
        } else if let Some(var) = closure_binding_after(&s, after + 1) {
            (Kind::Section, Some(var.to_string()))
        } else if let Some(var) = some_binding_before(&s, recv_start)
            && (rest.starts_with('{') || rest.starts_with("&&"))
        {
            let kind = match serde_vars.get(var) {
                Some(ty) => Kind::SerdeSection(ty.clone()),
                None => Kind::Section,
            };
            (kind, Some(var.to_string()))
        } else {
            panic!("merge_golden: unclassified .get( read: {}", context(pos));
        };
        consumed[lit] = true;
        sites.push(Site {
            recv,
            lit,
            kind,
            binds,
        });
    }

    // Resolve receivers to key paths (`init` is the root).
    let mut bindings: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let path_of = |bindings: &BTreeMap<String, Vec<String>>, recv: &str| {
        if recv == "init" {
            Some(Vec::new())
        } else {
            bindings.get(recv).cloned()
        }
    };
    loop {
        let mut progress = false;
        for site in &sites {
            let (Some(var), Some(mut path)) = (&site.binds, path_of(&bindings, &site.recv)) else {
                continue;
            };
            path.push(lits[site.lit].text.clone());
            match bindings.get(var) {
                Some(existing) => assert_eq!(
                    existing, &path,
                    "merge_golden: {var} is bound to two different sections"
                ),
                None => {
                    bindings.insert(var.clone(), path);
                    progress = true;
                }
            }
        }
        if !progress {
            break;
        }
    }

    let mut reads: Vec<(usize, KeyRead)> = Vec::new();
    for site in &sites {
        let mut path = path_of(&bindings, &site.recv).unwrap_or_else(|| {
            panic!(
                "merge_golden: receiver {} is not bound to an init section",
                site.recv
            )
        });
        path.push(lits[site.lit].text.clone());
        reads.push((
            lits[site.lit].start,
            KeyRead {
                path,
                kind: site.kind.clone(),
                arms: Vec::new(),
                field: None,
            },
        ));
    }

    // `section::<TYPE>(&init,"key")`: the `key` section is read as TYPE. When
    // it is bound (`Some(mutVAR)=section::<…>`), each `VAR.field=None;` drops
    // that field from what the directive can set.
    let mut excluded: Vec<Vec<String>> = Vec::new();
    for (pos, _) in s.match_indices("section::<") {
        let rest = &s[pos + "section::<".len()..];
        let ty = ident_after(rest, 0);
        let lit_pos = pos + "section::<".len() + ty.len() + ">(&init,".len();
        let lit = lit_at
            .get(&lit_pos)
            .copied()
            .filter(|&lit| {
                rest[ty.len()..].starts_with(">(&init,") && s[lits[lit].end..].starts_with(')')
            })
            .unwrap_or_else(|| panic!("merge_golden: unclassified section read: {}", context(pos)));
        assert!(
            structs.contains_key(ty),
            "merge_golden: section type {ty} is not a file.rs struct"
        );
        consumed[lit] = true;
        let key = lits[lit].text.clone();
        reads.push((
            lits[lit].start,
            KeyRead {
                path: vec![key.clone()],
                kind: Kind::SerdeSection(ty.to_string()),
                arms: Vec::new(),
                field: None,
            },
        ));
        let Some(binding) = some_binding_before(&s, pos) else {
            continue;
        };
        // Whitespace is gone, so `mut flowchart` reads `mutflowchart`.
        let var = binding.strip_prefix("mut").unwrap_or(binding);
        for (at, _) in s.match_indices(&format!("{var}.")) {
            if at > 0 && (is_ident(s.as_bytes()[at - 1]) || s.as_bytes()[at - 1] == b'.') {
                continue;
            }
            let field = ident_after(&s, at + var.len() + 1);
            if !s[at + var.len() + 1 + field.len()..].starts_with("=None;") {
                continue;
            }
            let json_key = structs[ty]
                .fields
                .iter()
                .find(|f| f.rust_name == field)
                .unwrap_or_else(|| panic!("merge_golden: {ty} has no field {field}"))
                .json_key
                .clone();
            excluded.push(vec![key.clone(), json_key]);
        }
    }

    // Getter closures: every definition must be a known getter, and every
    // call `get_x(VAR,"key")` is a read.
    for (pos, _) in s.match_indices("=|map:") {
        // Whitespace is gone, so `let get_x` reads `letget_x`.
        let name = ident_before(&s, pos)
            .strip_prefix("let")
            .unwrap_or_else(|| {
                panic!(
                    "merge_golden: getter closure not bound by let: {}",
                    context(pos)
                )
            });
        assert!(
            GETTERS.contains(&name),
            "merge_golden: unknown getter closure {name}"
        );
    }
    for getter in GETTERS {
        let call = format!("{getter}(");
        for (pos, _) in s.match_indices(&call) {
            if pos > 0 && is_ident(s.as_bytes()[pos - 1]) {
                continue;
            }
            let rest = &s[pos + call.len()..];
            let var = ident_after(rest, 0);
            let lit_pos = pos + call.len() + var.len() + 1;
            let Some(&lit) = lit_at.get(&lit_pos) else {
                panic!("merge_golden: unclassified getter call: {}", context(pos));
            };
            assert!(
                rest[var.len()..].starts_with(',') && s[lits[lit].end..].starts_with(')'),
                "merge_golden: unclassified getter call: {}",
                context(pos)
            );
            let mut path = path_of(&bindings, var).unwrap_or_else(|| {
                panic!("merge_golden: getter receiver {var} is not bound to an init section")
            });
            path.push(lits[lit].text.clone());
            consumed[lit] = true;
            reads.push((
                lits[lit].start,
                KeyRead {
                    path,
                    kind: Kind::Getter(getter.to_string()),
                    arms: Vec::new(),
                    field: None,
                },
            ));
        }
    }
    reads.sort_by_key(|(pos, _)| *pos);

    // Match arms `"x"=>`: attach to the nearest preceding string read.
    for (i, lit) in lits.iter().enumerate() {
        if consumed[i] || !s[lit.end..].starts_with("=>") {
            continue;
        }
        let owner = reads
            .iter_mut()
            .rev()
            .find(|(pos, _)| *pos < lit.start)
            .unwrap_or_else(|| panic!("merge_golden: match arm with no read: {}", lit.text));
        assert_eq!(
            owner.1.kind,
            Kind::Str,
            "merge_golden: match arm {:?} follows a non-string read",
            lit.text
        );
        owner.1.arms.push(lit.text.clone());
        consumed[i] = true;
    }
    let unclassified: Vec<String> = lits
        .iter()
        .zip(&consumed)
        .filter(|(_, used)| !**used)
        .map(|(lit, _)| format!("{:?} at {}", lit.text, context(lit.start)))
        .collect();
    assert!(
        unclassified.is_empty(),
        "merge_golden: string literals the scanner cannot classify: {unclassified:#?}"
    );

    // Deduplicate by path (a key may be read twice the same way).
    let mut out: Vec<KeyRead> = Vec::new();
    for (_, read) in reads {
        if let Some(existing) = out.iter_mut().find(|r| r.path == read.path) {
            assert_eq!(
                existing.kind,
                read.kind,
                "merge_golden: {} is read in two different ways",
                read.dotted()
            );
            existing.arms.extend(read.arms);
            continue;
        }
        let serde_ty = match &read.kind {
            Kind::SerdeSection(ty) => Some(ty.clone()),
            _ => None,
        };
        let path = read.path.clone();
        out.push(read);
        if let Some(ty) = serde_ty {
            expand_serde(structs, &ty, &path, &mut out);
        }
    }
    out.retain(|read| !excluded.iter().any(|ex| read.path.starts_with(ex)));
    out
}

fn expand_serde(
    structs: &BTreeMap<String, StructDef>,
    ty: &str,
    prefix: &[String],
    out: &mut Vec<KeyRead>,
) {
    for field in &structs[ty].fields {
        for key in std::iter::once(&field.json_key).chain(&field.aliases) {
            let mut path = prefix.to_vec();
            path.push(key.clone());
            let nested = structs.contains_key(&field.ty);
            out.push(KeyRead {
                path: path.clone(),
                kind: if nested {
                    Kind::SerdeSection(field.ty.clone())
                } else {
                    Kind::Field(field.ty.clone())
                },
                arms: Vec::new(),
                field: Some(field.clone()),
            });
            if nested {
                expand_serde(structs, &field.ty, &path, out);
            }
        }
    }
}

fn labelled(forms: Vec<(&str, Value)>) -> Vec<(String, Value)> {
    forms
        .into_iter()
        .map(|(label, value)| (label.to_string(), value))
        .collect()
}

/// Labelled values for one key: always `valid1`, `valid2`, `wrongtype` (or
/// the container's wrong shapes) and `null`, plus kind-specific extras.
pub fn forms(structs: &BTreeMap<String, StructDef>, read: &KeyRead) -> Vec<(String, Value)> {
    let key = read.path.last().expect("non-empty path").as_str();
    let dotted = read.dotted();
    let mut out = match &read.kind {
        _ if read.kind.is_container() => labelled(vec![
            ("emptyobject", json!({})),
            ("unknownchild", json!({"unknownGoldenKey": 1})),
            ("number", json!(5)),
            ("array", json!([])),
            ("string", json!("x")),
        ]),
        Kind::Str if !read.arms.is_empty() => {
            assert!(read.arms.len() >= 3, "{dotted}: expected at least 3 arms");
            let mut v = labelled(vec![
                ("valid1", json!(read.arms[1])),
                ("valid2", json!(read.arms[2])),
            ]);
            for arm in &read.arms {
                v.push((format!("arm_{arm}"), json!(arm)));
            }
            v.push(("upper".to_string(), json!(read.arms[1].to_uppercase())));
            v.push(("unknownvariant".to_string(), json!("bogus")));
            v.push(("wrongtype".to_string(), json!(1)));
            v
        }
        Kind::Str => match dotted.as_str() {
            "theme" => {
                let mut v = labelled(vec![("valid1", json!("dark")), ("valid2", json!("forest"))]);
                for name in ["default", "base", "mermaid", "neutral", "modern"] {
                    v.push((format!("name_{name}"), json!(name)));
                }
                v.extend(labelled(vec![
                    ("padded", json!(" Neutral ")),
                    ("unknown", json!(corpus::UNKNOWN_THEME)),
                    ("wrongtype", json!(42)),
                ]));
                v
            }
            "timeline.defaultDirection" => labelled(vec![
                ("valid1", json!("td")),
                ("valid2", json!("LR")),
                ("mixedcase", json!("bT")),
                ("wrongtype", json!(42)),
            ]),
            "mindmap.layoutAlgorithm" => labelled(vec![
                ("valid1", json!("tidy-tree")),
                ("valid2", json!("cose-bilkent")),
                ("empty", json!("")),
                ("wrongtype", json!(42)),
            ]),
            _ => labelled(vec![
                ("valid1", json!("#1a2b3c")),
                ("valid2", json!("Golden Value 2")),
                ("empty", json!("")),
                ("wrongtype", json!(42)),
            ]),
        },
        Kind::F64 => labelled(vec![
            ("valid1", json!(12.5)),
            ("valid2", json!(40)),
            ("negative", json!(-3.25)),
            ("string", json!("12.5")),
            ("px", json!("13px")),
            ("wrongtype", json!(true)),
        ]),
        Kind::U64 => labelled(vec![
            ("valid1", json!(7)),
            ("valid2", json!(0)),
            ("fraction", json!(2.5)),
            ("negative", json!(-1)),
            ("string", json!("7")),
            ("wrongtype", json!(true)),
        ]),
        Kind::Bool => labelled(vec![
            ("valid1", json!(true)),
            ("valid2", json!(false)),
            ("string", json!("true")),
            ("wrongtype", json!(1)),
        ]),
        Kind::AspectRatio => labelled(vec![
            ("valid1", json!(1.5)),
            ("valid2", json!("16:9")),
            ("string", json!("1.5")),
            ("zero", json!(0)),
            ("negative", json!(-2)),
            ("text", json!("bogus")),
            ("wrongtype", json!(true)),
        ]),
        Kind::Getter(name) => match name.as_str() {
            "get_f32" | "get_num_or_string_f32" => labelled(vec![
                ("valid1", json!(12.5)),
                ("valid2", json!(40)),
                ("padded", json!(" 9 ")),
                ("px", json!("13px")),
                ("negative", json!(-3.25)),
                ("wrongtype", json!(true)),
            ]),
            "get_usize" => labelled(vec![
                ("valid1", json!(7)),
                ("valid2", json!(0)),
                ("padded", json!(" 3 ")),
                ("fraction", json!(2.5)),
                ("negative", json!(-1)),
                ("wrongtype", json!(true)),
            ]),
            "get_bool" => labelled(vec![
                ("valid1", json!(true)),
                ("valid2", json!(false)),
                ("string", json!("true")),
                ("wrongtype", json!(1)),
            ]),
            "get_string" => labelled(vec![
                ("valid1", json!("#1a2b3c")),
                ("valid2", json!("Golden Value 2")),
                ("empty", json!("")),
                ("wrongtype", json!(42)),
            ]),
            "get_num_or_string_string" => labelled(vec![
                ("valid1", json!("bold")),
                ("valid2", json!(700)),
                ("fraction", json!(12.5)),
                ("padded", json!(" 600 ")),
                ("wrongtype", json!(true)),
            ]),
            other => panic!("merge_golden: no value forms for getter {other}"),
        },
        Kind::Field(_) => {
            let field = read.field.as_ref().expect("serde field");
            let mut v = labelled(corpus::forms(structs, field, key));
            v.retain(|(label, _)| label != "null");
            v
        }
        _ => unreachable!(),
    };
    out.push(("null".to_string(), Value::Null));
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

/// The directories whose `%%{init}%%` directives are part of the corpus.
pub const FIXTURE_DIRS: &[&str] = &[
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
    "tests/i18n/fixtures",
];

/// Every `init_config` `maccha::__internal::parse_mermaid` extracts from a fixture,
/// as `(relative path, init)`, plus the number of files scanned.
pub fn fixture_directives() -> (Vec<(String, Value)>, usize) {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()))
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in FIXTURE_DIRS {
        walk(&root.join(dir), &mut files);
    }
    let mut out = Vec::new();
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let rel = path
            .strip_prefix(root)
            .expect("under the manifest dir")
            .to_string_lossy()
            .into_owned();
        let has_directive = text.lines().any(|line| {
            line.trim()
                .strip_prefix("%%{")
                .is_some_and(|rest| rest.trim_start().starts_with("init"))
        });
        match maccha::__internal::parse_mermaid(&text) {
            Ok(parsed) => match parsed.init_config {
                Some(init) => out.push((rel, init)),
                None => assert!(
                    !has_directive,
                    "merge_golden: {rel} has an init directive but no init_config"
                ),
            },
            Err(err) => assert!(
                !has_directive,
                "merge_golden: {rel} has an init directive but does not parse: {err}"
            ),
        }
    }
    (out, files.len())
}

/// One merge input: a base config and an init value.
pub struct Input {
    pub name: String,
    pub base: usize,
    pub init: Value,
    /// For a generated leaf-key input, the key's dotted path.
    pub key: Option<String>,
}

/// How to build one base config: a theme preset, a config file, or neither
/// (the default config).
#[derive(Debug, Clone)]
pub struct BaseRecipe {
    pub label: String,
    pub theme: Option<String>,
    pub file: Option<String>,
}

/// The recipes of the base configs.
pub fn base_recipes(structs: &BTreeMap<String, StructDef>) -> Vec<BaseRecipe> {
    let mut out = vec![BaseRecipe {
        label: "config-default".to_string(),
        theme: None,
        file: None,
    }];
    for name in ["default", "modern", "dark", "forest", "neutral"] {
        out.push(BaseRecipe {
            label: format!("theme-{name}"),
            theme: Some(name.to_string()),
            file: None,
        });
    }
    let paths = corpus::field_paths(structs);
    out.push(BaseRecipe {
        label: "all-valid1".to_string(),
        theme: None,
        file: Some(corpus::all_fields(&paths, structs, "valid1")),
    });
    out
}

/// Build the base configs from their recipes, as `(label, config)`.
pub fn bases_from(recipes: &[BaseRecipe]) -> Vec<(String, Config)> {
    let scratch = std::env::temp_dir().join(format!("maccha-merge-golden-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("create scratch dir");
    let mut out = Vec::new();
    for recipe in recipes {
        let config = match (&recipe.theme, &recipe.file) {
            (None, None) => Config::default(),
            (theme, file) => {
                let path = file.as_ref().map(|text| {
                    let path = scratch.join(format!("{}.json", recipe.label));
                    std::fs::write(&path, text).expect("write base file");
                    path
                });
                maccha::__internal::config::load_config_with_theme(
                    path.as_deref(),
                    theme.as_deref(),
                )
                .unwrap_or_else(|err| panic!("load base {}: {err:#}", recipe.label))
            }
        };
        out.push((recipe.label.clone(), config));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    out
}

/// The init values, as `(name, init, leaf key)`.
pub fn inits(
    structs: &BTreeMap<String, StructDef>,
    reads: &[KeyRead],
) -> Vec<(String, Value, Option<String>)> {
    let mut out = Vec::new();

    // Fixture directives, exactly as the parser extracts them.
    for (rel, init) in fixture_directives().0 {
        out.push((format!("fixture__{}", safe(&rel)), init, None));
    }

    // Generated, one key per input.
    for read in reads {
        let dotted = read.dotted();
        let leaf = (!read.kind.is_container()).then(|| dotted.clone());
        for (label, value) in forms(structs, read) {
            out.push((
                format!("key__{}__{label}", safe(&dotted)),
                nest(&read.path, value),
                leaf.clone(),
            ));
        }
    }

    // Combinations.
    let combos: Vec<(&str, Value)> = vec![
        (
            "theme_plus_vars",
            json!({"theme": "dark", "themeVariables": {"primaryColor": "#ff0000", "background": "#000000", "fontSize": 20}}),
        ),
        (
            "unknown_theme_plus_vars",
            json!({"theme": corpus::UNKNOWN_THEME, "themeVariables": {"lineColor": "#123456", "background": "#fafafa"}}),
        ),
        (
            "theme_plus_border",
            json!({"theme": "forest", "themeVariables": {"primaryBorderColor": "#030303"}}),
        ),
        (
            "border_and_tag_border",
            json!({"themeVariables": {"primaryBorderColor": "#010101", "tagLabelBorder": "#020202"}}),
        ),
        (
            "border_with_nonstring_tag_border",
            json!({"themeVariables": {"primaryBorderColor": "#040404", "tagLabelBorder": 42}}),
        ),
        (
            "nonstring_border_with_tag_border",
            json!({"themeVariables": {"primaryBorderColor": 42, "tagLabelBorder": "#050505"}}),
        ),
        (
            "border_null_with_tag_border_null",
            json!({"themeVariables": {"primaryBorderColor": null, "tagLabelBorder": null}}),
        ),
        (
            "gitgraph_step_and_spacing",
            json!({"gitGraph": {"commitStep": 33, "commitSpacing": 70}}),
        ),
        (
            "gitgraph_spacing_and_offset",
            json!({"gitGraph": {"commitSpacing": 70, "layoutOffset": 15}}),
        ),
        (
            "gitgraph_spacing_below_offset",
            json!({"gitGraph": {"commitSpacing": 5, "layoutOffset": 15}}),
        ),
        (
            "gitgraph_spacing_fraction_offset",
            json!({"gitGraph": {"commitSpacing": 70.7, "layoutOffset": 0.3}}),
        ),
        (
            "gitgraph_bad_step_and_spacing",
            json!({"gitGraph": {"commitStep": "33", "commitSpacing": 70}}),
        ),
        (
            "gitgraph_null_step_and_spacing",
            json!({"gitGraph": {"commitStep": null, "commitSpacing": 70, "layoutOffset": 4}}),
        ),
        (
            "gitgraph_step_offset_spacing",
            json!({"gitGraph": {"commitStep": 12, "layoutOffset": 6, "commitSpacing": 90}}),
        ),
        (
            "sections_wrong_shapes",
            json!({"themeVariables": 5, "flowchart": [], "gitGraph": "x", "c4": [], "mindmap": 1, "timeline": 5, "pie": 5}),
        ),
        (
            "pie_partly_invalid",
            json!({"pie": {"height": 300, "margin": "x"}}),
        ),
        (
            "pie_valid_pair",
            json!({"pie": {"height": 300, "textPosition": 0.5}}),
        ),
        (
            "c4_string_numbers",
            json!({"c4": {"width": "250", "c4ShapeInRow": "3", "personFontWeight": 700, "wrap": true}}),
        ),
        (
            "mindmap_extra_keys",
            json!({"mindmap": {"layoutAlgorithm": "tidy-tree", "padding": 30}}),
        ),
        (
            "flowchart_engine_and_spacing",
            json!({"flowchart": {"engine": "AUTO", "nodeSpacing": 21, "rankSpacing": 33}}),
        ),
    ];
    for (name, value) in combos {
        out.push((format!("combo__{name}"), value, None));
    }
    for form in ["valid1", "valid2"] {
        let mut root = Map::new();
        for read in reads.iter().filter(|r| !r.kind.is_container()) {
            let value = forms(structs, read)
                .into_iter()
                .find(|(label, _)| label == form)
                .expect("form exists")
                .1;
            insert_path(&mut root, &read.path, value);
        }
        out.push((format!("combo__all_keys_{form}"), Value::Object(root), None));
    }

    // Degenerate inits.
    for (name, value) in [
        ("empty_object", json!({})),
        (
            "unknown_key",
            json!({"unknownGoldenKey": {"theme": "dark"}}),
        ),
        ("array", json!([])),
        ("null", Value::Null),
        ("number", json!(42)),
        ("string", json!("x")),
    ] {
        out.push((format!("degenerate__{name}"), value, None));
    }
    out
}

/// The no-init reference for every base: the `{}` init.
pub const NO_INIT: &str = "degenerate__empty_object";

/// The whole corpus: every init on every base.
pub fn build() -> (Vec<BaseRecipe>, Vec<Input>, Vec<KeyRead>) {
    let structs = corpus::parse_structs();
    let reads = scan_reads(&structs);
    let recipes = base_recipes(&structs);
    let inits = inits(&structs, &reads);
    let mut inputs = Vec::new();
    for (index, recipe) in recipes.iter().enumerate() {
        for (name, init, key) in &inits {
            inputs.push(Input {
                name: format!("{}__{name}", recipe.label),
                base: index,
                init: init.clone(),
                key: key.clone(),
            });
        }
    }
    let mut seen = BTreeSet::new();
    for input in &inputs {
        assert!(
            seen.insert(input.name.to_ascii_lowercase()),
            "merge_golden: duplicate input name {}",
            input.name
        );
    }
    (recipes, inputs, reads)
}

/// The key list and its differences from the config-file field paths, for
/// the report.
pub fn key_report(reads: &[KeyRead]) -> String {
    let structs = corpus::parse_structs();
    let file_paths: BTreeSet<String> = corpus::field_paths(&structs)
        .iter()
        .flat_map(|p| {
            let mut all = vec![p.json_path.join(".")];
            for alias in &p.field.aliases {
                let mut path = p.json_path.clone();
                *path.last_mut().unwrap() = alias.clone();
                all.push(path.join("."));
            }
            all
        })
        .collect();
    let merge_paths: BTreeSet<String> = reads.iter().map(KeyRead::dotted).collect();
    let mut out = format!("merge keys: {}\n\n", reads.len());
    for read in reads {
        let forms = forms(&structs, read).len();
        out.push_str(&format!(
            "{:<55} {:<32} {forms} forms{}\n",
            read.dotted(),
            format!("{:?}", read.kind),
            if read.arms.is_empty() {
                String::new()
            } else {
                format!(" arms {:?}", read.arms)
            }
        ));
    }
    let only_merge: Vec<&String> = merge_paths.difference(&file_paths).collect();
    let only_file: Vec<&String> = file_paths.difference(&merge_paths).collect();
    out.push_str(&format!(
        "\nread by merge, not a ConfigFile path ({}):\n",
        only_merge.len()
    ));
    for path in only_merge {
        out.push_str(&format!("  {path}\n"));
    }
    out.push_str(&format!(
        "\nConfigFile path, not read by merge ({}):\n",
        only_file.len()
    ));
    for path in only_file {
        out.push_str(&format!("  {path}\n"));
    }
    out
}
