use super::element::{ElementKind, ElementWriter, Tagger};
use super::text::{text_block_svg, text_block_svg_anchor};
use crate::config::LayoutConfig;
use crate::element_ids::{ElementIds, ItemGroup};
use crate::theme::Theme;

pub(super) fn render_quadrant(
    layout: &crate::layout::QuadrantLayout,
    theme: &Theme,
    config: &LayoutConfig,
    ids: &ElementIds,
) -> String {
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);
    let grid_x = layout.grid_x;
    let grid_y = layout.grid_y;
    let w = layout.grid_width;
    let h = layout.grid_height;
    let half_w = w / 2.0;
    let half_h = h / 2.0;

    // Quadrant background colors
    let q_colors = ["#ECECFF", "#f1f1ff", "#f6f6ff", "#fbfbff"];

    // Draw 4 quadrant backgrounds
    // Q1 top-right, Q2 top-left, Q3 bottom-left, Q4 bottom-right
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        grid_x + half_w,
        grid_y,
        half_w,
        half_h,
        q_colors[0]
    ));
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        grid_x, grid_y, half_w, half_h, q_colors[1]
    ));
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        grid_x,
        grid_y + half_h,
        half_w,
        half_h,
        q_colors[2]
    ));
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        grid_x + half_w,
        grid_y + half_h,
        half_w,
        half_h,
        q_colors[3]
    ));

    // Draw border
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"#c7c7f1\" stroke-width=\"2\"/>",
        grid_x, grid_y, w, h
    ));
    // Center lines
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#c7c7f1\" stroke-width=\"1\"/>",
        grid_x + half_w, grid_y, grid_x + half_w, grid_y + h
    ));
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#c7c7f1\" stroke-width=\"1\"/>",
        grid_x, grid_y + half_h, grid_x + w, grid_y + half_h
    ));

    // Title
    if let Some(ref title) = layout.title {
        let text = text_block_svg(
            grid_x + half_w,
            layout.title_y,
            title,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        );
        tags.wrap(&mut svg, ElementKind::Label, "title", Some("title"), &text);
    }

    // Quadrant labels
    let label_positions = [
        (grid_x + half_w + half_w / 2.0, grid_y + 15.0), // Q1 top-right
        (grid_x + half_w / 2.0, grid_y + 15.0),          // Q2 top-left
        (grid_x + half_w / 2.0, grid_y + half_h + 15.0), // Q3 bottom-left
        (grid_x + half_w + half_w / 2.0, grid_y + half_h + 15.0), // Q4 bottom-right
    ];
    for (i, label_opt) in layout.quadrant_labels.iter().enumerate() {
        if let Some(label) = label_opt {
            let (lx, ly) = label_positions[i];
            svg.push_str(&text_block_svg(
                lx,
                ly,
                label,
                theme,
                config,
                false,
                Some("#131300"),
            ));
        }
    }

    // Axis labels
    if let Some(ref x_left) = layout.x_axis_left {
        svg.push_str(&text_block_svg(
            grid_x + half_w / 2.0,
            grid_y + h + 20.0,
            x_left,
            theme,
            config,
            false,
            Some("#131300"),
        ));
    }
    if let Some(ref x_right) = layout.x_axis_right {
        svg.push_str(&text_block_svg(
            grid_x + half_w + half_w / 2.0,
            grid_y + h + 20.0,
            x_right,
            theme,
            config,
            false,
            Some("#131300"),
        ));
    }
    if let Some(ref y_bottom) = layout.y_axis_bottom {
        let axis_x = grid_x - theme.font_size * 2.2;
        let axis_y = grid_y + half_h + half_h / 2.0;
        svg.push_str(&text_block_svg_anchor(
            axis_x,
            axis_y,
            y_bottom,
            theme,
            config,
            "end",
            Some("#131300"),
        ));
    }
    if let Some(ref y_top) = layout.y_axis_top {
        let axis_x = grid_x - theme.font_size * 2.2;
        let axis_y = grid_y + half_h / 2.0;
        svg.push_str(&text_block_svg_anchor(
            axis_x,
            axis_y,
            y_top,
            theme,
            config,
            "end",
            Some("#131300"),
        ));
    }

    // Data points
    for (index, point) in layout.points.iter().enumerate() {
        let id = tags.ids.item(ItemGroup::QuadrantPoint, index);
        tags.open(&mut svg, ElementKind::Node, id, Some("data-point"));
        svg.push_str(&format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"5\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            point.x, point.y, point.color, point.color
        ));
        let (label_x, label_y) = crate::layout::point_label_centre(layout, point);
        svg.push_str(&text_block_svg(
            label_x,
            label_y,
            &point.label,
            theme,
            config,
            false,
            Some("#131300"),
        ));
        ElementWriter::close(&mut svg);
    }

    svg
}

#[cfg(test)]
mod tests {
    use crate::config::LayoutConfig;
    use crate::layout::compute_layout;
    use crate::render::render_svg;
    use crate::theme::Theme;

    #[test]
    fn quadrant_vertical_axis_labels_render_all_measured_lines() {
        let parsed = crate::parser::parse_mermaid(
            "quadrantChart\n  y-axis Bottom<br/>Second --> Top<br/>Fourth\n  quadrant-1 One\n  quadrant-2 Two\n  quadrant-3 Three\n  quadrant-4 Four\n",
        )
        .unwrap();
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let layout = compute_layout(&parsed.graph, &theme, &config);
        let svg = render_svg(&layout, &theme, &config);

        assert!(svg.contains("Bottom"));
        assert!(svg.contains("Second"));
        assert!(svg.contains("Top"));
        assert!(svg.contains("Fourth"));
    }
}
