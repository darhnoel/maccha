use crate::config::RenderConfig;
#[cfg(feature = "png")]
use crate::text::scope::current_font_set;
use crate::theme::Theme;
use anyhow::Result;
use std::path::Path;

/// Rasterize `svg` to a PNG file at `output`.
///
/// Text is drawn with the [`FontSet`](crate::text::FontSet) of the current
/// [`with_font_set`](crate::text::with_font_set) scope, or with
/// [`FontSet::default_set`](crate::text::FontSet::default_set) outside a
/// scope. Call it inside the scope (or with the set) that rendered `svg`, so
/// the PNG uses the fonts layout measured with. `theme.font_family` is the
/// fallback list, and `theme.background` fills the canvas.
#[cfg(feature = "png")]
pub fn write_output_png(
    svg: &str,
    output: &Path,
    render_cfg: &RenderConfig,
    theme: &Theme,
) -> Result<()> {
    let png = rasterize_png(svg, (render_cfg.width, render_cfg.height), theme, 1.0)?;
    std::fs::write(output, png)?;
    Ok(())
}

/// Rasterize `svg` to PNG bytes at `scale` times its natural size.
///
/// `render_cfg_size` is the canvas size for an SVG with no size of its own.
/// The canvas is the SVG's whole-pixel size times `scale`, rounded up, and is
/// filled with `theme.background` under the drawing. At `scale = 1.0` the bytes are exactly what
/// [`write_output_png`] writes. Text is drawn with the current font scope's
/// set, as [`write_output_png`] documents.
#[cfg(feature = "png")]
pub(crate) fn rasterize_png(
    svg: &str,
    render_cfg_size: (f32, f32),
    theme: &Theme,
    scale: f32,
) -> Result<Vec<u8>> {
    check_scale(scale)?;
    #[expect(
        clippy::unwrap_used,
        reason = "`Size::from_wh` returns None only for a non-positive or non-finite side; 800.0 x 600.0 are positive finite literals"
    )]
    let fallback_size = usvg::Size::from_wh(800.0, 600.0).unwrap();
    let opt = usvg::Options {
        default_size: usvg::Size::from_wh(render_cfg_size.0, render_cfg_size.1)
            .unwrap_or(fallback_size),
        ..current_font_set().usvg_options(&theme.font_family)
    };

    let tree = usvg::Tree::from_str(svg, &opt)?;
    // Scale the whole-pixel size `mmdr` draws, so `scale = 2.0` is exactly twice
    // `scale = 1.0` in each dimension. `as u32` saturates, and the size is
    // checked against the limits before anything is allocated.
    let size = tree.size().to_int_size();
    let width = ((size.width() as f32 * scale).ceil() as u32).max(1);
    let height = ((size.height() as f32 * scale).ceil() as u32).max(1);
    check_pixel_size(width, height, scale)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| anyhow::anyhow!("Failed to allocate pixmap"))?;
    if let Some(color) = parse_hex_color(&theme.background) {
        pixmap.fill(color);
    }

    let mut pixmap_mut = pixmap.as_mut();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap_mut,
    );
    Ok(pixmap.encode_png()?)
}

/// The longest side a PNG may have, in pixels.
#[cfg(feature = "png")]
const MAX_PNG_SIDE: u32 = 32_768;

/// The most pixels a PNG may have: 2^27, which is 512 MiB of RGBA.
#[cfg(feature = "png")]
const MAX_PNG_PIXELS: u64 = 1 << 27;

/// The target size must fit the limits, so a huge `scale` is an error and not
/// an allocation the process cannot survive.
#[cfg(feature = "png")]
fn check_pixel_size(width: u32, height: u32, scale: f32) -> Result<()> {
    anyhow::ensure!(
        width <= MAX_PNG_SIDE
            && height <= MAX_PNG_SIDE
            && u64::from(width) * u64::from(height) <= MAX_PNG_PIXELS,
        "PNG of {width}x{height} pixels (scale {scale}) is too large: each side may be at most \
         {MAX_PNG_SIDE} pixels and the image at most {MAX_PNG_PIXELS} pixels in all"
    );
    Ok(())
}

/// `scale` must be finite and positive.
#[cfg(feature = "png")]
pub(crate) fn check_scale(scale: f32) -> Result<()> {
    anyhow::ensure!(
        scale.is_finite() && scale > 0.0,
        "PNG scale must be a finite number greater than 0, got {scale}"
    );
    Ok(())
}

/// Whether `input` is a `#rgb`, `#rrggbb` or `#rrggbbaa` color.
#[cfg(feature = "png")]
pub(crate) fn is_hex_color(input: &str) -> bool {
    parse_hex_color(input).is_some()
}

#[cfg(feature = "png")]
fn parse_hex_color(input: &str) -> Option<resvg::tiny_skia::Color> {
    let color = input.trim();
    let hex = color.strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let (r, g, b, a) = match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
            (r, g, b, 255)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (r, g, b, 255)
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            (r, g, b, a)
        }
        _ => return None,
    };
    Some(resvg::tiny_skia::Color::from_rgba8(r, g, b, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "png")]
    #[test]
    fn parse_hex_color_rejects_multibyte_utf8() {
        // 3-byte char
        assert_eq!(parse_hex_color("#\u{1000}"), None);
        // 2-byte char inside a 6-byte string
        assert_eq!(parse_hex_color("#a\u{00FF}bcd"), None);
        // 2-byte char inside an 8-byte string
        assert_eq!(parse_hex_color("#abcde\u{0100}f"), None);
    }

    #[cfg(feature = "png")]
    #[test]
    fn pixel_size_limits_are_exact() {
        // A side of exactly 32768 and exactly 2^27 pixels in all both pass.
        assert!(check_pixel_size(32_768, 4_096, 1.0).is_ok());
        assert!(check_pixel_size(1, 32_768, 1.0).is_ok());
        assert!(check_pixel_size(11_585, 11_585, 1.0).is_ok());
        // One pixel more fails: a side past 32768, or past 2^27 in all.
        assert!(check_pixel_size(32_769, 1, 1.0).is_err());
        assert!(check_pixel_size(1, 32_769, 1.0).is_err());
        assert!(check_pixel_size(32_768, 4_097, 1.0).is_err());
        assert!(check_pixel_size(11_586, 11_585, 1.0).is_err());
        // Saturated sides from an absurd scale do not overflow the product.
        let err = check_pixel_size(u32::MAX, u32::MAX, 1e30)
            .unwrap_err()
            .to_string();
        assert!(err.contains("32768") && err.contains("134217728"), "{err}");
    }

    #[cfg(feature = "png")]
    #[test]
    fn parse_hex_color_valid_colors() {
        let c = parse_hex_color("#fff").unwrap();
        assert_eq!(c.red(), 1.0);
        assert_eq!(c.green(), 1.0);
        assert_eq!(c.blue(), 1.0);

        let c = parse_hex_color("#ff0000").unwrap();
        assert_eq!(c.red(), 1.0);
        assert_eq!(c.green(), 0.0);
        assert_eq!(c.blue(), 0.0);

        let c = parse_hex_color("#00ff0080").unwrap();
        assert_eq!(c.red(), 0.0);
        assert_eq!(c.green(), 1.0);
        assert_eq!(c.blue(), 0.0);
        assert_eq!(c.alpha(), 128.0 / 255.0);
    }
}
