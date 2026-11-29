use std::collections::HashMap;

use crate::layout::{
    GitGraphCommitLabelLayout, GitGraphCommitLayout, GitGraphTagLayout, GitGraphTransform,
};

use super::positions::{
    gitgraph_calculate_position, gitgraph_commit_position, gitgraph_set_parallel_bt_pos,
};
use super::{GitGraphCtx, measure_gitgraph_text};

/// Where a commit was placed: its dot centre, its offset position along the
/// commit axis, and the raw axis position before the layout offset.
#[derive(Clone, Copy)]
struct CommitAnchor {
    x: f32,
    y: f32,
    pos_with_offset: f32,
    axis_pos: f32,
}

/// The shared extent of a commit's tag boxes: the widest tag and half the
/// tallest.
#[derive(Clone, Copy)]
struct TagExtent {
    max_width: f32,
    half_h: f32,
}

/// Place the commits in sequence order (reversed for bottom-to-top) with
/// their labels and tags. Returns the layouts, the commit lookup (id to
/// position) and the furthest commit-axis position.
pub(super) fn layout_commits(
    ctx: &GitGraphCtx,
    branch_pos: &HashMap<String, (f32, usize, f32, f32)>,
) -> (Vec<GitGraphCommitLayout>, HashMap<String, (f32, f32)>, f32) {
    let (graph, gg) = (ctx.graph, ctx.gg);
    let (is_vertical, is_bottom_top) = (ctx.is_vertical, ctx.is_bottom_top);
    let mut commits = graph.gitgraph.commits.clone();
    commits.sort_by_key(|commit| commit.seq);
    let mut commit_layouts = Vec::new();
    let mut commit_pos: HashMap<String, (f32, f32)> = HashMap::new();
    let mut pos = if is_vertical { gg.default_pos } else { 0.0 };
    let mut max_pos = pos;
    let is_parallel = gg.parallel_commits;
    let mut commit_order: Vec<&crate::ir::GitGraphCommit> = commits.iter().collect();
    if is_bottom_top && is_parallel {
        gitgraph_set_parallel_bt_pos(
            &commit_order,
            gg.default_pos,
            gg.commit_step,
            gg.layout_offset,
            branch_pos,
            &mut commit_pos,
        );
    }
    if is_bottom_top {
        commit_order.reverse();
    }

    for commit in commit_order {
        if is_parallel {
            pos = gitgraph_calculate_position(
                commit,
                graph.direction,
                gg.default_pos,
                gg.commit_step,
                &commit_pos,
            );
        }
        let (x, y, pos_with_offset) = gitgraph_commit_position(
            commit,
            pos,
            is_parallel,
            graph.direction,
            gg.layout_offset,
            branch_pos,
        );
        let axis_pos = pos;
        let (_branch_axis_pos, branch_index, _bw, _bh) = branch_pos
            .get(&commit.branch)
            .cloned()
            .unwrap_or((0.0, 0, 0.0, 0.0));
        let at = CommitAnchor {
            x,
            y,
            pos_with_offset,
            axis_pos,
        };

        let label = commit_label_layout(ctx, commit, &at);
        let tag_layouts = commit_tag_layouts(ctx, commit, &at);

        commit_layouts.push(GitGraphCommitLayout {
            id: commit.id.clone(),
            seq: commit.seq,
            branch_index,
            x,
            y,
            axis_pos,
            commit_type: commit.commit_type,
            custom_type: commit.custom_type,
            tags: tag_layouts,
            label,
        });

        if is_vertical {
            commit_pos.insert(commit.id.clone(), (x, pos_with_offset));
        } else {
            commit_pos.insert(commit.id.clone(), (pos_with_offset, y));
        }
        pos = if is_bottom_top && is_parallel {
            pos + gg.commit_step
        } else {
            pos + gg.commit_step + gg.layout_offset
        };
        if pos > max_pos {
            max_pos = pos;
        }
    }
    (commit_layouts, commit_pos, max_pos)
}

