//! Merging a `%%{init: ...}%%` directive into a [`Config`].
//!
//! A directive's sections are read with the config file's types and applied
//! with the config file's loaders, so a setting means the same in both. The
//! differences come from where a directive comes from: the diagram source,
//! which may be written by someone other than whoever runs the renderer.
//!
//! - A setting whose value has the wrong type is skipped; the rest of its
//!   section still applies.
//! - `themeCSS` is used only when it passes the untrusted-CSS check.
//! - Flowchart layout tuning (auto spacing, grid routing, layout objectives)
//!   is left to the config file, and the ordering passes are capped.

use super::Config;
use super::file::{
    C4ConfigFile, FlowchartConfig, GitGraphConfigFile, MindmapConfigFile, PieConfigFile,
    ThemeVariables, TimelineConfigFile,
};
use super::load::{
    apply_c4, apply_flowchart, apply_gitgraph, apply_mindmap, apply_pie_config_file,
    apply_theme_variables, apply_timeline, parse_aspect_ratio_json,
};
use crate::theme::Theme;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// The most flowchart ordering passes a directive gets. Each pass walks the
/// whole graph, so time grows with the count (three million passes take
/// seconds even for a small diagram); ordering stops improving long before
/// this many (the default is 4).
const MAX_DIRECTIVE_ORDER_PASSES: usize = 100;

/// Merge a parsed `%%{init: ...}%%` directive into a [`Config`].
///
/// This applies `theme`, `themeVariables`, `themeCSS` (when it passes the
/// untrusted-CSS check), `preferredAspectRatio`, and
/// per-diagram sections (`flowchart`, `pie`, `timeline`, `mindmap`, ...) on
/// top of the provided base config, mirroring how mermaid.js merges init
/// directives over site config. Values in the init directive win over the
/// base config.
///
/// The CLI and the high-level library entry points ([`crate::render()`],
/// [`crate::render_with_options()`], [`crate::render_strict()`],
/// [`crate::measure()`]) apply this automatically. Callers driving the
/// pipeline manually (`parse_mermaid` + `compute_layout` + `render_svg`)
/// can use this with [`crate::parser::ParseOutput::init_config`] to get the
/// same behavior.
pub fn merge_init_config(mut config: Config, init: Value) -> Config {
    merge_theme(&mut config, &init);
    if let Some(variables) = section::<ThemeVariables>(&init, "themeVariables") {
        apply_theme_variables(&mut config.theme, variables);
    }
    merge_theme_css(&mut config, &init);
    if let Some(ratio) = init
        .get("preferredAspectRatio")
        .and_then(parse_aspect_ratio_json)
    {
        config.layout.preferred_aspect_ratio = Some(ratio);
    }
    if let Some(pie) = section::<PieConfigFile>(&init, "pie") {
        apply_pie_config_file(&mut config.layout.pie, pie);
    }
    if let Some(mut flowchart) = section::<FlowchartConfig>(&init, "flowchart") {
        // Layout tuning can make layout slow, so only the config file sets it,
        // and a directive gets only so many ordering passes.
        flowchart.auto_spacing = None;
        flowchart.routing = None;
        flowchart.objective = None;
        flowchart.order_passes = flowchart
            .order_passes
            .map(|passes| passes.min(MAX_DIRECTIVE_ORDER_PASSES));
        apply_flowchart(&mut config.layout, flowchart);
    }
    if let Some(timeline) = section::<TimelineConfigFile>(&init, "timeline") {
        apply_timeline(&mut config.layout.timeline, timeline);
    }
    if let Some(gitgraph) = section::<GitGraphConfigFile>(&init, "gitGraph") {
        apply_gitgraph(&mut config.layout.gitgraph, gitgraph);
    }
    if let Some(c4) = section::<C4ConfigFile>(&init, "c4") {
        apply_c4(&mut config.layout.c4, c4);
    }
    if let Some(mindmap) = section::<MindmapConfigFile>(&init, "mindmap") {
        apply_mindmap(&mut config.layout.mindmap, mindmap);
    }
    config.render.background = config.theme.background.clone();
    config
}

/// The `key` section of a directive, read as the config file reads it, except
/// that a setting whose value has the wrong type is skipped instead of
/// rejecting the whole section. `None` when the section is missing or is not
/// an object.
fn section<T: DeserializeOwned>(init: &Value, key: &str) -> Option<T> {
    let settings = init.get(key)?.as_object()?;
    let readable: Map<String, Value> = settings
        .iter()
        .filter(|(name, value)| reads_alone::<T>(name, value))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    serde_json::from_value(Value::Object(readable)).ok()
}

/// Whether a section holding only this one setting can be read.
fn reads_alone<T: DeserializeOwned>(name: &str, value: &Value) -> bool {
    let alone = Map::from_iter([(name.to_string(), value.clone())]);
    let read: Result<T, _> = serde_json::from_value(Value::Object(alone));
    read.is_ok()
}

