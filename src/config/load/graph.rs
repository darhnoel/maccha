//! `flowchart`, `requirement` and `mindmap` sections of the config file.

use crate::config::Config;
use crate::config::file::{FlowchartConfig, MindmapConfigFile, RequirementConfigFile};

pub(super) fn apply_flowchart(config: &mut Config, flow: FlowchartConfig) {
    if let Some(v) = flow.node_spacing {
        config.layout.node_spacing = v;
    }
    if let Some(v) = flow.rank_spacing {
        config.layout.rank_spacing = v;
    }
    if let Some(v) = flow.engine {
        config.layout.flowchart.engine = v;
    }
    if let Some(v) = flow.order_passes {
        config.layout.flowchart.order_passes = v;
    }
    if let Some(v) = flow.port_pad_ratio {
        config.layout.flowchart.port_pad_ratio = v;
    }
    if let Some(v) = flow.port_pad_min {
        config.layout.flowchart.port_pad_min = v;
    }
    if let Some(v) = flow.port_pad_max {
        config.layout.flowchart.port_pad_max = v;
    }
    if let Some(v) = flow.port_side_bias {
        config.layout.flowchart.port_side_bias = v;
    }
    if let Some(auto) = flow.auto_spacing {
        if let Some(v) = auto.enabled {
            config.layout.flowchart.auto_spacing.enabled = v;
        }
        if let Some(v) = auto.min_spacing {
            config.layout.flowchart.auto_spacing.min_spacing = v;
        }
        if let Some(v) = auto.density_threshold {
            config.layout.flowchart.auto_spacing.density_threshold = v;
        }
        if let Some(v) = auto.dense_scale_floor {
            config.layout.flowchart.auto_spacing.dense_scale_floor = v;
        }
        if let Some(v) = auto.buckets {
            config.layout.flowchart.auto_spacing.buckets = v;
        }
    }
    if let Some(routing) = flow.routing {
        if let Some(v) = routing.enable_grid_router {
            config.layout.flowchart.routing.enable_grid_router = v;
        }
        if let Some(v) = routing.grid_cell {
            config.layout.flowchart.routing.grid_cell = v;
        }
        if let Some(v) = routing.turn_penalty {
            config.layout.flowchart.routing.turn_penalty = v;
        }
        if let Some(v) = routing.occupancy_weight {
            config.layout.flowchart.routing.occupancy_weight = v;
        }
        if let Some(v) = routing.max_steps {
            config.layout.flowchart.routing.max_steps = v;
        }
        if let Some(v) = routing.snap_ports_to_grid {
            config.layout.flowchart.routing.snap_ports_to_grid = v;
        }
    }
    if let Some(objective) = flow.objective {
        if let Some(v) = objective.enabled {
            config.layout.flowchart.objective.enabled = v;
        }
        if let Some(v) = objective.max_aspect_ratio {
            config.layout.flowchart.objective.max_aspect_ratio = v;
        }
        if let Some(v) = objective.wrap_min_groups {
            config.layout.flowchart.objective.wrap_min_groups = v;
        }
        if let Some(v) = objective.wrap_main_gap_scale {
            config.layout.flowchart.objective.wrap_main_gap_scale = v;
        }
        if let Some(v) = objective.wrap_cross_gap_scale {
            config.layout.flowchart.objective.wrap_cross_gap_scale = v;
        }
        if let Some(v) = objective.edge_relax_passes {
            config.layout.flowchart.objective.edge_relax_passes = v;
        }
        if let Some(v) = objective.edge_gap_floor_ratio {
            config.layout.flowchart.objective.edge_gap_floor_ratio = v;
        }
        if let Some(v) = objective.edge_label_weight {
            config.layout.flowchart.objective.edge_label_weight = v;
        }
        if let Some(v) = objective.endpoint_label_weight {
            config.layout.flowchart.objective.endpoint_label_weight = v;
        }
        if let Some(v) = objective.backedge_cross_weight {
            config.layout.flowchart.objective.backedge_cross_weight = v;
        }
    }
}

