//! Non-fatal problems found while rendering, and the strict-mode error that
//! turns them into a failure.

use std::fmt;

/// A problem that did not stop the render but may make the output wrong.
///
/// Collected by [`crate::render_with_warnings`] and [`crate::text::with_font_set`],
/// deduplicated by text and script. A warning recorded inside a nested
/// `with_font_set` (or a render entry point, which opens one) is returned by
/// that inner call and also reaches every enclosing scope.
///
/// New variants may be added without a semver break.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RenderWarning {
    /// No font in the active [`crate::text::FontSet`] covers some text, so it
    /// was measured as one em per grapheme and may render as boxes.
    MissingGlyphs {
        /// The text run that could not be resolved.
        text: String,
        /// The Unicode script of the run, e.g. `"Khmer"`.
        script: String,
        /// The diagram element the text belongs to, when known.
        element_id: Option<String>,
    },
}

impl fmt::Display for RenderWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingGlyphs { text, script, .. } => {
                write!(f, "missing glyphs for {script} text \"{text}\"")
            }
        }
    }
}

/// Returned instead of output when `RenderOptions::strict_fonts` is set and
/// the render produced [`RenderWarning`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingGlyphsError {
    /// Every warning the render produced, in the order first seen.
    pub warnings: Vec<RenderWarning>,
}

impl fmt::Display for MissingGlyphsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("strict fonts: ")?;
        for (i, warning) in self.warnings.iter().enumerate() {
            if i > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{warning}")?;
        }
        Ok(())
    }
}

impl std::error::Error for MissingGlyphsError {}

/// An SVG together with the warnings produced while rendering it.
///
/// Fields may be added without a semver break.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RenderOutput {
    /// The rendered SVG document.
    pub svg: String,
    /// Warnings in the order first seen, deduplicated.
    pub warnings: Vec<RenderWarning>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_glyphs_display_names_script_and_text() {
        let warning = RenderWarning::MissingGlyphs {
            text: "សួស្តី".into(),
            script: "Khmer".into(),
            element_id: None,
        };
        assert_eq!(warning.to_string(), "missing glyphs for Khmer text \"សួស្តី\"");
        let error = MissingGlyphsError {
            warnings: vec![warning.clone(), warning],
        };
        assert_eq!(
            error.to_string(),
            "strict fonts: missing glyphs for Khmer text \"សួស្តី\"; \
             missing glyphs for Khmer text \"សួស្តី\""
        );
    }
}
