//! How wide one line of text is.
//!
//! [`measure_line`] is the one measurer behind `text_width`:
//!
//! * an ASCII line measures exactly as the crate always has: the calibrated
//!   estimate under `fast_metrics`, else the legacy measurer's ASCII advance
//!   table, else the calibrated estimate;
//! * any other line, with U+200B removed and whitespace normalised as the SVG
//!   draws it, is split into resolved runs ([`resolve_runs`]). A run with a
//!   face is shaped with HarfRust ([`shape_width`]); a run no face covers
//!   costs one em per grapheme, its whitespace excluded.
//!
//! `fast_metrics` only changes ASCII lines. Measuring records no warnings;
//! [`note_missing_glyphs`] records a [`RenderWarning::MissingGlyphs`] per
//! uncovered run of a line that will be drawn.

use std::borrow::Cow;
use std::ops::Range;

use fontdb::ID;

use crate::text::fonts::FontSet;
use crate::text::resolve::{is_neutral, resolve_runs};
use crate::text::scope::record_warning;
use crate::text::script::{label_hint, script_name, script_of};
use crate::text::segment::grapheme_boundaries;
use crate::text::shape::shape_width;
use crate::text::width::fallback_text_width;
use crate::warnings::RenderWarning;

/// CSS `font-weight: normal`.
pub(crate) const NORMAL_WEIGHT: u16 = 400;

/// A CSS `font-weight` value as a number: `normal` 400, `bold` 700, a number
/// as written (clamped to 1–1000), `bolder` 700 and `lighter` 300 (relative
/// to normal); anything else, or an empty value, is 400.
pub(crate) fn css_font_weight(value: &str) -> u16 {
    match value.trim().to_ascii_lowercase().as_str() {
        "bold" | "bolder" => 700,
        "lighter" => 300,
        other => other
            .parse::<f32>()
            .ok()
            .filter(|n| n.is_finite())
            .map_or(NORMAL_WEIGHT, |n| n.clamp(1.0, 1000.0).round() as u16),
    }
}

/// The width in px of `line` set in `font_family` at `font_size` px and CSS
/// font `weight` (400 normal, 700 bold) with the faces of `fonts`. See the
/// [module docs](self) for the rules; `weight` only changes non-ASCII lines.
///
/// This records no warnings: layout measures many trial lines while
/// wrapping. Callers that know a line will be drawn call
/// [`note_missing_glyphs`] for it.
pub fn measure_line(
    fonts: &FontSet,
    line: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> f32 {
    if line.is_ascii() {
        return ascii_width(fonts, line, font_size, font_family, fast_metrics);
    }
    let line = normalize_non_ascii(line);
    if line.is_ascii() {
        return ascii_width(fonts, &line, font_size, font_family, fast_metrics);
    }
    measured_runs(fonts, &line, font_size, font_family, weight)
        .iter()
        .fold(0.0, |width, run| width + run.width)
}

/// One run of a non-ASCII line, drawn with one face, and its width.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MeasuredRun {
    /// Byte range in the normalised line.
    pub range: Range<usize>,
    /// The face, or `None` when no face in the set covers the run.
    pub face: Option<ID>,
    /// The face's family name, when resolved.
    pub family: Option<String>,
    /// The run's width in px: shaped with its face, or one em per grapheme
    /// (whitespace excluded) when unresolved.
    pub width: f32,
}

/// The runs of `line`, which is already normalised ([`normalize_non_ascii`]),
/// with their widths. [`measure_line`] of a non-ASCII line is the sum of
/// these widths, in order.
pub(crate) fn measured_runs(
    fonts: &FontSet,
    line: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
) -> Vec<MeasuredRun> {
    resolve_runs(fonts, line, font_family, weight)
        .into_iter()
        .map(|run| {
            let text = &line[run.range.clone()];
            let width = if font_size <= 0.0 {
                0.0
            } else {
                match run.face {
                    Some(face) => shape_width(fonts, face, text, font_size),
                    None => non_neutral_graphemes(text).len() as f32 * font_size,
                }
            };
            MeasuredRun {
                range: run.range,
                face: run.face,
                family: run.family,
                width,
            }
        })
        .collect()
}

