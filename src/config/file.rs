use super::{FlowchartAutoSpacingBucket, FlowchartLayoutEngine, PieRenderMode, TreemapRenderMode};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use std::str::FromStr;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ThemeVariables {
    pub(super) font_family: Option<String>,
    pub(super) font_size: Option<f32>,
    pub(super) primary_color: Option<String>,
    pub(super) primary_text_color: Option<String>,
    pub(super) primary_border_color: Option<String>,
    pub(super) line_color: Option<String>,
    pub(super) secondary_color: Option<String>,
    pub(super) tertiary_color: Option<String>,
    pub(super) text_color: Option<String>,
    pub(super) edge_label_background: Option<String>,
    pub(super) cluster_bkg: Option<String>,
    pub(super) cluster_border: Option<String>,
    pub(super) background: Option<String>,
    pub(super) actor_bkg: Option<String>,
    pub(super) actor_border: Option<String>,
    pub(super) actor_line: Option<String>,
    pub(super) note_bkg: Option<String>,
    pub(super) note_border_color: Option<String>,
    pub(super) activation_bkg_color: Option<String>,
    pub(super) activation_border_color: Option<String>,
    pub(super) git0: Option<String>,
    pub(super) git1: Option<String>,
    pub(super) git2: Option<String>,
    pub(super) git3: Option<String>,
    pub(super) git4: Option<String>,
    pub(super) git5: Option<String>,
    pub(super) git6: Option<String>,
    pub(super) git7: Option<String>,
    pub(super) git_inv0: Option<String>,
    pub(super) git_inv1: Option<String>,
    pub(super) git_inv2: Option<String>,
    pub(super) git_inv3: Option<String>,
    pub(super) git_inv4: Option<String>,
    pub(super) git_inv5: Option<String>,
    pub(super) git_inv6: Option<String>,
    pub(super) git_inv7: Option<String>,
    pub(super) git_branch_label0: Option<String>,
    pub(super) git_branch_label1: Option<String>,
    pub(super) git_branch_label2: Option<String>,
    pub(super) git_branch_label3: Option<String>,
    pub(super) git_branch_label4: Option<String>,
    pub(super) git_branch_label5: Option<String>,
    pub(super) git_branch_label6: Option<String>,
    pub(super) git_branch_label7: Option<String>,
    pub(super) commit_label_color: Option<String>,
    pub(super) commit_label_background: Option<String>,
    pub(super) tag_label_color: Option<String>,
    pub(super) tag_label_background: Option<String>,
    pub(super) tag_label_border: Option<String>,
    pub(super) pie1: Option<String>,
    pub(super) pie2: Option<String>,
    pub(super) pie3: Option<String>,
    pub(super) pie4: Option<String>,
    pub(super) pie5: Option<String>,
    pub(super) pie6: Option<String>,
    pub(super) pie7: Option<String>,
    pub(super) pie8: Option<String>,
    pub(super) pie9: Option<String>,
    pub(super) pie10: Option<String>,
    pub(super) pie11: Option<String>,
    pub(super) pie12: Option<String>,
    pub(super) pie_title_text_size: Option<NumberOrString>,
    pub(super) pie_title_text_color: Option<String>,
    pub(super) pie_section_text_size: Option<NumberOrString>,
    pub(super) pie_section_text_color: Option<String>,
    pub(super) pie_legend_text_size: Option<NumberOrString>,
    pub(super) pie_legend_text_color: Option<String>,
    pub(super) pie_stroke_color: Option<String>,
    pub(super) pie_stroke_width: Option<NumberOrString>,
    pub(super) pie_outer_stroke_width: Option<NumberOrString>,
    pub(super) pie_outer_stroke_color: Option<String>,
    pub(super) pie_opacity: Option<NumberOrString>,
}

/// A number that may also be written as text: `14` or `"14"`. Text that is
/// not a number (`"bold"`) is kept for settings that take either.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum NumberOrString<N = f32> {
    Number(N),
    String(String),
}

impl<N: Copy + FromStr> NumberOrString<N> {
    /// The number, or `None` for text that is not one.
    pub(super) fn as_number(&self) -> Option<N> {
        match self {
            NumberOrString::Number(val) => Some(*val),
            NumberOrString::String(val) => val.trim().parse::<N>().ok(),
        }
    }
}

