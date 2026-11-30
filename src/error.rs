//! Typed errors for mermaid diagrams.
//!
//! [`Error`] is what the public render and measure functions return: it
//! tells a syntax error ([`ParseError`]) from missing fonts
//! ([`MissingGlyphsError`](crate::MissingGlyphsError)) and, with the
//! `scene` feature, from a [`SceneError`]. Callers (CMSs, editors, LLM
//! correction loops) can classify failures and produce actionable
//! diagnostics without scraping error strings.
//!
//! See `docs/error_tracking.md` for the line/column conventions
//! detection paths follow.

/// Typed parse errors surfaced by [`parse_mermaid_strict`]
/// (defined in `lib.rs`) and downstream strict entry points.
///
/// Line numbers are 1-based and count the raw input lines
/// before any `%%`-style comment stripping. Column numbers are
/// 1-based UTF-8 character offsets within the reported line
/// (not byte offsets).
///
/// This enum is `#[non_exhaustive]` so new variants can be added
/// without breaking semver. Matchers should include a wildcard
/// arm or upgrade with each release.
///
/// [`parse_mermaid_strict`]: crate::parse_mermaid_strict
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ParseError {
    /// A sequence, flowchart, or class/state diagram referenced
    /// a participant or node id that was never declared, at a
    /// site where auto-creation is not applied.
    #[error("unknown participant '{name}' at line {line}")]
    UnknownParticipant {
        /// The undeclared name as it appeared in the source.
        name: String,
        /// 1-based line number of the reference.
        line: u32,
        /// Declared names that are similar to `name`; may be
        /// empty. Useful for "did you mean?" suggestions.
        candidates: Vec<String>,
    },

    /// A `subgraph`, `group`, `alt`, `opt`, `loop`, or other
    /// block-style construct was opened but never closed with
    /// its matching `end` before EOF.
    #[error("unclosed subgraph opened at line {opened_at}")]
    UnclosedSubgraph {
        /// 1-based line number of the opening `subgraph` (or
        /// equivalent) keyword.
        opened_at: u32,
    },

    /// A token appeared where a different token was expected
    /// (e.g. a line started with an arrow operator and no
    /// source node, or a quoted string was not closed).
    #[error("unexpected token '{found}' at {line}:{col}; expected {expected}")]
    UnexpectedToken {
        /// 1-based line number.
        line: u32,
        /// 1-based character-column number.
        col: u32,
        /// The token or fragment that was actually encountered.
        found: String,
        /// A short human-readable description of what would
        /// have been valid here (e.g. `"node identifier"`,
        /// `"matching subgraph"`).
        expected: String,
    },

    /// A directive such as `%%{init: ... }%%` was present but
    /// could not be parsed. Typical causes: invalid JSON inside
    /// the `init` block, unsupported directive name, or a
    /// malformed opening/closing fence.
    #[error("invalid directive '{directive}' at {line}:{col}: {reason}")]
    InvalidDirective {
        /// 1-based line number of the directive opening.
        line: u32,
        /// 1-based character-column number of the directive
        /// opening.
        col: u32,
        /// The directive name (e.g. `"init"`), or `"unknown"`
        /// if the name itself could not be extracted.
        directive: String,
        /// Short human-readable reason explaining what failed
        /// (e.g. `"JSON parse error: expected comma at 1:42"`).
        reason: String,
    },

    /// `RenderOptions::strict_fonts` was set and some text had no
    /// covering font. Only [`render_strict`] returns this variant;
    /// it is not a syntax error.
    ///
    /// [`render_strict`]: crate::render_strict
    #[error(transparent)]
    MissingGlyphs(#[from] crate::MissingGlyphsError),
}

/// Everything the public render and measure functions can fail with.
///
/// Match on the variant to tell a syntax error from missing fonts. The enum
/// is `#[non_exhaustive]`, so include a wildcard arm. Each variant forwards
/// `Display` and `source` to the error it wraps.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The diagram could not be parsed.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// `RenderOptions::strict_fonts` was set and some text had no covering
    /// font.
    #[error(transparent)]
    MissingGlyphs(#[from] crate::MissingGlyphsError),
    /// The diagram could not become a vector scene.
    #[cfg(feature = "scene")]
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// The diagram could not become a PNG, such as a scale that is not a
    /// positive finite number.
    #[cfg(feature = "png")]
    #[error(transparent)]
    Png(#[from] PngError),
}

/// Why a diagram could not become a PNG, such as an invalid scale or
/// background color, or an image too large to allocate.
///
/// Opaque: read it through `Display` and [`std::error::Error::source`].
#[cfg(feature = "png")]
pub struct PngError(anyhow::Error);

#[cfg(feature = "png")]
impl PngError {
    pub(crate) fn new(error: anyhow::Error) -> Self {
        Self(error)
    }
}

#[cfg(feature = "png")]
impl std::fmt::Display for PngError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(feature = "png")]
impl std::fmt::Debug for PngError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}

