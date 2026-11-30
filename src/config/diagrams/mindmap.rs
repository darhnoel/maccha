use serde::{Deserialize, Serialize};

const MINDMAP_SECTION_COLORS: [&str; 12] = [
    "hsl(240, 100%, 76.2745098039%)",
    "hsl(60, 100%, 73.5294117647%)",
    "hsl(80, 100%, 76.2745098039%)",
    "hsl(270, 100%, 76.2745098039%)",
    "hsl(300, 100%, 76.2745098039%)",
    "hsl(330, 100%, 76.2745098039%)",
    "hsl(0, 100%, 76.2745098039%)",
    "hsl(30, 100%, 76.2745098039%)",
    "hsl(90, 100%, 76.2745098039%)",
    "hsl(150, 100%, 76.2745098039%)",
    "hsl(180, 100%, 76.2745098039%)",
    "hsl(210, 100%, 76.2745098039%)",
];

const MINDMAP_SECTION_LINE_COLORS: [&str; 12] = [
    "hsl(60, 100%, 86.2745098039%)",
    "hsl(240, 100%, 83.5294117647%)",
    "hsl(260, 100%, 86.2745098039%)",
    "hsl(90, 100%, 86.2745098039%)",
    "hsl(120, 100%, 86.2745098039%)",
    "hsl(150, 100%, 86.2745098039%)",
    "hsl(180, 100%, 86.2745098039%)",
    "hsl(210, 100%, 86.2745098039%)",
    "hsl(270, 100%, 86.2745098039%)",
    "hsl(330, 100%, 86.2745098039%)",
    "hsl(0, 100%, 86.2745098039%)",
    "hsl(30, 100%, 86.2745098039%)",
];

const MINDMAP_SECTION_LABEL_COLORS: [&str; 12] = [
    "#ffffff", "black", "black", "#ffffff", "black", "black", "black", "black", "black", "black",
    "black", "black",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MindmapConfig {
    pub use_max_width: bool,
    pub padding: f32,
    pub max_node_width: f32,
    pub layout_algorithm: String,
    pub node_spacing: f32,
    pub rank_spacing: f32,
    pub node_spacing_multiplier: f32,
    pub rank_spacing_multiplier: f32,
    pub text_width_scale: f32,
    pub rounded_padding: f32,
    pub rect_padding: f32,
    pub circle_padding: f32,
    pub hexagon_padding_multiplier: f32,
    pub default_corner_radius: f32,
    pub edge_depth_base_width: f32,
    pub edge_depth_step: f32,
    pub divider_line_width: f32,
    pub section_colors: Vec<String>,
    pub section_label_colors: Vec<String>,
    pub section_line_colors: Vec<String>,
    pub root_fill: Option<String>,
    pub root_text: Option<String>,
    /// When set, forces every mindmap edge stroke to this color instead of
    /// the per-section palette color (issue #49).
    pub edge_color: Option<String>,
}

impl Default for MindmapConfig {
    fn default() -> Self {
        Self {
            use_max_width: true,
            padding: 9.853,
            max_node_width: 200.0,
            layout_algorithm: "cose-bilkent".to_string(),
            node_spacing: 50.0,
            rank_spacing: 50.0,
            node_spacing_multiplier: 1.0,
            rank_spacing_multiplier: 1.07,
            text_width_scale: 1.0,
            rounded_padding: 15.0,
            rect_padding: 10.0,
            circle_padding: 10.271,
            hexagon_padding_multiplier: 2.0,
            default_corner_radius: 5.0,
            edge_depth_base_width: 17.0,
            edge_depth_step: -3.0,
            divider_line_width: 3.0,
            section_colors: MINDMAP_SECTION_COLORS
                .iter()
                .map(|value| value.to_string())
                .collect(),
            section_label_colors: MINDMAP_SECTION_LABEL_COLORS
                .iter()
                .map(|value| value.to_string())
                .collect(),
            section_line_colors: MINDMAP_SECTION_LINE_COLORS
                .iter()
                .map(|value| value.to_string())
                .collect(),
            root_fill: None,
            root_text: None,
            edge_color: None,
        }
    }
}
