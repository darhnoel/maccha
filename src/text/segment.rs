//! Text segmentation with `icu_segmenter`.
//!
//! * [`grapheme_boundaries`]: extended grapheme clusters (UAX #29);
//! * [`cluster_boundaries`]: the units a line may be split into when no line
//!   break opportunity fits: grapheme clusters, with a Khmer coeng kept with
//!   the consonant it subscripts;
//! * [`line_break_opportunities`]: UAX #14 line breaking, with dictionary
//!   word breaks for Khmer, Lao, Thai and Burmese, plus a break after every
//!   U+200B, minus the Khmer breaks [`khmer_keeps_together`] forbids.

use std::sync::LazyLock;

use icu_segmenter::options::LineBreakOptions;
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter, LineSegmenterBorrowed};

/// U+17D2 KHMER SIGN COENG: the next consonant is written below this one.
const KHMER_COENG: char = '\u{17D2}';

/// The UAX #14 segmenter (default options: strict) with compiled
/// dictionaries for the scripts written without spaces. Dictionary
/// segmentation is deterministic across platforms; see
/// `docs/text-pipeline.md`.
static LINE_SEGMENTER: LazyLock<LineSegmenterBorrowed<'static>> =
    LazyLock::new(|| LineSegmenter::new_dictionary(LineBreakOptions::default()));

/// Extended grapheme cluster boundaries as byte offsets, including 0 and
/// `text.len()`. An empty string gives `[0]`.
pub(crate) fn grapheme_boundaries(text: &str) -> Vec<usize> {
    GraphemeClusterSegmenter::new().segment_str(text).collect()
}

/// [`grapheme_boundaries`] without the boundaries that directly follow
/// U+17D2 KHMER SIGN COENG: a Khmer reader never accepts a break after a
/// coeng. ICU 2.4 already keeps `ប្រ` whole; the rule guards other data
/// versions and the cases ICU still splits, such as a coeng before a
/// non-Khmer character. Includes 0 and `text.len()`; an empty string gives
/// `[0]`.
pub(crate) fn cluster_boundaries(text: &str) -> Vec<usize> {
    let mut boundaries = grapheme_boundaries(text);
    boundaries.retain(|&offset| {
        offset == 0 || offset == text.len() || !text[..offset].ends_with(KHMER_COENG)
    });
    boundaries
}

/// The number of segments [`cluster_boundaries`] splits `text` into: 0 for
/// an empty string.
pub(crate) fn cluster_count(text: &str) -> usize {
    cluster_boundaries(text).len() - 1
}

/// The visible length of a label, for width and length heuristics: the
/// `chars()` count of an ASCII string (so ASCII output never changes, even
/// for a `\r\n`) and the [`cluster_count`] of anything else, where a coeng
/// cluster such as `ប្រ` is three chars but one visible unit.
pub(crate) fn label_len(text: &str) -> usize {
    if text.is_ascii() {
        text.chars().count()
    } else {
        cluster_count(text)
    }
}

/// UAX #14 line break opportunities as byte offsets, excluding 0 and
/// including `text.len()` (an empty string has none). Sorted, without
/// duplicates. The offset after every U+200B is one, whatever the rules say
/// about the next character.
pub(crate) fn line_break_opportunities(text: &str) -> Vec<usize> {
    let mut breaks: Vec<usize> = LINE_SEGMENTER
        .segment_str(text)
        .filter(|&offset| offset > 0)
        .collect();
    breaks.extend(
        text.match_indices('\u{200B}')
            .map(|(offset, zwsp)| offset + zwsp.len()),
    );
    breaks.sort_unstable();
    breaks.dedup();
    let ends: Vec<usize> = breaks.clone();
    breaks
        .into_iter()
        .zip(ends.iter().skip(1).copied().chain([text.len()]))
        .filter(|&(offset, next)| {
            offset == text.len()
                || text[..offset].ends_with('\u{200B}')
                || !khmer_keeps_together(text, offset, next)
        })
        .map(|(offset, _)| offset)
        .collect()
}

/// U+17A2 KHMER LETTER QA (អ): it carries a word-initial vowel and never
/// closes a syllable.
const KHMER_A: char = '\u{17A2}';

