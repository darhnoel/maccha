//! `c4` section of the config file.

use crate::config::Config;
use crate::config::file::C4ConfigFile;

pub(super) fn apply_c4(config: &mut Config, mut c4: C4ConfigFile) {
    apply_c4_layout(config, &mut c4);
    apply_c4_shapes(config, &mut c4);
    apply_c4_fonts_people_and_systems(config, &mut c4);
    apply_c4_fonts_boundary_message_containers(config, &mut c4);
    apply_c4_fonts_components(config, &mut c4);
    apply_c4_colors_people_and_systems(config, &mut c4);
    apply_c4_colors_containers(config, &mut c4);
    apply_c4_colors_components(config, &mut c4);
}

/// Apply the diagram layout, spacing and wrapping options.
fn apply_c4_layout(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.use_max_width.take() {
        config.layout.c4.use_max_width = v;
    }
    if let Some(v) = c4.diagram_margin_x.take() {
        config.layout.c4.diagram_margin_x = v;
    }
    if let Some(v) = c4.diagram_margin_y.take() {
        config.layout.c4.diagram_margin_y = v;
    }
    if let Some(v) = c4.c4_shape_margin.take() {
        config.layout.c4.c4_shape_margin = v;
    }
    if let Some(v) = c4.c4_shape_padding.take() {
        config.layout.c4.c4_shape_padding = v;
    }
    if let Some(v) = c4.width.take() {
        config.layout.c4.width = v;
    }
    if let Some(v) = c4.height.take() {
        config.layout.c4.height = v;
    }
    if let Some(v) = c4.box_margin.take() {
        config.layout.c4.box_margin = v;
    }
    if let Some(v) = c4.c4_shape_in_row.take() {
        config.layout.c4.c4_shape_in_row = v;
    }
    if let Some(v) = c4.next_line_padding_x.take() {
        config.layout.c4.next_line_padding_x = v;
    }
    if let Some(v) = c4.c4_boundary_in_row.take() {
        config.layout.c4.c4_boundary_in_row = v;
    }
    if let Some(v) = c4.wrap.take() {
        config.layout.c4.wrap = v;
    }
    if let Some(v) = c4.wrap_padding.take() {
        config.layout.c4.wrap_padding = v;
    }
    if let Some(v) = c4.text_line_height.take() {
        config.layout.c4.text_line_height = v;
    }
    if let Some(v) = c4.text_line_height_small_add.take() {
        config.layout.c4.text_line_height_small_add = v;
    }
    if let Some(v) = c4.text_line_height_small_threshold.take() {
        config.layout.c4.text_line_height_small_threshold = v;
    }
}

/// Apply the shape geometry and boundary stroke options.
fn apply_c4_shapes(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.shape_corner_radius.take() {
        config.layout.c4.shape_corner_radius = v;
    }
    if let Some(v) = c4.shape_stroke_width.take() {
        config.layout.c4.shape_stroke_width = v;
    }
    if let Some(v) = c4.boundary_corner_radius.take() {
        config.layout.c4.boundary_corner_radius = v;
    }
    if let Some(v) = c4.person_icon_size.take() {
        config.layout.c4.person_icon_size = v;
    }
    if let Some(v) = c4.db_ellipse_height.take() {
        config.layout.c4.db_ellipse_height = v;
    }
    if let Some(v) = c4.queue_curve_radius.take() {
        config.layout.c4.queue_curve_radius = v;
    }
    if let Some(v) = c4.boundary_stroke.take() {
        config.layout.c4.boundary_stroke = v;
    }
    if let Some(v) = c4.boundary_dasharray.take() {
        config.layout.c4.boundary_dasharray = v;
    }
    if let Some(v) = c4.boundary_stroke_width.take() {
        config.layout.c4.boundary_stroke_width = v;
    }
    if let Some(v) = c4.boundary_fill.take() {
        config.layout.c4.boundary_fill = v;
    }
    if let Some(v) = c4.boundary_fill_opacity.take() {
        config.layout.c4.boundary_fill_opacity = v;
    }
}

