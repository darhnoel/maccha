use super::text::{is_divider_line, text_block_svg_anchor, text_lines_svg};
use super::util::{TextAt, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::layout::TextBlock;
use crate::text::measure::NORMAL_WEIGHT;
use crate::text::metrics;
use crate::theme::Theme;

pub(super) fn render_er_node_label(
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
) -> Option<String> {
    let divider_idx = node
        .label
        .lines
        .iter()
        .position(|line| is_divider_line(line))?;
    let line_height = theme.font_size * config.class_label_line_height();
    let total_height = node.label.lines.len() as f32 * line_height;
    let start_y = node.y + node.height / 2.0 - total_height / 2.0 + theme.font_size;
    let center_x = node.x + node.width / 2.0;
    let left_x = node.x + config.node_padding_x.max(10.0);
    let fill = node
        .style
        .text_color
        .as_deref()
        .unwrap_or(theme.primary_text_color.as_str());

    let mut title_lines: Vec<(usize, &str)> = Vec::new();
    for (idx, line) in node.label.lines.iter().enumerate().take(divider_idx) {
        if !line.trim().is_empty() {
            title_lines.push((idx, line.as_str()));
        }
    }
    let mut attr_lines: Vec<(usize, &str)> = Vec::new();
    for (idx, line) in node.label.lines.iter().enumerate().skip(divider_idx + 1) {
        if !line.trim().is_empty() && !is_divider_line(line) {
            attr_lines.push((idx, line.as_str()));
        }
    }

    let mut svg = String::new();
    if !title_lines.is_empty() {
        let divider_baseline = start_y + divider_idx as f32 * line_height;
        let header_bottom = divider_baseline - line_height * 0.3;
        let header_top = (start_y - line_height * 0.9).min(header_bottom);
        let header_height = (header_bottom - header_top).max(0.0);
        if header_height > 0.0 {
            svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" ry=\"6\" fill=\"{}\" fill-opacity=\"0.22\" stroke=\"none\"/>",
                node.x + 0.5,
                header_top,
                (node.width - 1.0).max(0.0),
                header_height,
                theme.cluster_background
            ));
        }
        svg.push_str(&text_lines_svg(
            &title_lines,
            center_x,
            start_y,
            line_height,
            "middle",
            theme,
            fill,
            Some(0),
        ));
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-opacity=\"0.35\"/>",
            node.x + 0.8,
            header_bottom,
            node.x + node.width - 0.8,
            header_bottom,
            theme.primary_border_color
        ));
    }

    if !attr_lines.is_empty() {
        let mut parsed: Vec<(usize, String, String)> = Vec::new();
        let mut max_type_width: f32 = 0.0;
        let mut use_columns = true;
        for (idx, line) in &attr_lines {
            let trimmed = line.trim();
            let mut parts = trimmed.split_whitespace();
            let Some(first) = parts.next() else {
                continue;
            };
            let rest = trimmed[first.len()..].trim();
            if rest.is_empty() {
                use_columns = false;
                break;
            }
            let width =
                metrics::measure_text_width(first, theme.font_size, theme.font_family.as_str())
                    .unwrap_or(
                        crate::text::segment::label_len(first) as f32 * theme.font_size * 0.6,
                    );
            max_type_width = max_type_width.max(width);
            parsed.push((*idx, first.to_string(), rest.to_string()));
        }

        let pad_x = config.node_padding_x.max(10.0);
        let content_width = (node.width - pad_x * 2.0).max(0.0);
        let gap = theme.font_size * 0.65;
        let name_x = left_x + max_type_width + gap;
        let body_top = start_y + (divider_idx as f32 + 0.15) * line_height;
        let body_bottom = node.y + node.height - line_height * 0.25;

        for (row_idx, (idx, _)) in attr_lines.iter().enumerate() {
            if row_idx % 2 == 0 {
                let row_top = start_y + *idx as f32 * line_height - line_height * 0.85;
                let row_height = line_height;
                svg.push_str(&format!(
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"0.12\" stroke=\"none\"/>",
                    node.x + 0.5,
                    row_top,
                    (node.width - 1.0).max(0.0),
                    row_height,
                    theme.secondary_color
                ));
            }
        }

        if use_columns && name_x < node.x + pad_x + content_width {
            let divider_x = name_x - gap * 0.5;
            svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-opacity=\"0.2\"/>",
                divider_x,
                body_top,
                divider_x,
                body_bottom,
                theme.primary_border_color
            ));
            for (idx, ty, name) in parsed {
                let y = start_y + idx as f32 * line_height;
                svg.push_str(&format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\" fill-opacity=\"0.75\">{}</text>",
                    left_x,
                    y,
                    normalize_font_family(&theme.font_family),
                    theme.font_size,
                    fill,
                    text_content_svg(&ty, &theme.font_family, TextAt { x: left_x, anchor: "start", font_size: theme.font_size, weight: NORMAL_WEIGHT })
                ));
                svg.push_str(&format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">{}</text>",
                    name_x,
                    y,
                    normalize_font_family(&theme.font_family),
                    theme.font_size,
                    fill,
                    text_content_svg(&name, &theme.font_family, TextAt { x: name_x, anchor: "start", font_size: theme.font_size, weight: NORMAL_WEIGHT })
                ));
            }
        } else {
            svg.push_str(&text_lines_svg(
                &attr_lines,
                left_x,
                start_y,
                line_height,
                "start",
                theme,
                fill,
                None,
            ));
        }
    }

    Some(svg)
}

