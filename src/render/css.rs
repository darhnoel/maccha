//! `themeCSS`: scoping a stylesheet to one diagram, and the check a
//! stylesheet from an untrusted `%%{init}%%` directive must pass.
//!
//! mermaid.js scopes all CSS under the `<svg>`'s `id`. We scope under a
//! class on the root (`.mmdr-css-<hash> `), so two diagrams inlined in one
//! page do not style each other and the page's own elements are not hit.
//!
//! One hand-written scanner: comments and strings are copied verbatim and
//! never searched; declarations are never touched.

/// The scope class for the stylesheet `css`: `mmdr-css-` and the 8 lowercase
/// hex digits of its FNV-1a 32 hash. The same CSS always gives the same
/// class, so output stays deterministic.
pub(crate) fn scope_token(css: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in css.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("mmdr-css-{hash:08x}")
}

/// What the scanner is looking at after `skip_inert`.
enum Token {
    /// A byte of CSS proper, at this index.
    Byte(usize, u8),
    End,
}

/// A cursor over CSS that steps over comments and strings as units.
struct Scanner<'a> {
    css: &'a str,
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(css: &'a str) -> Self {
        Self { css, pos: 0 }
    }

    /// The next byte outside comments and strings, advancing past it. A
    /// comment or string is skipped whole (to the end of input when it is
    /// not closed).
    fn next(&mut self) -> Token {
        let bytes = self.css.as_bytes();
        loop {
            let Some(&byte) = bytes.get(self.pos) else {
                return Token::End;
            };
            if byte == b'/' && bytes.get(self.pos + 1) == Some(&b'*') {
                self.pos = match self.css[self.pos + 2..].find("*/") {
                    Some(end) => self.pos + 2 + end + 2,
                    None => bytes.len(),
                };
            } else if byte == b'"' || byte == b'\'' {
                self.pos += 1;
                while let Some(&inner) = bytes.get(self.pos) {
                    // CSS ends an unclosed string at the line break, which
                    // is CSS proper again.
                    if matches!(inner, b'\n' | b'\r' | 0x0c) {
                        break;
                    }
                    self.pos += 1;
                    if inner == b'\\' {
                        self.pos = (self.pos + 1).min(bytes.len());
                    } else if inner == byte {
                        break;
                    }
                }
            } else if byte == b'\\' {
                // An escaped character (`\{`, `\"`) is part of a name.
                self.pos = (self.pos + 2).min(bytes.len());
            } else {
                let at = self.pos;
                self.pos += 1;
                return Token::Byte(at, byte);
            }
        }
    }
}

/// Whether every `{` of `css` has its `}`: counted outside comments and
/// strings, never negative, zero at the end.
pub(crate) fn braces_balanced(css: &str) -> bool {
    let mut scanner = Scanner::new(css);
    let mut depth = 0usize;
    loop {
        match scanner.next() {
            Token::Byte(_, b'{') => depth += 1,
            Token::Byte(_, b'}') => match depth.checked_sub(1) {
                Some(less) => depth = less,
                None => return false,
            },
            Token::Byte(..) => {}
            Token::End => return depth == 0,
        }
    }
}

/// `css` with every style rule's selectors prefixed by `.<scope> `, or
/// `None` when its braces do not balance.
///
/// `@media`, `@supports`, `@container` and `@layer` blocks are scoped
/// inside; every other at-rule (`@keyframes`, `@font-face`, `@import …;`)
/// is copied verbatim.
pub(crate) fn scope_css(css: &str, scope: &str) -> Option<String> {
    if !braces_balanced(css) {
        return None;
    }
    let mut out = String::with_capacity(css.len() + 16);
    let _ = scope_rules(css, scope, &mut out);
    Some(out)
}

