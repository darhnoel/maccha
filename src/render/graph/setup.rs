use super::Setup;
use super::classes::marker_classes;
use crate::config::LayoutConfig;
use crate::layout::{DiagramData, Layout};
use crate::render::architecture::render_architecture;
use crate::render::css::{is_xml_forbidden, scope_css, scope_token};
use crate::render::element::{ElementKind, ElementTag, ElementWriter, with_class};
use crate::render::error::{error_style_block, render_error};
use crate::render::gantt::render_gantt;
use crate::render::gitgraph::render_gitgraph;
use crate::render::journey::render_journey;
use crate::render::pie::render_pie;
use crate::render::quadrant::render_quadrant;
use crate::render::radar::render_radar;
use crate::render::requirement::render_requirement;
use crate::render::sankey::render_sankey;
use crate::render::timeline::render_timeline;
use crate::render::util::escape_xml;
use crate::render::xychart::render_xychart;
use crate::render::{SvgDimensions, measure_svg_dimensions};
use crate::theme::Theme;
use std::collections::HashMap;

/// The theme's CSS as `(scope class, <style> element)`: every selector
/// scoped to this diagram by a class on the root. `None` when the theme has
/// no CSS, or CSS whose braces do not balance (the config loader refuses
/// that; a `Theme` built in code is not written rather than break the
/// document's other styles).
fn theme_style(theme: &Theme) -> Option<(String, String)> {
    let css = theme
        .theme_css
        .as_deref()
        .filter(|css| !css.trim().is_empty())?;
    let scope = scope_token(css);
    let scoped = scope_css(css, &scope)?;
    // Text content: only the three markup characters need escaping, and
    // quotes stay readable.
    let text = scoped
        .replace(is_xml_forbidden, "")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    Some((scope, format!("<style>{text}</style>")))
}

/// The class mermaid.js gives the root `<svg>` of a diagram of `kind`.
pub(crate) fn root_class(kind: crate::ir::DiagramKind) -> Option<&'static str> {
    use crate::ir::DiagramKind;
    match kind {
        DiagramKind::Flowchart => Some("flowchart"),
        DiagramKind::Class => Some("classDiagram"),
        DiagramKind::State => Some("statediagram"),
        DiagramKind::Er => Some("erDiagram"),
        DiagramKind::Mindmap => Some("mindmapDiagram"),
        DiagramKind::Requirement => Some("requirementDiagram"),
        _ => None,
    }
}

