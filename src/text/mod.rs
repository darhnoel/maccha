//! Text measurement, width classification and wrapping.
//!
//! * [`metrics`]: font-backed text measurement. Resolves system fonts and
//!   caches the measurements; it can fail to find a font, so
//!   `metrics::average_char_width` returns an `Option`.
//! * [`width`]: calibrated fallback widths and line wrapping. It always
//!   produces a value: `width::average_char_width_px` falls back to the
//!   calibrated estimate when `metrics` has no font to measure with, or when
//!   `fast_metrics` is set.
//! * [`unicode_width`]: codepoint and grapheme-cluster width classification
//!   (narrow, wide, emoji) shared by the other two.

pub(crate) mod metrics;
pub(crate) mod unicode_width;
pub(crate) mod width;
