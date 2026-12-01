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

use crate::element_ids::ElementIds;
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

/// A wrapper writer together with the IDs of the diagram being drawn: what
/// a renderer with a file of its own needs to tag its elements.
pub(crate) struct Tagger<'a> {
    pub(crate) writer: ElementWriter,
    pub(crate) ids: &'a ElementIds,
}

impl<'a> Tagger<'a> {
    pub(crate) fn new(ids: &'a ElementIds) -> Self {
        Self {
            writer: ElementWriter::default(),
            ids,
        }
    }

    /// Append the open tag of a wrapper of `kind` named `id`, with `class`.
    pub(crate) fn open(
        &mut self,
        svg: &mut String,
        kind: ElementKind,
        id: &str,
        class: Option<&str>,
    ) {
        let tag = ElementTag {
            class,
            ..ElementTag::new(kind, id)
        };
        self.writer.open(svg, &tag);
    }

    /// Append `inner` inside a wrapper of `kind` named `id`, with `class`.
    pub(crate) fn wrap(
        &mut self,
        svg: &mut String,
        kind: ElementKind,
        id: &str,
        class: Option<&str>,
        inner: &str,
    ) {
        self.open(svg, kind, id, class);
        svg.push_str(inner);
        ElementWriter::close(svg);
    }
}

/// Whether `name` (a `classDef` name) may be written into a `class`
/// attribute: `[A-Za-z_][A-Za-z0-9_-]*`.
pub(crate) fn valid_class_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The `style` attribute (with its leading space) that makes user-specified
/// properties outrank a stylesheet, as `classDef`, `style` and `linkStyle`
/// do in mermaid.js: ` style="fill:#f96 !important;stroke:#333 !important"`.
/// Empty for no pairs.
pub(crate) fn important_style(pairs: &[(&str, &str)]) -> String {
    if pairs.is_empty() {
        return String::new();
    }
    let declarations: Vec<String> = pairs
        .iter()
        .map(|(property, value)| format!("{property}:{} !important", escape_attr(value)))
        .collect();
    format!(" style=\"{}\"", declarations.join(";"))
}

/// `fragment` with `attr` (an attribute with its leading space, from
/// `important_style`) written last in every open tag whose name is in
/// `tags`. A tag that has a `style` attribute already is left as it is.
pub(crate) fn with_attr(fragment: &str, tags: &[&str], attr: &str) -> String {
    if attr.is_empty() {
        return fragment.to_string();
    }
    let mut out = String::with_capacity(fragment.len() + attr.len());
    let mut rest = fragment;
    while let Some(start) = rest.find('<') {
        let name_len = rest[start + 1..]
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count();
        let name_end = start + 1 + name_len;
        let tag_end = rest[name_end..]
            .find('>')
            .map_or(rest.len(), |i| name_end + i);
        let named = tags.contains(&&rest[start + 1..name_end])
            && matches!(rest.as_bytes().get(name_end), Some(b' ' | b'/' | b'>'));
        if named && !rest[name_end..tag_end].contains(" style=\"") {
            let attrs_end = name_end
                + rest[name_end..tag_end]
                    .trim_end_matches('/')
                    .trim_end_matches(' ')
                    .len();
            out.push_str(&rest[..attrs_end]);
            out.push_str(attr);
            out.push_str(&rest[attrs_end..tag_end]);
        } else {
            out.push_str(&rest[..tag_end]);
        }
        rest = &rest[tag_end..];
    }
    out.push_str(rest);
    out
}