/// Setup: measure the canvas, open the `<svg>` element and paint the
/// background.
pub(super) fn open_svg<'a>(
    layout: &'a Layout,
    theme: &Theme,
    config: &LayoutConfig,
    dimensions: Option<(f32, f32)>,
) -> Setup<'a> {
    let mut svg = String::new();
    let state_font_size = if layout.kind == crate::ir::DiagramKind::State {
        theme.font_size * 0.85
    } else {
        theme.font_size
    };
    let SvgDimensions {
        width: target_width,
        height: target_height,
        viewbox_x,
        viewbox_y,
        viewbox_width,
        viewbox_height,
    } = measure_svg_dimensions(layout, config, dimensions);
    let seq_data = if let DiagramData::Sequence(s) = &layout.diagram {
        Some(s)
    } else {
        None
    };
    let is_sequence = seq_data.is_some();
    let is_state = layout.kind == crate::ir::DiagramKind::State;
    let is_class = layout.kind == crate::ir::DiagramKind::Class;
    let is_c4 = matches!(layout.diagram, DiagramData::C4(_));
    let has_links = is_c4
        || layout.nodes.values().any(|node| node.link.is_some())
        || seq_data
            .iter()
            .flat_map(|s| s.footboxes.iter())
            .any(|node| node.link.is_some());

    let preferred_ratio = config
        .preferred_aspect_ratio
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0);

    let mut width_attr = target_width.to_string();
    let mut height_attr = target_height.to_string();
    let mut style_attr = String::new();
    let preferred_ratio_style = preferred_ratio
        .map(|ratio| format!("aspect-ratio: {:.6};", ratio))
        .unwrap_or_default();
    if dimensions.is_none() && !matches!(layout.diagram, DiagramData::Error(_)) {
        if let DiagramData::C4(c4) = &layout.diagram {
            if c4.use_max_width {
                width_attr = "100%".to_string();
                height_attr.clear();
                style_attr = format!(
                    " style=\"max-width: {:.3}px;{}\"",
                    viewbox_width, preferred_ratio_style
                );
            }
        } else if matches!(layout.diagram, DiagramData::GitGraph(_))
            && config.gitgraph.use_max_width
        {
            width_attr = "100%".to_string();
            height_attr.clear();
            style_attr = format!(
                " style=\"max-width: {:.3}px;{}\"",
                viewbox_width, preferred_ratio_style
            );
        } else if layout.kind == crate::ir::DiagramKind::Mindmap && config.mindmap.use_max_width {
            width_attr = "100%".to_string();
            height_attr.clear();
            style_attr = format!(
                " style=\"max-width: {:.3}px;{}\"",
                viewbox_width, preferred_ratio_style
            );
        } else if layout.kind == crate::ir::DiagramKind::Pie && config.pie.use_max_width {
            width_attr = "100%".to_string();
            height_attr.clear();
            style_attr = format!(
                " style=\"max-width: {:.3}px;{}\"",
                viewbox_width, preferred_ratio_style
            );
        } else if !preferred_ratio_style.is_empty() {
            style_attr = format!(" style=\"{preferred_ratio_style}\"");
        }
    } else if !preferred_ratio_style.is_empty() {
        style_attr = format!(" style=\"{preferred_ratio_style}\"");
    }
    if dimensions.is_some() {
        let background_style = format!("background-color:{};", escape_xml(&theme.background));
        if style_attr.is_empty() {
            style_attr = format!(" style=\"{background_style}\"");
        } else if let Some(quote) = style_attr.rfind('"') {
            style_attr.insert_str(quote, &background_style);
        }
    }
    // The error page keeps its own look: no root class and no theme CSS.
    let is_error = matches!(layout.diagram, DiagramData::Error(_));
    let theme_css = theme_style(theme).filter(|_| !is_error);
    let root_classes: Vec<&str> = root_class(layout.kind)
        .filter(|_| !is_error)
        .into_iter()
        .chain(theme_css.as_ref().map(|(scope, _)| scope.as_str()))
        .collect();
    let class_attr = if root_classes.is_empty() {
        String::new()
    } else {
        format!(" class=\"{}\"", root_classes.join(" "))
    };
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"{} width=\"{width_attr}\"{} viewBox=\"{viewbox_x} {viewbox_y} {viewbox_width} {viewbox_height}\"{style_attr}{class_attr}>",
        if has_links {
            " xmlns:xlink=\"http://www.w3.org/1999/xlink\""
        } else {
            ""
        },
        if height_attr.is_empty() {
            String::new()
        } else {
            format!(" height=\"{height_attr}\"")
        }
    ));

    // First in the document, so it reads like a mermaid.js SVG.
    if let Some((_, style)) = &theme_css {
        svg.push_str(style);
    }

    if matches!(layout.diagram, DiagramData::Error(_)) {
        svg.push_str(&error_style_block(theme));
    }

    svg.push_str(&format!(
        "<rect x=\"{viewbox_x}\" y=\"{viewbox_y}\" width=\"{viewbox_width}\" height=\"{viewbox_height}\" fill=\"{}\"/>",
        theme.background
    ));
    Setup {
        svg,
        state_font_size,
        seq_data,
        is_sequence,
        is_state,
        is_class,
    }
}

