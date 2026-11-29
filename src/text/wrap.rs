//! Line wrapping.
//!
//! [`wrap`] fills lines greedily over [`line_break_opportunities`] (UAX #14,
//! with dictionary word breaks for Khmer), measuring each candidate line
//! with [`measure_line`]. A segment too wide for a line of its own is split
//! at [`cluster_boundaries`], never inside a cluster and never where UAX #14
//! keeps punctuation with its neighbour ([`may_split_overlong`]). Every line
//! is trimmed of whitespace and has its U+200B removed.
//!
//! An ASCII line takes the original word-then-char wrapper
//! (`width::wrap_line_ascii`) instead, unchanged, as it does in layout.

use crate::text::fonts::FontSet;
use crate::text::measure::{measure_line, strip_zero_width_spaces};
use crate::text::segment::{cluster_boundaries, line_break_opportunities, may_split_overlong};
use crate::text::width::wrap_line_ascii;

/// `line` broken into lines no wider than `max_width` px where possible,
/// measured with the faces of `fonts` at CSS font `weight`, exactly as
/// layout breaks it.
///
/// An ASCII line is wrapped as layout wraps it: whole when it fits,
/// otherwise split at whitespace, and an overlong word is chopped into the
/// longest fitting `char` prefixes. Weight does not change ASCII widths.
///
/// Any other line:
///
/// 1. A line that fits is returned whole, with U+200B removed.
/// 2. Otherwise each line takes the longest run of segments, from one line
///    break opportunity to another, that fits.
/// 3. A segment wider than `max_width` on its own is split at cluster
///    boundaries: the longest fitting prefix, at least one cluster per line.
/// 4. Whitespace around each break is trimmed and U+200B is removed from
///    every line.
///
/// Such a line with nothing but whitespace and U+200B gives one line,
/// trimmed and without U+200B (possibly empty). Measuring records no
/// warnings.
pub fn wrap(
    fonts: &FontSet,
    line: &str,
    max_width: f32,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> Vec<String> {
    if line.is_ascii() {
        return wrap_line_ascii(fonts, line, max_width, font_size, font_family, fast_metrics);
    }
    let wrapper = Wrapper {
        fonts,
        line,
        max_width,
        font_size,
        font_family,
        weight,
        fast_metrics,
    };
    let trimmed = wrapper.piece(0, line.len());
    if trimmed.is_empty() {
        return vec![trimmed];
    }
    let whole = strip_zero_width_spaces(line);
    if wrapper.width(&whole) <= max_width {
        return vec![whole.into_owned()];
    }
    let mut lines = Vec::new();
    let mut start = 0;
    for end in wrapper.break_offsets().into_iter().chain([line.len()]) {
        let piece = wrapper.piece(start, end);
        if !piece.is_empty() {
            lines.push(piece);
        }
        start = end;
    }
    if lines.is_empty() {
        lines.push(trimmed);
    }
    lines
}

/// One [`wrap`] call's inputs.
struct Wrapper<'a> {
    fonts: &'a FontSet,
    line: &'a str,
    max_width: f32,
    font_size: f32,
    font_family: &'a str,
    weight: u16,
    fast_metrics: bool,
}

