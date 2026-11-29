use crate::text::fonts::FontSet;
use crate::text::measure::{NORMAL_WEIGHT, measure_line};
use crate::text::metrics;
use crate::text::scope::current_font_set;
use crate::text::unicode_width::{Cluster, consume_cluster, is_cjk_wide_char};
use crate::text::wrap::wrap;

pub(crate) fn char_width_factor(ch: char) -> f32 {
    // Calibrated per-character widths against mermaid-cli output using the
    // default font stack and a 16px measurement baseline.
    match ch {
        ' ' => 0.306,
        '\\' | '.' | ',' | ':' | ';' | '|' | '!' | '(' | ')' | '[' | ']' | '{' | '}' => 0.321,
        'A' => 0.652,
        'B' => 0.648,
        'C' => 0.734,
        'D' => 0.723,
        'E' => 0.594,
        'F' => 0.575,
        'G' | 'H' => 0.742,
        'I' => 0.272,
        'J' => 0.557,
        'K' => 0.648,
        'L' => 0.559,
        'M' => 0.903,
        'N' => 0.763,
        'O' => 0.754,
        'P' => 0.623,
        'Q' => 0.755,
        'R' => 0.637,
        'S' => 0.633,
        'T' => 0.599,
        'U' => 0.746,
        'V' => 0.661,
        'W' => 0.958,
        'X' => 0.655,
        'Y' => 0.646,
        'Z' => 0.621,
        'a' => 0.550,
        'b' => 0.603,
        'c' => 0.547,
        'd' => 0.609,
        'e' => 0.570,
        'f' => 0.340,
        'g' | 'h' => 0.600,
        'i' => 0.235,
        'j' => 0.227,
        'k' => 0.522,
        'l' => 0.239,
        'm' => 0.867,
        'n' => 0.585,
        'o' => 0.574,
        'p' => 0.595,
        'q' => 0.585,
        'r' => 0.364,
        's' => 0.523,
        't' => 0.305,
        'u' => 0.585,
        'v' => 0.545,
        'w' => 0.811,
        'x' => 0.538,
        'y' => 0.556,
        'z' => 0.550,
        '0' => 0.613,
        '1' => 0.396,
        '2' => 0.609,
        '3' => 0.597,
        '4' => 0.614,
        '5' => 0.586,
        '6' => 0.608,
        '7' => 0.559,
        '8' => 0.611,
        '9' => 0.595,
        '@' | '#' | '%' | '&' => 0.946,
        _ if is_cjk_wide_char(ch) => 1.0,
        _ => 0.568,
    }
}

/// `line` broken into lines that fit `max_width` px: [`wrap`] with the
/// current scope's font set, at normal weight (ASCII lines take
/// [`wrap_line_ascii`]).
#[cfg(test)]
pub(crate) fn wrap_line(
    line: &str,
    max_width: f32,
    font_size: f32,
    font_family: &str,
    fast_metrics: bool,
) -> Vec<String> {
    wrap_line_weighted(
        line,
        max_width,
        font_size,
        font_family,
        NORMAL_WEIGHT,
        fast_metrics,
    )
}