/// Defs: one set of arrow markers per edge stroke colour. Returns the
/// colour-to-marker-index map.
pub(super) fn draw_defs(
    svg: &mut String,
    layout: &Layout,
    theme: &Theme,
    is_sequence: bool,
    is_state: bool,
    is_class: bool,
) -> HashMap<String, usize> {
    let mut colors = Vec::new();
    colors.push(theme.line_color.clone());
    for edge in &layout.edges {
        if let Some(color) = &edge.override_style.stroke
            && !colors.contains(color)
        {
            colors.push(color.clone());
        }
    }
    let mut color_ids: HashMap<String, usize> = HashMap::new();
    for (idx, color) in colors.iter().enumerate() {
        color_ids.insert(color.clone(), idx);
    }

    svg.push_str("<defs>");
    let defs_start = svg.len();
    for color in &colors {
        let idx = color_ids.get(color).copied().unwrap_or(0);
        svg.push_str(&format!(
            "<marker id=\"arrow-{idx}\" viewBox=\"0 0 10 10\" refX=\"5\" refY=\"5\" markerUnits=\"userSpaceOnUse\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
            color, color
        ));
        svg.push_str(&format!(
            "<marker id=\"arrow-start-{idx}\" viewBox=\"0 0 10 10\" refX=\"4.5\" refY=\"5\" markerUnits=\"userSpaceOnUse\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M 0 5 L 10 10 L 10 0 z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
            color, color
        ));
        if is_sequence {
            svg.push_str(&format!(
                "<marker id=\"arrow-seq-{idx}\" viewBox=\"-1 0 12 10\" refX=\"7.9\" refY=\"5\" markerUnits=\"userSpaceOnUse\" markerWidth=\"12\" markerHeight=\"12\" orient=\"auto-start-reverse\"><path d=\"M -1 0 L 10 5 L 0 10 z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color,
                color
            ));
            svg.push_str(&format!(
                "<marker id=\"arrow-start-seq-{idx}\" viewBox=\"-1 0 12 10\" refX=\"2.1\" refY=\"5\" markerUnits=\"userSpaceOnUse\" markerWidth=\"12\" markerHeight=\"12\" orient=\"auto\"><path d=\"M 11 0 L 0 5 L 11 10 z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color,
                color
            ));
        }
        if is_state {
            svg.push_str(&format!(
                "<marker id=\"arrow-state-{idx}\" viewBox=\"0 0 20 14\" refX=\"19\" refY=\"7\" markerUnits=\"userSpaceOnUse\" markerWidth=\"20\" markerHeight=\"14\" orient=\"auto\"><path d=\"M 19 7 L 9 13 L 14 7 L 9 1 Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color, color
            ));
        }
        if is_class {
            svg.push_str(&format!(
                "<marker id=\"arrow-class-open-{idx}\" viewBox=\"0 0 20 14\" refX=\"1\" refY=\"7\" markerUnits=\"userSpaceOnUse\" markerWidth=\"20\" markerHeight=\"14\" orient=\"auto\"><path d=\"M 1 7 L 18 13 V 1 Z\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color
            ));
            svg.push_str(&format!(
                "<marker id=\"arrow-class-open-start-{idx}\" viewBox=\"0 0 20 14\" refX=\"18\" refY=\"7\" markerUnits=\"userSpaceOnUse\" markerWidth=\"20\" markerHeight=\"14\" orient=\"auto\"><path d=\"M 1 7 L 18 13 V 1 Z\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color
            ));
            svg.push_str(&format!(
                "<marker id=\"arrow-class-dep-{idx}\" viewBox=\"0 0 20 14\" refX=\"13\" refY=\"7\" markerUnits=\"userSpaceOnUse\" markerWidth=\"20\" markerHeight=\"14\" orient=\"auto\"><path d=\"M 18 7 L 9 13 L 14 7 L 9 1 Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color, color
            ));
            svg.push_str(&format!(
                "<marker id=\"arrow-class-dep-start-{idx}\" viewBox=\"0 0 20 14\" refX=\"6\" refY=\"7\" markerUnits=\"userSpaceOnUse\" markerWidth=\"20\" markerHeight=\"14\" orient=\"auto\"><path d=\"M 5 7 L 9 13 L 1 7 L 9 1 Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"1,0\"/></marker>",
                color, color
            ));
        }
    }
    // The mermaid.js classes of the markers, for the kinds this file draws.
    let dedicated = !matches!(
        layout.diagram,
        DiagramData::Graph { .. } | DiagramData::Sequence(_)
    );
    let (marker_class, shape_class) = marker_classes(layout.kind);
    if !dedicated && (marker_class.is_some() || shape_class.is_some()) {
        let mut markers = svg.split_off(defs_start);
        if let Some(class) = marker_class {
            markers = with_class(&markers, &["marker"], class);
        }
        if let Some(class) = shape_class {
            markers = with_class(&markers, &["path"], class);
        }
        svg.push_str(&markers);
    }
    svg.push_str("</defs>");
    color_ids
}

/// The diagram kinds with a renderer of their own: draw the body and close
/// the `<svg>`. Returns `true` when it drew the diagram.
pub(super) fn draw_dedicated_kind(
    svg: &mut String,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    color_ids: &HashMap<String, usize>,
) -> bool {
    let ids = &layout.elements.ids;
    if let DiagramData::Error(ref error) = layout.diagram {
        // The whole message is one decoration.
        let mut tags = ElementWriter::default();
        tags.open(svg, &ElementTag::new(ElementKind::Decoration, "error"));
        svg.push_str(&render_error(error, theme, config));
        ElementWriter::close(svg);
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::Sankey(ref sankey) = layout.diagram {
        svg.push_str(&render_sankey(sankey, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if layout.kind == crate::ir::DiagramKind::Architecture {
        svg.push_str(&render_architecture(layout, theme, config, color_ids));
        svg.push_str("</svg>");
        return true;
    }

    if layout.kind == crate::ir::DiagramKind::Radar {
        svg.push_str(&render_radar(layout, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if layout.kind == crate::ir::DiagramKind::Requirement {
        svg.push_str(&render_requirement(layout, theme, config));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::Pie(ref pie) = layout.diagram {
        svg.push_str(&render_pie(pie, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::Quadrant(ref quadrant) = layout.diagram {
        svg.push_str(&render_quadrant(quadrant, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::Gantt(ref gantt) = layout.diagram {
        svg.push_str(&render_gantt(gantt, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::XYChart(ref xychart) = layout.diagram {
        svg.push_str(&render_xychart(xychart, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::Timeline(ref timeline) = layout.diagram {
        svg.push_str(&render_timeline(timeline, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::Journey(ref journey) = layout.diagram {
        svg.push_str(&render_journey(journey, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }

    if let DiagramData::GitGraph(ref gitgraph) = layout.diagram {
        svg.push_str(&render_gitgraph(gitgraph, theme, config, ids));
        svg.push_str("</svg>");
        return true;
    }
    false
}
