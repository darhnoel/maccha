//! The pipeline entry points that are not part of the public API: strict
//! parsing, measuring with an output size, and the timing renders. They are
//! reachable as `mermaidrs::__internal::*` for the CLI, benches and tests.

use crate::error::{Error, ParseError};
use crate::layout::{LayoutStageMetrics, compute_layout, compute_layout_with_metrics};
use crate::parser::{ParseOutput, parse_mermaid};
use crate::render::{SvgDimensions, measure_svg_dimensions, render_svg};
use crate::{RenderOptions, in_font_scope, resolve_options, validator};

/// Measure dimensions with an optional explicit output image size override.
///
/// Passing `Some((width, height))` mirrors `render::render_svg_with_dimensions`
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
/// use mermaidrs::RenderOptions;
/// use mermaidrs::__internal::render_with_timing;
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
