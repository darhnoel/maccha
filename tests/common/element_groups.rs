//! Rust port of `scripts/element_groups.py`: strip the element wrappers
//! (`<g ... data-mmdr-kind=...>` and its matching `</g>`) from an SVG,
//! keeping every other byte. See the Python module for the algorithm; the two
//! share `tests/element_groups_vectors.txt`.
//!
//! [`strip_css_hooks`] is the port of the Python function of that name (class
//! attributes and `!important` style attributes); its vectors are
//! `tests/css_hooks_vectors.txt`.

use regex::Regex;
use std::sync::LazyLock;

const WRAPPER_ATTR: &str = "data-mmdr-kind";
const SPACE: &[u8] = b" \t\r\n\x0c";
const SKIPPED: [(&str, &str); 3] = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")];

fn is_space(byte: u8) -> bool {
    SPACE.contains(&byte)
}

/// The `<g ...>` tag at `i`: `(end, is_wrapper, self_closing)`, or `None`
/// if it is malformed.
fn parse_g_open(svg: &str, i: usize) -> Option<(usize, bool, bool)> {
    let bytes = svg.as_bytes();
    let n = bytes.len();
    let mut j = i + 2;
    let mut is_wrapper = false;
    while j < n {
        let c = bytes[j];
        if is_space(c) {
            j += 1;
        } else if c == b'>' {
            return Some((j + 1, is_wrapper, false));
        } else if c == b'/' && bytes.get(j + 1) == Some(&b'>') {
            return Some((j + 2, is_wrapper, true));
        } else {
            let start = j;
            while j < n && !is_space(bytes[j]) && !b"=>/".contains(&bytes[j]) {
                j += 1;
            }
            if j == start {
                j += 1;
                continue;
            }
            let name = &svg[start..j];
            while j < n && is_space(bytes[j]) {
                j += 1;
            }
            if j < n && bytes[j] == b'=' {
                if name == WRAPPER_ATTR {
                    is_wrapper = true;
                }
                j += 1;
                while j < n && is_space(bytes[j]) {
                    j += 1;
                }
                if j < n && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let close = svg[j + 1..].find(char::from(bytes[j]))?;
                    j += 1 + close + 1;
                } else {
                    while j < n && !is_space(bytes[j]) && bytes[j] != b'>' {
                        j += 1;
                    }
                }
            }
        }
    }
    None
}

/// The index after `</g >` if the tag at `i` closes a `<g>`.
fn g_close_end(svg: &str, i: usize) -> Option<usize> {
    let bytes = svg.as_bytes();
    let mut j = i + 3;
    while j < bytes.len() && is_space(bytes[j]) {
        j += 1;
    }
    (bytes.get(j) == Some(&b'>')).then_some(j + 1)
}

/// `svg` without its element wrappers; every other byte is unchanged.
pub fn strip(svg: &str) -> String {
    let bytes = svg.as_bytes();
    let mut removed: Vec<(usize, usize)> = Vec::new();
    // A wrapper's open-tag span, or `None` for a plain `<g>`.
    let mut stack: Vec<Option<(usize, usize)>> = Vec::new();
    let mut i = 0;
    while let Some(offset) = svg[i..].find('<') {
        i += offset;
        let rest = &svg[i..];
        let close_end = if rest.starts_with("</g") {
            g_close_end(svg, i)
        } else {
            None
        };
        if let Some((open, close)) = SKIPPED.iter().find(|(open, _)| rest.starts_with(open)) {
            match rest[open.len()..].find(close) {
                Some(end) => i += open.len() + end + close.len(),
                None => break,
            }
        } else if let Some(end) = close_end {
            if let Some(Some(open_span)) = stack.pop() {
                removed.push(open_span);
                removed.push((i, end));
            }
            i = end;
        } else if rest.starts_with("<g")
            && bytes
                .get(i + 2)
                .is_some_and(|c| is_space(*c) || *c == b'>' || *c == b'/')
        {
            let Some((end, is_wrapper, self_closing)) = parse_g_open(svg, i) else {
                i += 1;
                continue;
            };
            if self_closing {
                if is_wrapper {
                    removed.push((i, end));
                }
            } else {
                stack.push(is_wrapper.then_some((i, end)));
            }
            i = end;
        } else {
            i += 1;
        }
    }
    removed.sort_unstable();
    let mut out = String::with_capacity(svg.len());
    let mut pos = 0;
    for (start, end) in removed {
        out.push_str(&svg[pos..start]);
        pos = end;
    }
    out.push_str(&svg[pos..]);
    out
}

static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<[A-Za-z][^<>]*>").expect("tag pattern"));
static CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#" class="[^"]*""#).expect("class pattern"));
static IMPORTANT_STYLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#" style="[^"]*!important[^"]*""#).expect("important style pattern")
});

/// `svg` without `class` attributes and `!important` style attributes; only
/// text inside a tag is touched.
pub fn strip_css_hooks(svg: &str) -> String {
    TAG.replace_all(svg, |tag: &regex::Captures<'_>| {
        let without_class = CLASS.replace_all(&tag[0], "");
        IMPORTANT_STYLE.replace_all(&without_class, "").into_owned()
    })
    .into_owned()
}

/// `(name, input, stripped)` for every case of a shared vectors file.
#[cfg(test)]
fn load_vectors(file: &str) -> Vec<(String, String, String)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(file);
    // A Windows checkout may hold the file with CRLF line ends.
    let text = std::fs::read_to_string(&path)
        .expect("read vectors")
        .replace("\r\n", "\n");
    let (mut cases, mut name) = (Vec::new(), String::new());
    let (mut input, mut output): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    let mut state = None;
    for line in text.split('\n') {
        if let Some(word) = line.strip_prefix("@@ ") {
            match word {
                "stripped" => state = Some(false),
                "end" => {
                    cases.push((name.clone(), input.join("\n"), output.join("\n")));
                    state = None;
                }
                _ => {
                    name = word.to_string();
                    (input, output) = (Vec::new(), Vec::new());
                    state = Some(true);
                }
            }
        } else {
            match state {
                Some(true) => input.push(line),
                Some(false) => output.push(line),
                None => {}
            }
        }
    }
    cases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_matches_python_vectors() {
        let cases = load_vectors("element_groups_vectors.txt");
        assert!(cases.len() >= 10, "vectors file has {} cases", cases.len());
        for (name, input, expected) in cases {
            assert_eq!(strip(&input), expected, "vector {name}");
            assert_eq!(
                strip(&expected),
                expected,
                "vector {name} is not idempotent"
            );
        }
    }

    #[test]
    fn strip_css_hooks_matches_python_vectors() {
        let cases = load_vectors("css_hooks_vectors.txt");
        assert!(cases.len() >= 8, "vectors file has {} cases", cases.len());
        for (name, input, expected) in cases {
            assert_eq!(strip_css_hooks(&input), expected, "vector {name}");
            assert_eq!(
                strip_css_hooks(&expected),
                expected,
                "vector {name} is not idempotent"
            );
        }
    }
}
