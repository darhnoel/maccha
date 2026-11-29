//! The i18n gate (spec §6.5.3): every non-English fixture renders with the
//! committed fonts (system fonts off) and its SVG, read back through usvg the
//! way PNG output and the vector scene read it, has
//!
//! * no warnings and no `.notdef` glyph;
//! * no line break inside a grapheme cluster, and no line that starts with a
//!   combining mark or ends with a Khmer coeng;
//! * Japanese kinsoku and Khmer word breaks;
//! * every line's measured width equal to its drawn width within 1px;
//! * every non-ASCII run drawn by the face layout resolved for it;
//! * every non-ASCII line's ink inside the shapes it touches, clear of other
//!   text, and on the canvas (the ink gate, with its helpers in
//!   `tests/i18n/ink.rs`).
//!
//! The emitter draws each run of a non-ASCII line (one face) as a text chunk
//! of its own, at an absolute `x`. So a *run* is one `TextChunk` of a usvg
//! `Text` node, a *line* is the consecutive chunks of that node that share
//! one baseline, and the node's *label* is its lines. See [`read_text`] for
//! how drawn glyphs map to chunks and [`group_lines`] for how chunks form
//! lines.

#![cfg(feature = "png")]

mod common;
#[path = "i18n/ink.rs"]
mod ink;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use icu_segmenter::options::LineBreakOptions;
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter};
use ink::{Ink, collect_shapes, is_rotated, map_box, outline_box};
use mermaidrs::text::{FontSet, measure_line};
use mermaidrs::{MissingGlyphsError, RenderOptions, RenderWarning, Theme, render_with_warnings};
use usvg::fontdb::{Database, ID};

const LANGS: [&str; 6] = ["ja", "km", "km-en", "zh", "ko", "th"];
const DIAGRAMS: [&str; 6] = ["flowchart", "sequence", "class", "state", "mindmap", "pie"];
/// Khmer-only fixtures for the other 17 diagram types, so `km` covers all 23.
const KM_EXTRA: [&str; 17] = [
    "er",
    "journey",
    "timeline",
    "gantt",
    "requirement",
    "gitgraph",
    "c4",
    "sankey",
    "quadrant",
    "zenuml",
    "block",
    "packet",
    "kanban",
    "architecture",
    "radar",
    "treemap",
    "xychart",
];

/// Chars no line after a label's first may start with: combining marks
/// (Latin, Thai, Khmer dependent vowels and signs, kana voicing marks).
const NO_LINE_START_RANGES: [(char, char); 7] = [
    ('\u{0300}', '\u{036F}'),
    ('\u{0E31}', '\u{0E31}'),
    ('\u{0E34}', '\u{0E3A}'),
    ('\u{0E47}', '\u{0E4E}'),
    ('\u{17B4}', '\u{17D3}'),
    ('\u{17DD}', '\u{17DD}'),
    ('\u{3099}', '\u{309A}'),
];
/// U+17D2 KHMER SIGN COENG: never the last char of a line.
const KHMER_COENG: char = '\u{17D2}';
/// Japanese kinsoku, the same sets as `text::wrap`'s unit test: chars that
/// may not start a line, and chars that may not end one.
const KINSOKU_NO_START: &str =
    "、。，．・：；？！ー」』）］｝〕〉》】ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ々";
const KINSOKU_NO_END: &str = "「『（［｛〔〈《【";

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// The committed fonts, system fonts off: the same set as `font_set_suite`.
fn test_set() -> FontSet {
    FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(false)
        .add_font_dir(repo_path("tests/fonts"))
        .add_font_dir(repo_path("assets/fonts"))
        .sans_serif_family("Noto Sans")
        .build()
}

/// Only Noto Sans (Latin): Khmer and Japanese text has no font.
fn noto_sans_only() -> Arc<FontSet> {
    Arc::new(
        FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(repo_path("tests/fonts/NotoSans"))
            .sans_serif_family("Noto Sans")
            .build(),
    )
}