impl NumberOrString {
    pub(super) fn as_f32(&self) -> Option<f32> {
        self.as_number()
    }

    pub(super) fn as_string(&self) -> String {
        match self {
            NumberOrString::Number(val) => format!("{}", val),
            NumberOrString::String(val) => val.clone(),
        }
    }
}

/// A flowchart layout engine name, in any letter case (`"dagre"` or
/// `"Dagre"`).
#[derive(Debug)]
pub(super) struct EngineName(pub(super) FlowchartLayoutEngine);

impl<'de> Deserialize<'de> for EngineName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        let engine = match name.to_ascii_lowercase().as_str() {
            "current" => FlowchartLayoutEngine::Current,
            "dagre" => FlowchartLayoutEngine::Dagre,
            "auto" => FlowchartLayoutEngine::Auto,
            _ => {
                return Err(D::Error::unknown_variant(
                    &name,
                    &["current", "dagre", "auto"],
                ));
            }
        };
        Ok(EngineName(engine))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FlowchartConfig {
    pub(super) node_spacing: Option<f32>,
    pub(super) rank_spacing: Option<f32>,
    pub(super) engine: Option<EngineName>,
    pub(super) order_passes: Option<usize>,
    pub(super) port_pad_ratio: Option<f32>,
    pub(super) port_pad_min: Option<f32>,
    pub(super) port_pad_max: Option<f32>,
    pub(super) port_side_bias: Option<f32>,
    pub(super) auto_spacing: Option<FlowchartAutoSpacingConfigFile>,
    pub(super) routing: Option<FlowchartRoutingConfigFile>,
    pub(super) objective: Option<FlowchartObjectiveConfigFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FlowchartAutoSpacingConfigFile {
    pub(super) enabled: Option<bool>,
    pub(super) min_spacing: Option<f32>,
    pub(super) density_threshold: Option<f32>,
    pub(super) dense_scale_floor: Option<f32>,
    pub(super) buckets: Option<Vec<FlowchartAutoSpacingBucket>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FlowchartRoutingConfigFile {
    pub(super) enable_grid_router: Option<bool>,
    pub(super) grid_cell: Option<f32>,
    pub(super) turn_penalty: Option<f32>,
    pub(super) occupancy_weight: Option<f32>,
    pub(super) max_steps: Option<usize>,
    pub(super) snap_ports_to_grid: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FlowchartObjectiveConfigFile {
    pub(super) enabled: Option<bool>,
    pub(super) max_aspect_ratio: Option<f32>,
    pub(super) wrap_min_groups: Option<usize>,
    pub(super) wrap_main_gap_scale: Option<f32>,
    pub(super) wrap_cross_gap_scale: Option<f32>,
    pub(super) edge_relax_passes: Option<usize>,
    pub(super) edge_gap_floor_ratio: Option<f32>,
    pub(super) edge_label_weight: Option<f32>,
    pub(super) endpoint_label_weight: Option<f32>,
    pub(super) backedge_cross_weight: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct PieConfigFile {
    pub(super) render_mode: Option<PieRenderMode>,
    pub(super) use_max_width: Option<bool>,
    pub(super) text_position: Option<f32>,
    pub(super) height: Option<f32>,
    pub(super) margin: Option<f32>,
    pub(super) legend_rect_size: Option<f32>,
    pub(super) legend_spacing: Option<f32>,
    pub(super) legend_horizontal_multiplier: Option<f32>,
    pub(super) min_percent: Option<f32>,
    pub(super) error_message: Option<String>,
    pub(super) error_version: Option<String>,
    pub(super) error_viewbox_width: Option<f32>,
    pub(super) error_viewbox_height: Option<f32>,
    pub(super) error_render_width: Option<f32>,
    pub(super) error_render_height: Option<f32>,
    pub(super) error_text_x: Option<f32>,
    pub(super) error_text_y: Option<f32>,
    pub(super) error_text_size: Option<f32>,
    pub(super) error_version_x: Option<f32>,
    pub(super) error_version_y: Option<f32>,
    pub(super) error_version_size: Option<f32>,
    pub(super) icon_scale: Option<f32>,
    pub(super) icon_tx: Option<f32>,
    pub(super) icon_ty: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct RequirementConfigFile {
    pub(super) fill: Option<String>,
    pub(super) box_stroke: Option<String>,
    pub(super) box_stroke_width: Option<f32>,
    pub(super) stroke: Option<String>,
    pub(super) stroke_width: Option<f32>,
    pub(super) label_color: Option<String>,
    pub(super) divider_color: Option<String>,
    pub(super) divider_width: Option<f32>,
    pub(super) header_band_height: Option<f32>,
    pub(super) header_line_gap: Option<f32>,
    pub(super) label_padding_x: Option<f32>,
    pub(super) label_padding_y: Option<f32>,
    pub(super) edge_stroke: Option<String>,
    pub(super) edge_dasharray: Option<String>,
    pub(super) edge_stroke_width: Option<f32>,
    pub(super) edge_label_color: Option<String>,
    pub(super) edge_label_background: Option<String>,
    pub(super) edge_label_padding_x: Option<f32>,
    pub(super) edge_label_padding_y: Option<f32>,
    pub(super) edge_label_brackets: Option<bool>,
    pub(super) render_padding_x: Option<f32>,
    pub(super) render_padding_y: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct MindmapConfigFile {
    pub(super) use_max_width: Option<bool>,
    pub(super) padding: Option<f32>,
    pub(super) max_node_width: Option<f32>,
    pub(super) layout_algorithm: Option<String>,
    pub(super) node_spacing: Option<f32>,
    pub(super) rank_spacing: Option<f32>,
    pub(super) node_spacing_multiplier: Option<f32>,
    pub(super) rank_spacing_multiplier: Option<f32>,
    pub(super) text_width_scale: Option<f32>,
    pub(super) rounded_padding: Option<f32>,
    pub(super) rect_padding: Option<f32>,
    pub(super) circle_padding: Option<f32>,
    pub(super) hexagon_padding_multiplier: Option<f32>,
    #[serde(alias = "default_corner_radius")]
    pub(super) default_corner_radius: Option<f32>,
    #[serde(alias = "edge_depth_base_width")]
    pub(super) edge_depth_base_width: Option<f32>,
    #[serde(alias = "edge_depth_step")]
    pub(super) edge_depth_step: Option<f32>,
    pub(super) divider_line_width: Option<f32>,
    #[serde(alias = "section_colors")]
    pub(super) section_colors: Option<Vec<String>>,
    #[serde(alias = "section_label_colors")]
    pub(super) section_label_colors: Option<Vec<String>>,
    #[serde(alias = "section_line_colors")]
    pub(super) section_line_colors: Option<Vec<String>>,
    #[serde(alias = "root_fill")]
    pub(super) root_fill: Option<String>,
    #[serde(alias = "root_text")]
    pub(super) root_text: Option<String>,
    #[serde(alias = "edge_color")]
    pub(super) edge_color: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct GitGraphConfigFile {
    pub(super) diagram_padding: Option<f32>,
    pub(super) title_top_margin: Option<f32>,
    pub(super) use_max_width: Option<bool>,
    pub(super) main_branch_name: Option<String>,
    pub(super) main_branch_order: Option<f32>,
    pub(super) show_commit_label: Option<bool>,
    pub(super) show_branches: Option<bool>,
    pub(super) rotate_commit_label: Option<bool>,
    pub(super) parallel_commits: Option<bool>,
    pub(super) commit_step: Option<f32>,
    pub(super) layout_offset: Option<f32>,
    pub(super) default_pos: Option<f32>,
    pub(super) branch_spacing: Option<f32>,
    pub(super) branch_spacing_rotate_extra: Option<f32>,
    pub(super) branch_label_rotate_extra: Option<f32>,
    pub(super) branch_label_translate_x: Option<f32>,
    pub(super) branch_label_bg_offset_x: Option<f32>,
    pub(super) branch_label_bg_offset_y: Option<f32>,
    pub(super) branch_label_bg_pad_x: Option<f32>,
    pub(super) branch_label_bg_pad_y: Option<f32>,
    pub(super) branch_label_text_offset_x: Option<f32>,
    pub(super) branch_label_text_offset_y: Option<f32>,
    pub(super) branch_label_tb_bg_offset_x: Option<f32>,
    pub(super) branch_label_tb_text_offset_x: Option<f32>,
    pub(super) branch_label_tb_offset_y: Option<f32>,
    pub(super) branch_label_bt_offset_y: Option<f32>,
    pub(super) branch_label_corner_radius: Option<f32>,
    pub(super) branch_label_font_size: Option<f32>,
    pub(super) branch_label_line_height: Option<f32>,
    pub(super) text_width_scale: Option<f32>,
    pub(super) commit_label_font_size: Option<f32>,
    pub(super) commit_label_line_height: Option<f32>,
    pub(super) commit_label_offset_y: Option<f32>,
    pub(super) commit_label_bg_offset_y: Option<f32>,
    pub(super) commit_label_padding: Option<f32>,
    pub(super) commit_label_bg_opacity: Option<f32>,
    pub(super) commit_label_rotate_angle: Option<f32>,
    pub(super) commit_label_rotate_translate_x_base: Option<f32>,
    pub(super) commit_label_rotate_translate_x_scale: Option<f32>,
    pub(super) commit_label_rotate_translate_x_width_offset: Option<f32>,
    pub(super) commit_label_rotate_translate_y_base: Option<f32>,
    pub(super) commit_label_rotate_translate_y_scale: Option<f32>,
    pub(super) commit_label_tb_text_extra: Option<f32>,
    pub(super) commit_label_tb_bg_extra: Option<f32>,
    pub(super) commit_label_tb_text_offset_y: Option<f32>,
    pub(super) commit_label_tb_bg_offset_y: Option<f32>,
    pub(super) tag_label_font_size: Option<f32>,
    pub(super) tag_label_line_height: Option<f32>,
    pub(super) tag_text_offset_y: Option<f32>,
    pub(super) tag_polygon_offset_y: Option<f32>,
    pub(super) tag_spacing_y: Option<f32>,
    pub(super) tag_padding_x: Option<f32>,
    pub(super) tag_padding_y: Option<f32>,
    pub(super) tag_hole_radius: Option<f32>,
    pub(super) tag_rotate_translate: Option<f32>,
    pub(super) tag_text_rotate_translate: Option<f32>,
    pub(super) tag_rotate_angle: Option<f32>,
    pub(super) tag_text_offset_x_tb: Option<f32>,
    pub(super) tag_text_offset_y_tb: Option<f32>,
    pub(super) arrow_reroute_radius: Option<f32>,
    pub(super) arrow_radius: Option<f32>,
    pub(super) lane_spacing: Option<f32>,
    pub(super) lane_max_depth: Option<usize>,
    pub(super) commit_radius: Option<f32>,
    pub(super) merge_radius_outer: Option<f32>,
    pub(super) merge_radius_inner: Option<f32>,
    pub(super) highlight_outer_size: Option<f32>,
    pub(super) highlight_inner_size: Option<f32>,
    pub(super) reverse_cross_size: Option<f32>,
    pub(super) reverse_stroke_width: Option<f32>,
    pub(super) cherry_pick_dot_radius: Option<f32>,
    pub(super) cherry_pick_dot_offset_x: Option<f32>,
    pub(super) cherry_pick_dot_offset_y: Option<f32>,
    pub(super) cherry_pick_stem_start_offset_y: Option<f32>,
    pub(super) cherry_pick_stem_end_offset_y: Option<f32>,
    pub(super) cherry_pick_stem_stroke_width: Option<f32>,
    pub(super) cherry_pick_accent_color: Option<String>,
    pub(super) arrow_stroke_width: Option<f32>,
    pub(super) branch_stroke_width: Option<f32>,
    pub(super) branch_dasharray: Option<String>,
    pub(super) commit_spacing: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
/// Every number in the `c4` section may also be written as text (`"14"`),
/// as mermaid's C4 config often is.
pub(super) struct C4ConfigFile {
    pub(super) use_max_width: Option<bool>,
    pub(super) diagram_margin_x: Option<NumberOrString>,
    pub(super) diagram_margin_y: Option<NumberOrString>,
    pub(super) c4_shape_margin: Option<NumberOrString>,
    pub(super) c4_shape_padding: Option<NumberOrString>,
    pub(super) width: Option<NumberOrString>,
    pub(super) height: Option<NumberOrString>,
    pub(super) box_margin: Option<NumberOrString>,
    pub(super) c4_shape_in_row: Option<NumberOrString<usize>>,
    pub(super) next_line_padding_x: Option<NumberOrString>,
    pub(super) c4_boundary_in_row: Option<NumberOrString<usize>>,
    pub(super) wrap: Option<bool>,
    pub(super) wrap_padding: Option<NumberOrString>,
    pub(super) text_line_height: Option<NumberOrString>,
    pub(super) text_line_height_small_add: Option<NumberOrString>,
    pub(super) text_line_height_small_threshold: Option<NumberOrString>,
    pub(super) shape_corner_radius: Option<NumberOrString>,
    pub(super) shape_stroke_width: Option<NumberOrString>,
    pub(super) boundary_corner_radius: Option<NumberOrString>,
    pub(super) person_icon_size: Option<NumberOrString>,
    pub(super) db_ellipse_height: Option<NumberOrString>,
    pub(super) queue_curve_radius: Option<NumberOrString>,
    pub(super) boundary_stroke: Option<String>,
    pub(super) boundary_dasharray: Option<String>,
    pub(super) boundary_stroke_width: Option<NumberOrString>,
    pub(super) boundary_fill: Option<String>,
    pub(super) boundary_fill_opacity: Option<NumberOrString>,
    pub(super) person_font_size: Option<NumberOrString>,
    pub(super) person_font_family: Option<String>,
    pub(super) person_font_weight: Option<NumberOrString>,
    pub(super) external_person_font_size: Option<NumberOrString>,
    pub(super) external_person_font_family: Option<String>,
    pub(super) external_person_font_weight: Option<NumberOrString>,
    pub(super) system_font_size: Option<NumberOrString>,
    pub(super) system_font_family: Option<String>,
    pub(super) system_font_weight: Option<NumberOrString>,
    pub(super) external_system_font_size: Option<NumberOrString>,
    pub(super) external_system_font_family: Option<String>,
    pub(super) external_system_font_weight: Option<NumberOrString>,
    pub(super) system_db_font_size: Option<NumberOrString>,
    pub(super) system_db_font_family: Option<String>,
    pub(super) system_db_font_weight: Option<NumberOrString>,
    pub(super) external_system_db_font_size: Option<NumberOrString>,
    pub(super) external_system_db_font_family: Option<String>,
    pub(super) external_system_db_font_weight: Option<NumberOrString>,
    pub(super) system_queue_font_size: Option<NumberOrString>,
    pub(super) system_queue_font_family: Option<String>,
    pub(super) system_queue_font_weight: Option<NumberOrString>,
    pub(super) external_system_queue_font_size: Option<NumberOrString>,
    pub(super) external_system_queue_font_family: Option<String>,
    pub(super) external_system_queue_font_weight: Option<NumberOrString>,
    pub(super) boundary_font_size: Option<NumberOrString>,
    pub(super) boundary_font_family: Option<String>,
    pub(super) boundary_font_weight: Option<NumberOrString>,
    pub(super) message_font_size: Option<NumberOrString>,
    pub(super) message_font_family: Option<String>,
    pub(super) message_font_weight: Option<NumberOrString>,
    pub(super) container_font_size: Option<NumberOrString>,
    pub(super) container_font_family: Option<String>,
    pub(super) container_font_weight: Option<NumberOrString>,
    pub(super) external_container_font_size: Option<NumberOrString>,
    pub(super) external_container_font_family: Option<String>,
    pub(super) external_container_font_weight: Option<NumberOrString>,
    pub(super) container_db_font_size: Option<NumberOrString>,
    pub(super) container_db_font_family: Option<String>,
    pub(super) container_db_font_weight: Option<NumberOrString>,
    pub(super) external_container_db_font_size: Option<NumberOrString>,
    pub(super) external_container_db_font_family: Option<String>,
    pub(super) external_container_db_font_weight: Option<NumberOrString>,
    pub(super) container_queue_font_size: Option<NumberOrString>,
    pub(super) container_queue_font_family: Option<String>,
    pub(super) container_queue_font_weight: Option<NumberOrString>,
    pub(super) external_container_queue_font_size: Option<NumberOrString>,
    pub(super) external_container_queue_font_family: Option<String>,
    pub(super) external_container_queue_font_weight: Option<NumberOrString>,
    pub(super) component_font_size: Option<NumberOrString>,
    pub(super) component_font_family: Option<String>,
    pub(super) component_font_weight: Option<NumberOrString>,
    pub(super) external_component_font_size: Option<NumberOrString>,
    pub(super) external_component_font_family: Option<String>,
    pub(super) external_component_font_weight: Option<NumberOrString>,
    pub(super) component_db_font_size: Option<NumberOrString>,
    pub(super) component_db_font_family: Option<String>,
    pub(super) component_db_font_weight: Option<NumberOrString>,
    pub(super) external_component_db_font_size: Option<NumberOrString>,
    pub(super) external_component_db_font_family: Option<String>,
    pub(super) external_component_db_font_weight: Option<NumberOrString>,
    pub(super) component_queue_font_size: Option<NumberOrString>,
    pub(super) component_queue_font_family: Option<String>,
    pub(super) component_queue_font_weight: Option<NumberOrString>,
    pub(super) external_component_queue_font_size: Option<NumberOrString>,
    pub(super) external_component_queue_font_family: Option<String>,
    pub(super) external_component_queue_font_weight: Option<NumberOrString>,
    pub(super) person_bg_color: Option<String>,
    pub(super) person_border_color: Option<String>,
    pub(super) external_person_bg_color: Option<String>,
    pub(super) external_person_border_color: Option<String>,
    pub(super) system_bg_color: Option<String>,
    pub(super) system_border_color: Option<String>,
    pub(super) system_db_bg_color: Option<String>,
    pub(super) system_db_border_color: Option<String>,
    pub(super) system_queue_bg_color: Option<String>,
    pub(super) system_queue_border_color: Option<String>,
    pub(super) external_system_bg_color: Option<String>,
    pub(super) external_system_border_color: Option<String>,
    pub(super) external_system_db_bg_color: Option<String>,
    pub(super) external_system_db_border_color: Option<String>,
    pub(super) external_system_queue_bg_color: Option<String>,
    pub(super) external_system_queue_border_color: Option<String>,
    pub(super) container_bg_color: Option<String>,
    pub(super) container_border_color: Option<String>,
    pub(super) container_db_bg_color: Option<String>,
    pub(super) container_db_border_color: Option<String>,
    pub(super) container_queue_bg_color: Option<String>,
    pub(super) container_queue_border_color: Option<String>,
    pub(super) external_container_bg_color: Option<String>,
    pub(super) external_container_border_color: Option<String>,
    pub(super) external_container_db_bg_color: Option<String>,
    pub(super) external_container_db_border_color: Option<String>,
    pub(super) external_container_queue_bg_color: Option<String>,
    pub(super) external_container_queue_border_color: Option<String>,
    pub(super) component_bg_color: Option<String>,
    pub(super) component_border_color: Option<String>,
    pub(super) component_db_bg_color: Option<String>,
    pub(super) component_db_border_color: Option<String>,
    pub(super) component_queue_bg_color: Option<String>,
    pub(super) component_queue_border_color: Option<String>,
    pub(super) external_component_bg_color: Option<String>,
    pub(super) external_component_border_color: Option<String>,
    pub(super) external_component_db_bg_color: Option<String>,
    pub(super) external_component_db_border_color: Option<String>,
    pub(super) external_component_queue_bg_color: Option<String>,
    pub(super) external_component_queue_border_color: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct TreemapConfigFile {
    pub(super) render_mode: Option<TreemapRenderMode>,
    pub(super) width: Option<f32>,
    pub(super) height: Option<f32>,
    pub(super) padding: Option<f32>,
    pub(super) gap: Option<f32>,
    pub(super) label_padding_x: Option<f32>,
    pub(super) label_padding_y: Option<f32>,
    pub(super) min_label_area: Option<f32>,
    pub(super) error_message: Option<String>,
    pub(super) error_version: Option<String>,
    pub(super) error_viewbox_width: Option<f32>,
    pub(super) error_viewbox_height: Option<f32>,
    pub(super) error_render_width: Option<f32>,
    pub(super) error_render_height: Option<f32>,
    pub(super) error_text_x: Option<f32>,
    pub(super) error_text_y: Option<f32>,
    pub(super) error_text_size: Option<f32>,
    pub(super) error_version_x: Option<f32>,
    pub(super) error_version_y: Option<f32>,
    pub(super) error_version_size: Option<f32>,
    pub(super) icon_scale: Option<f32>,
    pub(super) icon_tx: Option<f32>,
    pub(super) icon_ty: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimelineConfigFile {
    pub(super) default_direction: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ConfigFile {
    pub(super) theme: Option<String>,
    #[serde(rename = "themeCSS")]
    pub(super) theme_css: Option<String>,
    pub(super) theme_variables: Option<ThemeVariables>,
    pub(super) preferred_aspect_ratio: Option<NumberOrString>,
    pub(super) fast_text_metrics: Option<bool>,
    pub(super) flowchart: Option<FlowchartConfig>,
    pub(super) pie: Option<PieConfigFile>,
    pub(super) requirement: Option<RequirementConfigFile>,
    pub(super) mindmap: Option<MindmapConfigFile>,
    #[serde(rename = "gitGraph")]
    pub(super) gitgraph: Option<GitGraphConfigFile>,
    pub(super) c4: Option<C4ConfigFile>,
    pub(super) treemap: Option<TreemapConfigFile>,
    pub(super) timeline: Option<TimelineConfigFile>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mindmap_config_accepts_documented_snake_case_keys() {
        let parsed: ConfigFile = serde_json::from_str(
            r##"{
                "mindmap": {
                    "default_corner_radius": 0,
                    "edge_depth_base_width": 3,
                    "edge_depth_step": 0,
                    "section_colors": ["#111111"],
                    "section_label_colors": ["#222222"],
                    "section_line_colors": ["#333333"],
                    "root_fill": "#444444",
                    "root_text": "#555555",
                    "edge_color": "#666666"
                }
            }"##,
        )
        .expect("snake_case mindmap config should parse");
        let mindmap = parsed.mindmap.expect("mindmap config");

        assert_eq!(mindmap.default_corner_radius, Some(0.0));
        assert_eq!(mindmap.edge_depth_base_width, Some(3.0));
        assert_eq!(mindmap.edge_depth_step, Some(0.0));
        assert_eq!(mindmap.section_colors, Some(vec!["#111111".to_string()]));
        assert_eq!(
            mindmap.section_label_colors,
            Some(vec!["#222222".to_string()])
        );
        assert_eq!(
            mindmap.section_line_colors,
            Some(vec!["#333333".to_string()])
        );
        assert_eq!(mindmap.root_fill, Some("#444444".to_string()));
        assert_eq!(mindmap.root_text, Some("#555555".to_string()));
        assert_eq!(mindmap.edge_color, Some("#666666".to_string()));
    }

    #[test]
    fn mindmap_config_accepts_camel_case_edge_color() {
        let parsed: ConfigFile = serde_json::from_str(r##"{"mindmap":{"edgeColor":"#ff0000"}}"##)
            .expect("camelCase mindmap edgeColor should parse");
        let mindmap = parsed.mindmap.expect("mindmap config");
        assert_eq!(mindmap.edge_color, Some("#ff0000".to_string()));
    }

    #[test]
    fn timeline_config_accepts_default_direction() {
        let parsed: ConfigFile = serde_json::from_str(r#"{"timeline":{"defaultDirection":"TD"}}"#)
            .expect("timeline config should parse");
        let timeline = parsed.timeline.expect("timeline config");

        assert_eq!(timeline.default_direction.as_deref(), Some("TD"));
    }

    #[test]
    fn fast_text_metrics_parses_from_camel_case() {
        let parsed: ConfigFile =
            serde_json::from_str(r##"{"fastTextMetrics": true}"##).expect("should parse");
        assert_eq!(parsed.fast_text_metrics, Some(true));
    }
}