#[derive(Debug, Clone)]
struct ErAttribute {
    name: String,
    data_type: String,
    keys: Vec<String>,
}

fn parse_er_attributes(lines: &[String]) -> (String, Vec<ErAttribute>) {
    let mut title = lines
        .first()
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let mut attrs = Vec::new();
    let mut in_body = false;
    for line in lines.iter().skip(1) {
        if is_divider_line(line) {
            in_body = true;
            continue;
        }
        if !in_body {
            if !line.trim().is_empty() {
                title = line.trim().to_string();
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut keys = Vec::new();
        let mut parts: Vec<String> = Vec::new();
        for token in trimmed.split_whitespace() {
            let cleaned = token
                .trim_matches(|ch: char| ch == ',' || ch == ';')
                .to_ascii_uppercase();
            if cleaned == "PK" || cleaned == "FK" || cleaned == "UK" {
                keys.push(cleaned);
                continue;
            }
            if cleaned.contains(',') {
                let mut handled = false;
                for piece in cleaned.split(',') {
                    if piece == "PK" || piece == "FK" || piece == "UK" {
                        keys.push(piece.to_string());
                        handled = true;
                    }
                }
                if handled {
                    continue;
                }
            }
            parts.push(token.to_string());
        }
        if parts.is_empty() {
            continue;
        }
        let (data_type, name) = if parts.len() >= 2 {
            (parts[0].clone(), parts[1..].join(" "))
        } else {
            (String::new(), parts[0].clone())
        };
        attrs.push(ErAttribute {
            name,
            data_type,
            keys,
        });
    }
    (title, attrs)
}

/// The CSS font weight of an attribute key badge (`PK`, `FK`, ...).
const BADGE_WEIGHT: u16 = 600;

fn er_badge_svg(
    x: f32,
    y: f32,
    text: &str,
    font_size: f32,
    fill: &str,
    text_color: &str,
    font_family: &str,
) -> (String, f32) {
    let font_family = normalize_font_family(font_family);
    let pad_x = (font_size * 0.45).max(4.0);
    let text_width =
        metrics::measure_text_width_weighted(text, font_size * 0.72, &font_family, BADGE_WEIGHT)
            .unwrap_or(font_size * 0.9);
    let width = text_width + pad_x * 2.0;
    let height = (font_size * 0.9).max(10.0);
    let rect_y = y - height / 2.0;
    let rx = (height / 2.0).max(4.0);
    let mut svg = String::new();
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\"/>",
        x, rect_y, width, height, rx, rx, fill
    ));
    svg.push_str(&format!(
        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{BADGE_WEIGHT}\" fill=\"{}\">{}</text>",
        x + width / 2.0,
        y + font_size * 0.26,
        font_family,
        font_size * 0.72,
        text_color,
        text_content_svg(text, &font_family, TextAt { x: x + width / 2.0, anchor: "middle", font_size: font_size * 0.72, weight: BADGE_WEIGHT })
    ));
    (svg, width)
}

