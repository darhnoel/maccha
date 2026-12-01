use super::element::{ElementKind, ElementWriter, Tagger, with_class};
use super::text::text_block_svg_with_font_size;
use super::util::{TextAt, escape_xml, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::element_ids::{ElementIds, ItemGroup};
use crate::layout::PieData;
use crate::text::measure::NORMAL_WEIGHT;
use crate::text::metrics;
use crate::theme::Theme;

pub(super) fn render_pie(
    pie: &PieData,
    theme: &Theme,
    config: &LayoutConfig,
    ids: &ElementIds,
) -> String {
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);
    let (cx, cy) = pie.center;
    let radius = pie.radius;
    if radius <= 0.0 {
        return svg;
    }

    let mut total: f32 = pie.legend.iter().map(|s| s.value.max(0.0)).sum();
    if total <= 0.0 {
        total = pie.slices.iter().map(|s| s.value.max(0.0)).sum();
    }

    push_pie_slices(&mut svg, &mut tags, pie, theme, (cx, cy), radius);

    if theme.pie_outer_stroke_width > 0.0 {
        let outer_radius = radius + theme.pie_outer_stroke_width / 2.0;
        svg.push_str(&format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.3}\" class=\"pieOuterCircle\"/>",
            cx,
            cy,
            outer_radius,
            escape_xml(&theme.pie_outer_stroke_color),
            theme.pie_outer_stroke_width
        ));
    }

    // Add labels on slices (percent inside, category outside)
    let mut labels = collect_pie_labels(pie, theme, config, total, cx, cy, radius);
    spread_outside_labels(&mut labels, theme, cy, radius);
    push_pie_labels(&mut svg, &mut tags, labels, theme, cx, radius);

    push_pie_legend(&mut svg, &mut tags, pie, theme, config);

    if let Some(title) = &pie.title {
        let text = text_block_svg_with_font_size(
            title.x,
            title.y,
            &title.text,
            theme,
            config,
            theme.pie_title_text_size,
            "middle",
            Some(theme.pie_title_text_color.as_str()),
            true,
        );
        let text = with_class(&text, &["text"], "pieTitleText");
        tags.wrap(&mut svg, ElementKind::Label, "title", None, &text);
    }

    svg
}

/// Emits one wedge (or a full circle) per visible slice.
fn push_pie_slices(
    svg: &mut String,
    tags: &mut Tagger,
    pie: &PieData,
    theme: &Theme,
    (cx, cy): (f32, f32),
    radius: f32,
) {
    let slice_stroke = theme.background.as_str();
    let slice_stroke_width = theme.pie_stroke_width.max(1.2);

    for slice in &pie.slices {
        let span = (slice.end_angle - slice.start_angle).abs();
        if span <= 0.0001 {
            continue;
        }
        let id = tags.ids.item(ItemGroup::PieSlice, slice.source);
        tags.open(svg, ElementKind::Node, id, None);
        if span >= std::f32::consts::PI * 2.0 - 0.001 {
            svg.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.3}\" opacity=\"{:.3}\" class=\"pieCircle\"/>",
                cx,
                cy,
                radius,
                escape_xml(&slice.color),
                escape_xml(slice_stroke),
                slice_stroke_width,
                theme.pie_opacity
            ));
            ElementWriter::close(svg);
            continue;
        }
        let path = pie_slice_path(cx, cy, radius, slice.start_angle, slice.end_angle);
        svg.push_str(&format!(
            "<path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.3}\" opacity=\"{:.3}\" class=\"pieCircle\"/>",
            escape_xml(&path),
            escape_xml(&slice.color),
            escape_xml(slice_stroke),
            slice_stroke_width,
            theme.pie_opacity
        ));
        ElementWriter::close(svg);
    }
}

#[derive(Clone)]
struct PieLabel {
    /// Index of the label's slice in `Graph::pie_slices`.
    source: usize,
    text: String,
    font_size: f32,
    outside: bool,
    side: i32,
    x: f32,
    y: f32,
    edge_x: f32,
    edge_y: f32,
    line_color: String,
}

