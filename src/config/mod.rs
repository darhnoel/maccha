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
