use super::element::{ElementKind, ElementWriter, Tagger, with_class};
use super::text::{text_block_svg, text_block_svg_with_font_size, text_line_svg_with_font_size};
use super::util::{TextAt, escape_xml, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::element_ids::{ElementIds, ItemGroup};
use crate::text::measure::NORMAL_WEIGHT;
use crate::text::metrics;
use crate::theme::{Theme, parse_color_to_hsl};

pub(super) fn render_gantt(
    layout: &crate::layout::GanttLayout,
    theme: &Theme,
    config: &LayoutConfig,
    ids: &ElementIds,
) -> String {
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);
    let chart_left = layout.chart_x;
    let chart_right = layout.chart_x + layout.chart_width;
    let full_width = chart_right + layout.label_x;
    let bar_height = crate::layout::gantt_bar_height(layout.row_height, theme.font_size);

    // Title
    if let Some(ref title) = layout.title {
        let text = text_block_svg(
            layout.chart_x + layout.chart_width / 2.0,
            layout.title_y,
            title,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        );
        let text = with_class(&text, &["text"], "titleText");
        tags.wrap(&mut svg, ElementKind::Label, "title", None, &text);
    }

    push_gantt_grid(&mut svg, layout, theme, chart_left, chart_right);

    // Draw sections
    let task_font = theme.font_size * 0.85;
    push_gantt_sections(&mut svg, &mut tags, layout, theme, config);

    push_gantt_row_lines(&mut svg, layout, full_width);

    // Draw tasks as bars
    for (index, task) in layout.tasks.iter().enumerate() {
        let row_center = task.y + layout.row_height / 2.0;
        let id = tags.ids.item(ItemGroup::GanttTask, index);
        tags.open(&mut svg, ElementKind::Node, id, None);
        // The bar (or milestone) and the label drawn inside it.
        let mut shape = String::new();
        let label_rendered_inside =
            push_gantt_task_shape(&mut shape, task, theme, row_center, bar_height, task_font);
        let shape = with_class(&shape, &["rect", "polygon"], "task");
        svg.push_str(&with_class(&shape, &["text"], "taskText"));
        // Task label
        if !label_rendered_inside {
            push_gantt_task_label(
                &mut svg, task, layout, theme, config, row_center, bar_height, task_font,
            );
        }
        ElementWriter::close(&mut svg);
    }

    svg
}

/// Emits the tick grid lines and labels, the axis line and the chart's left edge.
fn push_gantt_grid(
    svg: &mut String,
    layout: &crate::layout::GanttLayout,
    theme: &Theme,
    chart_left: f32,
    chart_right: f32,
) {
    // Grid/ticks
    let axis_y = layout.chart_y + layout.chart_height + layout.row_height * 0.85;
    let tick_font = theme.font_size * 0.8;
    for tick in &layout.ticks {
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#E2E8F0\" stroke-width=\"1\"/>",
            tick.x, layout.chart_y, tick.x, layout.chart_y + layout.chart_height
        ));
        if !tick.label.trim().is_empty() {
            svg.push_str(&text_line_svg_with_font_size(
                tick.x,
                axis_y,
                tick.label.as_str(),
                theme,
                tick_font,
                theme.text_color.as_str(),
                "middle",
            ));
        }
    }
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>",
        chart_left,
        layout.chart_y + layout.chart_height,
        chart_right,
        layout.chart_y + layout.chart_height,
        theme.line_color
    ));
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#E2E8F0\" stroke-width=\"1\"/>",
        chart_left,
        layout.chart_y,
        chart_left,
        layout.chart_y + layout.chart_height
    ));
}

/// Emits each section's background bands, colour tab and label.
fn push_gantt_sections(
    svg: &mut String,
    tags: &mut Tagger,
    layout: &crate::layout::GanttLayout,
    theme: &Theme,
    config: &LayoutConfig,
) {
    let section_font = theme.font_size * 0.9;
    for section in &layout.sections {
        let label_band_width = layout.chart_x;
        // A section the source does not name has no wrapper.
        let id = section.source.map(|index| tags.ids.cluster(index));
        if let Some(id) = id.filter(|id| !id.is_empty()) {
            tags.open(svg, ElementKind::Cluster, id, None);
        }
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"0.22\" stroke=\"none\" class=\"section\"/>",
            0.0,
            section.y,
            label_band_width,
            section.height,
            section.band_color
        ));
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"0.12\" stroke=\"none\" class=\"section\"/>",
            layout.chart_x,
            section.y,
            layout.chart_width,
            section.height,
            section.band_color
        ));
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"0.9\" stroke=\"none\"/>",
            0.0,
            section.y,
            (theme.font_size * 0.3).max(3.0),
            section.height,
            section.color
        ));
        let label_y = (section.y + layout.row_height * 0.55)
            .min(section.y + section.height - layout.row_height * 0.45);
        let title = text_block_svg_with_font_size(
            layout.section_label_x,
            label_y,
            &section.label,
            theme,
            config,
            section_font,
            "start",
            Some(theme.primary_text_color.as_str()),
            false,
        );
        svg.push_str(&with_class(&title, &["text"], "sectionTitle"));
        if id.is_some_and(|id| !id.is_empty()) {
            ElementWriter::close(svg);
        }
    }
}

