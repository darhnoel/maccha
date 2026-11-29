//! `themeVariables` section of the config file.

use crate::config::Config;
use crate::config::file::ThemeVariables;

pub(super) fn apply_theme_variables(config: &mut Config, mut vars: ThemeVariables) {
    let tag_label_border_explicit = vars.tag_label_border.is_some();
    let primary_border_override = vars.primary_border_color.clone();
    apply_theme_base_colors(config, &mut vars);
    apply_theme_sequence_colors(config, &mut vars);
    apply_theme_git_colors(config, &mut vars);
    apply_theme_git_labels(config, &mut vars);
    if !tag_label_border_explicit && primary_border_override.is_some() {
        config.theme.git_tag_label_border = config.theme.primary_border_color.clone();
    }
    apply_theme_pie_colors(config, &mut vars);
    apply_theme_pie_text_and_strokes(config, &mut vars);
}

/// Fonts and base palette.
fn apply_theme_base_colors(config: &mut Config, vars: &mut ThemeVariables) {
    if let Some(v) = vars.font_family.take() {
        config.theme.font_family = v;
    }
    if let Some(v) = vars.font_size.take() {
        config.theme.font_size = v;
    }
    if let Some(v) = vars.primary_color.take() {
        config.theme.primary_color = v;
    }
    if let Some(v) = vars.primary_text_color.take() {
        config.theme.primary_text_color = v;
    }
    if let Some(v) = vars.primary_border_color.take() {
        config.theme.primary_border_color = v;
    }
    if let Some(v) = vars.line_color.take() {
        config.theme.line_color = v;
    }
    if let Some(v) = vars.secondary_color.take() {
        config.theme.secondary_color = v;
    }
    if let Some(v) = vars.tertiary_color.take() {
        config.theme.tertiary_color = v;
    }
    if let Some(v) = vars.text_color.take() {
        config.theme.text_color = v;
    }
    if let Some(v) = vars.edge_label_background.take() {
        config.theme.edge_label_background = v;
    }
    if let Some(v) = vars.cluster_bkg.take() {
        config.theme.cluster_background = v;
    }
    if let Some(v) = vars.cluster_border.take() {
        config.theme.cluster_border = v;
    }
    if let Some(v) = vars.background.take() {
        config.theme.background = v;
    }
}

/// Sequence diagram actor, note and activation colors.
fn apply_theme_sequence_colors(config: &mut Config, vars: &mut ThemeVariables) {
    if let Some(v) = vars.actor_bkg.take() {
        config.theme.sequence_actor_fill = v;
    }
    if let Some(v) = vars.actor_border.take() {
        config.theme.sequence_actor_border = v;
    }
    if let Some(v) = vars.actor_line.take() {
        config.theme.sequence_actor_line = v;
    }
    if let Some(v) = vars.note_bkg.take() {
        config.theme.sequence_note_fill = v;
    }
    if let Some(v) = vars.note_border_color.take() {
        config.theme.sequence_note_border = v;
    }
    if let Some(v) = vars.activation_bkg_color.take() {
        config.theme.sequence_activation_fill = v;
    }
    if let Some(v) = vars.activation_border_color.take() {
        config.theme.sequence_activation_border = v;
    }
}

/// Git branch, inverse and branch-label color slots.
fn apply_theme_git_colors(config: &mut Config, vars: &mut ThemeVariables) {
    if let Some(v) = vars.git0.take() {
        config.theme.git_colors[0] = v;
    }
    if let Some(v) = vars.git1.take() {
        config.theme.git_colors[1] = v;
    }
    if let Some(v) = vars.git2.take() {
        config.theme.git_colors[2] = v;
    }
    if let Some(v) = vars.git3.take() {
        config.theme.git_colors[3] = v;
    }
    if let Some(v) = vars.git4.take() {
        config.theme.git_colors[4] = v;
    }
    if let Some(v) = vars.git5.take() {
        config.theme.git_colors[5] = v;
    }
    if let Some(v) = vars.git6.take() {
        config.theme.git_colors[6] = v;
    }
    if let Some(v) = vars.git7.take() {
        config.theme.git_colors[7] = v;
    }
    if let Some(v) = vars.git_inv0.take() {
        config.theme.git_inv_colors[0] = v;
    }
    if let Some(v) = vars.git_inv1.take() {
        config.theme.git_inv_colors[1] = v;
    }
    if let Some(v) = vars.git_inv2.take() {
        config.theme.git_inv_colors[2] = v;
    }
    if let Some(v) = vars.git_inv3.take() {
        config.theme.git_inv_colors[3] = v;
    }
    if let Some(v) = vars.git_inv4.take() {
        config.theme.git_inv_colors[4] = v;
    }
    if let Some(v) = vars.git_inv5.take() {
        config.theme.git_inv_colors[5] = v;
    }
    if let Some(v) = vars.git_inv6.take() {
        config.theme.git_inv_colors[6] = v;
    }
    if let Some(v) = vars.git_inv7.take() {
        config.theme.git_inv_colors[7] = v;
    }
    if let Some(v) = vars.git_branch_label0.take() {
        config.theme.git_branch_label_colors[0] = v;
    }
    if let Some(v) = vars.git_branch_label1.take() {
        config.theme.git_branch_label_colors[1] = v;
    }
    if let Some(v) = vars.git_branch_label2.take() {
        config.theme.git_branch_label_colors[2] = v;
    }
    if let Some(v) = vars.git_branch_label3.take() {
        config.theme.git_branch_label_colors[3] = v;
    }
    if let Some(v) = vars.git_branch_label4.take() {
        config.theme.git_branch_label_colors[4] = v;
    }
    if let Some(v) = vars.git_branch_label5.take() {
        config.theme.git_branch_label_colors[5] = v;
    }
    if let Some(v) = vars.git_branch_label6.take() {
        config.theme.git_branch_label_colors[6] = v;
    }
    if let Some(v) = vars.git_branch_label7.take() {
        config.theme.git_branch_label_colors[7] = v;
    }
}

