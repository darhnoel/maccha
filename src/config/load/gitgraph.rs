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
    if let Some(v) = gg.diagram_padding.take() {
        config.layout.gitgraph.diagram_padding = v;
    }
    if let Some(v) = gg.title_top_margin.take() {
        config.layout.gitgraph.title_top_margin = v;
    }
    if let Some(v) = gg.use_max_width.take() {
        config.layout.gitgraph.use_max_width = v;
    }
    if let Some(v) = gg.main_branch_name.take() {
        config.layout.gitgraph.main_branch_name = v;
    }
    if let Some(v) = gg.main_branch_order.take() {
        config.layout.gitgraph.main_branch_order = v;
    }
    if let Some(v) = gg.show_commit_label.take() {
        config.layout.gitgraph.show_commit_label = v;
    }
    if let Some(v) = gg.show_branches.take() {
        config.layout.gitgraph.show_branches = v;
    }
    if let Some(v) = gg.rotate_commit_label.take() {
        config.layout.gitgraph.rotate_commit_label = v;
    }
    if let Some(v) = gg.parallel_commits.take() {
        config.layout.gitgraph.parallel_commits = v;
    }
    if let Some(v) = gg.commit_step.take() {
        config.layout.gitgraph.commit_step = v;
        commit_step_set = true;
    }
    if let Some(v) = gg.layout_offset.take() {
        config.layout.gitgraph.layout_offset = v;
    }
    if let Some(v) = gg.default_pos.take() {
        config.layout.gitgraph.default_pos = v;
    }
    commit_step_set
}

/// Branch spacing and branch label geometry.
fn apply_gitgraph_branch_labels(config: &mut Config, gg: &mut GitGraphConfigFile) {
    if let Some(v) = gg.branch_spacing.take() {
        config.layout.gitgraph.branch_spacing = v;
    }
    if let Some(v) = gg.branch_spacing_rotate_extra.take() {
        config.layout.gitgraph.branch_spacing_rotate_extra = v;
    }
    if let Some(v) = gg.branch_label_rotate_extra.take() {
        config.layout.gitgraph.branch_label_rotate_extra = v;
    }
    if let Some(v) = gg.branch_label_translate_x.take() {
        config.layout.gitgraph.branch_label_translate_x = v;
    }
    if let Some(v) = gg.branch_label_bg_offset_x.take() {
        config.layout.gitgraph.branch_label_bg_offset_x = v;
    }
    if let Some(v) = gg.branch_label_bg_offset_y.take() {
        config.layout.gitgraph.branch_label_bg_offset_y = v;
    }
    if let Some(v) = gg.branch_label_bg_pad_x.take() {
        config.layout.gitgraph.branch_label_bg_pad_x = v;
    }
    if let Some(v) = gg.branch_label_bg_pad_y.take() {
        config.layout.gitgraph.branch_label_bg_pad_y = v;
    }
    if let Some(v) = gg.branch_label_text_offset_x.take() {
        config.layout.gitgraph.branch_label_text_offset_x = v;
    }
    if let Some(v) = gg.branch_label_text_offset_y.take() {
        config.layout.gitgraph.branch_label_text_offset_y = v;
    }
    if let Some(v) = gg.branch_label_tb_bg_offset_x.take() {
        config.layout.gitgraph.branch_label_tb_bg_offset_x = v;
    }
    if let Some(v) = gg.branch_label_tb_text_offset_x.take() {
        config.layout.gitgraph.branch_label_tb_text_offset_x = v;
    }
    if let Some(v) = gg.branch_label_tb_offset_y.take() {
        config.layout.gitgraph.branch_label_tb_offset_y = v;
    }
    if let Some(v) = gg.branch_label_bt_offset_y.take() {
        config.layout.gitgraph.branch_label_bt_offset_y = v;
    }
    if let Some(v) = gg.branch_label_corner_radius.take() {
        config.layout.gitgraph.branch_label_corner_radius = v;
    }
    if let Some(v) = gg.branch_label_font_size.take() {
        config.layout.gitgraph.branch_label_font_size = v;
    }
    if let Some(v) = gg.branch_label_line_height.take() {
        config.layout.gitgraph.branch_label_line_height = v;
    }
}

