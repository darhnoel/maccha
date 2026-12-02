use super::element::{ElementKind, ElementTag, ElementWriter, Tagger};
use super::util::{TextAt, escape_xml, text_content_svg};
use crate::config::LayoutConfig;
use crate::element_ids::ElementIds;
use crate::layout::SankeyLayout;
use crate::text::extent::{line_ink, line_vertical_extent};
use crate::text::measure::{NORMAL_WEIGHT, measure_line};
use crate::text::scope::current_font_set;
use crate::theme::Theme;

/// How far below a node label's baseline its value line is drawn, in em:
/// `1.15` for an ASCII label. A non-ASCII label's ink can reach much lower
/// (a Khmer subscript, about 0.55 em), so its value goes at least that ink
/// plus the value's own ink above the baseline and a 1px gap lower.
fn value_offset_em(label: &str, value: &str, font_size: f32, font_family: &str) -> f32 {
    const LATIN_EM: f32 = 1.15;
    let fonts = current_font_set();
    let Some(ink) = line_vertical_extent(&fonts, label, font_size, font_family, NORMAL_WEIGHT)
    else {
        return LATIN_EM;
    };
    let room = ink.below + line_ink(value, font_size, font_family, NORMAL_WEIGHT).above + 1.0;
    LATIN_EM.max((room / font_size * 100.0).ceil() / 100.0)
}

/// The node label font size, in px.
const LABEL_FONT_SIZE: f32 = 14.0;

/// Where to draw node `idx`'s label instead, anchored `start` right of its
/// node, when it is a non-ASCII label of a middle rank that, drawn `end` at
/// `end_x` (left of its node), would reach into the previous rank's column:
/// its node, and for rank 1 the rank-0 labels drawn right of their nodes
/// (they end at `rank0_label_right`). Only when the label then fits before
/// the next rank's nodes; `None` keeps the label where it was.
fn flipped_label_x(
    layout: &SankeyLayout,
    rank_min_x: &[f32],
    rank0_label_right: f32,
    idx: usize,
    end_x: f32,
    font_family: &str,
) -> Option<f32> {
    let node = &layout.nodes[idx];
    let max_rank = rank_min_x.len().saturating_sub(1);
    if node.label.is_ascii() || node.rank == 0 || node.rank >= max_rank {
        return None;
    }
    let width = measure_line(
        &current_font_set(),
        &node.label,
        LABEL_FONT_SIZE,
        font_family,
        NORMAL_WEIGHT,
        false,
    );
    let mut left_limit = rank_min_x[node.rank - 1] + layout.node_width + 6.0;
    if node.rank == 1 {
        left_limit = left_limit.max(rank0_label_right + 6.0);
    }
    let start = node.x + layout.node_width + 6.0;
    let fits_right = start + width + 6.0 <= rank_min_x[node.rank + 1];
    (end_x - width < left_limit && fits_right).then_some(start)
}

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
    ids: &ElementIds,
) -> String {
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);
    let max_rank = layout.nodes.iter().map(|node| node.rank).max().unwrap_or(0);
    let label_font_size = LABEL_FONT_SIZE;

    push_sankey_nodes(&mut svg, &mut tags, layout);

    let plan = plan_sankey_labels(layout, theme, max_rank, label_font_size);

    push_sankey_node_labels(&mut svg, &mut tags, layout, theme, &plan, label_font_size);

    push_sankey_links(&mut svg, &mut tags, layout);

    svg
}

/// Emits the node rectangles.
fn push_sankey_nodes(svg: &mut String, tags: &mut Tagger, layout: &SankeyLayout) {
    svg.push_str("<g class=\"nodes\">");
    for (idx, node) in layout.nodes.iter().enumerate() {
        let node_id = idx + 1;
        let id = tags.ids.node(&node.id);
        tags.open(svg, ElementKind::Node, id, None);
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
        ElementWriter::close(svg);
    }
    svg.push_str("</g>");
}

