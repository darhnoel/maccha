//! Render settings: the defaults, a config file (`-c`) and `%%{init}%%` directives.

mod diagrams;
mod file;
mod load;
mod merge;

use crate::theme::Theme;
pub use diagrams::{
    C4Config, FlowchartAutoSpacingBucket, FlowchartAutoSpacingConfig, FlowchartLayoutConfig,
    FlowchartObjectiveConfig, FlowchartRoutingConfig, GitGraphConfig, MindmapConfig, PieConfig,
    PieRenderMode, RequirementConfig, TimelineConfig, TreemapConfig, TreemapRenderMode,
};
pub use load::{
    load_config, load_config_from_str, load_config_with_theme, parse_aspect_ratio_value,
};
pub use merge::merge_init_config;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

impl LayoutConfig {
    /// The config as the SVG writer may use it: the colours a diagram
    /// section holds (`requirement`, `mindmap`) passed through
    /// [`crate::theme::attr_safe`], because they are written into attributes
    /// as they are. Borrowed when nothing had to change, which is the usual
    /// case. The other sections' strings are escaped where they are written.
    pub(crate) fn attr_safe(&self) -> Cow<'_, LayoutConfig> {
        let mut colors = self.attr_colors();
        if colors.all(|color| matches!(crate::theme::attr_safe(color), Cow::Borrowed(_))) {
            return Cow::Borrowed(self);
        }
        let mut safe = self.clone();
        let clean = |value: &mut String| {
            if let Cow::Owned(cleaned) = crate::theme::attr_safe(value) {
                *value = cleaned;
            }
        };
        let req = &mut safe.requirement;
        for color in [
            &mut req.fill,
            &mut req.box_stroke,
            &mut req.stroke,
            &mut req.label_color,
            &mut req.divider_color,
            &mut req.edge_stroke,
            &mut req.edge_dasharray,
            &mut req.edge_label_color,
            &mut req.edge_label_background,
        ] {
            clean(color);
        }
        let mind = &mut safe.mindmap;
        mind.section_colors.iter_mut().for_each(clean);
        mind.section_label_colors.iter_mut().for_each(clean);
        mind.section_line_colors.iter_mut().for_each(clean);
        mind.root_fill.iter_mut().for_each(clean);
        mind.root_text.iter_mut().for_each(clean);
        mind.edge_color.iter_mut().for_each(clean);
        Cow::Owned(safe)
    }

    /// Every colour `attr_safe` cleans.
    fn attr_colors(&self) -> impl Iterator<Item = &String> {
        let req = &self.requirement;
        let mind = &self.mindmap;
        [
            &req.fill,
            &req.box_stroke,
            &req.stroke,
            &req.label_color,
            &req.divider_color,
            &req.edge_stroke,
            &req.edge_dasharray,
            &req.edge_label_color,
            &req.edge_label_background,
        ]
        .into_iter()
        .chain(&mind.section_colors)
        .chain(&mind.section_label_colors)
        .chain(&mind.section_line_colors)
        .chain(&mind.root_fill)
        .chain(&mind.root_text)
        .chain(&mind.edge_color)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LayoutConfig {
    pub node_spacing: f32,
    pub rank_spacing: f32,
    pub node_padding_x: f32,
    pub node_padding_y: f32,
    pub label_line_height: f32,
    pub max_label_width_chars: usize,
    pub preferred_aspect_ratio: Option<f32>,
    pub fast_text_metrics: bool,
    pub requirement: RequirementConfig,
    pub mindmap: MindmapConfig,
    pub gitgraph: GitGraphConfig,
    pub c4: C4Config,
    pub pie: PieConfig,
    pub treemap: TreemapConfig,
    pub flowchart: FlowchartLayoutConfig,
    pub timeline: TimelineConfig,
}

/// Selects the layered node-placement implementation used by graph diagrams.
///
/// `Current` preserves the renderer's existing placement behavior. `Dagre`
/// enables the experimental Dagre-style pipeline while keeping the same
/// downstream port assignment, routing, label placement, and rendering code.
/// `Auto` runs both placement engines and selects the Dagre result only when
/// its deterministic pre-routing metrics satisfy the guarded Pareto policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum FlowchartLayoutEngine {
    #[default]
    Current,
    Dagre,
    Auto,
}

impl FlowchartLayoutEngine {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Dagre => "dagre",
            Self::Auto => "auto",
        }
    }
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            node_spacing: 50.0,
            rank_spacing: 50.0,
            node_padding_x: 30.0,
            node_padding_y: 15.0,
            label_line_height: 1.5,
            max_label_width_chars: 22,
            preferred_aspect_ratio: None,
            fast_text_metrics: false,
            requirement: RequirementConfig::default(),
            mindmap: MindmapConfig::default(),
            gitgraph: GitGraphConfig::default(),
            c4: C4Config::default(),
            pie: PieConfig::default(),
            treemap: TreemapConfig::default(),
            flowchart: FlowchartLayoutConfig::default(),
            timeline: TimelineConfig::default(),
        }
    }
}

impl LayoutConfig {
    pub fn class_label_line_height(&self) -> f32 {
        self.label_line_height * 0.85
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderConfig {
    pub width: f32,
    pub height: f32,
    pub background: String,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            width: 1200.0,
            height: 800.0,
            background: "#FFFFFF".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub theme: Theme,
    pub layout: LayoutConfig,
    pub render: RenderConfig,
}

impl Default for Config {
    fn default() -> Self {
        let theme = Theme::mermaid_default();
        let render = RenderConfig {
            background: theme.background.clone(),
            ..Default::default()
        };
        Self {
            theme,
            layout: LayoutConfig::default(),
            render,
        }
    }
}
