//! `themeVariables` section of the config file.

use super::given::set_if_given;
use crate::config::file::ThemeVariables;
use crate::theme::Theme;

pub(in crate::config) fn apply_theme_variables(theme: &mut Theme, mut file: ThemeVariables) {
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
    set_each_in_order(
        &mut theme.git_colors,
        [
            file.git0, file.git1, file.git2, file.git3, file.git4, file.git5, file.git6, file.git7,
        ],
    );
    set_each_in_order(
        &mut theme.git_inv_colors,
        [
            file.git_inv0,
            file.git_inv1,
            file.git_inv2,
            file.git_inv3,
            file.git_inv4,
            file.git_inv5,
            file.git_inv6,
            file.git_inv7,
        ],
    );
    set_each_in_order(
        &mut theme.git_branch_label_colors,
        [
            file.git_branch_label0,
            file.git_branch_label1,
            file.git_branch_label2,
            file.git_branch_label3,
            file.git_branch_label4,
            file.git_branch_label5,
            file.git_branch_label6,
            file.git_branch_label7,
        ],
    );
    set_each_in_order(
        &mut theme.pie_colors,
        [
            file.pie1, file.pie2, file.pie3, file.pie4, file.pie5, file.pie6, file.pie7, file.pie8,
            file.pie9, file.pie10, file.pie11, file.pie12,
        ],
    );
}

/// Sets each color in the list to the matching given value; a color whose
/// value is not given keeps its default.
fn set_each_in_order<const N: usize>(colors: &mut [String; N], values: [Option<String>; N]) {
    for (color, value) in colors.iter_mut().zip(values) {
        set_if_given(color, value);
    }
}