/// Where every node label goes: its anchor `x` and side, and the centre
/// `y` of its block (label line and value line).
struct SankeyLabelPlan {
    x: Vec<f32>,
    anchor: Vec<&'static str>,
    label_y: Vec<f32>,
    value_offsets: Vec<f32>,
}

/// Places every node label beside its node, centred on it, then slides
/// labels that would collide (in any column) the least distance apart.
fn plan_sankey_labels(
    layout: &SankeyLayout,
    theme: &Theme,
    max_rank: usize,
    label_font_size: f32,
) -> SankeyLabelPlan {
    let value_offsets = sankey_value_offsets(layout, theme, label_font_size);
    let half_heights = sankey_label_half_heights(layout, &value_offsets, label_font_size);
    let rank_min_x = sankey_rank_min_x(layout, max_rank);
    let widths: Vec<f32> = layout
        .nodes
        .iter()
        .map(|node| {
            measure_line(
                &current_font_set(),
                &node.label,
                LABEL_FONT_SIZE,
                &theme.font_family,
                NORMAL_WEIGHT,
                false,
            )
        })
        .collect();
    let (x, anchor) = sankey_label_sides(layout, theme, &rank_min_x, &widths, max_rank);
    let spans: Vec<(f32, f32)> = x
        .iter()
        .zip(&anchor)
        .zip(&widths)
        .map(|((&x, &anchor), &width)| {
            if anchor == "end" {
                (x - width, x)
            } else {
                (x, x + width)
            }
        })
        .collect();
    let label_y = place_sankey_labels(layout, &spans, &half_heights, label_font_size);
    SankeyLabelPlan {
        x,
        anchor,
        label_y,
        value_offsets,
    }
}

/// Each label's anchor `x` and `text-anchor`: right of its node in the
/// first column, left of it in the others, unless a middle-column label
/// would reach into the column before (`flipped_label_x`).
fn sankey_label_sides(
    layout: &SankeyLayout,
    theme: &Theme,
    rank_min_x: &[f32],
    widths: &[f32],
    max_rank: usize,
) -> (Vec<f32>, Vec<&'static str>) {
    // Where the rank-0 labels (drawn right of their nodes) end.
    let rank0_label_right = layout
        .nodes
        .iter()
        .zip(widths)
        .filter(|(node, _)| node.rank == 0)
        .map(|(node, width)| node.x + layout.node_width + 6.0 + width)
        .fold(f32::MIN, f32::max);
    layout
        .nodes
        .iter()
        .enumerate()
        .map(|(idx, node)| {
            let align_left_of_node = node.rank > 0;
            let x = if align_left_of_node {
                let mut inward_offset = 6.0;
                if node.rank < max_rank {
                    let prev_x = rank_min_x[node.rank.saturating_sub(1)];
                    let rank_gap = (node.x - prev_x).max(0.0);
                    inward_offset = (rank_gap * 0.2).clamp(6.0, LABEL_FONT_SIZE * 3.0);
                }
                node.x - inward_offset
            } else {
                node.x + layout.node_width + 6.0
            };
            let flipped = flipped_label_x(
                layout,
                rank_min_x,
                rank0_label_right,
                idx,
                x,
                &theme.font_family,
            );
            match flipped {
                Some(start) => (start, "start"),
                None if align_left_of_node => (x, "end"),
                None => (x, "start"),
            }
        })
        .unzip()
}

