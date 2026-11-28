use super::file::{ConfigFile, NumberOrString, PieConfigFile};
use super::{Config, PieConfig};
use crate::theme::Theme;
use std::path::Path;

pub fn load_config(path: Option<&Path>) -> anyhow::Result<Config> {
    load_config_with_theme(path, None)
}

/// Load config with an optional CLI theme preset. The preset takes
/// precedence over the config file's `theme` name but is applied before
/// `themeVariables`, so fine-grained variable overrides still win.
pub fn load_config_with_theme(
    path: Option<&Path>,
    cli_theme: Option<&str>,
) -> anyhow::Result<Config> {
    let mut config = Config::default();
    let cli_theme = match cli_theme {
        Some(name) => Some(Theme::from_name(name).ok_or_else(|| {
            anyhow::anyhow!(
                "unknown theme preset '{name}' (expected one of: default, dark, forest, neutral, modern)"
            )
        })?),
        None => None,
    };
    let Some(path) = path else {
        if let Some(theme) = cli_theme {
            config.theme = theme;
            config.render.background = config.theme.background.clone();
        }
        return Ok(config);
    };

    let contents = std::fs::read_to_string(path)?;
    let parsed: ConfigFile = serde_json::from_str(&contents)?;

    if let Some(theme_name) = parsed.theme.as_deref()
        && let Some(theme) = Theme::from_name(theme_name)
    {
        config.theme = theme;
    }
    if let Some(theme) = cli_theme {
        config.theme = theme;
    }

    if let Some(vars) = parsed.theme_variables {
        let tag_label_border_explicit = vars.tag_label_border.is_some();
        let primary_border_override = vars.primary_border_color.clone();
        if let Some(v) = vars.font_family {
            config.theme.font_family = v;
        }
        if let Some(v) = vars.font_size {
            config.theme.font_size = v;
        }
        if let Some(v) = vars.primary_color {
            config.theme.primary_color = v;
        }
        if let Some(v) = vars.primary_text_color {
            config.theme.primary_text_color = v;
        }
        if let Some(v) = vars.primary_border_color {
            config.theme.primary_border_color = v;
        }
        if let Some(v) = vars.line_color {
            config.theme.line_color = v;
        }
        if let Some(v) = vars.secondary_color {
            config.theme.secondary_color = v;
        }
        if let Some(v) = vars.tertiary_color {
            config.theme.tertiary_color = v;
        }
        if let Some(v) = vars.text_color {
            config.theme.text_color = v;
        }
        if let Some(v) = vars.edge_label_background {
            config.theme.edge_label_background = v;
        }
        if let Some(v) = vars.cluster_bkg {
            config.theme.cluster_background = v;
        }
        if let Some(v) = vars.cluster_border {
            config.theme.cluster_border = v;
        }
        if let Some(v) = vars.background {
            config.theme.background = v;
        }
        if let Some(v) = vars.actor_bkg {
            config.theme.sequence_actor_fill = v;
        }
        if let Some(v) = vars.actor_border {
            config.theme.sequence_actor_border = v;
        }
        if let Some(v) = vars.actor_line {
            config.theme.sequence_actor_line = v;
        }
        if let Some(v) = vars.note_bkg {
            config.theme.sequence_note_fill = v;
        }
        if let Some(v) = vars.note_border_color {
            config.theme.sequence_note_border = v;
        }
        if let Some(v) = vars.activation_bkg_color {
            config.theme.sequence_activation_fill = v;
        }
        if let Some(v) = vars.activation_border_color {
            config.theme.sequence_activation_border = v;
        }
        if let Some(v) = vars.git0 {
            config.theme.git_colors[0] = v;
        }
        if let Some(v) = vars.git1 {
            config.theme.git_colors[1] = v;
        }
        if let Some(v) = vars.git2 {
            config.theme.git_colors[2] = v;
        }
        if let Some(v) = vars.git3 {
            config.theme.git_colors[3] = v;
        }
        if let Some(v) = vars.git4 {
            config.theme.git_colors[4] = v;
        }
        if let Some(v) = vars.git5 {
            config.theme.git_colors[5] = v;
        }
        if let Some(v) = vars.git6 {
            config.theme.git_colors[6] = v;
        }
        if let Some(v) = vars.git7 {
            config.theme.git_colors[7] = v;
        }
        if let Some(v) = vars.git_inv0 {
            config.theme.git_inv_colors[0] = v;
        }
        if let Some(v) = vars.git_inv1 {
            config.theme.git_inv_colors[1] = v;
        }
        if let Some(v) = vars.git_inv2 {
            config.theme.git_inv_colors[2] = v;
        }
        if let Some(v) = vars.git_inv3 {
            config.theme.git_inv_colors[3] = v;
        }
        if let Some(v) = vars.git_inv4 {
            config.theme.git_inv_colors[4] = v;
        }
        if let Some(v) = vars.git_inv5 {
            config.theme.git_inv_colors[5] = v;
        }
        if let Some(v) = vars.git_inv6 {
            config.theme.git_inv_colors[6] = v;
        }
        if let Some(v) = vars.git_inv7 {
            config.theme.git_inv_colors[7] = v;
        }
        if let Some(v) = vars.git_branch_label0 {
            config.theme.git_branch_label_colors[0] = v;
        }
        if let Some(v) = vars.git_branch_label1 {
            config.theme.git_branch_label_colors[1] = v;
        }
        if let Some(v) = vars.git_branch_label2 {
            config.theme.git_branch_label_colors[2] = v;
        }
        if let Some(v) = vars.git_branch_label3 {
            config.theme.git_branch_label_colors[3] = v;
        }
        if let Some(v) = vars.git_branch_label4 {
            config.theme.git_branch_label_colors[4] = v;
        }
        if let Some(v) = vars.git_branch_label5 {
            config.theme.git_branch_label_colors[5] = v;
        }
        if let Some(v) = vars.git_branch_label6 {
            config.theme.git_branch_label_colors[6] = v;
        }
        if let Some(v) = vars.git_branch_label7 {
            config.theme.git_branch_label_colors[7] = v;
        }
        if let Some(v) = vars.commit_label_color {
            config.theme.git_commit_label_color = v;
        }
        if let Some(v) = vars.commit_label_background {
            config.theme.git_commit_label_background = v;
        }
        if let Some(v) = vars.tag_label_color {
            config.theme.git_tag_label_color = v;
        }
        if let Some(v) = vars.tag_label_background {
            config.theme.git_tag_label_background = v;
        }
        if let Some(v) = vars.tag_label_border {
            config.theme.git_tag_label_border = v;
        }
        if !tag_label_border_explicit && primary_border_override.is_some() {
            config.theme.git_tag_label_border = config.theme.primary_border_color.clone();
        }
        if let Some(v) = vars.pie1 {
            config.theme.pie_colors[0] = v;
        }
        if let Some(v) = vars.pie2 {
            config.theme.pie_colors[1] = v;
        }
        if let Some(v) = vars.pie3 {
            config.theme.pie_colors[2] = v;
        }
        if let Some(v) = vars.pie4 {
            config.theme.pie_colors[3] = v;
        }
        if let Some(v) = vars.pie5 {
            config.theme.pie_colors[4] = v;
        }
        if let Some(v) = vars.pie6 {
            config.theme.pie_colors[5] = v;
        }
        if let Some(v) = vars.pie7 {
            config.theme.pie_colors[6] = v;
        }
        if let Some(v) = vars.pie8 {
            config.theme.pie_colors[7] = v;
        }
        if let Some(v) = vars.pie9 {
            config.theme.pie_colors[8] = v;
        }
        if let Some(v) = vars.pie10 {
            config.theme.pie_colors[9] = v;
        }
        if let Some(v) = vars.pie11 {
            config.theme.pie_colors[10] = v;
        }
        if let Some(v) = vars.pie12 {
            config.theme.pie_colors[11] = v;
        }
        if let Some(v) = vars.pie_title_text_size
            && let Some(size) = v.as_f32()
        {
            config.theme.pie_title_text_size = size;
        }
        if let Some(v) = vars.pie_title_text_color {
            config.theme.pie_title_text_color = v;
        }
        if let Some(v) = vars.pie_section_text_size
            && let Some(size) = v.as_f32()
        {
            config.theme.pie_section_text_size = size;
        }
        if let Some(v) = vars.pie_section_text_color {
            config.theme.pie_section_text_color = v;
        }
        if let Some(v) = vars.pie_legend_text_size
            && let Some(size) = v.as_f32()
        {
            config.theme.pie_legend_text_size = size;
        }
        if let Some(v) = vars.pie_legend_text_color {
            config.theme.pie_legend_text_color = v;
        }
        if let Some(v) = vars.pie_stroke_color {
            config.theme.pie_stroke_color = v;
        }
        if let Some(v) = vars.pie_stroke_width
            && let Some(width) = v.as_f32()
        {
            config.theme.pie_stroke_width = width;
        }
        if let Some(v) = vars.pie_outer_stroke_width
            && let Some(width) = v.as_f32()
        {
            config.theme.pie_outer_stroke_width = width;
        }
        if let Some(v) = vars.pie_outer_stroke_color {
            config.theme.pie_outer_stroke_color = v;
        }
        if let Some(v) = vars.pie_opacity
            && let Some(opacity) = v.as_f32()
        {
            config.theme.pie_opacity = opacity;
        }
    }

    if let Some(ratio) = parsed
        .preferred_aspect_ratio
        .as_ref()
        .and_then(NumberOrString::as_f32)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    {
        config.layout.preferred_aspect_ratio = Some(ratio);
    }

    if let Some(fast_text) = parsed.fast_text_metrics {
        config.layout.fast_text_metrics = fast_text;
    }

    if let Some(flow) = parsed.flowchart {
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

    if let Some(timeline) = parsed.timeline
        && let Some(direction) = timeline.default_direction.as_deref()
    {
        config.layout.timeline.direction = direction.to_ascii_uppercase();
    }

    if let Some(pie) = parsed.pie {
        apply_pie_config_file(&mut config.layout.pie, pie);
    }

    if let Some(req) = parsed.requirement {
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

    if let Some(mm) = parsed.mindmap {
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

    if let Some(gg) = parsed.gitgraph {
        let mut commit_step_set = false;
        if let Some(v) = gg.diagram_padding {
            config.layout.gitgraph.diagram_padding = v;
        }
        if let Some(v) = gg.title_top_margin {
            config.layout.gitgraph.title_top_margin = v;
        }
        if let Some(v) = gg.use_max_width {
            config.layout.gitgraph.use_max_width = v;
        }
        if let Some(v) = gg.main_branch_name {
            config.layout.gitgraph.main_branch_name = v;
        }
        if let Some(v) = gg.main_branch_order {
            config.layout.gitgraph.main_branch_order = v;
        }
        if let Some(v) = gg.show_commit_label {
            config.layout.gitgraph.show_commit_label = v;
        }
        if let Some(v) = gg.show_branches {
            config.layout.gitgraph.show_branches = v;
        }
        if let Some(v) = gg.rotate_commit_label {
            config.layout.gitgraph.rotate_commit_label = v;
        }
        if let Some(v) = gg.parallel_commits {
            config.layout.gitgraph.parallel_commits = v;
        }
        if let Some(v) = gg.commit_step {
            config.layout.gitgraph.commit_step = v;
            commit_step_set = true;
        }
        if let Some(v) = gg.layout_offset {
            config.layout.gitgraph.layout_offset = v;
        }
        if let Some(v) = gg.default_pos {
            config.layout.gitgraph.default_pos = v;
        }
        if let Some(v) = gg.branch_spacing {
            config.layout.gitgraph.branch_spacing = v;
        }
        if let Some(v) = gg.branch_spacing_rotate_extra {
            config.layout.gitgraph.branch_spacing_rotate_extra = v;
        }
        if let Some(v) = gg.branch_label_rotate_extra {
            config.layout.gitgraph.branch_label_rotate_extra = v;
        }
        if let Some(v) = gg.branch_label_translate_x {
            config.layout.gitgraph.branch_label_translate_x = v;
        }
        if let Some(v) = gg.branch_label_bg_offset_x {
            config.layout.gitgraph.branch_label_bg_offset_x = v;
        }
        if let Some(v) = gg.branch_label_bg_offset_y {
            config.layout.gitgraph.branch_label_bg_offset_y = v;
        }
        if let Some(v) = gg.branch_label_bg_pad_x {
            config.layout.gitgraph.branch_label_bg_pad_x = v;
        }
        if let Some(v) = gg.branch_label_bg_pad_y {
            config.layout.gitgraph.branch_label_bg_pad_y = v;
        }
        if let Some(v) = gg.branch_label_text_offset_x {
            config.layout.gitgraph.branch_label_text_offset_x = v;
        }
        if let Some(v) = gg.branch_label_text_offset_y {
            config.layout.gitgraph.branch_label_text_offset_y = v;
        }
        if let Some(v) = gg.branch_label_tb_bg_offset_x {
            config.layout.gitgraph.branch_label_tb_bg_offset_x = v;
        }
        if let Some(v) = gg.branch_label_tb_text_offset_x {
            config.layout.gitgraph.branch_label_tb_text_offset_x = v;
        }
        if let Some(v) = gg.branch_label_tb_offset_y {
            config.layout.gitgraph.branch_label_tb_offset_y = v;
        }
        if let Some(v) = gg.branch_label_bt_offset_y {
            config.layout.gitgraph.branch_label_bt_offset_y = v;
        }
        if let Some(v) = gg.branch_label_corner_radius {
            config.layout.gitgraph.branch_label_corner_radius = v;
        }
        if let Some(v) = gg.branch_label_font_size {
            config.layout.gitgraph.branch_label_font_size = v;
        }
        if let Some(v) = gg.branch_label_line_height {
            config.layout.gitgraph.branch_label_line_height = v;
        }
        if let Some(v) = gg.text_width_scale {
            config.layout.gitgraph.text_width_scale = v;
        }
        if let Some(v) = gg.commit_label_font_size {
            config.layout.gitgraph.commit_label_font_size = v;
        }
        if let Some(v) = gg.commit_label_line_height {
            config.layout.gitgraph.commit_label_line_height = v;
        }
        if let Some(v) = gg.commit_label_offset_y {
            config.layout.gitgraph.commit_label_offset_y = v;
        }
        if let Some(v) = gg.commit_label_bg_offset_y {
            config.layout.gitgraph.commit_label_bg_offset_y = v;
        }
        if let Some(v) = gg.commit_label_padding {
            config.layout.gitgraph.commit_label_padding = v;
        }
        if let Some(v) = gg.commit_label_bg_opacity {
            config.layout.gitgraph.commit_label_bg_opacity = v;
        }
        if let Some(v) = gg.commit_label_rotate_angle {
            config.layout.gitgraph.commit_label_rotate_angle = v;
        }
        if let Some(v) = gg.commit_label_rotate_translate_x_base {
            config.layout.gitgraph.commit_label_rotate_translate_x_base = v;
        }
        if let Some(v) = gg.commit_label_rotate_translate_x_scale {
            config.layout.gitgraph.commit_label_rotate_translate_x_scale = v;
        }
        if let Some(v) = gg.commit_label_rotate_translate_x_width_offset {
            config
                .layout
                .gitgraph
                .commit_label_rotate_translate_x_width_offset = v;
        }
        if let Some(v) = gg.commit_label_rotate_translate_y_base {
            config.layout.gitgraph.commit_label_rotate_translate_y_base = v;
        }
        if let Some(v) = gg.commit_label_rotate_translate_y_scale {
            config.layout.gitgraph.commit_label_rotate_translate_y_scale = v;
        }
        if let Some(v) = gg.commit_label_tb_text_extra {
            config.layout.gitgraph.commit_label_tb_text_extra = v;
        }
        if let Some(v) = gg.commit_label_tb_bg_extra {
            config.layout.gitgraph.commit_label_tb_bg_extra = v;
        }
        if let Some(v) = gg.commit_label_tb_text_offset_y {
            config.layout.gitgraph.commit_label_tb_text_offset_y = v;
        }
        if let Some(v) = gg.commit_label_tb_bg_offset_y {
            config.layout.gitgraph.commit_label_tb_bg_offset_y = v;
        }
        if let Some(v) = gg.tag_label_font_size {
            config.layout.gitgraph.tag_label_font_size = v;
        }
        if let Some(v) = gg.tag_label_line_height {
            config.layout.gitgraph.tag_label_line_height = v;
        }
        if let Some(v) = gg.tag_text_offset_y {
            config.layout.gitgraph.tag_text_offset_y = v;
        }
        if let Some(v) = gg.tag_polygon_offset_y {
            config.layout.gitgraph.tag_polygon_offset_y = v;
        }
        if let Some(v) = gg.tag_spacing_y {
            config.layout.gitgraph.tag_spacing_y = v;
        }
        if let Some(v) = gg.tag_padding_x {
            config.layout.gitgraph.tag_padding_x = v;
        }
        if let Some(v) = gg.tag_padding_y {
            config.layout.gitgraph.tag_padding_y = v;
        }
        if let Some(v) = gg.tag_hole_radius {
            config.layout.gitgraph.tag_hole_radius = v;
        }
        if let Some(v) = gg.tag_rotate_translate {
            config.layout.gitgraph.tag_rotate_translate = v;
        }
        if let Some(v) = gg.tag_text_rotate_translate {
            config.layout.gitgraph.tag_text_rotate_translate = v;
        }
        if let Some(v) = gg.tag_rotate_angle {
            config.layout.gitgraph.tag_rotate_angle = v;
        }
        if let Some(v) = gg.tag_text_offset_x_tb {
            config.layout.gitgraph.tag_text_offset_x_tb = v;
        }
        if let Some(v) = gg.tag_text_offset_y_tb {
            config.layout.gitgraph.tag_text_offset_y_tb = v;
        }
        if let Some(v) = gg.arrow_reroute_radius {
            config.layout.gitgraph.arrow_reroute_radius = v;
        }
        if let Some(v) = gg.arrow_radius {
            config.layout.gitgraph.arrow_radius = v;
        }
        if let Some(v) = gg.lane_spacing {
            config.layout.gitgraph.lane_spacing = v;
        }
        if let Some(v) = gg.lane_max_depth {
            config.layout.gitgraph.lane_max_depth = v;
        }
        if let Some(v) = gg.commit_radius {
            config.layout.gitgraph.commit_radius = v;
        }
        if let Some(v) = gg.merge_radius_outer {
            config.layout.gitgraph.merge_radius_outer = v;
        }
        if let Some(v) = gg.merge_radius_inner {
            config.layout.gitgraph.merge_radius_inner = v;
        }
        if let Some(v) = gg.highlight_outer_size {
            config.layout.gitgraph.highlight_outer_size = v;
        }
        if let Some(v) = gg.highlight_inner_size {
            config.layout.gitgraph.highlight_inner_size = v;
        }
        if let Some(v) = gg.reverse_cross_size {
            config.layout.gitgraph.reverse_cross_size = v;
        }
        if let Some(v) = gg.reverse_stroke_width {
            config.layout.gitgraph.reverse_stroke_width = v;
        }
        if let Some(v) = gg.cherry_pick_dot_radius {
            config.layout.gitgraph.cherry_pick_dot_radius = v;
        }
        if let Some(v) = gg.cherry_pick_dot_offset_x {
            config.layout.gitgraph.cherry_pick_dot_offset_x = v;
        }
        if let Some(v) = gg.cherry_pick_dot_offset_y {
            config.layout.gitgraph.cherry_pick_dot_offset_y = v;
        }
        if let Some(v) = gg.cherry_pick_stem_start_offset_y {
            config.layout.gitgraph.cherry_pick_stem_start_offset_y = v;
        }
        if let Some(v) = gg.cherry_pick_stem_end_offset_y {
            config.layout.gitgraph.cherry_pick_stem_end_offset_y = v;
        }
        if let Some(v) = gg.cherry_pick_stem_stroke_width {
            config.layout.gitgraph.cherry_pick_stem_stroke_width = v;
        }
        if let Some(v) = gg.cherry_pick_accent_color {
            config.layout.gitgraph.cherry_pick_accent_color = v;
        }
        if let Some(v) = gg.arrow_stroke_width {
            config.layout.gitgraph.arrow_stroke_width = v;
        }
        if let Some(v) = gg.branch_stroke_width {
            config.layout.gitgraph.branch_stroke_width = v;
        }
        if let Some(v) = gg.branch_dasharray {
            config.layout.gitgraph.branch_dasharray = v;
        }
        if let Some(v) = gg.commit_spacing
            && !commit_step_set
        {
            let step = (v - config.layout.gitgraph.layout_offset).max(1.0);
            config.layout.gitgraph.commit_step = step;
        }
    }

    if let Some(c4) = parsed.c4 {
        if let Some(v) = c4.use_max_width {
            config.layout.c4.use_max_width = v;
        }
        if let Some(v) = c4.diagram_margin_x {
            config.layout.c4.diagram_margin_x = v;
        }
        if let Some(v) = c4.diagram_margin_y {
            config.layout.c4.diagram_margin_y = v;
        }
        if let Some(v) = c4.c4_shape_margin {
            config.layout.c4.c4_shape_margin = v;
        }
        if let Some(v) = c4.c4_shape_padding {
            config.layout.c4.c4_shape_padding = v;
        }
        if let Some(v) = c4.width {
            config.layout.c4.width = v;
        }
        if let Some(v) = c4.height {
            config.layout.c4.height = v;
        }
        if let Some(v) = c4.box_margin {
            config.layout.c4.box_margin = v;
        }
        if let Some(v) = c4.c4_shape_in_row {
            config.layout.c4.c4_shape_in_row = v;
        }
        if let Some(v) = c4.next_line_padding_x {
            config.layout.c4.next_line_padding_x = v;
        }
        if let Some(v) = c4.c4_boundary_in_row {
            config.layout.c4.c4_boundary_in_row = v;
        }
        if let Some(v) = c4.wrap {
            config.layout.c4.wrap = v;
        }
        if let Some(v) = c4.wrap_padding {
            config.layout.c4.wrap_padding = v;
        }
        if let Some(v) = c4.text_line_height {
            config.layout.c4.text_line_height = v;
        }
        if let Some(v) = c4.text_line_height_small_add {
            config.layout.c4.text_line_height_small_add = v;
        }
        if let Some(v) = c4.text_line_height_small_threshold {
            config.layout.c4.text_line_height_small_threshold = v;
        }
        if let Some(v) = c4.shape_corner_radius {
            config.layout.c4.shape_corner_radius = v;
        }
        if let Some(v) = c4.shape_stroke_width {
            config.layout.c4.shape_stroke_width = v;
        }
        if let Some(v) = c4.boundary_corner_radius {
            config.layout.c4.boundary_corner_radius = v;
        }
        if let Some(v) = c4.person_icon_size {
            config.layout.c4.person_icon_size = v;
        }
        if let Some(v) = c4.db_ellipse_height {
            config.layout.c4.db_ellipse_height = v;
        }
        if let Some(v) = c4.queue_curve_radius {
            config.layout.c4.queue_curve_radius = v;
        }
        if let Some(v) = c4.boundary_stroke {
            config.layout.c4.boundary_stroke = v;
        }
        if let Some(v) = c4.boundary_dasharray {
            config.layout.c4.boundary_dasharray = v;
        }
        if let Some(v) = c4.boundary_stroke_width {
            config.layout.c4.boundary_stroke_width = v;
        }
        if let Some(v) = c4.boundary_fill {
            config.layout.c4.boundary_fill = v;
        }
        if let Some(v) = c4.boundary_fill_opacity {
            config.layout.c4.boundary_fill_opacity = v;
        }
        if let Some(v) = c4.person_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.person_font_size = v;
        }
        if let Some(v) = c4.person_font_family {
            config.layout.c4.person_font_family = v;
        }
        if let Some(v) = c4.person_font_weight {
            config.layout.c4.person_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_person_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_person_font_size = v;
        }
        if let Some(v) = c4.external_person_font_family {
            config.layout.c4.external_person_font_family = v;
        }
        if let Some(v) = c4.external_person_font_weight {
            config.layout.c4.external_person_font_weight = v.as_string();
        }
        if let Some(v) = c4.system_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.system_font_size = v;
        }
        if let Some(v) = c4.system_font_family {
            config.layout.c4.system_font_family = v;
        }
        if let Some(v) = c4.system_font_weight {
            config.layout.c4.system_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_system_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_system_font_size = v;
        }
        if let Some(v) = c4.external_system_font_family {
            config.layout.c4.external_system_font_family = v;
        }
        if let Some(v) = c4.external_system_font_weight {
            config.layout.c4.external_system_font_weight = v.as_string();
        }
        if let Some(v) = c4.system_db_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.system_db_font_size = v;
        }
        if let Some(v) = c4.system_db_font_family {
            config.layout.c4.system_db_font_family = v;
        }
        if let Some(v) = c4.system_db_font_weight {
            config.layout.c4.system_db_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_system_db_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_system_db_font_size = v;
        }
        if let Some(v) = c4.external_system_db_font_family {
            config.layout.c4.external_system_db_font_family = v;
        }
        if let Some(v) = c4.external_system_db_font_weight {
            config.layout.c4.external_system_db_font_weight = v.as_string();
        }
        if let Some(v) = c4.system_queue_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.system_queue_font_size = v;
        }
        if let Some(v) = c4.system_queue_font_family {
            config.layout.c4.system_queue_font_family = v;
        }
        if let Some(v) = c4.system_queue_font_weight {
            config.layout.c4.system_queue_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_system_queue_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_system_queue_font_size = v;
        }
        if let Some(v) = c4.external_system_queue_font_family {
            config.layout.c4.external_system_queue_font_family = v;
        }
        if let Some(v) = c4.external_system_queue_font_weight {
            config.layout.c4.external_system_queue_font_weight = v.as_string();
        }
        if let Some(v) = c4.boundary_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.boundary_font_size = v;
        }
        if let Some(v) = c4.boundary_font_family {
            config.layout.c4.boundary_font_family = v;
        }
        if let Some(v) = c4.boundary_font_weight {
            config.layout.c4.boundary_font_weight = v.as_string();
        }
        if let Some(v) = c4.message_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.message_font_size = v;
        }
        if let Some(v) = c4.message_font_family {
            config.layout.c4.message_font_family = v;
        }
        if let Some(v) = c4.message_font_weight {
            config.layout.c4.message_font_weight = v.as_string();
        }
        if let Some(v) = c4.container_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.container_font_size = v;
        }
        if let Some(v) = c4.container_font_family {
            config.layout.c4.container_font_family = v;
        }
        if let Some(v) = c4.container_font_weight {
            config.layout.c4.container_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_container_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_container_font_size = v;
        }
        if let Some(v) = c4.external_container_font_family {
            config.layout.c4.external_container_font_family = v;
        }
        if let Some(v) = c4.external_container_font_weight {
            config.layout.c4.external_container_font_weight = v.as_string();
        }
        if let Some(v) = c4.container_db_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.container_db_font_size = v;
        }
        if let Some(v) = c4.container_db_font_family {
            config.layout.c4.container_db_font_family = v;
        }
        if let Some(v) = c4.container_db_font_weight {
            config.layout.c4.container_db_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_container_db_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_container_db_font_size = v;
        }
        if let Some(v) = c4.external_container_db_font_family {
            config.layout.c4.external_container_db_font_family = v;
        }
        if let Some(v) = c4.external_container_db_font_weight {
            config.layout.c4.external_container_db_font_weight = v.as_string();
        }
        if let Some(v) = c4.container_queue_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.container_queue_font_size = v;
        }
        if let Some(v) = c4.container_queue_font_family {
            config.layout.c4.container_queue_font_family = v;
        }
        if let Some(v) = c4.container_queue_font_weight {
            config.layout.c4.container_queue_font_weight = v.as_string();
        }
        if let Some(v) = c4
            .external_container_queue_font_size
            .and_then(|v| v.as_f32())
        {
            config.layout.c4.external_container_queue_font_size = v;
        }
        if let Some(v) = c4.external_container_queue_font_family {
            config.layout.c4.external_container_queue_font_family = v;
        }
        if let Some(v) = c4.external_container_queue_font_weight {
            config.layout.c4.external_container_queue_font_weight = v.as_string();
        }
        if let Some(v) = c4.component_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.component_font_size = v;
        }
        if let Some(v) = c4.component_font_family {
            config.layout.c4.component_font_family = v;
        }
        if let Some(v) = c4.component_font_weight {
            config.layout.c4.component_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_component_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_component_font_size = v;
        }
        if let Some(v) = c4.external_component_font_family {
            config.layout.c4.external_component_font_family = v;
        }
        if let Some(v) = c4.external_component_font_weight {
            config.layout.c4.external_component_font_weight = v.as_string();
        }
        if let Some(v) = c4.component_db_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.component_db_font_size = v;
        }
        if let Some(v) = c4.component_db_font_family {
            config.layout.c4.component_db_font_family = v;
        }
        if let Some(v) = c4.component_db_font_weight {
            config.layout.c4.component_db_font_weight = v.as_string();
        }
        if let Some(v) = c4.external_component_db_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.external_component_db_font_size = v;
        }
        if let Some(v) = c4.external_component_db_font_family {
            config.layout.c4.external_component_db_font_family = v;
        }
        if let Some(v) = c4.external_component_db_font_weight {
            config.layout.c4.external_component_db_font_weight = v.as_string();
        }
        if let Some(v) = c4.component_queue_font_size.and_then(|v| v.as_f32()) {
            config.layout.c4.component_queue_font_size = v;
        }
        if let Some(v) = c4.component_queue_font_family {
            config.layout.c4.component_queue_font_family = v;
        }
        if let Some(v) = c4.component_queue_font_weight {
            config.layout.c4.component_queue_font_weight = v.as_string();
        }
        if let Some(v) = c4
            .external_component_queue_font_size
            .and_then(|v| v.as_f32())
        {
            config.layout.c4.external_component_queue_font_size = v;
        }
        if let Some(v) = c4.external_component_queue_font_family {
            config.layout.c4.external_component_queue_font_family = v;
        }
        if let Some(v) = c4.external_component_queue_font_weight {
            config.layout.c4.external_component_queue_font_weight = v.as_string();
        }
        if let Some(v) = c4.person_bg_color {
            config.layout.c4.person_bg_color = v;
        }
        if let Some(v) = c4.person_border_color {
            config.layout.c4.person_border_color = v;
        }
        if let Some(v) = c4.external_person_bg_color {
            config.layout.c4.external_person_bg_color = v;
        }
        if let Some(v) = c4.external_person_border_color {
            config.layout.c4.external_person_border_color = v;
        }
        if let Some(v) = c4.system_bg_color {
            config.layout.c4.system_bg_color = v;
        }
        if let Some(v) = c4.system_border_color {
            config.layout.c4.system_border_color = v;
        }
        if let Some(v) = c4.system_db_bg_color {
            config.layout.c4.system_db_bg_color = v;
        }
        if let Some(v) = c4.system_db_border_color {
            config.layout.c4.system_db_border_color = v;
        }
        if let Some(v) = c4.system_queue_bg_color {
            config.layout.c4.system_queue_bg_color = v;
        }
        if let Some(v) = c4.system_queue_border_color {
            config.layout.c4.system_queue_border_color = v;
        }
        if let Some(v) = c4.external_system_bg_color {
            config.layout.c4.external_system_bg_color = v;
        }
        if let Some(v) = c4.external_system_border_color {
            config.layout.c4.external_system_border_color = v;
        }
        if let Some(v) = c4.external_system_db_bg_color {
            config.layout.c4.external_system_db_bg_color = v;
        }
        if let Some(v) = c4.external_system_db_border_color {
            config.layout.c4.external_system_db_border_color = v;
        }
        if let Some(v) = c4.external_system_queue_bg_color {
            config.layout.c4.external_system_queue_bg_color = v;
        }
        if let Some(v) = c4.external_system_queue_border_color {
            config.layout.c4.external_system_queue_border_color = v;
        }
        if let Some(v) = c4.container_bg_color {
            config.layout.c4.container_bg_color = v;
        }
        if let Some(v) = c4.container_border_color {
            config.layout.c4.container_border_color = v;
        }
        if let Some(v) = c4.container_db_bg_color {
            config.layout.c4.container_db_bg_color = v;
        }
        if let Some(v) = c4.container_db_border_color {
            config.layout.c4.container_db_border_color = v;
        }
        if let Some(v) = c4.container_queue_bg_color {
            config.layout.c4.container_queue_bg_color = v;
        }
        if let Some(v) = c4.container_queue_border_color {
            config.layout.c4.container_queue_border_color = v;
        }
        if let Some(v) = c4.external_container_bg_color {
            config.layout.c4.external_container_bg_color = v;
        }
        if let Some(v) = c4.external_container_border_color {
            config.layout.c4.external_container_border_color = v;
        }
        if let Some(v) = c4.external_container_db_bg_color {
            config.layout.c4.external_container_db_bg_color = v;
        }
        if let Some(v) = c4.external_container_db_border_color {
            config.layout.c4.external_container_db_border_color = v;
        }
        if let Some(v) = c4.external_container_queue_bg_color {
            config.layout.c4.external_container_queue_bg_color = v;
        }
        if let Some(v) = c4.external_container_queue_border_color {
            config.layout.c4.external_container_queue_border_color = v;
        }
        if let Some(v) = c4.component_bg_color {
            config.layout.c4.component_bg_color = v;
        }
        if let Some(v) = c4.component_border_color {
            config.layout.c4.component_border_color = v;
        }
        if let Some(v) = c4.component_db_bg_color {
            config.layout.c4.component_db_bg_color = v;
        }
        if let Some(v) = c4.component_db_border_color {
            config.layout.c4.component_db_border_color = v;
        }
        if let Some(v) = c4.component_queue_bg_color {
            config.layout.c4.component_queue_bg_color = v;
        }
        if let Some(v) = c4.component_queue_border_color {
            config.layout.c4.component_queue_border_color = v;
        }
        if let Some(v) = c4.external_component_bg_color {
            config.layout.c4.external_component_bg_color = v;
        }
        if let Some(v) = c4.external_component_border_color {
            config.layout.c4.external_component_border_color = v;
        }
        if let Some(v) = c4.external_component_db_bg_color {
            config.layout.c4.external_component_db_bg_color = v;
        }
        if let Some(v) = c4.external_component_db_border_color {
            config.layout.c4.external_component_db_border_color = v;
        }
        if let Some(v) = c4.external_component_queue_bg_color {
            config.layout.c4.external_component_queue_bg_color = v;
        }
        if let Some(v) = c4.external_component_queue_border_color {
            config.layout.c4.external_component_queue_border_color = v;
        }
    }

    if let Some(treemap) = parsed.treemap {
        if let Some(v) = treemap.render_mode {
            config.layout.treemap.render_mode = v;
        }
        if let Some(v) = treemap.width {
            config.layout.treemap.width = v;
        }
        if let Some(v) = treemap.height {
            config.layout.treemap.height = v;
        }
        if let Some(v) = treemap.padding {
            config.layout.treemap.padding = v;
        }
        if let Some(v) = treemap.gap {
            config.layout.treemap.gap = v;
        }
        if let Some(v) = treemap.label_padding_x {
            config.layout.treemap.label_padding_x = v;
        }
        if let Some(v) = treemap.label_padding_y {
            config.layout.treemap.label_padding_y = v;
        }
        if let Some(v) = treemap.min_label_area {
            config.layout.treemap.min_label_area = v;
        }
        if let Some(v) = treemap.error_message {
            config.layout.treemap.error_message = v;
        }
        if let Some(v) = treemap.error_version {
            config.layout.treemap.error_version = v;
        }
        if let Some(v) = treemap.error_viewbox_width {
            config.layout.treemap.error_viewbox_width = v;
        }
        if let Some(v) = treemap.error_viewbox_height {
            config.layout.treemap.error_viewbox_height = v;
        }
        if let Some(v) = treemap.error_render_width {
            config.layout.treemap.error_render_width = v;
        }
        if treemap.error_render_height.is_some() {
            config.layout.treemap.error_render_height = treemap.error_render_height;
        }
        if let Some(v) = treemap.error_text_x {
            config.layout.treemap.error_text_x = v;
        }
        if let Some(v) = treemap.error_text_y {
            config.layout.treemap.error_text_y = v;
        }
        if let Some(v) = treemap.error_text_size {
            config.layout.treemap.error_text_size = v;
        }
        if let Some(v) = treemap.error_version_x {
            config.layout.treemap.error_version_x = v;
        }
        if let Some(v) = treemap.error_version_y {
            config.layout.treemap.error_version_y = v;
        }
        if let Some(v) = treemap.error_version_size {
            config.layout.treemap.error_version_size = v;
        }
        if let Some(v) = treemap.icon_scale {
            config.layout.treemap.icon_scale = v;
        }
        if let Some(v) = treemap.icon_tx {
            config.layout.treemap.icon_tx = v;
        }
        if let Some(v) = treemap.icon_ty {
            config.layout.treemap.icon_ty = v;
        }
    }

    config.render.background = config.theme.background.clone();

    Ok(config)
}

