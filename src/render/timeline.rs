use super::element::{ElementKind, ElementWriter, Tagger};
use super::text::{
    text_block_svg, text_block_svg_with_font_size, text_block_svg_with_font_size_weight,
};
use crate::config::LayoutConfig;
use crate::element_ids::{ElementIds, ItemGroup};
use crate::theme::Theme;

pub(super) fn render_timeline(
    layout: &crate::layout::TimelineLayout,
    theme: &Theme,
    config: &LayoutConfig,
    ids: &ElementIds,
) -> String {
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);

    // Background
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        layout.width, layout.height, theme.background
    ));

    // Title
    if let Some(ref title) = layout.title {
        let text = text_block_svg(
            layout.width / 2.0,
            layout.title_y,
            title,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        );
        tags.wrap(&mut svg, ElementKind::Label, "title", None, &text);
    }

    for (index, section) in layout.sections.iter().enumerate() {
        let id = tags.ids.cluster(index);
        tags.open(&mut svg, ElementKind::Cluster, id, None);
        svg.push_str(&text_block_svg_with_font_size_weight(
            section.x + section.width / 2.0,
            section.y + section.height / 2.0,
            &section.label,
            theme,
            config,
            theme.font_size,
            "middle",
            Some(theme.primary_text_color.as_str()),
            Some("bold"),
            false,
        ));
        ElementWriter::close(&mut svg);
    }

    // Main timeline line
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"3\"/>",
        layout.line_start_x,
        layout.line_start_y,
        layout.line_end_x,
        layout.line_end_y,
        theme.primary_border_color
    ));

    // Colors for events
    let colors = [
        "#ECECFF", "#FFE6CC", "#D5E8D4", "#F8CECC", "#FFF2CC", "#E1D5E7",
    ];

    // Events
    // Every event text of every period, counted in source order.
    let mut event_index = 0;
    for (i, event) in layout.events.iter().enumerate() {
        // The period: its marker, connector, card and time.
        let id = tags.ids.item(ItemGroup::TimelinePeriod, i);
        tags.open(&mut svg, ElementKind::Node, id, Some("taskWrapper"));
        let color = colors[i % colors.len()];
        let vertical = layout.direction == crate::ir::Direction::TopDown;
        let center_x = event.x + event.width / 2.0;
        let circle_x = if vertical {
            layout.line_start_x
        } else {
            center_x
        };
        let text_x = if vertical { event.x + 8.0 } else { center_x };
        let text_anchor = if vertical { "start" } else { "middle" };

        // Circle on timeline
        svg.push_str(&format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>",
            circle_x, event.circle_y, theme.primary_color, theme.primary_border_color
        ));

        if vertical {
            svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"2\" stroke-dasharray=\"4,2\"/>",
                circle_x + 8.0,
                event.circle_y,
                event.x,
                event.circle_y,
                theme.primary_border_color
            ));
        } else {
            svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"2\" stroke-dasharray=\"4,2\"/>",
                circle_x,
                event.circle_y + 8.0,
                circle_x,
                event.y,
                theme.primary_border_color
            ));
        }

        // Event box
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"5\" ry=\"5\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            event.x, event.y, event.width, event.height, color, theme.primary_border_color
        ));

        // Time label (bold, at top of box)
        svg.push_str(&text_block_svg_with_font_size_weight(
            text_x,
            event.y + 20.0,
            &event.time,
            theme,
            config,
            theme.font_size,
            text_anchor,
            Some(theme.primary_text_color.as_str()),
            Some("bold"),
            true,
        ));
        ElementWriter::close(&mut svg);

        // Event descriptions
        let time_extra = event.time.lines.len().saturating_sub(1) as f32
            * theme.font_size
            * config.label_line_height;
        let mut text_y = event.y + 40.0 + time_extra;
        let event_font_size = theme.font_size * 0.9;
        let event_line_height = event_font_size * config.label_line_height;
        for evt in &event.events {
            let id = tags.ids.item(ItemGroup::TimelineEvent, event_index);
            event_index += 1;
            tags.open(&mut svg, ElementKind::Node, id, Some("eventWrapper"));
            svg.push_str(&text_block_svg_with_font_size(
                text_x,
                text_y,
                evt,
                theme,
                config,
                event_font_size,
                text_anchor,
                Some(theme.primary_text_color.as_str()),
                true,
            ));
            ElementWriter::close(&mut svg);
            text_y += evt.lines.len() as f32 * event_line_height;
        }
    }

    svg
}

#[cfg(test)]
mod tests {
    use crate::config::LayoutConfig;
    use crate::layout::{DiagramData, compute_layout};
    use crate::render::render_svg;
    use crate::theme::Theme;

    #[test]
    fn timeline_sections_render_and_reserve_measured_space() {
        let parsed = crate::parser::parse_mermaid(
            "timeline\n  title History\n  2020 : Start\n  section A very long measured heading\n    2021 : Continue\n",
        )
        .unwrap();
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let layout = compute_layout(&parsed.graph, &theme, &config);
        let DiagramData::Timeline(timeline) = &layout.diagram else {
            panic!("expected timeline");
        };
        let section = &timeline.sections[0];

        assert!(section.width >= section.label.width);
        assert!(timeline.line_start_y > section.y + section.height);
        assert!(layout.width >= section.x + section.width);
        let svg = render_svg(&layout, &theme, &config);
        for line in &section.label.lines {
            assert!(svg.contains(line), "missing rendered section line: {line}");
        }
    }
}