impl Wrapper<'_> {
    /// `line[start..end]` as a line draws it: U+200B removed, whitespace
    /// trimmed.
    fn piece(&self, start: usize, end: usize) -> String {
        strip_zero_width_spaces(&self.line[start..end])
            .trim()
            .to_string()
    }

    fn width(&self, text: &str) -> f32 {
        measure_line(
            self.fonts,
            text,
            self.font_size,
            self.font_family,
            self.weight,
            self.fast_metrics,
        )
    }

    fn fits(&self, text: &str) -> bool {
        self.width(text) <= self.max_width
    }

    /// The byte offsets where lines end, excluding `line.len()`. Each is a
    /// cluster boundary: a line break opportunity, or a split inside an
    /// overlong segment.
    fn break_offsets(&self) -> Vec<usize> {
        let len = self.line.len();
        let clusters = cluster_boundaries(self.line);
        let opportunities: Vec<usize> = line_break_opportunities(self.line)
            .into_iter()
            .filter(|offset| clusters.binary_search(offset).is_ok())
            .collect();
        let mut breaks = Vec::new();
        let mut start = 0;
        while !self.piece(start, len).is_empty() {
            let mut best = None;
            let mut overflow = None;
            for &end in opportunities.iter().filter(|&&end| end > start) {
                let piece = self.piece(start, end);
                if piece.is_empty() {
                    continue;
                }
                if !self.fits(&piece) {
                    overflow = Some(end);
                    break;
                }
                best = Some(end);
            }
            let end = match (best, overflow) {
                (Some(end), _) => end,
                (None, Some(segment_end)) => self.split_overlong(start, segment_end, &clusters),
                (None, None) => len,
            };
            if end >= len || self.piece(end, len).is_empty() {
                break;
            }
            breaks.push(end);
            start = end;
        }
        breaks
    }

    /// Where the line starting at `start` ends inside the segment
    /// `line[start..segment_end]`, which does not fit on its own: the
    /// longest fitting prefix that ends at a cluster boundary where
    /// [`may_split_overlong`] allows it, else the shortest such prefix.
    fn split_overlong(&self, start: usize, segment_end: usize, clusters: &[usize]) -> usize {
        let mut shortest = None;
        let mut longest_fitting = None;
        for &end in clusters
            .iter()
            .filter(|&&end| end > start && end <= segment_end)
        {
            if end < segment_end && !may_split_overlong(self.line, start, end, segment_end) {
                continue;
            }
            let piece = self.piece(start, end);
            if piece.is_empty() {
                continue;
            }
            shortest.get_or_insert(end);
            if !self.fits(&piece) {
                break;
            }
            longest_fitting = Some(end);
        }
        longest_fitting.or(shortest).unwrap_or(segment_end)
    }
}

