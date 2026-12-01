use super::classes::{label_class, node_class, shape_class, shape_style, text_style};
use crate::config::LayoutConfig;
use crate::layout::{Layout, SequenceData};
use crate::render::element::{ElementKind, ElementTag, ElementWriter, with_attr, with_class};
use crate::render::er::{render_er_node, render_er_node_label};
use crate::render::shapes::shape_svg;
use crate::render::text::{
    divider_lines_svg, is_divider_line, text_block_svg, text_block_svg_anchor,
    text_block_svg_class, text_block_svg_with_font_size,
};
use crate::render::util::{escape_xml, link_attrs};
use crate::theme::Theme;
use std::cmp::Ordering;

/// The elements `shape_svg` draws a node's outline with.
const SHAPE_TAGS: &[&str] = &["rect", "circle", "ellipse", "polygon", "path"];

/// Nodes of the graph kinds (treemap largest first), then any footboxes.
pub(super) fn draw_graph_nodes(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    seq_data: Option<&SequenceData>,
    state_font_size: f32,
) {
    let mut nodes_to_draw: Vec<&crate::layout::NodeLayout> =
        if layout.kind == crate::ir::DiagramKind::Treemap {
            let mut nodes: Vec<&crate::layout::NodeLayout> = layout.nodes.values().collect();
            nodes.sort_by(|a, b| {
                let area_a = a.width * a.height;
                let area_b = b.width * b.height;
                area_b.partial_cmp(&area_a).unwrap_or(Ordering::Equal)
            });
            nodes
        } else {
            layout.nodes.values().collect()
        };

    for node in nodes_to_draw.drain(..) {
        if node.hidden {
            continue;
        }
        if node.anchor_subgraph.is_some() {
            continue;
        }
        let class = node_class(layout.kind, node, &layout.elements);
        tags.open(
            svg,
            &ElementTag {
                parent: layout.elements.node_parent(&node.id),
                class: class.as_deref(),
                ..ElementTag::new(ElementKind::Node, layout.elements.ids.node(&node.id))
            },
        );
        // The classes of the shape and of the label text, where the kind has them.
        let classed = |markup: String, tags: &[&str], class: Option<&str>| match class {
            Some(class) => with_class(&markup, tags, class),
            None => markup,
        };
        let text_class = label_class(layout.kind);
        let link_attrs = node.link.as_ref().and_then(link_attrs);
        if let (Some(link), Some(attrs)) = (node.link.as_ref(), link_attrs.as_deref()) {
            svg.push_str(&format!("<a {attrs}>"));
            if let Some(title) = link.title.as_deref() {
                svg.push_str(&format!("<title>{}</title>", escape_xml(title)));
            }
        }
        if layout.kind == crate::ir::DiagramKind::Er {
            let er_node = render_er_node(node, theme, config);
            svg.push_str(&classed(er_node, &["text"], text_class));
            if link_attrs.is_some() {
                svg.push_str("</a>");
            }
            ElementWriter::close(svg);
            continue;
        }
        // A style the source set outranks any stylesheet.
        let styled = layout.elements.node_is_styled(&node.id);
        let shape = classed(
            shape_svg(node, theme, config),
            SHAPE_TAGS,
            shape_class(layout.kind, node),
        );
        if styled {
            svg.push_str(&with_attr(&shape, SHAPE_TAGS, &shape_style(&node.style)));
        } else {
            svg.push_str(&shape);
        }
        if layout.kind != crate::ir::DiagramKind::Er {
            let divider_line_height = if layout.kind == crate::ir::DiagramKind::Class {
                theme.font_size * config.class_label_line_height()
            } else {
                theme.font_size * config.label_line_height
            };
            svg.push_str(&divider_lines_svg(node, theme, divider_line_height));
        }
        let center_x = node.x + node.width / 2.0;
        let center_y = node.y + node.height / 2.0;
        let hide_label = node.label.lines.iter().all(|line| line.trim().is_empty())
            || node.id.starts_with("__start_")
            || node.id.starts_with("__end_");
        if !hide_label {
            let label_svg = if layout.kind == crate::ir::DiagramKind::Treemap {
                let label_x = node.x + config.treemap.label_padding_x;
                let label_y = node.y + config.treemap.label_padding_y + node.label.height / 2.0;
                text_block_svg_anchor(
                    label_x,
                    label_y,
                    &node.label,
                    theme,
                    config,
                    "start",
                    node.style.text_color.as_deref(),
                )
            } else if layout.kind == crate::ir::DiagramKind::Er {
                render_er_node_label(node, theme, config).unwrap_or_else(|| {
                    if node.label.lines.iter().any(|line| is_divider_line(line)) {
                        text_block_svg_class(node, theme, config, node.style.text_color.as_deref())
                    } else {
                        text_block_svg(
                            center_x,
                            center_y,
                            &node.label,
                            theme,
                            config,
                            false,
                            node.style.text_color.as_deref(),
                        )
                    }
                })
            } else if node.label.lines.iter().any(|line| is_divider_line(line)) {
                text_block_svg_class(node, theme, config, node.style.text_color.as_deref())
            } else if layout.kind == crate::ir::DiagramKind::State {
                text_block_svg_with_font_size(
                    center_x,
                    center_y,
                    &node.label,
                    theme,
                    config,
                    state_font_size,
                    "middle",
                    node.style.text_color.as_deref(),
                    false,
                )
            } else {
                text_block_svg(
                    center_x,
                    center_y,
                    &node.label,
                    theme,
                    config,
                    false,
                    node.style.text_color.as_deref(),
                )
            };
            let label_svg = classed(label_svg, &["text"], text_class);
            if styled {
                let style = text_style(node.style.text_color.as_deref());
                svg.push_str(&with_attr(&label_svg, &["text"], &style));
            } else {
                svg.push_str(&label_svg);
            }
        }
        if link_attrs.is_some() {
            svg.push_str("</a>");
        }
        ElementWriter::close(svg);
    }

    for footbox in seq_data.map(|s| s.footboxes.as_slice()).unwrap_or_default() {
        let link_attrs = footbox.link.as_ref().and_then(link_attrs);
        if let (Some(link), Some(attrs)) = (footbox.link.as_ref(), link_attrs.as_deref()) {
            svg.push_str(&format!("<a {attrs}>"));
            if let Some(title) = link.title.as_deref() {
                svg.push_str(&format!("<title>{}</title>", escape_xml(title)));
            }
        }
        svg.push_str(&shape_svg(footbox, theme, config));
        let divider_line_height = theme.font_size * config.label_line_height;
        svg.push_str(&divider_lines_svg(footbox, theme, divider_line_height));
        let center_x = footbox.x + footbox.width / 2.0;
        let center_y = footbox.y + footbox.height / 2.0;
        let hide_label = footbox
            .label
            .lines
            .iter()
            .all(|line| line.trim().is_empty())
            || footbox.id.starts_with("__start_")
            || footbox.id.starts_with("__end_");
        if !hide_label {
            let label_svg = if footbox.label.lines.iter().any(|line| is_divider_line(line)) {
                text_block_svg_class(footbox, theme, config, footbox.style.text_color.as_deref())
            } else {
                text_block_svg(
                    center_x,
                    center_y,
                    &footbox.label,
                    theme,
                    config,
                    false,
                    footbox.style.text_color.as_deref(),
                )
            };
            svg.push_str(&label_svg);
        }
        if link_attrs.is_some() {
            svg.push_str("</a>");
        }
    }
}

