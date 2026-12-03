//! `gitGraph` section of the config file.

use crate::config::GitGraphConfig;
use crate::config::file::GitGraphConfigFile;

pub(in crate::config) fn apply_gitgraph(
    gitgraph: &mut GitGraphConfig,
    mut file: GitGraphConfigFile,
) {
    // `commitSpacing` gives the commit step as spacing minus the layout offset,
    // unless the file gives `commitStep` itself.
    if file.commit_step.is_none()
        && let Some(spacing) = file.commit_spacing
    {
        let layout_offset = file.layout_offset.unwrap_or(gitgraph.layout_offset);
        file.commit_step = Some((spacing - layout_offset).max(1.0));
    }
    // Layout and what to show.
    set_each_if_given!(gitgraph from file:
        diagram_padding,
        title_top_margin,
        use_max_width,
        main_branch_name,
        main_branch_order,
        show_commit_label,
        show_branches,
        rotate_commit_label,
        parallel_commits,
        commit_step,
        layout_offset,
        default_pos,
    );
    // Branch spacing and branch labels.
    set_each_if_given!(gitgraph from file:
        branch_spacing,
        branch_spacing_rotate_extra,
        branch_label_rotate_extra,
        branch_label_translate_x,
        branch_label_bg_offset_x,
        branch_label_bg_offset_y,
        branch_label_bg_pad_x,
        branch_label_bg_pad_y,
        branch_label_text_offset_x,
        branch_label_text_offset_y,
        branch_label_tb_bg_offset_x,
        branch_label_tb_text_offset_x,
        branch_label_tb_offset_y,
        branch_label_bt_offset_y,
        branch_label_corner_radius,
        branch_label_font_size,
        branch_label_line_height,
    );
    // Commit labels.
    set_each_if_given!(gitgraph from file:
        text_width_scale,
        commit_label_font_size,
        commit_label_line_height,
        commit_label_offset_y,
        commit_label_bg_offset_y,
        commit_label_padding,
        commit_label_bg_opacity,
        commit_label_rotate_angle,
        commit_label_rotate_translate_x_base,
        commit_label_rotate_translate_x_scale,
        commit_label_rotate_translate_x_width_offset,
        commit_label_rotate_translate_y_base,
        commit_label_rotate_translate_y_scale,
        commit_label_tb_text_extra,
        commit_label_tb_bg_extra,
        commit_label_tb_text_offset_y,
        commit_label_tb_bg_offset_y,
    );
    // Tags.
    set_each_if_given!(gitgraph from file:
        tag_label_font_size,
        tag_label_line_height,
        tag_text_offset_y,
        tag_polygon_offset_y,
        tag_spacing_y,
        tag_padding_x,
        tag_padding_y,
        tag_hole_radius,
        tag_rotate_translate,
        tag_text_rotate_translate,
        tag_rotate_angle,
        tag_text_offset_x_tb,
        tag_text_offset_y_tb,
    );
    // Arrows, lanes, commit markers, cherry-picks and strokes.
    set_each_if_given!(gitgraph from file:
        arrow_reroute_radius,
        arrow_radius,
        arrow_stroke_width,
        lane_spacing,
        lane_max_depth,
        branch_stroke_width,
        branch_dasharray,
        commit_radius,
        merge_radius_outer,
        merge_radius_inner,
        highlight_outer_size,
        highlight_inner_size,
        reverse_cross_size,
        reverse_stroke_width,
        cherry_pick_dot_radius,
        cherry_pick_dot_offset_x,
        cherry_pick_dot_offset_y,
        cherry_pick_stem_start_offset_y,
        cherry_pick_stem_end_offset_y,
        cherry_pick_stem_stroke_width,
        cherry_pick_accent_color,
    );
}
