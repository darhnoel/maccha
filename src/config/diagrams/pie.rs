use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum PieRenderMode {
    #[default]
    Error,
    Chart,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PieConfig {
    pub render_mode: PieRenderMode,
    pub use_max_width: bool,
    pub text_position: f32,
    pub height: f32,
    pub margin: f32,
    pub legend_rect_size: f32,
    pub legend_spacing: f32,
    pub legend_horizontal_multiplier: f32,
    pub min_percent: f32,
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

impl Default for PieConfig {
    fn default() -> Self {
        Self {
            render_mode: PieRenderMode::Chart,
            use_max_width: true,
            text_position: 0.75,
            height: 360.0,
            margin: 28.0,
            legend_rect_size: 14.0,
            legend_spacing: 3.0,
            legend_horizontal_multiplier: 10.0,
            min_percent: 1.0,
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
