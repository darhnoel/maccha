#![deny(clippy::unwrap_used, clippy::expect_used)]
#![allow(clippy::field_reassign_with_default)]
#![allow(clippy::manual_strip)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::redundant_locals)]
#![allow(clippy::manual_clamp)]
#![allow(clippy::question_mark)]
#![allow(clippy::if_same_then_else)]
// The public-API nameability gate (scripts/check_public_api.py, CI "Check
// public API"): every type a public signature reaches must be nameable.
#![cfg_attr(
    maccha_api_check,
    deny(unnameable_types),
    allow(dead_code, unused_imports)
)]

//! # mmdr - Fast Mermaid Diagram Renderer
//!
//! A pure Rust implementation of Mermaid diagram rendering, providing 100-600x
//! faster rendering than mermaid-cli by eliminating browser dependencies.
//!
//! ## Quick Start
//!
//! ```rust
//! use maccha::{render, render_with_options, RenderOptions};
//!
//! let diagram = r#"
//! flowchart LR
//!     A[Start] --> B{Decision}
//!     B -->|Yes| C[OK]
//!     B -->|No| D[Cancel]
//! "#;
//!
//! // Simple one-liner
//! let svg = render(diagram).unwrap();
//!
//! // With options
//! let svg = render_with_options(diagram, RenderOptions::default()).unwrap();
//! ```
//!
//! ## Supported Diagram Types
//!
//! - **Flowcharts** (`flowchart` / `graph`): TD, TB, LR, RL, BT directions
//! - **Sequence Diagrams** (`sequenceDiagram`)
//! - **Class Diagrams** (`classDiagram`)
//! - **State Diagrams** (`stateDiagram-v2`)
//! - **ER Diagrams** (`erDiagram`)
//! - **Pie Charts** (`pie`)
//! - **XY Charts** (`xychart`)
//! - **Quadrant Charts** (`quadrantChart`)
//! - **Gantt** (`gantt`)
//! - **Timeline** (`timeline`)
//! - **Journey** (`journey`)
//! - **Mindmap** (`mindmap`)
//! - **Git Graph** (`gitGraph`)
//!
//! ## Features
//!
//! - Pure Rust, no browser or Node.js required
//! - ~3ms cold start vs ~2500ms for mermaid-cli
//! - ~15MB memory vs ~300MB for mermaid-cli
//! - SVG output, plus PNG output in the `mmdr` CLI
//! - Customizable themes and layout configuration
//!
//! ## Cargo Features
//!
//! - **`png`** (default) - `render_png` (the PNG `mmdr` writes, plus a
//!   scale and a background color), `mmdr`'s PNG output, the `usvg` re-export
//!   and `FontSet::usvg_options`. Disable for SVG-only usage.
//! - **`bundled-fonts`** (default) - embeds Noto Sans Khmer (OFL, ~136 KB) so
//!   Khmer labels render without installed Khmer fonts. See [`text::FontSet`].
//! - **`scene`** (optional) - Renderer-neutral native vector commands via SVG/usvg
//!   normalization. Independent of `png`, with no rasterization.
//!
//! For minimal dependencies (e.g., embedding in other tools like Zola):
//!
//! ```toml
//! [dependencies]
//! maccha = { version = "0.1.4", default-features = false }
//! ```

/// Guards that the public configuration types stay `#[non_exhaustive]`: a
/// struct literal or functional-update expression from another crate must not
/// compile, so adding a field is never a breaking change.
///
/// ```compile_fail,E0639
/// let _ = maccha::LayoutConfig { node_spacing: 1.0, ..Default::default() };
/// ```
///
/// ```compile_fail,E0639
/// let _ = maccha::Theme { ..maccha::Theme::modern() };
/// ```
///
/// The supported way to customize a value:
///
/// ```
/// let mut layout = maccha::LayoutConfig::default();
/// layout.node_spacing = 1.0;
/// let mut theme = maccha::Theme::modern();
/// theme.font_size = 14.0;
/// ```
mod non_exhaustive_struct_guards {}