/// Builds the percent (inside) or category (outside) label for each slice.
fn collect_pie_labels(
    pie: &PieData,
    theme: &Theme,
    config: &LayoutConfig,
    total: f32,
    cx: f32,
    cy: f32,
    radius: f32,
) -> Vec<PieLabel> {
    let pie_cfg = &config.pie;
    let mut labels: Vec<PieLabel> = Vec::new();
    let suppress_outside_labels = pie.legend.len() >= 4;
    for slice in &pie.slices {
        let span = (slice.end_angle - slice.start_angle).abs();
        if span <= 0.0001 || total <= 0.0 {
            continue;
        }
        let percent = slice.value / total * 100.0;
        if percent < pie_cfg.min_percent {
            continue;
        }
        let percent_text = format!("{:.0}%", percent);
        let mid_angle = (slice.start_angle + slice.end_angle) / 2.0;
        let font_size = theme.pie_section_text_size;
        let arc_len = radius * span;
        let percent_width =
            metrics::measure_text_width(&percent_text, font_size, theme.font_family.as_str())
                .unwrap_or(
                    crate::text::segment::label_len(&percent_text) as f32 * font_size * 0.55,
                );
        let outside = !suppress_outside_labels
            && crate::layout::pie_label_is_outside(arc_len, percent_width, span);
        let label_text = if outside {
            slice.label.lines.join(" ")
        } else {
            percent_text.clone()
        };
        let edge_x = cx + radius * mid_angle.cos();
        let edge_y = cy + radius * mid_angle.sin();
        let bump = crate::layout::pie_outside_label_bump(font_size, radius);
        let (label_x, label_y) = if outside {
            (
                cx + (radius + bump) * mid_angle.cos(),
                cy + (radius + bump) * mid_angle.sin(),
            )
        } else {
            let label_radius = radius * pie_cfg.text_position;
            (
                cx + label_radius * mid_angle.cos(),
                cy + label_radius * mid_angle.sin(),
            )
        };
        labels.push(PieLabel {
            source: slice.source,
            text: label_text,
            font_size,
            outside,
            side: if mid_angle.cos() >= 0.0 { 1 } else { -1 },
            x: label_x,
            y: label_y,
            edge_x,
            edge_y,
            line_color: slice.color.clone(),
        });
    }
    labels
}