/// Sequence actors: the participant boxes, then the footboxes.
pub(super) fn draw_sequence_actors(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    seq_data: Option<&SequenceData>,
) {
    let ids = &layout.elements.ids;
    for node in layout.nodes.values() {
        if node.hidden {
            continue;
        }
        if node.anchor_subgraph.is_some() {
            continue;
        }
        tags.open(svg, &ElementTag::new(ElementKind::Node, ids.node(&node.id)));
        let link_attrs = node.link.as_ref().and_then(link_attrs);
        if let (Some(link), Some(attrs)) = (node.link.as_ref(), link_attrs.as_deref()) {
            svg.push_str(&format!("<a {attrs}>"));
            if let Some(title) = link.title.as_deref() {
                svg.push_str(&format!("<title>{}</title>", escape_xml(title)));
            }
        }
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" ry=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.0\" class=\"actor actor-top\"/>",
            node.x,
            node.y,
            node.width,
            node.height,
            theme.sequence_actor_fill,
            theme.sequence_actor_border
        ));
        let center_x = node.x + node.width / 2.0;
        let center_y = node.y + node.height / 2.0;
        let hide_label = node.label.lines.iter().all(|line| line.trim().is_empty())
            || node.id.starts_with("__start_")
            || node.id.starts_with("__end_");
        if !hide_label {
            let name = text_block_svg(
                center_x,
                center_y,
                &node.label,
                theme,
                config,
                false,
                node.style.text_color.as_deref(),
            );
            svg.push_str(&with_class(&name, &["text"], "actor actor-box"));
        }
        if link_attrs.is_some() {
            svg.push_str("</a>");
        }
        ElementWriter::close(svg);
    }
    for footbox in seq_data.map(|s| s.footboxes.as_slice()).unwrap_or_default() {
        tags.open(
            svg,
            &ElementTag::new(ElementKind::Node, ids.node(&footbox.id)),
        );
        let link_attrs = footbox.link.as_ref().and_then(link_attrs);
        if let (Some(link), Some(attrs)) = (footbox.link.as_ref(), link_attrs.as_deref()) {
            svg.push_str(&format!("<a {attrs}>"));
            if let Some(title) = link.title.as_deref() {
                svg.push_str(&format!("<title>{}</title>", escape_xml(title)));
            }
        }
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" ry=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.0\" class=\"actor actor-bottom\"/>",
            footbox.x,
            footbox.y,
            footbox.width,
            footbox.height,
            theme.sequence_actor_fill,
            theme.sequence_actor_border
        ));
        let center_x = footbox.x + footbox.width / 2.0;
        let center_y = footbox.y + footbox.height / 2.0;
        let hide_label = footbox
            .label
            .lines
            .iter()
            .all(|line| line.trim().is_empty())
            || footbox.id.starts_with("__start_")
            || footbox.id.starts_with("__end_");
        if !hide_label {
            let name = text_block_svg(
                center_x,
                center_y,
                &footbox.label,
                theme,
                config,
                false,
                footbox.style.text_color.as_deref(),
            );
            svg.push_str(&with_class(&name, &["text"], "actor actor-box"));
        }
        if link_attrs.is_some() {
            svg.push_str("</a>");
        }
        ElementWriter::close(svg);
    }
}