/// Guards that `SceneCommand` stays `#[non_exhaustive]`: an exhaustive `match`
/// from another crate must not compile, so a new command is not a breaking
/// change.
///
/// ```compile_fail,E0004
/// fn count(command: &maccha::SceneCommand) -> u32 {
///     match command {
///         maccha::SceneCommand::FillPath { .. } => 1,
///         maccha::SceneCommand::PushClip { .. } => 2,
///         maccha::SceneCommand::PopClip => 3,
///         maccha::SceneCommand::PushLayer { .. } => 4,
///         maccha::SceneCommand::PopLayer => 5,
///     }
/// }
/// ```
///
/// With a wildcard arm the same match compiles:
///
/// ```
/// fn count(command: &maccha::SceneCommand) -> u32 {
///     match command {
///         maccha::SceneCommand::FillPath { .. } => 1,
///         maccha::SceneCommand::PushClip { .. } => 2,
///         maccha::SceneCommand::PopClip => 3,
///         maccha::SceneCommand::PushLayer { .. } => 4,
///         maccha::SceneCommand::PopLayer => 5,
///         _ => 0,
///     }
/// }
/// ```
#[cfg(feature = "scene")]
mod non_exhaustive_enum_guards {}

mod config;
mod edge_geometry;
mod element_ids;
mod error;
mod ir;
mod layout;
mod parser;
mod pipeline;
#[cfg(feature = "png")]
mod png;
mod render;
#[cfg(feature = "scene")]
mod scene;
pub mod text;
mod theme;
mod validator;
mod warnings;

/// Everything that was public before the API was narrowed, kept for the
/// `mmdr` CLI, tests and benches. Not part of the supported API: it may change
/// in any release.
#[doc(hidden)]
#[cfg(not(maccha_api_check))]
#[path = "internal.rs"]
pub mod __internal;

pub use config::{
    C4Config, FlowchartAutoSpacingBucket, FlowchartAutoSpacingConfig, FlowchartLayoutConfig,
    FlowchartLayoutEngine, FlowchartObjectiveConfig, FlowchartRoutingConfig, GitGraphConfig,
    LayoutConfig, MindmapConfig, PieConfig, PieRenderMode, RequirementConfig, TimelineConfig,
    TreemapConfig, TreemapRenderMode,
};
#[cfg(feature = "png")]
pub use error::PngError;
#[cfg(feature = "scene")]
pub use error::SceneError;
pub use error::{Error, ParseError};
#[cfg(feature = "png")]
pub use png::{PngOptions, render_png};
pub use render::SvgDimensions;
#[cfg(feature = "scene")]
pub use scene::{
    BlendMode, Color, FillRule, GradientStop, Paint, PathCommand, Scene, SceneCommand, render_scene,
};
pub use theme::Theme;
pub use warnings::{MissingGlyphsError, RenderOutput, RenderWarning};

/// The `usvg` crate this build renders with: the version whose
/// `usvg::Options` [`text::FontSet::usvg_options`] returns. Rasterize with
/// `maccha::usvg` (and a `resvg` of the same version) rather than a
/// separately pinned `usvg`, so the options type matches.
#[cfg(any(feature = "png", feature = "scene"))]
pub use usvg;

use std::sync::Arc;

use config::{Config, RenderConfig, merge_init_config};
use layout::compute_layout;
use pipeline::{measure_with_dimensions, parse_mermaid_strict};
use render::render_svg;
use text::{FontSet, with_font_set};

