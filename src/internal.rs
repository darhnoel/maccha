//! The crate's pre-0.1 public surface, kept out of the supported API.
//!
//! Before the API was narrowed every module and most pipeline functions were
//! public. The `mmdr` CLI, the tests, the benches and the examples still need
//! them, so they live here: each former root module under its old name
//! (`__internal::layout::compute_layout`) and each former crate-root export at
//! the root of this module (`__internal::parse_mermaid`). Nothing here is
//! covered by semver; `scripts/check_public_api.py` skips this module.

pub use crate::config::{Config, RenderConfig, merge_init_config};
pub use crate::ir::{
    DiagramKind, Direction, Edge, EdgeArrowhead, EdgeDecoration, EdgeStyle, Graph, Node, NodeLink,
    NodeShape, RadarCurve, RadarData, RadarEntry, RadarGraticule, SequenceActivation,
    SequenceActivationKind, SequenceBox, StateNote, StateNotePosition, Subgraph,
};
pub use crate::layout::{
    EdgeLayout, LayeredEdgeSnapshot, LayeredFeedbackEdgeSnapshot, LayeredLayoutMetrics,
    LayeredLayoutSnapshot, LayeredNodeSnapshot, LayeredRankSnapshot, Layout, LayoutStageMetrics,
    NodeLayout, SubgraphLayout, compute_layout, compute_layout_with_metrics,
    write_layered_layout_dump,
};
pub use crate::parser::{ParseOutput, parse_mermaid};
pub use crate::pipeline::{
    RenderDetailedResult, RenderResult, measure_with_dimensions, parse_mermaid_strict,
    render_with_detailed_timing, render_with_timing,
};
#[cfg(feature = "png")]
pub use crate::render::write_output_png;
pub use crate::render::{measure_svg_dimensions, render_svg, write_output_svg};

/// The former `mermaidrs::config` module.
pub mod config {
    pub use crate::config::*;
}

/// The former `mermaidrs::error` module.
pub mod error {
    pub use crate::error::*;
}

/// The former `mermaidrs::ir` module.
pub mod ir {
    pub use crate::ir::*;
}

/// The former `mermaidrs::layout` module.
pub mod layout {
    pub use crate::layout::*;
}

/// The former `mermaidrs::layout_dump` module.
pub mod layout_dump {
    pub use crate::layout_dump::*;
}

/// The former `mermaidrs::parser` module.
pub mod parser {
    pub use crate::parser::*;
}

/// The former `mermaidrs::render` module.
pub mod render {
    pub use crate::render::*;
}

/// The former `mermaidrs::scene` module.
#[cfg(feature = "scene")]
pub mod scene {
    pub use crate::scene::*;
}

/// The former `mermaidrs::theme` module.
pub mod theme {
    pub use crate::theme::*;
}

/// The former `mermaidrs::validator` module.
pub mod validator {
    pub use crate::validator::*;
}

/// The former `mermaidrs::text` module: the items it no longer exports.
pub mod text {
    pub use crate::text::measure::measure_line;
    pub use crate::text::resolve::{TextRun, resolve_fonts_for};
    pub use crate::text::wrap::wrap;
    pub use crate::text::{FontSet, FontSetBuilder, with_font_set};
}