pub(super) fn apply_requirement(config: &mut Config, req: RequirementConfigFile) {
    if let Some(v) = req.fill {
        config.layout.requirement.fill = v;
    }
    if let Some(v) = req.box_stroke {
        config.layout.requirement.box_stroke = v;
    }
    if let Some(v) = req.box_stroke_width {
        config.layout.requirement.box_stroke_width = v;
    }
    if let Some(v) = req.stroke {
        config.layout.requirement.stroke = v;
    }
    if let Some(v) = req.stroke_width {
        config.layout.requirement.stroke_width = v;
    }
    if let Some(v) = req.label_color {
        config.layout.requirement.label_color = v;
    }
    if let Some(v) = req.divider_color {
        config.layout.requirement.divider_color = v;
    }
    if let Some(v) = req.divider_width {
        config.layout.requirement.divider_width = v;
    }
    if let Some(v) = req.header_band_height {
        config.layout.requirement.header_band_height = v;
    }
    if let Some(v) = req.header_line_gap {
        config.layout.requirement.header_line_gap = v;
    }
    if let Some(v) = req.label_padding_x {
        config.layout.requirement.label_padding_x = v;
    }
    if let Some(v) = req.label_padding_y {
        config.layout.requirement.label_padding_y = v;
    }
    if let Some(v) = req.edge_stroke {
        config.layout.requirement.edge_stroke = v;
    }
    if let Some(v) = req.edge_dasharray {
        config.layout.requirement.edge_dasharray = v;
    }
    if let Some(v) = req.edge_stroke_width {
        config.layout.requirement.edge_stroke_width = v;
    }
    if let Some(v) = req.edge_label_color {
        config.layout.requirement.edge_label_color = v;
    }
    if let Some(v) = req.edge_label_background {
        config.layout.requirement.edge_label_background = v;
    }
    if let Some(v) = req.edge_label_padding_x {
        config.layout.requirement.edge_label_padding_x = v;
    }
    if let Some(v) = req.edge_label_padding_y {
        config.layout.requirement.edge_label_padding_y = v;
    }
    if let Some(v) = req.edge_label_brackets {
        config.layout.requirement.edge_label_brackets = v;
    }
    if let Some(v) = req.render_padding_x {
        config.layout.requirement.render_padding_x = v;
    }
    if let Some(v) = req.render_padding_y {
        config.layout.requirement.render_padding_y = v;
    }
}

pub(super) fn apply_mindmap(config: &mut Config, mm: MindmapConfigFile) {
    if let Some(v) = mm.use_max_width {
        config.layout.mindmap.use_max_width = v;
    }
    if let Some(v) = mm.padding {
        config.layout.mindmap.padding = v;
    }
    if let Some(v) = mm.max_node_width {
        config.layout.mindmap.max_node_width = v;
    }
    if let Some(v) = mm.layout_algorithm {
        config.layout.mindmap.layout_algorithm = v;
    }
    if let Some(v) = mm.node_spacing {
        config.layout.mindmap.node_spacing = v;
    }
    if let Some(v) = mm.rank_spacing {
        config.layout.mindmap.rank_spacing = v;
    }
    if let Some(v) = mm.node_spacing_multiplier {
        config.layout.mindmap.node_spacing_multiplier = v;
    }
    if let Some(v) = mm.rank_spacing_multiplier {
        config.layout.mindmap.rank_spacing_multiplier = v;
    }
    if let Some(v) = mm.text_width_scale {
        config.layout.mindmap.text_width_scale = v;
    }
    if let Some(v) = mm.rounded_padding {
        config.layout.mindmap.rounded_padding = v;
    }
    if let Some(v) = mm.rect_padding {
        config.layout.mindmap.rect_padding = v;
    }
    if let Some(v) = mm.circle_padding {
        config.layout.mindmap.circle_padding = v;
    }
    if let Some(v) = mm.hexagon_padding_multiplier {
        config.layout.mindmap.hexagon_padding_multiplier = v;
    }
    if let Some(v) = mm.default_corner_radius {
        config.layout.mindmap.default_corner_radius = v;
    }
    if let Some(v) = mm.edge_depth_base_width {
        config.layout.mindmap.edge_depth_base_width = v;
    }
    if let Some(v) = mm.edge_depth_step {
        config.layout.mindmap.edge_depth_step = v;
    }
    if let Some(v) = mm.divider_line_width {
        config.layout.mindmap.divider_line_width = v;
    }
    if let Some(v) = mm.section_colors {
        config.layout.mindmap.section_colors = v;
    }
    if let Some(v) = mm.section_label_colors {
        config.layout.mindmap.section_label_colors = v;
    }
    if let Some(v) = mm.section_line_colors {
        config.layout.mindmap.section_line_colors = v;
    }
    if let Some(v) = mm.root_fill {
        config.layout.mindmap.root_fill = Some(v);
    }
    if let Some(v) = mm.root_text {
        config.layout.mindmap.root_text = Some(v);
    }
    if let Some(v) = mm.edge_color {
        config.layout.mindmap.edge_color = Some(v);
    }
}