/// Apply the font options for persons and systems.
fn apply_c4_fonts_people_and_systems(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.person_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.person_font_size = v;
    }
    if let Some(v) = c4.person_font_family.take() {
        config.layout.c4.person_font_family = v;
    }
    if let Some(v) = c4.person_font_weight.take() {
        config.layout.c4.person_font_weight = v.as_string();
    }
    if let Some(v) = c4.external_person_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.external_person_font_size = v;
    }
    if let Some(v) = c4.external_person_font_family.take() {
        config.layout.c4.external_person_font_family = v;
    }
    if let Some(v) = c4.external_person_font_weight.take() {
        config.layout.c4.external_person_font_weight = v.as_string();
    }
    if let Some(v) = c4.system_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.system_font_size = v;
    }
    if let Some(v) = c4.system_font_family.take() {
        config.layout.c4.system_font_family = v;
    }
    if let Some(v) = c4.system_font_weight.take() {
        config.layout.c4.system_font_weight = v.as_string();
    }
    if let Some(v) = c4.external_system_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.external_system_font_size = v;
    }
    if let Some(v) = c4.external_system_font_family.take() {
        config.layout.c4.external_system_font_family = v;
    }
    if let Some(v) = c4.external_system_font_weight.take() {
        config.layout.c4.external_system_font_weight = v.as_string();
    }
    if let Some(v) = c4.system_db_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.system_db_font_size = v;
    }
    if let Some(v) = c4.system_db_font_family.take() {
        config.layout.c4.system_db_font_family = v;
    }
    if let Some(v) = c4.system_db_font_weight.take() {
        config.layout.c4.system_db_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_system_db_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_system_db_font_size = v;
    }
    if let Some(v) = c4.external_system_db_font_family.take() {
        config.layout.c4.external_system_db_font_family = v;
    }
    if let Some(v) = c4.external_system_db_font_weight.take() {
        config.layout.c4.external_system_db_font_weight = v.as_string();
    }
    if let Some(v) = c4.system_queue_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.system_queue_font_size = v;
    }
    if let Some(v) = c4.system_queue_font_family.take() {
        config.layout.c4.system_queue_font_family = v;
    }
    if let Some(v) = c4.system_queue_font_weight.take() {
        config.layout.c4.system_queue_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_system_queue_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_system_queue_font_size = v;
    }
    if let Some(v) = c4.external_system_queue_font_family.take() {
        config.layout.c4.external_system_queue_font_family = v;
    }
    if let Some(v) = c4.external_system_queue_font_weight.take() {
        config.layout.c4.external_system_queue_font_weight = v.as_string();
    }
}

/// Apply the font options for boundaries, messages and containers.
fn apply_c4_fonts_boundary_message_containers(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.boundary_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.boundary_font_size = v;
    }
    if let Some(v) = c4.boundary_font_family.take() {
        config.layout.c4.boundary_font_family = v;
    }
    if let Some(v) = c4.boundary_font_weight.take() {
        config.layout.c4.boundary_font_weight = v.as_string();
    }
    if let Some(v) = c4.message_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.message_font_size = v;
    }
    if let Some(v) = c4.message_font_family.take() {
        config.layout.c4.message_font_family = v;
    }
    if let Some(v) = c4.message_font_weight.take() {
        config.layout.c4.message_font_weight = v.as_string();
    }
    if let Some(v) = c4.container_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.container_font_size = v;
    }
    if let Some(v) = c4.container_font_family.take() {
        config.layout.c4.container_font_family = v;
    }
    if let Some(v) = c4.container_font_weight.take() {
        config.layout.c4.container_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_container_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_container_font_size = v;
    }
    if let Some(v) = c4.external_container_font_family.take() {
        config.layout.c4.external_container_font_family = v;
    }
    if let Some(v) = c4.external_container_font_weight.take() {
        config.layout.c4.external_container_font_weight = v.as_string();
    }
    if let Some(v) = c4.container_db_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.container_db_font_size = v;
    }
    if let Some(v) = c4.container_db_font_family.take() {
        config.layout.c4.container_db_font_family = v;
    }
    if let Some(v) = c4.container_db_font_weight.take() {
        config.layout.c4.container_db_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_container_db_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_container_db_font_size = v;
    }
    if let Some(v) = c4.external_container_db_font_family.take() {
        config.layout.c4.external_container_db_font_family = v;
    }
    if let Some(v) = c4.external_container_db_font_weight.take() {
        config.layout.c4.external_container_db_font_weight = v.as_string();
    }
    if let Some(v) = c4.container_queue_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.container_queue_font_size = v;
    }
    if let Some(v) = c4.container_queue_font_family.take() {
        config.layout.c4.container_queue_font_family = v;
    }
    if let Some(v) = c4.container_queue_font_weight.take() {
        config.layout.c4.container_queue_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_container_queue_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_container_queue_font_size = v;
    }
    if let Some(v) = c4.external_container_queue_font_family.take() {
        config.layout.c4.external_container_queue_font_family = v;
    }
    if let Some(v) = c4.external_container_queue_font_weight.take() {
        config.layout.c4.external_container_queue_font_weight = v.as_string();
    }
}

