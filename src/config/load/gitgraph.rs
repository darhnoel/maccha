//! `gitGraph` section of the config file.

use crate::config::Config;
use crate::config::file::GitGraphConfigFile;

pub(super) fn apply_gitgraph(config: &mut Config, mut gg: GitGraphConfigFile) {
    let commit_step_set = apply_gitgraph_general(config, &mut gg);
    apply_gitgraph_branch_labels(config, &mut gg);
    apply_gitgraph_commit_labels(config, &mut gg);
    apply_gitgraph_tags(config, &mut gg);
    apply_gitgraph_shapes_and_strokes(config, &mut gg);
    if let Some(v) = gg.commit_spacing
        && !commit_step_set
    {
        let step = (v - config.layout.gitgraph.layout_offset).max(1.0);
        config.layout.gitgraph.commit_step = step;
    }
}

/// Layout, padding and `commitStep`; returns whether `commitStep` was set.
fn apply_gitgraph_general(config: &mut Config, gg: &mut GitGraphConfigFile) -> bool {
    let mut commit_step_set = false;
    take_set!(config.layout.gitgraph, gg;
        diagram_padding, title_top_margin, use_max_width, main_branch_name, main_branch_order,
        show_commit_label, show_branches, rotate_commit_label, parallel_commits,
    );
    if let Some(v) = gg.commit_step.take() {
        config.layout.gitgraph.commit_step = v;
        commit_step_set = true;
    }
    take_set!(config.layout.gitgraph, gg; layout_offset, default_pos);
    commit_step_set
}

/// Branch spacing and branch label geometry.
fn apply_gitgraph_branch_labels(config: &mut Config, gg: &mut GitGraphConfigFile) {
    take_set!(config.layout.gitgraph, gg;
        branch_spacing, branch_spacing_rotate_extra, branch_label_rotate_extra,
        branch_label_translate_x, branch_label_bg_offset_x, branch_label_bg_offset_y,
        branch_label_bg_pad_x, branch_label_bg_pad_y, branch_label_text_offset_x,
        branch_label_text_offset_y, branch_label_tb_bg_offset_x, branch_label_tb_text_offset_x,
        branch_label_tb_offset_y, branch_label_bt_offset_y, branch_label_corner_radius,
        branch_label_font_size, branch_label_line_height,
    );
}

/// Text scale and commit label geometry.
fn apply_gitgraph_commit_labels(config: &mut Config, gg: &mut GitGraphConfigFile) {
    take_set!(config.layout.gitgraph, gg;
        text_width_scale, commit_label_font_size, commit_label_line_height, commit_label_offset_y,
        commit_label_bg_offset_y, commit_label_padding, commit_label_bg_opacity,
        commit_label_rotate_angle, commit_label_rotate_translate_x_base,
        commit_label_rotate_translate_x_scale,
    );
    if let Some(v) = gg.commit_label_rotate_translate_x_width_offset.take() {
        config
            .layout
            .gitgraph
            .commit_label_rotate_translate_x_width_offset = v;
    }
    take_set!(config.layout.gitgraph, gg;
        commit_label_rotate_translate_y_base, commit_label_rotate_translate_y_scale,
        commit_label_tb_text_extra, commit_label_tb_bg_extra, commit_label_tb_text_offset_y,
        commit_label_tb_bg_offset_y,
    );
}

/// Tag label geometry.
fn apply_gitgraph_tags(config: &mut Config, gg: &mut GitGraphConfigFile) {
    take_set!(config.layout.gitgraph, gg;
        tag_label_font_size, tag_label_line_height, tag_text_offset_y, tag_polygon_offset_y,
        tag_spacing_y, tag_padding_x, tag_padding_y, tag_hole_radius, tag_rotate_translate,
        tag_text_rotate_translate, tag_rotate_angle, tag_text_offset_x_tb, tag_text_offset_y_tb,
    );
}

/// Arrow, lane, commit marker, cherry-pick and stroke settings.
fn apply_gitgraph_shapes_and_strokes(config: &mut Config, gg: &mut GitGraphConfigFile) {
    take_set!(config.layout.gitgraph, gg;
        arrow_reroute_radius, arrow_radius, lane_spacing, lane_max_depth, commit_radius,
        merge_radius_outer, merge_radius_inner, highlight_outer_size, highlight_inner_size,
        reverse_cross_size, reverse_stroke_width, cherry_pick_dot_radius, cherry_pick_dot_offset_x,
        cherry_pick_dot_offset_y, cherry_pick_stem_start_offset_y, cherry_pick_stem_end_offset_y,
        cherry_pick_stem_stroke_width, cherry_pick_accent_color, arrow_stroke_width,
        branch_stroke_width, branch_dasharray,
    );
}
