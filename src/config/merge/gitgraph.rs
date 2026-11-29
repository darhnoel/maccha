//! `merge_init_config` helper for the `gitGraph` section.

use crate::config::Config;

/// Apply the `gitGraph` section of an init directive.
pub(super) fn merge_gitgraph(config: &mut Config, init: &serde_json::Value) {
    if let Some(gitgraph) = init.get("gitGraph") {
        let mut commit_step_set = false;
        if let Some(val) = gitgraph.get("diagramPadding").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.diagram_padding = val as f32;
        }
        if let Some(val) = gitgraph.get("titleTopMargin").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.title_top_margin = val as f32;
        }
        if let Some(val) = gitgraph.get("useMaxWidth").and_then(|v| v.as_bool()) {
            config.layout.gitgraph.use_max_width = val;
        }
        if let Some(val) = gitgraph.get("mainBranchName").and_then(|v| v.as_str()) {
            config.layout.gitgraph.main_branch_name = val.to_string();
        }
        if let Some(val) = gitgraph.get("mainBranchOrder").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.main_branch_order = val as f32;
        }
        if let Some(val) = gitgraph.get("showCommitLabel").and_then(|v| v.as_bool()) {
            config.layout.gitgraph.show_commit_label = val;
        }
        if let Some(val) = gitgraph.get("showBranches").and_then(|v| v.as_bool()) {
            config.layout.gitgraph.show_branches = val;
        }
        if let Some(val) = gitgraph.get("rotateCommitLabel").and_then(|v| v.as_bool()) {
            config.layout.gitgraph.rotate_commit_label = val;
        }
        if let Some(val) = gitgraph.get("parallelCommits").and_then(|v| v.as_bool()) {
            config.layout.gitgraph.parallel_commits = val;
        }
        if let Some(val) = gitgraph.get("commitStep").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.commit_step = val as f32;
            commit_step_set = true;
        }
        if let Some(val) = gitgraph.get("layoutOffset").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.layout_offset = val as f32;
        }
        if let Some(val) = gitgraph.get("defaultPos").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.default_pos = val as f32;
        }
        if let Some(val) = gitgraph.get("branchSpacing").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.branch_spacing = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchSpacingRotateExtra")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_spacing_rotate_extra = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelRotateExtra")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_rotate_extra = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelTranslateX")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_translate_x = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelBgOffsetX")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_bg_offset_x = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelBgOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_bg_offset_y = val as f32;
        }
        if let Some(val) = gitgraph.get("branchLabelBgPadX").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.branch_label_bg_pad_x = val as f32;
        }
        if let Some(val) = gitgraph.get("branchLabelBgPadY").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.branch_label_bg_pad_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelTextOffsetX")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_text_offset_x = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelTextOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_text_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelTbBgOffsetX")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_tb_bg_offset_x = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelTbTextOffsetX")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_tb_text_offset_x = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelTbOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_tb_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelBtOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_bt_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelCornerRadius")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_corner_radius = val as f32;
        }
        if let Some(val) = gitgraph.get("branchLabelFontSize").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.branch_label_font_size = val as f32;
        }
        if let Some(val) = gitgraph
            .get("branchLabelLineHeight")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.branch_label_line_height = val as f32;
        }
        if let Some(val) = gitgraph.get("textWidthScale").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.text_width_scale = val as f32;
        }
        if let Some(val) = gitgraph.get("commitLabelFontSize").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.commit_label_font_size = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelLineHeight")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_line_height = val as f32;
        }
        if let Some(val) = gitgraph.get("commitLabelOffsetY").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.commit_label_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelBgOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_bg_offset_y = val as f32;
        }
        if let Some(val) = gitgraph.get("commitLabelPadding").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.commit_label_padding = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelBgOpacity")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_bg_opacity = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelRotateAngle")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_rotate_angle = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelRotateTranslateXBase")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_rotate_translate_x_base = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelRotateTranslateXScale")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_rotate_translate_x_scale = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelRotateTranslateXWidthOffset")
            .and_then(|v| v.as_f64())
        {
            config
                .layout
                .gitgraph
                .commit_label_rotate_translate_x_width_offset = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelRotateTranslateYBase")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_rotate_translate_y_base = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelRotateTranslateYScale")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_rotate_translate_y_scale = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelTbTextExtra")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_tb_text_extra = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelTbBgExtra")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_tb_bg_extra = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelTbTextOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_tb_text_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("commitLabelTbBgOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.commit_label_tb_bg_offset_y = val as f32;
        }
        if let Some(val) = gitgraph.get("tagLabelFontSize").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_label_font_size = val as f32;
        }
        if let Some(val) = gitgraph.get("tagLabelLineHeight").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_label_line_height = val as f32;
        }
        if let Some(val) = gitgraph.get("tagTextOffsetY").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_text_offset_y = val as f32;
        }
        if let Some(val) = gitgraph.get("tagPolygonOffsetY").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_polygon_offset_y = val as f32;
        }
        if let Some(val) = gitgraph.get("tagSpacingY").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_spacing_y = val as f32;
        }
        if let Some(val) = gitgraph.get("tagPaddingX").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_padding_x = val as f32;
        }
        if let Some(val) = gitgraph.get("tagPaddingY").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_padding_y = val as f32;
        }
        if let Some(val) = gitgraph.get("tagHoleRadius").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_hole_radius = val as f32;
        }
        if let Some(val) = gitgraph.get("tagRotateTranslate").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_rotate_translate = val as f32;
        }
        if let Some(val) = gitgraph
            .get("tagTextRotateTranslate")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.tag_text_rotate_translate = val as f32;
        }
        if let Some(val) = gitgraph.get("tagRotateAngle").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_rotate_angle = val as f32;
        }
        if let Some(val) = gitgraph.get("tagTextOffsetXTb").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_text_offset_x_tb = val as f32;
        }
        if let Some(val) = gitgraph.get("tagTextOffsetYTb").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.tag_text_offset_y_tb = val as f32;
        }
        if let Some(val) = gitgraph.get("arrowRerouteRadius").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.arrow_reroute_radius = val as f32;
        }
        if let Some(val) = gitgraph.get("arrowRadius").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.arrow_radius = val as f32;
        }
        if let Some(val) = gitgraph.get("laneSpacing").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.lane_spacing = val as f32;
        }
        if let Some(val) = gitgraph.get("laneMaxDepth").and_then(|v| v.as_u64()) {
            config.layout.gitgraph.lane_max_depth = val as usize;
        }
        if let Some(val) = gitgraph.get("commitRadius").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.commit_radius = val as f32;
        }
        if let Some(val) = gitgraph.get("mergeRadiusOuter").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.merge_radius_outer = val as f32;
        }
        if let Some(val) = gitgraph.get("mergeRadiusInner").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.merge_radius_inner = val as f32;
        }
        if let Some(val) = gitgraph.get("highlightOuterSize").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.highlight_outer_size = val as f32;
        }
        if let Some(val) = gitgraph.get("highlightInnerSize").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.highlight_inner_size = val as f32;
        }
        if let Some(val) = gitgraph.get("reverseCrossSize").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.reverse_cross_size = val as f32;
        }
        if let Some(val) = gitgraph.get("reverseStrokeWidth").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.reverse_stroke_width = val as f32;
        }
        if let Some(val) = gitgraph.get("cherryPickDotRadius").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.cherry_pick_dot_radius = val as f32;
        }
        if let Some(val) = gitgraph
            .get("cherryPickDotOffsetX")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.cherry_pick_dot_offset_x = val as f32;
        }
        if let Some(val) = gitgraph
            .get("cherryPickDotOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.cherry_pick_dot_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("cherryPickStemStartOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.cherry_pick_stem_start_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("cherryPickStemEndOffsetY")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.cherry_pick_stem_end_offset_y = val as f32;
        }
        if let Some(val) = gitgraph
            .get("cherryPickStemStrokeWidth")
            .and_then(|v| v.as_f64())
        {
            config.layout.gitgraph.cherry_pick_stem_stroke_width = val as f32;
        }
        if let Some(val) = gitgraph
            .get("cherryPickAccentColor")
            .and_then(|v| v.as_str())
        {
            config.layout.gitgraph.cherry_pick_accent_color = val.to_string();
        }
        if let Some(val) = gitgraph.get("arrowStrokeWidth").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.arrow_stroke_width = val as f32;
        }
        if let Some(val) = gitgraph.get("branchStrokeWidth").and_then(|v| v.as_f64()) {
            config.layout.gitgraph.branch_stroke_width = val as f32;
        }
        if let Some(val) = gitgraph.get("branchDasharray").and_then(|v| v.as_str()) {
            config.layout.gitgraph.branch_dasharray = val.to_string();
        }
        if let Some(val) = gitgraph.get("commitSpacing").and_then(|v| v.as_f64())
            && !commit_step_set
        {
            let step = (val as f32 - config.layout.gitgraph.layout_offset).max(1.0);
            config.layout.gitgraph.commit_step = step;
        }
    }
}
