use crate::config::LayoutConfig;
use crate::layout::label_placement::{
    edge_endpoint_label_position, edge_label_padding, endpoint_label_padding,
};
use crate::layout::{EdgeLayout, Layout, SequenceData};
use crate::render::paths::{
    EdgeLabelKind, LabelRect, basis_curve_path, edge_label_background_visible, points_to_path,
    rounded_polyline_path,
};
use crate::render::shapes::{arrowhead_svg, edge_decoration_svg};
use crate::render::text::{text_block_svg, text_block_svg_with_font_size, text_line_svg};
use crate::render::util::edge_dom_id;
use crate::theme::Theme;
use std::collections::HashMap;

/// Sequence messages with their labels, then the autonumber badges.
pub(super) fn draw_sequence_edges(
    svg: &mut String,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    seq_data: Option<&SequenceData>,
    color_ids: &HashMap<String, usize>,
) {
    for (edge_idx, edge) in layout.edges.iter().enumerate() {
        draw_sequence_edge(svg, layout, theme, config, edge_idx, edge, color_ids);
    }

    push_sequence_autonumber_badges(svg, theme, seq_data);
}

/// What the three label emitters of one sequence edge share.
struct SequenceLabelCtx<'a> {
    layout: &'a Layout,
    theme: &'a Theme,
    config: &'a LayoutConfig,
    edge: &'a EdgeLayout,
    edge_id: &'a str,
    label_fill: &'a str,
    label_stroke: &'a str,
}

/// One sequence message: its path, decorations and labels.
fn draw_sequence_edge(
    svg: &mut String,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    edge_idx: usize,
    edge: &EdgeLayout,
    color_ids: &HashMap<String, usize>,
) {
    let edge_id = edge_dom_id(edge_idx);
    let (stroke, stroke_width) = push_sequence_edge_path(svg, theme, edge, &edge_id, color_ids);
    push_sequence_edge_decorations(svg, edge, &stroke, stroke_width);

    let ctx = SequenceLabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id: &edge_id,
        label_fill: theme.edge_label_background.as_str(),
        label_stroke: theme.primary_border_color.as_str(),
    };
    push_sequence_center_label(svg, &ctx);

    let (endpoint_pad_x, endpoint_pad_y) = endpoint_label_padding(layout.kind);
    let end_label_offset = (theme.font_size * 0.6).max(8.0);
    let label_color = edge
        .override_style
        .label_color
        .as_deref()
        .unwrap_or(theme.primary_text_color.as_str());
    push_sequence_start_label(
        svg,
        &ctx,
        (endpoint_pad_x, endpoint_pad_y),
        end_label_offset,
        label_color,
    );
    push_sequence_end_label(
        svg,
        &ctx,
        (endpoint_pad_x, endpoint_pad_y),
        end_label_offset,
        label_color,
    );
}

/// Emits the message path and returns the stroke colour and width it used.
fn push_sequence_edge_path(
    svg: &mut String,
    theme: &Theme,
    edge: &EdgeLayout,
    edge_id: &str,
    color_ids: &HashMap<String, usize>,
) -> (String, f32) {
    let d = points_to_path(&edge.points);
    let mut stroke = theme.line_color.clone();
    if let Some(color) = &edge.override_style.stroke {
        stroke = color.clone();
    }
    let marker_id = color_ids.get(&stroke).copied().unwrap_or(0);
    let marker_end = if edge.arrow_end {
        format!("marker-end=\"url(#arrow-seq-{marker_id})\"")
    } else {
        String::new()
    };
    let marker_start = if edge.arrow_start {
        format!("marker-start=\"url(#arrow-start-seq-{marker_id})\"")
    } else {
        String::new()
    };

    let mut dash = String::new();
    if edge.style == crate::ir::EdgeStyle::Dotted {
        dash = "stroke-dasharray=\"2,2\"".to_string();
    }
    if let Some(dash_override) = &edge.override_style.dasharray {
        dash = format!("stroke-dasharray=\"{}\"", dash_override);
    }
    let stroke_width = edge.override_style.stroke_width.unwrap_or(1.5);
    svg.push_str(&format!(
        "<path id=\"{edge_id}\" class=\"edgePath\" data-edge-id=\"{edge_id}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" {} {} {} stroke-linecap=\"round\" stroke-linejoin=\"round\" />",
        d, stroke, stroke_width, marker_end, marker_start, dash
    ));
    (stroke, stroke_width)
}

