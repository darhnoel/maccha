use super::classes::{cluster_classes, shape_style, text_style};
use crate::config::LayoutConfig;
use crate::layout::{Layout, SubgraphLayout};
use crate::render::element::{ElementKind, ElementTag, ElementWriter, with_attr, with_class};
use crate::render::text::{text_block_svg, text_block_svg_with_font_size_weight};
use crate::theme::{Theme, adjust_color};
use std::cmp::Ordering;
use std::collections::HashMap;

/// Clusters: subgraph boxes and titles, then the state-region dividers.
pub(super) fn draw_clusters(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    is_state: bool,
    state_font_size: f32,
) {
    // Concurrent-region dividers for state composites: for each state
    // composite that contains `__region_*__` child groups, draw a separator
    // line between adjacent region bands (upstream mermaid parity).
    let state_region_dividers: Vec<String> = if is_state {
        compute_state_region_dividers(layout, theme)
    } else {
        Vec::new()
    };

    let (cluster_class, title_class) = cluster_classes(layout.kind);
    for subgraph in &layout.subgraphs {
        let label_empty = subgraph.label.trim().is_empty();
        // The wrapper of a cluster that draws something: frame and title.
        let tag = ElementTag {
            parent: layout.elements.cluster_parent(subgraph.index),
            class: cluster_class,
            ..ElementTag::new(
                ElementKind::Cluster,
                layout.elements.ids.cluster(subgraph.index),
            )
        };
        if is_state {
            let sub_fill = subgraph.style.fill.as_ref().unwrap_or(&theme.primary_color);
            let sub_stroke = subgraph
                .style
                .stroke
                .as_ref()
                .unwrap_or(&theme.primary_border_color);
            let sub_stroke_width = subgraph.style.stroke_width.unwrap_or(1.0);
            let invisible = label_empty
                && sub_fill.as_str() == "none"
                && sub_stroke.as_str() == "none"
                && sub_stroke_width <= 0.0;
            if invisible {
                continue;
            }
            tags.open(svg, &tag);
            let header_h = if label_empty {
                0.0
            } else {
                (subgraph.label_block.height + theme.font_size * 0.75).max(theme.font_size * 1.4)
            };
            let header_fill = if sub_fill.as_str() == "none" {
                "none".to_string()
            } else {
                adjust_color(sub_fill, 0.0, 0.0, -4.0)
            };
            let body_fill = if sub_fill.as_str() == "none" {
                theme.background.clone()
            } else {
                adjust_color(sub_fill, 0.0, -12.0, 10.0)
            };
            if header_h > 0.0 {
                svg.push_str(&format!(
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" ry=\"6\" fill=\"{}\" stroke=\"none\"/>",
                    subgraph.x,
                    subgraph.y,
                    subgraph.width,
                    header_h,
                    header_fill
                ));
            }
            let inner_y = subgraph.y + header_h;
            let inner_h = (subgraph.height - header_h).max(0.0);
            if inner_h > 0.0 {
                svg.push_str(&format!(
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"none\"/>",
                    subgraph.x,
                    inner_y,
                    subgraph.width,
                    inner_h,
                    body_fill
                ));
            }
            if header_h > 0.0 {
                svg.push_str(&format!(
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>",
                    subgraph.x,
                    inner_y,
                    subgraph.x + subgraph.width,
                    inner_y,
                    sub_stroke
                ));
            }
            svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" ry=\"6\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                subgraph.x,
                subgraph.y,
                subgraph.width,
                subgraph.height,
                sub_stroke,
                sub_stroke_width
            ));
            if !label_empty {
                let label_pad_x = (theme.font_size * 0.6).max(subgraph.label_block.height * 0.35);
                let label_x = subgraph.x + label_pad_x;
                let label_y = subgraph.y + header_h / 2.0;
                let title = text_block_svg_with_font_size_weight(
                    label_x,
                    label_y,
                    &subgraph.label_block,
                    theme,
                    config,
                    state_font_size,
                    "start",
                    subgraph.style.text_color.as_deref(),
                    Some("600"),
                    false,
                );
                match title_class {
                    Some(class) => svg.push_str(&with_class(&title, &["text"], class)),
                    None => svg.push_str(&title),
                }
            }
            ElementWriter::close(svg);
        } else {
            draw_cluster_box(svg, tags, layout, theme, config, subgraph, &tag);
        }
    }

    for divider in &state_region_dividers {
        svg.push_str(divider);
    }
}

/// One cluster of the non-state kinds: its frame and title.
fn draw_cluster_box(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    subgraph: &SubgraphLayout,
    tag: &ElementTag<'_>,
) {
    let (_, title_class) = cluster_classes(layout.kind);
    let label_empty = subgraph.label.trim().is_empty();
    let sub_fill = subgraph
        .style
        .fill
        .as_ref()
        .unwrap_or(&theme.cluster_background);
    let sub_stroke = subgraph
        .style
        .stroke
        .as_ref()
        .unwrap_or(&theme.cluster_border);
    let sub_dash = subgraph
        .style
        .stroke_dasharray
        .as_ref()
        .map(|value| format!(" stroke-dasharray=\"{}\"", value))
        .unwrap_or_default();
    let sub_stroke_width = subgraph.style.stroke_width.unwrap_or(1.0);
    let invisible = label_empty
        && sub_fill.as_str() == "none"
        && sub_stroke.as_str() == "none"
        && sub_stroke_width <= 0.0;
    // A style the source set outranks any stylesheet.
    let styled = layout.elements.cluster_is_styled(subgraph.index);
    let frame_style = if styled {
        shape_style(&subgraph.style)
    } else {
        String::new()
    };
    if !invisible {
        tags.open(svg, tag);
        svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"10\" ry=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{}{frame_style} />",
                subgraph.x,
                subgraph.y,
                subgraph.width,
                subgraph.height,
                sub_fill,
                sub_stroke,
                sub_stroke_width,
                sub_dash
            ));
    }
    if !label_empty {
        let label_x = subgraph.x + subgraph.width / 2.0;
        let label_y = subgraph.y + 12.0 + subgraph.label_block.height / 2.0;
        let label_color = subgraph
            .style
            .text_color
            .as_ref()
            .unwrap_or(&theme.primary_text_color);
        let title = text_block_svg(
            label_x,
            label_y,
            &subgraph.label_block,
            theme,
            config,
            false,
            Some(label_color),
        );
        let title = match title_class {
            Some(class) => with_class(&title, &["text"], class),
            None => title,
        };
        let title_style = if styled {
            text_style(subgraph.style.text_color.as_deref())
        } else {
            String::new()
        };
        svg.push_str(&with_attr(&title, &["text"], &title_style));
    }
    if !invisible {
        ElementWriter::close(svg);
    }
}

