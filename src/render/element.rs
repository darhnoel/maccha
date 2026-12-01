//! The element wrapper: a `<g>` that gives a drawn element a stable
//! Mermaid-derived identity in the SVG.
//!
//! The wrapper is written as
//!
//! ```text
//! <g id="mmdr-<kind>-<escaped>" data-mmdr-id="<raw>" data-mmdr-kind="<kind>"
//!    [data-mmdr-source=".."] [data-mmdr-target=".."] [data-mmdr-parent=".."]
//!    [data-index=".."] [class=".."]>...</g>
//! ```
//!
//! (on one line, attributes separated by single spaces). `class` carries the
//! mermaid.js class names of the group (`node default`, `cluster`), so CSS
//! written for mermaid.js finds it; see `docs/css.md`. A wrapper only
//! surrounds existing markup: stripping it (`scripts/element_groups.py`)
//! must give back the SVG from before the wrapper existed.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// What a wrapped element is; the `data-mmdr-kind` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ElementKind {
    Node,
    Edge,
    EdgeLabel,
    Cluster,
    Label,
    Decoration,
}

impl ElementKind {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            ElementKind::Node => "node",
            ElementKind::Edge => "edge",
            ElementKind::EdgeLabel => "edge_label",
            ElementKind::Cluster => "cluster",
            ElementKind::Label => "label",
            ElementKind::Decoration => "decoration",
        }
    }
}

/// The identity and relations of one wrapped element. `id` is the raw
/// Mermaid-derived ID (duplicates already carry their `#n` suffix).
#[derive(Debug, Clone)]
pub(crate) struct ElementTag<'a> {
    pub(crate) kind: ElementKind,
    pub(crate) id: &'a str,
    pub(crate) source: Option<&'a str>,
    pub(crate) target: Option<&'a str>,
    pub(crate) parent: Option<&'a str>,
    pub(crate) index: Option<usize>,
    /// The mermaid.js class list of this group, written last; see
    /// `docs/css.md`.
    pub(crate) class: Option<&'a str>,
}

impl<'a> ElementTag<'a> {
    /// A tag with only a kind and an ID.
    pub(crate) fn new(kind: ElementKind, id: &'a str) -> Self {
        Self {
            kind,
            id,
            source: None,
            target: None,
            parent: None,
            index: None,
            class: None,
        }
    }
}

/// Writes wrapper open tags and keeps their `id` attributes unique.
#[derive(Debug, Default)]
pub(crate) struct ElementWriter {
    seen: HashMap<(ElementKind, String), u32>,
    /// Every `id` attribute written so far.
    written: HashSet<String>,
}

impl ElementWriter {
    /// Append the open tag for `tag`. A repeat of the same `(kind, id)` (a
    /// multi-pass element) gets `/part-N` appended to its `id` attribute,
    /// N counting from 2. N skips ahead when that `id` is already written
    /// (an element whose own ID is `X/part-2`), so `id`s stay unique.
    pub(crate) fn open(&mut self, svg: &mut String, tag: &ElementTag<'_>) {
        let count = self.seen.entry((tag.kind, tag.id.to_string())).or_insert(0);
        let kind = tag.kind.as_str();
        let base = format!("mmdr-{kind}-{}", escape_id(tag.id));
        let id = loop {
            *count += 1;
            let candidate = if *count == 1 {
                base.clone()
            } else {
                format!("{base}.2Fpart-{count}")
            };
            if self.written.insert(candidate.clone()) {
                break candidate;
            }
        };
        let _ = write!(
            svg,
            r#"<g id="{id}" data-mmdr-id="{}" data-mmdr-kind="{kind}""#,
            escape_attr(tag.id)
        );
        for (name, value) in [
            ("source", tag.source),
            ("target", tag.target),
            ("parent", tag.parent),
        ] {
            if let Some(value) = value {
                let _ = write!(svg, r#" data-mmdr-{name}="{}""#, escape_attr(value));
            }
        }
        if let Some(index) = tag.index {
            let _ = write!(svg, r#" data-index="{index}""#);
        }
        if let Some(class) = tag.class {
            let _ = write!(svg, r#" class="{}""#, escape_attr(class));
        }
        svg.push('>');
    }

    /// Append the matching close tag.
    pub(crate) fn close(svg: &mut String) {
        svg.push_str("</g>");
    }
}

/// `raw` as an XML-ID-safe string: every byte of its UTF-8 outside
/// `[A-Za-z0-9_-]` is written as `.HH` (uppercase hex). `.` is the escape
/// character, so it is escaped too, which makes the mapping lossless.
pub(crate) fn escape_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, ".{byte:02X}");
        }
    }
    out
}