/// U+1780–U+17A2: the Khmer consonants.
fn is_khmer_consonant(c: char) -> bool {
    ('\u{1780}'..='\u{17A2}').contains(&c)
}

/// U+17B6–U+17D1, U+17D3, U+17DD: Khmer dependent vowels and signs (not
/// the coeng).
fn is_khmer_vowel_or_sign(c: char) -> bool {
    ('\u{17B6}'..='\u{17D1}').contains(&c) || c == '\u{17D3}' || c == '\u{17DD}'
}

/// U+1780–U+17B3: Khmer consonants and independent vowels.
fn is_khmer_letter(c: char) -> bool {
    ('\u{1780}'..='\u{17B3}').contains(&c)
}

/// U+17E0–U+17E9: Khmer digits.
fn is_khmer_digit(c: char) -> bool {
    ('\u{17E0}'..='\u{17E9}').contains(&c)
}

/// Whether `cluster` is Khmer consonants only, with no vowel or sign: a
/// consonant, then any coeng + consonant pairs (`ម`, `ព្ទ`).
fn is_bare_consonant_cluster(cluster: &str) -> bool {
    let mut chars = cluster.chars();
    if !chars.next().is_some_and(is_khmer_consonant) {
        return false;
    }
    loop {
        match chars.next() {
            None => return true,
            Some(KHMER_COENG) if chars.next().is_some_and(is_khmer_consonant) => {}
            Some(_) => return false,
        }
    }
}

/// Whether a line must not start at `offset` of `text`, a cluster boundary,
/// where the piece that would start the line runs to `end` (the next break
/// opportunity, or the end of an overlong segment). Khmer only:
///
/// * a final consonant stays with its syllable. ICU's dictionary sometimes
///   breaks a syllable's final off (`…តា | មទូ…` for `តាម ទូរស័ព្ទ`), which
///   a Khmer reader sees as a misspelling. A cluster of bare consonants (no
///   vowel or sign: `ម`, `ព្ទ`) never starts a line when it is the whole
///   piece, nor a lone bare consonant after a vowel or sign and before
///   another consonant: there it can only be the previous syllable's final;
/// * a bare `អ` (no vowel or sign) never ends a line: it carries the vowel
///   of the syllable after it and is never a final, so the dictionary's
///   `ពីអ | តិថិជន` (for `ពី អតិថិជន`) is wrong;
/// * a number in Khmer digits stays with the word after it (`៥ នាទី`).
pub(crate) fn khmer_keeps_together(text: &str, offset: usize, end: usize) -> bool {
    let (before, after) = text.split_at(offset);
    // The last cluster before the break is a bare អ.
    let last_cluster_start = cluster_boundaries(before).iter().rev().nth(1).copied();
    if before.ends_with(KHMER_A) && last_cluster_start == Some(offset - KHMER_A.len_utf8()) {
        return true;
    }
    if before
        .trim_end_matches(' ')
        .chars()
        .next_back()
        .is_some_and(is_khmer_digit)
        && after.chars().next().is_some_and(is_khmer_letter)
    {
        return true;
    }
    let clusters = cluster_boundaries(after);
    let Some(&first_end) = clusters.get(1) else {
        return false;
    };
    let first = &after[..first_end];
    if !is_bare_consonant_cluster(first) {
        return false;
    }
    if text[offset..end.max(offset)].trim_end() == first {
        return true;
    }
    first.chars().count() == 1
        && before
            .chars()
            .next_back()
            .is_some_and(is_khmer_vowel_or_sign)
        && after[first_end..]
            .chars()
            .next()
            .is_some_and(is_khmer_consonant)
}

/// Whether a line of `text[start..end]`, a segment too wide to fit on a
/// line of its own, may end at `offset`, a cluster boundary inside it.
///
/// UAX #14 forbids breaks inside words and around punctuation alike; this
/// keeps only the punctuation rules. It asks the segmenter whether
/// `text[offset..end]` may start a line and `text[start..offset]` may end
/// one, each next to an ideograph (class ID, which allows a break next to a
/// letter, digit or ideograph). So `か？` stays whole, as do `ちょ` (strict
/// small kana) and `「明`, while a long Khmer or Latin word may be split
/// between any two clusters, except where [`khmer_keeps_together`] keeps a
/// Khmer final with its syllable.
pub(crate) fn may_split_overlong(text: &str, start: usize, offset: usize, end: usize) -> bool {
    breaks_between(&text[start..offset], PROBE)
        && breaks_between(PROBE, &text[offset..end])
        && !khmer_keeps_together(text, offset, end)
}

