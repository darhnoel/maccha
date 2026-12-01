use super::element::{ElementKind, ElementTag, ElementWriter, Tagger, with_class};
use super::util::{TextAt, escape_xml, normalize_font_family, text_content_svg};
use crate::config::LayoutConfig;
use crate::element_ids::ElementIds;
use crate::layout::GitGraphLayout;
use crate::text::measure::NORMAL_WEIGHT;
use crate::theme::Theme;

pub(super) fn render_gitgraph(
    gitgraph: &GitGraphLayout,
    theme: &Theme,
    config: &LayoutConfig,
    ids: &ElementIds,
) -> String {
    let gg = &config.gitgraph;
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);
    svg.push_str("<g>");

    if gg.show_branches {
        push_gitgraph_branches(&mut svg, &mut tags, gitgraph, theme, gg);
    }

    push_gitgraph_arrows(&mut svg, &mut tags, gitgraph, theme, gg);

    svg.push_str("<g class=\"commit-bullets\">");
    for commit in &gitgraph.commits {
        let mut bullet = String::new();
        push_gitgraph_commit_bullet(&mut bullet, commit, theme, gg);
        let bullet = with_class(&bullet, &["circle"], "commit");
        tags.wrap(
            &mut svg,
            ElementKind::Node,
            ids.node(&commit.id),
            None,
            &bullet,
        );
    }
    svg.push_str("</g>");

    svg.push_str("<g class=\"commit-labels\">");
    for commit in &gitgraph.commits {
        // The commit's second part: its label and tags, drawn after every bullet.
        let mut label = String::new();
        push_gitgraph_commit_label(&mut label, commit, theme, gg);
        let label = with_class(&label, &["rect"], "commit-label-bkg");
        let mut label = with_class(&label, &["text"], "commit-label");
        push_gitgraph_commit_tags(&mut label, commit, theme, gg);
        if !label.is_empty() {
            tags.wrap(
                &mut svg,
                ElementKind::Node,
                ids.node(&commit.id),
                None,
                &label,
            );
        }
    }
    svg.push_str("</g>");

    svg.push_str("</g>");
    svg
}

/// Emits each branch's guide line and its label chip.
fn push_gitgraph_branches(
    svg: &mut String,
    tags: &mut Tagger,
    gitgraph: &GitGraphLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
) {
    for branch in &gitgraph.branches {
        let (x1, y1, x2, y2) = match gitgraph.direction {
            crate::ir::Direction::TopDown => {
                (branch.pos, gg.default_pos, branch.pos, gitgraph.max_pos)
            }
            crate::ir::Direction::BottomTop => {
                (branch.pos, gitgraph.max_pos, branch.pos, gg.default_pos)
            }
            _ => (0.0, branch.pos, gitgraph.max_pos, branch.pos),
        };
        // A branch is named by its Mermaid name: its line and label chip.
        tags.open(svg, ElementKind::Cluster, &branch.name, None);
        svg.push_str(&format!(
            "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{}\" stroke-dasharray=\"{}\" class=\"branch\"/>",
            escape_xml(&theme.line_color),
            gg.branch_stroke_width,
            escape_xml(&gg.branch_dasharray)
        ));

        let color_idx = branch.index % theme.git_colors.len();
        let label_color = theme.git_colors[color_idx].as_str();
        let text_color = theme.git_branch_label_colors[color_idx].as_str();
        let label = &branch.label;

        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" stroke=\"none\" class=\"branchLabelBkg\"/>",
            label.bg_x,
            label.bg_y,
            label.bg_width,
            label.bg_height,
            gg.branch_label_corner_radius,
            gg.branch_label_corner_radius,
            escape_xml(label_color)
        ));

        let branch_font_size = if gg.branch_label_font_size > 0.0 {
            gg.branch_label_font_size
        } else {
            theme.font_size
        };
        svg.push_str(&render_gitgraph_multiline_text(
            label.text_x,
            label.text_y,
            &branch.name,
            &theme.font_family,
            branch_font_size,
            gg.branch_label_line_height,
            text_color,
        ));
        ElementWriter::close(svg);
    }
}

/// Emits the commit-to-commit arrows, when there are any.
fn push_gitgraph_arrows(
    svg: &mut String,
    tags: &mut Tagger,
    gitgraph: &GitGraphLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
) {
    if !gitgraph.arrows.is_empty() {
        svg.push_str("<g class=\"commit-arrows\">");
        for arrow in &gitgraph.arrows {
            let color_idx = arrow.color_index % theme.git_colors.len();
            let stroke = theme.git_colors[color_idx].as_str();
            let ids = tags.ids;
            tags.writer.open(
                svg,
                &ElementTag {
                    source: Some(ids.node(&arrow.from)),
                    target: Some(ids.node(&arrow.to)),
                    index: Some(arrow.index),
                    ..ElementTag::new(ElementKind::Edge, ids.edge(arrow.index))
                },
            );
            svg.push_str(&format!(
                "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" class=\"arrow\"/>",
                escape_xml(&arrow.path),
                escape_xml(stroke),
                gg.arrow_stroke_width
            ));
            ElementWriter::close(svg);
        }
        svg.push_str("</g>");
    }
}

