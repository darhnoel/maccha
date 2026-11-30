//! Rasterize a diagram to PNG: the same pixels `mmdr -e png` writes, at a
//! scale. Enabled by the `png` feature.

use crate::config::RenderConfig;
use crate::render::{check_scale, is_hex_color, rasterize_png};
use crate::{Error, PngError, RenderOptions, in_font_scope, render_unscoped_with_background};

/// How [`render_png`] rasterizes a diagram.
///
/// Build one from [`PngOptions::default`] and the `with_*` methods. The struct
/// is `#[non_exhaustive]`, so a later release can add a field.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PngOptions {
    /// Output pixels per SVG unit; must be finite and greater than 0. `1.0`
    /// is the size `mmdr -e png` writes.
    pub scale: f32,
    /// Canvas color as `#rgb`, `#rrggbb` or `#rrggbbaa`, used as the theme's
    /// `background` after any `%%{init}%%` directive. `None` keeps the
    /// effective theme's own background, as `mmdr` does.
    pub background: Option<String>,
}

impl Default for PngOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            background: None,
        }
    }
}

impl PngOptions {
    /// Draw at `scale` pixels per SVG unit.
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Fill the canvas with `background` (`#rgb`, `#rrggbb` or `#rrggbbaa`)
    /// instead of the theme's background.
    pub fn with_background(mut self, background: impl Into<String>) -> Self {
        self.background = Some(background.into());
        self
    }
}

/// Render a Mermaid diagram to PNG bytes.
///
/// The diagram is rendered like [`render_with_options`](crate::render_with_options),
/// then rasterized with the fonts of `options` and the font family of the
/// effective theme. With [`PngOptions::default`] the bytes equal the file
/// `mmdr -e png` writes for the same theme and layout.
///
/// ```rust
/// use mermaidrs::{render_png, PngOptions, RenderOptions};
///
/// let png = render_png(
///     "flowchart LR; A-->B",
///     RenderOptions::default(),
///     PngOptions::default().with_scale(2.0),
/// )?;
/// assert!(png.starts_with(b"\x89PNG"));
/// # Ok::<(), mermaidrs::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Parse`] and [`Error::MissingGlyphs`] as for
/// [`render_with_options`](crate::render_with_options); [`Error::Png`] for a
/// scale that is not a positive finite number, a background that is not a hex
/// color, or an image that cannot be drawn or has more than 2^27 pixels (about 512 MiB
/// of RGBA).
pub fn render_png(input: &str, options: RenderOptions, png: PngOptions) -> Result<Vec<u8>, Error> {
    check_scale(png.scale).map_err(PngError::new)?;
    if let Some(background) = &png.background
        && !is_hex_color(background)
    {
        return Err(PngError::new(anyhow::anyhow!(
            "PNG background must be #rgb, #rrggbb or #rrggbbaa, got '{background}'"
        ))
        .into());
    }
    in_font_scope(options.fonts.clone(), options.strict_fonts, || {
        let (svg, theme) = render_unscoped_with_background(input, options, png.background)?;
        let render = RenderConfig::default();
        let bytes = rasterize_png(&svg, (render.width, render.height), &theme, png.scale, true)
            .map_err(PngError::new)?;
        Ok::<_, Error>(bytes)
    })
    .map(|(bytes, _)| bytes)
}