/// Apply the `theme` preset name of a directive.
fn merge_theme(config: &mut Config, init: &Value) {
    if let Some(theme_name) = init.get("theme").and_then(|v| v.as_str())
        && let Some(theme) = Theme::from_name(theme_name)
    {
        // A preset replaces the colours, not the configured CSS.
        let theme_css = config.theme.theme_css.take();
        config.theme = theme;
        config.theme.theme_css = theme_css;
    }
}

/// Apply the `themeCSS` of a directive. A directive is part of the diagram
/// source, which may come from someone other than whoever runs the renderer:
/// its CSS replaces the configured CSS only when it can neither close the
/// `<style>` element nor load a resource. Otherwise it is dropped and the
/// configured CSS stays.
fn merge_theme_css(config: &mut Config, init: &Value) {
    if let Some(css) = init.get("themeCSS").and_then(|v| v.as_str())
        && !css.trim().is_empty()
        && crate::render::directive_css_is_safe(css)
    {
        config.theme.theme_css = Some(css.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::FlowchartLayoutEngine;
    use serde_json::json;

    fn merged(init: Value) -> Config {
        merge_init_config(Config::default(), init)
    }

    #[test]
    fn a_wrongly_typed_setting_is_skipped_and_the_rest_of_its_section_applies() {
        let config = merged(json!({"pie": {"height": 300, "margin": "x"}}));

        assert_eq!(config.layout.pie.height, 300.0);
        assert_eq!(
            config.layout.pie.margin,
            Config::default().layout.pie.margin
        );
    }

    #[test]
    fn pie_colours_can_be_set_through_theme_variables() {
        let config = merged(json!({"themeVariables": {"pie1": "#ff0000", "pie12": "#00ff00"}}));

        assert_eq!(config.theme.pie_colors[0], "#ff0000");
        assert_eq!(config.theme.pie_colors[11], "#00ff00");
    }

    #[test]
    fn mindmap_settings_apply_like_the_config_file() {
        let config = merged(json!({"mindmap": {"padding": 30, "layoutAlgorithm": "tidy-tree"}}));

        assert_eq!(config.layout.mindmap.padding, 30.0);
        assert_eq!(config.layout.mindmap.layout_algorithm, "tidy-tree");
    }

    #[test]
    fn flowchart_layout_tuning_is_left_to_the_config_file() {
        let config = merged(json!({"flowchart": {
            "nodeSpacing": 21,
            "autoSpacing": {"enabled": false},
            "routing": {"maxSteps": 999999999, "gridCell": 0.01},
            "objective": {"enabled": false},
        }}));
        let defaults = Config::default().layout.flowchart;
        let flowchart = &config.layout.flowchart;

        assert_eq!(config.layout.node_spacing, 21.0);
        assert_eq!(flowchart.routing.max_steps, defaults.routing.max_steps);
        assert_eq!(flowchart.routing.grid_cell, defaults.routing.grid_cell);
        assert_eq!(
            flowchart.auto_spacing.enabled,
            defaults.auto_spacing.enabled
        );
        assert_eq!(flowchart.objective.enabled, defaults.objective.enabled);
    }

    #[test]
    fn a_directive_gets_at_most_a_hundred_ordering_passes() {
        let config = merged(json!({"flowchart": {"orderPasses": 1_000_000_000u64}}));

        assert_eq!(config.layout.flowchart.order_passes, 100);
    }

    #[test]
    fn a_directive_gets_the_ordering_passes_it_asks_for_up_to_the_limit() {
        let config = merged(json!({"flowchart": {"orderPasses": 7}}));

        assert_eq!(config.layout.flowchart.order_passes, 7);
    }

    #[test]
    fn c4_numbers_and_counts_may_be_written_as_text() {
        let config = merged(json!({"c4": {"width": "250", "c4ShapeInRow": " 3 "}}));

        assert_eq!(config.layout.c4.width, 250.0);
        assert_eq!(config.layout.c4.c4_shape_in_row, 3);
    }

    #[test]
    fn a_c4_count_that_is_not_a_whole_number_is_skipped() {
        let config = merged(json!({"c4": {"c4ShapeInRow": 2.5, "c4BoundaryInRow": -1}}));
        let defaults = Config::default().layout.c4;

        assert_eq!(config.layout.c4.c4_shape_in_row, defaults.c4_shape_in_row);
        assert_eq!(
            config.layout.c4.c4_boundary_in_row,
            defaults.c4_boundary_in_row
        );
    }

    #[test]
    fn the_flowchart_engine_is_named_in_any_letter_case() {
        let config = merged(json!({"flowchart": {"engine": "AUTO"}}));

        assert_eq!(config.layout.flowchart.engine, FlowchartLayoutEngine::Auto);
    }
}
