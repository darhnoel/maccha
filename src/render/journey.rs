use super::element::{ElementKind, ElementWriter, Tagger, with_class};
use super::text::{text_block_svg, text_line_svg};
use crate::config::LayoutConfig;
use crate::element_ids::ElementIds;
use crate::layout::JourneyLayout;
use crate::theme::Theme;
use std::collections::HashMap;

pub(super) fn render_journey(
    layout: &JourneyLayout,
    theme: &Theme,
    config: &LayoutConfig,
    ids: &ElementIds,
) -> String {
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);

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

    let mut actor_colors: HashMap<String, String> = HashMap::new();
    // mermaid.js numbers an actor's circles by its place in the legend.
    let mut actor_numbers: HashMap<&str, usize> = HashMap::new();
    for (number, actor) in layout.actors.iter().enumerate() {
        actor_colors.insert(actor.name.clone(), actor.color.clone());
        actor_numbers.insert(actor.name.as_str(), number);
        let id = ElementIds::legend(&actor.name);
        tags.open(&mut svg, ElementKind::Label, &id, None);
        svg.push_str(&format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" class=\"actor-{number}\"/>",
            actor.x,
            actor.y,
            actor.radius,
            actor.color,
            theme.line_color
        ));
        let label_x = actor.x + actor.radius + layout.actor_gap;
        let name = text_line_svg(
            label_x,
            layout.actor_label_y,
            actor.name.as_str(),
            theme,
            theme.primary_text_color.as_str(),
            "start",
        );
        svg.push_str(&with_class(&name, &["text"], "legend"));
        ElementWriter::close(&mut svg);
    }

    for section in &layout.sections {
        let fill = section.color.as_str();
        // A section the source does not name has no wrapper.
        let id = section
            .source
            .map(|index| tags.ids.cluster(index))
            .filter(|id| !id.is_empty());
        if let Some(id) = id {
            tags.open(&mut svg, ElementKind::Cluster, id, None);
        }
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"8\" ry=\"8\" fill=\"{}\" fill-opacity=\"0.18\" stroke=\"{}\" stroke-width=\"1\" class=\"journey-section\"/>",
            section.x,
            section.y,
            section.width,
            section.height,
            fill,
            theme.cluster_border
        ));
        if !section.label.lines.is_empty()
            && !section.label.lines.iter().all(|l| l.trim().is_empty())
        {
            let label_x = section.x + section.width / 2.0;
            let label_y = section.y + section.height / 2.0;
            let title = text_block_svg(
                label_x,
                label_y,
                &section.label,
                theme,
                config,
                false,
                Some(theme.primary_text_color.as_str()),
            );
            svg.push_str(&with_class(&title, &["text"], "journey-section"));
        }
        if id.is_some() {
            ElementWriter::close(&mut svg);
        }
    }

    for task in &layout.tasks {
        let id = tags.ids.node(&task.id);
        tags.open(&mut svg, ElementKind::Node, id, None);
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"10\" ry=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\" class=\"task\"/>",
            task.x,
            task.y,
            task.width,
            task.height,
            theme.primary_color,
            theme.primary_border_color
        ));
        let label_x = task.x + task.width / 2.0;
        let label_y = task.y + task.height / 2.0;
        let label = text_block_svg(
            label_x,
            label_y,
            &task.label,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        );
        svg.push_str(&with_class(&label, &["text"], "task"));

        if let Some(score) = task.score {
            let score_x = task.x + layout.score_radius + theme.font_size * 0.2;
            svg.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
                score_x,
                task.score_y,
                layout.score_radius,
                task.score_color,
                theme.line_color
            ));
            let score_text = format!("{:.0}", score);
            svg.push_str(&text_line_svg(
                score_x,
                task.score_y + theme.font_size * 0.35,
                score_text.as_str(),
                theme,
                theme.primary_text_color.as_str(),
                "middle",
            ));
        }

        if let Some(actor_y) = task.actor_y {
            let count = task.actors.len();
            if count > 0 {
                let total_width = count as f32 * layout.actor_radius * 2.0
                    + (count.saturating_sub(1)) as f32 * layout.actor_gap;
                let start_x = task.x + task.width / 2.0 - total_width / 2.0;
                for (idx, actor) in task.actors.iter().enumerate() {
                    let color = actor_colors
                        .get(actor)
                        .map(|c| c.as_str())
                        .unwrap_or(theme.secondary_color.as_str());
                    let cx = start_x
                        + idx as f32 * (layout.actor_radius * 2.0 + layout.actor_gap)
                        + layout.actor_radius;
                    let class = actor_numbers
                        .get(actor.as_str())
                        .map(|number| format!(" class=\"actor-{number}\""))
                        .unwrap_or_default();
                    svg.push_str(&format!(
                        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"{class}/>",
                        cx,
                        actor_y,
                        layout.actor_radius,
                        color,
                        theme.line_color
                    ));
                }
            }
        }
        ElementWriter::close(&mut svg);
    }

    if let Some((x1, y, x2)) = layout.baseline {
        svg.push_str(&format!(
            "<line x1=\"{x1:.2}\" y1=\"{y:.2}\" x2=\"{x2:.2}\" y2=\"{y:.2}\" stroke=\"{}\" stroke-width=\"2\"/>",
            theme.line_color
        ));
        let arrow = 8.0;
        svg.push_str(&format!(
            "<polygon points=\"{x2:.2},{y:.2} {ax:.2},{ay1:.2} {ax:.2},{ay2:.2}\" fill=\"{}\"/>",
            theme.line_color,
            ax = x2 - arrow,
            ay1 = y - arrow * 0.6,
            ay2 = y + arrow * 0.6
        ));
    }

    svg
}
