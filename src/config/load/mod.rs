/// Moves each listed `Some` field from `$src` into the same-named field of `$dst`.
macro_rules! take_set {
    ($dst:expr, $src:expr; $($field:ident),+ $(,)?) => {
        $( if let Some(v) = $src.$field.take() { $dst.$field = v; } )+
    };
}

mod c4;
mod charts;
mod gitgraph;
mod graph;
mod theme;

use super::file::{ConfigFile, NumberOrString, PieConfigFile};
use super::{Config, PieConfig};
use crate::theme::Theme;
use c4::apply_c4;
use charts::apply_treemap;
use gitgraph::apply_gitgraph;
use graph::{apply_flowchart, apply_mindmap, apply_requirement};
use std::path::Path;
use theme::apply_theme_variables;

pub fn load_config(path: Option<&Path>) -> anyhow::Result<Config> {
    load_config_with_theme(path, None)
}

/// Load config with an optional CLI theme preset. The preset takes
/// precedence over the config file's `theme` name but is applied before
/// `themeVariables`, so fine-grained variable overrides still win.
pub fn load_config_with_theme(
    path: Option<&Path>,
    cli_theme: Option<&str>,
) -> anyhow::Result<Config> {
    let cli_theme = resolve_cli_theme(cli_theme)?;
    let Some(path) = path else {
        return Ok(config_with_cli_theme(cli_theme));
    };
    let contents = std::fs::read_to_string(path)?;
    config_from_json(&contents, cli_theme)
}

/// [`load_config_with_theme`] for config JSON that is already in memory (the
/// contents of what would be the config file). Applied exactly as the file is.
pub fn load_config_from_str(contents: &str, cli_theme: Option<&str>) -> anyhow::Result<Config> {
    config_from_json(contents, resolve_cli_theme(cli_theme)?)
}

fn resolve_cli_theme(cli_theme: Option<&str>) -> anyhow::Result<Option<Theme>> {
    match cli_theme {
        Some(name) => Theme::from_name(name).map(Some).ok_or_else(|| {
            anyhow::anyhow!(
                "unknown theme preset '{name}' (expected one of: default, dark, forest, neutral, modern)"
            )
        }),
        None => Ok(None),
    }
}

fn config_with_cli_theme(cli_theme: Option<Theme>) -> Config {
    let mut config = Config::default();
    if let Some(theme) = cli_theme {
        config.theme = theme;
        config.render.background = config.theme.background.clone();
    }
    config
}

fn config_from_json(contents: &str, cli_theme: Option<Theme>) -> anyhow::Result<Config> {
    let mut config = Config::default();
    let parsed: ConfigFile = serde_json::from_str(contents)?;

    if let Some(theme_name) = parsed.theme.as_deref()
        && let Some(theme) = Theme::from_name(theme_name)
    {
        config.theme = theme;
    }
    if let Some(theme) = cli_theme {
        config.theme = theme;
    }

    if let Some(vars) = parsed.theme_variables {
        apply_theme_variables(&mut config, vars);
    }

    // A config file is written by whoever runs the renderer, so its CSS is
    // trusted; it only has to be CSS a `<style>` block can hold.
    if let Some(css) = parsed.theme_css.filter(|css| !css.trim().is_empty()) {
        if !crate::render::braces_balanced(&css) {
            anyhow::bail!("themeCSS has unbalanced braces");
        }
        config.theme.theme_css = Some(css);
    }

    if let Some(ratio) = parsed
        .preferred_aspect_ratio
        .as_ref()
        .and_then(NumberOrString::as_f32)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    {
        config.layout.preferred_aspect_ratio = Some(ratio);
    }

    if let Some(fast_text) = parsed.fast_text_metrics {
        config.layout.fast_text_metrics = fast_text;
    }

    if let Some(flow) = parsed.flowchart {
        apply_flowchart(&mut config, flow);
    }

    if let Some(timeline) = parsed.timeline
        && let Some(direction) = timeline.default_direction.as_deref()
    {
        config.layout.timeline.direction = direction.to_ascii_uppercase();
    }

    if let Some(pie) = parsed.pie {
        apply_pie_config_file(&mut config.layout.pie, pie);
    }

    if let Some(req) = parsed.requirement {
        apply_requirement(&mut config, req);
    }

    if let Some(mm) = parsed.mindmap {
        apply_mindmap(&mut config, mm);
    }

    if let Some(gg) = parsed.gitgraph {
        apply_gitgraph(&mut config, gg);
    }

    if let Some(c4) = parsed.c4 {
        apply_c4(&mut config, c4);
    }

    if let Some(treemap) = parsed.treemap {
        apply_treemap(&mut config, treemap);
    }

    config.render.background = config.theme.background.clone();

    Ok(config)
}

