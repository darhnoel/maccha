#![allow(clippy::field_reassign_with_default)]
#![allow(clippy::manual_strip)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::redundant_locals)]
#![allow(clippy::manual_clamp)]
#![allow(clippy::question_mark)]
#![allow(clippy::if_same_then_else)]

//! # mmdr - Fast Mermaid Diagram Renderer
//!
//! A pure Rust implementation of Mermaid diagram rendering, providing 100-600x
//! faster rendering than mermaid-cli by eliminating browser dependencies.
//!
//! ## Quick Start
//!
//! ```rust
//! use mermaidrs::{render, render_with_options, RenderOptions};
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
//! ## Pipeline Control
//!
//! For more control over the rendering pipeline, use the individual stages:
//!
//! ```rust
//! use mermaidrs::{parse_mermaid, compute_layout, render_svg};
//! use mermaidrs::{Theme, LayoutConfig};
//!
//! let diagram = "flowchart LR; A-->B-->C";
//!
//! // Stage 1: Parse
//! let parsed = parse_mermaid(diagram).unwrap();
//!
//! // Stage 2: Layout
//! let theme = Theme::modern();
//! let config = LayoutConfig::default();
//! let layout = compute_layout(&parsed.graph, &theme, &config);
//!
//! // Stage 3: Render
//! let svg = render_svg(&layout, &theme, &config);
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
//! - SVG and PNG output (PNG via resvg)
//! - Customizable themes and layout configuration
//!
//! ## Cargo Features
//!
//! - **`png`** (default) - PNG output via resvg. Disable for SVG-only usage.
//! - **`bundled-fonts`** (default) - embeds Noto Sans Khmer (OFL, ~136 KB) so
//!   Khmer labels render without installed Khmer fonts. See [`text::FontSet`].
//! - **`scene`** (optional) - Renderer-neutral native vector commands via SVG/usvg
//!   normalization. Independent of `png`, with no rasterization.
//!
//! For minimal dependencies (e.g., embedding in other tools like Zola):
//!
//! ```toml
//! [dependencies]
//! mermaidrs = { version = "0.1.0", default-features = false }
//! ```

pub mod config;
mod edge_geometry;
pub mod error;
pub mod ir;
pub mod layout;
pub mod layout_dump;
pub mod parser;
pub mod render;
#[cfg(feature = "scene")]
pub mod scene;
pub mod text;
pub mod theme;
pub mod validator;
mod warnings;

// Re-export commonly used types at crate root for ergonomic library usage
pub use config::{Config, FlowchartLayoutEngine, LayoutConfig, RenderConfig, merge_init_config};
#[cfg(feature = "scene")]
pub use error::SceneError;
pub use error::{Error, ParseError};
pub use ir::{
    DiagramKind, Direction, Edge, EdgeArrowhead, EdgeDecoration, EdgeStyle, Graph, Node, NodeLink,
    NodeShape, RadarCurve, RadarData, RadarEntry, RadarGraticule, SequenceActivation,
    SequenceActivationKind, SequenceBox, StateNote, StateNotePosition, Subgraph,
};
pub use layout::{
    EdgeLayout, LayeredEdgeSnapshot, LayeredFeedbackEdgeSnapshot, LayeredLayoutMetrics,
    LayeredLayoutSnapshot, LayeredNodeSnapshot, LayeredRankSnapshot, Layout, LayoutStageMetrics,
    NodeLayout, SubgraphLayout, compute_layout, compute_layout_with_metrics,
    write_layered_layout_dump,
};
pub use parser::{ParseOutput, parse_mermaid};
#[cfg(feature = "png")]
pub use render::write_output_png;
pub use render::{SvgDimensions, measure_svg_dimensions, render_svg, write_output_svg};
#[cfg(feature = "scene")]
pub use scene::{
    BlendMode, Color, FillRule, GradientStop, Paint, PathCommand, Scene, SceneCommand, render_scene,
};
pub use theme::Theme;
pub use warnings::{MissingGlyphsError, RenderOutput, RenderWarning};