/// Options for the high-level `render` function.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct RenderOptions {
    /// Theme to use for colors and styling.
    pub theme: Theme,
    /// Layout configuration (spacing, etc.).
    pub layout: LayoutConfig,
    /// Fonts to measure and draw text with; `None` uses the set of an
    /// enclosing [`text::with_font_set`], else [`FontSet::default_set`].
    pub fonts: Option<Arc<FontSet>>,
    /// Fail with [`MissingGlyphsError`] instead of rendering when some text
    /// has no font that covers it.
    pub strict_fonts: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            theme: Theme::modern(),
            layout: LayoutConfig::default(),
            fonts: None,
            strict_fonts: false,
        }
    }
}

impl RenderOptions {
    /// Create options with the modern theme (default).
    pub fn modern() -> Self {
        Self::default()
    }

    /// Create options with the classic Mermaid theme.
    pub fn mermaid_default() -> Self {
        Self {
            theme: Theme::mermaid_default(),
            ..Self::default()
        }
    }

    /// Measure and draw text with `fonts` instead of the default set.
    pub fn with_fonts(mut self, fonts: Arc<FontSet>) -> Self {
        self.fonts = Some(fonts);
        self
    }

    /// Fail with [`MissingGlyphsError`] when some text has no covering font.
    pub fn with_strict_fonts(mut self, strict: bool) -> Self {
        self.strict_fonts = strict;
        self
    }

    /// Set custom node spacing.
    pub fn with_node_spacing(mut self, spacing: f32) -> Self {
        self.layout.node_spacing = spacing;
        self
    }

    /// Set custom rank spacing (vertical/horizontal gap between ranks).
    pub fn with_rank_spacing(mut self, spacing: f32) -> Self {
        self.layout.rank_spacing = spacing;
        self
    }

    /// Hint the renderer to target a preferred output aspect ratio (`width / height`).
    ///
    /// Invalid values (non-finite or `<= 0`) are ignored.
    pub fn with_preferred_aspect_ratio(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.layout.preferred_aspect_ratio = Some(ratio);
        }
        self
    }

    /// Hint the renderer to target a preferred output aspect ratio from
    /// explicit width and height parts (e.g. `16` and `9`).
    pub fn with_preferred_aspect_ratio_parts(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            self.layout.preferred_aspect_ratio = Some(width / height);
        }
        self
    }
}

/// Render a Mermaid diagram to SVG with default options.
///
/// This is the simplest way to render a diagram. For more control,
/// use [`render_with_options`].
///
/// # Example
///
/// ```rust
/// use maccha::render;
///
/// let svg = render("flowchart LR; A-->B-->C").unwrap();
/// assert!(svg.contains("<svg"));
/// ```
///
/// # Errors
///
/// Returns [`Error::Parse`] if the diagram syntax is invalid, and
/// [`Error::MissingGlyphs`] if `RenderOptions::strict_fonts` is set and some
/// text has no covering font. (`render` uses the default options, so only the
/// first applies here; [`render_with_options`] can return either.)
pub fn render(input: &str) -> Result<String, Error> {
    render_with_options(input, RenderOptions::default())
}

/// Render a Mermaid diagram to SVG with custom options.
///
/// # Example
///
/// ```rust
/// use maccha::{render_with_options, RenderOptions};
///
/// let opts = RenderOptions::mermaid_default()
///     .with_node_spacing(60.0)
///     .with_rank_spacing(80.0);
///
/// let svg = render_with_options("flowchart LR; A-->B", opts).unwrap();
/// ```
pub fn render_with_options(input: &str, options: RenderOptions) -> Result<String, Error> {
    render_with_warnings(input, options).map(|output| output.svg)
}

/// Render a Mermaid diagram to SVG and report the [`RenderWarning`]s, such as
/// text that no font in the set covers.
///
/// ```rust
/// use maccha::{render_with_warnings, RenderOptions};
///
/// let output = render_with_warnings("flowchart LR; A-->B", RenderOptions::default()).unwrap();
/// assert!(output.svg.contains("<svg"));
/// assert!(output.warnings.is_empty());
/// ```
pub fn render_with_warnings(input: &str, options: RenderOptions) -> Result<RenderOutput, Error> {
    let ((svg, _), warnings) = in_font_scope(options.fonts.clone(), options.strict_fonts, || {
        Ok::<_, Error>(render_unscoped(input, options)?)
    })?;
    Ok(RenderOutput { svg, warnings })
}

