use crate::text::measure::{note_missing_glyphs, strip_zero_width_spaces};
use crate::text::resolve::{primary_face, resolve_runs};
use crate::text::scope::current_font_set;

pub(super) fn edge_dom_id(edge_idx: usize) -> String {
    format!("edge-{edge_idx}")
}

pub(super) fn normalize_font_family(font_family: &str) -> String {
    let normalized = font_family
        .split(',')
        .map(|part| part.trim().trim_matches('\'').trim_matches('"'))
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

/// `line` as the content of a `<text>` or `<tspan>` whose `font-family` is
/// `font_family` and whose CSS font weight is `weight`.
///
/// An ASCII line is just escaped, as it always was. Otherwise U+200B is
/// removed and the line is split into the runs layout measured with
/// ([`resolve_runs`]). A run whose face is not the one the element's own list
/// selects is wrapped in `<tspan font-family="{face family},{list}">`, so
/// browsers and usvg draw it with that face; other runs, and runs no face
/// covers, are escaped text. Missing glyphs are noted for the drawn line.
pub(super) fn text_content_svg(line: &str, font_family: &str, weight: u16) -> String {
    if line.is_ascii() {
        return escape_xml(line);
    }
    let fonts = current_font_set();
    note_missing_glyphs(&fonts, line, font_family, weight);
    let line = strip_zero_width_spaces(line);
    if line.is_ascii() {
        return escape_xml(&line);
    }
    let primary = primary_face(&fonts, font_family, weight);
    let list = normalize_font_family(font_family);
    let mut out = String::with_capacity(line.len());
    for run in resolve_runs(&fonts, &line, font_family, weight) {
        let text = escape_xml(&line[run.range]);
        match run.family {
            Some(family) if run.face.is_some() && run.face != primary => {
                out.push_str(&format!(
                    "<tspan font-family=\"{},{list}\">{text}</tspan>",
                    escape_xml(&family)
                ));
            }
            _ => out.push_str(&text),
        }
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
    fn normalize_font_family_falls_back_for_blank_input() {
        assert_eq!(normalize_font_family(""), "sans-serif");
        assert_eq!(normalize_font_family("  ,  , "), "sans-serif");
    }

    fn content_in_test_set(line: &str, font_family: &str) -> String {
        let (svg, _) = with_font_set(test_font_set(), || text_content_svg(line, font_family, 400));
        svg
    }

    #[test]
    fn ascii_content_is_plain_escape() {
        let line = "a < b & \"c\" 'd' > e";
        assert_eq!(text_content_svg(line, "sans-serif", 400), escape_xml(line));
        assert_eq!(content_in_test_set(line, "sans-serif"), escape_xml(line));
    }

    #[test]
    fn khmer_latin_content_gets_one_run_tspan() {
        assert_eq!(
            content_in_test_set("ចូល login", "sans-serif"),
            "<tspan font-family=\"Noto Sans Khmer,sans-serif\">ចូល </tspan>login"
        );
        assert_eq!(
            content_in_test_set("ចូល <x>", "'Trebuchet MS', sans-serif"),
            "<tspan font-family=\"Noto Sans Khmer,Trebuchet MS,sans-serif\">ចូល </tspan>&lt;x&gt;"
        );
    }

    #[test]
    fn zwsp_is_never_emitted() {
        let khmer = content_in_test_set("ចូល\u{200B}ប្រព័ន្ធ\u{200B}login", "sans-serif");
        assert!(!khmer.contains('\u{200B}'), "{khmer}");
        assert_eq!(
            khmer,
            "<tspan font-family=\"Noto Sans Khmer,sans-serif\">ចូលប្រព័ន្ធ</tspan>login"
        );
        assert_eq!(content_in_test_set("ab\u{200B}cd", "sans-serif"), "abcd");
    }

    #[test]
    fn unresolved_run_is_plain_escaped_text() {
        let set = Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(repo_path("tests/fonts/NotoSans"))
                .build(),
        );
        let (svg, warnings) =
            with_font_set(set, || text_content_svg("ចូល & login", "sans-serif", 400));
        assert_eq!(svg, "ចូល &amp; login");
        assert_eq!(warnings.len(), 1, "emission notes the missing glyphs");
    }
}