/// State-diagram concurrent regions: draw a separator line between adjacent
/// `__region_*__` bands inside their parent composite, matching upstream
/// mermaid's region divider. Regions are invisible group boxes, so the
/// divider sits at the midpoint of the gap between neighboring region
/// bounding boxes and spans the parent composite's full inner extent.
fn compute_state_region_dividers(layout: &Layout, theme: &Theme) -> Vec<String> {
    let is_region = |sub: &SubgraphLayout| {
        sub.label.trim().is_empty()
            && sub
                .id
                .as_deref()
                .map(|id| id.starts_with("__region_"))
                .unwrap_or(false)
    };

    let mut dividers = Vec::new();
    let node_sets: Vec<std::collections::HashSet<&str>> = layout
        .subgraphs
        .iter()
        .map(|sub| sub.nodes.iter().map(String::as_str).collect())
        .collect();

    // Map each region to its smallest non-region parent by node containment.
    let mut parent_regions: HashMap<usize, Vec<usize>> = HashMap::new();
    for (idx, sub) in layout.subgraphs.iter().enumerate() {
        if !is_region(sub) {
            continue;
        }
        let mut parent: Option<usize> = None;
        for (candidate_idx, candidate) in layout.subgraphs.iter().enumerate() {
            if candidate_idx == idx
                || is_region(candidate)
                || node_sets[candidate_idx].len() <= node_sets[idx].len()
                || !node_sets[idx].is_subset(&node_sets[candidate_idx])
            {
                continue;
            }
            match parent {
                None => parent = Some(candidate_idx),
                Some(current) => {
                    if node_sets[candidate_idx].len() < node_sets[current].len() {
                        parent = Some(candidate_idx);
                    }
                }
            }
        }
        if let Some(parent_idx) = parent {
            parent_regions.entry(parent_idx).or_default().push(idx);
        }
    }

    for (parent_idx, mut regions) in parent_regions {
        if regions.len() < 2 {
            continue;
        }
        let parent = &layout.subgraphs[parent_idx];
        let stroke = parent
            .style
            .stroke
            .clone()
            .filter(|value| value != "none")
            .unwrap_or_else(|| theme.primary_border_color.clone());
        let header_h = if parent.label.trim().is_empty() {
            0.0
        } else {
            (parent.label_block.height + theme.font_size * 0.75).max(theme.font_size * 1.4)
        };

        // Determine the stacking axis: regions laid out side by side span a
        // combined x-extent at least as wide as the sum of their widths
        // (disjoint x-ranges); vertically stacked regions do the same in y.
        let boxes: Vec<(f32, f32, f32, f32)> = regions
            .iter()
            .map(|&idx| {
                let sub = &layout.subgraphs[idx];
                (sub.x, sub.y, sub.x + sub.width, sub.y + sub.height)
            })
            .collect();
        let min_x = boxes.iter().map(|b| b.0).fold(f32::MAX, f32::min);
        let max_x = boxes.iter().map(|b| b.2).fold(f32::MIN, f32::max);
        let min_y = boxes.iter().map(|b| b.1).fold(f32::MAX, f32::min);
        let max_y = boxes.iter().map(|b| b.3).fold(f32::MIN, f32::max);
        let disjoint_x = boxes.iter().map(|b| b.2 - b.0).sum::<f32>() <= (max_x - min_x) + 0.5;
        let disjoint_y = boxes.iter().map(|b| b.3 - b.1).sum::<f32>() <= (max_y - min_y) + 0.5;
        let stack_along_x = disjoint_x && !disjoint_y;

        if stack_along_x {
            regions.sort_by(|&a, &b| {
                layout.subgraphs[a]
                    .x
                    .partial_cmp(&layout.subgraphs[b].x)
                    .unwrap_or(Ordering::Equal)
            });
            for pair in regions.windows(2) {
                let left = &layout.subgraphs[pair[0]];
                let right = &layout.subgraphs[pair[1]];
                let x = ((left.x + left.width) + right.x) / 2.0;
                dividers.push(format!(
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\"/>",
                    x,
                    parent.y + header_h,
                    x,
                    parent.y + parent.height,
                    stroke
                ));
            }
        } else {
            regions.sort_by(|&a, &b| {
                layout.subgraphs[a]
                    .y
                    .partial_cmp(&layout.subgraphs[b].y)
                    .unwrap_or(Ordering::Equal)
            });
            for pair in regions.windows(2) {
                let upper = &layout.subgraphs[pair[0]];
                let lower = &layout.subgraphs[pair[1]];
                let y = ((upper.y + upper.height) + lower.y) / 2.0;
                dividers.push(format!(
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\"/>",
                    parent.x,
                    y,
                    parent.x + parent.width,
                    y,
                    stroke
                ));
            }
        }
    }

    dividers
}