/// `value` for a `data-mmdr-*` or `class` attribute: `&`, `<`, `>` and `"` escaped.
fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_round_trips_and_ids_are_unique() {
        assert_eq!(escape_id("A->B#1"), "A-.3EB.231");
        assert_eq!(escape_id("a.b"), "a.2Eb");
        let khmer = escape_id("សួស្តី");
        assert!(
            khmer
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
        );

        let mut writer = ElementWriter::default();
        let tag = ElementTag::new(ElementKind::Edge, "A->B");
        let (mut first, mut second) = (String::new(), String::new());
        writer.open(&mut first, &tag);
        writer.open(&mut second, &tag);
        assert!(first.starts_with(r#"<g id="mmdr-edge-A-.3EB" "#), "{first}");
        assert!(
            second.starts_with(r#"<g id="mmdr-edge-A-.3EB.2Fpart-2" "#),
            "{second}"
        );
    }

    #[test]
    fn a_part_suffix_never_repeats_a_literal_id() {
        let mut writer = ElementWriter::default();
        let mut ids = Vec::new();
        for raw in ["X", "X", "X/part-2", "X/part-2", "X"] {
            let mut svg = String::new();
            writer.open(&mut svg, &ElementTag::new(ElementKind::Node, raw));
            ids.push(svg.split('"').nth(1).unwrap().to_string());
        }
        assert_eq!(
            ids,
            [
                "mmdr-node-X",
                "mmdr-node-X.2Fpart-2",
                "mmdr-node-X.2Fpart-2.2Fpart-2",
                "mmdr-node-X.2Fpart-2.2Fpart-3",
                "mmdr-node-X.2Fpart-3",
            ]
        );
    }

    #[test]
    fn open_writes_exact_attribute_order() {
        let mut writer = ElementWriter::default();
        let tag = ElementTag {
            kind: ElementKind::Edge,
            id: "A->B",
            source: Some("A"),
            target: Some("B"),
            parent: Some("S"),
            index: Some(3),
            class: None,
        };
        let mut svg = String::new();
        writer.open(&mut svg, &tag);
        assert_eq!(
            svg,
            r#"<g id="mmdr-edge-A-.3EB" data-mmdr-id="A-&gt;B" data-mmdr-kind="edge" data-mmdr-source="A" data-mmdr-target="B" data-mmdr-parent="S" data-index="3">"#
        );
        ElementWriter::close(&mut svg);
        assert!(svg.ends_with("</g>"));
    }

    #[test]
    fn open_writes_class_last() {
        let mut writer = ElementWriter::default();
        let mut tag = ElementTag::new(ElementKind::Node, "A");
        let mut plain = String::new();
        writer.open(&mut plain, &tag);
        assert_eq!(
            plain,
            r#"<g id="mmdr-node-A" data-mmdr-id="A" data-mmdr-kind="node">"#
        );

        tag.class = Some("node default a&b");
        tag.index = Some(1);
        let mut svg = String::new();
        ElementWriter::default().open(&mut svg, &tag);
        assert_eq!(
            svg,
            r#"<g id="mmdr-node-A" data-mmdr-id="A" data-mmdr-kind="node" data-index="1" class="node default a&amp;b">"#
        );
    }
}
