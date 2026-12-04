//! Escape codes in diagram text: Mermaid's `#quot;`, `#35;` and HTML's
//! `&quot;`, `&#35;`, `&#x23;`.
//!
//! A writer escapes a character that Mermaid would otherwise read as syntax,
//! so the code must not turn back into that character before the line is
//! parsed. [`encode_escapes`] therefore swaps each code for a stand-in before
//! parsing, and [`restore_text`] swaps the stand-ins for their characters in
//! the parsed diagram, before layout measures any text.
//!
//! A character that no parser reads as syntax, one neither ASCII nor
//! whitespace (♥, é), needs no stand-in and is written straight in. An ASCII
//! or whitespace character `c` is stood in for by `U+100000 + c`, in a
//! private-use plane no Mermaid text uses; a source that does use it is left
//! undecoded.
//!
//! Comment and directive lines, front matter, and `style`, `classDef` and
//! `linkStyle` lines keep their codes: there `#123;` is a colour followed by
//! the end of the statement, as Mermaid also reads it.

mod graph;
mod names;

use std::borrow::Cow;

use once_cell::sync::Lazy;
use regex::{Captures, Regex};

pub(super) use graph::RestoreText;

/// The first stand-in; the stand-in for `c` is `PLACEHOLDER_BASE + c`.
const PLACEHOLDER_BASE: u32 = 0x10_0000;

/// What a code for no character, such as `#0;`, is drawn as, as in a browser.
const REPLACEMENT: char = '\u{FFFD}';

/// Lines starting with these words set styles, whose colours end in `;`.
const STYLE_WORDS: [&str; 3] = ["style", "classDef", "linkStyle"];

#[expect(
    clippy::unwrap_used,
    reason = "constant regex literal, independent of user input; a syntax error would panic on first use in any parser test, never on user input"
)]
static ESCAPE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?:#|&#)(?P<decimal>[0-9]+);|&#[xX](?P<hex>[0-9A-Fa-f]+);|[#&](?P<name>[A-Za-z][A-Za-z0-9]*);",
    )
    .unwrap()
});

/// `input` with each escape code that names a character swapped for that
/// character or its stand-in. Borrowed when nothing was swapped.
pub(super) fn encode_escapes(input: &str) -> Cow<'_, str> {
    if !input.contains(['#', '&']) || input.chars().any(is_placeholder) {
        return Cow::Borrowed(input);
    }
    let mut encoded = String::with_capacity(input.len());
    let mut changed = false;
    let mut in_frontmatter = false;
    for line in input.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed == "---" {
            in_frontmatter = !in_frontmatter;
        }
        if in_frontmatter || keeps_codes(trimmed) {
            encoded.push_str(line);
            continue;
        }
        let line_encoded = ESCAPE_RE.replace_all(line, encode_one);
        changed |= *line_encoded != *line;
        encoded.push_str(&line_encoded);
    }
    if changed {
        Cow::Owned(encoded)
    } else {
        Cow::Borrowed(input)
    }
}

/// Whether a line keeps its codes as written.
fn keeps_codes(trimmed: &str) -> bool {
    if trimmed.starts_with("%%") || trimmed == "---" {
        return true;
    }
    let first_word = trimmed.split_whitespace().next().unwrap_or_default();
    STYLE_WORDS.contains(&first_word)
}

/// The text one matched code is swapped for: its character's stand-in, or
/// the code itself when it names no character Mermaid knows.
fn encode_one(code: &Captures<'_>) -> String {
    match character_of(code) {
        Some(ch) => stand_in(ch).to_string(),
        None => code[0].to_string(),
    }
}

/// The character a code names; `None` for a name not in the table.
fn character_of(code: &Captures<'_>) -> Option<char> {
    if let Some(decimal) = code.name("decimal") {
        return Some(shown_character(decimal.as_str().parse().ok()));
    }
    if let Some(hex) = code.name("hex") {
        return Some(shown_character(u32::from_str_radix(hex.as_str(), 16).ok()));
    }
    let name = code.name("name")?.as_str();
    let index = names::NAMED
        .binary_search_by(|(known, _)| known.cmp(&name))
        .ok()?;
    Some(names::NAMED[index].1)
}

/// The character a code point is drawn as: a tab or line break as a space,
/// as HTML collapses it, and a control character, a surrogate or a number
/// past Unicode as [`REPLACEMENT`], since none can be drawn or written to SVG.
fn shown_character(code_point: Option<u32>) -> char {
    match code_point.and_then(char::from_u32) {
        Some('\t' | '\n' | '\r') => ' ',
        Some(ch) if ch.is_control() => REPLACEMENT,
        Some(ch) => ch,
        None => REPLACEMENT,
    }
}

