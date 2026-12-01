//! Values from a diagram source, a directive or a config must never become
//! markup: whatever they hold, the SVG stays well-formed and gains no
//! attribute or element of the attacker's.

#[path = "config_golden/corpus.rs"]
#[allow(dead_code)]
mod corpus;

use maccha::__internal::config::load_config_from_str;
use maccha::{RenderOptions, render, render_with_options};
use serde_json::{Map, Value};
use std::path::Path;

/// Ends an attribute and tries to open a new one, then an element.
const HOSTILE: &str = "red\" onload=\"pwn\" data-pwn=\"1\"><script>pwn()</script><x y='&";

/// What is wrong with `svg`; empty when the hostile value stayed a value.
fn violations(svg: &str) -> Vec<String> {
    let doc = match roxmltree::Document::parse(svg) {
        Ok(doc) => doc,
        Err(error) => return vec![format!("not well-formed: {error}")],
    };
    let mut found = Vec::new();
    for node in doc.descendants().filter(roxmltree::Node::is_element) {
        let tag = node.tag_name().name();
        if tag == "script" || tag == "x" {
            found.push(format!("injected element <{tag}>"));
        }
        for attr in node.attributes() {
            if attr.name().starts_with("on") || attr.name() == "data-pwn" {
                found.push(format!("injected attribute {} on <{tag}>", attr.name()));
            }
        }
    }
    found
}

/// One source per diagram kind (the class-inventory sources).
fn sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/css/mermaid");
    let mut sources: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("mmd"))
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        // A source the strict pipeline refuses on its own has no SVG to
        // attack (`sequence2` uses the `->>+` shorthand it does not accept).
        .filter(|(_, source)| render(source).is_ok())
        .collect();
    sources.sort();
    assert!(sources.len() >= 27, "{} sources", sources.len());
    sources
}

/// A config (or directive) object with `HOSTILE` in every field that takes
/// a string, at every depth.
fn hostile_config() -> Value {
    let structs = corpus::parse_structs();
    let mut root = Map::new();
    let mut strings = 0;
    for path in corpus::field_paths(&structs) {
        if !path.field.ty.contains("String") {
            continue;
        }
        // `theme` picks a preset by name and `themeCSS` has its own check.
        if path.json_path == ["theme"] || path.json_path == ["themeCSS"] {
            continue;
        }
        let mut object = &mut root;
        let (leaf, parents) = path.json_path.split_last().unwrap();
        for key in parents {
            object = object
                .entry(key.clone())
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .unwrap();
        }
        let hostile = Value::String(HOSTILE.to_string());
        let value = if path.field.ty.contains("Vec<") {
            Value::Array(vec![hostile; 12])
        } else {
            hostile
        };
        object.insert(leaf.clone(), value);
        strings += 1;
    }
    assert!(strings >= 100, "only {strings} string fields found");
    Value::Object(root)
}

