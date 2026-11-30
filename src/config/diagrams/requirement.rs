use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RequirementConfig {
    pub fill: String,
    pub box_stroke: String,
    pub box_stroke_width: f32,
    pub stroke: String,
    pub stroke_width: f32,
    pub label_color: String,
    pub divider_color: String,
    pub divider_width: f32,
    pub header_band_height: f32,
    pub header_line_gap: f32,
    pub label_padding_x: f32,
    pub label_padding_y: f32,
    pub edge_stroke: String,
    pub edge_dasharray: String,
    pub edge_stroke_width: f32,
    pub edge_label_color: String,
    pub edge_label_background: String,
    pub edge_label_padding_x: f32,
    pub edge_label_padding_y: f32,
    pub edge_label_brackets: bool,
    pub render_padding_x: f32,
    pub render_padding_y: f32,
}

impl RequirementConfig {
    /// Y offset of the header/body divider from the requirement box top.
    ///
    /// The configured `header_band_height` is a minimum: the two header lines
    /// are laid out as glyph tops at `label_padding_y` and `label_padding_y +
    /// max(header_line_gap, 1.25 * font_size)`, each one `line_height` tall,
    /// so with large fonts a fixed band (52px default) would let the ID row
    /// cross the divider. Grow the band so the divider always clears the
    /// header text. Shared by the renderer (divider/body placement) and the
    /// layout stage (node height).
    pub fn divider_offset(&self, font_size: f32, line_height: f32) -> f32 {
        let header_gap = self.header_line_gap.max(font_size * 1.25);
        let header_content_bottom = self.label_padding_y + header_gap + line_height;
        self.header_band_height.max(header_content_bottom)
    }
}

impl Default for RequirementConfig {
    fn default() -> Self {
        Self {
            fill: "#ECECFF".to_string(),
            box_stroke: "#C7D2E5".to_string(),
            box_stroke_width: 1.0,
            stroke: "#9370DB".to_string(),
            stroke_width: 1.3,
            label_color: "#131300".to_string(),
            divider_color: "#9370DB".to_string(),
            divider_width: 1.3,
            header_band_height: 52.0,
            header_line_gap: 16.0,
            label_padding_x: 8.0,
            label_padding_y: 6.0,
            edge_stroke: "#333333".to_string(),
            edge_dasharray: "10,7".to_string(),
            edge_stroke_width: 1.0,
            edge_label_color: "#000000".to_string(),
            edge_label_background: "rgba(232,232,232, 0.8)".to_string(),
            edge_label_padding_x: 3.0,
            edge_label_padding_y: 2.0,
            edge_label_brackets: true,
            render_padding_x: 4.0,
            render_padding_y: 0.0,
        }
    }
}
