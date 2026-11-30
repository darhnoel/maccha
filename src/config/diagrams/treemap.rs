use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
#[non_exhaustive]
pub enum TreemapRenderMode {
    Error,
    #[default]
    Flowchart,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TreemapConfig {
    pub render_mode: TreemapRenderMode,
    pub width: f32,
    pub height: f32,
    pub padding: f32,
    pub gap: f32,
    pub label_padding_x: f32,
    pub label_padding_y: f32,
    pub min_label_area: f32,
    pub error_message: String,
    pub error_version: String,
    pub error_viewbox_width: f32,
    pub error_viewbox_height: f32,
    pub error_render_width: f32,
    pub error_render_height: Option<f32>,
    pub error_text_x: f32,
    pub error_text_y: f32,
    pub error_text_size: f32,
    pub error_version_x: f32,
    pub error_version_y: f32,
    pub error_version_size: f32,
    pub icon_scale: f32,
    pub icon_tx: f32,
    pub icon_ty: f32,
}

impl Default for TreemapConfig {
    fn default() -> Self {
        Self {
            render_mode: TreemapRenderMode::Flowchart,
            width: 720.0,
            height: 480.0,
            padding: 8.0,
            gap: 3.0,
            label_padding_x: 6.0,
            label_padding_y: 4.0,
            min_label_area: 200.0,
            error_message: "Syntax error in text".to_string(),
            error_version: "11.12.2".to_string(),
            error_viewbox_width: 2412.0,
            error_viewbox_height: 512.0,
            error_render_width: 512.0,
            error_render_height: None,
            error_text_x: 1440.0,
            error_text_y: 250.0,
            error_text_size: 150.0,
            error_version_x: 1250.0,
            error_version_y: 400.0,
            error_version_size: 100.0,
            icon_scale: 1.0,
            icon_tx: 0.0,
            icon_ty: 0.0,
        }
    }
}