#[test]
fn hostile_directive_values_stay_values() {
    let directive = format!("%%{{init: {}}}%%\n", hostile_config());
    let mut failures = Vec::new();
    for (name, source) in sources() {
        match render(&format!("{directive}{source}")) {
            Ok(svg) => {
                for violation in violations(&svg) {
                    failures.push(format!("{name}: {violation}"));
                }
            }
            Err(error) => failures.push(format!("{name}: did not render: {error}")),
        }
    }
    failures.dedup();
    assert!(
        failures.is_empty(),
        "{} violations:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn hostile_config_values_stay_values() {
    let config = load_config_from_str(&hostile_config().to_string(), None).unwrap();
    let mut failures = Vec::new();
    for (name, source) in sources() {
        let mut options = RenderOptions::default();
        options.theme = config.theme.clone();
        options.layout = config.layout.clone();
        match render_with_options(&source, options) {
            Ok(svg) => {
                for violation in violations(&svg) {
                    failures.push(format!("{name}: {violation}"));
                }
            }
            Err(error) => failures.push(format!("{name}: did not render: {error}")),
        }
    }
    failures.dedup();
    assert!(
        failures.is_empty(),
        "{} violations:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn hostile_source_values_stay_values() {
    let h = HOSTILE;
    let cases = [
        format!("flowchart LR\nA-->B\nstyle A fill:{h}"),
        format!("flowchart LR\nA-->B\nstyle A stroke:{h}"),
        format!("flowchart LR\nA-->B\nstyle A color:{h}"),
        format!("flowchart LR\nA-->B\nstyle A stroke-dasharray:{h}"),
        format!("flowchart LR\nA-->B:::c\nclassDef c fill:{h},stroke:{h},color:{h}"),
        format!("flowchart LR\nA-->|t|B\nlinkStyle 0 stroke:{h}"),
        format!("flowchart LR\nA-->|t|B\nlinkStyle 0 color:{h}"),
        format!("flowchart LR\nA-->|t|B\nlinkStyle default stroke-dasharray:{h}"),
        format!("flowchart LR\nsubgraph S\nA\nend\nstyle S fill:{h},stroke:{h},color:{h}"),
        format!("flowchart LR\nA[\"{h}\"]-->|\"{h}\"|B\nsubgraph \"{h}\"\nC\nend"),
        format!("flowchart LR\nA-->B\nclick A \"{h}\" \"{h}\""),
        format!("flowchart LR\nA-->B\nclick A href \"javascript:{h}\""),
        format!("flowchart LR\nA:::{h} --> B\nclass B {h}"),
        format!("flowchart LR\nA e{h}@--> B"),
        format!("classDiagram\nclass A\nstyle A fill:{h},stroke:{h}"),
        format!("classDiagram\nclass A:::c\nclassDef c fill:{h}"),
        format!("stateDiagram-v2\n[*] --> A\nclassDef c fill:{h},color:{h}\nclass A c"),
        format!("erDiagram\nA ||--o{{ B : has\nstyle A fill:{h}"),
        format!("sequenceDiagram\nbox {h} Group\nparticipant A\nend\nA->>A: hi"),
        format!("sequenceDiagram\nA->>B: hi\nrect {h}\nB->>A: yo\nend"),
        format!("sequenceDiagram\nparticipant A as {h}\nA->>A: {h}\nNote over A: {h}"),
        format!("pie title {h}\n\"{h}\": 1\n\"b\": 2"),
        format!("gantt\ntitle {h}\nsection {h}\n{h} :a1, 2024-01-01, 2d"),
        format!("mindmap\n  root(({h}))\n    {h}"),
        format!("gitGraph\ncommit id: \"{h}\" tag: \"{h}\"\nbranch {h}\ncommit"),
        format!(
            "C4Context\nPerson(a, \"{h}\", \"{h}\")\nUpdateElementStyle(a, $bgColor=\"{h}\", $fontColor=\"{h}\", $borderColor=\"{h}\")"
        ),
        format!("architecture-beta\ngroup g({h})[{h}]\nservice s({h})[{h}] in g"),
        format!("journey\ntitle {h}\nsection {h}\n{h}: 3: {h}"),
        format!("timeline\ntitle {h}\nsection {h}\n{h} : {h}"),
        format!("quadrantChart\ntitle {h}\nx-axis {h} --> {h}\n{h}: [0.2, 0.3]"),
        format!("xychart-beta\ntitle \"{h}\"\nx-axis [\"{h}\", b]\nbar [1, 2]"),
        format!("radar-beta\ntitle {h}\naxis a[\"{h}\"], b\ncurve c[\"{h}\"]{{1,2}}"),
        format!("sankey\n{h}, B, 10"),
        format!("kanban\n  c[{h}]\n    t[{h}]"),
        format!("requirementDiagram\nrequirement r {{\nid: {h}\ntext: {h}\n}}"),
        format!("block-beta\na[\"{h}\"] --> b\nstyle a fill:{h}"),
        format!("treemap-beta\n\"{h}\"\n    \"{h}\": 1"),
        format!("packet\n0-3: \"{h}\""),
    ];
    let mut failures = Vec::new();
    let mut rendered = 0;
    for source in &cases {
        // A source the parser refuses has no SVG to attack.
        let Ok(svg) = render(source) else {
            continue;
        };
        rendered += 1;
        for violation in violations(&svg) {
            failures.push(format!(
                "{violation}\n    in: {:?}",
                &source[..source.len().min(60)]
            ));
        }
    }
    assert!(
        rendered >= 25,
        "only {rendered} of {} cases rendered",
        cases.len()
    );
    assert!(
        failures.is_empty(),
        "{} violations:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_checker_sees_an_injected_attribute() {
    assert!(violations("<svg><rect fill=\"red\"/></svg>").is_empty());
    assert!(!violations("<svg><rect fill=\"red\" onload=\"pwn\"/></svg>").is_empty());
    assert!(!violations("<svg><rect fill=\"red\"><script/></rect></svg>").is_empty());
    assert!(!violations("<svg><rect fill=\"red\" x=\"<\"/></svg>").is_empty());
}

/// Debug aid: `MACCHA_INJECTION_DUMP=<dir>` writes each hostile-directive SVG there.
#[test]
fn dump_hostile_directive_svgs_when_asked() {
    let Ok(dir) = std::env::var("MACCHA_INJECTION_DUMP") else {
        return;
    };
    let directive = format!("%%{{init: {}}}%%\n", hostile_config());
    for (name, source) in sources() {
        if let Ok(svg) = render(&format!("{directive}{source}")) {
            std::fs::write(Path::new(&dir).join(format!("{name}.svg")), svg).unwrap();
        }
    }
}