/// Emits one commit's symbol, chosen by its (possibly custom) type.
fn push_gitgraph_commit_bullet(
    svg: &mut String,
    commit: &crate::layout::GitGraphCommitLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
) {
    let color_idx = commit.branch_index % theme.git_colors.len();
    let color = theme.git_colors[color_idx].as_str();
    let highlight_color = theme.git_inv_colors[color_idx].as_str();
    let commit_symbol_type = commit.custom_type.unwrap_or(commit.commit_type);
    match commit_symbol_type {
        crate::ir::GitGraphCommitType::Highlight => {
            push_gitgraph_highlight_symbol(svg, commit, theme, gg, highlight_color)
        }
        crate::ir::GitGraphCommitType::CherryPick => {
            push_gitgraph_cherry_pick_symbol(svg, commit, gg, color)
        }
        _ => push_gitgraph_default_symbol(svg, commit, theme, gg, color, commit_symbol_type),
    }
}

/// Highlight commit: a framed square with an inner square.
fn push_gitgraph_highlight_symbol(
    svg: &mut String,
    commit: &crate::layout::GitGraphCommitLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
    highlight_color: &str,
) {
    let outer_size = gg.highlight_outer_size;
    let inner_size = gg.highlight_inner_size;
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\"/>",
        commit.x - outer_size / 2.0,
        commit.y - outer_size / 2.0,
        outer_size,
        outer_size,
        escape_xml(highlight_color),
        escape_xml(highlight_color)
    ));
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\"/>",
        commit.x - inner_size / 2.0,
        commit.y - inner_size / 2.0,
        inner_size,
        inner_size,
        escape_xml(&theme.primary_color),
        escape_xml(&theme.primary_color)
    ));
}

/// Cherry-pick commit: a circle with two dots and two stems.
fn push_gitgraph_cherry_pick_symbol(
    svg: &mut String,
    commit: &crate::layout::GitGraphCommitLayout,
    gg: &crate::config::GitGraphConfig,
    color: &str,
) {
    svg.push_str(&format!(
        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\"/>",
        commit.x,
        commit.y,
        gg.commit_radius,
        escape_xml(color),
        escape_xml(color)
    ));
    let accent = escape_xml(&gg.cherry_pick_accent_color);
    svg.push_str(&format!(
        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"none\"/>",
        commit.x - gg.cherry_pick_dot_offset_x,
        commit.y + gg.cherry_pick_dot_offset_y,
        gg.cherry_pick_dot_radius,
        accent
    ));
    svg.push_str(&format!(
        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"none\"/>",
        commit.x + gg.cherry_pick_dot_offset_x,
        commit.y + gg.cherry_pick_dot_offset_y,
        gg.cherry_pick_dot_radius,
        accent
    ));
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{}\"/>",
        commit.x + gg.cherry_pick_dot_offset_x,
        commit.y + gg.cherry_pick_stem_start_offset_y,
        commit.x,
        commit.y + gg.cherry_pick_stem_end_offset_y,
        accent,
        gg.cherry_pick_stem_stroke_width
    ));
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{}\"/>",
        commit.x - gg.cherry_pick_dot_offset_x,
        commit.y + gg.cherry_pick_stem_start_offset_y,
        commit.x,
        commit.y + gg.cherry_pick_stem_end_offset_y,
        accent,
        gg.cherry_pick_stem_stroke_width
    ));
}

/// Normal, merge and reverse commits: a circle, plus an inner circle or a cross.
fn push_gitgraph_default_symbol(
    svg: &mut String,
    commit: &crate::layout::GitGraphCommitLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
    color: &str,
    commit_symbol_type: crate::ir::GitGraphCommitType,
) {
    let radius = if commit.commit_type == crate::ir::GitGraphCommitType::Merge {
        gg.merge_radius_outer
    } else {
        gg.commit_radius
    };
    svg.push_str(&format!(
        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\"/>",
        commit.x,
        commit.y,
        radius,
        escape_xml(color),
        escape_xml(color)
    ));
    if commit_symbol_type == crate::ir::GitGraphCommitType::Merge {
        svg.push_str(&format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\"/>",
            commit.x,
            commit.y,
            gg.merge_radius_inner,
            escape_xml(&theme.primary_color),
            escape_xml(&theme.primary_color)
        ));
    }
    if commit_symbol_type == crate::ir::GitGraphCommitType::Reverse {
        let size = gg.reverse_cross_size;
        svg.push_str(&format!(
            "<path d=\"M {x1:.2},{y1:.2} L {x2:.2},{y2:.2} M {x3:.2},{y3:.2} L {x4:.2},{y4:.2}\" stroke=\"{}\" stroke-width=\"{}\" fill=\"none\"/>",
            escape_xml(&theme.primary_color),
            gg.reverse_stroke_width,
            x1 = commit.x - size,
            y1 = commit.y - size,
            x2 = commit.x + size,
            y2 = commit.y + size,
            x3 = commit.x - size,
            y3 = commit.y + size,
            x4 = commit.x + size,
            y4 = commit.y - size,
        ));
    }
}