/// Emits the start and end decorations of a message, when it has any.
fn push_sequence_edge_decorations(
    svg: &mut String,
    edge: &EdgeLayout,
    stroke: &str,
    stroke_width: f32,
) {
    if let Some(point) = edge.points.first().copied()
        && let Some(decoration) = edge.start_decoration
    {
        let angle = crate::edge_geometry::edge_endpoint_angle(&edge.points, true);
        svg.push_str(&edge_decoration_svg(
            point,
            angle,
            decoration,
            stroke,
            stroke_width,
            true,
        ));
    }
    if let Some(point) = edge.points.last().copied()
        && let Some(decoration) = edge.end_decoration
    {
        let angle = crate::edge_geometry::edge_endpoint_angle(&edge.points, false);
        svg.push_str(&edge_decoration_svg(
            point,
            angle,
            decoration,
            stroke,
            stroke_width,
            false,
        ));
    }
}

/// Emits the message's centre label, above the line when it has no anchor.
fn push_sequence_center_label(svg: &mut String, ctx: &SequenceLabelCtx) {
    let SequenceLabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id,
        label_fill: edge_label_fill,
        label_stroke: edge_label_stroke,
    } = *ctx;
    let (center_pad_x, center_pad_y) = edge_label_padding(layout.kind, config);
    if let Some(label) = edge.label.as_ref() {
        let (mid_x, label_y) = edge.label_anchor.unwrap_or_else(|| {
            let start = edge.points.first().copied().unwrap_or((0.0, 0.0));
            let end = edge.points.last().copied().unwrap_or(start);
            let mid_x = (start.0 + end.0) / 2.0;
            let line_y = start.1;
            let gap = if layout.kind == crate::ir::DiagramKind::Sequence {
                (theme.font_size * 0.25).clamp(3.0, 5.0)
            } else {
                (theme.font_size * 0.6).max(8.0)
            };
            (mid_x, line_y - gap - label.height / 2.0)
        });
        let label_color = edge
            .override_style
            .label_color
            .as_deref()
            .unwrap_or(theme.primary_text_color.as_str());
        if edge_label_fill != "none" {
            let rect = LabelRect::from_center(
                mid_x,
                label_y,
                label.width,
                label.height,
                center_pad_x,
                center_pad_y,
            );
            let visible = edge_label_background_visible(
                layout.kind,
                EdgeLabelKind::Center,
                &edge.points,
                rect,
            );
            let fill_opacity = if visible { 0.90 } else { 0.0 };
            let stroke_opacity = if visible { 0.30 } else { 0.0 };
            svg.push_str(&format!(
                "<rect class=\"edgeLabel sequenceEdgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"center\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.8\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                edge_label_fill,
                fill_opacity,
                edge_label_stroke,
                stroke_opacity
            ));
        }
        svg.push_str(&format!(
            "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"center\">"
        ));
        svg.push_str(&text_block_svg(
            mid_x,
            label_y,
            label,
            theme,
            config,
            false,
            Some(label_color),
        ));
        svg.push_str("</g>");
    }
}

/// Emits the label at the message's start, when it has one.
fn push_sequence_start_label(
    svg: &mut String,
    ctx: &SequenceLabelCtx,
    (endpoint_pad_x, endpoint_pad_y): (f32, f32),
    end_label_offset: f32,
    label_color: &str,
) {
    let SequenceLabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id,
        label_fill: edge_label_fill,
        label_stroke: edge_label_stroke,
    } = *ctx;
    if let Some(label) = edge.start_label.as_ref()
        && let Some((x, y)) = edge
            .start_label_anchor
            .or_else(|| edge_endpoint_label_position(edge, true, end_label_offset))
    {
        if edge_label_fill != "none" {
            let rect = LabelRect::from_center(
                x,
                y,
                label.width,
                label.height,
                endpoint_pad_x,
                endpoint_pad_y,
            );
            let visible = edge_label_background_visible(
                layout.kind,
                EdgeLabelKind::Start,
                &edge.points,
                rect,
            );
            let fill_opacity = if visible { 0.88 } else { 0.0 };
            let stroke_opacity = if visible { 0.28 } else { 0.0 };
            svg.push_str(&format!(
                "<rect class=\"edgeLabel sequenceEndpointLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"start\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.75\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                edge_label_fill,
                fill_opacity,
                edge_label_stroke,
                stroke_opacity
            ));
        }
        svg.push_str(&format!(
            "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"start\">"
        ));
        svg.push_str(&text_block_svg(
            x,
            y,
            label,
            theme,
            config,
            false,
            Some(label_color),
        ));
        svg.push_str("</g>");
    }
}

