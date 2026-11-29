use super::FlowchartLayoutEngine;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitGraphConfig {
    pub diagram_padding: f32,
    pub title_top_margin: f32,
    pub use_max_width: bool,
    pub main_branch_name: String,
    pub main_branch_order: f32,
    pub show_commit_label: bool,
    pub show_branches: bool,
    pub rotate_commit_label: bool,
    pub parallel_commits: bool,
    pub commit_step: f32,
    pub layout_offset: f32,
    pub default_pos: f32,
    pub branch_spacing: f32,
    pub branch_spacing_rotate_extra: f32,
    pub branch_label_rotate_extra: f32,
    pub branch_label_translate_x: f32,
    pub branch_label_bg_offset_x: f32,
    pub branch_label_bg_offset_y: f32,
    pub branch_label_bg_pad_x: f32,
    pub branch_label_bg_pad_y: f32,
    pub branch_label_text_offset_x: f32,
    pub branch_label_text_offset_y: f32,
    pub branch_label_tb_bg_offset_x: f32,
    pub branch_label_tb_text_offset_x: f32,
    pub branch_label_tb_offset_y: f32,
    pub branch_label_bt_offset_y: f32,
    pub branch_label_corner_radius: f32,
    pub branch_label_font_size: f32,
    pub branch_label_line_height: f32,
    pub text_width_scale: f32,
    pub commit_label_font_size: f32,
    pub commit_label_line_height: f32,
    pub commit_label_offset_y: f32,
    pub commit_label_bg_offset_y: f32,
    pub commit_label_padding: f32,
    pub commit_label_bg_opacity: f32,
    pub commit_label_rotate_angle: f32,
    pub commit_label_rotate_translate_x_base: f32,
    pub commit_label_rotate_translate_x_scale: f32,
    pub commit_label_rotate_translate_x_width_offset: f32,
    pub commit_label_rotate_translate_y_base: f32,
    pub commit_label_rotate_translate_y_scale: f32,
    pub commit_label_tb_text_extra: f32,
    pub commit_label_tb_bg_extra: f32,
    pub commit_label_tb_text_offset_y: f32,
    pub commit_label_tb_bg_offset_y: f32,
    pub tag_label_font_size: f32,
    pub tag_label_line_height: f32,
    pub tag_text_offset_y: f32,
    pub tag_polygon_offset_y: f32,
    pub tag_spacing_y: f32,
    pub tag_padding_x: f32,
    pub tag_padding_y: f32,
    pub tag_hole_radius: f32,
    pub tag_rotate_translate: f32,
    pub tag_text_rotate_translate: f32,
    pub tag_rotate_angle: f32,
    pub tag_text_offset_x_tb: f32,
    pub tag_text_offset_y_tb: f32,
    pub arrow_reroute_radius: f32,
    pub arrow_radius: f32,
    pub lane_spacing: f32,
    pub lane_max_depth: usize,
    pub commit_radius: f32,
    pub merge_radius_outer: f32,
    pub merge_radius_inner: f32,
    pub highlight_outer_size: f32,
    pub highlight_inner_size: f32,
    pub reverse_cross_size: f32,
    pub reverse_stroke_width: f32,
    pub cherry_pick_dot_radius: f32,
    pub cherry_pick_dot_offset_x: f32,
    pub cherry_pick_dot_offset_y: f32,
    pub cherry_pick_stem_start_offset_y: f32,
    pub cherry_pick_stem_end_offset_y: f32,
    pub cherry_pick_stem_stroke_width: f32,
    pub cherry_pick_accent_color: String,
    pub arrow_stroke_width: f32,
    pub branch_stroke_width: f32,
    pub branch_dasharray: String,
}