/// Record one [`RenderWarning::MissingGlyphs`] per run of `line` that no face
/// of `fonts` covers, in the current scope. `text` is the line as measured
/// (U+200B removed, whitespace normalised); `script` is the script of the
/// run's first non-whitespace grapheme. ASCII lines are never checked.
pub(crate) fn note_missing_glyphs(fonts: &FontSet, line: &str, font_family: &str, weight: u16) {
    if line.is_ascii() {
        return;
    }
    let line = normalize_non_ascii(line);
    if line.is_ascii() {
        return;
    }
    let hint = label_hint(&line);
    for run in resolve_runs(fonts, &line, font_family, weight) {
        if run.face.is_some() {
            continue;
        }
        if let Some(first) = non_neutral_graphemes(&line[run.range]).first() {
            record_warning(RenderWarning::MissingGlyphs {
                text: line.to_string(),
                script: script_name(script_of(first, hint)).to_string(),
                element_id: None,
            });
        }
    }
}

/// `line` without its U+200B characters.
pub(crate) fn strip_zero_width_spaces(line: &str) -> Cow<'_, str> {
    if line.contains('\u{200B}') {
        Cow::Owned(line.replace('\u{200B}', ""))
    } else {
        Cow::Borrowed(line)
    }
}

/// A non-ASCII line as the SVG draws it: U+200B removed, tab, CR and LF
/// turned into spaces, and runs of spaces collapsed to one (default
/// `xml:space` handling). Lines arrive trimmed, so nothing is trimmed here.
pub(crate) fn normalize_non_ascii(line: &str) -> Cow<'_, str> {
    let stripped = strip_zero_width_spaces(line);
    let needs_work = stripped.contains(['\t', '\r', '\n']) || stripped.contains("  ");
    if !needs_work {
        return stripped;
    }
    let mut out = String::with_capacity(stripped.len());
    for ch in stripped.chars() {
        let ch = if matches!(ch, '\t' | '\r' | '\n') {
            ' '
        } else {
            ch
        };
        if ch == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(ch);
    }
    Cow::Owned(out)
}

/// The crate's original measurement of an ASCII line, unchanged.
fn ascii_width(
    fonts: &FontSet,
    text: &str,
    font_size: f32,
    font_family: &str,
    fast_metrics: bool,
) -> f32 {
    if fast_metrics {
        return fallback_text_width(text, font_size);
    }
    if text.is_empty() || font_size <= 0.0 {
        return 0.0;
    }
    fonts
        .legacy_measure_ascii(text, font_size, font_family)
        .unwrap_or_else(|| fallback_text_width(text, font_size))
}