/// Spaces the outside labels on each side so they neither overlap nor leave the pie's band.
fn spread_outside_labels(labels: &mut [PieLabel], theme: &Theme, cy: f32, radius: f32) {
    let min_y = cy - radius * 1.1;
    let max_y = cy + radius * 1.1;
    let min_gap = theme.pie_section_text_size * 1.2;

    let mut left: Vec<usize> = Vec::new();
    let mut right: Vec<usize> = Vec::new();
    for (idx, label) in labels.iter().enumerate() {
        if label.outside {
            if label.side >= 0 {
                right.push(idx);
            } else {
                left.push(idx);
            }
        }
    }

    let distribute = |indices: &mut Vec<usize>, labels: &mut [PieLabel]| {
        indices.sort_by(|&a, &b| {
            labels[a]
                .y
                .partial_cmp(&labels[b].y)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut prev = min_y - min_gap;
        for &idx in indices.iter() {
            let y = labels[idx].y.max(prev + min_gap);
            labels[idx].y = y;
            prev = y;
        }
        if let Some(&last_idx) = indices.last() {
            let overflow = labels[last_idx].y - max_y;
            if overflow > 0.0 {
                for &idx in indices.iter() {
                    labels[idx].y -= overflow;
                }
            }
        }
        if let Some(&first_idx) = indices.first() {
            let underflow = min_y - labels[first_idx].y;
            if underflow > 0.0 {
                for &idx in indices.iter() {
                    labels[idx].y += underflow;
                }
            }
        }
    };

    distribute(&mut left, labels);
    distribute(&mut right, labels);
}

/// Emits each label's text, plus its leader line and backing rect when outside.
fn push_pie_labels(
    svg: &mut String,
    tags: &mut Tagger,
    labels: Vec<PieLabel>,
    theme: &Theme,
    cx: f32,
    radius: f32,
) {
    for label in labels {
        // The slice's second part: its label, drawn after every slice.
        let id = tags.ids.item(ItemGroup::PieSlice, label.source);
        tags.open(svg, ElementKind::Node, id, None);
        let mut anchor = "middle";
        let mut label_x = label.x;
        if label.outside {
            let bump = crate::layout::pie_outside_label_bump(label.font_size, radius);
            if label.side >= 0 {
                label_x = cx + radius + bump;
                anchor = "start";
            } else {
                label_x = cx - radius - bump;
                anchor = "end";
            }
            let elbow_x = if label.side >= 0 {
                label_x - 6.0
            } else {
                label_x + 6.0
            };
            svg.push_str(&format!(
                "<path d=\"M {sx:.2},{sy:.2} L {mx:.2},{ly:.2} L {lx:.2},{ly:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"/>",
                escape_xml(&label.line_color),
                sx = label.edge_x,
                sy = label.edge_y,
                mx = elbow_x,
                lx = label_x,
                ly = label.y
            ));
            let label_width = metrics::measure_text_width(
                label.text.as_str(),
                label.font_size,
                theme.font_family.as_str(),
            )
            .unwrap_or(
                crate::text::segment::label_len(&label.text) as f32 * label.font_size * 0.55,
            );
            let pad_x = crate::layout::pie_outside_label_pad_x(label.font_size);
            let pad_y = (label.font_size * 0.25).max(2.5);
            let rect_w = label_width + pad_x * 2.0;
            let rect_h = label.font_size + pad_y * 2.0;
            let rect_x = if label.side >= 0 {
                label_x - pad_x
            } else {
                label_x - rect_w + pad_x
            };
            let rect_y = label.y - rect_h / 2.0;
            let bg = if theme.edge_label_background == "none" {
                theme.background.as_str()
            } else {
                theme.edge_label_background.as_str()
            };
            svg.push_str(&format!(
                "<rect x=\"{rect_x:.2}\" y=\"{rect_y:.2}\" width=\"{rect_w:.2}\" height=\"{rect_h:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" stroke=\"none\"/>",
                escape_xml(bg)
            ));
        }
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"{}\" dominant-baseline=\"middle\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\" class=\"slice\">{}</text>",
            label_x,
            label.y,
            anchor,
            normalize_font_family(&theme.font_family),
            label.font_size,
            escape_xml(&theme.pie_section_text_color),
            text_content_svg(&label.text, &theme.font_family, TextAt { x: label_x, anchor, font_size: label.font_size, weight: NORMAL_WEIGHT })
        ));
        ElementWriter::close(svg);
    }
}

/// Emits the legend swatches and their text.
fn push_pie_legend(
    svg: &mut String,
    tags: &mut Tagger,
    pie: &PieData,
    theme: &Theme,
    config: &LayoutConfig,
) {
    let pie_cfg = &config.pie;
    // Legend entries are in source order, one per slice.
    for (index, item) in pie.legend.iter().enumerate() {
        let id = ElementIds::legend(tags.ids.item(ItemGroup::PieSlice, index));
        tags.open(svg, ElementKind::Label, &id, Some("legend"));
        let rect_x = item.x;
        let rect_y = item.y;
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.3}\"/>",
            rect_x,
            rect_y,
            item.marker_size,
            item.marker_size,
            escape_xml(&item.color),
            escape_xml(&item.color),
            theme.pie_stroke_width
        ));
        let label_x = rect_x + item.marker_size + pie_cfg.legend_spacing;
        let label_y = rect_y + item.marker_size / 2.0;
        svg.push_str(&text_block_svg_with_font_size(
            label_x,
            label_y,
            &item.label,
            theme,
            config,
            theme.pie_legend_text_size,
            "start",
            Some(theme.pie_legend_text_color.as_str()),
            true,
        ));
        ElementWriter::close(svg);
    }
}

fn pie_slice_path(cx: f32, cy: f32, radius: f32, start_angle: f32, end_angle: f32) -> String {
    let sx = cx + radius * start_angle.cos();
    let sy = cy + radius * start_angle.sin();
    let ex = cx + radius * end_angle.cos();
    let ey = cy + radius * end_angle.sin();
    let large_arc = if (end_angle - start_angle).abs() > std::f32::consts::PI {
        1
    } else {
        0
    };
    let sweep = 1;
    format!(
        "M {cx:.2} {cy:.2} L {sx:.2} {sy:.2} A {radius:.2} {radius:.2} 0 {large_arc} {sweep} {ex:.2} {ey:.2} Z"
    )
}
