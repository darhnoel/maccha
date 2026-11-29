use crate::config::LayoutConfig;
use crate::theme::Theme;

use super::TextBlock;

use crate::text::measure::note_missing_glyphs;
use crate::text::scope::current_font_set;
use crate::text::width::{average_char_width_px, max_label_width_px};
pub(super) use crate::text::width::{char_width_factor, text_width, wrap_line};

pub(super) fn measure_label(text: &str, theme: &Theme, config: &LayoutConfig) -> TextBlock {
    // Mermaid's layout sizing appears to use a baseline font size (~16px)
    // even when the configured theme font size is smaller. Using that
    // baseline improves parity with mermaid-cli node sizes.
    let measure_font_size = theme.font_size.max(16.0);
    measure_label_with_font_size(
        text,
        measure_font_size,
        config,
        true,
        theme.font_family.as_str(),
    )
}

pub(super) fn measure_label_with_font_size(
    text: &str,
    font_size: f32,
    config: &LayoutConfig,
    wrap: bool,
    font_family: &str,
) -> TextBlock {
    let fast_metrics = config.fast_text_metrics;
    let max_width_px = max_label_width_px(
        config.max_label_width_chars,
        font_size,
        font_family,
        fast_metrics,
    );
    measure_label_with_max_width(text, font_size, max_width_px, config, wrap, font_family)
}

pub(super) fn measure_label_with_max_width(
    text: &str,
    font_size: f32,
    max_width: f32,
    config: &LayoutConfig,
    wrap: bool,
    font_family: &str,
) -> TextBlock {
    let raw_lines = split_lines(text);
    let mut lines = Vec::new();
    let fast_metrics = config.fast_text_metrics;
    let max_width = max_width.max(0.0);
    for line in raw_lines {
        if wrap {
            let wrapped = wrap_line(&line, max_width, font_size, font_family, fast_metrics);
            lines.extend(wrapped);
        } else {
            lines.push(line);
        }
    }

    if lines.is_empty() {
        lines.push(String::new());
    }
    if !lines.iter().all(|line| line.is_ascii()) {
        let fonts = current_font_set();
        for line in &lines {
            note_missing_glyphs(&fonts, line, font_family);
        }
    }

    // The guard counts ASCII lines only: other lines are shaped with the
    // font that draws them, and their char count says nothing about width
    // (a Khmer cluster is several chars wide in code points, one in glyphs).
    let max_len = lines
        .iter()
        .filter(|line| line.is_ascii())
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let measured_width = lines
        .iter()
        .map(|line| text_width(line, font_size, font_family, fast_metrics))
        .fold(0.0, f32::max);
    let avg_char = average_char_width_px(font_family, font_size, fast_metrics);
    let guard_width = max_len as f32 * avg_char;
    // Keep the historical guard against under-measured font metrics. The
    // wrapping fix lives in `wrap_line`: oversized tokens are split before
    // measurement, while an unavoidable single-glyph overflow still reports
    // that glyph's real width here.
    let width = measured_width.max(guard_width);
    let height = lines.len() as f32 * font_size * config.label_line_height;

    TextBlock {
        lines,
        width,
        height,
    }
}

pub(super) fn split_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = normalize_display_math(text)
        .replace("<br/>", "\n")
        .replace("<br>", "\n");
    current = current.replace("\\n", "\n");
    for line in current.split('\n') {
        lines.push(line.trim().to_string());
    }
    lines
}

