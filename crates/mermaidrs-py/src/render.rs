//! The renderer calls behind `_render_svg` and `_render_png`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use mermaidrs::__internal::config::{load_config_from_str, load_config_with_theme};
use mermaidrs::text::with_font_set;
use mermaidrs::{PngOptions, RenderOptions, RenderWarning};

use crate::errors::Failure;
use crate::fonts::OwnedFonts;

/// `(script, text)` of each missing-glyph warning, in the order first seen.
pub(crate) type Warnings = Vec<(String, String)>;

/// Everything `render_svg` and `render_png` share, owned so it can leave the
/// GIL.
pub(crate) struct Request {
    pub(crate) src: String,
    /// `mmdr -t`: `None` leaves the theme to the config (or the default).
    pub(crate) theme: Option<String>,
    pub(crate) config_json: Option<String>,
    pub(crate) fonts: Option<OwnedFonts>,
    pub(crate) strict_fonts: bool,
}

/// Run `f`, turning a panic into a `Failure`.
pub(crate) fn guarded<T>(f: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(payload) => Err(Failure::from_panic(payload.as_ref())),
    }
}

/// The options `mmdr [-t <theme>] [-c <config>]` renders with, before a diagram's
/// own `%%{init}%%` (which the render merges on top).
fn options(
    request: &Request,
    fonts: std::sync::Arc<mermaidrs::text::FontSet>,
) -> Result<RenderOptions, Failure> {
    let theme = request.theme.as_deref();
    let config = match &request.config_json {
        Some(json) => load_config_from_str(json, theme),
        None => load_config_with_theme(None, theme),
    }
    .map_err(|err| Failure::Value(format!("invalid config: {err:#}")))?;
    let mut options = RenderOptions::default();
    options.theme = config.theme;
    options.layout = config.layout;
    Ok(options
        .with_fonts(fonts)
        .with_strict_fonts(request.strict_fonts))
}

fn warnings(found: Vec<RenderWarning>) -> Warnings {
    found
        .into_iter()
        .map(|warning| match warning {
            RenderWarning::MissingGlyphs { script, text, .. } => (script, text),
            // Not produced today; a future variant is shown through Display.
            other => ("unknown".to_string(), other.to_string()),
        })
        .collect()
}

pub(crate) fn svg(mut request: Request) -> Result<(String, Warnings), Failure> {
    let fonts = OwnedFonts::into_set(request.fonts.take());
    let options = options(&request, fonts.clone())?;
    let (result, found) = with_font_set(fonts, || {
        mermaidrs::render_with_options(&request.src, options)
    });
    match result {
        Ok(svg) => Ok((svg, warnings(found))),
        Err(err) => Err(Failure::from_error(&err)),
    }
}

pub(crate) fn png(
    mut request: Request,
    scale: f32,
    background: Option<String>,
) -> Result<(Vec<u8>, Warnings), Failure> {
    let fonts = OwnedFonts::into_set(request.fonts.take());
    let options = options(&request, fonts.clone())?;
    let mut png = PngOptions::default().with_scale(scale);
    if let Some(background) = background {
        png = png.with_background(background);
    }
    let (result, found) =
        with_font_set(fonts, || mermaidrs::render_png(&request.src, options, png));
    match result {
        Ok(bytes) => Ok((bytes, warnings(found))),
        Err(err) => Err(Failure::from_error(&err)),
    }
}