/// [`wrap_line`] for text drawn at CSS font `weight`. The weight only
/// changes non-ASCII lines.
pub(crate) fn wrap_line_weighted(
    line: &str,
    max_width: f32,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> Vec<String> {
    wrap(
        &current_font_set(),
        line,
        max_width,
        font_size,
        font_family,
        weight,
        fast_metrics,
    )
}

/// The ASCII wrapper, measuring with `fonts` at normal weight: split at
/// whitespace, then chop an overlong word into the longest fitting `char`
/// prefixes. [`wrap`] sends every ASCII line here.
pub(crate) fn wrap_line_ascii(
    fonts: &FontSet,
    line: &str,
    max_width: f32,
    font_size: f32,
    font_family: &str,
    fast_metrics: bool,
) -> Vec<String> {
    let text_width = |text: &str| {
        measure_line(
            fonts,
            text,
            font_size,
            font_family,
            NORMAL_WEIGHT,
            fast_metrics,
        )
    };
    if text_width(line) <= max_width {
        return vec![line.to_string()];
    }

    let mut lines = Vec::new();
    let mut current = String::new();
    for word in line.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };
        if text_width(&candidate) > max_width {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut chunk = String::new();
            for ch in word.chars() {
                let mut candidate = chunk.clone();
                candidate.push(ch);
                if !chunk.is_empty() && text_width(&candidate) > max_width {
                    lines.push(std::mem::take(&mut chunk));
                }
                chunk.push(ch);
            }
            current = chunk;
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// [`measure_line`] with the current scope's font set, at normal weight.
pub(crate) fn text_width(text: &str, font_size: f32, font_family: &str, fast_metrics: bool) -> f32 {
    text_width_weighted(text, font_size, font_family, NORMAL_WEIGHT, fast_metrics)
}

/// [`measure_line`] with the current scope's font set, at CSS font `weight`.
pub(crate) fn text_width_weighted(
    text: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> f32 {
    measure_line(
        &current_font_set(),
        text,
        font_size,
        font_family,
        weight,
        fast_metrics,
    )
}

pub(crate) fn fallback_text_width(text: &str, font_size: f32) -> f32 {
    let chars: Vec<char> = text.chars().collect();
    let mut width = 0.0;
    let mut idx = 0usize;
    while idx < chars.len() {
        if let Some((kind, new_idx)) = consume_cluster(&chars, idx) {
            width += match kind {
                Cluster::Wide => 1.0,
                Cluster::ZeroWidth => 0.0,
            };
            idx = new_idx;
            continue;
        }
        width += char_width_factor(chars[idx]);
        idx += 1;
    }
    width * font_size
}

pub(crate) fn average_char_width_px(font_family: &str, font_size: f32, fast_metrics: bool) -> f32 {
    if fast_metrics {
        return font_size * 0.56;
    }
    metrics::average_char_width(font_family, font_size).unwrap_or(font_size * 0.56)
}

pub(crate) fn max_label_width_px(
    max_chars: usize,
    font_size: f32,
    font_family: &str,
    fast_metrics: bool,
) -> f32 {
    let avg_char = average_char_width_px(font_family, font_size, fast_metrics);
    (max_chars.max(1) as f32) * avg_char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_width_factor_returns_positive_values() {
        for ch in ['a', 'Z', ' ', '0', '@', '\u{4e2d}'] {
            assert!(char_width_factor(ch) > 0.0, "char {:?} has zero width", ch);
        }
    }

    #[test]
    fn char_width_factor_treats_cjk_as_wide() {
        for ch in ['中', 'あ', '한', '。', 'Ａ'] {
            assert_eq!(char_width_factor(ch), 1.0, "char {:?} should be wide", ch);
        }
    }

    #[test]
    fn fallback_text_width_treats_emoji_as_one_em() {
        for text in ["🙂", "🚀", "☀", "❤"] {
            assert_eq!(
                fallback_text_width(text, 16.0),
                16.0,
                "{text} should be 1em via fallback_text_width"
            );
        }
    }

    #[test]
    fn fallback_text_width_counts_emoji_sequences_as_single_wide_glyphs() {
        for text in ["👍🏽", "👨‍👩‍👧‍👦", "🇨🇳", "1️⃣"] {
            assert_eq!(
                fallback_text_width(text, 16.0),
                16.0,
                "{text} should be 1em"
            );
        }
    }

    #[test]
    fn fallback_text_width_scales_with_font_size() {
        let w16 = fallback_text_width("Hello", 16.0);
        let w32 = fallback_text_width("Hello", 32.0);
        assert!(
            (w32 - w16 * 2.0).abs() < 0.01,
            "width should double with font size"
        );
    }

    #[test]
    fn wrap_line_does_not_wrap_short_text() {
        let result = wrap_line("short", 1000.0, 16.0, "sans-serif", true);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn wrap_line_splits_long_text() {
        let result = wrap_line(
            "this is a rather long line that should be wrapped",
            100.0,
            16.0,
            "sans-serif",
            true,
        );
        assert!(result.len() > 1, "expected wrapping, got {:?}", result);
    }

    #[test]
    fn wrap_line_splits_long_ascii_token_into_longest_fitting_chunks() {
        let result = wrap_line("abcdefghij", 30.0, 16.0, "sans-serif", true);
        assert_eq!(result.concat(), "abcdefghij");
        assert!(result.len() > 1);
        assert!(
            result
                .iter()
                .all(|line| fallback_text_width(line, 16.0) <= 30.0)
        );
        let mut consumed = 0;
        for line in &result[..result.len() - 1] {
            consumed += line.chars().count();
            let next = "abcdefghij".chars().nth(consumed).unwrap();
            assert!(fallback_text_width(&format!("{line}{next}"), 16.0) > 30.0);
        }
    }

    /// `f` with the committed test fonts: non-ASCII lines are shaped with
    /// them even under `fast_metrics`.
    fn with_test_fonts<R>(f: impl FnOnce() -> R) -> R {
        crate::text::scope::with_font_set(crate::text::test_support::test_font_set(), f).0
    }

    #[test]
    fn wrap_line_uses_longest_fitting_chunks_for_mixed_width_unicode() {
        with_test_fonts(|| {
            let text = "Wi中i界W";
            let max_width = 20.0;
            let width = |line: &str| text_width(line, 16.0, "sans-serif", true);
            let result = wrap_line(text, max_width, 16.0, "sans-serif", true);
            assert_eq!(result.concat(), text);

            let mut consumed = 0;
            for (index, line) in result.iter().enumerate() {
                assert!(width(line) <= max_width);
                consumed += line.chars().count();
                if index + 1 < result.len() {
                    let next = text.chars().nth(consumed).unwrap();
                    assert!(width(&format!("{line}{next}")) > max_width);
                }
            }
        });
    }

    #[test]
    fn wrap_line_splits_unicode_only_at_char_boundaries() {
        with_test_fonts(|| {
            let result = wrap_line("你好世界测试", 32.0, 16.0, "sans-serif", true);
            assert_eq!(result.concat(), "你好世界测试");
            assert_eq!(result, vec!["你好", "世界", "测试"]);
        });
    }

    #[test]
    fn wrap_line_makes_progress_when_width_is_smaller_than_one_character() {
        let result = wrap_line("wide", 0.1, 16.0, "sans-serif", true);
        assert_eq!(result, vec!["w", "i", "d", "e"]);
    }
}