/// Text scale and commit label geometry.
fn apply_gitgraph_commit_labels(config: &mut Config, gg: &mut GitGraphConfigFile) {
    if let Some(v) = gg.text_width_scale.take() {
        config.layout.gitgraph.text_width_scale = v;
    }
    if let Some(v) = gg.commit_label_font_size.take() {
        config.layout.gitgraph.commit_label_font_size = v;
    }
    if let Some(v) = gg.commit_label_line_height.take() {
        config.layout.gitgraph.commit_label_line_height = v;
    }
    if let Some(v) = gg.commit_label_offset_y.take() {
        config.layout.gitgraph.commit_label_offset_y = v;
    }
    if let Some(v) = gg.commit_label_bg_offset_y.take() {
        config.layout.gitgraph.commit_label_bg_offset_y = v;
    }
    if let Some(v) = gg.commit_label_padding.take() {
        config.layout.gitgraph.commit_label_padding = v;
    }
    if let Some(v) = gg.commit_label_bg_opacity.take() {
        config.layout.gitgraph.commit_label_bg_opacity = v;
    }
    if let Some(v) = gg.commit_label_rotate_angle.take() {
        config.layout.gitgraph.commit_label_rotate_angle = v;
    }
    if let Some(v) = gg.commit_label_rotate_translate_x_base.take() {
        config.layout.gitgraph.commit_label_rotate_translate_x_base = v;
    }
    if let Some(v) = gg.commit_label_rotate_translate_x_scale.take() {
        config.layout.gitgraph.commit_label_rotate_translate_x_scale = v;
    }
    if let Some(v) = gg.commit_label_rotate_translate_x_width_offset.take() {
        config
            .layout
            .gitgraph
            .commit_label_rotate_translate_x_width_offset = v;
    }
    if let Some(v) = gg.commit_label_rotate_translate_y_base.take() {
        config.layout.gitgraph.commit_label_rotate_translate_y_base = v;
    }
    if let Some(v) = gg.commit_label_rotate_translate_y_scale.take() {
        config.layout.gitgraph.commit_label_rotate_translate_y_scale = v;
    }
    if let Some(v) = gg.commit_label_tb_text_extra.take() {
        config.layout.gitgraph.commit_label_tb_text_extra = v;
    }
    if let Some(v) = gg.commit_label_tb_bg_extra.take() {
        config.layout.gitgraph.commit_label_tb_bg_extra = v;
    }
    if let Some(v) = gg.commit_label_tb_text_offset_y.take() {
        config.layout.gitgraph.commit_label_tb_text_offset_y = v;
    }
    if let Some(v) = gg.commit_label_tb_bg_offset_y.take() {
        config.layout.gitgraph.commit_label_tb_bg_offset_y = v;
    }
}

/// Tag label geometry.
fn apply_gitgraph_tags(config: &mut Config, gg: &mut GitGraphConfigFile) {
    if let Some(v) = gg.tag_label_font_size.take() {
        config.layout.gitgraph.tag_label_font_size = v;
    }
    if let Some(v) = gg.tag_label_line_height.take() {
        config.layout.gitgraph.tag_label_line_height = v;
    }
    if let Some(v) = gg.tag_text_offset_y.take() {
        config.layout.gitgraph.tag_text_offset_y = v;
    }
    if let Some(v) = gg.tag_polygon_offset_y.take() {
        config.layout.gitgraph.tag_polygon_offset_y = v;
    }
    if let Some(v) = gg.tag_spacing_y.take() {
        config.layout.gitgraph.tag_spacing_y = v;
    }
    if let Some(v) = gg.tag_padding_x.take() {
        config.layout.gitgraph.tag_padding_x = v;
    }
    if let Some(v) = gg.tag_padding_y.take() {
        config.layout.gitgraph.tag_padding_y = v;
    }
    if let Some(v) = gg.tag_hole_radius.take() {
        config.layout.gitgraph.tag_hole_radius = v;
    }
    if let Some(v) = gg.tag_rotate_translate.take() {
        config.layout.gitgraph.tag_rotate_translate = v;
    }
    if let Some(v) = gg.tag_text_rotate_translate.take() {
        config.layout.gitgraph.tag_text_rotate_translate = v;
    }
    if let Some(v) = gg.tag_rotate_angle.take() {
        config.layout.gitgraph.tag_rotate_angle = v;
    }
    if let Some(v) = gg.tag_text_offset_x_tb.take() {
        config.layout.gitgraph.tag_text_offset_x_tb = v;
    }
    if let Some(v) = gg.tag_text_offset_y_tb.take() {
        config.layout.gitgraph.tag_text_offset_y_tb = v;
    }
}