/// Git commit and tag label colors.
fn apply_theme_git_labels(config: &mut Config, vars: &mut ThemeVariables) {
    if let Some(v) = vars.commit_label_color.take() {
        config.theme.git_commit_label_color = v;
    }
    if let Some(v) = vars.commit_label_background.take() {
        config.theme.git_commit_label_background = v;
    }
    if let Some(v) = vars.tag_label_color.take() {
        config.theme.git_tag_label_color = v;
    }
    if let Some(v) = vars.tag_label_background.take() {
        config.theme.git_tag_label_background = v;
    }
    if let Some(v) = vars.tag_label_border.take() {
        config.theme.git_tag_label_border = v;
    }
}

/// Pie slice colors.
fn apply_theme_pie_colors(config: &mut Config, vars: &mut ThemeVariables) {
    if let Some(v) = vars.pie1.take() {
        config.theme.pie_colors[0] = v;
    }
    if let Some(v) = vars.pie2.take() {
        config.theme.pie_colors[1] = v;
    }
    if let Some(v) = vars.pie3.take() {
        config.theme.pie_colors[2] = v;
    }
    if let Some(v) = vars.pie4.take() {
        config.theme.pie_colors[3] = v;
    }
    if let Some(v) = vars.pie5.take() {
        config.theme.pie_colors[4] = v;
    }
    if let Some(v) = vars.pie6.take() {
        config.theme.pie_colors[5] = v;
    }
    if let Some(v) = vars.pie7.take() {
        config.theme.pie_colors[6] = v;
    }
    if let Some(v) = vars.pie8.take() {
        config.theme.pie_colors[7] = v;
    }
    if let Some(v) = vars.pie9.take() {
        config.theme.pie_colors[8] = v;
    }
    if let Some(v) = vars.pie10.take() {
        config.theme.pie_colors[9] = v;
    }
    if let Some(v) = vars.pie11.take() {
        config.theme.pie_colors[10] = v;
    }
    if let Some(v) = vars.pie12.take() {
        config.theme.pie_colors[11] = v;
    }
}

/// Pie text, stroke and opacity settings.
fn apply_theme_pie_text_and_strokes(config: &mut Config, vars: &mut ThemeVariables) {
    if let Some(v) = vars.pie_title_text_size.take()
        && let Some(size) = v.as_f32()
    {
        config.theme.pie_title_text_size = size;
    }
    if let Some(v) = vars.pie_title_text_color.take() {
        config.theme.pie_title_text_color = v;
    }
    if let Some(v) = vars.pie_section_text_size.take()
        && let Some(size) = v.as_f32()
    {
        config.theme.pie_section_text_size = size;
    }
    if let Some(v) = vars.pie_section_text_color.take() {
        config.theme.pie_section_text_color = v;
    }
    if let Some(v) = vars.pie_legend_text_size.take()
        && let Some(size) = v.as_f32()
    {
        config.theme.pie_legend_text_size = size;
    }
    if let Some(v) = vars.pie_legend_text_color.take() {
        config.theme.pie_legend_text_color = v;
    }
    if let Some(v) = vars.pie_stroke_color.take() {
        config.theme.pie_stroke_color = v;
    }
    if let Some(v) = vars.pie_stroke_width.take()
        && let Some(width) = v.as_f32()
    {
        config.theme.pie_stroke_width = width;
    }
    if let Some(v) = vars.pie_outer_stroke_width.take()
        && let Some(width) = v.as_f32()
    {
        config.theme.pie_outer_stroke_width = width;
    }
    if let Some(v) = vars.pie_outer_stroke_color.take() {
        config.theme.pie_outer_stroke_color = v;
    }
    if let Some(v) = vars.pie_opacity.take()
        && let Some(opacity) = v.as_f32()
    {
        config.theme.pie_opacity = opacity;
    }
}