/// Emits the horizontal separators between rows, merging lines closer than half a pixel.
fn push_gantt_row_lines(svg: &mut String, layout: &crate::layout::GanttLayout, full_width: f32) {
    let mut row_lines: Vec<f32> = Vec::new();
    row_lines.push(layout.chart_y);
    for section in &layout.sections {
        row_lines.push(section.y);
        row_lines.push(section.y + section.height);
    }
    for task in &layout.tasks {
        row_lines.push(task.y);
    }
    row_lines.push(layout.chart_y + layout.chart_height);
    row_lines.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    row_lines.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    for y in row_lines {
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#E2E8F0\" stroke-width=\"1\"/>",
            0.0, y, full_width, y
        ));
    }
}

/// The in-bar label colour that contrasts with the bar fill.
fn gantt_label_color(theme: &Theme, fill: &str) -> String {
    if let Some((_, _, l)) = parse_color_to_hsl(fill) {
        if l < 55.0 {
            "#FFFFFF".to_string()
        } else {
            "#0F172A".to_string()
        }
    } else {
        theme.primary_text_color.clone()
    }
}

/// Emits a task's milestone diamond or bar, plus its label when that fits inside the bar.
/// Returns whether the label was drawn inside.
fn push_gantt_task_shape(
    svg: &mut String,
    task: &crate::layout::GanttTaskLayout,
    theme: &Theme,
    row_center: f32,
    bar_height: f32,
    task_font: f32,
) -> bool {
    let bar_y = row_center - bar_height / 2.0;
    let mut label_rendered_inside = false;
    if matches!(task.status, Some(crate::ir::GanttStatus::Milestone)) {
        let size = bar_height * 0.6;
        let cx = task.x;
        let cy = row_center;
        let points = format!(
            "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
            cx,
            cy - size,
            cx + size,
            cy,
            cx,
            cy + size,
            cx - size,
            cy
        );
        svg.push_str(&format!(
            "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            points, task.color, theme.primary_border_color
        ));
    } else {
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            task.x,
            bar_y,
            task.width,
            bar_height,
            task.color,
            theme.primary_border_color
        ));
        let label_text = task
            .label
            .lines
            .iter()
            .find(|line| !line.trim().is_empty())
            .map(|s| s.as_str())
            .unwrap_or("");
        // A non-ASCII label goes in its bar only when it is one line:
        // the bar draws one line, and every line must be drawn.
        let one_line =
            task.label.lines.iter().all(|line| line.is_ascii()) || task.label.lines.len() == 1;
        if !label_text.is_empty() && one_line {
            let font_size = task_font * 0.95;
            let text_width =
                metrics::measure_text_width(label_text, font_size, theme.font_family.as_str())
                    .unwrap_or(
                        crate::text::segment::label_len(label_text) as f32 * font_size * 0.55,
                    );
            let pad = (font_size * 0.6).max(6.0);
            if task.width >= text_width + pad * 2.0 && bar_height >= font_size * 1.1 {
                let text_x = task.x + task.width / 2.0;
                let text_y = row_center;
                svg.push_str(&format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>",
                    text_x,
                    text_y,
                    normalize_font_family(&theme.font_family),
                    font_size,
                    escape_xml(&gantt_label_color(theme, &task.color)),
                    text_content_svg(label_text, &theme.font_family, TextAt { x: text_x, anchor: "middle", font_size, weight: NORMAL_WEIGHT })
                ));
                label_rendered_inside = true;
            }
        }
    }
    label_rendered_inside
}