/// An ideograph, line break class ID.
const PROBE: &str = "\u{56FD}";

/// Whether the segmenter breaks between `left` and `right` in `left + right`.
fn breaks_between(left: &str, right: &str) -> bool {
    let joined = format!("{left}{right}");
    LINE_SEGMENTER
        .segment_str(&joined)
        .any(|offset| offset == left.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grapheme_boundaries_include_both_ends() {
        assert_eq!(grapheme_boundaries(""), [0]);
        assert_eq!(grapheme_boundaries("ab"), [0, 1, 2]);
        // e + combining acute is one cluster; the emoji with its skin tone
        // modifier is another.
        assert_eq!(grapheme_boundaries("e\u{301}👍🏽"), [0, 3, 11]);
        // Khmer: ក + ា is one cluster.
        assert_eq!(grapheme_boundaries("កា"), [0, 6]);
    }

    #[test]
    fn cluster_boundaries_keep_coeng_with_the_next_consonant() {
        // ICU already keeps ប្រ (ប + coeng + រ) whole.
        assert_eq!(cluster_boundaries("ប្រ"), [0, 9]);
        // ប្រ + ព័ + ន្ធ
        assert_eq!(cluster_boundaries("ប្រព័ន្ធ"), [0, 9, 15, 24]);
        assert_eq!(cluster_boundaries(""), [0]);
        assert_eq!(cluster_boundaries("ab"), [0, 1, 2]);
        // Where ICU does break after a coeng, the boundary goes.
        assert_eq!(grapheme_boundaries("ក្a"), [0, 6, 7]);
        assert_eq!(cluster_boundaries("ក្a"), [0, 7]);
        // A trailing coeng has nothing to join: the end stays.
        assert_eq!(cluster_boundaries("ក្"), [0, 6]);
    }

    #[test]
    fn overlong_split_keeps_punctuation_rules_only() {
        let split = |text: &str, offset: usize| may_split_overlong(text, 0, offset, text.len());
        // No line starts with ？ or a small kana, none ends with 「.
        assert!(!split("か？", 3));
        assert!(!split("ちょ", 3));
        assert!(!split("「明", 3));
        // Letters of one word may be split.
        assert!(split("ab", 1));
        assert!(split("ប្រព័ន្ធ", 9));
        assert!(split("ちと", 3));
    }

    #[test]
    fn cluster_count_counts_khmer_clusters() {
        assert_eq!(cluster_count("ប្រព័ន្ធ"), 3);
        assert_eq!("ប្រព័ន្ធ".chars().count(), 8);
        assert_eq!(cluster_count("plain ascii"), "plain ascii".chars().count());
    }

    #[test]
    fn label_len_keeps_ascii_chars_and_counts_clusters_otherwise() {
        assert_eq!(label_len("a\r\nb"), 4);
        assert_eq!(cluster_count("a\r\nb"), 3);
        assert_eq!(label_len(""), 0);
        assert_eq!(label_len("ប្រព័ន្ធ"), 3);
    }

    #[test]
    fn cluster_count_counts_segments() {
        assert_eq!(cluster_count(""), 0);
        assert_eq!(cluster_count("ab"), 2);
        assert_eq!(cluster_count("ប្រព័ន្ធ"), 3);
        assert_eq!(cluster_count("e\u{301}👍🏽"), 2);
    }

    #[test]
    fn line_break_opportunities_exclude_start_and_include_end() {
        assert_eq!(line_break_opportunities(""), Vec::<usize>::new());
        assert_eq!(line_break_opportunities("ab cd"), [3, 5]);
        // No break before the question mark.
        let ja = "ますか？";
        assert_eq!(line_break_opportunities(ja), [3, 6, ja.len()]);
        // Dictionary word breaks for Khmer.
        let km = "អ្នកប្រើប្រាស់ចូលប្រព័ន្ធ";
        let breaks = line_break_opportunities(km);
        assert_eq!(*breaks.last().unwrap(), km.len());
        assert!(breaks.len() >= 3, "{breaks:?}");
    }

    #[test]
    fn line_break_opportunities_follow_every_zero_width_space() {
        // Inside one dictionary word, U+200B still opens a break.
        let text = "ប្រ\u{200B}ព័ន្ធ";
        let after = "ប្រ\u{200B}".len();
        assert!(line_break_opportunities(text).contains(&after));
        assert_eq!(line_break_opportunities("\u{200B}"), [3]);
        let breaks = line_break_opportunities("a\u{200B}\u{200B}b");
        assert_eq!(breaks, [4, 7, 8]);
    }

    /// The text between consecutive break opportunities.
    fn segments(text: &str) -> Vec<&str> {
        let mut start = 0;
        line_break_opportunities(text)
            .into_iter()
            .map(|end| {
                let piece = &text[start..end];
                start = end;
                piece
            })
            .collect()
    }

    #[test]
    fn a_khmer_final_consonant_never_starts_a_line() {
        // In this context ICU's dictionary breaks `តា|មទូ|រស័|ព្ទ`: each
        // break leaves a final consonant (ម, រ) or a final cluster (ព្ទ) at
        // the start of a line.
        let text = "ទទួលការបញ្ជាទិញពីអតិថិជនតាមទូរស័ព្ទ";
        let breaks = line_break_opportunities(text);
        let word = text.find("តាមទូរស័ព្ទ").unwrap();
        for before in ["តា", "តាមទូ", "តាមទូរស័"] {
            let offset = word + before.len();
            assert!(
                !breaks.contains(&offset),
                "break after {before}: {:?}",
                segments(text)
            );
        }
        assert!(
            segments(text).iter().any(|s| s.ends_with("តាមទូរស័ព្ទ")),
            "{:?}",
            segments(text)
        );
        // Standalone, the dictionary already keeps the words whole.
        assert_eq!(segments("តាមទូរស័ព្ទ"), ["តាម", "ទូរស័ព្ទ"]);
        // A lone consonant segment is never a line of its own.
        assert!(!segments(text).iter().any(|s| cluster_count(s.trim()) == 1));
    }

    #[test]
    fn a_bare_khmer_a_never_ends_a_line() {
        // អ carries an initial vowel and never closes a syllable, so the
        // dictionary's `ពីអ | តិថិជន` (for `ពី អតិថិជន`) is wrong.
        let text = "ទទួលការបញ្ជាទិញពីអតិថិជនតាមទូរស័ព្ទ";
        let after_a = text.find("អតិថិ").unwrap() + "អ".len();
        assert!(
            !line_break_opportunities(text).contains(&after_a),
            "{:?}",
            segments(text)
        );
        assert!(!may_split_overlong(text, 0, after_a, text.len()));
        // A cluster with អ and a vowel is a syllable of its own: `អា|...`.
        assert!(!khmer_keeps_together("អាការ", "អា".len(), "អាការ".len()));
    }

    #[test]
    fn a_khmer_number_stays_with_its_unit() {
        let text = "ក្នុងរយៈពេល ៥ នាទី";
        assert_eq!(segments(text), ["ក្នុងរយៈពេល ", "៥ នាទី"]);
        // Latin digits and words are not Khmer: UAX #14 decides.
        assert_eq!(segments("in 5 minutes"), ["in ", "5 ", "minutes"]);
    }

    #[test]
    fn zero_width_space_still_breaks_before_a_final_consonant() {
        let text = "តា\u{200B}មទូ";
        assert!(line_break_opportunities(text).contains(&"តា\u{200B}".len()));
    }

    #[test]
    fn overlong_splits_keep_khmer_finals() {
        let text = "តាមទូរស័ព្ទ";
        let split = |offset: usize| may_split_overlong(text, 0, offset, text.len());
        // Not before ម (after តា), ព្ទ (after ស័) or រ (after ទូ).
        assert!(!split("តា".len()));
        assert!(!split("តាមទូ".len()));
        assert!(!split("តាមទូរស័".len()));
        // Between words, or between onset clusters, it may.
        assert!(split("តាម".len()));
        assert!(split("តាមទូរ".len()));
    }
}
