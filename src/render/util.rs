use crate::text::measure::{measured_runs, normalize_non_ascii, note_missing_glyphs};
use crate::text::resolve::primary_face;
use crate::text::scope::current_font_set;

pub(super) fn edge_dom_id(edge_idx: usize) -> String {
    format!("edge-{edge_idx}")
}

pub(super) fn normalize_font_family(font_family: &str) -> String {
    let normalized = font_family
        .split(',')
        // A family name is written bare into the attribute: no quote of
        // either kind, and none of the markup characters, may stay in it.
        .map(|part| part.replace(['\'', '"', '<', '>', '&'], ""))
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    if normalized.is_empty() {
        "sans-serif".to_string()
    } else {
        normalized
    }
}

pub(super) fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Where and how a line of text is drawn: the `x` and `text-anchor` of the
/// element that holds it, its font size in px and its CSS font weight.
#[derive(Clone, Copy, Debug)]
pub(super) struct TextAt<'a> {
    pub x: f32,
    pub anchor: &'a str,
    pub font_size: f32,
    pub weight: u16,
}

/// `line` as the content of a `<text>` or `<tspan>` whose `font-family` is
/// `font_family`, placed as `at` says.
///
/// An ASCII line is just escaped, as it always was. Otherwise the line is
/// normalised as layout measured it (U+200B removed, whitespace collapsed)
/// and split into the runs layout measured ([`measured_runs`]). Each run is
/// its own text chunk:
/// `<tspan x="{x}" text-anchor="start" font-family="{face family},{list}">`,
/// where `x` is the line's start plus the measured widths of the runs
/// before it, and the line's start is `at.x` for `start`, `at.x` minus half
/// the line's width for `middle` and minus all of it for `end`. A run drawn
/// by the face the element's own list selects, or by no face, has no
/// `font-family`. So usvg and browsers draw every run with the face it was
/// measured with, where it was measured, and no chunk mixes faces. Missing
/// glyphs are noted for the drawn line.
pub(super) fn text_content_svg(line: &str, font_family: &str, at: TextAt<'_>) -> String {
    runs_svg(line, font_family, at, false)
}

/// [`text_content_svg`] for an element drawn in italic: each run tspan of
/// non-ASCII text also gets `font-style="normal"`. Khmer (like most
/// non-Latin scripts) has no italic, and a synthetic oblique of it reads as
/// a distortion. ASCII runs, and ASCII lines, stay italic.
pub(super) fn text_content_svg_in_italic(line: &str, font_family: &str, at: TextAt<'_>) -> String {
    runs_svg(line, font_family, at, true)
}

fn runs_svg(line: &str, font_family: &str, at: TextAt<'_>, upright_non_ascii: bool) -> String {
    if line.is_ascii() {
        return escape_xml(line);
    }
    let fonts = current_font_set();
    note_missing_glyphs(&fonts, line, font_family, at.weight);
    let line = normalize_non_ascii(line);
    if line.is_ascii() {
        return escape_xml(&line);
    }
    let primary = primary_face(&fonts, font_family, at.weight);
    let list = normalize_font_family(font_family);
    let runs = measured_runs(&fonts, &line, at.font_size, font_family, at.weight);
    let width: f32 = runs.iter().fold(0.0, |sum, run| sum + run.width);
    let mut x = match at.anchor {
        "middle" => at.x - width / 2.0,
        "end" => at.x - width,
        _ => at.x,
    };
    let mut out = String::with_capacity(line.len() * 2);
    for run in runs {
        let raw = &line[run.range];
        let text = escape_xml(raw);
        let style = if upright_non_ascii && !raw.is_ascii() {
            " font-style=\"normal\""
        } else {
            ""
        };
        let family = match run.family {
            Some(family) if run.face.is_some() && run.face != primary => {
                format!(" font-family=\"{},{list}\"", escape_xml(&family))
            }
            _ => String::new(),
        };
        out.push_str(&format!(
            "<tspan x=\"{x:.2}\" text-anchor=\"start\"{family}{style}>{text}</tspan>"
        ));
        x += run.width;
    }
    out
}

fn safe_link_url(url: &str) -> Option<&str> {
    let url = url.trim();
    if url.is_empty() || url.chars().any(|ch| ch.is_ascii_control()) {
        return None;
    }

    // A colon before the first path/query/fragment delimiter denotes a URI
    // scheme. Keep normal relative links, but allow only non-executable
    // schemes when Mermaid input is rendered into an embeddable SVG.
    let delimiter = url.find(['/', '?', '#']).unwrap_or(url.len());
    if let Some(colon) = url.find(':').filter(|colon| *colon < delimiter) {
        let scheme = &url[..colon];
        if !matches!(
            scheme.to_ascii_lowercase().as_str(),
            "http" | "https" | "mailto" | "tel"
        ) {
            return None;
        }
    }
    Some(url)
}