/// Emits a task's label beside its bar or in the label column.
fn push_gantt_task_label(
    svg: &mut String,
    task: &crate::layout::GanttTaskLayout,
    layout: &crate::layout::GanttLayout,
    theme: &Theme,
    config: &LayoutConfig,
    row_center: f32,
    bar_height: f32,
    task_font: f32,
) {
    // In compact mode, place next to the element to avoid
    // overlapping labels when multiple tasks share a row.
    let (label_x, anchor) = if layout.compact {
        let gap = theme.font_size * 0.4;
        if matches!(task.status, Some(crate::ir::GanttStatus::Milestone)) {
            let size = bar_height * 0.6;
            (task.x + size + gap, "start")
        } else {
            (task.x + task.width + gap, "start")
        }
    } else {
        let (left, right) = crate::layout::gantt_task_extent(task, bar_height);
        crate::layout::gantt_outside_label(
            left,
            right,
            task.label.width,
            layout.chart_x,
            layout.chart_x + layout.chart_width,
            crate::layout::gantt_label_gap(theme.font_size),
        )
    };
    svg.push_str(&text_block_svg_with_font_size(
        label_x,
        row_center,
        &task.label,
        theme,
        config,
        task_font,
        anchor,
        Some(theme.primary_text_color.as_str()),
        false,
    ));
}

#[cfg(test)]
mod tests {
    const SOURCE: &str = "gantt\n  dateFormat YYYY-MM-DD\n  section Build\n  A rather long task label :a1, 2026-01-01, 1d\n  Base task that runs long :a2, 2026-01-01, 20d\n  Late long task label here :a3, 2026-01-19, 2d\n";

    /// `(x, width)` of every task bar, in order.
    fn bars(svg: &str) -> Vec<(f32, f32)> {
        let re = regex::Regex::new(
            r#"<rect x="([0-9.]+)" y="[0-9.]+" width="([0-9.]+)" height="[0-9.]+" rx="3""#,
        )
        .unwrap();
        re.captures_iter(svg)
            .map(|c| (c[1].parse().unwrap(), c[2].parse().unwrap()))
            .collect()
    }

    /// `(x, text-anchor)` of the text that starts with `label`.
    fn label_at(svg: &str, label: &str) -> (f32, String) {
        let re = regex::Regex::new(&format!(
            r#"<text x="([0-9.]+)" y="[0-9.]+" text-anchor="(start|end|middle)"[^>]*>(?:<tspan[^>]*>)?{}"#,
            regex::escape(label)
        ))
        .unwrap();
        let c = re
            .captures(svg)
            .unwrap_or_else(|| panic!("{label} not drawn"));
        (c[1].parse().unwrap(), c[2].to_string())
    }

    #[test]
    fn a_label_too_long_for_its_bar_sits_just_right_of_it() {
        // Audit row 17: it was drawn in a column at the far left.
        let svg = crate::render(SOURCE).unwrap();
        let (bar_x, bar_w) = bars(&svg)[0];
        let (x, anchor) = label_at(&svg, "A rather long");
        assert_eq!(anchor, "start");
        assert!(
            x >= bar_x + bar_w && x - (bar_x + bar_w) <= 10.0,
            "label at {x}, bar ends at {}",
            bar_x + bar_w
        );
    }

    #[test]
    fn near_the_end_of_the_chart_the_label_sits_just_left_of_its_bar() {
        let svg = crate::render(SOURCE).unwrap();
        let (bar_x, _) = bars(&svg)[2];
        let (x, anchor) = label_at(&svg, "Late long");
        assert_eq!(anchor, "end");
        assert!(
            x <= bar_x && bar_x - x <= 10.0,
            "label at {x}, bar starts at {bar_x}"
        );
    }

    #[test]
    fn a_label_that_fits_stays_inside_its_bar() {
        let svg = crate::render(SOURCE).unwrap();
        let (bar_x, bar_w) = bars(&svg)[1];
        let (x, anchor) = label_at(&svg, "Base task");
        assert_eq!(anchor, "middle");
        assert!((x - (bar_x + bar_w / 2.0)).abs() < 0.01);
    }

    #[test]
    fn the_chart_starts_right_after_the_section_names() {
        // No column of task labels between the section names and the bars.
        let layout = crate::layout::compute_layout(
            &crate::parser::parse_mermaid(SOURCE).unwrap().graph,
            &crate::Theme::modern(),
            &crate::LayoutConfig::default(),
        );
        let crate::layout::DiagramData::Gantt(g) = layout.diagram else {
            panic!("not a Gantt layout");
        };
        assert!(
            g.chart_x <= g.section_label_x + g.section_label_width + 40.0,
            "chart at {}",
            g.chart_x
        );
        let svg = crate::render(SOURCE).unwrap();
        let width: f32 = regex::Regex::new(r#"<svg[^>]* width="([0-9.]+)""#)
            .unwrap()
            .captures(&svg)
            .unwrap()[1]
            .parse()
            .unwrap();
        let (bar_x, bar_w) = bars(&svg)[0];
        let (x, _) = label_at(&svg, "A rather long");
        assert!(x > bar_x + bar_w && x < width);
    }
}