/// Emits the label at the message's end, when it has one.
fn push_sequence_end_label(
    svg: &mut String,
    ctx: &SequenceLabelCtx,
    (endpoint_pad_x, endpoint_pad_y): (f32, f32),
    end_label_offset: f32,
    label_color: &str,
) {
    let SequenceLabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id,
        label_fill: edge_label_fill,
        label_stroke: edge_label_stroke,
    } = *ctx;
    if let Some(label) = edge.end_label.as_ref()
        && let Some((x, y)) = edge
            .end_label_anchor
            .or_else(|| edge_endpoint_label_position(edge, false, end_label_offset))
    {
        if edge_label_fill != "none" {
            let rect = LabelRect::from_center(
                x,
                y,
                label.width,
                label.height,
                endpoint_pad_x,
                endpoint_pad_y,
            );
            let visible =
                edge_label_background_visible(layout.kind, EdgeLabelKind::End, &edge.points, rect);
            let fill_opacity = if visible { 0.88 } else { 0.0 };
            let stroke_opacity = if visible { 0.28 } else { 0.0 };
            svg.push_str(&format!(
                "<rect class=\"edgeLabel sequenceEndpointLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"end\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.75\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                edge_label_fill,
                fill_opacity,
                edge_label_stroke,
                stroke_opacity
            ));
        }
        svg.push_str(&format!(
            "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"end\">"
        ));
        svg.push_str(&text_block_svg(
            x,
            y,
            label,
            theme,
            config,
            false,
            Some(label_color),
        ));
        svg.push_str("</g>");
    }
}

/// Emits the autonumber badges; runs after every message has been drawn.
fn push_sequence_autonumber_badges(
    svg: &mut String,
    theme: &Theme,
    seq_data: Option<&SequenceData>,
) {
    for number in seq_data.map(|s| s.numbers.as_slice()).unwrap_or_default() {
        let r = (theme.font_size * 0.45).max(6.0);
        svg.push_str(&format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            number.x,
            number.y,
            r,
            theme.sequence_activation_fill,
            theme.sequence_activation_border
        ));
        let label = number.value.to_string();
        svg.push_str(&text_line_svg(
            number.x,
            number.y + theme.font_size * 0.35,
            label.as_str(),
            theme,
            theme.primary_text_color.as_str(),
            "middle",
        ));
    }
}