pub(super) fn link_attrs(link: &crate::ir::NodeLink) -> Option<String> {
    let url = escape_xml(safe_link_url(&link.url)?);
    let mut attrs = format!("href=\"{}\" xlink:href=\"{}\"", url, url);
    if let Some(target) = link.target.as_deref() {
        let target = escape_xml(target);
        attrs.push_str(&format!(" target=\"{}\"", target));
        if target == "_blank" {
            attrs.push_str(" rel=\"noopener noreferrer\"");
        }
    }
    Some(attrs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::fonts::FontSet;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::{repo_path, test_font_set};
    use std::sync::Arc;

    #[test]
    fn normalize_font_family_leaves_no_quote_or_markup_in_a_name() {
        assert_eq!(
            normalize_font_family("'trebuchet ms', \"DejaVu Sans\", sans-serif"),
            "trebuchet ms,DejaVu Sans,sans-serif"
        );
        assert_eq!(
            normalize_font_family("a\" onload=\"x, b<c>&d, 'e'f'"),
            "a onload=x,bcd,ef"
        );
    }

    #[test]
    fn normalize_font_family_falls_back_for_blank_input() {
        assert_eq!(normalize_font_family(""), "sans-serif");
        assert_eq!(normalize_font_family("  ,  , "), "sans-serif");
    }

    fn at(x: f32, anchor: &str) -> TextAt<'_> {
        TextAt {
            x,
            anchor,
            font_size: 16.0,
            weight: 400,
        }
    }

    fn content_in_test_set(line: &str, font_family: &str) -> String {
        let (svg, _) = with_font_set(test_font_set(), || {
            text_content_svg(line, font_family, at(10.0, "start"))
        });
        svg
    }

    /// The `x` of every run tspan in `svg`.
    fn run_xs(svg: &str) -> Vec<f32> {
        regex::Regex::new(r#"<tspan x="([-0-9.]+)" text-anchor="start""#)
            .unwrap()
            .captures_iter(svg)
            .map(|c| c[1].parse().unwrap())
            .collect()
    }

    #[test]
    fn ascii_content_is_plain_escape() {
        let line = "a < b & \"c\" 'd' > e";
        assert_eq!(
            text_content_svg(line, "sans-serif", at(0.0, "middle")),
            escape_xml(line)
        );
        assert_eq!(content_in_test_set(line, "sans-serif"), escape_xml(line));
    }

    #[test]
    fn every_run_is_its_own_chunk() {
        assert_eq!(
            content_in_test_set("ចូល login", "sans-serif"),
            format!(
                "<tspan x=\"10.00\" text-anchor=\"start\" font-family=\"Noto Sans Khmer,sans-serif\">ចូល </tspan>\
                 <tspan x=\"{:.2}\" text-anchor=\"start\">login</tspan>",
                10.0 + khmer_width("ចូល ")
            )
        );
        assert_eq!(
            content_in_test_set("ចូល <x>", "'Trebuchet MS', sans-serif"),
            format!(
                "<tspan x=\"10.00\" text-anchor=\"start\" font-family=\"Noto Sans Khmer,Trebuchet MS,sans-serif\">ចូល </tspan>\
                 <tspan x=\"{:.2}\" text-anchor=\"start\">&lt;x&gt;</tspan>",
                10.0 + khmer_width("ចូល ")
            )
        );
        // A line of one run is one tspan too.
        assert_eq!(
            content_in_test_set("ប្រព័ន្ធ", "sans-serif"),
            "<tspan x=\"10.00\" text-anchor=\"start\" font-family=\"Noto Sans Khmer,sans-serif\">ប្រព័ន្ធ</tspan>"
        );
    }

    fn khmer_width(text: &str) -> f32 {
        crate::text::measure::measure_line(&test_font_set(), text, 16.0, "sans-serif", 400, false)
    }

    #[test]
    fn run_x_follows_the_anchor_and_measured_widths() {
        let line = "Order ការបញ្ជាទិញ (ថ្មី)";
        let set = test_font_set();
        let width = crate::text::measure::measure_line(&set, line, 16.0, "sans-serif", 400, false);
        let first =
            crate::text::measure::measure_line(&set, "Order ", 16.0, "sans-serif", 400, false);
        for (anchor, start) in [
            ("start", 100.0),
            ("middle", 100.0 - width / 2.0),
            ("end", 100.0 - width),
        ] {
            let (svg, _) = with_font_set(test_font_set(), || {
                text_content_svg(line, "sans-serif", at(100.0, anchor))
            });
            let xs = run_xs(&svg);
            assert!(xs.len() >= 3, "{anchor}: {svg}");
            assert!((xs[0] - start).abs() < 0.006, "{anchor}: {xs:?} vs {start}");
            // The Latin run is shaped like the rest of the line, so it can
            // differ from the ASCII advance table by kerning, never by more.
            assert!((xs[1] - xs[0] - first).abs() < 0.5, "{anchor}: {xs:?}");
            assert!(xs.windows(2).all(|w| w[0] < w[1]), "{anchor}: {xs:?}");
        }
    }

    #[test]
    fn zwsp_is_never_emitted() {
        let khmer = content_in_test_set("ចូល\u{200B}ប្រព័ន្ធ\u{200B}login", "sans-serif");
        assert!(!khmer.contains('\u{200B}'), "{khmer}");
        assert!(khmer.contains(">ចូលប្រព័ន្ធ</tspan>"), "{khmer}");
        assert!(khmer.contains(">login</tspan>"), "{khmer}");
        assert_eq!(content_in_test_set("ab\u{200B}cd", "sans-serif"), "abcd");
    }

    #[test]
    fn unresolved_run_has_no_font_family() {
        let set = Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(repo_path("tests/fonts/NotoSans"))
                .build(),
        );
        let (svg, warnings) = with_font_set(set, || {
            text_content_svg("ចូល & login", "sans-serif", at(0.0, "start"))
        });
        assert!(svg.contains(">ចូល </tspan>"), "{svg}");
        assert!(svg.contains(">&amp; login</tspan>"), "{svg}");
        assert!(!svg.contains("font-family"), "{svg}");
        assert_eq!(warnings.len(), 1, "emission notes the missing glyphs");
    }
}