/// Parse an aspect-ratio string like `16:9`, `4/3`, or `1.5`.
pub fn parse_aspect_ratio_value(raw: &str) -> Result<f32, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("aspect ratio cannot be empty".to_string());
    }
    let parse_pair = |parts: (&str, &str)| -> Result<f32, String> {
        let w = parts
            .0
            .trim()
            .parse::<f32>()
            .map_err(|_| "invalid ratio width".to_string())?;
        let h = parts
            .1
            .trim()
            .parse::<f32>()
            .map_err(|_| "invalid ratio height".to_string())?;
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return Err("ratio values must be finite and > 0".to_string());
        }
        Ok(w / h)
    };

    if let Some((w, h)) = value.split_once(':') {
        return parse_pair((w, h));
    }
    if let Some((w, h)) = value.split_once('/') {
        return parse_pair((w, h));
    }

    let ratio = value
        .parse::<f32>()
        .map_err(|_| "invalid aspect ratio".to_string())?;
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err("ratio must be finite and > 0".to_string());
    }
    Ok(ratio)
}

pub(super) fn parse_aspect_ratio_json(value: &serde_json::Value) -> Option<f32> {
    match value {
        serde_json::Value::Number(num) => num
            .as_f64()
            .map(|val| val as f32)
            .filter(|ratio| ratio.is_finite() && *ratio > 0.0),
        serde_json::Value::String(text) => parse_aspect_ratio_value(text).ok(),
        serde_json::Value::Object(map) => {
            let width = map.get("width").and_then(|v| v.as_f64())? as f32;
            let height = map.get("height").and_then(|v| v.as_f64())? as f32;
            if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
                Some(width / height)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn apply_pie_config_file(target: &mut PieConfig, pie: PieConfigFile) {
    if let Some(v) = pie.render_mode {
        target.render_mode = v;
    }
    if let Some(v) = pie.use_max_width {
        target.use_max_width = v;
    }
    if let Some(v) = pie.text_position {
        target.text_position = v;
    }
    if let Some(v) = pie.height {
        target.height = v;
    }
    if let Some(v) = pie.margin {
        target.margin = v;
    }
    if let Some(v) = pie.legend_rect_size {
        target.legend_rect_size = v;
    }
    if let Some(v) = pie.legend_spacing {
        target.legend_spacing = v;
    }
    if let Some(v) = pie.legend_horizontal_multiplier {
        target.legend_horizontal_multiplier = v;
    }
    if let Some(v) = pie.min_percent {
        target.min_percent = v;
    }
    if let Some(v) = pie.error_message {
        target.error_message = v;
    }
    if let Some(v) = pie.error_version {
        target.error_version = v;
    }
    if let Some(v) = pie.error_viewbox_width {
        target.error_viewbox_width = v;
    }
    if let Some(v) = pie.error_viewbox_height {
        target.error_viewbox_height = v;
    }
    if let Some(v) = pie.error_render_width {
        target.error_render_width = v;
    }
    if pie.error_render_height.is_some() {
        target.error_render_height = pie.error_render_height;
    }
    if let Some(v) = pie.error_text_x {
        target.error_text_x = v;
    }
    if let Some(v) = pie.error_text_y {
        target.error_text_y = v;
    }
    if let Some(v) = pie.error_text_size {
        target.error_text_size = v;
    }
    if let Some(v) = pie.error_version_x {
        target.error_version_x = v;
    }
    if let Some(v) = pie.error_version_y {
        target.error_version_y = v;
    }
    if let Some(v) = pie.error_version_size {
        target.error_version_size = v;
    }
    if let Some(v) = pie.icon_scale {
        target.icon_scale = v;
    }
    if let Some(v) = pie.icon_tx {
        target.icon_tx = v;
    }
    if let Some(v) = pie.icon_ty {
        target.icon_ty = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_text_metrics_applied_by_load_config() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "mermaid_rs_fast_text_metrics_{}.json",
            std::process::id()
        ));
        std::fs::write(&path, r##"{"fastTextMetrics": true}"##).expect("should write temp config");

        let config = load_config(Some(&path)).expect("should load config");
        assert!(config.layout.fast_text_metrics);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fast_text_metrics_default_is_false_when_absent() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "mermaid_rs_fast_text_metrics_absent_{}.json",
            std::process::id()
        ));
        std::fs::write(&path, "{}").expect("should write temp config");

        let config = load_config(Some(&path)).expect("should load config");
        assert!(!config.layout.fast_text_metrics);

        let _ = std::fs::remove_file(&path);
    }
}