/// Edges of the other graph kinds: path, arrowheads and decorations, then
/// each edge's labels.
pub(super) fn draw_graph_edges(
    svg: &mut String,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    color_ids: &HashMap<String, usize>,
    overlay_flowchart: bool,
    state_font_size: f32,
) {
    let base_edge_width = match layout.kind {
        crate::ir::DiagramKind::Class
        | crate::ir::DiagramKind::State
        | crate::ir::DiagramKind::Er => 1.0,
        _ => 2.0,
    };
    for (edge_idx, edge) in layout.edges.iter().enumerate() {
        let d = if layout.kind == crate::ir::DiagramKind::Flowchart && edge.points.len() > 2 {
            rounded_polyline_path(&edge.points, 10.0)
        } else if layout.kind == crate::ir::DiagramKind::Mindmap && edge.points.len() > 2 {
            basis_curve_path(&edge.points)
        } else {
            points_to_path(&edge.points)
        };
        let mut stroke = theme.line_color.clone();
        let edge_id = edge_dom_id(edge_idx);
        let (mut dash, mut stroke_width) = match edge.style {
            crate::ir::EdgeStyle::Solid => (String::new(), base_edge_width),
            crate::ir::EdgeStyle::Dotted => {
                ("stroke-dasharray=\"4 4\"".to_string(), base_edge_width)
            }
            crate::ir::EdgeStyle::Thick => (String::new(), 3.5),
        };

        if let Some(color) = &edge.override_style.stroke {
            stroke = color.clone();
        }
        let marker_id = color_ids.get(&stroke).copied().unwrap_or(0);
        let marker_end = if edge.arrow_end && !overlay_flowchart {
            match layout.kind {
                crate::ir::DiagramKind::State => {
                    format!("marker-end=\"url(#arrow-state-{marker_id})\"")
                }
                crate::ir::DiagramKind::Class => match edge.arrow_end_kind {
                    Some(crate::ir::EdgeArrowhead::OpenTriangle) => {
                        format!("marker-end=\"url(#arrow-class-open-{marker_id})\"")
                    }
                    Some(crate::ir::EdgeArrowhead::ClassDependency) => {
                        format!("marker-end=\"url(#arrow-class-dep-{marker_id})\"")
                    }
                    None => format!("marker-end=\"url(#arrow-{marker_id})\""),
                },
                _ => format!("marker-end=\"url(#arrow-{marker_id})\""),
            }
        } else {
            String::new()
        };
        let marker_start = if edge.arrow_start && !overlay_flowchart {
            match layout.kind {
                crate::ir::DiagramKind::State => {
                    format!("marker-start=\"url(#arrow-state-{marker_id})\"")
                }
                crate::ir::DiagramKind::Class => match edge.arrow_start_kind {
                    Some(crate::ir::EdgeArrowhead::OpenTriangle) => {
                        format!("marker-start=\"url(#arrow-class-open-start-{marker_id})\"")
                    }
                    Some(crate::ir::EdgeArrowhead::ClassDependency) => {
                        format!("marker-start=\"url(#arrow-class-dep-start-{marker_id})\"")
                    }
                    None => format!("marker-start=\"url(#arrow-start-{marker_id})\""),
                },
                _ => format!("marker-start=\"url(#arrow-start-{marker_id})\""),
            }
        } else {
            String::new()
        };
        if let Some(width) = edge.override_style.stroke_width {
            stroke_width = width;
        }
        if let Some(dash_override) = &edge.override_style.dasharray {
            dash = format!("stroke-dasharray=\"{}\"", dash_override);
        }
        svg.push_str(&format!(
            "<path id=\"{edge_id}\" class=\"edgePath\" data-edge-id=\"{edge_id}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" {} {} {} stroke-linecap=\"round\" stroke-linejoin=\"round\" />",
            d, stroke, stroke_width, marker_end, marker_start, dash
        ));

        if overlay_flowchart {
            if edge.arrow_start
                && let Some(point) = edge.points.first().copied()
            {
                let angle = crate::edge_geometry::edge_endpoint_angle(&edge.points, true) + 180.0;
                svg.push_str(&arrowhead_svg(point, angle, stroke.as_str(), stroke_width));
            }
            if edge.arrow_end
                && let Some(point) = edge.points.last().copied()
            {
                let angle = crate::edge_geometry::edge_endpoint_angle(&edge.points, false);
                svg.push_str(&arrowhead_svg(point, angle, stroke.as_str(), stroke_width));
            }
        }

        if let Some(point) = edge.points.first().copied()
            && let Some(decoration) = edge.start_decoration
        {
            let angle = crate::edge_geometry::edge_endpoint_angle(&edge.points, true);
            svg.push_str(&edge_decoration_svg(
                point,
                angle,
                decoration,
                &stroke,
                stroke_width,
                true,
            ));
        }
        if let Some(point) = edge.points.last().copied()
            && let Some(decoration) = edge.end_decoration
        {
            let angle = crate::edge_geometry::edge_endpoint_angle(&edge.points, false);
            svg.push_str(&edge_decoration_svg(
                point,
                angle,
                decoration,
                &stroke,
                stroke_width,
                false,
            ));
        }

        draw_edge_labels(svg, layout, theme, config, edge, &edge_id, state_font_size);
    }
}

