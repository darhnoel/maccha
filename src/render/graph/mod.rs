//! `render_svg_with_dimensions`: the SVG entry point for every diagram kind.
//! It opens the `<svg>`, hands the kinds with a renderer of their own to
//! it, and draws the graph-family kinds in stages: defs, clusters, sequence
//! and state overlays, edges (with their labels), nodes, then closes.

#[cfg(test)]
mod chart_tests;
mod classes;
mod clusters;
#[cfg(test)]
mod dedicated_tests;
mod edges;
#[cfg(test)]
mod fixture_tests;
mod nodes;
mod overlays;
mod setup;
#[cfg(test)]
mod tests;

use crate::config::LayoutConfig;
use crate::layout::{DiagramData, Layout, SequenceData};
use crate::render::c4::render_c4;
use crate::render::element::ElementWriter;
use crate::theme::Theme;
use clusters::draw_clusters;
use edges::{draw_graph_edges, draw_sequence_edges};
use nodes::{draw_graph_nodes, draw_sequence_actors};
use overlays::{draw_sequence_overlays, draw_state_notes};
use setup::{draw_dedicated_kind, draw_defs, open_svg};

/// What the setup stage hands to the drawing stages.
struct Setup<'a> {
    svg: String,
    state_font_size: f32,
    seq_data: Option<&'a SequenceData>,
    is_sequence: bool,
    is_state: bool,
    is_class: bool,
}

pub fn render_svg_with_dimensions(
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    dimensions: Option<(f32, f32)>,
) -> String {
    // Theme values are written into attributes as they are.
    let theme = theme.attr_safe();
    let theme: &Theme = &theme;
    let config = config.attr_safe();
    let config: &LayoutConfig = &config;
    let Setup {
        mut svg,
        state_font_size,
        seq_data,
        is_sequence,
        is_state,
        is_class,
    } = open_svg(layout, theme, config, dimensions);

    if let DiagramData::C4(ref c4) = layout.diagram {
        svg.push_str(&render_c4(c4, config, &layout.elements.ids));
        svg.push_str("</svg>");
        return svg;
    }

    let color_ids = draw_defs(&mut svg, layout, theme, is_sequence, is_state, is_class);

    if draw_dedicated_kind(&mut svg, layout, theme, config, &color_ids) {
        return svg;
    }

    let mut tags = ElementWriter::default();

    draw_clusters(
        &mut svg,
        &mut tags,
        layout,
        theme,
        config,
        is_state,
        state_font_size,
    );

    draw_sequence_overlays(&mut svg, &mut tags, layout, theme, config, seq_data);

    draw_state_notes(&mut svg, &mut tags, layout, theme, config, state_font_size);

    if is_sequence {
        draw_sequence_edges(
            &mut svg, &mut tags, layout, theme, config, seq_data, &color_ids,
        );
    } else {
        draw_graph_edges(
            &mut svg,
            &mut tags,
            layout,
            theme,
            config,
            &color_ids,
            state_font_size,
        );
    }

    if !is_sequence {
        draw_graph_nodes(
            &mut svg,
            &mut tags,
            layout,
            theme,
            config,
            seq_data,
            state_font_size,
        );
    } else {
        draw_sequence_actors(&mut svg, &mut tags, layout, theme, config, seq_data);
    }

    svg.push_str("</svg>");
    svg
}