/// The centre `y` of each label block: its node's middle, unless that
/// collides with a label already placed (labels of small nodes go first,
/// as they have the least room to move); then the nearest free height on
/// the canvas.
fn place_sankey_labels(
    layout: &SankeyLayout,
    spans: &[(f32, f32)],
    half_heights: &[f32],
    label_font_size: f32,
) -> Vec<f32> {
    let margin = label_font_size * 0.3;
    let gap = label_font_size * 0.25;
    let mut order: Vec<usize> = (0..layout.nodes.len()).collect();
    order.sort_by(|&a, &b| {
        layout.nodes[a]
            .height
            .total_cmp(&layout.nodes[b].height)
            .then(a.cmp(&b))
    });
    let mut label_y = vec![0.0f32; layout.nodes.len()];
    let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
    for idx in order {
        let node = &layout.nodes[idx];
        let (left, right) = spans[idx];
        let half = half_heights[idx];
        let (lo, hi) = (
            margin + half,
            (layout.height - margin - half).max(margin + half),
        );
        let wanted = (node.y + node.height / 2.0).clamp(lo, hi);
        // Centre heights this label cannot take: one per placed label it
        // shares columns with.
        let blocked: Vec<(f32, f32)> = placed
            .iter()
            .filter(|&&(l, r, _, _)| left < r && l < right)
            .map(|&(_, _, top, bottom)| (top - half - gap, bottom + half + gap))
            .collect();
        let free = |y: f32| blocked.iter().all(|&(a, b)| y <= a || y >= b);
        let y = std::iter::once(wanted)
            .chain(blocked.iter().flat_map(|&(a, b)| [a, b]))
            .filter(|&y| (lo..=hi).contains(&y) && free(y))
            .min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()))
            .unwrap_or(wanted);
        label_y[idx] = y;
        placed.push((left, right, y - half, y + half));
    }
    label_y
}

/// How far below its label each node's value line is drawn, in em.
fn sankey_value_offsets(layout: &SankeyLayout, theme: &Theme, label_font_size: f32) -> Vec<f32> {
    layout
        .nodes
        .iter()
        .map(|node| {
            let value = format_sankey_value(node.total);
            value_offset_em(&node.label, &value, label_font_size, &theme.font_family)
        })
        .collect()
}

/// Half the height of each node's label block (title lines plus the value line).
fn sankey_label_half_heights(
    layout: &SankeyLayout,
    value_offsets: &[f32],
    label_font_size: f32,
) -> Vec<f32> {
    let label_line_height = label_font_size * 1.2;
    layout
        .nodes
        .iter()
        .zip(value_offsets)
        .map(|(node, &value_em)| {
            let text_lines = node
                .label
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
                .max(1) as f32;
            // Node labels always render one additional value line below the
            // title, lower for a non-ASCII title (`value_offset_em`).
            let extra = (value_em - 1.15) * label_font_size;
            ((text_lines + 1.0) * label_line_height + extra) * 0.5
        })
        .collect()
}

/// The left edge of each rank's nodes (0 for an empty rank).
fn sankey_rank_min_x(layout: &SankeyLayout, max_rank: usize) -> Vec<f32> {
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
    rank_min_x
}

/// Emits the node labels, each with its value line below.
fn push_sankey_node_labels(
    svg: &mut String,
    tags: &mut Tagger,
    layout: &SankeyLayout,
    theme: &Theme,
    plan: &SankeyLabelPlan,
    label_font_size: f32,
) {
    let label_y = &plan.label_y;
    let value_offsets = &plan.value_offsets;
    svg.push_str(&format!(
        "<g class=\"node-labels\" font-size=\"{}\" fill=\"{}\">",
        label_font_size, theme.primary_text_color
    ));
    for (idx, node) in layout.nodes.iter().enumerate() {
        let (x, text_anchor) = (plan.x[idx], plan.anchor[idx]);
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
        let value_em = value_offsets[idx];
        let first_y = y - label_font_size * 0.4;
        // The node's second part: its label, drawn after every box.
        let id = tags.ids.node(&node.id);
        tags.open(svg, ElementKind::Node, id, None);
        svg.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{first_y:.2}\" dy=\"0em\" text-anchor=\"{text_anchor}\" font-size=\"{label_font_size:.1}\"><tspan x=\"{x:.2}\" dy=\"0em\">{label}</tspan><tspan x=\"{x:.2}\" dy=\"{value_em}em\">{value}</tspan></text>"
        ));
        ElementWriter::close(svg);
    }
    svg.push_str("</g>");
}

/// Emits the gradient-filled link paths.
fn push_sankey_links(svg: &mut String, tags: &mut Tagger, layout: &SankeyLayout) {
    svg.push_str("<g class=\"links\" fill=\"none\" stroke-opacity=\"0.5\">");
    for link in &layout.links {
        let ids = tags.ids;
        tags.writer.open(
            svg,
            &ElementTag {
                source: Some(ids.node(&link.source)),
                target: Some(ids.node(&link.target)),
                index: Some(link.index),
                ..ElementTag::new(ElementKind::Edge, ids.edge(link.index))
            },
        );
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
        ElementWriter::close(svg);
    }
    svg.push_str("</g>");
}

