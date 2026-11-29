//! C4 text: line height, wrapping and width estimates for C4 labels.

use super::super::{C4TextLayout, char_width_factor, metrics, split_lines};
use crate::text::extent::label_extent;

/// Room between two lines' ink, in px.
const INK_GAP: f32 = 2.0;

pub(super) fn c4_text_line_height(conf: &crate::config::C4Config, font_size: f32) -> f32 {
    let mut height = font_size + conf.text_line_height;
    if font_size <= conf.text_line_height_small_threshold {
        height += conf.text_line_height_small_add;
    }
    height.max(1.0)
}

/// `text` laid out in lines for C4, measured at CSS font `weight` (the weight
/// the renderer draws it with).
///
/// Lines are `line_height` apart, except in a label with a non-ASCII line:
/// there the pitch is at least the lines' ink height (tallest ink above the
/// baseline plus deepest below) and a small gap, so Khmer subscripts never
/// touch the next line's vowels. The renderer draws such a label's lines
/// `height / lines` apart.
#[allow(clippy::too_many_arguments)]
pub(super) fn c4_text_layout(
    text: &str,
    font_size: f32,
    y: f32,
    wrap: bool,
    max_width: f32,
    line_height: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> C4TextLayout {
    let mut lines = Vec::new();
    for raw in split_lines(text) {
        if wrap {
            lines.extend(wrap_text_to_width(
                &raw,
                max_width,
                font_size,
                font_family,
                weight,
                fast_metrics,
            ));
        } else {
            lines.push(raw);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let width = lines
        .iter()
        .map(|line| estimate_text_width(line, font_size, font_family, weight, fast_metrics))
        .fold(0.0, f32::max);
    let line_height = label_extent(&lines, font_size, font_family, weight)
        .map_or(line_height, |ink| line_height.max(ink.height() + INK_GAP));
    let height = line_height * lines.len().max(1) as f32;
    C4TextLayout {
        text: text.to_string(),
        lines,
        width,
        height,
        y,
    }
}

/// `text` (one source line) wrapped to `max_width`. An ASCII line splits at
/// whitespace only, as C4 always did. Any other line goes through the text
/// wrapper: UAX #14 with dictionary word breaks, so Khmer, which has no
/// spaces between words, wraps too.
fn wrap_text_to_width(
    text: &str,
    max_width: f32,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> Vec<String> {
    if !text.is_ascii() {
        return crate::text::width::wrap_line_weighted(
            text,
            max_width,
            font_size,
            font_family,
            weight,
            fast_metrics,
        );
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };
        if estimate_text_width(&candidate, font_size, font_family, weight, fast_metrics)
            <= max_width
            || current.is_empty()
        {
            current = candidate;
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(text.to_string());
    }
    lines
}

pub(super) fn estimate_text_width(
    text: &str,
    font_size: f32,
    font_family: &str,
    weight: u16,
    fast_metrics: bool,
) -> f32 {
    if fast_metrics && text.is_ascii() {
        return text.chars().map(c4_char_width_factor).sum::<f32>() * font_size;
    }
    metrics::measure_probe_width(text, font_size, font_family, weight)
        .unwrap_or_else(|| text.chars().map(c4_char_width_factor).sum::<f32>() * font_size)
}

fn c4_char_width_factor(ch: char) -> f32 {
    match ch {
        '<' | '>' => 0.247,
        '_' => 0.455,
        _ => char_width_factor(ch),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::extent::label_extent;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::test_font_set;

    const FAMILY: &str = "\"Open Sans\", sans-serif";

    fn layout(text: &str, line_height: f32) -> C4TextLayout {
        let (layout, _) = with_font_set(test_font_set(), || {
            c4_text_layout(
                text,
                18.0,
                0.0,
                false,
                500.0,
                line_height,
                FAMILY,
                700,
                false,
            )
        });
        layout
    }

    #[test]
    fn non_ascii_lines_are_pitched_by_their_ink() {
        let text = layout("ប្រព័ន្ធធនាគារ<br>តាមអ៊ីនធឺណិត<br>ម្ហូបអាហារ", 19.0);
        assert_eq!(text.lines.len(), 3);
        let (ink, _) = with_font_set(test_font_set(), || {
            label_extent(&text.lines, 18.0, FAMILY, 700)
        });
        let pitch = text.height / 3.0;
        assert!(pitch >= ink.unwrap().height() + 1.0, "{pitch} for {ink:?}");
    }

    #[test]
    fn ascii_lines_keep_the_c4_line_height() {
        let text = layout("Internet Banking<br>System", 19.0);
        assert_eq!(text.height, 38.0);
    }

    #[test]
    fn non_ascii_lines_wrap_at_word_boundaries() {
        let text = "អតិថិជនធនាគារដែលប្រើប្រាស់ប្រព័ន្ធធនាគារតាមអ៊ីនធឺណិត";
        let (wrapped, _) = with_font_set(test_font_set(), || {
            c4_text_layout(text, 16.0, 0.0, true, 180.0, 17.0, FAMILY, 700, false)
        });
        assert!(wrapped.lines.len() >= 2, "{:?}", wrapped.lines);
        assert!(wrapped.width <= 180.0, "{}", wrapped.width);
        assert_eq!(wrapped.lines.concat(), text);
        let breaks = crate::text::segment::line_break_opportunities(text);
        let mut offset = 0;
        for line in &wrapped.lines[..wrapped.lines.len() - 1] {
            offset += line.len();
            assert!(breaks.contains(&offset), "{:?}", wrapped.lines);
        }
    }
}