/// The commit's id label box, or `None` when commit labels are off or the
/// commit is a cherry-pick or an auto-named merge.
fn commit_label_layout(
    ctx: &GitGraphCtx,
    commit: &crate::ir::GitGraphCommit,
    at: &CommitAnchor,
) -> Option<GitGraphCommitLabelLayout> {
    let (gg, theme, config) = (ctx.gg, ctx.theme, ctx.config);
    let CommitAnchor {
        x,
        y,
        pos_with_offset,
        axis_pos,
    } = *at;
    let show_label = gg.show_commit_label
        && commit.commit_type != crate::ir::GitGraphCommitType::CherryPick
        && (commit.commit_type != crate::ir::GitGraphCommitType::Merge || commit.custom_id);
    if show_label {
        let (label_width, label_height) = measure_gitgraph_text(
            &commit.id,
            gg.commit_label_font_size,
            gg.commit_label_line_height,
            gg.text_width_scale,
            theme.font_family.as_str(),
            config.fast_text_metrics,
        );
        let (text_x, text_y, bg_x, bg_y, transform) = if ctx.is_vertical {
            let text_x = x - (label_width + gg.commit_label_tb_text_extra);
            let text_y = y + label_height + gg.commit_label_tb_text_offset_y;
            let bg_x = x - (label_width + gg.commit_label_tb_bg_extra);
            let bg_y = y + gg.commit_label_tb_bg_offset_y;
            let transform = if gg.rotate_commit_label {
                Some(GitGraphTransform {
                    translate_x: 0.0,
                    translate_y: 0.0,
                    rotate_deg: gg.commit_label_rotate_angle,
                    rotate_cx: x,
                    rotate_cy: y,
                })
            } else {
                None
            };
            (text_x, text_y, bg_x, bg_y, transform)
        } else {
            let text_x = pos_with_offset - label_width / 2.0;
            let text_y = y + gg.commit_label_offset_y;
            let bg_x = pos_with_offset - label_width / 2.0 - gg.commit_label_padding;
            let bg_y = y + gg.commit_label_bg_offset_y;
            let transform = if gg.rotate_commit_label {
                let rotate_x = gg.commit_label_rotate_translate_x_base
                    - (label_width + gg.commit_label_rotate_translate_x_width_offset)
                        * gg.commit_label_rotate_translate_x_scale;
                let rotate_y = gg.commit_label_rotate_translate_y_base
                    + label_width * gg.commit_label_rotate_translate_y_scale;
                Some(GitGraphTransform {
                    translate_x: rotate_x,
                    translate_y: rotate_y,
                    rotate_deg: gg.commit_label_rotate_angle,
                    rotate_cx: axis_pos,
                    rotate_cy: y,
                })
            } else {
                None
            };
            (text_x, text_y, bg_x, bg_y, transform)
        };
        let bg_width = label_width + 2.0 * gg.commit_label_padding;
        let bg_height = label_height + 2.0 * gg.commit_label_padding;
        Some(GitGraphCommitLabelLayout {
            text: commit.id.clone(),
            text_x,
            text_y,
            bg_x,
            bg_y,
            bg_width,
            bg_height,
            transform,
        })
    } else {
        None
    }
}

/// The commit's tag boxes, last tag first, stacked along the commit axis.
fn commit_tag_layouts(
    ctx: &GitGraphCtx,
    commit: &crate::ir::GitGraphCommit,
    at: &CommitAnchor,
) -> Vec<GitGraphTagLayout> {
    let (gg, theme, config) = (ctx.gg, ctx.theme, ctx.config);
    let mut tag_layouts = Vec::new();
    if !commit.tags.is_empty() {
        let mut max_width = 0.0f32;
        let mut max_height = 0.0f32;
        let mut tag_defs = Vec::new();
        let mut y_offset = 0.0f32;
        for tag_value in commit.tags.iter().rev() {
            let (w, h) = measure_gitgraph_text(
                tag_value,
                gg.tag_label_font_size,
                gg.tag_label_line_height,
                gg.text_width_scale,
                theme.font_family.as_str(),
                config.fast_text_metrics,
            );
            max_width = max_width.max(w);
            max_height = max_height.max(h);
            tag_defs.push((tag_value.clone(), w, y_offset));
            y_offset += gg.tag_spacing_y;
        }
        let half_h = max_height / 2.0;
        let extent = TagExtent { max_width, half_h };
        for (text, text_width, tag_offset) in tag_defs {
            if ctx.is_vertical {
                tag_layouts.push(vertical_tag_layout(gg, at, &extent, text, tag_offset));
            } else {
                tag_layouts.push(horizontal_tag_layout(
                    gg, at, &extent, text, text_width, tag_offset,
                ));
            }
        }
    }
    tag_layouts
}