#[cfg(test)]
mod tests {
    use crate::RenderOptions;
    use crate::text::extent::line_ink;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::{i18n_fixture, test_font_set};

    /// `(label, value, value dy in px)` of every node label.
    fn labels(svg: &str) -> Vec<(String, String, f32)> {
        let re = regex::Regex::new(
            r#"<tspan x="[^"]+" dy="0em">(.*?)</tspan><tspan x="[^"]+" dy="([0-9.]+)em">([^<]*)</tspan>"#,
        )
        .unwrap();
        let tags = regex::Regex::new(r"<[^>]+>").unwrap();
        re.captures_iter(svg)
            .map(|c| {
                let label = tags.replace_all(&c[1], "").to_string();
                (label, c[3].to_string(), c[2].parse::<f32>().unwrap() * 14.0)
            })
            .collect()
    }

    #[test]
    fn khmer_label_and_value_lines_do_not_touch() {
        let options = RenderOptions::default().with_fonts(test_font_set());
        let svg = crate::render_with_options(&i18n_fixture("km/sankey.mmd"), options).unwrap();
        let family = crate::Theme::modern().font_family;
        let found = labels(&svg);
        assert_eq!(found.len(), 7, "{found:?}");
        for (label, value, dy) in found {
            let (room, _) = with_font_set(test_font_set(), || {
                line_ink(&label, 14.0, &family, 400).below
                    + line_ink(&value, 14.0, &family, 400).above
            });
            assert!(dy >= room + 1.0, "{label} / {value}: {dy} < {room}");
        }
    }

    #[test]
    fn ascii_values_keep_their_offset() {
        let svg = crate::render("sankey\n  Income, Rent, 40\n  Income, Food, 30\n").unwrap();
        let found = labels(&svg);
        assert_eq!(found.len(), 3);
        assert!(
            found.iter().all(|(_, _, dy)| *dy == 1.15 * 14.0),
            "{found:?}"
        );
    }

    /// `(label, left, right, top, bottom)` of every node label's text block:
    /// its label line and value line, measured as drawn.
    fn label_boxes(svg: &str) -> Vec<(String, f32, f32, f32, f32)> {
        let re = regex::Regex::new(
            r#"<text x="([0-9.-]+)" y="([0-9.-]+)" dy="0em" text-anchor="(start|end)"[^>]*><tspan x="[^"]+" dy="0em">(.*?)</tspan><tspan x="[^"]+" dy="([0-9.]+)em">"#,
        )
        .unwrap();
        let tags = regex::Regex::new(r"<[^>]+>").unwrap();
        let family = crate::Theme::modern().font_family;
        let fonts = test_font_set();
        re.captures_iter(svg)
            .map(|c| {
                let x: f32 = c[1].parse().unwrap();
                let y: f32 = c[2].parse().unwrap();
                let label = tags.replace_all(&c[4], "").to_string();
                let width =
                    crate::text::measure::measure_line(&fonts, &label, 14.0, &family, 400, false);
                let (left, right) = if &c[3] == "end" {
                    (x - width, x)
                } else {
                    (x, x + width)
                };
                let dy: f32 = c[5].parse::<f32>().unwrap() * 14.0;
                (label, left, right, y - 14.0, y + dy + 4.0)
            })
            .collect()
    }

    #[test]
    fn khmer_node_labels_do_not_overlap() {
        let options = RenderOptions::default().with_fonts(test_font_set());
        let svg = crate::render_with_options(&i18n_fixture("km/sankey.mmd"), options).unwrap();
        let boxes = label_boxes(&svg);
        assert_eq!(boxes.len(), 7);
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let apart = a.2 <= b.1 || b.2 <= a.1 || a.4 <= b.3 || b.4 <= a.3;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }
}