/// What the source holds in place of `ch` while it is parsed.
fn stand_in(ch: char) -> char {
    if !ch.is_ascii() && !ch.is_whitespace() {
        return ch;
    }
    char::from_u32(PLACEHOLDER_BASE + u32::from(ch)).unwrap_or(REPLACEMENT)
}

fn is_placeholder(ch: char) -> bool {
    u32::from(ch) >= PLACEHOLDER_BASE
}

/// `text` with each stand-in swapped back for its character.
fn restore(text: &mut String) {
    if !text.chars().any(is_placeholder) {
        return;
    }
    *text = text.chars().map(original_of).collect();
}

fn original_of(ch: char) -> char {
    if !is_placeholder(ch) {
        return ch;
    }
    char::from_u32(u32::from(ch) - PLACEHOLDER_BASE).unwrap_or(REPLACEMENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(input: &str) -> String {
        let mut text = encode_escapes(input).into_owned();
        restore(&mut text);
        text
    }

    #[test]
    fn mermaid_and_html_codes_name_their_characters() {
        assert_eq!(decoded("#quot;a#quot; &quot;b&quot;"), "\"a\" \"b\"");
        assert_eq!(decoded("#35; &#35; &#x23; &#X23;"), "# # # #");
        assert_eq!(decoded("#9829; &hearts; #hearts;"), "♥ ♥ ♥");
        assert_eq!(decoded("&amp; &lt; &gt; &apos;"), "& < > '");
    }

    #[test]
    fn syntax_characters_are_stood_in_for_while_the_line_is_parsed() {
        let encoded = encode_escapes("A[#91;x#93; #59; #quot;]");
        // Only the shape's own brackets are left for the parser to read.
        assert_eq!(encoded.matches(['[', ']']).count(), 2, "{encoded}");
        assert!(!encoded.contains([';', '"']), "{encoded}");
    }

    #[test]
    fn a_character_that_is_not_syntax_is_written_straight_in() {
        assert_eq!(encode_escapes("#9829; #eacute;"), "♥ é");
    }

    #[test]
    fn whitespace_is_stood_in_for_so_parsing_does_not_trim_or_split_at_it() {
        let encoded = encode_escapes("a#nbsp;b#32;c");
        assert!(!encoded.contains(char::is_whitespace), "{encoded:?}");
        assert_eq!(decoded("a#nbsp;b#32;c"), "a\u{A0}b c");
    }

    #[test]
    fn a_code_for_no_drawable_character_is_drawn_as_the_replacement_character() {
        assert_eq!(
            decoded("#0; #1; &#xD800; #99999999999;"),
            "\u{FFFD} \u{FFFD} \u{FFFD} \u{FFFD}"
        );
        assert_eq!(decoded("a#10;b#9;c"), "a b c");
    }

    #[test]
    fn an_unknown_name_or_a_bare_hash_is_left_as_written() {
        for text in [
            "#nosuch;", "&nosuch;", "#x41;", "# 35;", "#;", "&;", "a & b",
        ] {
            assert_eq!(encode_escapes(text), text);
        }
    }

    #[test]
    fn style_comment_and_front_matter_lines_keep_their_codes() {
        let source = "---\ntitle: #quot;\n---\nflowchart LR\n%% #quot;\nstyle A fill:#123;\n  classDef c fill:#fff;\nlinkStyle 0 stroke:#123;\nA[#quot;]\n";
        assert_eq!(
            decoded(source),
            "---\ntitle: #quot;\n---\nflowchart LR\n%% #quot;\nstyle A fill:#123;\n  classDef c fill:#fff;\nlinkStyle 0 stroke:#123;\nA[\"]\n"
        );
    }

    #[test]
    fn a_source_without_codes_is_borrowed() {
        assert!(matches!(
            encode_escapes("flowchart LR\n A --> B"),
            Cow::Borrowed(_)
        ));
        assert!(matches!(encode_escapes("A[#x41;] & B"), Cow::Borrowed(_)));
    }

    #[test]
    fn a_source_already_using_the_stand_in_plane_is_left_undecoded() {
        let source = "A[\u{100041} #quot;]";
        assert_eq!(encode_escapes(source), source);
    }

    #[test]
    fn the_name_table_is_sorted_for_its_binary_search() {
        assert!(names::NAMED.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
