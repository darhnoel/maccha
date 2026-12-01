use super::element::{ElementKind, ElementTag, ElementWriter};
use super::paths::points_to_path;
use super::util::{TextAt, escape_xml, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::layout::Layout;
use crate::text::measure::NORMAL_WEIGHT;
use crate::theme::Theme;
use std::collections::HashMap;

/// Render an architecture diagram icon as SVG.
/// Returns SVG elements (paths/circles) drawn within the given width/height box.
fn architecture_icon_svg(icon_type: Option<&str>, w: f32, h: f32, fill: &str) -> String {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let r = w.min(h) * 0.35;
    let sw = (w * 0.02).max(1.5);
    let style = format!(
        "fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
        fill, sw
    );
    let icon = icon_type.unwrap_or_default().to_ascii_lowercase();
    match icon.as_str() {
        "internet" | "globe" => {
            // Globe: circle + vertical ellipse + horizontal line + vertical line
            format!(
                "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" {style}/>\
                 <ellipse cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{rx:.1}\" ry=\"{r:.1}\" {style}/>\
                 <line x1=\"{x1:.1}\" y1=\"{cy:.1}\" x2=\"{x2:.1}\" y2=\"{cy:.1}\" {style}/>\
                 <line x1=\"{cx:.1}\" y1=\"{y1:.1}\" x2=\"{cx:.1}\" y2=\"{y2:.1}\" {style}/>",
                rx = r * 0.5,
                x1 = cx - r,
                x2 = cx + r,
                y1 = cy - r,
                y2 = cy + r,
            )
        }
        name if name.contains("internet")
            || name.contains("gateway")
            || name.contains("api-gateway") =>
        {
            format!(
                "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" {style}/>\
                 <ellipse cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{rx:.1}\" ry=\"{r:.1}\" {style}/>\
                 <line x1=\"{x1:.1}\" y1=\"{cy:.1}\" x2=\"{x2:.1}\" y2=\"{cy:.1}\" {style}/>",
                rx = r * 0.5,
                x1 = cx - r,
                x2 = cx + r,
            )
        }
        "server" => {
            // Server rack: stacked rectangles
            let bx = cx - r;
            let by = cy - r;
            let bw = r * 2.0;
            let bh = r * 2.0;
            let rows = 3;
            let row_h = bh / rows as f32;
            let mut s = String::new();
            for i in 0..rows {
                let ry = by + i as f32 * row_h;
                s.push_str(&format!(
                    "<rect x=\"{bx:.1}\" y=\"{ry:.1}\" width=\"{bw:.1}\" height=\"{row_h:.1}\" rx=\"2\" {style}/>"
                ));
                // Small indicator circle in each row
                let dot_x = bx + bw - row_h * 0.35;
                let dot_y = ry + row_h * 0.5;
                let dot_r = row_h * 0.12;
                s.push_str(&format!(
                    "<circle cx=\"{dot_x:.1}\" cy=\"{dot_y:.1}\" r=\"{dot_r:.1}\" fill=\"{fill}\" stroke=\"none\"/>"
                ));
            }
            s
        }
        name if name.contains("server") || name.contains("ec2") || name.contains("compute") => {
            let bx = cx - r;
            let by = cy - r;
            let bw = r * 2.0;
            let bh = r * 2.0;
            let rows = 3;
            let row_h = bh / rows as f32;
            let mut s = String::new();
            for i in 0..rows {
                let ry = by + i as f32 * row_h;
                s.push_str(&format!(
                    "<rect x=\"{bx:.1}\" y=\"{ry:.1}\" width=\"{bw:.1}\" height=\"{row_h:.1}\" rx=\"2\" {style}/>"
                ));
                let dot_x = bx + bw - row_h * 0.35;
                let dot_y = ry + row_h * 0.5;
                let dot_r = row_h * 0.12;
                s.push_str(&format!(
                    "<circle cx=\"{dot_x:.1}\" cy=\"{dot_y:.1}\" r=\"{dot_r:.1}\" fill=\"{fill}\" stroke=\"none\"/>"
                ));
            }
            s
        }
        "database" | "disk" => {
            // Database cylinder: rect body + ellipses top/bottom
            let bx = cx - r;
            let bw = r * 2.0;
            let ell_ry = r * 0.3;
            let body_top = cy - r + ell_ry;
            let body_bot = cy + r - ell_ry;
            let body_h = body_bot - body_top;
            format!(
                "<rect x=\"{bx:.1}\" y=\"{body_top:.1}\" width=\"{bw:.1}\" height=\"{body_h:.1}\" {style}/>\
                 <ellipse cx=\"{cx:.1}\" cy=\"{body_top:.1}\" rx=\"{r:.1}\" ry=\"{ell_ry:.1}\" {style}/>\
                 <ellipse cx=\"{cx:.1}\" cy=\"{body_bot:.1}\" rx=\"{r:.1}\" ry=\"{ell_ry:.1}\" {style}/>\
                 <line x1=\"{x1:.1}\" y1=\"{body_top:.1}\" x2=\"{x1:.1}\" y2=\"{body_bot:.1}\" {style}/>\
                 <line x1=\"{x2:.1}\" y1=\"{body_top:.1}\" x2=\"{x2:.1}\" y2=\"{body_bot:.1}\" {style}/>",
                x1 = bx,
                x2 = bx + bw,
            )
        }
        name if name.contains("database")
            || name.contains("aurora")
            || name.contains("rds")
            || name.contains("dynamodb")
            || name.contains("db")
            || name.contains("disk")
            || name.contains("storage")
            || name.contains("s3")
            || name.contains("glacier") =>
        {
            let bx = cx - r;
            let bw = r * 2.0;
            let ell_ry = r * 0.3;
            let body_top = cy - r + ell_ry;
            let body_bot = cy + r - ell_ry;
            let body_h = body_bot - body_top;
            format!(
                "<rect x=\"{bx:.1}\" y=\"{body_top:.1}\" width=\"{bw:.1}\" height=\"{body_h:.1}\" {style}/>\
                 <ellipse cx=\"{cx:.1}\" cy=\"{body_top:.1}\" rx=\"{r:.1}\" ry=\"{ell_ry:.1}\" {style}/>\
                 <ellipse cx=\"{cx:.1}\" cy=\"{body_bot:.1}\" rx=\"{r:.1}\" ry=\"{ell_ry:.1}\" {style}/>",
            )
        }
        "cloud" => {
            // Cloud: rounded bumpy shape using cubic bezier
            let s = r * 0.7;
            format!(
                "<path d=\"M {x1:.1} {y_mid:.1} \
                 Q {x1:.1} {y_top:.1} {cx:.1} {y_top:.1} \
                 Q {x2:.1} {y_top:.1} {x2:.1} {y_mid:.1} \
                 Q {x2:.1} {y_bot:.1} {cx:.1} {y_bot:.1} \
                 Q {x1:.1} {y_bot:.1} {x1:.1} {y_mid:.1} Z\" {style}/>",
                x1 = cx - s,
                x2 = cx + s,
                y_mid = cy,
                y_top = cy - s * 0.8,
                y_bot = cy + s * 0.6,
            )
        }
        name if name.contains("cloud") => {
            let s = r * 0.7;
            format!(
                "<path d=\"M {x1:.1} {y_mid:.1} \
                 Q {x1:.1} {y_top:.1} {cx:.1} {y_top:.1} \
                 Q {x2:.1} {y_top:.1} {x2:.1} {y_mid:.1} \
                 Q {x2:.1} {y_bot:.1} {cx:.1} {y_bot:.1} \
                 Q {x1:.1} {y_bot:.1} {x1:.1} {y_mid:.1} Z\" {style}/>",
                x1 = cx - s,
                x2 = cx + s,
                y_mid = cy,
                y_top = cy - s * 0.8,
                y_bot = cy + s * 0.6,
            )
        }
        name if name.contains("lambda") => {
            let fs = w * 0.72;
            format!(
                "<text x=\"{cx:.1}\" y=\"{cy:.1}\" text-anchor=\"middle\" dominant-baseline=\"central\" fill=\"{fill}\" font-size=\"{fs:.0}\" font-family=\"serif\">λ</text>"
            )
        }
        _ => {
            // Generic registered Iconify/custom icon: draw a neutral component
            // glyph instead of a question mark, so unknown icons are still a
            // usable visual node rather than looking broken.
            let s = r * 0.9;
            let x = cx - s;
            let y = cy - s;
            let inner = s * 0.35;
            format!(
                "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w2:.1}\" height=\"{w2:.1}\" rx=\"4\" {style}/>\
                 <line x1=\"{x1:.1}\" y1=\"{cy:.1}\" x2=\"{x2:.1}\" y2=\"{cy:.1}\" {style}/>\
                 <line x1=\"{cx:.1}\" y1=\"{y1:.1}\" x2=\"{cx:.1}\" y2=\"{y2:.1}\" {style}/>",
                w2 = s * 2.0,
                x1 = cx - inner,
                x2 = cx + inner,
                y1 = cy - inner,
                y2 = cy + inner,
            )
        }
    }
}

/// Emits the edges, each in its element wrapper.
fn push_architecture_edges(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    color_ids: &HashMap<String, usize>,
) {
    let meta = &layout.elements;
    let default_marker_idx = color_ids.get(&theme.line_color).copied().unwrap_or(0);
    svg.push_str("<g class=\"architecture-edges\">");
    for (index, edge) in layout.edges.iter().enumerate() {
        if edge.points.len() < 2 {
            continue;
        }
        tags.open(
            svg,
            &ElementTag {
                source: Some(meta.ids.node(&edge.from)),
                target: Some(meta.ids.node(&edge.to)),
                index: Some(index),
                ..ElementTag::new(ElementKind::Edge, meta.ids.edge(index))
            },
        );
        let stroke = edge
            .override_style
            .stroke
            .as_ref()
            .unwrap_or(&theme.line_color);
        let stroke_width = edge.override_style.stroke_width.unwrap_or(3.0);
        let marker_idx = color_ids.get(stroke).copied().unwrap_or(default_marker_idx);
        let dash_attr = edge
            .override_style
            .dasharray
            .as_ref()
            .map(|dash| format!(" stroke-dasharray=\"{}\"", dash))
            .unwrap_or_default();
        let marker_start = if edge.arrow_start {
            format!(" marker-start=\"url(#arrow-start-{marker_idx})\"")
        } else {
            String::new()
        };
        let marker_end = if edge.arrow_end {
            format!(" marker-end=\"url(#arrow-{marker_idx})\"")
        } else {
            String::new()
        };
        svg.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{}{}{} class=\"edge\" />",
            points_to_path(&edge.points),
            escape_xml(stroke),
            stroke_width,
            marker_start,
            marker_end,
            dash_attr,
        ));
        ElementWriter::close(svg);
    }
    svg.push_str("</g>");
}

