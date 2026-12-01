use super::Config;

mod c4;
mod gitgraph;
mod layout;
mod theme;

use c4::merge_c4;
use gitgraph::merge_gitgraph;
use layout::{
    merge_flowchart, merge_mindmap, merge_pie, merge_preferred_aspect_ratio, merge_timeline,
};
use theme::{merge_theme, merge_theme_css, merge_theme_variables};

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
pub fn merge_init_config(mut config: Config, init: serde_json::Value) -> Config {
    merge_theme(&mut config, &init);
    merge_theme_variables(&mut config, &init);
    merge_theme_css(&mut config, &init);
    merge_preferred_aspect_ratio(&mut config, &init);
    merge_pie(&mut config, &init);
    merge_flowchart(&mut config, &init);
    merge_timeline(&mut config, &init);
    merge_gitgraph(&mut config, &init);
    merge_c4(&mut config, &init);
    merge_mindmap(&mut config, &init);
    config.render.background = config.theme.background.clone();
    config
}