fn normalize_display_math(text: &str) -> String {
    if !text.contains("$$") {
        return text.to_string();
    }

    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("$$") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 2..];
        if let Some(end) = after_start.find("$$") {
            out.push_str(&render_plain_math(&after_start[..end]));
            rest = &after_start[end + 2..];
        } else {
            out.push_str("$$");
            out.push_str(after_start);
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn render_plain_math(input: &str) -> String {
    fn matching_brace(chars: &[char], open: usize) -> Option<usize> {
        if chars.get(open).copied() != Some('{') {
            return None;
        }
        let mut depth = 0usize;
        for (idx, ch) in chars.iter().enumerate().skip(open) {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(idx);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn read_group(chars: &[char], idx: &mut usize) -> Option<String> {
        while chars.get(*idx).is_some_and(|ch| ch.is_whitespace()) {
            *idx += 1;
        }
        let end = matching_brace(chars, *idx)?;
        let inner: String = chars[*idx + 1..end].iter().collect();
        *idx = end + 1;
        Some(render_plain_math(&inner))
    }

    fn script_char(ch: char, superscript: bool) -> Option<char> {
        let table = if superscript {
            [
                ('0', '⁰'),
                ('1', '¹'),
                ('2', '²'),
                ('3', '³'),
                ('4', '⁴'),
                ('5', '⁵'),
                ('6', '⁶'),
                ('7', '⁷'),
                ('8', '⁸'),
                ('9', '⁹'),
                ('+', '⁺'),
                ('-', '⁻'),
                ('=', '⁼'),
                ('(', '⁽'),
                (')', '⁾'),
            ]
        } else {
            [
                ('0', '₀'),
                ('1', '₁'),
                ('2', '₂'),
                ('3', '₃'),
                ('4', '₄'),
                ('5', '₅'),
                ('6', '₆'),
                ('7', '₇'),
                ('8', '₈'),
                ('9', '₉'),
                ('+', '₊'),
                ('-', '₋'),
                ('=', '₌'),
                ('(', '₍'),
                (')', '₎'),
            ]
        };
        table
            .iter()
            .find_map(|(from, to)| (*from == ch).then_some(*to))
    }

    fn render_script(value: &str, superscript: bool) -> String {
        let mut out = String::new();
        let mut all_mapped = true;
        for ch in value.chars() {
            if let Some(mapped) = script_char(ch, superscript) {
                out.push(mapped);
            } else {
                all_mapped = false;
                break;
            }
        }
        if all_mapped && !out.is_empty() {
            out
        } else if superscript {
            format!("^({})", render_plain_math(value))
        } else {
            format!("_({})", render_plain_math(value))
        }
    }

    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;
    while idx < chars.len() {
        match chars[idx] {
            '\\' => {
                if chars.get(idx + 1) == Some(&'\\') {
                    out.push_str("; ");
                    idx += 2;
                    continue;
                }
                idx += 1;
                let start = idx;
                while chars.get(idx).is_some_and(|ch| ch.is_ascii_alphabetic()) {
                    idx += 1;
                }
                let command: String = chars[start..idx].iter().collect();
                match command.as_str() {
                    "sqrt" => {
                        if let Some(group) = read_group(&chars, &mut idx) {
                            out.push('√');
                            out.push('(');
                            out.push_str(&group);
                            out.push(')');
                        }
                    }
                    "frac" => {
                        let numerator = read_group(&chars, &mut idx).unwrap_or_default();
                        let denominator = read_group(&chars, &mut idx).unwrap_or_default();
                        out.push('(');
                        out.push_str(&numerator);
                        out.push_str(")/(");
                        out.push_str(&denominator);
                        out.push(')');
                    }
                    "text" => {
                        if let Some(group) = read_group(&chars, &mut idx) {
                            out.push_str(&group);
                        }
                    }
                    "overbrace" => {
                        if let Some(group) = read_group(&chars, &mut idx) {
                            out.push_str(&group);
                        }
                    }
                    "begin" => {
                        let env = read_group(&chars, &mut idx).unwrap_or_default();
                        if env.contains("matrix") {
                            out.push('[');
                        }
                    }
                    "end" => {
                        let env = read_group(&chars, &mut idx).unwrap_or_default();
                        if env.contains("matrix") {
                            out.push(']');
                        }
                    }
                    "pi" => out.push('π'),
                    "alpha" => out.push('α'),
                    "beta" => out.push('β'),
                    "gamma" => out.push('γ'),
                    "delta" => out.push('δ'),
                    "lambda" => out.push('λ'),
                    "mu" => out.push('μ'),
                    "sigma" => out.push('σ'),
                    "theta" => out.push('θ'),
                    "cos" | "sin" | "tan" | "log" | "ln" | "exp" => out.push_str(&command),
                    "left" | "right" | "cdot" => {}
                    _ if !command.is_empty() => out.push_str(&command),
                    _ => out.push('\\'),
                }
            }
            '^' | '_' => {
                let superscript = chars[idx] == '^';
                idx += 1;
                let script = if chars.get(idx) == Some(&'{') {
                    read_group(&chars, &mut idx).unwrap_or_default()
                } else if let Some(ch) = chars.get(idx).copied() {
                    idx += 1;
                    ch.to_string()
                } else {
                    String::new()
                };
                out.push_str(&render_script(&script, superscript));
            }
            '{' | '}' => idx += 1,
            '&' => {
                out.push(' ');
                idx += 1;
            }
            ch => {
                out.push(ch);
                idx += 1;
            }
        }
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_lines_handles_br_tags() {
        assert_eq!(split_lines("a<br/>b"), vec!["a", "b"]);
        assert_eq!(split_lines("a<br>b"), vec!["a", "b"]);
        assert_eq!(split_lines("a\\nb"), vec!["a", "b"]);
    }

    #[test]
    fn split_lines_trims_whitespace() {
        assert_eq!(split_lines("  hello  \n  world  "), vec!["hello", "world"]);
    }

    #[test]
    fn measure_label_reports_rendered_width_when_limit_is_narrower_than_one_glyph() {
        let config = LayoutConfig {
            fast_text_metrics: true,
            ..LayoutConfig::default()
        };
        let block = measure_label_with_max_width("Wi中", 16.0, 0.1, &config, true, "sans-serif");
        assert_eq!(block.lines, vec!["W", "i", "中"]);
        let rendered_width = block
            .lines
            .iter()
            .map(|line| text_width(line, 16.0, "sans-serif", true))
            .fold(0.0, f32::max);
        assert_eq!(block.width, rendered_width);
        assert!(block.width > 0.1);
    }

    #[test]
    fn measured_wrapped_lines_are_contained_by_max_width() {
        let config = LayoutConfig {
            fast_text_metrics: true,
            ..LayoutConfig::default()
        };
        let max_width = 40.0;
        let block = measure_label_with_max_width(
            "averylongunbrokentoken 世界世界世界",
            16.0,
            max_width,
            &config,
            true,
            "sans-serif",
        );
        assert!(block.width <= max_width);
        assert!(
            block
                .lines
                .iter()
                .all(|line| { text_width(line, 16.0, "sans-serif", true) <= max_width })
        );
    }

    #[test]
    fn khmer_label_box_is_not_inflated_by_guard() {
        use crate::text::{measure_line, with_font_set};
        let set = crate::text::test_support::test_font_set();
        let theme = Theme::mermaid_default();
        let config = LayoutConfig::default();
        let line = "ប្រព័ន្ធ";
        let (block, _) = with_font_set(set.clone(), || measure_label(line, &theme, &config));
        assert_eq!(block.lines, [line]);
        let font_size = theme.font_size.max(16.0);
        let shaped = measure_line(
            &set,
            line,
            font_size,
            &theme.font_family,
            config.fast_text_metrics,
        );
        assert_eq!(block.width, shaped);
        // An ASCII line next to it keeps the historical guard.
        let (mixed, _) = with_font_set(set, || measure_label("ab<br>ប្រព័ន្ធ", &theme, &config));
        assert!(mixed.width >= shaped);
    }

    #[test]
    fn missing_glyphs_are_noted_once_per_final_line() {
        use crate::text::{FontSet, measure_line, with_font_set};
        let set = std::sync::Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(crate::text::test_support::repo_path("tests/fonts/NotoSans"))
                .build(),
        );
        let config = LayoutConfig::default();
        let label = "អ្នកប្រើ ប្រាស់ចូល ប្រព័ន្ធដោយ ប្រើឈ្មោះ និងពាក្យ សម្ងាត់";
        let (block, warnings) = with_font_set(set.clone(), || {
            measure_label_with_max_width(label, 16.0, 100.0, &config, true, "sans-serif")
        });
        assert!(block.lines.len() > 1, "{:?}", block.lines);
        let noted: Vec<&str> = warnings
            .iter()
            .map(|warning| match warning {
                crate::RenderWarning::MissingGlyphs { text, script, .. } => {
                    assert_eq!(script, "Khmer");
                    text.as_str()
                }
            })
            .collect();
        assert_eq!(noted, block.lines);
        // Measuring alone, wrap probes included, records nothing.
        let (_, warnings) = with_font_set(set.clone(), || {
            measure_line(&set, label, 16.0, "sans-serif", false);
            wrap_line(label, 100.0, 16.0, "sans-serif", false)
        });
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn measure_label_produces_nonempty_block() {
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let block = measure_label("Hello world", &theme, &config);
        assert!(!block.lines.is_empty());
        assert!(block.width > 0.0);
        assert!(block.height > 0.0);
    }

    #[test]
    fn measure_label_empty_string_produces_single_line() {
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let block = measure_label("", &theme, &config);
        assert_eq!(block.lines.len(), 1);
    }
}
