use super::element::{ElementKind, ElementTag, ElementWriter, with_class};
use super::paths::{EdgeLabelKind, LabelRect, edge_label_background_visible, points_to_path};
use super::text::text_block_svg;
use super::util::{TextAt, edge_dom_id, escape_xml, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::layout::Layout;
use crate::layout::REQUIREMENT_NAME_WEIGHT;
use crate::layout::label_placement::edge_label_padding;
use crate::text::measure::NORMAL_WEIGHT;
use crate::theme::Theme;

pub(super) fn render_requirement(layout: &Layout, theme: &Theme, config: &LayoutConfig) -> String {
    let mut svg = String::new();
    let req = &config.requirement;
    let font_family = normalize_font_family(&theme.font_family);
    let measure_font_size = theme.font_size.max(16.0);
    let line_height = measure_font_size * config.label_line_height;

    // SVG `<text>` y is the alphabetic baseline, but the offsets below are
    // computed as glyph-top positions. Shift by the font ascent so header
    // text stays inside the box and body text clears the divider line.
    let ascent = theme.font_size * 0.8;
    let render_line = move |x: f32, y: f32, text: &str, color: &str, bold: bool| -> String {
        let weight = if bold { " font-weight=\"bold\"" } else { "" };
        let weight_value = if bold {
            REQUIREMENT_NAME_WEIGHT
        } else {
            NORMAL_WEIGHT
        };
        format!(
            "<text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"start\" font-family=\"{font_family}\" font-size=\"{size}\" fill=\"{color}\"{weight}>{text}</text>",
            x = x,
            y = y + ascent,
            font_family = font_family,
            size = theme.font_size,
            color = color,
            weight = weight,
            text = text_content_svg(
                text,
                &font_family,
                TextAt {
                    x,
                    anchor: "start",
                    font_size: theme.font_size,
                    weight: weight_value
                }
            )
        )
    };

    push_requirement_markers(&mut svg, req);

    let pad_x = req.render_padding_x;
    let pad_y = req.render_padding_y;
    let has_padding = pad_x.abs() > f32::EPSILON || pad_y.abs() > f32::EPSILON;
    if has_padding {
        svg.push_str(&format!(
            "<g transform=\"translate({:.2},{:.2})\">",
            pad_x, pad_y
        ));
    }

    let mut tags = ElementWriter::default();
    let ids = &layout.elements.ids;
    for (edge_idx, edge) in layout.edges.iter().enumerate() {
        // The relation's line and its label, as one element.
        tags.open(
            &mut svg,
            &ElementTag {
                source: Some(ids.node(&edge.from)),
                target: Some(ids.node(&edge.to)),
                index: Some(edge_idx),
                ..ElementTag::new(ElementKind::Edge, ids.edge(edge_idx))
            },
        );
        let mut relation = String::new();
        push_requirement_edge(&mut relation, layout, edge_idx, edge, theme, config);
        svg.push_str(&with_class(&relation, &["path"], "relationshipLine"));
        ElementWriter::close(&mut svg);
    }

    for node in layout.nodes.values() {
        if node.hidden {
            continue;
        }
        if node.anchor_subgraph.is_some() {
            continue;
        }
        tags.open(
            &mut svg,
            &ElementTag {
                class: Some("node default"),
                ..ElementTag::new(ElementKind::Node, ids.node(&node.id))
            },
        );
        push_requirement_node(&mut svg, node, theme, config, line_height, &render_line);
        ElementWriter::close(&mut svg);
    }

    if has_padding {
        svg.push_str("</g>");
    }

    svg
}

/// Emits the `<defs>` block with the requirement-specific edge markers.
fn push_requirement_markers(svg: &mut String, req: &crate::config::RequirementConfig) {
    // Requirement-specific markers.
    let edge_stroke = escape_xml(&req.edge_stroke);
    svg.push_str("<defs>");
    svg.push_str(&format!(
        "<marker id=\"req-contains-start\" refX=\"0\" refY=\"10\" markerWidth=\"20\" markerHeight=\"20\" orient=\"auto\"><g><circle cx=\"10\" cy=\"10\" r=\"9\" fill=\"none\" stroke=\"{edge_stroke}\" stroke-width=\"1\"/><line x1=\"1\" x2=\"19\" y1=\"10\" y2=\"10\" stroke=\"{edge_stroke}\"/><line y1=\"1\" y2=\"19\" x1=\"10\" x2=\"10\" stroke=\"{edge_stroke}\"/></g></marker>"
    ));
    svg.push_str(&format!(
        "<marker id=\"req-arrow-end\" refX=\"20\" refY=\"10\" markerWidth=\"20\" markerHeight=\"20\" orient=\"auto\"><path d=\"M0,0 L20,10 M20,10 L0,20\" fill=\"none\" stroke=\"{edge_stroke}\" stroke-width=\"1\"/></marker>"
    ));
    svg.push_str("</defs>");
}

/// Emits one relationship path and its optional centre label.
fn push_requirement_edge(
    svg: &mut String,
    layout: &Layout,
    edge_idx: usize,
    edge: &crate::layout::EdgeLayout,
    theme: &Theme,
    config: &LayoutConfig,
) {
    let req = &config.requirement;
    let edge_id = edge_dom_id(edge_idx);
    let stroke = edge
        .override_style
        .stroke
        .as_deref()
        .unwrap_or(req.edge_stroke.as_str());
    let stroke_width = edge
        .override_style
        .stroke_width
        .unwrap_or(req.edge_stroke_width);
    let dash = edge
        .override_style
        .dasharray
        .as_deref()
        .map(|value| format!(" stroke-dasharray=\"{}\"", value))
        .unwrap_or_default();
    let marker_start = if edge.arrow_start {
        " marker-start=\"url(#req-contains-start)\""
    } else {
        ""
    };
    let marker_end = if edge.arrow_end {
        " marker-end=\"url(#req-arrow-end)\""
    } else {
        ""
    };
    let d = points_to_path(&edge.points);
    svg.push_str(&format!(
        "<path id=\"{edge_id}\" data-edge-id=\"{edge_id}\" d=\"{d}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"{dash}{marker_start}{marker_end} stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
    ));

    if let Some(label) = edge.label.as_ref()
        && let Some((x, y)) = edge.label_anchor
    {
        let (pad_x, pad_y) = edge_label_padding(layout.kind, config);
        let rect = LabelRect::from_center(x, y, label.width, label.height, pad_x, pad_y);
        if req.edge_label_background != "none" {
            let visible = edge_label_background_visible(
                layout.kind,
                EdgeLabelKind::Center,
                &edge.points,
                rect,
            );
            let fill_opacity = if visible { 0.5 } else { 0.0 };
            svg.push_str(&format!(
                "<rect data-edge-id=\"{edge_id}\" data-label-kind=\"center\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"none\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                req.edge_label_background,
                fill_opacity
            ));
        }
        let label_color = edge
            .override_style
            .label_color
            .as_deref()
            .unwrap_or(req.edge_label_color.as_str());
        svg.push_str(&format!(
            "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"center\">"
        ));
        svg.push_str(&text_block_svg(
            x,
            y,
            label,
            theme,
            config,
            true,
            Some(label_color),
        ));
        svg.push_str("</g>");
    }
}

/// Emits one requirement box: frame, header lines, divider and body lines.
fn push_requirement_node(
    svg: &mut String,
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
    line_height: f32,
    render_line: &impl Fn(f32, f32, &str, &str, bool) -> String,
) {
    let req = &config.requirement;
    let fill = node.style.fill.as_deref().unwrap_or(req.fill.as_str());
    let base_stroke = node
        .style
        .stroke
        .as_deref()
        .unwrap_or(req.box_stroke.as_str());
    let base_stroke_width = node.style.stroke_width.unwrap_or(req.box_stroke_width);
    let label_color = node
        .style
        .text_color
        .as_deref()
        .unwrap_or(req.label_color.as_str());

    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
        node.x, node.y, node.width, node.height, fill, base_stroke, base_stroke_width
    ));
    if req.stroke != "none" && req.stroke_width > 0.0 {
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
            node.x,
            node.y,
            node.width,
            node.height,
            req.stroke,
            req.stroke_width
        ));
    }

    let lines = &node.label.lines;
    let header_count = lines.len().min(2);
    let body_lines = if lines.len() > 2 { &lines[2..] } else { &[] };
    let header_x = node.x + req.label_padding_x;
    let header_y = node.y + req.label_padding_y;
    let min_header_gap = theme.font_size * 1.25;
    let header_gap = req.header_line_gap.max(min_header_gap);
    if header_count >= 1 {
        svg.push_str(&render_line(
            header_x,
            header_y,
            &lines[0],
            label_color,
            false,
        ));
    }
    if header_count >= 2 {
        let id_y = header_y + header_gap;
        svg.push_str(&render_line(header_x, id_y, &lines[1], label_color, true));
    }

    if !body_lines.is_empty() {
        // Keep the divider below the header text even when the font size
        // exceeds what the configured fixed band height assumes, so
        // header glyphs never cross the divider line.
        let divider_y = node.y + req.divider_offset(theme.font_size, line_height);
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{}\"/>",
            node.x,
            divider_y,
            node.x + node.width,
            divider_y,
            req.divider_color,
            req.divider_width
        ));
        let mut body_y = divider_y + req.label_padding_y;
        for line in body_lines {
            svg.push_str(&render_line(header_x, body_y, line, label_color, false));
            body_y += line_height;
        }
    }
}