static SET: LazyLock<Arc<FontSet>> = LazyLock::new(|| Arc::new(test_set()));

struct Fixture {
    lang: &'static str,
    name: String,
    source: String,
}

fn fixtures() -> Vec<Fixture> {
    let pairs = LANGS
        .iter()
        .flat_map(|lang| DIAGRAMS.iter().map(move |diagram| (*lang, *diagram)))
        .chain(KM_EXTRA.iter().map(|diagram| ("km", *diagram)));
    pairs
        .map(|(lang, diagram)| {
            let rel = format!("tests/i18n/fixtures/{lang}/{diagram}.mmd");
            let source = std::fs::read_to_string(repo_path(&rel))
                .unwrap_or_else(|err| panic!("{rel}: {err}"));
            Fixture {
                lang,
                name: format!("{lang}/{diagram}"),
                source,
            }
        })
        .collect()
}

/// One drawn glyph: its pen x in user space, its advance in px, and the
/// bounding box of its outline on the canvas (none for a blank glyph).
#[derive(Clone, Debug)]
struct DrawnGlyph {
    x: f32,
    advance: f32,
    ink: Option<Ink>,
}

/// One run of a line: a `TextChunk`, which the emitter makes of each run
/// of a non-ASCII line (one face, absolute `x`).
#[derive(Debug)]
struct Run {
    text: String,
    font_size: f32,
    /// The CSS family list the run was measured with: its span's own list
    /// (the run tspan's `font-family`, else the element's). For a chunk of
    /// several spans (an ASCII line), the shortest list: the element's own.
    family: String,
    /// The span's CSS font weight.
    weight: u16,
    /// The glyphs drawn for the run.
    glyphs: Vec<DrawnGlyph>,
}

impl Run {
    fn drawn_width(&self) -> f32 {
        drawn_width(&self.glyphs)
    }
}

/// One line: the chunks of a `Text` node that share one baseline, in order,
/// and the glyphs drawn for them.
#[derive(Debug)]
struct Line {
    text: String,
    runs: Vec<Run>,
}

impl Line {
    /// `max(x + advance) - min(x)` over the glyphs of all the line's runs.
    fn drawn_width(&self) -> f32 {
        let glyphs: Vec<DrawnGlyph> = self
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().cloned())
            .collect();
        drawn_width(&glyphs)
    }

    /// The union of the line's glyph ink boxes; `None` for a blank line.
    fn ink(&self) -> Option<Ink> {
        self.runs
            .iter()
            .flat_map(|run| &run.glyphs)
            .filter_map(|glyph| glyph.ink)
            .reduce(Ink::union)
    }

    /// The family list layout measured the line with: the element's own,
    /// the shortest list of the line's runs (a run tspan's list is its face's
    /// family followed by the element's).
    fn element_family(&self) -> &str {
        self.runs
            .iter()
            .map(|run| run.family.as_str())
            .min_by_key(|family| family.len())
            .unwrap_or_default()
    }
}

/// `max(x + advance) - min(x)` over `glyphs`; 0 without glyphs.
fn drawn_width(glyphs: &[DrawnGlyph]) -> f32 {
    if glyphs.is_empty() {
        return 0.0;
    }
    let min = glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
    let max = glyphs
        .iter()
        .map(|g| g.x + g.advance)
        .fold(f32::NEG_INFINITY, f32::max);
    max - min
}

/// One `Text` node: its lines in order.
#[derive(Debug)]
struct Label {
    lines: Vec<Line>,
}

impl Label {
    fn text(&self) -> String {
        self.lines.iter().map(|line| line.text.as_str()).collect()
    }

    /// Byte offsets in [`Label::text`] where one line ends and the next
    /// begins.
    fn breaks(&self) -> Vec<usize> {
        let mut offset = 0;
        let mut out = Vec::new();
        for line in &self.lines[..self.lines.len().saturating_sub(1)] {
            offset += line.text.len();
            out.push(offset);
        }
        out
    }