pub(super) fn render_architecture(
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    color_ids: &HashMap<String, usize>,
) -> String {
    const ICON_FILL: &str = "#087ebf";
    const ICON_TEXT_FILL: &str = "#ffffff";
    const GROUP_ICON_SIZE: f32 = 30.0;
    const GROUP_ICON_OFFSET: f32 = 1.0;
    const GROUP_STROKE: &str = "hsl(240, 60%, 86.2745098039%)";

    fn sanitize_group_suffix(label: &str) -> String {
        let mut out = String::with_capacity(label.len());
        for ch in label.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
            } else if ch == '_' || ch == '-' {
                out.push(ch);
            } else {
                out.push('-');
            }
        }
        let trimmed = out.trim_matches('-');
        if trimmed.is_empty() {
            "group".to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn first_line(text: &str) -> &str {
        text.lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or(text)
    }

    let mut svg = String::new();
    let mut tags = ElementWriter::default();
    let meta = &layout.elements;

    push_architecture_edges(&mut svg, &mut tags, layout, theme, color_ids);

    svg.push_str("<g class=\"architecture-services\">");
    for node in layout.nodes.values() {
        if node.hidden {
            continue;
        }
        tags.open(
            &mut svg,
            &ElementTag {
                parent: meta.node_parent(&node.id),
                ..ElementTag::new(ElementKind::Node, meta.ids.node(&node.id))
            },
        );
        let is_junction = node.icon.as_deref() == Some("junction")
            || (node.shape == crate::ir::NodeShape::Circle
                && node.label.lines.iter().all(|line| line.trim().is_empty()));
        let icon_fill = node.style.fill.as_deref().unwrap_or(ICON_FILL);
        let label_text = node
            .label
            .lines
            .iter()
            .find(|line| !line.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| node.id.clone());
        let label_y = node.height + theme.font_size + 8.0;
        svg.push_str(&format!(
            "<g id=\"service-{}\" class=\"architecture-service\" transform=\"translate({:.3},{:.3})\">",
            escape_xml(&node.id),
            node.x,
            node.y
        ));
        if is_junction {
            svg.push_str(&format!(
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"{}\" stroke=\"none\" />",
                node.width / 2.0,
                node.height / 2.0,
                node.width.min(node.height) / 2.0,
                escape_xml(icon_fill)
            ));
            svg.push_str("</g>");
            ElementWriter::close(&mut svg);
            continue;
        }
        svg.push_str(&format!(
            "<rect width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"none\" />",
            node.width,
            node.height,
            escape_xml(icon_fill)
        ));
        svg.push_str(&architecture_icon_svg(
            node.icon.as_deref(),
            node.width,
            node.height,
            ICON_TEXT_FILL,
        ));
        svg.push_str(&format!(
            "<text x=\"{:.3}\" y=\"{:.3}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">{}</text>",
            node.width / 2.0,
            label_y,
            normalize_font_family(&theme.font_family),
            theme.font_size,
            escape_xml(&theme.primary_text_color),
            service_label_svg(node, &label_text, theme, config)
        ));
        svg.push_str("</g>");
        ElementWriter::close(&mut svg);
    }
    svg.push_str("</g>");

    svg.push_str("<g class=\"architecture-groups\">");
    for subgraph in &layout.subgraphs {
        tags.open(
            &mut svg,
            &ElementTag {
                parent: meta.cluster_parent(subgraph.index),
                ..ElementTag::new(ElementKind::Cluster, meta.ids.cluster(subgraph.index))
            },
        );
        let stroke = subgraph.style.stroke.as_deref().unwrap_or(GROUP_STROKE);
        let stroke_width = subgraph.style.stroke_width.unwrap_or(2.0);
        let dash_attr = subgraph
            .style
            .stroke_dasharray
            .as_ref()
            .map(|dash| format!(" stroke-dasharray=\"{}\"", dash))
            .unwrap_or_default();
        let group_id = sanitize_group_suffix(&subgraph.label);
        svg.push_str(&format!(
            "<rect id=\"group-{}\" x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{} />",
            escape_xml(&group_id),
            subgraph.x,
            subgraph.y,
            subgraph.width,
            subgraph.height,
            escape_xml(stroke),
            stroke_width,
            dash_attr,
        ));
        let icon_x = subgraph.x + GROUP_ICON_OFFSET;
        let icon_y = subgraph.y + GROUP_ICON_OFFSET;
        svg.push_str(&format!(
            "<g transform=\"translate({:.3},{:.3})\">",
            icon_x, icon_y
        ));
        svg.push_str(&format!(
            "<rect width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"none\" />",
            GROUP_ICON_SIZE, GROUP_ICON_SIZE, ICON_FILL
        ));
        svg.push_str(&architecture_icon_svg(
            subgraph.icon.as_deref(),
            GROUP_ICON_SIZE,
            GROUP_ICON_SIZE,
            ICON_TEXT_FILL,
        ));
        svg.push_str("</g>");
        let label_x = subgraph.x + GROUP_ICON_SIZE + 4.0;
        let label_y = subgraph.y + GROUP_ICON_SIZE * 0.7;
        svg.push_str(&format!(
            "<text x=\"{:.3}\" y=\"{:.3}\" text-anchor=\"start\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">{}</text>",
            label_x,
            label_y,
            normalize_font_family(&theme.font_family),
            theme.font_size,
            escape_xml(&theme.primary_text_color),
            text_content_svg(first_line(&subgraph.label), &theme.font_family, TextAt { x: label_x, anchor: "start", font_size: theme.font_size, weight: NORMAL_WEIGHT })
        ));
        ElementWriter::close(&mut svg);
    }
    svg.push_str("</g>");

    svg
}

/// The content of a service's label `<text>`: an ASCII label's first
/// non-empty line (`first`), as always; every line of any other label, one
/// line height apart (layout wrapped it to fit its grid cell).
fn service_label_svg(
    node: &crate::layout::NodeLayout,
    first: &str,
    theme: &Theme,
    config: &LayoutConfig,
) -> String {
    let at = TextAt {
        x: node.width / 2.0,
        anchor: "middle",
        font_size: theme.font_size,
        weight: NORMAL_WEIGHT,
    };
    let lines = &node.label.lines;
    if lines.iter().all(|line| line.is_ascii()) {
        return text_content_svg(first, &theme.font_family, at);
    }
    let pitch = theme.font_size * config.label_line_height;
    lines
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            let dy = if idx == 0 { 0.0 } else { pitch };
            let content = text_content_svg(line, &theme.font_family, at);
            format!("<tspan x=\"{:.3}\" dy=\"{dy:.2}\">{content}</tspan>", at.x)
        })
        .collect()
}
