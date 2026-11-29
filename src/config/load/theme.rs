//! `themeVariables` section of the config file.

use crate::config::Config;
use crate::config::file::ThemeVariables;

pub(super) fn apply_theme_variables(config: &mut Config, vars: ThemeVariables) {
    let tag_label_border_explicit = vars.tag_label_border.is_some();
    let primary_border_override = vars.primary_border_color.clone();
    if let Some(v) = vars.font_family {
        config.theme.font_family = v;
    }
    if let Some(v) = vars.font_size {
        config.theme.font_size = v;
    }
    if let Some(v) = vars.primary_color {
        config.theme.primary_color = v;
    }
    if let Some(v) = vars.primary_text_color {
        config.theme.primary_text_color = v;
    }
    if let Some(v) = vars.primary_border_color {
        config.theme.primary_border_color = v;
    }
    if let Some(v) = vars.line_color {
        config.theme.line_color = v;
    }
    if let Some(v) = vars.secondary_color {
        config.theme.secondary_color = v;
    }
    if let Some(v) = vars.tertiary_color {
        config.theme.tertiary_color = v;
    }
    if let Some(v) = vars.text_color {
        config.theme.text_color = v;
    }
    if let Some(v) = vars.edge_label_background {
        config.theme.edge_label_background = v;
    }
    if let Some(v) = vars.cluster_bkg {
        config.theme.cluster_background = v;
    }
    if let Some(v) = vars.cluster_border {
        config.theme.cluster_border = v;
    }
    if let Some(v) = vars.background {
        config.theme.background = v;
    }
    if let Some(v) = vars.actor_bkg {
        config.theme.sequence_actor_fill = v;
    }
    if let Some(v) = vars.actor_border {
        config.theme.sequence_actor_border = v;
    }
    if let Some(v) = vars.actor_line {
        config.theme.sequence_actor_line = v;
    }
    if let Some(v) = vars.note_bkg {
        config.theme.sequence_note_fill = v;
    }
    if let Some(v) = vars.note_border_color {
        config.theme.sequence_note_border = v;
    }
    if let Some(v) = vars.activation_bkg_color {
        config.theme.sequence_activation_fill = v;
    }
    if let Some(v) = vars.activation_border_color {
        config.theme.sequence_activation_border = v;
    }
    if let Some(v) = vars.git0 {
        config.theme.git_colors[0] = v;
    }
    if let Some(v) = vars.git1 {
        config.theme.git_colors[1] = v;
    }
    if let Some(v) = vars.git2 {
        config.theme.git_colors[2] = v;
    }
    if let Some(v) = vars.git3 {
        config.theme.git_colors[3] = v;
    }
    if let Some(v) = vars.git4 {
        config.theme.git_colors[4] = v;
    }
    if let Some(v) = vars.git5 {
        config.theme.git_colors[5] = v;
    }
    if let Some(v) = vars.git6 {
        config.theme.git_colors[6] = v;
    }
    if let Some(v) = vars.git7 {
        config.theme.git_colors[7] = v;
    }
    if let Some(v) = vars.git_inv0 {
        config.theme.git_inv_colors[0] = v;
    }
    if let Some(v) = vars.git_inv1 {
        config.theme.git_inv_colors[1] = v;
    }
    if let Some(v) = vars.git_inv2 {
        config.theme.git_inv_colors[2] = v;
    }
    if let Some(v) = vars.git_inv3 {
        config.theme.git_inv_colors[3] = v;
    }
    if let Some(v) = vars.git_inv4 {
        config.theme.git_inv_colors[4] = v;
    }
    if let Some(v) = vars.git_inv5 {
        config.theme.git_inv_colors[5] = v;
    }
    if let Some(v) = vars.git_inv6 {
        config.theme.git_inv_colors[6] = v;
    }
    if let Some(v) = vars.git_inv7 {
        config.theme.git_inv_colors[7] = v;
    }
    if let Some(v) = vars.git_branch_label0 {
        config.theme.git_branch_label_colors[0] = v;
    }
    if let Some(v) = vars.git_branch_label1 {
        config.theme.git_branch_label_colors[1] = v;
    }
    if let Some(v) = vars.git_branch_label2 {
        config.theme.git_branch_label_colors[2] = v;
    }
    if let Some(v) = vars.git_branch_label3 {
        config.theme.git_branch_label_colors[3] = v;
    }
    if let Some(v) = vars.git_branch_label4 {
        config.theme.git_branch_label_colors[4] = v;
    }
    if let Some(v) = vars.git_branch_label5 {
        config.theme.git_branch_label_colors[5] = v;
    }
    if let Some(v) = vars.git_branch_label6 {
        config.theme.git_branch_label_colors[6] = v;
    }
    if let Some(v) = vars.git_branch_label7 {
        config.theme.git_branch_label_colors[7] = v;
    }
    if let Some(v) = vars.commit_label_color {
        config.theme.git_commit_label_color = v;
    }
    if let Some(v) = vars.commit_label_background {
        config.theme.git_commit_label_background = v;
    }
    if let Some(v) = vars.tag_label_color {
        config.theme.git_tag_label_color = v;
    }
    if let Some(v) = vars.tag_label_background {
        config.theme.git_tag_label_background = v;
    }
    if let Some(v) = vars.tag_label_border {
        config.theme.git_tag_label_border = v;
    }
    if !tag_label_border_explicit && primary_border_override.is_some() {
        config.theme.git_tag_label_border = config.theme.primary_border_color.clone();
    }
    if let Some(v) = vars.pie1 {
        config.theme.pie_colors[0] = v;
    }
    if let Some(v) = vars.pie2 {
        config.theme.pie_colors[1] = v;
    }
    if let Some(v) = vars.pie3 {
        config.theme.pie_colors[2] = v;
    }
    if let Some(v) = vars.pie4 {
        config.theme.pie_colors[3] = v;
    }
    if let Some(v) = vars.pie5 {
        config.theme.pie_colors[4] = v;
    }
    if let Some(v) = vars.pie6 {
        config.theme.pie_colors[5] = v;
    }
    if let Some(v) = vars.pie7 {
        config.theme.pie_colors[6] = v;
    }
    if let Some(v) = vars.pie8 {
        config.theme.pie_colors[7] = v;
    }
    if let Some(v) = vars.pie9 {
        config.theme.pie_colors[8] = v;
    }
    if let Some(v) = vars.pie10 {
        config.theme.pie_colors[9] = v;
    }
    if let Some(v) = vars.pie11 {
        config.theme.pie_colors[10] = v;
    }
    if let Some(v) = vars.pie12 {
        config.theme.pie_colors[11] = v;
    }
    if let Some(v) = vars.pie_title_text_size
        && let Some(size) = v.as_f32()
    {
        config.theme.pie_title_text_size = size;
    }
    if let Some(v) = vars.pie_title_text_color {
        config.theme.pie_title_text_color = v;
    }
    if let Some(v) = vars.pie_section_text_size
        && let Some(size) = v.as_f32()
    {
        config.theme.pie_section_text_size = size;
    }
    if let Some(v) = vars.pie_section_text_color {
        config.theme.pie_section_text_color = v;
    }
    if let Some(v) = vars.pie_legend_text_size
        && let Some(size) = v.as_f32()
    {
        config.theme.pie_legend_text_size = size;
    }
    if let Some(v) = vars.pie_legend_text_color {
        config.theme.pie_legend_text_color = v;
    }
    if let Some(v) = vars.pie_stroke_color {
        config.theme.pie_stroke_color = v;
    }
    if let Some(v) = vars.pie_stroke_width
        && let Some(width) = v.as_f32()
    {
        config.theme.pie_stroke_width = width;
    }
    if let Some(v) = vars.pie_outer_stroke_width
        && let Some(width) = v.as_f32()
    {
        config.theme.pie_outer_stroke_width = width;
    }
    if let Some(v) = vars.pie_outer_stroke_color {
        config.theme.pie_outer_stroke_color = v;
    }
    if let Some(v) = vars.pie_opacity
        && let Some(opacity) = v.as_f32()
    {
        config.theme.pie_opacity = opacity;
    }
}