    /// The label as written in `source`, and where wrapping broke it.
    ///
    /// Wrapping trims the whitespace at a break, so a line pair that `source`
    /// holds separated by one space is joined with that space restored; a
    /// pair that `source` holds adjacent is joined as is. Both are wrap
    /// breaks: the byte offsets where the first line begins and where the
    /// second begins are returned. A pair `source` does not hold either way
    /// is a hard break (two pieces of content, such as a sankey node's name
    /// and value, or a `<br>`), which the word-boundary rule does not govern;
    /// it is joined with a newline.
    fn source_text(&self, source: &str) -> (String, Vec<(usize, usize)>) {
        let mut text = String::new();
        let mut wrap_breaks = Vec::new();
        let mut line_start = 0;
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                let before = &self.lines[i - 1].text;
                if source.contains(&format!("{before} {}", line.text)) {
                    text.push(' ');
                    wrap_breaks.push((line_start, text.len()));
                } else if source.contains(&format!("{before}{}", line.text)) {
                    wrap_breaks.push((line_start, text.len()));
                } else {
                    text.push('\n');
                }
            }
            line_start = text.len();
            text.push_str(&line.text);
        }
        (text, wrap_breaks)
    }
}

struct Rendered {
    lang: &'static str,
    name: String,
    source: String,
    warnings: Vec<RenderWarning>,
    labels: Vec<Label>,
    /// The canvas size in px.
    canvas: (f32, f32),
    /// The canvas boxes of the drawn shapes text may sit in or beside: every
    /// visible filled path and every closed stroked one (boxes, circles), not
    /// edges, and none smaller than [`MIN_SHAPE_AREA`].
    shapes: Vec<Ink>,
    /// Glyph id 0 drawn anywhere, as `"<cluster text>"`.
    notdef: Vec<String>,
    /// Non-ASCII text drawn by a face other than the one layout resolved.
    misdrawn_runs: Vec<String>,
    /// Why the SVG, or one of its `Text` nodes, could not be read back.
    unreadable: Vec<String>,
}

/// Every fixture, rendered once and read back, in [`fixtures`] order.
static RENDERED: LazyLock<Vec<Rendered>> =
    LazyLock::new(|| common::par_map(&fixtures(), render_fixture));

fn render_fixture(fixture: &Fixture) -> Rendered {
    let options = RenderOptions::default().with_fonts(Arc::clone(&SET));
    let output = render_with_warnings(&fixture.source, options)
        .unwrap_or_else(|err| panic!("{}: {err}", fixture.name));
    let usvg_options = SET.usvg_options(&Theme::modern().font_family);
    let mut rendered = Rendered {
        lang: fixture.lang,
        name: fixture.name.clone(),
        source: fixture.source.clone(),
        warnings: output.warnings,
        labels: Vec::new(),
        canvas: (0.0, 0.0),
        shapes: Vec::new(),
        notdef: Vec::new(),
        misdrawn_runs: Vec::new(),
        unreadable: Vec::new(),
    };
    // usvg 0.50 can panic laying out a chunk that mixes faces (its cross-span
    // glyph splice); that is a failure of this fixture, not of the suite.
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        usvg::Tree::from_str(&output.svg, &usvg_options)
    }));
    let tree = match parsed {
        Ok(Ok(tree)) => tree,
        Ok(Err(err)) => {
            rendered.unreadable.push(format!("usvg error: {err}"));
            return rendered;
        }
        Err(_) => {
            rendered
                .unreadable
                .push("usvg panicked laying out the text".into());
            return rendered;
        }
    };
    rendered.canvas = (tree.size().width(), tree.size().height());
    collect_shapes(tree.root(), &mut rendered.shapes);
    let mut db = Arc::clone(tree.fontdb());
    walk(tree.root(), &mut |text| {
        read_text(&fixture.name, text, &usvg_options, &mut db, &mut rendered)
    });
    rendered
}

fn walk(group: &usvg::Group, f: &mut impl FnMut(&usvg::Text)) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => walk(group, f),
            usvg::Node::Text(text) => f(text),
            _ => {}
        }
    }
}

