//! `flowchart`, `requirement` and `mindmap` sections of the config file.

use crate::config::file::{FlowchartConfig, MindmapConfigFile, RequirementConfigFile};
use crate::config::{LayoutConfig, MindmapConfig, RequirementConfig};

pub(in crate::config) fn apply_flowchart(layout: &mut LayoutConfig, mut file: FlowchartConfig) {
    set_each_if_given!(layout from file:
        node_spacing,
        rank_spacing,
    );
    let flowchart = &mut layout.flowchart;
    set_each_if_given!(flowchart from file:
        engine,
        order_passes,
        port_pad_ratio,
        port_pad_min,
        port_pad_max,
        port_side_bias,
    );
    if let Some(mut file) = file.auto_spacing {
        let auto_spacing = &mut flowchart.auto_spacing;
        set_each_if_given!(auto_spacing from file:
            enabled,
            min_spacing,
            density_threshold,
            dense_scale_floor,
            buckets,
        );
    }
    if let Some(mut file) = file.routing {
        let routing = &mut flowchart.routing;
        set_each_if_given!(routing from file:
            enable_grid_router,
            grid_cell,
            turn_penalty,
            occupancy_weight,
            max_steps,
            snap_ports_to_grid,
        );
    }
    if let Some(mut file) = file.objective {
        let objective = &mut flowchart.objective;
        set_each_if_given!(objective from file:
            enabled,
            max_aspect_ratio,
            wrap_min_groups,
            wrap_main_gap_scale,
            wrap_cross_gap_scale,
            edge_relax_passes,
            edge_gap_floor_ratio,
            edge_label_weight,
            endpoint_label_weight,
            backedge_cross_weight,
        );
    }
}

pub(super) fn apply_requirement(
    requirement: &mut RequirementConfig,
    mut file: RequirementConfigFile,
) {
    set_each_if_given!(requirement from file:
        fill,
        box_stroke,
        box_stroke_width,
        stroke,
        stroke_width,
        label_color,
        divider_color,
        divider_width,
        header_band_height,
        header_line_gap,
        label_padding_x,
        label_padding_y,
        edge_stroke,
        edge_dasharray,
        edge_stroke_width,
        edge_label_color,
        edge_label_background,
        edge_label_padding_x,
        edge_label_padding_y,
        edge_label_brackets,
        render_padding_x,
        render_padding_y,
    );
}

pub(in crate::config) fn apply_mindmap(mindmap: &mut MindmapConfig, mut file: MindmapConfigFile) {
    set_each_if_given!(mindmap from file:
        use_max_width,
        padding,
        max_node_width,
        layout_algorithm,
        node_spacing,
        rank_spacing,
        node_spacing_multiplier,
        rank_spacing_multiplier,
        text_width_scale,
        rounded_padding,
        rect_padding,
        circle_padding,
        hexagon_padding_multiplier,
        default_corner_radius,
        edge_depth_base_width,
        edge_depth_step,
        divider_line_width,
        section_colors,
        section_label_colors,
        section_line_colors,
        root_fill,
        root_text,
        edge_color,
    );
}
