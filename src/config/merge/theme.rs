//! `merge_init_config` helpers for the theme preset and `themeVariables`.

use crate::config::Config;

/// Apply the `theme` preset name of an init directive.
pub(super) fn merge_theme(config: &mut Config, init: &serde_json::Value) {
    if let Some(theme_name) = init.get("theme").and_then(|v| v.as_str())
        && let Some(theme) = crate::theme::Theme::from_name(theme_name)
    {
        // A preset replaces the colours, not the configured CSS.
        let theme_css = config.theme.theme_css.take();
        config.theme = theme;
        config.theme.theme_css = theme_css;
    }
}

/// Apply the `themeCSS` of an init directive. A directive is part of the
/// diagram source, which may come from someone other than whoever runs the
/// renderer: its CSS replaces the configured CSS only when it can neither
/// close the `<style>` element nor load a resource. Otherwise it is dropped
/// and the configured CSS stays.
pub(super) fn merge_theme_css(config: &mut Config, init: &serde_json::Value) {
    if let Some(css) = init.get("themeCSS").and_then(|v| v.as_str())
        && !css.trim().is_empty()
        && crate::render::directive_css_is_safe(css)
    {
        config.theme.theme_css = Some(css.to_string());
    }
}

/// Apply the `themeVariables` section of an init directive.
pub(super) fn merge_theme_variables(config: &mut Config, init: &serde_json::Value) {
    if let Some(theme_vars) = init.get("themeVariables") {
        let tag_label_border_explicit = theme_vars
            .get("tagLabelBorder")
            .and_then(|v| v.as_str())
            .is_some();
        let primary_border_override = theme_vars
            .get("primaryBorderColor")
            .and_then(|v| v.as_str())
            .map(|v| v.to_string());
        if let Some(val) = theme_vars.get("primaryColor").and_then(|v| v.as_str()) {
            config.theme.primary_color = val.to_string();
        }
        if let Some(val) = theme_vars.get("primaryTextColor").and_then(|v| v.as_str()) {
            config.theme.primary_text_color = val.to_string();
        }
        if let Some(val) = theme_vars
            .get("primaryBorderColor")
            .and_then(|v| v.as_str())
        {
            config.theme.primary_border_color = val.to_string();
        }
        if let Some(val) = theme_vars.get("lineColor").and_then(|v| v.as_str()) {
            config.theme.line_color = val.to_string();
        }
        if let Some(val) = theme_vars.get("secondaryColor").and_then(|v| v.as_str()) {
            config.theme.secondary_color = val.to_string();
        }
        if let Some(val) = theme_vars.get("tertiaryColor").and_then(|v| v.as_str()) {
            config.theme.tertiary_color = val.to_string();
        }
        if let Some(val) = theme_vars.get("textColor").and_then(|v| v.as_str()) {
            config.theme.text_color = val.to_string();
        }
        if let Some(val) = theme_vars
            .get("edgeLabelBackground")
            .and_then(|v| v.as_str())
        {
            config.theme.edge_label_background = val.to_string();
        }
        if let Some(val) = theme_vars.get("clusterBkg").and_then(|v| v.as_str()) {
            config.theme.cluster_background = val.to_string();
        }
        if let Some(val) = theme_vars.get("clusterBorder").and_then(|v| v.as_str()) {
            config.theme.cluster_border = val.to_string();
        }
        if let Some(val) = theme_vars.get("background").and_then(|v| v.as_str()) {
            config.theme.background = val.to_string();
        }
        if let Some(val) = theme_vars.get("actorBkg").and_then(|v| v.as_str()) {
            config.theme.sequence_actor_fill = val.to_string();
        }
        if let Some(val) = theme_vars.get("actorBorder").and_then(|v| v.as_str()) {
            config.theme.sequence_actor_border = val.to_string();
        }
        if let Some(val) = theme_vars.get("actorLine").and_then(|v| v.as_str()) {
            config.theme.sequence_actor_line = val.to_string();
        }
        if let Some(val) = theme_vars.get("noteBkg").and_then(|v| v.as_str()) {
            config.theme.sequence_note_fill = val.to_string();
        }
        if let Some(val) = theme_vars.get("noteBorderColor").and_then(|v| v.as_str()) {
            config.theme.sequence_note_border = val.to_string();
        }
        if let Some(val) = theme_vars
            .get("activationBkgColor")
            .and_then(|v| v.as_str())
        {
            config.theme.sequence_activation_fill = val.to_string();
        }
        if let Some(val) = theme_vars
            .get("activationBorderColor")
            .and_then(|v| v.as_str())
        {
            config.theme.sequence_activation_border = val.to_string();
        }
        if let Some(val) = theme_vars.get("git0").and_then(|v| v.as_str()) {
            config.theme.git_colors[0] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git1").and_then(|v| v.as_str()) {
            config.theme.git_colors[1] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git2").and_then(|v| v.as_str()) {
            config.theme.git_colors[2] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git3").and_then(|v| v.as_str()) {
            config.theme.git_colors[3] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git4").and_then(|v| v.as_str()) {
            config.theme.git_colors[4] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git5").and_then(|v| v.as_str()) {
            config.theme.git_colors[5] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git6").and_then(|v| v.as_str()) {
            config.theme.git_colors[6] = val.to_string();
        }
        if let Some(val) = theme_vars.get("git7").and_then(|v| v.as_str()) {
            config.theme.git_colors[7] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv0").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[0] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv1").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[1] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv2").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[2] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv3").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[3] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv4").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[4] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv5").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[5] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv6").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[6] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitInv7").and_then(|v| v.as_str()) {
            config.theme.git_inv_colors[7] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel0").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[0] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel1").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[1] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel2").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[2] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel3").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[3] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel4").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[4] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel5").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[5] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel6").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[6] = val.to_string();
        }
        if let Some(val) = theme_vars.get("gitBranchLabel7").and_then(|v| v.as_str()) {
            config.theme.git_branch_label_colors[7] = val.to_string();
        }
        if let Some(val) = theme_vars.get("commitLabelColor").and_then(|v| v.as_str()) {
            config.theme.git_commit_label_color = val.to_string();
        }
        if let Some(val) = theme_vars
            .get("commitLabelBackground")
            .and_then(|v| v.as_str())
        {
            config.theme.git_commit_label_background = val.to_string();
        }
        if let Some(val) = theme_vars.get("tagLabelColor").and_then(|v| v.as_str()) {
            config.theme.git_tag_label_color = val.to_string();
        }
        if let Some(val) = theme_vars
            .get("tagLabelBackground")
            .and_then(|v| v.as_str())
        {
            config.theme.git_tag_label_background = val.to_string();
        }
        if let Some(val) = theme_vars.get("tagLabelBorder").and_then(|v| v.as_str()) {
            config.theme.git_tag_label_border = val.to_string();
        }
        if !tag_label_border_explicit && primary_border_override.is_some() {
            config.theme.git_tag_label_border = config.theme.primary_border_color.clone();
        }
        if let Some(val) = theme_vars.get("fontFamily").and_then(|v| v.as_str()) {
            config.theme.font_family = val.to_string();
        }
        if let Some(val) = theme_vars.get("fontSize").and_then(|v| v.as_f64()) {
            config.theme.font_size = val as f32;
        }
    }
}
