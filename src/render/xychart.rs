use super::text::text_block_svg;
use super::util::{TextAt, escape_xml, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::text::measure::NORMAL_WEIGHT;
use crate::theme::Theme;

pub(super) fn render_xychart(
    layout: &crate::layout::XYChartLayout,
    theme: &Theme,
    config: &LayoutConfig,
) -> String {
    let mut svg = String::new();

    // Background
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        layout.width, layout.height, theme.background
    ));

    // Title
    if let Some(ref title) = layout.title {
        svg.push_str(&text_block_svg(
            layout.width / 2.0,
            layout.title_y,
            title,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        ));
    }

    // Plot area border
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"/>",
        layout.plot_x, layout.plot_y, layout.plot_width, layout.plot_height, theme.line_color
    ));

    // Y-axis ticks and labels
    for (label, y) in &layout.y_axis_ticks {
        // Tick line
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"2,2\"/>",
            layout.plot_x, y, layout.plot_x + layout.plot_width, y, "#ccc"
        ));
        // Label
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" font-family=\"{}\" font-size=\"{:.1}\" fill=\"{}\">{}</text>",
            layout.plot_x - 5.0, y + theme.font_size / 3.0,
            normalize_font_family(&theme.font_family), theme.font_size * 0.8,
            theme.primary_text_color, text_content_svg(label, &theme.font_family, TextAt { x: layout.plot_x - 5.0, anchor: "end", font_size: theme.font_size * 0.8, weight: NORMAL_WEIGHT })
        ));
    }

    // X-axis categories
    for (label, x) in &layout.x_axis_categories {
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{:.1}\" fill=\"{}\">{}</text>",
            x, layout.plot_y + layout.plot_height + 20.0,
            normalize_font_family(&theme.font_family), theme.font_size * 0.9,
            theme.primary_text_color, text_content_svg(label, &theme.font_family, TextAt { x: *x, anchor: "middle", font_size: theme.font_size * 0.9, weight: NORMAL_WEIGHT })
        ));
    }

    // Y-axis label
    if let Some(ref y_label) = layout.y_axis_label {
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{:.1}\" fill=\"{}\" transform=\"rotate(-90, {:.2}, {:.2})\">{}</text>",
            layout.y_axis_label_x, layout.plot_y + layout.plot_height / 2.0,
            normalize_font_family(&theme.font_family), theme.font_size,
            theme.primary_text_color,
            layout.y_axis_label_x, layout.plot_y + layout.plot_height / 2.0,
            text_content_svg(&y_label.lines.join(" "), &theme.font_family, TextAt { x: layout.y_axis_label_x, anchor: "middle", font_size: theme.font_size, weight: NORMAL_WEIGHT })
        ));
    }

    // X-axis label
    if let Some(ref x_label) = layout.x_axis_label {
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{:.1}\" fill=\"{}\">{}</text>",
            layout.plot_x + layout.plot_width / 2.0, layout.x_axis_label_y,
            normalize_font_family(&theme.font_family), theme.font_size,
            theme.primary_text_color,
            text_content_svg(&x_label.lines.join(" "), &theme.font_family, TextAt { x: layout.plot_x + layout.plot_width / 2.0, anchor: "middle", font_size: theme.font_size, weight: NORMAL_WEIGHT })
        ));
    }

    // Clip series marks to the plot area so out-of-range values do not
    // escape the chart (matches upstream mermaid behavior).
    svg.push_str(&format!(
        "<defs><clipPath id=\"xychart-plot-clip\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\"/></clipPath></defs>",
        layout.plot_x, layout.plot_y, layout.plot_width, layout.plot_height
    ));
    svg.push_str("<g clip-path=\"url(#xychart-plot-clip)\">");

    // Bars
    for bar in &layout.bars {
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"none\"/>",
            bar.x, bar.y, bar.width, bar.height, escape_xml(&bar.color)
        ));
    }

    // Lines
    for line in &layout.lines {
        if line.points.len() >= 2 {
            let path: String = line
                .points
                .iter()
                .enumerate()
                .map(|(i, (x, y))| {
                    if i == 0 {
                        format!("M {:.2},{:.2}", x, y)
                    } else {
                        format!(" L {:.2},{:.2}", x, y)
                    }
                })
                .collect();
            svg.push_str(&format!(
                "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                path, escape_xml(&line.color)
            ));
        }
        // Draw vertex points even for single-point series.
        for (x, y) in &line.points {
            svg.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"4\" fill=\"{}\" stroke=\"white\" stroke-width=\"1\"/>",
                x, y, escape_xml(&line.color)
            ));
        }
    }

    svg.push_str("</g>");

    svg
}