/// `fragment` (markup a renderer just produced) with `class` given to every
/// open tag whose name is in `tags`. The attribute goes last, so the start
/// of the tag (`<path d="`) reads as it did before. A tag that has a `class`
/// already keeps it, and `class` follows.
pub(crate) fn with_class(fragment: &str, tags: &[&str], class: &str) -> String {
    let mut out = String::with_capacity(fragment.len() + class.len() + 9);
    let mut rest = fragment;
    while let Some(start) = rest.find('<') {
        let name_len = rest[start + 1..]
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count();
        let name_end = start + 1 + name_len;
        let tag_end = rest[name_end..]
            .find('>')
            .map_or(rest.len(), |i| name_end + i);
        let named = tags.contains(&&rest[start + 1..name_end])
            && matches!(rest.as_bytes().get(name_end), Some(b' ' | b'/' | b'>'));
        if !named {
            out.push_str(&rest[..tag_end]);
        } else if let Some(at) = rest[name_end..tag_end].find(" class=\"") {
            let value = name_end + at + 8;
            let quote = rest[value..tag_end]
                .find('"')
                .map_or(tag_end, |i| value + i);
            out.push_str(&rest[..quote]);
            let _ = write!(out, " {class}");
            out.push_str(&rest[quote..tag_end]);
        } else {
            // Last in the tag: before the closing `>`, `/>` or ` />`.
            let attrs_end = name_end
                + rest[name_end..tag_end]
                    .trim_end_matches('/')
                    .trim_end_matches(' ')
                    .len();
            out.push_str(&rest[..attrs_end]);
            let _ = write!(out, " class=\"{class}\"");
            out.push_str(&rest[attrs_end..tag_end]);
        }
        rest = &rest[tag_end..];
    }
    out.push_str(rest);
    out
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
    fn classdef_names_outside_the_identifier_grammar_are_skipped() {
        for name in ["hot", "_a-1", "A9"] {
            assert!(valid_class_name(name), "{name}");
        }
        for name in ["9x", "a\"b", "a b", "", "-a", "é"] {
            assert!(!valid_class_name(name), "{name}");
        }
    }

    #[test]
    fn with_class_tags_only_the_named_elements() {
        let svg = r#"<rect x="1"/><text x="2">a &lt;rect b</text><g><rect/></g><textPath/>"#;
        assert_eq!(
            with_class(svg, &["rect"], "basic label-container"),
            r#"<rect x="1" class="basic label-container"/><text x="2">a &lt;rect b</text><g><rect class="basic label-container"/></g><textPath/>"#
        );
        assert_eq!(
            with_class(svg, &["text"], "nodeLabel"),
            r#"<rect x="1"/><text x="2" class="nodeLabel">a &lt;rect b</text><g><rect/></g><textPath/>"#
        );
        assert_eq!(
            with_class(r#"<path class="edgePath" d="M0 0"/>"#, &["path"], "x y"),
            r#"<path class="edgePath x y" d="M0 0"/>"#
        );
        assert_eq!(
            with_class("no tags < here", &["rect"], "x"),
            "no tags < here"
        );
        // The attribute goes last, so the start of the tag reads as before.
        assert_eq!(
            with_class(
                r#"<path d="M0 0" /><marker id="a">"#,
                &["path", "marker"],
                "c"
            ),
            r#"<path d="M0 0" class="c" /><marker id="a" class="c">"#
        );
    }

    #[test]
    fn important_style_formats_pairs() {
        assert_eq!(important_style(&[]), "");
        assert_eq!(
            important_style(&[("fill", "#f96"), ("stroke", "#333")]),
            r#" style="fill:#f96 !important;stroke:#333 !important""#
        );
        assert_eq!(
            important_style(&[("fill", "a\"<b")]),
            r#" style="fill:a&quot;&lt;b !important""#
        );
    }

    #[test]
    fn with_attr_appends_to_the_named_tags_once() {
        let style = important_style(&[("fill", "red")]);
        assert_eq!(
            with_attr(r#"<rect x="1"/><text>t</text>"#, &["rect"], &style),
            r#"<rect x="1" style="fill:red !important"/><text>t</text>"#
        );
        // An element that has a style already keeps it; none is added.
        let styled = r#"<rect style="a:b"/>"#;
        assert_eq!(with_attr(styled, &["rect"], &style), styled);
        assert_eq!(with_attr(styled, &["rect"], ""), styled);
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