/// Parse, lay out and render with whatever font scope is current. Returns
/// the SVG and the effective theme (after any `%%{init}%%` directive), whose
/// `font_family` and `background` drawing the SVG needs.
pub(crate) fn render_unscoped(
    input: &str,
    options: RenderOptions,
) -> Result<(String, Theme), ParseError> {
    render_unscoped_with_background(input, options, None)
}

/// [`render_unscoped`], with the effective theme's `background` replaced by
/// `background` (after the `%%{init}%%` merge) before anything is drawn.
pub(crate) fn render_unscoped_with_background(
    input: &str,
    options: RenderOptions,
    background: Option<String>,
) -> Result<(String, Theme), ParseError> {
    let parsed = parse_mermaid_strict(input)?;
    let (mut theme, layout_cfg) = resolve_options(options, parsed.init_config);
    if let Some(background) = background {
        theme.background = background;
    }
    let layout = compute_layout(&parsed.graph, &theme, &layout_cfg);
    let svg = render_svg(&layout, &theme, &layout_cfg);
    Ok((svg, theme))
}

/// Run `f` inside a font scope over `fonts` (`None`: the current scope's set,
/// else the default set). With `strict_fonts`, any warning turns a success
/// into [`MissingGlyphsError`].
pub(crate) fn in_font_scope<T, E: From<MissingGlyphsError>>(
    fonts: Option<Arc<FontSet>>,
    strict_fonts: bool,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<(T, Vec<RenderWarning>), E> {
    let fonts = fonts.unwrap_or_else(text::scope::current_font_set);
    let (result, warnings) = with_font_set(fonts, f);
    let value = result?;
    if strict_fonts && !warnings.is_empty() {
        return Err(MissingGlyphsError { warnings }.into());
    }
    Ok((value, warnings))
}

/// Apply a diagram's `%%{init: ...}%%` directive (if any) on top of the
/// caller-provided [`RenderOptions`], returning the effective theme and
/// layout config.
///
/// Init directives win over the base options, matching mermaid.js semantics
/// where the init directive overrides site/config defaults. See
/// `merge_init_config` for the merge rules.
pub(crate) fn resolve_options(
    options: RenderOptions,
    init_config: Option<serde_json::Value>,
) -> (Theme, LayoutConfig) {
    match init_config {
        Some(init) => {
            let config = Config {
                theme: options.theme,
                layout: options.layout,
                render: RenderConfig::default(),
            };
            let merged = merge_init_config(config, init);
            (merged.theme, merged.layout)
        }
        None => (options.theme, options.layout),
    }
}

/// Measure the SVG dimensions Mermaid would render with the given options.
///
/// This runs parse and layout, but does not allocate or serialize the full SVG.
pub fn measure(input: &str, options: RenderOptions) -> Result<SvgDimensions, Error> {
    measure_with_dimensions(input, options, None)
}

/// Render a Mermaid diagram to SVG with typed parser diagnostics.
///
/// With `strict_fonts`, uncovered text fails with
/// [`ParseError::MissingGlyphs`].
pub fn render_strict(input: &str, options: RenderOptions) -> Result<String, ParseError> {
    in_font_scope(options.fonts.clone(), options.strict_fonts, || {
        let parsed = parse_mermaid_strict(input)?;
        let (theme, layout_cfg) = resolve_options(options, parsed.init_config);
        let layout = compute_layout(&parsed.graph, &theme, &layout_cfg);
        Ok(render_svg(&layout, &theme, &layout_cfg))
    })
    .map(|(svg, _)| svg)
}

#[cfg(test)]
mod tests;
