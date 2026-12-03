//! `themeVariables` section of the config file.

use super::given::set_if_given;
use crate::config::file::ThemeVariables;
use crate::theme::Theme;

pub(super) fn apply_theme_variables(theme: &mut Theme, mut file: ThemeVariables) {
    // Tag labels take the primary border color unless the file sets theirs.
    if file.tag_label_border.is_none() {
        file.tag_label_border = file.primary_border_color.clone();
    }
    // Variables named as in the theme.
    set_each_if_given!(theme from file:
        font_family,
        font_size,
        background,
        primary_color,
        primary_text_color,
        primary_border_color,
        secondary_color,
        tertiary_color,
        line_color,
        text_color,
        edge_label_background,
        cluster_border,
        pie_title_text_size,
        pie_title_text_color,
        pie_section_text_size,
        pie_section_text_color,
        pie_legend_text_size,
        pie_legend_text_color,
        pie_stroke_color,
        pie_stroke_width,
        pie_outer_stroke_color,
        pie_outer_stroke_width,
        pie_opacity,
    );
    // Variables whose theme setting has another name.
    set_each_if_given!(theme from file:
        cluster_background = cluster_bkg,
        sequence_actor_fill = actor_bkg,
        sequence_actor_border = actor_border,
        sequence_actor_line = actor_line,
        sequence_note_fill = note_bkg,
        sequence_note_border = note_border_color,
        sequence_activation_fill = activation_bkg_color,
        sequence_activation_border = activation_border_color,
        git_commit_label_color = commit_label_color,
        git_commit_label_background = commit_label_background,
        git_tag_label_color = tag_label_color,
        git_tag_label_background = tag_label_background,
        git_tag_label_border = tag_label_border,
    );
    // Numbered colors (`git0`..`git7`, `pie1`..`pie12`) fill the color lists in order.
    let git_colors = [
        file.git0.take(),
        file.git1.take(),
        file.git2.take(),
        file.git3.take(),
        file.git4.take(),
        file.git5.take(),
        file.git6.take(),
        file.git7.take(),
    ];
    for (color, value) in theme.git_colors.iter_mut().zip(git_colors) {
        set_if_given(color, value);
    }
    let git_inv_colors = [
        file.git_inv0.take(),
        file.git_inv1.take(),
        file.git_inv2.take(),
        file.git_inv3.take(),
        file.git_inv4.take(),
        file.git_inv5.take(),
        file.git_inv6.take(),
        file.git_inv7.take(),
    ];
    for (color, value) in theme.git_inv_colors.iter_mut().zip(git_inv_colors) {
        set_if_given(color, value);
    }
    let git_branch_label_colors = [
        file.git_branch_label0.take(),
        file.git_branch_label1.take(),
        file.git_branch_label2.take(),
        file.git_branch_label3.take(),
        file.git_branch_label4.take(),
        file.git_branch_label5.take(),
        file.git_branch_label6.take(),
        file.git_branch_label7.take(),
    ];
    for (color, value) in theme
        .git_branch_label_colors
        .iter_mut()
        .zip(git_branch_label_colors)
    {
        set_if_given(color, value);
    }
    let pie_colors = [
        file.pie1.take(),
        file.pie2.take(),
        file.pie3.take(),
        file.pie4.take(),
        file.pie5.take(),
        file.pie6.take(),
        file.pie7.take(),
        file.pie8.take(),
        file.pie9.take(),
        file.pie10.take(),
        file.pie11.take(),
        file.pie12.take(),
    ];
    for (color, value) in theme.pie_colors.iter_mut().zip(pie_colors) {
        set_if_given(color, value);
    }
}
