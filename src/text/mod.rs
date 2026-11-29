//! Text measurement, width classification and wrapping.
//!
//! * [`FontSet`] (in `fonts`): the faces a render measures and draws with.
//!   [`with_font_set`] (in `scope`) makes one current for a closure on this
//!   thread; every render entry point does this with `RenderOptions::fonts`.
//! * `metrics`: font-backed text measurement through the current set. It can
//!   fail to find a font, so `metrics::average_char_width` returns an
//!   `Option`.
//! * `width`: calibrated fallback widths and line wrapping. It always
//!   produces a value: `width::average_char_width_px` falls back to the
//!   calibrated estimate when `metrics` has no font to measure with, or when
//!   `fast_metrics` is set.
//! * `unicode_width`: codepoint and grapheme-cluster width classification
//!   (narrow, wide, emoji) shared by the other two.
//! * `script` and `resolve`: which font draws each part of a non-ASCII line
//!   ([`resolve_fonts_for`] is the public view); `segment`: grapheme
//!   boundaries.

pub(crate) mod fonts;
pub(crate) mod metrics;
pub(crate) mod resolve;
pub(crate) mod scope;
pub(crate) mod script;
pub(crate) mod segment;
#[cfg(test)]
mod test_support;
pub(crate) mod unicode_width;
pub(crate) mod width;

pub use fonts::{FontSet, FontSetBuilder};
pub use resolve::{TextRun, resolve_fonts_for};
pub use scope::with_font_set;