/// The `usvg` crate this build renders with: the version whose
/// `usvg::Options` [`text::FontSet::usvg_options`] returns. Rasterize with
/// `mermaidrs::usvg` (and a `resvg` of the same version) rather than a
/// separately pinned `usvg`, so the options type matches.
#[cfg(any(feature = "png", feature = "scene"))]
pub use usvg;

use std::sync::Arc;
use text::{FontSet, with_font_set};

/// Options for the high-level `render` function.
#[derive(Debug, Clone)]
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
/// use [`render_with_options`] or the individual pipeline functions.
///
/// # Example
///
/// ```rust
/// use mermaidrs::render;
///
/// let svg = render("flowchart LR; A-->B-->C").unwrap();
/// assert!(svg.contains("<svg"));
/// ```
///
/// # Errors
///
/// Returns an error if the diagram syntax is invalid.
pub fn render(input: &str) -> Result<String, Error> {
    render_with_options(input, RenderOptions::default())
}

/// Render a Mermaid diagram to SVG with custom options.
///
/// # Example
///
/// ```rust
/// use mermaidrs::{render_with_options, RenderOptions};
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
/// use mermaidrs::{render_with_warnings, RenderOptions};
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
/// the SVG and the effective theme's `font_family` (after any `%%{init}%%`
/// directive), which drawing the SVG needs.
pub(crate) fn render_unscoped(
    input: &str,
    options: RenderOptions,
) -> Result<(String, String), ParseError> {
    let parsed = parse_mermaid_strict(input)?;
    let (theme, layout_cfg) = resolve_options(options, parsed.init_config);
    let layout = compute_layout(&parsed.graph, &theme, &layout_cfg);
    let svg = render_svg(&layout, &theme, &layout_cfg);
    Ok((svg, theme.font_family))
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
/// [`merge_init_config`] for the merge rules.
fn resolve_options(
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

/// Measure dimensions with an optional explicit output image size override.
///
/// Passing `Some((width, height))` mirrors [`render::render_svg_with_dimensions`]
/// and the `mmdr -w/-H` PNG path: `width`/`height` in the returned metadata are
/// the final output canvas, while `viewbox_*` still describe the natural diagram
/// coordinate system.
pub fn measure_with_dimensions(
    input: &str,
    options: RenderOptions,
    dimensions: Option<(f32, f32)>,
) -> Result<SvgDimensions, Error> {
    in_font_scope(options.fonts.clone(), options.strict_fonts, || {
        let parsed = parse_mermaid_strict(input)?;
        let (theme, layout_cfg) = resolve_options(options, parsed.init_config);
        let layout = compute_layout(&parsed.graph, &theme, &layout_cfg);
        Ok::<_, Error>(measure_svg_dimensions(&layout, &layout_cfg, dimensions))
    })
    .map(|(dimensions, _)| dimensions)
}

/// Parse a Mermaid diagram with typed parser diagnostics.
///
/// This is the structured-error counterpart to [`parse_mermaid`]. It runs a
/// preflight validation pass that catches common malformed-input cases and
/// reports them as [`ParseError`] variants, then delegates to the existing
/// parser for valid input.
pub fn parse_mermaid_strict(input: &str) -> Result<ParseOutput, ParseError> {
    validator::validate(input)?;
    parse_mermaid(input).map_err(|err| parser_failure(input, &err))
}

/// The [`ParseError`] for a failure of the (non-strict) parser on `input`.
fn parser_failure(input: &str, err: &anyhow::Error) -> ParseError {
    ParseError::UnexpectedToken {
        line: 1,
        col: 1,
        found: input
            .lines()
            .find(|line| !line.trim().is_empty())
            .map(str::trim)
            .unwrap_or("<empty>")
            .to_string(),
        expected: err.to_string(),
    }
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

/// Result of rendering with timing information.
#[derive(Debug, Clone)]
pub struct RenderResult {
    /// The rendered SVG string.
    pub svg: String,
    /// Time spent parsing (microseconds).
    pub parse_us: u128,
    /// Time spent computing layout (microseconds).
    pub layout_us: u128,
    /// Time spent rendering to SVG (microseconds).
    pub render_us: u128,
}

impl RenderResult {
    /// Total render time in microseconds.
    pub fn total_us(&self) -> u128 {
        self.parse_us + self.layout_us + self.render_us
    }

    /// Total render time in milliseconds.
    pub fn total_ms(&self) -> f64 {
        self.total_us() as f64 / 1000.0
    }
}

/// Result of rendering with detailed layout stage timing information.
#[derive(Debug, Clone)]
pub struct RenderDetailedResult {
    /// The rendered SVG string.
    pub svg: String,
    /// Time spent parsing (microseconds).
    pub parse_us: u128,
    /// Time spent computing layout (microseconds).
    pub layout_us: u128,
    /// Time spent rendering to SVG (microseconds).
    pub render_us: u128,
    /// Fine-grained layout stage timings (microseconds).
    pub layout_stages: LayoutStageMetrics,
}

impl RenderDetailedResult {
    /// Total render time in microseconds.
    pub fn total_us(&self) -> u128 {
        self.parse_us + self.layout_us + self.render_us
    }

    /// Total render time in milliseconds.
    pub fn total_ms(&self) -> f64 {
        self.total_us() as f64 / 1000.0
    }
}

/// Render a Mermaid diagram to SVG with timing information.
///
/// Useful for benchmarking and profiling.
///
/// # Example
///
/// ```rust
/// use mermaidrs::{render_with_timing, RenderOptions};
///
/// let result = render_with_timing("flowchart LR; A-->B", RenderOptions::default()).unwrap();
/// println!("Rendered in {:.2}ms", result.total_ms());
/// println!("  Parse:  {}us", result.parse_us);
/// println!("  Layout: {}us", result.layout_us);
/// println!("  Render: {}us", result.render_us);
/// ```
pub fn render_with_timing(input: &str, options: RenderOptions) -> Result<RenderResult, Error> {
    let detailed = render_with_detailed_timing(input, options)?;
    Ok(RenderResult {
        svg: detailed.svg,
        parse_us: detailed.parse_us,
        layout_us: detailed.layout_us,
        render_us: detailed.render_us,
    })
}

/// Render a Mermaid diagram to SVG with detailed timing information.
///
/// Includes a stage-level timing breakdown for layout (port assignment, edge
/// routing, label placement) to support architecture-level profiling.
pub fn render_with_detailed_timing(
    input: &str,
    options: RenderOptions,
) -> Result<RenderDetailedResult, Error> {
    use std::time::Instant;

    in_font_scope(options.fonts.clone(), options.strict_fonts, || {
        let t0 = Instant::now();
        let parsed = parse_mermaid(input).map_err(|err| parser_failure(input, &err))?;
        let parse_us = t0.elapsed().as_micros();

        let (theme, layout_cfg) = resolve_options(options, parsed.init_config);

        let t1 = Instant::now();
        let (layout, layout_stages) =
            compute_layout_with_metrics(&parsed.graph, &theme, &layout_cfg);
        let layout_us = t1.elapsed().as_micros();

        let t2 = Instant::now();
        let svg = render_svg(&layout, &theme, &layout_cfg);
        let render_us = t2.elapsed().as_micros();

        Ok::<_, Error>(RenderDetailedResult {
            svg,
            parse_us,
            layout_us,
            render_us,
            layout_stages,
        })
    })
    .map(|(result, _)| result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_svg_attr(svg: &str, attr: &str) -> Option<f32> {
        let marker = format!("{attr}=\"");
        let start = svg.find(&marker)? + marker.len();
        let end = svg[start..].find('"')? + start;
        svg[start..end].parse::<f32>().ok()
    }

    fn parse_viewbox_ratio(svg: &str) -> Option<f32> {
        let marker = "viewBox=\"";
        let start = svg.find(marker)? + marker.len();
        let end = svg[start..].find('"')? + start;
        let parts: Vec<&str> = svg[start..end]
            .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() < 4 {
            return None;
        }
        let width = parts[2].parse::<f32>().ok()?;
        let height = parts[3].parse::<f32>().ok()?;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        Some(width / height)
    }

    fn noto_sans_only() -> Arc<FontSet> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts/NotoSans");
        Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(dir)
                .sans_serif_family("Noto Sans")
                .build(),
        )
    }

    fn no_fonts() -> Arc<FontSet> {
        Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .build(),
        )
    }

    #[test]
    fn entry_points_measure_with_the_options_font_set() {
        let input = "flowchart LR; A[A fairly long label to measure] --> B";
        let with = |fonts| RenderOptions::default().with_fonts(fonts);
        let noto = measure(input, with(noto_sans_only())).unwrap();
        let bare = measure(input, with(no_fonts())).unwrap();
        assert_ne!(noto.width, bare.width, "the font set must reach layout");
        assert_eq!(
            measure(input, with(noto_sans_only())).unwrap().width,
            noto.width,
            "a set measures deterministically"
        );
        let output = render_with_warnings(input, with(noto_sans_only())).unwrap();
        assert!(output.svg.contains("<svg") && output.warnings.is_empty());
        let svg = render_with_options(input, with(noto_sans_only())).unwrap();
        assert_eq!(svg, output.svg);
        assert_eq!(render_strict(input, with(noto_sans_only())).unwrap(), svg);
        let timed = render_with_timing(input, with(noto_sans_only())).unwrap();
        assert_eq!(timed.svg, svg);
    }

    #[test]
    fn an_enclosing_scope_receives_the_render_warnings() {
        let input = "flowchart LR; A[\"សួស្តី\"]-->B[\"សួស្តី\"]";
        let khmer = |warnings: &[RenderWarning]| {
            assert_eq!(warnings.len(), 1, "{warnings:?}");
            assert!(matches!(
                &warnings[0],
                RenderWarning::MissingGlyphs { script, .. } if script == "Khmer"
            ));
        };
        let (svg, warnings) = with_font_set(noto_sans_only(), || {
            render_with_options(input, RenderOptions::default())
        });
        assert!(svg.unwrap().contains("<svg"));
        khmer(&warnings);
        let (output, outer) = with_font_set(noto_sans_only(), || {
            render_with_warnings(input, RenderOptions::default()).unwrap()
        });
        khmer(&output.warnings);
        assert_eq!(outer, output.warnings, "the inner caller keeps them too");
    }

    #[test]
    fn strict_fonts_turns_scope_warnings_into_an_error() {
        let warning = RenderWarning::MissingGlyphs {
            text: "សួស្តី".into(),
            script: "Khmer".into(),
            element_id: None,
        };
        let record = || {
            text::scope::record_warning(warning.clone());
            Ok::<_, Error>("svg")
        };
        let (value, warnings) = in_font_scope(None, false, record).unwrap();
        assert_eq!((value, warnings), ("svg", vec![warning.clone()]));

        let err = in_font_scope(None, true, record).unwrap_err();
        let Error::MissingGlyphs(err) = err else {
            panic!("expected MissingGlyphs, got {err:?}");
        };
        assert_eq!(err.warnings, vec![warning.clone()]);

        let parse_err = in_font_scope(None, true, || {
            text::scope::record_warning(warning.clone());
            Ok::<_, ParseError>(())
        })
        .unwrap_err();
        assert!(matches!(parse_err, ParseError::MissingGlyphs(_)));

        let clean = in_font_scope(None, true, || Ok::<_, Error>(1)).unwrap();
        assert_eq!(clean, (1, vec![]));
    }

    #[test]
    fn test_render_simple() {
        let svg = render("flowchart LR; A-->B").unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn test_render_with_options() {
        let opts = RenderOptions::modern().with_node_spacing(100.0);
        let svg = render_with_options("flowchart TD; X-->Y", opts).unwrap();
        assert!(svg.contains("<svg"));
    }

    #[test]
    fn test_measure_matches_rendered_svg_dimensions() {
        let input = "flowchart LR; A-->B-->C";
        let opts = RenderOptions::default().with_preferred_aspect_ratio_parts(16.0, 9.0);
        let measured = measure(input, opts.clone()).unwrap();
        let svg = render_with_options(input, opts).unwrap();
        let width = parse_svg_attr(&svg, "width").expect("width");
        let height = parse_svg_attr(&svg, "height").expect("height");

        assert!((measured.width - width).abs() < 0.001);
        assert!((measured.height - height).abs() < 0.001);
        assert!((measured.aspect_ratio() - (16.0 / 9.0)).abs() < 0.001);
    }

    #[test]
    fn test_measure_with_dimensions_reports_output_canvas_and_viewbox() {
        let measured = measure_with_dimensions(
            "flowchart TD; A-->B",
            RenderOptions::default(),
            Some((1400.0, 900.0)),
        )
        .unwrap();

        assert_eq!(measured.width, 1400.0);
        assert_eq!(measured.height, 900.0);
        assert!(measured.viewbox_width > 0.0);
        assert!(measured.viewbox_height > 0.0);
    }

    #[test]
    fn test_render_with_timing() {
        let result =
            render_with_timing("flowchart LR; A-->B-->C", RenderOptions::default()).unwrap();
        assert!(result.svg.contains("<svg"));
        assert!(result.total_us() > 0);
    }

    #[test]
    fn test_class_diagram() {
        let svg = render(
            r#"classDiagram
            Animal <|-- Duck
            Animal: +int age
            Duck: +swim()"#,
        )
        .unwrap();
        assert!(svg.contains("<svg"));
    }

    #[test]
    fn test_sequence_diagram() {
        let svg = render(
            r#"sequenceDiagram
            Alice->>Bob: Hello
            Bob-->>Alice: Hi"#,
        )
        .unwrap();
        assert!(svg.contains("<svg"));
    }

    #[test]
    fn test_state_diagram() {
        let svg = render(
            r#"stateDiagram-v2
            [*] --> Active
            Active --> [*]"#,
        )
        .unwrap();
        assert!(svg.contains("<svg"));
    }

    #[test]
    fn test_pie_diagram() {
        let svg = render(
            r#"pie showData
            title Pets
            "Dogs" : 10
            Cats : 5"#,
        )
        .unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Dogs"));
        assert!(!svg.contains("Syntax error in text"));
    }

    #[test]
    fn test_preferred_aspect_ratio_applies_to_svg_dimensions() {
        let opts = RenderOptions::default().with_preferred_aspect_ratio_parts(16.0, 9.0);
        let svg = render_with_options("flowchart LR; A-->B-->C", opts).unwrap();
        let width = parse_svg_attr(&svg, "width").expect("width");
        let height = parse_svg_attr(&svg, "height").expect("height");
        let ratio = width / height;
        assert!((ratio - (16.0 / 9.0)).abs() < 0.001);
    }

    #[test]
    fn test_preferred_aspect_ratio_rebalances_viewbox_layout() {
        let input = "flowchart LR; A-->B-->C-->D-->E";
        let base_svg = render(input).unwrap();
        let base_ratio = parse_viewbox_ratio(&base_svg).expect("base viewBox ratio");

        let target_ratio = 1.0;
        let opts = RenderOptions::default().with_preferred_aspect_ratio(target_ratio);
        let tuned_svg = render_with_options(input, opts).unwrap();
        let tuned_ratio = parse_viewbox_ratio(&tuned_svg).expect("tuned viewBox ratio");

        assert!(
            (tuned_ratio - target_ratio).abs() + 0.01 < (base_ratio - target_ratio).abs(),
            "expected preferred ratio to move viewBox ratio toward target (base={base_ratio:.3}, tuned={tuned_ratio:.3})"
        );
        assert!(
            (tuned_ratio - target_ratio).abs() < 0.05,
            "expected preferred ratio to closely match target for simple flowcharts (target={target_ratio:.3}, got={tuned_ratio:.3})"
        );
    }

    #[test]
    fn test_init_directive_theme_applies_to_render() {
        let plain = render("flowchart LR; A-->B").unwrap();
        let themed = render("%%{init: {'theme': 'dark'}}%%\nflowchart LR; A-->B").unwrap();
        assert_ne!(
            plain, themed,
            "init theme directive should change library render output"
        );
    }

    #[test]
    fn test_init_directive_theme_variables_apply_to_render() {
        let svg = render(
            "%%{init: {'themeVariables': {'primaryColor': '#123456'}}}%%\nflowchart LR; A-->B",
        )
        .unwrap();
        assert!(
            svg.contains("#123456"),
            "init themeVariables.primaryColor should appear in library render output"
        );
    }

    #[test]
    fn test_init_directive_applies_via_render_with_options_strict_and_measure() {
        let input =
            "%%{init: {'themeVariables': {'primaryColor': '#abc123'}}}%%\nflowchart LR; A-->B";
        let with_options = render_with_options(input, RenderOptions::default()).unwrap();
        assert!(with_options.contains("#abc123"));

        let strict = render_strict(input, RenderOptions::default()).unwrap();
        assert!(strict.contains("#abc123"));

        let timed = render_with_timing(input, RenderOptions::default()).unwrap();
        assert!(timed.svg.contains("#abc123"));

        // measure() should honor init-driven layout config (pie height changes size).
        let base = measure("pie\n \"A\" : 1\n \"B\" : 2", RenderOptions::default()).unwrap();
        let taller = measure(
            "%%{init: {'pie': {'height': 720}}}%%\npie\n \"A\" : 1\n \"B\" : 2",
            RenderOptions::default(),
        )
        .unwrap();
        assert!(
            taller.height > base.height,
            "init pie.height should grow measured output (base={}, taller={})",
            base.height,
            taller.height
        );
    }

    #[test]
    fn test_init_directive_overrides_explicit_options() {
        // Documented contract: init directives win over RenderOptions,
        // matching mermaid.js where init overrides site config.
        let input =
            "%%{init: {'themeVariables': {'primaryColor': '#fedcba'}}}%%\nflowchart LR; A-->B";
        let opts = RenderOptions::mermaid_default();
        let svg = render_with_options(input, opts).unwrap();
        assert!(
            svg.contains("#fedcba"),
            "init themeVariables should override the explicitly passed theme"
        );
    }

    #[test]
    fn test_pie_init_text_position_applies_to_library_render() {
        let base = render(
            r#"pie
            title Pets
            "Dogs" : 10
            "Cats" : 5"#,
        )
        .unwrap();
        let moved = render(
            r#"%%{init: {'pie': {'textPosition': 0.5}}}%%
pie
            title Pets
            "Dogs" : 10
            "Cats" : 5"#,
        )
        .unwrap();
        assert_ne!(
            base, moved,
            "pie init textPosition should change library render output"
        );
    }

    #[test]
    fn test_preferred_aspect_ratio_handles_tall_targets() {
        let input = "flowchart LR; A-->B-->C-->D-->E";
        let target_ratio = 9.0 / 16.0;
        let opts = RenderOptions::default().with_preferred_aspect_ratio(target_ratio);
        let tuned_svg = render_with_options(input, opts).unwrap();
        let tuned_ratio = parse_viewbox_ratio(&tuned_svg).expect("tuned viewBox ratio");
        assert!(
            (tuned_ratio - target_ratio).abs() < 0.05,
            "expected tall preferred ratio to be respected (target={target_ratio:.3}, got={tuned_ratio:.3})"
        );
    }
}
