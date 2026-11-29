//! Font-backed text measurement through the current [`FontSet`] scope.
//!
//! [`FontSet`]: crate::text::fonts::FontSet

use crate::text::measure::{NORMAL_WEIGHT, measure_line, note_missing_glyphs};
use crate::text::scope::current_font_set;

/// The width of `text`: ASCII text through the legacy measurer (`None` when
/// it has no face for `font_family`), any other text shaped by
/// [`measure_line`], which always has a value. Non-ASCII text that no face
/// covers records a `MissingGlyphs` warning.
pub fn measure_text_width(text: &str, font_size: f32, font_family: &str) -> Option<f32> {
    measure_text_width_weighted(text, font_size, font_family, NORMAL_WEIGHT)
}

/// [`measure_text_width`] for text drawn at CSS font `weight`; the weight
/// only changes non-ASCII text.
pub fn measure_text_width_weighted(
    text: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
) -> Option<f32> {
    if !text.is_ascii() && font_size > 0.0 {
        // Renderers measure the strings they draw here, so this is where their
        // missing glyphs are noted.
        note_missing_glyphs(&current_font_set(), text, font_family, weight);
    }
    measure_probe_width(text, font_size, font_family, weight)
}

/// [`measure_text_width_weighted`] for a trial line that may never be drawn,
/// such as a wrap candidate: the same width, but missing glyphs are not
/// noted.
pub(crate) fn measure_probe_width(
    text: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
) -> Option<f32> {
    if text.is_empty() || font_size <= 0.0 {
        return Some(0.0);
    }
    let fonts = current_font_set();
    if text.is_ascii() {
        return fonts.legacy_measure_ascii(text, font_size, font_family);
    }
    Some(measure_line(
        &fonts,
        text,
        font_size,
        font_family,
        weight,
        false,
    ))
}

pub fn average_char_width(font_family: &str, font_size: f32) -> Option<f32> {
    if font_size <= 0.0 {
        return None;
    }
    let sample = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let width = current_font_set().legacy_measure_ascii(sample, font_size, font_family)?;
    let count = sample.chars().count().max(1) as f32;
    Some(width / count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_empty_text_is_zero() {
        assert_eq!(measure_text_width("", 16.0, "sans-serif"), Some(0.0));
    }

    #[test]
    fn non_ascii_text_is_always_measured_by_shaping() {
        let set = crate::text::test_support::test_font_set();
        let ((khmer, unknown_family), _) = crate::text::with_font_set(set.clone(), || {
            (
                measure_text_width("ប្រព័ន្ធ", 16.0, "sans-serif"),
                measure_text_width("ប្រព័ន្ធ", 16.0, "No Such Family"),
            )
        });
        let shaped = measure_line(&set, "ប្រព័ន្ធ", 16.0, "sans-serif", 400, false);
        assert_eq!(khmer, Some(shaped));
        assert_eq!(unknown_family, Some(shaped));
    }
}