/// Parse an aspect-ratio string like `16:9`, `4/3`, or `1.5`.
pub fn parse_aspect_ratio_value(raw: &str) -> Result<f32, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("aspect ratio cannot be empty".to_string());
    }
    let parse_pair = |parts: (&str, &str)| -> Result<f32, String> {
        let w = parts
            .0
            .trim()
            .parse::<f32>()
            .map_err(|_| "invalid ratio width".to_string())?;
        let h = parts
            .1
            .trim()
            .parse::<f32>()
            .map_err(|_| "invalid ratio height".to_string())?;
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return Err("ratio values must be finite and > 0".to_string());
        }
        Ok(w / h)
    };

    if let Some((w, h)) = value.split_once(':') {
        return parse_pair((w, h));
    }
    if let Some((w, h)) = value.split_once('/') {
        return parse_pair((w, h));
    }

    let ratio = value
        .parse::<f32>()
        .map_err(|_| "invalid aspect ratio".to_string())?;
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err("ratio must be finite and > 0".to_string());
    }
    Ok(ratio)
}

pub(super) fn parse_aspect_ratio_json(value: &serde_json::Value) -> Option<f32> {
    match value {
        serde_json::Value::Number(num) => num
            .as_f64()
            .map(|val| val as f32)
            .filter(|ratio| ratio.is_finite() && *ratio > 0.0),
        serde_json::Value::String(text) => parse_aspect_ratio_value(text).ok(),
        serde_json::Value::Object(map) => {
            let width = map.get("width").and_then(|v| v.as_f64())? as f32;
            let height = map.get("height").and_then(|v| v.as_f64())? as f32;
            if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
                Some(width / height)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn apply_pie_config_file(target: &mut PieConfig, pie: PieConfigFile) {
    if let Some(v) = pie.render_mode {
        target.render_mode = v;
    }
    if let Some(v) = pie.use_max_width {
        target.use_max_width = v;
    }
    if let Some(v) = pie.text_position {
        target.text_position = v;
    }
    if let Some(v) = pie.height {
        target.height = v;
    }
    if let Some(v) = pie.margin {
        target.margin = v;
    }
    if let Some(v) = pie.legend_rect_size {
        target.legend_rect_size = v;
    }
    if let Some(v) = pie.legend_spacing {
        target.legend_spacing = v;
    }
    if let Some(v) = pie.legend_horizontal_multiplier {
        target.legend_horizontal_multiplier = v;
    }
    if let Some(v) = pie.min_percent {
        target.min_percent = v;
    }
    if let Some(v) = pie.error_message {
        target.error_message = v;
    }
    if let Some(v) = pie.error_version {
        target.error_version = v;
    }
    if let Some(v) = pie.error_viewbox_width {
        target.error_viewbox_width = v;
    }
    if let Some(v) = pie.error_viewbox_height {
        target.error_viewbox_height = v;
    }
    if let Some(v) = pie.error_render_width {
        target.error_render_width = v;
    }
    if pie.error_render_height.is_some() {
        target.error_render_height = pie.error_render_height;
    }
    if let Some(v) = pie.error_text_x {
        target.error_text_x = v;
    }
    if let Some(v) = pie.error_text_y {
        target.error_text_y = v;
    }
    if let Some(v) = pie.error_text_size {
        target.error_text_size = v;
    }
    if let Some(v) = pie.error_version_x {
        target.error_version_x = v;
    }
    if let Some(v) = pie.error_version_y {
        target.error_version_y = v;
    }
    if let Some(v) = pie.error_version_size {
        target.error_version_size = v;
    }
    if let Some(v) = pie.icon_scale {
        target.icon_scale = v;
    }
    if let Some(v) = pie.icon_tx {
        target.icon_tx = v;
    }
    if let Some(v) = pie.icon_ty {
        target.icon_ty = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_from_str_matches_the_config_file_path() {
        let json = r##"{"themeVariables": {"primaryColor": "#ff0000"}, "fastTextMetrics": true}"##;
        let mut path = std::env::temp_dir();
        path.push(format!("mermaid_rs_from_str_{}.json", std::process::id()));
        std::fs::write(&path, json).expect("should write temp config");

        let from_file = load_config_with_theme(Some(&path), Some("dark")).expect("file config");
        let from_str = load_config_from_str(json, Some("dark")).expect("str config");
        let _ = std::fs::remove_file(&path);

        assert_eq!(from_str.theme.primary_color, "#ff0000");
        assert_eq!(from_str.theme.primary_color, from_file.theme.primary_color);
        assert_eq!(from_str.theme.background, from_file.theme.background);
        assert!(from_str.layout.fast_text_metrics);
        assert!(load_config_from_str("not json", None).is_err());
        assert!(load_config_from_str("{}", Some("nope")).is_err());
    }

    #[test]
    fn fast_text_metrics_applied_by_load_config() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "mermaid_rs_fast_text_metrics_{}.json",
            std::process::id()
        ));
        std::fs::write(&path, r##"{"fastTextMetrics": true}"##).expect("should write temp config");

        let config = load_config(Some(&path)).expect("should load config");
        assert!(config.layout.fast_text_metrics);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fast_text_metrics_default_is_false_when_absent() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "mermaid_rs_fast_text_metrics_absent_{}.json",
            std::process::id()
        ));
        std::fs::write(&path, "{}").expect("should write temp config");

        let config = load_config(Some(&path)).expect("should load config");
        assert!(!config.layout.fast_text_metrics);

        let _ = std::fs::remove_file(&path);
    }
}