/// The byte offsets where [`wrap`] ends a line, excluding `line.len()`.
#[cfg(test)]
fn break_offsets(
    fonts: &FontSet,
    line: &str,
    max_width: f32,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> Vec<usize> {
    Wrapper {
        fonts,
        line,
        max_width,
        font_size,
        font_family,
        weight,
        fast_metrics,
    }
    .break_offsets()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::segment::cluster_count;
    use crate::text::test_support::{repo_path, test_font_set};

    const SIZE: f32 = 16.0;
    const FAMILY: &str = "sans-serif";

    fn lines_at(line: &str, max_width: f32) -> Vec<String> {
        wrap(&test_font_set(), line, max_width, SIZE, FAMILY, 400, true)
    }

    fn breaks_at(line: &str, max_width: f32) -> Vec<usize> {
        break_offsets(&test_font_set(), line, max_width, SIZE, FAMILY, 400, true)
    }

    fn width(line: &str) -> f32 {
        measure_line(&test_font_set(), line, SIZE, FAMILY, 400, true)
    }

    /// 16px to 200px in 4px steps.
    fn japanese_widths() -> impl Iterator<Item = f32> {
        (16..=200).step_by(4).map(|w| w as f32)
    }

    /// The text of `line` with whitespace and U+200B dropped: wrapping may
    /// only remove those.
    fn visible(line: &str) -> String {
        line.chars()
            .filter(|ch| !ch.is_whitespace() && *ch != '\u{200B}')
            .collect()
    }

    fn assert_keeps_text(line: &str, lines: &[String]) {
        assert_eq!(visible(&lines.concat()), visible(line), "{lines:?}");
    }

    /// Every run of non-ASCII characters in the `ja` fixtures.
    fn japanese_fixture_labels() -> Vec<String> {
        let dir = repo_path("tests/i18n/fixtures/ja");
        let mut labels = Vec::new();
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "mmd"))
            .collect();
        paths.sort();
        for path in paths {
            let source = std::fs::read_to_string(path).unwrap();
            let mut current = String::new();
            for ch in source.chars().chain(std::iter::once('\n')) {
                if ch.is_ascii() {
                    if !current.is_empty() {
                        labels.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(ch);
                }
            }
        }
        assert!(labels.len() >= 20, "{labels:?}");
        labels
    }

    #[test]
    fn japanese_never_breaks_before_question_mark() {
        let text = "この設定を保存しますか？";
        for max_width in japanese_widths() {
            let lines = lines_at(text, max_width);
            assert_keeps_text(text, &lines);
            for line in &lines {
                assert!(!line.starts_with('？'), "{max_width}px: {lines:?}");
            }
        }
        // The rule is not vacuous: the line does wrap at narrow widths.
        assert!(lines_at(text, 40.0).len() > 1);
    }

    #[test]
    fn japanese_kinsoku_set() {
        const NO_START: &str =
            "、。，．・：；？！ー」』）］｝〕〉》】ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ々";
        const NO_END: &str = "「『（［｛〔〈《【";
        for label in japanese_fixture_labels() {
            for max_width in japanese_widths() {
                let lines = lines_at(&label, max_width);
                assert_keeps_text(&label, &lines);
                for line in &lines {
                    let first = line.chars().next().unwrap();
                    let last = line.chars().last().unwrap();
                    assert!(
                        !NO_START.contains(first),
                        "{label} at {max_width}px starts a line with {first}: {lines:?}"
                    );
                    assert!(
                        !NO_END.contains(last),
                        "{label} at {max_width}px ends a line with {last}: {lines:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn khmer_cluster_never_split() {
        let text = "ប្រព័ន្ធ";
        let clusters = cluster_boundaries(text);
        for max_width in 1..=60 {
            let max_width = max_width as f32;
            for offset in breaks_at(text, max_width) {
                assert!(clusters.contains(&offset), "{max_width}px: {offset}");
            }
            let lines = lines_at(text, max_width);
            assert_keeps_text(text, &lines);
            for line in &lines {
                assert!(!line.ends_with('\u{17D2}'), "{max_width}px: {lines:?}");
            }
        }
        // Narrow widths do split the word, at its clusters.
        assert_eq!(lines_at(text, 1.0), ["ប្រ", "ព័", "ន្ធ"]);
    }

    #[test]
    fn khmer_breaks_on_word_boundaries() {
        let text = "អ្នកប្រើប្រាស់ចូលប្រព័ន្ធ";
        let opportunities = line_break_opportunities(text);
        let breaks = breaks_at(text, 80.0);
        assert!(!breaks.is_empty(), "the text is wider than 80px");
        for offset in &breaks {
            assert!(
                opportunities.contains(offset),
                "{offset}: {opportunities:?}"
            );
        }
        let lines = lines_at(text, 80.0);
        assert_keeps_text(text, &lines);
        assert!(lines.iter().all(|line| width(line) <= 80.0), "{lines:?}");
    }

    #[test]
    fn zero_width_space_forces_opportunity_and_is_removed() {
        // ប្រព័ន្ធ is one dictionary word; U+200B opens a break inside it.
        let text = "ប្រ\u{200B}ព័ន្ធ";
        let narrow = width("ប្រព័ន្ធ") - 1.0;
        assert_eq!(breaks_at(text, narrow), ["ប្រ\u{200B}".len()]);
        assert_eq!(lines_at(text, narrow), ["ប្រ", "ព័ន្ធ"]);
        // When the whole line fits, U+200B is still removed.
        assert_eq!(lines_at(text, 1000.0), ["ប្រព័ន្ធ"]);
        assert_eq!(lines_at("abc\u{200B}def", 1000.0), ["abcdef"]);
        let lines = lines_at("abc\u{200B}def", width("abcd"));
        assert_eq!(lines, ["abc", "def"]);
    }

    #[test]
    fn edge_inputs_do_not_panic() {
        let cases = [
            ("\u{200B}", ""),
            ("\u{200B} ", ""),
            ("\u{200B}ក", "ក"),
            ("ក\u{200B}", "ក"),
        ];
        for (input, expected) in cases {
            for max_width in [0.0, 1.0, 16.0, 1000.0] {
                assert_eq!(lines_at(input, max_width), [expected], "{input:?}");
            }
        }
    }

    /// What layout gets for `line`: `wrap_line_weighted` in `set`'s scope.
    fn layout_lines(set: &std::sync::Arc<FontSet>, line: &str, max_width: f32) -> Vec<String> {
        let (lines, _) = crate::text::with_font_set(std::sync::Arc::clone(set), || {
            crate::text::width::wrap_line_weighted(line, max_width, SIZE, FAMILY, 400, true)
        });
        lines
    }

    #[test]
    fn ascii_lines_wrap_exactly_as_layout_wraps_them() {
        let set = test_font_set();
        let line = "alpha-beta-gamma-delta epsilon";
        let max_width = width("alpha-beta-ga");
        let layout = layout_lines(&set, line, max_width);
        assert!(layout.len() > 1, "{layout:?}");
        assert!(
            layout.iter().all(|piece| !piece.ends_with('-')),
            "the ASCII wrapper does not break after a hyphen: {layout:?}"
        );
        for weight in [400, 700] {
            assert_eq!(
                wrap(&set, line, max_width, SIZE, FAMILY, weight, true),
                layout,
                "weight {weight}"
            );
        }
        for (ascii, max_width) in [("", 0.0), ("  ", 0.0), ("  ", 1000.0), ("a b", 1.0)] {
            assert_eq!(
                lines_at(ascii, max_width),
                layout_lines(&set, ascii, max_width),
                "{ascii:?} at {max_width}"
            );
        }
    }

    #[test]
    fn latin_with_combining_mark_and_emoji_stay_whole() {
        let text = "cafe\u{0301} au lait 👍🏽 ok";
        let clusters = cluster_boundaries(text);
        for max_width in 1..=200 {
            let max_width = max_width as f32;
            for offset in breaks_at(text, max_width) {
                assert!(clusters.contains(&offset), "{max_width}px: {offset}");
            }
            let lines = lines_at(text, max_width);
            assert_keeps_text(text, &lines);
            assert!(lines.iter().all(|line| !line.is_empty()), "{lines:?}");
            for line in &lines {
                assert!(!line.starts_with('\u{0301}'), "{lines:?}");
                assert!(!line.starts_with('\u{1F3FD}'), "{lines:?}");
            }
        }
        assert_eq!(lines_at(text, 1000.0), [text]);
    }

    #[test]
    fn overlong_khmer_word_falls_back_to_clusters() {
        // ប្រជាធិបតេយ្យ ("democracy", 6 clusters) and ឧស្សាហកម្ម
        // ("industry", 5 clusters) are single dictionary words, each wider
        // than 60px. Five of one and two of the other make 40 clusters with
        // no line break opportunity a 60px line can use.
        let text = format!("{}{}", "ប្រជាធិបតេយ្យ".repeat(5), "ឧស្សាហកម្ម".repeat(2));
        assert_eq!(cluster_count(&text), 40);
        let clusters = cluster_boundaries(&text);
        let opportunities = line_break_opportunities(&text);
        let mut start = 0;
        for &end in &opportunities {
            assert!(width(&text[start..end]) > 60.0, "{}", &text[start..end]);
            start = end;
        }
        let breaks = breaks_at(&text, 60.0);
        assert!(breaks.len() >= 7, "{breaks:?}");
        for offset in &breaks {
            assert!(clusters.contains(offset), "{offset}");
        }
        assert!(
            breaks.iter().any(|offset| !opportunities.contains(offset)),
            "some break falls inside a word: {breaks:?}"
        );
        let lines = lines_at(&text, 60.0);
        assert_keeps_text(&text, &lines);
        for line in &lines {
            assert!(!line.is_empty());
            assert!(!line.ends_with('\u{17D2}'), "{lines:?}");
            assert!(
                width(line) <= 60.0 || cluster_count(line) == 1,
                "{line} is {}px",
                width(line)
            );
        }
    }

    #[test]
    fn overlong_segment_does_not_break_before_closing_punctuation() {
        // か？ cannot be split; at 16px it overflows rather than starting a
        // line with ？.
        assert_eq!(lines_at("か？", 16.0), ["か？"]);
        // Latin inside a non-ASCII line still splits when it must.
        let lines = lines_at("abcdefghij中", 30.0);
        assert!(lines.len() > 2, "{lines:?}");
        assert_keeps_text("abcdefghij中", &lines);
    }

    /// At every width, `តាមទូរស័ព្ទ` never ends a line where the next starts
    /// with the final consonant of the line's last syllable: `តា | ម…`.
    /// (In `…ពីអតិថិជនតាមទូរស័ព្ទ` the dictionary itself segments
    /// `ជនតា | មទូ | រស័ | ព្ទ`; those breaks are the dictionary's and are
    /// kept, see `khmer_keeps_together`.)
    #[test]
    fn khmer_finals_stay_with_their_syllable_at_any_width() {
        let text = "តាមទូរស័ព្ទ";
        // Narrower than `ទូរស័ព្ទ`, that word must be split somewhere.
        let word = measure_line(&test_font_set(), "ទូរស័ព្ទ", SIZE, FAMILY, 400, true);
        for width in (4..400).step_by(3) {
            let lines = lines_at(text, width as f32);
            for pair in lines.windows(2) {
                let bad = (pair[0].ends_with("តា") && pair[1].starts_with('ម'))
                    || (width as f32 >= word
                        && ((pair[0].ends_with("ទូ") && pair[1].starts_with('រ'))
                            || pair[1].starts_with("ព្ទ")));
                assert!(!bad, "{text} at {width}px: {lines:?}");
            }
            assert_eq!(lines.concat(), text);
        }
    }

    /// Byte offsets inside `word` (exclusive of its ends) in `text`.
    fn inside(text: &str, word: &str) -> std::ops::Range<usize> {
        let start = text.find(word).unwrap();
        start + 1..start + word.len()
    }

    /// Where `lines` (of `text`, which has no spaces) break.
    fn line_ends(lines: &[String]) -> Vec<usize> {
        lines
            .iter()
            .scan(0, |end, line| {
                *end += line.len();
                Some(*end)
            })
            .collect()
    }

    /// Words that start with a bare consonant before another consonant
    /// (ធនាគារ, កម្ពុជា, សាកល) after a vowel-final word (នៅ, ពី) keep
    /// both the break before them and their own letters together.
    #[test]
    fn a_break_before_a_word_after_a_vowel_final_word_stays() {
        let breaks = line_break_opportunities("នៅធនាគារ");
        assert!(breaks.contains(&"នៅ".len()), "{breaks:?}");
    }

    #[test]
    fn cambodia_stays_whole_at_128px() {
        let text = "ពីធនាគារជាតិនៃកម្ពុជា";
        let lines = lines_at(text, 128.0);
        assert_eq!(lines.concat(), text);
        let cambodia = inside(text, "កម្ពុជា");
        assert!(
            !line_ends(&lines).iter().any(|e| cambodia.contains(e)),
            "{lines:?}"
        );
    }

    #[test]
    fn university_stays_whole_in_a_flowchart_label() {
        // A flowchart label wraps at the default width (22 average chars).
        let text = "ការងារការងារការងារពីធនាគារជាតិនៅសាកលវិទ្យាល័យ";
        let layout = crate::text::test_support::layout_with_test_fonts(&format!(
            "flowchart TD\n  N[\"{text}\"]\n"
        ));
        let lines = &layout.nodes["N"].label.lines;
        assert_eq!(lines.concat(), text);
        let university = inside(text, "សាកលវិទ្យាល័យ");
        assert!(
            !line_ends(lines).iter().any(|e| university.contains(e)),
            "{lines:?}"
        );
        assert_eq!(lines.len(), 2, "{lines:?}");
    }
}
