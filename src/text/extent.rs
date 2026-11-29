//! How far a line's ink reaches above and below its baseline.
//!
//! Layout reserves vertical room for text from the font size and the line
//! height, which suits Latin: about 0.72 em above the baseline and 0.22 em
//! below. Khmer stacks a coeng subscript and a below vowel under a
//! consonant and tall vowels above it, so its ink reaches about 0.97 em up
//! and 0.55 em down. [`line_vertical_extent`] measures that from the faces
//! that draw the line: each run is shaped with HarfRust, as for its width,
//! and the outline boxes of its glyphs, moved by the shaper's offsets, give
//! the ink. ASCII lines return `None`, so callers keep their fixed Latin
//! allowances for them and ASCII output never changes.

use crate::text::fonts::FontSet;
use crate::text::measure::{measured_runs, normalize_non_ascii};
use crate::text::scope::current_font_set;
use crate::text::shape::shape_ink;

/// Ink above and below the baseline, in px (each at least 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Extent {
    pub above: f32,
    pub below: f32,
}

impl Extent {
    /// `above + below`: the line's ink height.
    pub(crate) fn height(self) -> f32 {
        self.above + self.below
    }

    fn max(self, other: Extent) -> Extent {
        Extent {
            above: self.above.max(other.above),
            below: self.below.max(other.below),
        }
    }
}

/// An unresolved run is drawn as boxes of about this height above the
/// baseline, in em.
const UNRESOLVED_ABOVE_EM: f32 = 0.8;
/// ...and this far below it.
const UNRESOLVED_BELOW_EM: f32 = 0.2;

/// The ink extent of `line` set in `font_family` at `font_size` px and CSS
/// `weight` with the faces of `fonts`, or `None` for an ASCII line (after
/// U+200B removal). A run no face covers counts as boxes 0.8 em high on
/// the baseline, reaching 0.2 em below it.
pub(crate) fn line_vertical_extent(
    fonts: &FontSet,
    line: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
) -> Option<Extent> {
    if normalize_non_ascii(line).is_ascii() {
        return None;
    }
    Some(ink_extent(fonts, line, font_size, font_family, weight))
}

/// The largest [`line_vertical_extent`] over `lines`, measured with the
/// current font set; `None` when every line is ASCII. ASCII lines of a
/// label that has a non-ASCII line are measured too (shaped with the face
/// that draws them), so the result covers the whole label.
pub(crate) fn label_extent<S: AsRef<str>>(
    lines: &[S],
    font_size: f32,
    font_family: &str,
    weight: u16,
) -> Option<Extent> {
    if lines
        .iter()
        .all(|line| normalize_non_ascii(line.as_ref()).is_ascii())
    {
        return None;
    }
    let fonts = current_font_set();
    lines
        .iter()
        .map(|line| ink_extent(&fonts, line.as_ref(), font_size, font_family, weight))
        .reduce(Extent::max)
}

/// The ink extent of any line, ASCII or not, shaped with the current font
/// set. Callers gate on a non-ASCII label first: an ASCII label keeps its
/// fixed Latin allowance.
pub(crate) fn line_ink(line: &str, font_size: f32, font_family: &str, weight: u16) -> Extent {
    ink_extent(&current_font_set(), line, font_size, font_family, weight)
}

/// The ink extent of any line, ASCII or not, by shaping its runs.
fn ink_extent(
    fonts: &FontSet,
    line: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
) -> Extent {
    let line = normalize_non_ascii(line);
    if font_size <= 0.0 || line.trim().is_empty() {
        return Extent::default();
    }
    measured_runs(fonts, &line, font_size, font_family, weight)
        .into_iter()
        .map(|run| {
            let text = &line[run.range];
            if text.trim().is_empty() {
                return Extent::default();
            }
            let shaped = run
                .face
                .and_then(|face| shape_ink(fonts, face, text, font_size));
            match shaped {
                Some((above, below)) => Extent { above, below },
                None => Extent {
                    above: UNRESOLVED_ABOVE_EM * font_size,
                    below: UNRESOLVED_BELOW_EM * font_size,
                },
            }
        })
        .fold(Extent::default(), Extent::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::test_font_set;
    use std::sync::Arc;

    fn extent(line: &str, size: f32) -> Option<Extent> {
        line_vertical_extent(&test_font_set(), line, size, "sans-serif", 400)
    }

    #[test]
    fn ascii_lines_have_no_extent() {
        assert_eq!(extent("Food and drink", 17.0), None);
        assert_eq!(extent("a\u{200B}b", 17.0), None);
        let (got, _) = with_font_set(test_font_set(), || {
            label_extent(&["Rent", "Food"], 17.0, "sans-serif", 400)
        });
        assert_eq!(got, None);
    }

    #[test]
    fn khmer_stacks_reach_below_the_latin_descender() {
        // ម្ហូប: coeng ហ and the below vowel ូ hang about 0.55 em down.
        let stacked = extent("ម្ហូប", 17.0).unwrap();
        assert!(
            (0.45 * 17.0..0.65 * 17.0).contains(&stacked.below),
            "{stacked:?}"
        );
        // Without the stack the line barely goes below the baseline.
        let flat = extent("មហប", 17.0).unwrap();
        assert!(flat.below < 0.25 * 17.0, "{flat:?}");
        assert!(stacked.below > flat.below + 0.25 * 17.0);
        // ការធ្វើ: the vowel ើ rises about 0.97 em.
        let tall = extent("ការធ្វើ", 20.0).unwrap();
        assert!((0.85 * 20.0..1.1 * 20.0).contains(&tall.above), "{tall:?}");
        // Twice the size, twice the ink.
        let double = extent("ម្ហូប", 34.0).unwrap();
        assert!((double.below - 2.0 * stacked.below).abs() < 0.01);
    }

    #[test]
    fn label_extent_is_the_largest_line_and_counts_ascii_lines() {
        let fonts = test_font_set();
        let (got, _) = with_font_set(Arc::clone(&fonts), || {
            label_extent(&["Hjq", "ម្ហូប", "ការធ្វើ"], 17.0, "sans-serif", 400)
        });
        let got = got.unwrap();
        let low = extent("ម្ហូប", 17.0).unwrap();
        let high = extent("ការធ្វើ", 17.0).unwrap();
        assert_eq!(got.below, low.below.max(high.below));
        assert_eq!(got.above, low.above.max(high.above));
        assert_eq!(got.height(), got.above + got.below);
        // The ASCII line's descender counts once a line is non-ASCII.
        let (mixed, _) = with_font_set(Arc::clone(&fonts), || {
            label_extent(&["jjj", "ក"], 40.0, "sans-serif", 400)
        });
        let k = extent("ក", 40.0).unwrap();
        assert!(mixed.unwrap().below > k.below, "{mixed:?} vs {k:?}");
    }

    #[test]
    fn blank_and_unresolved_lines() {
        assert_eq!(extent("\u{200B}ក", 0.0), Some(Extent::default()));
        let only_latin = Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(crate::text::test_support::repo_path("tests/fonts/NotoSans"))
                .build(),
        );
        let got = line_vertical_extent(&only_latin, "ក", 10.0, "sans-serif", 400).unwrap();
        assert_eq!(
            got,
            Extent {
                above: 8.0,
                below: 2.0
            }
        );
    }
}
