use super::util::{TextAt, escape_xml, text_content_svg};
use crate::config::LayoutConfig;
use crate::layout::SankeyLayout;
use crate::text::measure::NORMAL_WEIGHT;
use crate::theme::Theme;

fn format_sankey_value(value: f32) -> String {
    let rounded_2 = (value * 100.0).round() / 100.0;
    if (rounded_2 - rounded_2.round()).abs() < 0.001 {
        return format!("{rounded_2:.0}");
    }
    let rounded_1 = (value * 10.0).round() / 10.0;
    if (rounded_1 - rounded_2).abs() < 0.001 {
        format!("{rounded_1:.1}")
    } else {
        format!("{rounded_2:.2}")
    }
}

pub(super) fn render_sankey(
    layout: &SankeyLayout,
    theme: &Theme,
    _config: &LayoutConfig,
) -> String {
    let mut svg = String::new();
    let max_rank = layout.nodes.iter().map(|node| node.rank).max().unwrap_or(0);
    let label_font_size = 14.0f32;

    svg.push_str("<g class=\"nodes\">");
    for (idx, node) in layout.nodes.iter().enumerate() {
        let node_id = idx + 1;
        svg.push_str(&format!(
            "<g class=\"node\" id=\"node-{node_id}\" transform=\"translate({:.3},{:.3})\" x=\"{:.3}\" y=\"{:.3}\">",
            node.x, node.y, node.x, node.y
        ));
        svg.push_str(&format!(
            "<rect height=\"{}\" width=\"{}\" fill=\"{}\"/>",
            node.height,
            layout.node_width,
            escape_xml(&node.color)
        ));
        svg.push_str("</g>");
    }
    svg.push_str("</g>");

    let mut label_y: Vec<f32> = layout
        .nodes
        .iter()
        .map(|node| node.y + node.height / 2.0)
        .collect();
    let label_line_height = label_font_size * 1.2;
    let label_half_heights: Vec<f32> = layout
        .nodes
        .iter()
        .map(|node| {
            let text_lines = node
                .label
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
                .max(1) as f32;
            // Node labels always render one additional value line below the title.
            (text_lines + 1.0) * label_line_height * 0.5
        })
        .collect();
    let mut rank_min_x = vec![f32::INFINITY; max_rank + 1];
    for node in &layout.nodes {
        let slot = &mut rank_min_x[node.rank];
        *slot = (*slot).min(node.x);
    }
    for x in &mut rank_min_x {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    let edge_margin = label_font_size * 0.3;
    let preferred_gap = label_font_size * 0.25;
    for rank in 0..=max_rank {
        let mut indices: Vec<usize> = layout
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(idx, node)| (node.rank == rank).then_some(idx))
            .collect();
        if indices.len() < 2 {
            continue;
        }
        indices.sort_by(|a, b| {
            label_y[*a]
                .partial_cmp(&label_y[*b])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let first_idx = indices[0];
        let last_idx = *indices.last().unwrap_or(&first_idx);
        let top = edge_margin + label_half_heights[first_idx];
        let bottom = (layout.height - edge_margin - label_half_heights[last_idx]).max(top);

        if indices.len() == 1 {
            label_y[first_idx] = label_y[first_idx].clamp(top, bottom);
            continue;
        }

        let mut half_pair_span = 0.0;
        for pair in indices.windows(2) {
            half_pair_span += label_half_heights[pair[0]] + label_half_heights[pair[1]];
        }
        let available_span = (bottom - top).max(0.0);
        let max_gap = (available_span - half_pair_span) / (indices.len() - 1) as f32;
        let gap = preferred_gap.min(max_gap.max(0.0));
        let required_span = half_pair_span + gap * (indices.len() - 1) as f32;
        let first_max = (bottom - required_span).max(top);

        label_y[first_idx] = label_y[first_idx].clamp(top, first_max);
        for pair in indices.windows(2) {
            let prev_idx = pair[0];
            let cur_idx = pair[1];
            let min_gap = label_half_heights[prev_idx] + label_half_heights[cur_idx] + gap;
            label_y[cur_idx] = label_y[prev_idx] + min_gap;
        }
    }

    svg.push_str(&format!(
        "<g class=\"node-labels\" font-size=\"{}\" fill=\"{}\">",
        label_font_size, theme.primary_text_color
    ));
    for (idx, node) in layout.nodes.iter().enumerate() {
        let align_left_of_node = node.rank > 0;
        let text_anchor = if align_left_of_node { "end" } else { "start" };
        let x = if align_left_of_node {
            let mut inward_offset = 6.0;
            if node.rank < max_rank {
                let prev_x = rank_min_x[node.rank.saturating_sub(1)];
                let rank_gap = (node.x - prev_x).max(0.0);
                inward_offset = (rank_gap * 0.2).clamp(6.0, label_font_size * 3.0);
            }
            node.x - inward_offset
        } else {
            node.x + layout.node_width + 6.0
        };
        let y = label_y[idx];
        // No font-family on the element: it draws with the default family,
        // which the PNG path sets from the theme list layout measured with.
        let label = text_content_svg(
            &node.label,
            &theme.font_family,
            TextAt {
                x,
                anchor: text_anchor,
                font_size: label_font_size,
                weight: NORMAL_WEIGHT,
            },
        );
        let value = format_sankey_value(node.total);
        let first_y = y - label_font_size * 0.4;
        svg.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{first_y:.2}\" dy=\"0em\" text-anchor=\"{text_anchor}\" font-size=\"{label_font_size:.1}\"><tspan x=\"{x:.2}\" dy=\"0em\">{label}</tspan><tspan x=\"{x:.2}\" dy=\"1.15em\">{value}</tspan></text>"
        ));
    }
    svg.push_str("</g>");

    svg.push_str("<g class=\"links\" fill=\"none\" stroke-opacity=\"0.5\">");
    for link in &layout.links {
        let mid_x = (link.start.0 + link.end.0) / 2.0;
        let gradient_id = escape_xml(&link.gradient_id);
        svg.push_str("<g class=\"link\" style=\"mix-blend-mode: multiply;\">");
        svg.push_str(&format!(
            "<linearGradient id=\"{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" x2=\"{}\">",
            gradient_id, link.start.0, link.end.0
        ));
        svg.push_str(&format!(
            "<stop offset=\"0%\" stop-color=\"{}\"/>",
            escape_xml(&link.color_start)
        ));
        svg.push_str(&format!(
            "<stop offset=\"100%\" stop-color=\"{}\"/>",
            escape_xml(&link.color_end)
        ));
        svg.push_str("</linearGradient>");
        svg.push_str(&format!(
            "<path d=\"M{:.3},{:.3}C{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}\" stroke=\"url(#{})\" stroke-width=\"{}\"/>",
            link.start.0,
            link.start.1,
            mid_x,
            link.start.1,
            mid_x,
            link.end.1,
            link.end.0,
            link.end.1,
            gradient_id,
            link.thickness
        ));
        svg.push_str("</g>");
    }
    svg.push_str("</g>");

    svg
}