pub(super) fn render_er_node(
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
) -> String {
    let (title, attrs) = parse_er_attributes(&node.label.lines);
    let font_size = theme.font_size;
    let line_height = font_size * config.label_line_height;
    let header_height = if attrs.is_empty() {
        node.height
    } else {
        (line_height + font_size * 0.6)
            .min(node.height * 0.5)
            .max(line_height + 6.0)
    };

    let grid_color = theme.cluster_border.as_str();

    let x = node.x;
    let y = node.y;
    let w = node.width;
    let h = node.height;

    let mut svg = String::new();
    push_er_node_frame(&mut svg, node, theme, config, &title, header_height);

    if attrs.is_empty() {
        return svg;
    }

    let columns = er_column_layout(&attrs, node, theme);

    push_er_grid_lines(&mut svg, node, grid_color, header_height, &columns);

    let mut row_height = line_height;
    let body_height = (h - header_height).max(line_height);
    if !attrs.is_empty() {
        let needed = attrs.len() as f32 * row_height;
        if needed > body_height {
            row_height = body_height / attrs.len() as f32;
        }
    }
    for (idx, attr) in attrs.iter().enumerate() {
        let row_top = y + header_height + idx as f32 * row_height;
        let row_center = row_top + row_height / 2.0;
        if idx > 0 {
            svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1.0\" stroke-opacity=\"0.35\"/>",
                x,
                row_top,
                x + w,
                row_top,
                grid_color
            ));
        }

        push_er_attribute_row(&mut svg, attr, node, theme, config, &columns, row_center);
    }

    svg
}

/// Draws the entity border, header band and centred title.
fn push_er_node_frame(
    svg: &mut String,
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
    title: &str,
    header_height: f32,
) {
    let border = node
        .style
        .stroke
        .as_ref()
        .unwrap_or(&theme.primary_border_color);
    let body_fill = node.style.fill.as_ref().unwrap_or(&theme.background);
    let header_fill = theme.cluster_background.as_str();
    let header_text_color = theme.primary_text_color.as_str();

    let x = node.x;
    let y = node.y;
    let w = node.width;
    let h = node.height;
    let radius = 6.0;

    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
        x,
        y,
        w,
        h,
        radius,
        radius,
        body_fill,
        border,
        node.style.stroke_width.unwrap_or(1.2)
    ));

    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\"/>",
        x,
        y,
        w,
        header_height,
        radius,
        radius,
        header_fill
    ));

    let header_label = TextBlock {
        lines: vec![title.to_string()],
        width: 0.0,
        height: 0.0,
    };
    let header_y = y + header_height / 2.0;
    svg.push_str(&text_block_svg_anchor(
        x + w / 2.0,
        header_y,
        &header_label,
        theme,
        config,
        "middle",
        Some(header_text_color),
    ));
}

/// Horizontal geometry of an entity body: padding and the optional type column.
struct ErColumns {
    pad_x: f32,
    col_x: f32,
    show_type_col: bool,
}

/// Measures the attributes and decides where the type column sits.
fn er_column_layout(
    attrs: &[ErAttribute],
    node: &crate::layout::NodeLayout,
    theme: &Theme,
) -> ErColumns {
    let font_size = theme.font_size;
    let x = node.x;
    let w = node.width;
    let pad_x = (font_size * 0.8).max(10.0);
    let mut max_type_width = 0.0f32;
    let mut max_name_width = 0.0f32;
    let mut max_badge_width = 0.0f32;
    for attr in attrs {
        if !attr.data_type.is_empty()
            && let Some(width) =
                metrics::measure_text_width(&attr.data_type, font_size, &theme.font_family)
        {
            max_type_width = max_type_width.max(width);
        }
        if let Some(width) = metrics::measure_text_width(&attr.name, font_size, &theme.font_family)
        {
            max_name_width = max_name_width.max(width);
        }
        if !attr.keys.is_empty() {
            let mut row_badge_width = 0.0f32;
            for key in attr.keys.iter().take(2) {
                let text_width = metrics::measure_text_width_weighted(
                    key,
                    font_size * 0.72,
                    &theme.font_family,
                    BADGE_WEIGHT,
                )
                .unwrap_or(font_size * 0.9);
                let badge_width = text_width + (font_size * 0.45).max(4.0) * 2.0;
                row_badge_width += badge_width + font_size * 0.4;
            }
            if row_badge_width > 0.0 {
                row_badge_width -= font_size * 0.4;
            }
            max_badge_width = max_badge_width.max(row_badge_width);
        }
    }

    let type_col_pad = font_size * 0.9;
    let available = (w - pad_x * 2.0).max(font_size * 4.0);
    let mut type_col_width = if max_type_width > 0.0 {
        (max_type_width + type_col_pad * 2.0).min(available * 0.45)
    } else {
        0.0
    };
    let min_name_width = (max_name_width + font_size * 0.6).min(available * 0.7);
    let min_type_width = if max_type_width > 0.0 {
        (font_size * 2.8).max(36.0)
    } else {
        0.0
    };
    if type_col_width < min_type_width {
        type_col_width = min_type_width;
    }
    let mut col_x = x + w - pad_x - type_col_width;
    let min_col_x = x + pad_x + max_badge_width + min_name_width;
    if col_x < min_col_x {
        col_x = min_col_x;
    }
    let show_type_col = type_col_width > 0.0 && col_x < x + w - pad_x - 8.0;

    ErColumns {
        pad_x,
        col_x,
        show_type_col,
    }
}