/// Arrow, lane, commit marker, cherry-pick and stroke settings.
fn apply_gitgraph_shapes_and_strokes(config: &mut Config, gg: &mut GitGraphConfigFile) {
    if let Some(v) = gg.arrow_reroute_radius.take() {
        config.layout.gitgraph.arrow_reroute_radius = v;
    }
    if let Some(v) = gg.arrow_radius.take() {
        config.layout.gitgraph.arrow_radius = v;
    }
    if let Some(v) = gg.lane_spacing.take() {
        config.layout.gitgraph.lane_spacing = v;
    }
    if let Some(v) = gg.lane_max_depth.take() {
        config.layout.gitgraph.lane_max_depth = v;
    }
    if let Some(v) = gg.commit_radius.take() {
        config.layout.gitgraph.commit_radius = v;
    }
    if let Some(v) = gg.merge_radius_outer.take() {
        config.layout.gitgraph.merge_radius_outer = v;
    }
    if let Some(v) = gg.merge_radius_inner.take() {
        config.layout.gitgraph.merge_radius_inner = v;
    }
    if let Some(v) = gg.highlight_outer_size.take() {
        config.layout.gitgraph.highlight_outer_size = v;
    }
    if let Some(v) = gg.highlight_inner_size.take() {
        config.layout.gitgraph.highlight_inner_size = v;
    }
    if let Some(v) = gg.reverse_cross_size.take() {
        config.layout.gitgraph.reverse_cross_size = v;
    }
    if let Some(v) = gg.reverse_stroke_width.take() {
        config.layout.gitgraph.reverse_stroke_width = v;
    }
    if let Some(v) = gg.cherry_pick_dot_radius.take() {
        config.layout.gitgraph.cherry_pick_dot_radius = v;
    }
    if let Some(v) = gg.cherry_pick_dot_offset_x.take() {
        config.layout.gitgraph.cherry_pick_dot_offset_x = v;
    }
    if let Some(v) = gg.cherry_pick_dot_offset_y.take() {
        config.layout.gitgraph.cherry_pick_dot_offset_y = v;
    }
    if let Some(v) = gg.cherry_pick_stem_start_offset_y.take() {
        config.layout.gitgraph.cherry_pick_stem_start_offset_y = v;
    }
    if let Some(v) = gg.cherry_pick_stem_end_offset_y.take() {
        config.layout.gitgraph.cherry_pick_stem_end_offset_y = v;
    }
    if let Some(v) = gg.cherry_pick_stem_stroke_width.take() {
        config.layout.gitgraph.cherry_pick_stem_stroke_width = v;
    }
    if let Some(v) = gg.cherry_pick_accent_color.take() {
        config.layout.gitgraph.cherry_pick_accent_color = v;
    }
    if let Some(v) = gg.arrow_stroke_width.take() {
        config.layout.gitgraph.arrow_stroke_width = v;
    }
    if let Some(v) = gg.branch_stroke_width.take() {
        config.layout.gitgraph.branch_stroke_width = v;
    }
    if let Some(v) = gg.branch_dasharray.take() {
        config.layout.gitgraph.branch_dasharray = v;
    }
}