/// A tag box on a top-down / bottom-to-top graph: drawn beside the commit
/// and rotated about it.
fn vertical_tag_layout(
    gg: &crate::config::GitGraphConfig,
    at: &CommitAnchor,
    extent: &TagExtent,
    text: String,
    tag_offset: f32,
) -> GitGraphTagLayout {
    let CommitAnchor { x, axis_pos, .. } = *at;
    let TagExtent { max_width, half_h } = *extent;
    let y_origin = axis_pos + tag_offset;
    let px = gg.tag_padding_x;
    let py = gg.tag_padding_y;
    let text_translate_delta = gg.tag_text_rotate_translate - gg.tag_rotate_translate;
    let text_x = x + gg.tag_text_offset_x_tb + text_translate_delta;
    let text_y = y_origin + gg.tag_text_offset_y_tb + text_translate_delta;
    let points = vec![
        (x, y_origin + py),
        (x, y_origin - py),
        (x + gg.layout_offset, y_origin - half_h - py),
        (
            x + gg.layout_offset + max_width + px,
            y_origin - half_h - py,
        ),
        (
            x + gg.layout_offset + max_width + px,
            y_origin + half_h + py,
        ),
        (x + gg.layout_offset, y_origin + half_h + py),
    ];
    let hole_x = x + px / 2.0;
    let hole_y = y_origin;
    GitGraphTagLayout {
        text,
        text_x,
        text_y,
        points,
        hole_x,
        hole_y,
        transform: Some(GitGraphTransform {
            translate_x: gg.tag_rotate_translate,
            translate_y: gg.tag_rotate_translate,
            rotate_deg: gg.tag_rotate_angle,
            rotate_cx: x,
            rotate_cy: axis_pos,
        }),
    }
}

/// A tag box on a left-to-right graph: drawn above the commit, unrotated.
fn horizontal_tag_layout(
    gg: &crate::config::GitGraphConfig,
    at: &CommitAnchor,
    extent: &TagExtent,
    text: String,
    text_width: f32,
    tag_offset: f32,
) -> GitGraphTagLayout {
    let CommitAnchor {
        y,
        pos_with_offset,
        axis_pos,
        ..
    } = *at;
    let TagExtent { max_width, half_h } = *extent;
    let text_x = pos_with_offset - text_width / 2.0;
    let text_y = y - gg.tag_text_offset_y - tag_offset;
    let ly = y - gg.tag_polygon_offset_y - tag_offset;
    let px = gg.tag_padding_x;
    let py = gg.tag_padding_y;
    let points = vec![
        (axis_pos - max_width / 2.0 - px / 2.0, ly + py),
        (axis_pos - max_width / 2.0 - px / 2.0, ly - py),
        (pos_with_offset - max_width / 2.0 - px, ly - half_h - py),
        (pos_with_offset + max_width / 2.0 + px, ly - half_h - py),
        (pos_with_offset + max_width / 2.0 + px, ly + half_h + py),
        (pos_with_offset - max_width / 2.0 - px, ly + half_h + py),
    ];
    let hole_x = axis_pos - max_width / 2.0 + px / 2.0;
    let hole_y = ly;
    GitGraphTagLayout {
        text,
        text_x,
        text_y,
        points,
        hole_x,
        hole_y,
        transform: None,
    }
}