/// Labels: one graph edge's centre label, then its start and end labels.
fn draw_edge_labels(
    svg: &mut String,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    edge: &EdgeLayout,
    edge_id: &str,
    state_font_size: f32,
) {
    if let Some(label) = edge.label.as_ref()
        && let Some((x, y)) = edge.label_anchor
    {
        let (pad_x, pad_y) = edge_label_padding(layout.kind, config);
        let (fill_opacity, stroke_opacity) = match layout.kind {
            crate::ir::DiagramKind::State => (0.7, 0.25),
            crate::ir::DiagramKind::Flowchart => (0.95, 0.45),
            _ => (0.85, 0.35),
        };
        let label_scale = if layout.kind == crate::ir::DiagramKind::State {
            (state_font_size / theme.font_size).min(1.0)
        } else {
            1.0
        };
        let label_w = label.width * label_scale;
        let label_h = label.height * label_scale;
        let rect = LabelRect::from_center(x, y, label_w, label_h, pad_x, pad_y);
        let label_fill = theme.edge_label_background.as_str();
        if label_fill != "none" {
            let visible = edge_label_background_visible(
                layout.kind,
                EdgeLabelKind::Center,
                &edge.points,
                rect,
            );
            let fill_opacity = if visible { fill_opacity } else { 0.0 };
            let stroke_opacity = if visible { stroke_opacity } else { 0.0 };
            svg.push_str(&format!(
                "<rect data-edge-id=\"{edge_id}\" data-label-kind=\"center\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.8\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                label_fill,
                fill_opacity,
                theme.primary_border_color,
                stroke_opacity
            ));
        }
        if layout.kind == crate::ir::DiagramKind::State {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"center\">"
            ));
            svg.push_str(&text_block_svg_with_font_size(
                x,
                y,
                label,
                theme,
                config,
                state_font_size,
                "middle",
                edge.override_style.label_color.as_deref(),
                false,
            ));
            svg.push_str("</g>");
        } else {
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
                edge.override_style.label_color.as_deref(),
            ));
            svg.push_str("</g>");
        }
    }

    let endpoint_label_scale = if layout.kind == crate::ir::DiagramKind::State {
        (state_font_size / theme.font_size).min(1.0)
    } else {
        1.0
    };
    let (endpoint_pad_x, endpoint_pad_y) = endpoint_label_padding(layout.kind);
    let (endpoint_fill_opacity, endpoint_stroke_opacity) = match layout.kind {
        crate::ir::DiagramKind::State => (0.7, 0.25),
        crate::ir::DiagramKind::Flowchart => (0.95, 0.45),
        crate::ir::DiagramKind::Class => (0.9, 0.4),
        _ => (0.85, 0.35),
    };
    let endpoint_label_fill = theme.edge_label_background.as_str();
    let label_color = edge
        .override_style
        .label_color
        .as_deref()
        .unwrap_or(theme.primary_text_color.as_str());
    if let Some(label) = edge.start_label.as_ref()
        && let Some((x, y)) = edge.start_label_anchor
    {
        let label_w = label.width * endpoint_label_scale;
        let label_h = label.height * endpoint_label_scale;
        let rect = LabelRect::from_center(x, y, label_w, label_h, endpoint_pad_x, endpoint_pad_y);
        if endpoint_label_fill != "none" {
            let visible = edge_label_background_visible(
                layout.kind,
                EdgeLabelKind::Start,
                &edge.points,
                rect,
            );
            let fill_opacity = if visible { endpoint_fill_opacity } else { 0.0 };
            let stroke_opacity = if visible {
                endpoint_stroke_opacity
            } else {
                0.0
            };
            svg.push_str(&format!(
                "<rect data-edge-id=\"{edge_id}\" data-label-kind=\"start\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.8\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                endpoint_label_fill,
                fill_opacity,
                theme.primary_border_color,
                stroke_opacity
            ));
        }
        if layout.kind == crate::ir::DiagramKind::State {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"start\">"
            ));
            svg.push_str(&text_block_svg_with_font_size(
                x,
                y,
                label,
                theme,
                config,
                state_font_size,
                "middle",
                Some(label_color),
                false,
            ));
            svg.push_str("</g>");
        } else {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"start\">"
            ));
            svg.push_str(&text_block_svg(
                x,
                y,
                label,
                theme,
                config,
                false,
                Some(label_color),
            ));
            svg.push_str("</g>");
        }
    }
    if let Some(label) = edge.end_label.as_ref()
        && let Some((x, y)) = edge.end_label_anchor
    {
        let label_w = label.width * endpoint_label_scale;
        let label_h = label.height * endpoint_label_scale;
        let rect = LabelRect::from_center(x, y, label_w, label_h, endpoint_pad_x, endpoint_pad_y);
        if endpoint_label_fill != "none" {
            let visible =
                edge_label_background_visible(layout.kind, EdgeLabelKind::End, &edge.points, rect);
            let fill_opacity = if visible { endpoint_fill_opacity } else { 0.0 };
            let stroke_opacity = if visible {
                endpoint_stroke_opacity
            } else {
                0.0
            };
            svg.push_str(&format!(
                "<rect data-edge-id=\"{edge_id}\" data-label-kind=\"end\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.8\"/>",
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                endpoint_label_fill,
                fill_opacity,
                theme.primary_border_color,
                stroke_opacity
            ));
        }
        if layout.kind == crate::ir::DiagramKind::State {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"end\">"
            ));
            svg.push_str(&text_block_svg_with_font_size(
                x,
                y,
                label,
                theme,
                config,
                state_font_size,
                "middle",
                Some(label_color),
                false,
            ));
            svg.push_str("</g>");
        } else {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"end\">"
            ));
            svg.push_str(&text_block_svg(
                x,
                y,
                label,
                theme,
                config,
                false,
                Some(label_color),
            ));
            svg.push_str("</g>");
        }
    }
}