/// Apply the font options for components.
fn apply_c4_fonts_components(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.component_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.component_font_size = v;
    }
    if let Some(v) = c4.component_font_family.take() {
        config.layout.c4.component_font_family = v;
    }
    if let Some(v) = c4.component_font_weight.take() {
        config.layout.c4.component_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_component_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_component_font_size = v;
    }
    if let Some(v) = c4.external_component_font_family.take() {
        config.layout.c4.external_component_font_family = v;
    }
    if let Some(v) = c4.external_component_font_weight.take() {
        config.layout.c4.external_component_font_weight = v.as_string();
    }
    if let Some(v) = c4.component_db_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.component_db_font_size = v;
    }
    if let Some(v) = c4.component_db_font_family.take() {
        config.layout.c4.component_db_font_family = v;
    }
    if let Some(v) = c4.component_db_font_weight.take() {
        config.layout.c4.component_db_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_component_db_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_component_db_font_size = v;
    }
    if let Some(v) = c4.external_component_db_font_family.take() {
        config.layout.c4.external_component_db_font_family = v;
    }
    if let Some(v) = c4.external_component_db_font_weight.take() {
        config.layout.c4.external_component_db_font_weight = v.as_string();
    }
    if let Some(v) = c4.component_queue_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.component_queue_font_size = v;
    }
    if let Some(v) = c4.component_queue_font_family.take() {
        config.layout.c4.component_queue_font_family = v;
    }
    if let Some(v) = c4.component_queue_font_weight.take() {
        config.layout.c4.component_queue_font_weight = v.as_string();
    }
    if let Some(v) = c4
        .external_component_queue_font_size
        .take()
        .and_then(|v| v.as_f32())
    {
        config.layout.c4.external_component_queue_font_size = v;
    }
    if let Some(v) = c4.external_component_queue_font_family.take() {
        config.layout.c4.external_component_queue_font_family = v;
    }
    if let Some(v) = c4.external_component_queue_font_weight.take() {
        config.layout.c4.external_component_queue_font_weight = v.as_string();
    }
}

