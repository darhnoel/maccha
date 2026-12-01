use crate::config::LayoutConfig;
use crate::layout::label_placement::{edge_label_padding, endpoint_label_padding};
use crate::layout::{EdgeLayout, Layout};
use crate::render::element::{ElementKind, ElementTag, ElementWriter, with_attr};
use crate::render::paths::{EdgeLabelKind, LabelRect, edge_label_background_visible};
use crate::render::text::{text_block_svg, text_block_svg_with_font_size};
use crate::theme::Theme;

/// What the label emitters of one graph edge share.
pub(super) struct LabelCtx<'a> {
    pub(super) layout: &'a Layout,
    pub(super) theme: &'a Theme,
    pub(super) config: &'a LayoutConfig,
    pub(super) edge: &'a EdgeLayout,
    /// The index-based DOM id (`edge-3`) from before element IDs.
    pub(super) edge_id: &'a str,
    /// The edge's element ID; a label's is `<element_id>/label` and so on.
    pub(super) element_id: &'a str,
    /// The class of each label's wrapper.
    pub(super) class: Option<&'a str>,
    /// The `!important` style of the label text when `linkStyle` set its
    /// colour; empty otherwise.
    pub(super) text_style: String,
    pub(super) state_font_size: f32,
}

/// `text` with the `linkStyle` colour made to outrank a stylesheet.
fn styled(ctx: &LabelCtx, text: String) -> String {
    with_attr(&text, &["text"], &ctx.text_style)
}

/// Opens the wrapper of the edge label named `part` (`label`,
/// `start-label` or `end-label`).
fn open_label(svg: &mut String, tags: &mut ElementWriter, ctx: &LabelCtx, part: &str) {
    let id = format!("{}/{part}", ctx.element_id);
    tags.open(
        svg,
        &ElementTag {
            class: ctx.class,
            ..ElementTag::new(ElementKind::EdgeLabel, &id)
        },
    );
}

/// How an edge's start and end labels are boxed and coloured.
struct EndpointLabelStyle<'a> {
    scale: f32,
    pad_x: f32,
    pad_y: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    fill: &'a str,
    label_color: &'a str,
}

/// Labels: one graph edge's centre label, then its start and end labels.
pub(super) fn draw_edge_labels(svg: &mut String, tags: &mut ElementWriter, ctx: &LabelCtx) {
    let LabelCtx {
        layout,
        theme,
        edge,
        state_font_size,
        ..
    } = *ctx;
    push_center_edge_label(svg, tags, ctx);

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
    let style = EndpointLabelStyle {
        scale: endpoint_label_scale,
        pad_x: endpoint_pad_x,
        pad_y: endpoint_pad_y,
        fill_opacity: endpoint_fill_opacity,
        stroke_opacity: endpoint_stroke_opacity,
        fill: endpoint_label_fill,
        label_color,
    };
    push_start_edge_label(svg, tags, ctx, &style);
    push_end_edge_label(svg, tags, ctx, &style);
}

/// Emits the edge's centre label and its background box.
fn push_center_edge_label(svg: &mut String, tags: &mut ElementWriter, ctx: &LabelCtx) {
    let LabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id,
        state_font_size,
        ..
    } = *ctx;
    if let Some(label) = edge.label.as_ref()
        && let Some((x, y)) = edge.label_anchor
    {
        open_label(svg, tags, ctx, "label");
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
            svg.push_str(&styled(
                ctx,
                text_block_svg_with_font_size(
                    x,
                    y,
                    label,
                    theme,
                    config,
                    state_font_size,
                    "middle",
                    edge.override_style.label_color.as_deref(),
                    false,
                ),
            ));
            svg.push_str("</g>");
        } else {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"center\">"
            ));
            svg.push_str(&styled(
                ctx,
                text_block_svg(
                    x,
                    y,
                    label,
                    theme,
                    config,
                    true,
                    edge.override_style.label_color.as_deref(),
                ),
            ));
            svg.push_str("</g>");
        }
        ElementWriter::close(svg);
    }
}

/// Emits the edge's start label and its background box.
fn push_start_edge_label(
    svg: &mut String,
    tags: &mut ElementWriter,
    ctx: &LabelCtx,
    style: &EndpointLabelStyle,
) {
    let LabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id,
        state_font_size,
        ..
    } = *ctx;
    let EndpointLabelStyle {
        scale: endpoint_label_scale,
        pad_x: endpoint_pad_x,
        pad_y: endpoint_pad_y,
        fill_opacity: endpoint_fill_opacity,
        stroke_opacity: endpoint_stroke_opacity,
        fill: endpoint_label_fill,
        label_color,
    } = *style;
    if let Some(label) = edge.start_label.as_ref()
        && let Some((x, y)) = edge.start_label_anchor
    {
        open_label(svg, tags, ctx, "start-label");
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
            svg.push_str(&styled(
                ctx,
                text_block_svg_with_font_size(
                    x,
                    y,
                    label,
                    theme,
                    config,
                    state_font_size,
                    "middle",
                    Some(label_color),
                    false,
                ),
            ));
            svg.push_str("</g>");
        } else {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"start\">"
            ));
            svg.push_str(&styled(
                ctx,
                text_block_svg(x, y, label, theme, config, false, Some(label_color)),
            ));
            svg.push_str("</g>");
        }
        ElementWriter::close(svg);
    }
}

/// Emits the edge's end label and its background box.
fn push_end_edge_label(
    svg: &mut String,
    tags: &mut ElementWriter,
    ctx: &LabelCtx,
    style: &EndpointLabelStyle,
) {
    let LabelCtx {
        layout,
        theme,
        config,
        edge,
        edge_id,
        state_font_size,
        ..
    } = *ctx;
    let EndpointLabelStyle {
        scale: endpoint_label_scale,
        pad_x: endpoint_pad_x,
        pad_y: endpoint_pad_y,
        fill_opacity: endpoint_fill_opacity,
        stroke_opacity: endpoint_stroke_opacity,
        fill: endpoint_label_fill,
        label_color,
    } = *style;
    if let Some(label) = edge.end_label.as_ref()
        && let Some((x, y)) = edge.end_label_anchor
    {
        open_label(svg, tags, ctx, "end-label");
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
            svg.push_str(&styled(
                ctx,
                text_block_svg_with_font_size(
                    x,
                    y,
                    label,
                    theme,
                    config,
                    state_font_size,
                    "middle",
                    Some(label_color),
                    false,
                ),
            ));
            svg.push_str("</g>");
        } else {
            svg.push_str(&format!(
                "<g class=\"edgeLabel\" data-edge-id=\"{edge_id}\" data-label-kind=\"end\">"
            ));
            svg.push_str(&styled(
                ctx,
                text_block_svg(x, y, label, theme, config, false, Some(label_color)),
            ));
            svg.push_str("</g>");
        }
        ElementWriter::close(svg);
    }
}