/// Emits a commit's label (background plus text), rotated when it has a transform.
fn push_gitgraph_commit_label(
    svg: &mut String,
    commit: &crate::layout::GitGraphCommitLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
) {
    if let Some(label) = &commit.label {
        let mut inner = String::new();
        inner.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" opacity=\"{}\"/>",
            label.bg_x,
            label.bg_y,
            label.bg_width,
            label.bg_height,
            escape_xml(&theme.git_commit_label_background),
            gg.commit_label_bg_opacity
        ));
        inner.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">{}</text>",
            label.text_x,
            label.text_y,
            normalize_font_family(&theme.font_family),
            gg.commit_label_font_size,
            escape_xml(&theme.git_commit_label_color),
            text_content_svg(&label.text, &theme.font_family, TextAt { x: label.text_x, anchor: "start", font_size: gg.commit_label_font_size, weight: NORMAL_WEIGHT })
        ));
        if let Some(transform) = &label.transform {
            svg.push_str(&format!(
                "<g transform=\"translate({:.2}, {:.2}) rotate({:.2}, {:.2}, {:.2})\">{}</g>",
                transform.translate_x,
                transform.translate_y,
                transform.rotate_deg,
                transform.rotate_cx,
                transform.rotate_cy,
                inner
            ));
        } else {
            svg.push_str(&inner);
        }
    }
}

/// Emits a commit's tags (polygon, hole and text), rotated when a tag has a transform.
fn push_gitgraph_commit_tags(
    svg: &mut String,
    commit: &crate::layout::GitGraphCommitLayout,
    theme: &Theme,
    gg: &crate::config::GitGraphConfig,
) {
    if !commit.tags.is_empty() {
        for tag in &commit.tags {
            let points = tag
                .points
                .iter()
                .map(|(x, y)| format!("{:.2},{:.2}", x, y))
                .collect::<Vec<_>>()
                .join(" ");
            let mut tag_inner = String::new();
            tag_inner.push_str(&format!(
                "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\"/>",
                points,
                escape_xml(&theme.git_tag_label_background),
                escape_xml(&theme.git_tag_label_border)
            ));
            tag_inner.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"/>",
                tag.hole_x,
                tag.hole_y,
                gg.tag_hole_radius,
                escape_xml(&theme.text_color)
            ));
            tag_inner.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">{}</text>",
                tag.text_x,
                tag.text_y,
                normalize_font_family(&theme.font_family),
                gg.tag_label_font_size,
                escape_xml(&theme.git_tag_label_color),
                text_content_svg(&tag.text, &theme.font_family, TextAt { x: tag.text_x, anchor: "start", font_size: gg.tag_label_font_size, weight: NORMAL_WEIGHT })
            ));
            if let Some(transform) = &tag.transform {
                svg.push_str(&format!(
                    "<g transform=\"translate({:.2}, {:.2}) rotate({:.2}, {:.2}, {:.2})\">{}</g>",
                    transform.translate_x,
                    transform.translate_y,
                    transform.rotate_deg,
                    transform.rotate_cx,
                    transform.rotate_cy,
                    tag_inner
                ));
            } else {
                svg.push_str(&tag_inner);
            }
        }
    }
}

fn render_gitgraph_multiline_text(
    x: f32,
    y: f32,
    text: &str,
    font_family: &str,
    font_size: f32,
    line_height: f32,
    color: &str,
) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.is_empty() {
        return String::new();
    }
    let start_y = y + font_size;
    let mut out = String::new();
    out.push_str(&format!(
        "<text x=\"{x:.2}\" y=\"{start_y:.2}\" text-anchor=\"start\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">",
        normalize_font_family(font_family),
        font_size,
        escape_xml(color)
    ));
    let line_height_px = font_size * line_height;
    for (idx, line) in lines.iter().enumerate() {
        let dy = if idx == 0 { 0.0 } else { line_height_px };
        out.push_str(&format!(
            "<tspan x=\"{x:.2}\" dy=\"{dy:.2}\">{}</tspan>",
            text_content_svg(
                line,
                font_family,
                TextAt {
                    x,
                    anchor: "start",
                    font_size,
                    weight: NORMAL_WEIGHT
                }
            )
        ));
    }
    out.push_str("</text>");
    out
}
