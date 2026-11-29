use super::util::{TextAt, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::layout::{CLASS_TITLE_WEIGHT, TextBlock};
use crate::text::measure::{NORMAL_WEIGHT, css_font_weight};
use crate::theme::Theme;

pub(super) fn text_block_svg(
    x: f32,
    y: f32,
    label: &TextBlock,
    theme: &Theme,
    config: &LayoutConfig,
    _edge: bool,
    override_color: Option<&str>,
) -> String {
    text_block_svg_with_font_size(
        x,
        y,
        label,
        theme,
        config,
        theme.font_size,
        "middle",
        override_color,
        false,
    )
}

pub(super) fn text_block_svg_anchor(
    x: f32,
    y: f32,
    label: &TextBlock,
    theme: &Theme,
    config: &LayoutConfig,
    anchor: &str,
    override_color: Option<&str>,
) -> String {
    text_block_svg_with_font_size(
        x,
        y,
        label,
        theme,
        config,
        theme.font_size,
        anchor,
        override_color,
        false,
    )
}

pub(super) fn text_block_svg_with_font_size(
    x: f32,
    y: f32,
    label: &TextBlock,
    theme: &Theme,
    config: &LayoutConfig,
    font_size: f32,
    anchor: &str,
    override_color: Option<&str>,
    baseline: bool,
) -> String {
    let total_height = label.lines.len() as f32 * font_size * config.label_line_height;
    let start_y = if baseline {
        y
    } else {
        y - total_height / 2.0 + font_size
    };
    let mut text = String::new();
    let default_fill = theme.primary_text_color.as_str();
    let fill = override_color.unwrap_or(default_fill);

    let font_family = normalize_font_family(&theme.font_family);
    text.push_str(&format!(
        "<text x=\"{x:.2}\" y=\"{start_y:.2}\" text-anchor=\"{anchor}\" font-family=\"{font_family}\" font-size=\"{}\" fill=\"{}\">",
        font_size,
        fill
    ));

    let line_height = font_size * config.label_line_height;
    for (idx, line) in label.lines.iter().enumerate() {
        let dy = if idx == 0 { 0.0 } else { line_height };
        let rendered = if is_divider_line(line) {
            String::new()
        } else {
            text_content_svg(
                line,
                &font_family,
                TextAt {
                    x,
                    anchor,
                    font_size,
                    weight: NORMAL_WEIGHT,
                },
            )
        };
        text.push_str(&format!(
            "<tspan x=\"{x:.2}\" dy=\"{dy:.2}\">{}</tspan>",
            rendered
        ));
    }

    text.push_str("</text>");
    text
}

pub(super) fn text_block_svg_with_font_size_weight(
    x: f32,
    y: f32,
    label: &TextBlock,
    theme: &Theme,
    config: &LayoutConfig,
    font_size: f32,
    anchor: &str,
    override_color: Option<&str>,
    font_weight: Option<&str>,
    baseline: bool,
) -> String {
    let total_height = label.lines.len() as f32 * font_size * config.label_line_height;
    let start_y = if baseline {
        y
    } else {
        y - total_height / 2.0 + font_size
    };
    let mut text = String::new();
    let default_fill = theme.primary_text_color.as_str();
    let fill = override_color.unwrap_or(default_fill);
    let weight_attr = font_weight
        .filter(|w| !w.trim().is_empty())
        .map(|w| format!(" font-weight=\"{}\"", w))
        .unwrap_or_default();

    let font_family = normalize_font_family(&theme.font_family);
    text.push_str(&format!(
        "<text x=\"{x:.2}\" y=\"{start_y:.2}\" text-anchor=\"{anchor}\" font-family=\"{font_family}\" font-size=\"{}\" fill=\"{}\"{weight_attr}>",
        font_size,
        fill
    ));

    let line_height = font_size * config.label_line_height;
    for (idx, line) in label.lines.iter().enumerate() {
        let dy = if idx == 0 { 0.0 } else { line_height };
        let rendered = if is_divider_line(line) {
            String::new()
        } else {
            text_content_svg(
                line,
                &font_family,
                TextAt {
                    x,
                    anchor,
                    font_size,
                    weight: font_weight.map_or(NORMAL_WEIGHT, css_font_weight),
                },
            )
        };
        text.push_str(&format!(
            "<tspan x=\"{x:.2}\" dy=\"{dy:.2}\">{}</tspan>",
            rendered
        ));
    }

    text.push_str("</text>");
    text
}

pub(super) fn text_line_svg_with_font_size(
    x: f32,
    y: f32,
    text: &str,
    theme: &Theme,
    font_size: f32,
    fill: &str,
    anchor: &str,
) -> String {
    let font_family = normalize_font_family(&theme.font_family);
    format!(
        "<text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"{anchor}\" font-family=\"{font_family}\" font-size=\"{}\" fill=\"{}\">{}</text>",
        font_size,
        fill,
        text_content_svg(
            text,
            &font_family,
            TextAt {
                x,
                anchor,
                font_size,
                weight: NORMAL_WEIGHT
            }
        )
    )
}

pub(super) fn text_line_svg(
    x: f32,
    y: f32,
    text: &str,
    theme: &Theme,
    fill: &str,
    anchor: &str,
) -> String {
    let font_family = normalize_font_family(&theme.font_family);
    format!(
        "<text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"{anchor}\" font-family=\"{font_family}\" font-size=\"{}\" fill=\"{}\">{}</text>",
        theme.font_size,
        fill,
        text_content_svg(
            text,
            &font_family,
            TextAt {
                x,
                anchor,
                font_size: theme.font_size,
                weight: NORMAL_WEIGHT
            }
        )
    )
}

pub(super) fn text_block_svg_class(
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
    override_color: Option<&str>,
) -> String {
    let line_height = theme.font_size * config.class_label_line_height();
    let total_height = node.label.lines.len() as f32 * line_height;
    let start_y = node.y + node.height / 2.0 - total_height / 2.0 + theme.font_size;
    let center_x = node.x + node.width / 2.0;
    let left_x = node.x + config.node_padding_x.max(10.0);
    let fill = override_color.unwrap_or(theme.primary_text_color.as_str());

    let Some(divider_idx) = node
        .label
        .lines
        .iter()
        .position(|line| is_divider_line(line))
    else {
        let lines: Vec<(usize, &str)> = node
            .label
            .lines
            .iter()
            .enumerate()
            .map(|(idx, line)| (idx, line.as_str()))
            .collect();
        return text_lines_svg(
            &lines,
            center_x,
            start_y,
            line_height,
            "middle",
            theme,
            fill,
            None,
        );
    };

    let mut title_lines: Vec<(usize, &str)> = Vec::new();
    for (idx, line) in node.label.lines.iter().enumerate().take(divider_idx) {
        if !line.trim().is_empty() {
            title_lines.push((idx, line.as_str()));
        }
    }
    let mut member_lines: Vec<(usize, &str)> = Vec::new();
    for (idx, line) in node.label.lines.iter().enumerate().skip(divider_idx + 1) {
        if !line.trim().is_empty() && !is_divider_line(line) {
            member_lines.push((idx, line.as_str()));
        }
    }

    let mut svg = String::new();
    if !title_lines.is_empty() {
        let bold_idx = title_lines.len().checked_sub(1);
        svg.push_str(&text_lines_svg(
            &title_lines,
            center_x,
            start_y,
            line_height,
            "middle",
            theme,
            fill,
            bold_idx,
        ));
    }
    if !member_lines.is_empty() {
        svg.push_str(&text_lines_svg(
            &member_lines,
            left_x,
            start_y,
            line_height,
            "start",
            theme,
            fill,
            None,
        ));
    }
    svg
}

pub(super) fn text_lines_svg(
    lines: &[(usize, &str)],
    x: f32,
    start_y: f32,
    line_height: f32,
    anchor: &str,
    theme: &Theme,
    fill: &str,
    bold_line: Option<usize>,
) -> String {
    let Some((first_idx, _)) = lines.first() else {
        return String::new();
    };
    let first_y = start_y + *first_idx as f32 * line_height;
    let mut text = String::new();
    let font_family = normalize_font_family(&theme.font_family);
    text.push_str(&format!(
        "<text x=\"{x:.2}\" y=\"{first_y:.2}\" text-anchor=\"{anchor}\" font-family=\"{font_family}\" font-size=\"{}\" fill=\"{}\">",
        theme.font_size,
        fill
    ));

    let mut prev_idx = *first_idx;
    for (pos, (idx, line)) in lines.iter().enumerate() {
        let dy = if pos == 0 {
            0.0
        } else {
            (*idx - prev_idx) as f32 * line_height
        };
        let weight = if bold_line == Some(pos) {
            format!(" font-weight=\"{CLASS_TITLE_WEIGHT}\"")
        } else {
            String::new()
        };
        text.push_str(&format!(
            "<tspan x=\"{x:.2}\" dy=\"{dy:.2}\"{weight}>{}</tspan>",
            text_content_svg(
                line,
                &font_family,
                TextAt {
                    x,
                    anchor,
                    font_size: theme.font_size,
                    weight: if bold_line == Some(pos) {
                        CLASS_TITLE_WEIGHT
                    } else {
                        NORMAL_WEIGHT
                    }
                }
            )
        ));
        prev_idx = *idx;
    }
    text.push_str("</text>");
    text
}

pub(super) fn is_divider_line(line: &str) -> bool {
    line.trim() == "---"
}

pub(super) fn divider_lines_svg(
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    line_height: f32,
) -> String {
    if !node.label.lines.iter().any(|line| is_divider_line(line)) {
        return String::new();
    }

    let total_height = node.label.lines.len() as f32 * line_height;
    let start_y = node.y + node.height / 2.0 - total_height / 2.0 + theme.font_size;
    let stroke = node
        .style
        .stroke
        .as_ref()
        .unwrap_or(&theme.primary_border_color);
    let x1 = node.x + 6.0;
    let x2 = node.x + node.width - 6.0;

    let mut svg = String::new();
    for (idx, line) in node.label.lines.iter().enumerate() {
        if !is_divider_line(line) {
            continue;
        }
        let baseline_y = start_y + idx as f32 * line_height;
        let y = baseline_y - theme.font_size * 0.35;
        svg.push_str(&format!(
            "<line x1=\"{x1:.2}\" y1=\"{y:.2}\" x2=\"{x2:.2}\" y2=\"{y:.2}\" stroke=\"{stroke}\" stroke-width=\"1.0\"/>",
        ));
    }

    svg
}