/// Read one `Text` node into a [`Label`].
///
/// usvg lays a `Text` out chunk by chunk, and within a chunk span by span,
/// pushing one layouted span per (chunk, span) whose chunk has a visible
/// cluster; a layouted span holds the glyphs of the clusters in that span,
/// in logical order for left-to-right text. Concatenating the
/// `PositionedGlyph::text` of a layouted span's glyphs gives the span's text
/// (a cluster's text is on its last glyph, the others carry ""). So the
/// layouted spans are consumed in order, each appended to the current
/// chunk's text, until that text equals the chunk's text exactly; a span
/// whose text would not keep it a prefix makes the node unreadable (a
/// failure of `every_svg_reads_back_through_usvg`), so the mapping is exact
/// or the suite fails.
///
/// A chunk's baseline is the most common `y` of its glyphs (marks may sit
/// off it), to 0.1px.
fn read_text(
    name: &str,
    text: &usvg::Text,
    options: &usvg::Options,
    db: &mut Arc<Database>,
    out: &mut Rendered,
) {
    let mut layouted = text.layouted().iter().peekable();
    // Each chunk as a run, with its glyphs and its baseline.
    let mut chunks: Vec<(Run, Option<f32>)> = Vec::new();
    for chunk in text.chunks() {
        let mut glyphs = Vec::new();
        let mut baselines = Vec::new();
        let mut drawn = String::new();
        while drawn.len() < chunk.text().len() {
            let Some(span) = layouted.next() else {
                out.unreadable
                    .push(format!("no glyphs for chunk {:?}", chunk.text()));
                return;
            };
            for glyph in &span.positioned_glyphs {
                drawn.push_str(&glyph.text);
                if glyph.id.0 == 0 {
                    out.notdef
                        .push(format!("{:?} in {:?}", glyph.text, chunk.text()));
                }
                let ts = glyph.transform();
                baselines.push((ts.ty * 10.0).round() as i64);
                let ts_abs = text.abs_transform().pre_concat(glyph.outline_transform());
                // An axis-aligned box of rotated ink (gitgraph's commit
                // labels) is not its ink: rotated glyphs have none.
                let ink = outline_box(db, glyph.font, glyph.id.0)
                    .filter(|_| !is_rotated(ts_abs))
                    .map(|b| map_box(ts_abs, b));
                glyphs.push(DrawnGlyph {
                    x: ts.tx,
                    advance: advance(db, glyph.font, glyph.id.0, span.font_size.get()),
                    ink,
                });
            }
            if !chunk.text().starts_with(&drawn) {
                out.unreadable.push(format!(
                    "glyphs {drawn:?} do not map onto chunk {:?}",
                    chunk.text()
                ));
                return;
            }
        }
        // Spans without glyphs belong to no chunk.
        while layouted
            .peek()
            .is_some_and(|s| s.positioned_glyphs.is_empty())
        {
            layouted.next();
        }
        check_runs(name, chunk, text, options, db, out);
        let measured_with = chunk
            .spans()
            .iter()
            .min_by_key(|span| span.font().families().len())
            .expect("a chunk has a span");
        let run = Run {
            text: chunk.text().to_string(),
            font_size: measured_with.font_size().get(),
            family: family_list(measured_with.font().families()),
            weight: measured_with.font().weight(),
            glyphs,
        };
        chunks.push((run, most_common(&baselines).map(|b| b as f32 / 10.0)));
    }
    if layouted.next().is_some() {
        out.unreadable.push(format!(
            "glyphs left over in a text of {} chunks",
            chunks.len()
        ));
        return;
    }
    out.labels.push(Label {
        lines: group_lines(chunks),
    });
}

/// The most common value, the first of equals; `None` for no values.
fn most_common(values: &[i64]) -> Option<i64> {
    values.iter().copied().max_by_key(|v| {
        (
            values.iter().filter(|w| *w == v).count(),
            std::cmp::Reverse(*v),
        )
    })
}

