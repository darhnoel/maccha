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
    let after = |i: usize| breaks.get(i).copied().unwrap_or(text.len());
    (0..breaks.len())
        .filter(|&i| {
            let offset = breaks[i];
            offset == text.len()
                || text[..offset].ends_with('\u{200B}')
                || !khmer_keeps_together(text, offset, after(i + 1), after(i + 2))
        })
        .map(|i| breaks[i])
        .collect()
}

/// U+17A2 KHMER LETTER QA (អ): it carries a word-initial vowel.
const KHMER_A: char = '\u{17A2}';

/// U+1780–U+17A2: the Khmer consonants.
fn is_khmer_consonant(c: char) -> bool {
    ('\u{1780}'..='\u{17A2}').contains(&c)
}

/// U+1780–U+17B3: Khmer consonants and independent vowels.
fn is_khmer_letter(c: char) -> bool {
    ('\u{1780}'..='\u{17B3}').contains(&c)
}

/// U+17E0–U+17E9: Khmer digits.
fn is_khmer_digit(c: char) -> bool {
    ('\u{17E0}'..='\u{17E9}').contains(&c)
}

/// Whether a line must not start at `offset` of `text`, a cluster boundary,
/// where the piece that would start the line runs to `end` (the next break
/// opportunity, or the end of an overlong segment) and the dictionary may
/// look as far as `window_end` (the opportunity after that, or `end`).
/// Khmer only:
///
/// * a piece that is one lone consonant with no vowel or sign (`ម`) never
///   starts a line: it is the final of the syllable before it;
/// * a bare `អ` (no vowel or sign) ends a line only when the dictionary
///   agrees locally: the text from the `អ` to `window_end` is segmented
///   again with the same segmenter, and if that joins the `អ` to what
///   follows, the break is dropped. `អ` carries the vowel of the syllable
///   after it, so the dictionary's `ពីអ | តិថិជន` (for `ពី អតិថិជន`, where
///   `អតិថិជន` on its own is one word) is refused;
/// * a number in Khmer digits stays with the word after it (`៥ នាទី`).
///
/// Breaks the dictionary puts between words are otherwise kept, even where
/// it misreads a final as the next word's first letter (`…ជនតា | មទូ…`):
/// whether a bare consonant after a vowel is a final or an onset
/// (`នៅ | ធនាគារ`) is a question only the dictionary can answer.
pub(crate) fn khmer_keeps_together(
    text: &str,
    offset: usize,
    end: usize,
    window_end: usize,
) -> bool {
    let (before, after) = text.split_at(offset);
    // The last cluster before the break is a bare អ that the dictionary,
    // segmenting from it, joins to the word after it.
    let a_start = offset.saturating_sub(KHMER_A.len_utf8());
    let last_cluster_start = cluster_boundaries(before).iter().rev().nth(1).copied();
    if before.ends_with(KHMER_A)
        && last_cluster_start == Some(a_start)
        && !LINE_SEGMENTER
            .segment_str(&text[a_start..window_end.max(offset).min(text.len())])
            .any(|at| at == KHMER_A.len_utf8())
    {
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
    let piece = text[offset..end.max(offset)].trim_end();
    let mut chars = piece.chars();
    chars.next().is_some_and(is_khmer_consonant) && chars.next().is_none()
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
/// between any two clusters, except where [`khmer_keeps_together`] forbids
/// it (a lone final consonant never starts a line).
pub(crate) fn may_split_overlong(text: &str, start: usize, offset: usize, end: usize) -> bool {
    breaks_between(&text[start..offset], PROBE)
        && breaks_between(PROBE, &text[offset..end])
        && !khmer_keeps_together(text, offset, end, end)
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
    fn a_lone_khmer_consonant_never_starts_a_line() {
        // Out of context the dictionary leaves `រ` alone at the end of
        // `ក្សាតម្រូវការ`: a piece that is one bare consonant is a final.
        let text = "ក្សាតម្រូវការ";
        let raw: Vec<usize> = LINE_SEGMENTER.segment_str(text).collect();
        let last = text.len() - "រ".len();
        assert!(raw.contains(&last), "{raw:?}");
        assert!(!line_break_opportunities(text).contains(&last));
        // Standalone, the dictionary already keeps `តាម` whole.
        assert_eq!(segments("តាមទូរស័ព្ទ"), ["តាម", "ទូរស័ព្ទ"]);
        // Words that start with a bare consonant keep the break before
        // them, after a vowel (`នៅ | ធនាគារ`) or a final (`បាន | ល្អ`).
        assert_eq!(segments("នៅធនាគារ"), ["នៅ", "ធនាគារ"]);
        assert_eq!(segments("ឱ្យបានល្អ"), ["ឱ្យ", "បាន", "ល្អ"]);
        assert_eq!(segments("សិក្សាតម្រូវការ"), ["សិក្សា", "តម្រូវការ"]);
    }

    #[test]
    fn a_bare_khmer_a_the_dictionary_joins_forward_never_ends_a_line() {
        // អ carries an initial vowel: from the អ on, the dictionary reads
        // `អតិថិជន` as one word, so its `ពីអ | តិថិជន` is refused.
        let text = "ទទួលការបញ្ជាទិញពីអតិថិជនតាមទូរស័ព្ទ";
        let after_a = text.find("អតិថិ").unwrap() + "អ".len();
        assert!(
            !line_break_opportunities(text).contains(&after_a),
            "{:?}",
            segments(text)
        );
        assert!(!may_split_overlong(text, 0, after_a, text.len()));
        // A cluster with អ and a vowel is a syllable of its own: `អា|...`.
        assert!(!khmer_keeps_together(
            "អាការ",
            "អា".len(),
            "អាការ".len(),
            "អាការ".len()
        ));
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
    fn overlong_splits_keep_a_lone_final() {
        // `តាម` alone too wide for its line: never `តា | ម`.
        assert!(!may_split_overlong("តាម", 0, "តា".len(), "តាម".len()));
        assert!(may_split_overlong("តាម", 0, "ត".len(), "តាម".len()));
        // Inside a long segment, the split after a vowel stays allowed:
        // `ធនាគារជាតិនៃ | កម្ពុជា` (ICU reads the whole as one segment).
        let text = "ធនាគារជាតិនៃកម្ពុជា";
        assert!(may_split_overlong(
            text,
            0,
            text.find("កម្ពុជា").unwrap(),
            text.len()
        ));
    }

    /// On the Khmer fixtures, the Khmer rules drop only the breaks they are
    /// for: a number from its unit, and the dictionary's `ពីអ | តិថិជន`.
    /// No break between two words is lost.
    #[test]
    fn khmer_rules_drop_no_word_boundary_in_the_fixtures() {
        let mut dropped = Vec::new();
        for dir in ["km", "km-en"] {
            let dir = crate::text::test_support::repo_path(&format!("tests/i18n/fixtures/{dir}"));
            let mut files: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            files.sort();
            for file in files {
                for line in std::fs::read_to_string(file).unwrap().lines() {
                    let kept = line_break_opportunities(line);
                    for offset in LINE_SEGMENTER.segment_str(line).filter(|&o| o > 0) {
                        if !kept.contains(&offset) {
                            let before = line[..offset].trim_end().chars().rev().take(3);
                            let before: String =
                                before.collect::<Vec<_>>().into_iter().rev().collect();
                            let after: String = line[offset..].chars().take(3).collect();
                            dropped.push(format!("{before}|{after}"));
                        }
                    }
                }
            }
        }
        dropped.sort();
        dropped.dedup();
        assert_eq!(
            dropped,
            [" ១២|មុខ", " ២៤|ម៉ោ", " ៣០|នាទ", "ន ៣|មុខ", "ពីអ|តិថ", "ល ៥|នាទ"],
            "{dropped:?}"
        );
    }
}
