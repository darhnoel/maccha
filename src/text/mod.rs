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
//!   clusters and UAX #14 line break opportunities.
//! * `measure` and `shape`: [`measure_line`], the width of one line. ASCII
//!   lines measure as they always have; other lines are shaped run by run
//!   with HarfRust, the shaper usvg draws with.
//! * `extent`: how far a non-ASCII line's ink reaches above and below its
//!   baseline, for layouts that reserve Latin-sized vertical room.
//! * `wrap`: [`wrap`], line breaking for non-ASCII lines (ASCII lines keep
//!   `width::wrap_line`'s word-then-char wrapper).

pub(crate) mod extent;
pub(crate) mod fonts;
pub(crate) mod measure;
pub(crate) mod metrics;
pub(crate) mod resolve;
pub(crate) mod scope;
pub(crate) mod script;
pub(crate) mod segment;
pub(crate) mod shape;
#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod unicode_width;
#[cfg(any(feature = "png", feature = "scene"))]
pub(crate) mod usvg_fonts;
pub(crate) mod width;
pub(crate) mod wrap;

pub use fonts::{FontSet, FontSetBuilder};
pub use measure::measure_line;
pub use resolve::{TextRun, resolve_fonts_for};
pub use scope::with_font_set;
pub use wrap::wrap;