/// Scopes the rules of `css` (a stylesheet, or the inside of a conditional
/// group rule) into `out`. `css` has balanced braces. Returns whether some
/// selector started with a sibling combinator.
fn scope_rules(css: &str, scope: &str, out: &mut String) -> bool {
    let mut outside = false;
    let mut rest = css;
    loop {
        // The prelude runs to the rule's `{`, or to the `;` of a statement.
        let mut scanner = Scanner::new(rest);
        let (at, byte) = loop {
            match scanner.next() {
                Token::Byte(at, byte @ (b'{' | b';')) => break (at, byte),
                Token::Byte(..) => {}
                Token::End => {
                    out.push_str(rest);
                    return outside;
                }
            }
        };
        let prelude = &rest[..at];
        if byte == b';' {
            out.push_str(&rest[..=at]);
            rest = &rest[at + 1..];
            continue;
        }
        let body_len = block_len(&rest[at + 1..]);
        let body = &rest[at + 1..at + 1 + body_len];
        match at_rule_name(prelude) {
            Some(name) if is_conditional_group(&name) => {
                out.push_str(prelude);
                out.push('{');
                outside |= scope_rules(body, scope, out);
                out.push('}');
            }
            Some(_) => {
                out.push_str(prelude);
                out.push('{');
                out.push_str(body);
                out.push('}');
            }
            None => {
                outside |= scope_selectors(prelude, scope, out);
                out.push('{');
                out.push_str(body);
                out.push('}');
            }
        }
        rest = &rest[(at + 1 + body_len + 1).min(rest.len())..];
    }
}

/// Length of the block body that starts right after a `{`: up to its
/// matching `}` (or all of `css` when there is none).
fn block_len(css: &str) -> usize {
    let mut scanner = Scanner::new(css);
    let mut depth = 0usize;
    loop {
        match scanner.next() {
            Token::Byte(_, b'{') => depth += 1,
            Token::Byte(at, b'}') => {
                if depth == 0 {
                    return at;
                }
                depth -= 1;
            }
            Token::Byte(..) => {}
            Token::End => return css.len(),
        }
    }
}