#[cfg(feature = "png")]
impl std::error::Error for PngError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

/// Why a diagram could not become a vector scene, such as an unsupported
/// vector effect or no fonts for its labels.
///
/// Opaque: read it through `Display` and [`std::error::Error::source`].
#[cfg(feature = "scene")]
pub struct SceneError(anyhow::Error);

#[cfg(feature = "scene")]
impl SceneError {
    pub(crate) fn new(error: anyhow::Error) -> Self {
        Self(error)
    }
}

#[cfg(feature = "scene")]
impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(feature = "scene")]
impl std::fmt::Debug for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}

#[cfg(feature = "scene")]
impl std::error::Error for SceneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

// `ParseError` stays convertible into `anyhow::Error` for callers that use
// `anyhow` themselves; the derived `std::error::Error` is all that takes.
#[cfg(test)]
mod anyhow_bridge_is_derived {
    use super::ParseError;
    // Compile-time check: ParseError implements std::error::Error
    // via thiserror, which is all anyhow needs for auto-conversion.
    const _: fn() = || {
        fn assert_error<E: std::error::Error + Send + Sync + 'static>() {}
        assert_error::<ParseError>();
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_error_implements_display() {
        let e = ParseError::UnclosedSubgraph { opened_at: 7 };
        assert_eq!(format!("{e}"), "unclosed subgraph opened at line 7");
    }

    #[test]
    fn parse_error_unexpected_token_shape() {
        let e = ParseError::UnexpectedToken {
            line: 3,
            col: 5,
            found: "-->".into(),
            expected: "node identifier".into(),
        };
        assert_eq!(
            format!("{e}"),
            "unexpected token '-->' at 3:5; expected node identifier"
        );
    }

    #[test]
    fn parse_error_invalid_directive_shape() {
        let e = ParseError::InvalidDirective {
            line: 1,
            col: 1,
            directive: "init".into(),
            reason: "JSON parse error: expected '}'".into(),
        };
        assert_eq!(
            format!("{e}"),
            "invalid directive 'init' at 1:1: JSON parse error: expected '}'"
        );
    }

    #[test]
    fn parse_error_is_anyhow_convertible() {
        let e: anyhow::Error = ParseError::UnclosedSubgraph { opened_at: 2 }.into();
        assert!(e.to_string().contains("unclosed subgraph"));
    }

    #[test]
    fn parse_error_converts_and_displays_unchanged() {
        let e: Error = ParseError::UnclosedSubgraph { opened_at: 3 }.into();
        assert!(matches!(
            e,
            Error::Parse(ParseError::UnclosedSubgraph { opened_at: 3 })
        ));
        assert_eq!(
            e.to_string(),
            ParseError::UnclosedSubgraph { opened_at: 3 }.to_string()
        );
    }

    #[test]
    fn strict_fonts_error_is_matchable() {
        use crate::text::FontSet;
        use crate::{RenderOptions, RenderWarning, render_with_warnings};
        use std::sync::Arc;

        let fonts = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .build();
        let options = RenderOptions::default()
            .with_fonts(Arc::new(fonts))
            .with_strict_fonts(true);
        let err = render_with_warnings("flowchart LR; A[សួស្តី]-->B", options)
            .map(|_| ())
            .unwrap_err();
        let Error::MissingGlyphs(m) = err else {
            panic!("expected MissingGlyphs, got {err:?}");
        };
        assert!(!m.warnings.is_empty());
        assert!(matches!(
            &m.warnings[0],
            RenderWarning::MissingGlyphs { script, .. } if script == "Khmer"
        ));
    }

    #[cfg(feature = "scene")]
    #[test]
    fn scene_error_keeps_message_and_chain() {
        use crate::{RenderOptions, render_scene};
        use std::sync::Arc;

        let fonts = crate::text::FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .build();
        let options = RenderOptions::default().with_fonts(Arc::new(fonts));
        let err = render_scene("flowchart LR; A-->B", options).unwrap_err();
        let Error::Scene(e) = &err else {
            panic!("expected Error::Scene, got {err:?}");
        };
        assert_eq!(
            e.to_string(),
            "vector scene labels require installed or supplied fonts"
        );
        // The `{:#}` string recorded by the same call on tag `m25`, where
        // `render_scene` returned an `anyhow::Error`.
        assert_eq!(
            format!("{:#}", anyhow::Error::from(err)),
            "vector scene labels require installed or supplied fonts"
        );
    }

    #[test]
    fn error_is_send_sync_static() {
        fn assert<T: std::error::Error + Send + Sync + 'static>() {}
        assert::<Error>();
    }
}