/// Consecutive chunks whose glyphs sit on the same baseline (within 0.5px)
/// form one line; a chunk without glyphs joins the line before it.
fn group_lines(chunks: Vec<(Run, Option<f32>)>) -> Vec<Line> {
    let mut lines: Vec<(Line, Option<f32>)> = Vec::new();
    for (run, baseline) in chunks {
        let same_line = match (lines.last(), baseline) {
            (Some((_, Some(last))), Some(baseline)) => (last - baseline).abs() < 0.5,
            (Some(_), None) => true,
            _ => false,
        };
        match lines.last_mut() {
            Some((line, _)) if same_line => {
                line.text.push_str(&run.text);
                line.runs.push(run);
            }
            _ => {
                let line = Line {
                    text: run.text.clone(),
                    runs: vec![run],
                };
                lines.push((line, baseline));
            }
        }
    }
    lines.into_iter().map(|(line, _)| line).collect()
}

/// The advance of glyph `id` of face `font`, in px at `font_size`.
fn advance(db: &Database, font: ID, glyph: u32, font_size: f32) -> f32 {
    let glyph = u16::try_from(glyph).expect("a TrueType glyph id fits u16");
    db.with_face_data(font, |data, index| {
        let face = ttf_parser::Face::parse(data, index).expect("a drawn face parses");
        let advance = face
            .glyph_hor_advance(ttf_parser::GlyphId(glyph))
            .unwrap_or(0);
        advance as f32 * font_size / face.units_per_em() as f32
    })
    .expect("a drawn face is in the database")
}