/// The grapheme clusters of `text` that are not whitespace or U+200B.
fn non_neutral_graphemes(text: &str) -> Vec<&str> {
    grapheme_boundaries(text)
        .windows(2)
        .map(|pair| &text[pair[0]..pair[1]])
        .filter(|grapheme| !is_neutral(grapheme))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::{repo_path, test_font_set};
    use crate::text::width::text_width;
    use std::sync::Arc;

    const KHMER_FONT: &str = "assets/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf";

    /// `text_width` as it was before `measure_line`, verbatim.
    fn legacy_text_width(
        fonts: &FontSet,
        text: &str,
        font_size: f32,
        font_family: &str,
        fast_metrics: bool,
    ) -> f32 {
        if fast_metrics && text.is_ascii() {
            return fallback_text_width(text, font_size);
        }
        let measured = if text.is_empty() || font_size <= 0.0 {
            Some(0.0)
        } else {
            fonts.legacy_measure_ascii(text, font_size, font_family)
        };
        measured.unwrap_or_else(|| fallback_text_width(text, font_size))
    }

    /// Up to 50 distinct node and edge labels from the flowchart fixtures.
    fn flowchart_labels() -> Vec<String> {
        let label = regex::Regex::new(r#"[\[\(\{|"]+([^\]\)\}|"]+)[\]\)\}|"]+"#).unwrap();
        let mut paths: Vec<_> = std::fs::read_dir(repo_path("tests/fixtures/flowchart"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "mmd"))
            .collect();
        paths.sort();
        let mut labels: Vec<String> = Vec::new();
        for path in paths {
            let source = std::fs::read_to_string(path).unwrap();
            for caps in label.captures_iter(&source) {
                let text = caps[1].trim().to_string();
                if !text.is_empty() && !labels.contains(&text) {
                    labels.push(text);
                }
            }
        }
        labels.truncate(50);
        labels
    }

    #[test]
    fn ascii_measurement_is_unchanged() {
        let labels = flowchart_labels();
        assert_eq!(labels.len(), 50, "{labels:?}");
        let theme = crate::theme::Theme::mermaid_default().font_family;
        for set in [test_font_set(), FontSet::default_set()] {
            for label in &labels {
                assert!(label.is_ascii());
                for family in [theme.as_str(), "sans-serif", "Arial"] {
                    for (size, fast) in [(16.0, false), (16.0, true), (12.5, false)] {
                        let expected = legacy_text_width(&set, label, size, family, fast);
                        let measured = measure_line(&set, label, size, family, 400, fast);
                        assert_eq!(measured.to_bits(), expected.to_bits(), "{label:?}");
                        let (scoped, _) = with_font_set(Arc::clone(&set), || {
                            text_width(label, size, family, fast)
                        });
                        assert_eq!(scoped.to_bits(), expected.to_bits(), "{label:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn khmer_coeng_cluster_is_narrower_than_codepoint_sum() {
        let text = "ប្រព័ន្ធ";
        let data = std::fs::read(repo_path(KHMER_FONT)).unwrap();
        let face = ttf_parser::Face::parse(&data, 0).unwrap();
        let units: u32 = text
            .chars()
            .map(|ch| {
                let glyph = face.glyph_index(ch).expect("Noto Sans Khmer covers it");
                u32::from(face.glyph_hor_advance(glyph).unwrap_or(0))
            })
            .sum();
        let codepoint_sum = units as f32 * 16.0 / f32::from(face.units_per_em());
        let measured = measure_line(&test_font_set(), text, 16.0, "sans-serif", 400, false);
        assert!(measured > 0.0);
        assert!(
            measured < codepoint_sum,
            "shaped {measured} should be narrower than {codepoint_sum}"
        );
    }

    #[test]
    fn unresolved_text_is_one_em_per_grapheme_and_warns() {
        let set = Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(repo_path("tests/fonts/NotoSans"))
                .build(),
        );
        // Two Khmer graphemes; the space and U+200B cost nothing. Measuring
        // alone records nothing; noting the line records one warning.
        let (width, warnings) = with_font_set(Arc::clone(&set), || {
            measure_line(&set, "ក ខ\u{200B}", 16.0, "sans-serif", 400, false)
        });
        assert_eq!(width, 32.0);
        assert!(warnings.is_empty(), "{warnings:?}");
        let ((), warnings) = with_font_set(Arc::clone(&set), || {
            note_missing_glyphs(&set, "ក ខ\u{200B}", "sans-serif", 400);
            note_missing_glyphs(&set, "ascii only", "sans-serif", 400);
        });
        assert_eq!(
            warnings,
            [RenderWarning::MissingGlyphs {
                text: "ក ខ".to_string(),
                script: "Khmer".to_string(),
                element_id: None,
            }]
        );
        // A coeng cluster is one grapheme.
        let (width, warnings) = with_font_set(Arc::clone(&set), || {
            measure_line(&set, "ក្រ", 10.0, "sans-serif", 400, true)
        });
        assert_eq!(width, 10.0);
        assert!(warnings.is_empty());
    }

    #[test]
    fn whitespace_is_measured_as_drawn() {
        let set = test_font_set();
        let measure = |text: &str| measure_line(&set, text, 16.0, "sans-serif", 400, false);
        let single = measure("ក ខ");
        assert!(single > measure("កខ"));
        for text in ["ក\tខ", "ក  ខ", "ក\r\nខ", "ក \u{200B} ខ", "ក\t \tខ"] {
            assert_eq!(measure(text), single, "{text:?}");
        }
        assert_eq!(normalize_non_ascii("ក\t\n ខ"), "ក ខ");
        assert!(matches!(normalize_non_ascii("ក ខ"), Cow::Borrowed(_)));
    }

    #[test]
    fn zero_width_space_measures_zero() {
        let set = test_font_set();
        let measure = |text: &str| measure_line(&set, text, 16.0, "sans-serif", 400, false);
        assert_eq!(measure("ក\u{200B}ខ"), measure("កខ"));
        assert!(measure("កខ") > 0.0);
        assert_eq!(measure("a\u{200B}b"), measure("ab"));
        assert_eq!(measure("\u{200B}"), 0.0);
    }

    #[test]
    fn fast_metrics_changes_ascii_only() {
        let set = test_font_set();
        for text in ["ប្រព័ន្ធ", "ចូល login", "漢字とかな"] {
            let slow = measure_line(&set, text, 16.0, "sans-serif", 400, false);
            let fast = measure_line(&set, text, 16.0, "sans-serif", 400, true);
            assert_eq!(slow.to_bits(), fast.to_bits(), "{text}");
        }
        let slow = measure_line(&set, "login", 16.0, "sans-serif", 400, false);
        let fast = measure_line(&set, "login", 16.0, "sans-serif", 400, true);
        assert_ne!(slow, fast);
    }
}