/// The lowercase name of the at-rule `prelude` opens (`media` for
/// ` @media (…)`), or `None` for a style rule.
fn at_rule_name(prelude: &str) -> Option<String> {
    let mut scanner = Scanner::new(prelude);
    loop {
        match scanner.next() {
            Token::Byte(_, byte) if byte.is_ascii_whitespace() => {}
            Token::Byte(at, b'@') => {
                let name: String = prelude[at + 1..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                return Some(name);
            }
            Token::Byte(..) | Token::End => return None,
        }
    }
}

/// At-rules whose block holds rules of its own.
fn is_conditional_group(name: &str) -> bool {
    matches!(
        name,
        "media" | "supports" | "container" | "layer" | "scope" | "starting-style"
    )
}

/// Writes the selector list `prelude` with `.<scope> ` before each selector.
/// Commas inside `()` or `[]` do not split the list. Returns whether one
/// of them started with a sibling combinator.
fn scope_selectors(prelude: &str, scope: &str, out: &mut String) -> bool {
    let mut outside = false;
    let mut scanner = Scanner::new(prelude);
    let mut nesting = 0usize;
    let mut start = 0usize;
    loop {
        match scanner.next() {
            Token::Byte(_, b'(' | b'[') => nesting += 1,
            Token::Byte(_, b')' | b']') => nesting = nesting.saturating_sub(1),
            Token::Byte(at, b',') if nesting == 0 => {
                outside |= scope_selector(&prelude[start..at], scope, out);
                out.push(',');
                start = at + 1;
            }
            Token::Byte(..) => {}
            Token::End => {
                return outside | scope_selector(&prelude[start..], scope, out);
            }
        }
    }
}

/// Writes one selector with the scope class before its first token, after
/// any leading whitespace and comments. An empty selector is copied as is.
/// Returns whether it started with a sibling combinator.
fn scope_selector(selector: &str, scope: &str, out: &mut String) -> bool {
    let mut scanner = Scanner::new(selector);
    let first = loop {
        match scanner.next() {
            Token::Byte(_, byte) if byte.is_ascii_whitespace() => {}
            // A string cannot start a selector; the scanner has skipped any.
            Token::Byte(at, _) => break Some(at),
            Token::End => break None,
        }
    };
    match first {
        // `.scope + p` would select the diagram's siblings in the page:
        // such a selector is replaced by one that matches nothing.
        Some(at) if starts_outside(&selector[at..]) => {
            out.push_str(&selector[..at]);
            out.push('.');
            out.push_str(scope);
            out.push_str(" :not(*)");
            return true;
        }
        Some(at) => {
            out.push_str(&selector[..at]);
            out.push('.');
            out.push_str(scope);
            out.push(' ');
            out.push_str(&selector[at..]);
        }
        None => out.push_str(selector),
    }
    false
}

/// Whether `selector` starts with a sibling combinator.
fn starts_outside(selector: &str) -> bool {
    selector.starts_with(['+', '~'])
}

/// Whether some selector of a style rule in `css` starts with a sibling
/// combinator, at any depth of conditional groups.
fn has_outside_selector(css: &str) -> bool {
    scope_rules(css, "s", &mut String::new())
}

/// What CSS from a `%%{init}%%` directive (written by whoever wrote the
/// diagram, who may not be trusted) must not contain: anything that can
/// close the `<style>` element, load a resource, or hide one of those
/// behind an escape.
const UNSAFE_IN_DIRECTIVE: &[&str] = &["<", ">", "\\", "url(", "src(", "image(", "image-set("];

/// The at-rules CSS from a directive may use: conditions and animations.
/// Any other could load a resource (`@import`, `@font-face`), reach outside
/// the diagram (`@scope`, `@starting-style`, `@page`) or is not known here.
const DIRECTIVE_AT_RULES: &[&str] = &[
    "media",
    "supports",
    "container",
    "layer",
    "keyframes",
    "-webkit-keyframes",
];

/// Whether CSS from a `%%{init}%%` directive may be written into the SVG.
/// Checked on the whole text, comments and strings included, in any letter
/// case. It fails on unbalanced braces, on a character XML cannot hold, on
/// an at-rule outside `DIRECTIVE_AT_RULES` and on a selector that starts
/// with a sibling combinator.
pub(crate) fn directive_css_is_safe(css: &str) -> bool {
    let lower = css.to_ascii_lowercase();
    let known_at_rules = lower.split('@').skip(1).all(|after| {
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        DIRECTIVE_AT_RULES.contains(&name.as_str())
    });
    braces_balanced(css)
        && known_at_rules
        && !css.chars().any(is_xml_forbidden)
        && !UNSAFE_IN_DIRECTIVE.iter().any(|bad| lower.contains(bad))
        && !has_outside_selector(css)
}

/// Characters an XML 1.0 document cannot contain, even escaped.
pub(crate) fn is_xml_forbidden(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_token_is_fnv1a() {
        assert_eq!(scope_token(""), "mmdr-css-811c9dc5");
        assert_eq!(scope_token("a"), "mmdr-css-e40c292c");
        assert_ne!(scope_token(".a{x:1}"), scope_token(".a{x:2}"));
    }

    #[test]
    fn scope_css_vectors() {
        // A Windows checkout may hold the file with CRLF line ends.
        let vectors = include_str!("../../tests/css/scope_vectors.txt").replace("\r\n", "\n");
        let mut seen = 0;
        for block in vectors.split("\n\n") {
            let lines: Vec<&str> = block
                .lines()
                .filter(|line| !line.starts_with('#') && !line.is_empty())
                .collect();
            let [input, expected] = lines[..] else {
                assert!(lines.is_empty(), "malformed vector: {block:?}");
                continue;
            };
            let input = input.strip_prefix("in:  ").expect(block);
            let expected = expected.strip_prefix("out: ").expect(block);
            let want = (expected != "NONE").then(|| expected.to_string());
            assert_eq!(scope_css(input, "s"), want, "{input}");
            seen += 1;
        }
        assert!(seen >= 9, "{seen} vectors");
    }

    #[test]
    fn scoping_keeps_whitespace_newlines_and_nested_groups() {
        let css =
            "\n.a ,\n  .b { x: 1 }\n@supports (x:y) {\n  @media print { c , d { y: 2 } }\n}\n";
        assert_eq!(
            scope_css(css, "s").unwrap(),
            "\n.s .a ,\n  .s .b { x: 1 }\n@supports (x:y) {\n  @media print { .s c , .s d { y: 2 } }\n}\n"
        );
        assert_eq!(scope_css("", "s").unwrap(), "");
        assert_eq!(
            scope_css("  /* only a comment */ ", "s").unwrap(),
            "  /* only a comment */ "
        );
        // Not closed: copied to the end, never read as CSS.
        assert_eq!(
            scope_css(".a{x:1}/* open", "s").unwrap(),
            ".s .a{x:1}/* open"
        );
        assert_eq!(
            scope_css("a[b=\"x,y\"],c{z:1}", "s").unwrap(),
            ".s a[b=\"x,y\"],.s c{z:1}"
        );
    }

    #[test]
    fn braces_are_counted_outside_comments_and_strings() {
        assert!(braces_balanced("a{b{}}"));
        assert!(braces_balanced("a{content:'}'}/* { */"));
        assert!(braces_balanced("a{content:\"\\\"}\"}"));
        assert!(!braces_balanced("a{"));
        assert!(!braces_balanced("}a{"));
    }

    #[test]
    fn a_string_ends_at_a_newline() {
        // CSS ends an unclosed string at the line break; what follows is
        // rules again and must be scoped.
        let css = "a{content:\"\n}html{color:red}b{content:\"}";
        assert_eq!(scope_css(css, "s"), None);
        let css = "a{content:\"x\n}html{color:red}";
        assert_eq!(
            scope_css(css, "s").unwrap(),
            ".s a{content:\"x\n}.s html{color:red}"
        );
    }

    #[test]
    fn selectors_cannot_reach_outside_the_diagram() {
        // A leading sibling combinator would select the root's siblings.
        assert_eq!(
            scope_css("+ p{display:none}a, ~ b{x:1}", "s").unwrap(),
            ".s :not(*){display:none}.s a, .s :not(*){x:1}"
        );
        // `@scope` and `@starting-style` hold rules, which are scoped.
        assert_eq!(
            scope_css("@scope (body){*{x:1}}@starting-style{html{y:2}}", "s").unwrap(),
            "@scope (body){.s *{x:1}}@starting-style{.s html{y:2}}"
        );
        // An escaped brace or quote is not a brace or a quote.
        assert_eq!(
            scope_css(".a\\{b{x:1}.c\\\"d{y:2}", "s").unwrap(),
            ".s .a\\{b{x:1}.s .c\\\"d{y:2}"
        );
    }

    #[test]
    fn directive_css_allows_only_known_at_rules_and_printable_text() {
        for good in [
            "@media print{.a{x:1}}",
            "@keyframes k{from{x:1}to{x:2}}.a{animation:k 1s}",
            "@supports (x:y){.a{x:1}}",
            ".a{x:1}\n\t.b{y:2}\r\n",
        ] {
            assert!(directive_css_is_safe(good), "{good}");
        }
        for bad in [
            "@scope (body){*{position:fixed}}",
            "@starting-style{html{x:1}}",
            "@property --x{syntax:'*';inherits:false}",
            "@page{margin:0}",
            "@charset \"x\";",
            "@ media print{a{x:1}}",
            ".a{x:1}\u{1}",
            ".a{x:1}\u{0}",
            ".a{x:1}\u{c}",
            "+ p{display:none}",
            "a, ~ b{x:1}",
        ] {
            assert!(!directive_css_is_safe(bad), "{bad:?}");
        }
    }

    #[test]
    fn directive_css_is_safe_cases() {
        assert!(directive_css_is_safe(".node rect{fill:red}"));
        assert!(directive_css_is_safe(".a,.b{stroke:#00f;stroke-width:2px}"));
        for bad in [
            "a>b{x:1}",
            "a{background:URL(x)}",
            "@IMPORT \"x\";",
            "a{<}",
            "a{x:1",
            "a{background:u\\72l(x)}",
            "a{background:image-set(\"x\" 1x)}",
            "@font-face{font-family:x}",
            "/* url( */a{x:1}",
        ] {
            assert!(!directive_css_is_safe(bad), "{bad}");
        }
    }
}