impl Default for GitGraphConfig {
    fn default() -> Self {
        Self {
            diagram_padding: 6.0,
            title_top_margin: 22.0,
            use_max_width: true,
            main_branch_name: "main".to_string(),
            main_branch_order: 0.0,
            show_commit_label: true,
            show_branches: true,
            rotate_commit_label: true,
            parallel_commits: false,
            commit_step: 34.0,
            layout_offset: 8.0,
            default_pos: 24.0,
            branch_spacing: 40.0,
            branch_spacing_rotate_extra: 32.0,
            branch_label_rotate_extra: 24.0,
            branch_label_translate_x: -16.0,
            branch_label_bg_offset_x: 3.0,
            branch_label_bg_offset_y: 6.0,
            branch_label_bg_pad_x: 14.0,
            branch_label_bg_pad_y: 3.0,
            branch_label_text_offset_x: 10.0,
            branch_label_text_offset_y: -1.0,
            branch_label_tb_bg_offset_x: 8.0,
            branch_label_tb_text_offset_x: 4.0,
            branch_label_tb_offset_y: 0.0,
            branch_label_bt_offset_y: 0.0,
            branch_label_corner_radius: 4.0,
            branch_label_font_size: 0.0,
            branch_label_line_height: 1.54,
            text_width_scale: 1.0,
            commit_label_font_size: 10.0,
            commit_label_line_height: 1.2,
            commit_label_offset_y: 20.0,
            commit_label_bg_offset_y: 10.5,
            commit_label_padding: 1.5,
            commit_label_bg_opacity: 0.5,
            commit_label_rotate_angle: -45.0,
            commit_label_rotate_translate_x_base: -6.0,
            commit_label_rotate_translate_x_scale: 8.0 / 25.0,
            commit_label_rotate_translate_x_width_offset: 8.0,
            commit_label_rotate_translate_y_base: 8.0,
            commit_label_rotate_translate_y_scale: 7.5 / 25.0,
            commit_label_tb_text_extra: 12.0,
            commit_label_tb_bg_extra: 16.0,
            commit_label_tb_text_offset_y: -10.0,
            commit_label_tb_bg_offset_y: -10.0,
            tag_label_font_size: 10.0,
            tag_label_line_height: 1.2,
            tag_text_offset_y: 13.0,
            tag_polygon_offset_y: 16.0,
            tag_spacing_y: 16.0,
            tag_padding_x: 3.0,
            tag_padding_y: 1.5,
            tag_hole_radius: 1.3,
            tag_rotate_translate: 10.0,
            tag_text_rotate_translate: 12.0,
            tag_rotate_angle: 45.0,
            tag_text_offset_x_tb: 4.0,
            tag_text_offset_y_tb: 2.0,
            arrow_reroute_radius: 8.0,
            arrow_radius: 16.0,
            lane_spacing: 8.0,
            lane_max_depth: 5,
            commit_radius: 8.0,
            merge_radius_outer: 7.5,
            merge_radius_inner: 5.0,
            highlight_outer_size: 16.0,
            highlight_inner_size: 10.0,
            reverse_cross_size: 4.0,
            reverse_stroke_width: 2.5,
            cherry_pick_dot_radius: 2.2,
            cherry_pick_dot_offset_x: 2.5,
            cherry_pick_dot_offset_y: 1.6,
            cherry_pick_stem_start_offset_y: 0.8,
            cherry_pick_stem_end_offset_y: -4.0,
            cherry_pick_stem_stroke_width: 0.8,
            cherry_pick_accent_color: "#fff".to_string(),
            arrow_stroke_width: 6.0,
            branch_stroke_width: 0.8,
            branch_dasharray: "2".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct C4Config {
    pub use_max_width: bool,
    pub diagram_margin_x: f32,
    pub diagram_margin_y: f32,
    pub c4_shape_margin: f32,
    pub c4_shape_padding: f32,
    pub width: f32,
    pub height: f32,
    pub box_margin: f32,
    pub c4_shape_in_row: usize,
    pub next_line_padding_x: f32,
    pub c4_boundary_in_row: usize,
    pub wrap: bool,
    pub wrap_padding: f32,
    pub text_line_height: f32,
    pub text_line_height_small_add: f32,
    pub text_line_height_small_threshold: f32,
    pub shape_corner_radius: f32,
    pub shape_stroke_width: f32,
    pub boundary_corner_radius: f32,
    pub person_icon_size: f32,
    pub db_ellipse_height: f32,
    pub queue_curve_radius: f32,
    pub boundary_stroke: String,
    pub boundary_dasharray: String,
    pub boundary_stroke_width: f32,
    pub boundary_fill: String,
    pub boundary_fill_opacity: f32,
    pub person_font_size: f32,
    pub person_font_family: String,
    pub person_font_weight: String,
    pub external_person_font_size: f32,
    pub external_person_font_family: String,
    pub external_person_font_weight: String,
    pub system_font_size: f32,
    pub system_font_family: String,
    pub system_font_weight: String,
    pub external_system_font_size: f32,
    pub external_system_font_family: String,
    pub external_system_font_weight: String,
    pub system_db_font_size: f32,
    pub system_db_font_family: String,
    pub system_db_font_weight: String,
    pub external_system_db_font_size: f32,
    pub external_system_db_font_family: String,
    pub external_system_db_font_weight: String,
    pub system_queue_font_size: f32,
    pub system_queue_font_family: String,
    pub system_queue_font_weight: String,
    pub external_system_queue_font_size: f32,
    pub external_system_queue_font_family: String,
    pub external_system_queue_font_weight: String,
    pub boundary_font_size: f32,
    pub boundary_font_family: String,
    pub boundary_font_weight: String,
    pub message_font_size: f32,
    pub message_font_family: String,
    pub message_font_weight: String,
    pub container_font_size: f32,
    pub container_font_family: String,
    pub container_font_weight: String,
    pub external_container_font_size: f32,
    pub external_container_font_family: String,
    pub external_container_font_weight: String,
    pub container_db_font_size: f32,
    pub container_db_font_family: String,
    pub container_db_font_weight: String,
    pub external_container_db_font_size: f32,
    pub external_container_db_font_family: String,
    pub external_container_db_font_weight: String,
    pub container_queue_font_size: f32,
    pub container_queue_font_family: String,
    pub container_queue_font_weight: String,
    pub external_container_queue_font_size: f32,
    pub external_container_queue_font_family: String,
    pub external_container_queue_font_weight: String,
    pub component_font_size: f32,
    pub component_font_family: String,
    pub component_font_weight: String,
    pub external_component_font_size: f32,
    pub external_component_font_family: String,
    pub external_component_font_weight: String,
    pub component_db_font_size: f32,
    pub component_db_font_family: String,
    pub component_db_font_weight: String,
    pub external_component_db_font_size: f32,
    pub external_component_db_font_family: String,
    pub external_component_db_font_weight: String,
    pub component_queue_font_size: f32,
    pub component_queue_font_family: String,
    pub component_queue_font_weight: String,
    pub external_component_queue_font_size: f32,
    pub external_component_queue_font_family: String,
    pub external_component_queue_font_weight: String,
    pub person_bg_color: String,
    pub person_border_color: String,
    pub external_person_bg_color: String,
    pub external_person_border_color: String,
    pub system_bg_color: String,
    pub system_border_color: String,
    pub system_db_bg_color: String,
    pub system_db_border_color: String,
    pub system_queue_bg_color: String,
    pub system_queue_border_color: String,
    pub external_system_bg_color: String,
    pub external_system_border_color: String,
    pub external_system_db_bg_color: String,
    pub external_system_db_border_color: String,
    pub external_system_queue_bg_color: String,
    pub external_system_queue_border_color: String,
    pub container_bg_color: String,
    pub container_border_color: String,
    pub container_db_bg_color: String,
    pub container_db_border_color: String,
    pub container_queue_bg_color: String,
    pub container_queue_border_color: String,
    pub external_container_bg_color: String,
    pub external_container_border_color: String,
    pub external_container_db_bg_color: String,
    pub external_container_db_border_color: String,
    pub external_container_queue_bg_color: String,
    pub external_container_queue_border_color: String,
    pub component_bg_color: String,
    pub component_border_color: String,
    pub component_db_bg_color: String,
    pub component_db_border_color: String,
    pub component_queue_bg_color: String,
    pub component_queue_border_color: String,
    pub external_component_bg_color: String,
    pub external_component_border_color: String,
    pub external_component_db_bg_color: String,
    pub external_component_db_border_color: String,
    pub external_component_queue_bg_color: String,
    pub external_component_queue_border_color: String,
}

impl Default for C4Config {
    fn default() -> Self {
        Self {
            use_max_width: true,
            diagram_margin_x: 32.0,
            diagram_margin_y: 8.0,
            c4_shape_margin: 32.0,
            c4_shape_padding: 16.0,
            width: 200.0,
            height: 56.0,
            box_margin: 8.0,
            c4_shape_in_row: 4,
            next_line_padding_x: 0.0,
            c4_boundary_in_row: 2,
            wrap: true,
            wrap_padding: 8.0,
            text_line_height: 1.0,
            text_line_height_small_add: 1.0,
            text_line_height_small_threshold: 14.0,
            shape_corner_radius: 2.5,
            shape_stroke_width: 0.5,
            boundary_corner_radius: 2.5,
            person_icon_size: 48.0,
            db_ellipse_height: 10.0,
            queue_curve_radius: 5.0,
            boundary_stroke: "#444444".to_string(),
            boundary_dasharray: "7.0,7.0".to_string(),
            boundary_stroke_width: 1.0,
            boundary_fill: "none".to_string(),
            boundary_fill_opacity: 0.0,
            person_font_size: 14.0,
            person_font_family: "\"Open Sans\", sans-serif".to_string(),
            person_font_weight: "normal".to_string(),
            external_person_font_size: 14.0,
            external_person_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_person_font_weight: "normal".to_string(),
            system_font_size: 14.0,
            system_font_family: "\"Open Sans\", sans-serif".to_string(),
            system_font_weight: "normal".to_string(),
            external_system_font_size: 14.0,
            external_system_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_system_font_weight: "normal".to_string(),
            system_db_font_size: 14.0,
            system_db_font_family: "\"Open Sans\", sans-serif".to_string(),
            system_db_font_weight: "normal".to_string(),
            external_system_db_font_size: 14.0,
            external_system_db_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_system_db_font_weight: "normal".to_string(),
            system_queue_font_size: 14.0,
            system_queue_font_family: "\"Open Sans\", sans-serif".to_string(),
            system_queue_font_weight: "normal".to_string(),
            external_system_queue_font_size: 14.0,
            external_system_queue_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_system_queue_font_weight: "normal".to_string(),
            boundary_font_size: 14.0,
            boundary_font_family: "\"Open Sans\", sans-serif".to_string(),
            boundary_font_weight: "normal".to_string(),
            message_font_size: 12.0,
            message_font_family: "\"Open Sans\", sans-serif".to_string(),
            message_font_weight: "normal".to_string(),
            container_font_size: 14.0,
            container_font_family: "\"Open Sans\", sans-serif".to_string(),
            container_font_weight: "normal".to_string(),
            external_container_font_size: 14.0,
            external_container_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_container_font_weight: "normal".to_string(),
            container_db_font_size: 14.0,
            container_db_font_family: "\"Open Sans\", sans-serif".to_string(),
            container_db_font_weight: "normal".to_string(),
            external_container_db_font_size: 14.0,
            external_container_db_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_container_db_font_weight: "normal".to_string(),
            container_queue_font_size: 14.0,
            container_queue_font_family: "\"Open Sans\", sans-serif".to_string(),
            container_queue_font_weight: "normal".to_string(),
            external_container_queue_font_size: 14.0,
            external_container_queue_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_container_queue_font_weight: "normal".to_string(),
            component_font_size: 14.0,
            component_font_family: "\"Open Sans\", sans-serif".to_string(),
            component_font_weight: "normal".to_string(),
            external_component_font_size: 14.0,
            external_component_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_component_font_weight: "normal".to_string(),
            component_db_font_size: 14.0,
            component_db_font_family: "\"Open Sans\", sans-serif".to_string(),
            component_db_font_weight: "normal".to_string(),
            external_component_db_font_size: 14.0,
            external_component_db_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_component_db_font_weight: "normal".to_string(),
            component_queue_font_size: 14.0,
            component_queue_font_family: "\"Open Sans\", sans-serif".to_string(),
            component_queue_font_weight: "normal".to_string(),
            external_component_queue_font_size: 14.0,
            external_component_queue_font_family: "\"Open Sans\", sans-serif".to_string(),
            external_component_queue_font_weight: "normal".to_string(),
            person_bg_color: "#08427B".to_string(),
            person_border_color: "#073B6F".to_string(),
            external_person_bg_color: "#686868".to_string(),
            external_person_border_color: "#8A8A8A".to_string(),
            system_bg_color: "#1168BD".to_string(),
            system_border_color: "#3C7FC0".to_string(),
            system_db_bg_color: "#1168BD".to_string(),
            system_db_border_color: "#3C7FC0".to_string(),
            system_queue_bg_color: "#1168BD".to_string(),
            system_queue_border_color: "#3C7FC0".to_string(),
            external_system_bg_color: "#999999".to_string(),
            external_system_border_color: "#8A8A8A".to_string(),
            external_system_db_bg_color: "#999999".to_string(),
            external_system_db_border_color: "#8A8A8A".to_string(),
            external_system_queue_bg_color: "#999999".to_string(),
            external_system_queue_border_color: "#8A8A8A".to_string(),
            container_bg_color: "#438DD5".to_string(),
            container_border_color: "#3C7FC0".to_string(),
            container_db_bg_color: "#438DD5".to_string(),
            container_db_border_color: "#3C7FC0".to_string(),
            container_queue_bg_color: "#438DD5".to_string(),
            container_queue_border_color: "#3C7FC0".to_string(),
            external_container_bg_color: "#B3B3B3".to_string(),
            external_container_border_color: "#A6A6A6".to_string(),
            external_container_db_bg_color: "#B3B3B3".to_string(),
            external_container_db_border_color: "#A6A6A6".to_string(),
            external_container_queue_bg_color: "#B3B3B3".to_string(),
            external_container_queue_border_color: "#A6A6A6".to_string(),
            component_bg_color: "#85BBF0".to_string(),
            component_border_color: "#78A8D8".to_string(),
            component_db_bg_color: "#85BBF0".to_string(),
            component_db_border_color: "#78A8D8".to_string(),
            component_queue_bg_color: "#85BBF0".to_string(),
            component_queue_border_color: "#78A8D8".to_string(),
            external_component_bg_color: "#CCCCCC".to_string(),
            external_component_border_color: "#BFBFBF".to_string(),
            external_component_db_bg_color: "#CCCCCC".to_string(),
            external_component_db_border_color: "#BFBFBF".to_string(),
            external_component_queue_bg_color: "#CCCCCC".to_string(),
            external_component_queue_border_color: "#BFBFBF".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum TreemapRenderMode {
    Error,
    #[default]
    Flowchart,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum PieRenderMode {
    #[default]
    Error,
    Chart,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineConfig {
    pub direction: String,
}

impl Default for TimelineConfig {
    fn default() -> Self {
        Self {
            direction: "LR".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowchartLayoutConfig {
    pub engine: FlowchartLayoutEngine,
    pub order_passes: usize,
    pub port_pad_ratio: f32,
    pub port_pad_min: f32,
    pub port_pad_max: f32,
    pub port_side_bias: f32,
    pub auto_spacing: FlowchartAutoSpacingConfig,
    pub routing: FlowchartRoutingConfig,
    pub objective: FlowchartObjectiveConfig,
}

impl Default for FlowchartLayoutConfig {
    fn default() -> Self {
        Self {
            engine: FlowchartLayoutEngine::Current,
            order_passes: 4,
            port_pad_ratio: 0.2,
            port_pad_min: 4.0,
            port_pad_max: 30.0,
            port_side_bias: 0.0,
            auto_spacing: FlowchartAutoSpacingConfig::default(),
            routing: FlowchartRoutingConfig::default(),
            objective: FlowchartObjectiveConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowchartObjectiveConfig {
    pub enabled: bool,
    pub max_aspect_ratio: f32,
    pub wrap_min_groups: usize,
    pub wrap_main_gap_scale: f32,
    pub wrap_cross_gap_scale: f32,
    pub edge_relax_passes: usize,
    pub edge_gap_floor_ratio: f32,
    pub edge_label_weight: f32,
    pub endpoint_label_weight: f32,
    pub backedge_cross_weight: f32,
}

impl Default for FlowchartObjectiveConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_aspect_ratio: 9.0,
            wrap_min_groups: 4,
            wrap_main_gap_scale: 1.15,
            wrap_cross_gap_scale: 1.35,
            edge_relax_passes: 6,
            edge_gap_floor_ratio: 0.55,
            edge_label_weight: 0.9,
            endpoint_label_weight: 0.75,
            backedge_cross_weight: 0.65,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowchartAutoSpacingBucket {
    pub min_nodes: usize,
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowchartAutoSpacingConfig {
    pub enabled: bool,
    pub min_spacing: f32,
    pub density_threshold: f32,
    pub dense_scale_floor: f32,
    pub buckets: Vec<FlowchartAutoSpacingBucket>,
}

impl Default for FlowchartAutoSpacingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_spacing: 24.0,
            density_threshold: 1.5,
            dense_scale_floor: 0.7,
            buckets: vec![
                FlowchartAutoSpacingBucket {
                    min_nodes: 0,
                    scale: 1.0,
                },
                FlowchartAutoSpacingBucket {
                    min_nodes: 50,
                    scale: 0.75,
                },
                FlowchartAutoSpacingBucket {
                    min_nodes: 80,
                    scale: 0.6,
                },
                FlowchartAutoSpacingBucket {
                    min_nodes: 120,
                    scale: 0.45,
                },
                FlowchartAutoSpacingBucket {
                    min_nodes: 160,
                    scale: 0.3,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowchartRoutingConfig {
    pub enable_grid_router: bool,
    pub grid_cell: f32,
    pub turn_penalty: f32,
    pub occupancy_weight: f32,
    pub max_steps: usize,
    pub snap_ports_to_grid: bool,
}

impl Default for FlowchartRoutingConfig {
    fn default() -> Self {
        Self {
            enable_grid_router: true,
            grid_cell: 16.0,
            turn_penalty: 0.6,
            occupancy_weight: 1.2,
            max_steps: 160_000,
            snap_ports_to_grid: true,
        }
    }
}

impl C4Config {
    /// The font size of a shape's text, by shape kind.
    pub(crate) fn shape_font_size(&self, kind: crate::ir::C4ShapeKind) -> f32 {
        use crate::ir::C4ShapeKind;
        match kind {
            C4ShapeKind::Person => self.person_font_size,
            C4ShapeKind::ExternalPerson => self.external_person_font_size,
            C4ShapeKind::System => self.system_font_size,
            C4ShapeKind::SystemDb => self.system_db_font_size,
            C4ShapeKind::SystemQueue => self.system_queue_font_size,
            C4ShapeKind::ExternalSystem => self.external_system_font_size,
            C4ShapeKind::ExternalSystemDb => self.external_system_db_font_size,
            C4ShapeKind::ExternalSystemQueue => self.external_system_queue_font_size,
            C4ShapeKind::Container => self.container_font_size,
            C4ShapeKind::ContainerDb => self.container_db_font_size,
            C4ShapeKind::ContainerQueue => self.container_queue_font_size,
            C4ShapeKind::ExternalContainer => self.external_container_font_size,
            C4ShapeKind::ExternalContainerDb => self.external_container_db_font_size,
            C4ShapeKind::ExternalContainerQueue => self.external_container_queue_font_size,
            C4ShapeKind::Component => self.component_font_size,
            C4ShapeKind::ComponentDb => self.component_db_font_size,
            C4ShapeKind::ComponentQueue => self.component_queue_font_size,
            C4ShapeKind::ExternalComponent => self.external_component_font_size,
            C4ShapeKind::ExternalComponentDb => self.external_component_db_font_size,
            C4ShapeKind::ExternalComponentQueue => self.external_component_queue_font_size,
        }
    }

    /// The `font-family` of a shape's text, by shape kind.
    pub(crate) fn shape_font_family(&self, kind: crate::ir::C4ShapeKind) -> &str {
        use crate::ir::C4ShapeKind;
        match kind {
            C4ShapeKind::Person => &self.person_font_family,
            C4ShapeKind::ExternalPerson => &self.external_person_font_family,
            C4ShapeKind::System => &self.system_font_family,
            C4ShapeKind::SystemDb => &self.system_db_font_family,
            C4ShapeKind::SystemQueue => &self.system_queue_font_family,
            C4ShapeKind::ExternalSystem => &self.external_system_font_family,
            C4ShapeKind::ExternalSystemDb => &self.external_system_db_font_family,
            C4ShapeKind::ExternalSystemQueue => &self.external_system_queue_font_family,
            C4ShapeKind::Container => &self.container_font_family,
            C4ShapeKind::ContainerDb => &self.container_db_font_family,
            C4ShapeKind::ContainerQueue => &self.container_queue_font_family,
            C4ShapeKind::ExternalContainer => &self.external_container_font_family,
            C4ShapeKind::ExternalContainerDb => &self.external_container_db_font_family,
            C4ShapeKind::ExternalContainerQueue => &self.external_container_queue_font_family,
            C4ShapeKind::Component => &self.component_font_family,
            C4ShapeKind::ComponentDb => &self.component_db_font_family,
            C4ShapeKind::ComponentQueue => &self.component_queue_font_family,
            C4ShapeKind::ExternalComponent => &self.external_component_font_family,
            C4ShapeKind::ExternalComponentDb => &self.external_component_db_font_family,
            C4ShapeKind::ExternalComponentQueue => &self.external_component_queue_font_family,
        }
    }

    /// The CSS `font-weight` of a shape's type and description text, by
    /// shape kind.
    pub(crate) fn shape_font_weight(&self, kind: crate::ir::C4ShapeKind) -> &str {
        use crate::ir::C4ShapeKind;
        match kind {
            C4ShapeKind::Person => &self.person_font_weight,
            C4ShapeKind::ExternalPerson => &self.external_person_font_weight,
            C4ShapeKind::System => &self.system_font_weight,
            C4ShapeKind::SystemDb => &self.system_db_font_weight,
            C4ShapeKind::SystemQueue => &self.system_queue_font_weight,
            C4ShapeKind::ExternalSystem => &self.external_system_font_weight,
            C4ShapeKind::ExternalSystemDb => &self.external_system_db_font_weight,
            C4ShapeKind::ExternalSystemQueue => &self.external_system_queue_font_weight,
            C4ShapeKind::Container => &self.container_font_weight,
            C4ShapeKind::ContainerDb => &self.container_db_font_weight,
            C4ShapeKind::ContainerQueue => &self.container_queue_font_weight,
            C4ShapeKind::ExternalContainer => &self.external_container_font_weight,
            C4ShapeKind::ExternalContainerDb => &self.external_container_db_font_weight,
            C4ShapeKind::ExternalContainerQueue => &self.external_container_queue_font_weight,
            C4ShapeKind::Component => &self.component_font_weight,
            C4ShapeKind::ComponentDb => &self.component_db_font_weight,
            C4ShapeKind::ComponentQueue => &self.component_queue_font_weight,
            C4ShapeKind::ExternalComponent => &self.external_component_font_weight,
            C4ShapeKind::ExternalComponentDb => &self.external_component_db_font_weight,
            C4ShapeKind::ExternalComponentQueue => &self.external_component_queue_font_weight,
        }
    }
}