fn family_list(families: &[usvg::FontFamily]) -> String {
    families
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Record each non-ASCII run of `chunk` drawn by a face other than the one
/// layout resolved: a run tspan (a span whose family list is longer than the
/// element's) must draw with its first family, and text outside run tspans
/// with the element's primary face (what usvg selects for the element's
/// list), never with fallback.
fn check_runs(
    name: &str,
    chunk: &usvg::TextChunk,
    text: &usvg::Text,
    options: &usvg::Options,
    db: &mut Arc<Database>,
    out: &mut Rendered,
) {
    let shortest = chunk
        .spans()
        .iter()
        .map(|span| span.font().families().len())
        .min()
        .unwrap_or(0);
    for span in chunk.spans() {
        let run = &chunk.text()[span.start()..span.end()];
        if run.is_ascii() {
            continue;
        }
        let families = span.font().families();
        let expected: Option<ID> = if families.len() > shortest {
            let usvg::FontFamily::Named(first) = &families[0] else {
                out.misdrawn_runs.push(format!(
                    "{name}: run tspan {run:?} has a generic first family"
                ));
                continue;
            };
            let face = db
                .faces()
                .find(|face| face.families.first().is_some_and(|(f, _)| f == first))
                .map(|face| face.id);
            if face.is_none() {
                out.misdrawn_runs
                    .push(format!("{name}: run tspan {run:?} names unknown {first:?}"));
                continue;
            }
            face
        } else {
            (options.font_resolver.select_font)(span.font(), db)
        };
        let faces = drawn_faces(text, chunk, span);
        for face in faces {
            let drawn = db.face(face).map(|f| f.families[0].0.clone());
            let wanted = expected
                .and_then(|id| db.face(id))
                .map(|f| f.families[0].0.clone());
            if drawn != wanted {
                out.misdrawn_runs.push(format!(
                    "{name}: {run:?} (families {}) drawn with {drawn:?}, not {wanted:?}",
                    family_list(families)
                ));
            }
        }
    }
}

/// The faces of the non-ASCII glyphs drawn for `span` of `chunk`, found by
/// matching the span's text against the layouted glyphs' cluster text.
fn drawn_faces(text: &usvg::Text, chunk: &usvg::TextChunk, span: &usvg::TextSpan) -> Vec<ID> {
    let run = &chunk.text()[span.start()..span.end()];
    let mut faces = Vec::new();
    for layouted in text.layouted() {
        let joined: String = layouted
            .positioned_glyphs
            .iter()
            .map(|g| g.text.as_str())
            .collect();
        if joined != run {
            continue;
        }
        for glyph in &layouted.positioned_glyphs {
            if !glyph.text.is_ascii() && !faces.contains(&glyph.font) {
                faces.push(glyph.font);
            }
        }
        break;
    }
    faces
}

fn grapheme_boundaries(text: &str) -> Vec<usize> {
    GraphemeClusterSegmenter::new().segment_str(text).collect()
}

fn dictionary_breaks(text: &str) -> Vec<usize> {
    LineSegmenter::new_dictionary(LineBreakOptions::default())
        .segment_str(text)
        .filter(|&offset| offset > 0 && offset < text.len())
        .collect()
}

fn assert_no_failures(gate: &str, failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{gate}: {} failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn non_ascii_lines() -> impl Iterator<Item = (&'static Rendered, &'static Line)> {
    RENDERED.iter().flat_map(|r| {
        r.labels
            .iter()
            .flat_map(|label| &label.lines)
            .filter(|line| !line.text.is_ascii())
            .map(move |line| (r, line))
    })
}

#[test]
fn every_fixture_draws_non_ascii_text() {
    assert_eq!(RENDERED.len(), 53);
    let failures = RENDERED
        .iter()
        .filter(|r| !r.labels.iter().any(|l| !l.text().is_ascii()))
        .map(|r| format!("{}: no non-ASCII line drawn", r.name))
        .collect();
    assert_no_failures("every fixture draws non-ASCII text", failures);
}

#[test]
fn every_svg_reads_back_through_usvg() {
    let failures = RENDERED
        .iter()
        .flat_map(|r| r.unreadable.iter().map(move |e| format!("{}: {e}", r.name)))
        .collect();
    assert_no_failures("usvg read-back", failures);
}

#[test]
fn no_warnings_for_any_fixture() {
    let failures = RENDERED
        .iter()
        .filter(|r| !r.warnings.is_empty())
        .map(|r| format!("{}: {:?}", r.name, r.warnings))
        .collect();
    assert_no_failures("no warnings", failures);
}

#[test]
fn no_notdef_glyph_anywhere() {
    let failures = RENDERED
        .iter()
        .flat_map(|r| {
            r.notdef
                .iter()
                .map(move |g| format!("{}: .notdef for {g}", r.name))
        })
        .collect();
    assert_no_failures("no .notdef glyph", failures);
}

#[test]
fn line_breaks_never_split_a_grapheme() {
    let mut failures = Vec::new();
    for r in RENDERED.iter() {
        for label in &r.labels {
            let text = label.text();
            let graphemes = grapheme_boundaries(&text);
            for offset in label.breaks() {
                if !graphemes.contains(&offset) {
                    failures.push(format!(
                        "{}: break inside a grapheme: {:?} | {:?}",
                        r.name,
                        &text[..offset],
                        &text[offset..]
                    ));
                }
            }
        }
    }
    assert_no_failures("grapheme breaks", failures);
}

#[test]
fn no_line_starts_with_a_combining_mark_or_coeng() {
    let is_mark = |c: char| {
        NO_LINE_START_RANGES
            .iter()
            .any(|&(lo, hi)| (lo..=hi).contains(&c))
    };
    let mut failures = Vec::new();
    for r in RENDERED.iter() {
        for label in &r.labels {
            for (i, line) in label.lines.iter().enumerate() {
                let first = line.text.chars().next();
                if i > 0 && first.is_some_and(is_mark) {
                    failures.push(format!(
                        "{}: line starts with a mark: {:?}",
                        r.name, line.text
                    ));
                }
                if line.text.ends_with(KHMER_COENG) {
                    failures.push(format!(
                        "{}: line ends with a coeng: {:?}",
                        r.name, line.text
                    ));
                }
            }
        }
    }
    assert_no_failures("no mark at line start", failures);
}

#[test]
fn japanese_kinsoku_holds_in_rendered_svgs() {
    let mut failures = Vec::new();
    for r in RENDERED.iter().filter(|r| r.lang == "ja") {
        for label in &r.labels {
            for pair in label.lines.windows(2) {
                let (before, after) = (&pair[0].text, &pair[1].text);
                if let Some(c) = after
                    .chars()
                    .next()
                    .filter(|c| KINSOKU_NO_START.contains(*c))
                {
                    failures.push(format!("{}: {after:?} starts with {c}", r.name));
                }
                if let Some(c) = before
                    .chars()
                    .last()
                    .filter(|c| KINSOKU_NO_END.contains(*c))
                {
                    failures.push(format!("{}: {before:?} ends with {c}", r.name));
                }
            }
        }
    }
    assert_no_failures("Japanese kinsoku", failures);
}

#[test]
fn khmer_breaks_fall_on_word_boundaries() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for r in RENDERED
        .iter()
        .filter(|r| r.lang == "km" || r.lang == "km-en")
    {
        for label in &r.labels {
            let (text, breaks) = label.source_text(&r.source);
            let opportunities = dictionary_breaks(&text);
            for (line_start, offset) in breaks {
                checked += 1;
                let in_line = opportunities.iter().any(|&o| o > line_start && o < offset);
                if !opportunities.contains(&offset) && in_line {
                    failures.push(format!(
                        "{}: break off a word boundary: {:?} | {:?}",
                        r.name,
                        &text[line_start..offset],
                        &text[offset..]
                    ));
                }
            }
        }
    }
    println!("{checked} Khmer wrap breaks checked");
    // The rule is not vacuous: the Khmer fixtures wrap.
    assert!(checked >= 20, "only {checked} Khmer wrap breaks found");
    assert_no_failures("Khmer word breaks", failures);
}

#[test]
fn measured_width_matches_drawn_width_within_1px() {
    let mut failures = Vec::new();
    let (mut max_line, mut max_run, mut lines, mut runs) = (0.0f32, 0.0f32, 0, 0);
    for (r, line) in non_ascii_lines() {
        // The line as layout measured it: in the element's list, at the
        // line's weight. Layout shapes every run of a non-ASCII line, ASCII
        // runs included, so the line is measured whole: `measure_line` of an
        // ASCII run alone takes the ASCII advance table instead.
        let first = &line.runs[0];
        let measured = measure_line(
            &SET,
            &line.text,
            first.font_size,
            line.element_family(),
            first.weight,
            false,
        );
        let drawn = line.drawn_width();
        let diff = (measured - drawn).abs();
        max_line = max_line.max(diff);
        lines += 1;
        if diff > 1.0 {
            failures.push(format!(
                "{}: line {:?} at {}px w{} in [{}]: measured {measured:.2}, drawn {drawn:.2}",
                r.name,
                line.text,
                first.font_size,
                first.weight,
                line.element_family()
            ));
        }
        // Each non-ASCII run in its own tspan's list, where it is drawn.
        for run in line.runs.iter().filter(|run| !run.text.is_ascii()) {
            let measured = measure_line(
                &SET,
                &run.text,
                run.font_size,
                &run.family,
                run.weight,
                false,
            );
            let drawn = run.drawn_width();
            let diff = (measured - drawn).abs();
            max_run = max_run.max(diff);
            runs += 1;
            if diff > 1.0 {
                failures.push(format!(
                    "{}: run {:?} at {}px w{} in [{}]: measured {measured:.2}, drawn {drawn:.2}",
                    r.name, run.text, run.font_size, run.weight, run.family
                ));
            }
        }
    }
    println!(
        "{lines} non-ASCII lines, max |measured - drawn| = {max_line:.4}px; \
         {runs} non-ASCII runs, max {max_run:.4}px"
    );
    assert!(lines >= 300, "only {lines} non-ASCII lines read");
    assert_no_failures("measured = drawn width", failures);
}

#[test]
fn every_non_ascii_run_is_in_a_tspan_or_primary_face() {
    let failures = RENDERED
        .iter()
        .flat_map(|r| r.misdrawn_runs.iter().cloned())
        .collect();
    assert_no_failures("non-ASCII runs", failures);
}

#[test]
fn withheld_fonts_warn_and_strict_errors() {
    for name in ["km/flowchart", "ja/flowchart"] {
        let fixture = fixtures().into_iter().find(|f| f.name == name).unwrap();
        let lenient = RenderOptions::default().with_fonts(noto_sans_only());
        let output = render_with_warnings(&fixture.source, lenient.clone()).unwrap();
        assert!(!output.warnings.is_empty(), "{name}: no warning");
        let err = render_with_warnings(&fixture.source, lenient.with_strict_fonts(true))
            .expect_err("strict fonts must fail");
        let err = err
            .downcast_ref::<MissingGlyphsError>()
            .unwrap_or_else(|| panic!("{name}: {err}"));
        assert_eq!(err.warnings, output.warnings, "{name}");
    }
}

/// Overlap or overflow under this many px is not a failure: antialiasing,
/// and a 1.5 em line pitch that leaves Khmer ink (about 1.52 em) touching.
const INK_TOLERANCE: f32 = 1.0;

/// The ink-box gate. For every non-ASCII line of every fixture, the union of
/// its glyph outline boxes (usvg's layouted glyphs, mapped to the canvas):
///
/// * lies inside every shape it overlaps: a label inside its node, note,
///   bar or cell is fine, a label running over a box edge (a kanban card, a
///   group box, the pie) is not. Shapes are the boxes of filled paths and
///   closed outlines; edges (open strokes) and shapes under 150 px²
///   (arrowheads, dots) are not shapes;
/// * overlaps no other line's ink box, in its own label or another;
/// * stays on the canvas.
///
/// Which shape a label belongs to is not known across 23 renderers, so "the
/// shape it labels" is every shape its ink touches. Rotated text and
/// rotated shapes (gitgraph's commit labels) are skipped: their axis-aligned
/// boxes are not their ink.
#[test]
fn non_ascii_ink_stays_inside_its_shapes_and_clear_of_other_text() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for r in RENDERED.iter() {
        let lines: Vec<(&Line, Ink)> = r
            .labels
            .iter()
            .flat_map(|label| &label.lines)
            .filter_map(|line| line.ink().map(|ink| (line, ink)))
            .collect();
        let (width, height) = r.canvas;
        for (i, (line, ink)) in lines.iter().enumerate() {
            if line.text.is_ascii() {
                continue;
            }
            checked += 1;
            let t = INK_TOLERANCE;
            if ink.x0 < -t || ink.y0 < -t || ink.x1 > width + t || ink.y1 > height + t {
                failures.push(format!(
                    "{}: {:?} ink {ink:?} leaves the {width}x{height} canvas",
                    r.name, line.text
                ));
            }
            for shape in &r.shapes {
                let (dx, dy) = ink.overlap(*shape);
                let crosses = dx > t && dy > t && !ink.inside(*shape, t) && !shape.inside(*ink, t);
                if crosses {
                    failures.push(format!(
                        "{}: {:?} ink {ink:?} crosses the edge of a shape {shape:?}",
                        r.name, line.text
                    ));
                }
            }
            for (j, (other, other_ink)) in lines.iter().enumerate() {
                if i == j || (j < i && !other.text.is_ascii()) {
                    continue;
                }
                let (dx, dy) = ink.overlap(*other_ink);
                if dx > t && dy > t {
                    failures.push(format!(
                        "{}: {:?} and {:?} overlap by {dx:.1}x{dy:.1}px",
                        r.name, line.text, other.text
                    ));
                }
            }
        }
    }
    println!("{checked} non-ASCII lines checked for ink overlap");
    assert!(checked >= 300, "only {checked} non-ASCII lines checked");
    assert_no_failures("ink boxes", failures);
}
