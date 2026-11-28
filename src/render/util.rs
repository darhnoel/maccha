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

    #[test]
    fn normalize_font_family_falls_back_for_blank_input() {
        assert_eq!(normalize_font_family(""), "sans-serif");
        assert_eq!(normalize_font_family("  ,  , "), "sans-serif");
    }
}