/// Apply the colour options for persons and systems.
fn apply_c4_colors_people_and_systems(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.person_bg_color.take() {
        config.layout.c4.person_bg_color = v;
    }
    if let Some(v) = c4.person_border_color.take() {
        config.layout.c4.person_border_color = v;
    }
    if let Some(v) = c4.external_person_bg_color.take() {
        config.layout.c4.external_person_bg_color = v;
    }
    if let Some(v) = c4.external_person_border_color.take() {
        config.layout.c4.external_person_border_color = v;
    }
    if let Some(v) = c4.system_bg_color.take() {
        config.layout.c4.system_bg_color = v;
    }
    if let Some(v) = c4.system_border_color.take() {
        config.layout.c4.system_border_color = v;
    }
    if let Some(v) = c4.system_db_bg_color.take() {
        config.layout.c4.system_db_bg_color = v;
    }
    if let Some(v) = c4.system_db_border_color.take() {
        config.layout.c4.system_db_border_color = v;
    }
    if let Some(v) = c4.system_queue_bg_color.take() {
        config.layout.c4.system_queue_bg_color = v;
    }
    if let Some(v) = c4.system_queue_border_color.take() {
        config.layout.c4.system_queue_border_color = v;
    }
    if let Some(v) = c4.external_system_bg_color.take() {
        config.layout.c4.external_system_bg_color = v;
    }
    if let Some(v) = c4.external_system_border_color.take() {
        config.layout.c4.external_system_border_color = v;
    }
    if let Some(v) = c4.external_system_db_bg_color.take() {
        config.layout.c4.external_system_db_bg_color = v;
    }
    if let Some(v) = c4.external_system_db_border_color.take() {
        config.layout.c4.external_system_db_border_color = v;
    }
    if let Some(v) = c4.external_system_queue_bg_color.take() {
        config.layout.c4.external_system_queue_bg_color = v;
    }
    if let Some(v) = c4.external_system_queue_border_color.take() {
        config.layout.c4.external_system_queue_border_color = v;
    }
}

/// Apply the colour options for containers.
fn apply_c4_colors_containers(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.container_bg_color.take() {
        config.layout.c4.container_bg_color = v;
    }
    if let Some(v) = c4.container_border_color.take() {
        config.layout.c4.container_border_color = v;
    }
    if let Some(v) = c4.container_db_bg_color.take() {
        config.layout.c4.container_db_bg_color = v;
    }
    if let Some(v) = c4.container_db_border_color.take() {
        config.layout.c4.container_db_border_color = v;
    }
    if let Some(v) = c4.container_queue_bg_color.take() {
        config.layout.c4.container_queue_bg_color = v;
    }
    if let Some(v) = c4.container_queue_border_color.take() {
        config.layout.c4.container_queue_border_color = v;
    }
    if let Some(v) = c4.external_container_bg_color.take() {
        config.layout.c4.external_container_bg_color = v;
    }
    if let Some(v) = c4.external_container_border_color.take() {
        config.layout.c4.external_container_border_color = v;
    }
    if let Some(v) = c4.external_container_db_bg_color.take() {
        config.layout.c4.external_container_db_bg_color = v;
    }
    if let Some(v) = c4.external_container_db_border_color.take() {
        config.layout.c4.external_container_db_border_color = v;
    }
    if let Some(v) = c4.external_container_queue_bg_color.take() {
        config.layout.c4.external_container_queue_bg_color = v;
    }
    if let Some(v) = c4.external_container_queue_border_color.take() {
        config.layout.c4.external_container_queue_border_color = v;
    }
}

/// Apply the colour options for components.
fn apply_c4_colors_components(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.component_bg_color.take() {
        config.layout.c4.component_bg_color = v;
    }
    if let Some(v) = c4.component_border_color.take() {
        config.layout.c4.component_border_color = v;
    }
    if let Some(v) = c4.component_db_bg_color.take() {
        config.layout.c4.component_db_bg_color = v;
    }
    if let Some(v) = c4.component_db_border_color.take() {
        config.layout.c4.component_db_border_color = v;
    }
    if let Some(v) = c4.component_queue_bg_color.take() {
        config.layout.c4.component_queue_bg_color = v;
    }
    if let Some(v) = c4.component_queue_border_color.take() {
        config.layout.c4.component_queue_border_color = v;
    }
    if let Some(v) = c4.external_component_bg_color.take() {
        config.layout.c4.external_component_bg_color = v;
    }
    if let Some(v) = c4.external_component_border_color.take() {
        config.layout.c4.external_component_border_color = v;
    }
    if let Some(v) = c4.external_component_db_bg_color.take() {
        config.layout.c4.external_component_db_bg_color = v;
    }
    if let Some(v) = c4.external_component_db_border_color.take() {
        config.layout.c4.external_component_db_border_color = v;
    }
    if let Some(v) = c4.external_component_queue_bg_color.take() {
        config.layout.c4.external_component_queue_bg_color = v;
    }
    if let Some(v) = c4.external_component_queue_border_color.take() {
        config.layout.c4.external_component_queue_border_color = v;
    }
}