/// Draws the header underline and, when shown, the type column divider.
fn push_er_grid_lines(
    svg: &mut String,
    node: &crate::layout::NodeLayout,
    grid_color: &str,
    header_height: f32,
    columns: &ErColumns,
) {
    let x = node.x;
    let y = node.y;
    let w = node.width;
    let h = node.height;
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1.0\" stroke-opacity=\"0.6\"/>",
        x,
        y + header_height,
        x + w,
        y + header_height,
        grid_color
    ));

    if columns.show_type_col {
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1.0\" stroke-opacity=\"0.45\"/>",
            columns.col_x,
            y + header_height,
            columns.col_x,
            y + h,
            grid_color
        ));
    }
}

/// Draws the key badges, name and type of one attribute row.
fn push_er_attribute_row(
    svg: &mut String,
    attr: &ErAttribute,
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
    columns: &ErColumns,
    row_center: f32,
) {
    let font_size = theme.font_size;
    let x = node.x;
    let w = node.width;
    let pad_x = columns.pad_x;
    let show_type_col = columns.show_type_col;
    let name_text_color = theme.primary_text_color.as_str();
    let type_text_color = theme.line_color.as_str();

    let mut cursor_x = x + pad_x;
    for key in attr.keys.iter().take(2) {
        let fill = match key.as_str() {
            "PK" => "#1D4ED8",
            "FK" => "#0F766E",
            "UK" => "#7C3AED",
            _ => "#475569",
        };
        let (badge_svg, badge_width) = er_badge_svg(
            cursor_x,
            row_center,
            key,
            font_size,
            fill,
            "#FFFFFF",
            &theme.font_family,
        );
        svg.push_str(&badge_svg);
        cursor_x += badge_width + font_size * 0.4;
    }

    // Narrow entities may not have enough room for a dedicated type column.
    // Keep the type inline with the attribute name in that case instead of
    // silently dropping source content from the rendered SVG.
    let rendered_name = if show_type_col || attr.data_type.is_empty() {
        attr.name.clone()
    } else {
        format!("{} {}", attr.data_type, attr.name)
    };
    let name_label = TextBlock {
        lines: vec![rendered_name],
        width: 0.0,
        height: 0.0,
    };
    svg.push_str(&text_block_svg_anchor(
        cursor_x,
        row_center,
        &name_label,
        theme,
        config,
        "start",
        Some(name_text_color),
    ));

    if show_type_col && !attr.data_type.is_empty() {
        let type_label = TextBlock {
            lines: vec![attr.data_type.clone()],
            width: 0.0,
            height: 0.0,
        };
        svg.push_str(&text_block_svg_anchor(
            x + w - pad_x,
            row_center,
            &type_label,
            theme,
            config,
            "end",
            Some(type_text_color),
        ));
    }
}

#[cfg(test)]
mod tests {
    use crate::config::LayoutConfig;
    use crate::layout::compute_layout;
    use crate::render::render_svg;
    use crate::theme::Theme;

    #[test]
    fn er_renderer_preserves_attribute_types_and_keys() {
        let input = r#"erDiagram
            CUSTOMER {
                string id PK
                date created_at
            }
        "#;
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let parsed = crate::parser::parse_mermaid(input).expect("ER fixture parses");
        let layout = compute_layout(&parsed.graph, &theme, &config);
        let svg = render_svg(&layout, &theme, &config);

        assert!(
            svg.contains(">string<") || svg.contains(">string id<"),
            "ER attribute data types must remain visible when the type column is constrained"
        );
        assert!(svg.contains(">date<") || svg.contains(">date created_at<"));
        assert!(svg.contains(">PK<"), "ER key markers must remain visible");
    }
}
