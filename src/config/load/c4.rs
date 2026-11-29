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
    take_set!(config.layout.c4, c4;
        use_max_width, diagram_margin_x, diagram_margin_y, c4_shape_margin, c4_shape_padding, width,
        height, box_margin, c4_shape_in_row, next_line_padding_x, c4_boundary_in_row, wrap,
        wrap_padding, text_line_height, text_line_height_small_add,
        text_line_height_small_threshold,
    );
}

/// Apply the shape geometry and boundary stroke options.
fn apply_c4_shapes(config: &mut Config, c4: &mut C4ConfigFile) {
    take_set!(config.layout.c4, c4;
        shape_corner_radius, shape_stroke_width, boundary_corner_radius, person_icon_size,
        db_ellipse_height, queue_curve_radius, boundary_stroke, boundary_dasharray,
        boundary_stroke_width, boundary_fill, boundary_fill_opacity,
    );
}

/// Apply the font options for persons and systems.
fn apply_c4_fonts_people_and_systems(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.person_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.person_font_size = v;
    }
    take_set!(config.layout.c4, c4; person_font_family);
    if let Some(v) = c4.person_font_weight.take() {
        config.layout.c4.person_font_weight = v.as_string();
    }
    if let Some(v) = c4.external_person_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.external_person_font_size = v;
    }
    take_set!(config.layout.c4, c4; external_person_font_family);
    if let Some(v) = c4.external_person_font_weight.take() {
        config.layout.c4.external_person_font_weight = v.as_string();
    }
    if let Some(v) = c4.system_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.system_font_size = v;
    }
    take_set!(config.layout.c4, c4; system_font_family);
    if let Some(v) = c4.system_font_weight.take() {
        config.layout.c4.system_font_weight = v.as_string();
    }
    if let Some(v) = c4.external_system_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.external_system_font_size = v;
    }
    take_set!(config.layout.c4, c4; external_system_font_family);
    if let Some(v) = c4.external_system_font_weight.take() {
        config.layout.c4.external_system_font_weight = v.as_string();
    }
    if let Some(v) = c4.system_db_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.system_db_font_size = v;
    }
    take_set!(config.layout.c4, c4; system_db_font_family);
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
    take_set!(config.layout.c4, c4; external_system_db_font_family);
    if let Some(v) = c4.external_system_db_font_weight.take() {
        config.layout.c4.external_system_db_font_weight = v.as_string();
    }
    if let Some(v) = c4.system_queue_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.system_queue_font_size = v;
    }
    take_set!(config.layout.c4, c4; system_queue_font_family);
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
    take_set!(config.layout.c4, c4; external_system_queue_font_family);
    if let Some(v) = c4.external_system_queue_font_weight.take() {
        config.layout.c4.external_system_queue_font_weight = v.as_string();
    }
}

/// Apply the font options for boundaries, messages and containers.
fn apply_c4_fonts_boundary_message_containers(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.boundary_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.boundary_font_size = v;
    }
    take_set!(config.layout.c4, c4; boundary_font_family);
    if let Some(v) = c4.boundary_font_weight.take() {
        config.layout.c4.boundary_font_weight = v.as_string();
    }
    if let Some(v) = c4.message_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.message_font_size = v;
    }
    take_set!(config.layout.c4, c4; message_font_family);
    if let Some(v) = c4.message_font_weight.take() {
        config.layout.c4.message_font_weight = v.as_string();
    }
    if let Some(v) = c4.container_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.container_font_size = v;
    }
    take_set!(config.layout.c4, c4; container_font_family);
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
    take_set!(config.layout.c4, c4; external_container_font_family);
    if let Some(v) = c4.external_container_font_weight.take() {
        config.layout.c4.external_container_font_weight = v.as_string();
    }
    if let Some(v) = c4.container_db_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.container_db_font_size = v;
    }
    take_set!(config.layout.c4, c4; container_db_font_family);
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
    take_set!(config.layout.c4, c4; external_container_db_font_family);
    if let Some(v) = c4.external_container_db_font_weight.take() {
        config.layout.c4.external_container_db_font_weight = v.as_string();
    }
    if let Some(v) = c4.container_queue_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.container_queue_font_size = v;
    }
    take_set!(config.layout.c4, c4; container_queue_font_family);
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
    take_set!(config.layout.c4, c4; external_container_queue_font_family);
    if let Some(v) = c4.external_container_queue_font_weight.take() {
        config.layout.c4.external_container_queue_font_weight = v.as_string();
    }
}

/// Apply the font options for components.
fn apply_c4_fonts_components(config: &mut Config, c4: &mut C4ConfigFile) {
    if let Some(v) = c4.component_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.component_font_size = v;
    }
    take_set!(config.layout.c4, c4; component_font_family);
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
    take_set!(config.layout.c4, c4; external_component_font_family);
    if let Some(v) = c4.external_component_font_weight.take() {
        config.layout.c4.external_component_font_weight = v.as_string();
    }
    if let Some(v) = c4.component_db_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.component_db_font_size = v;
    }
    take_set!(config.layout.c4, c4; component_db_font_family);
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
    take_set!(config.layout.c4, c4; external_component_db_font_family);
    if let Some(v) = c4.external_component_db_font_weight.take() {
        config.layout.c4.external_component_db_font_weight = v.as_string();
    }
    if let Some(v) = c4.component_queue_font_size.take().and_then(|v| v.as_f32()) {
        config.layout.c4.component_queue_font_size = v;
    }
    take_set!(config.layout.c4, c4; component_queue_font_family);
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
    take_set!(config.layout.c4, c4; external_component_queue_font_family);
    if let Some(v) = c4.external_component_queue_font_weight.take() {
        config.layout.c4.external_component_queue_font_weight = v.as_string();
    }
}

/// Apply the colour options for persons and systems.
fn apply_c4_colors_people_and_systems(config: &mut Config, c4: &mut C4ConfigFile) {
    take_set!(config.layout.c4, c4;
        person_bg_color, person_border_color, external_person_bg_color,
        external_person_border_color, system_bg_color, system_border_color, system_db_bg_color,
        system_db_border_color, system_queue_bg_color, system_queue_border_color,
        external_system_bg_color, external_system_border_color, external_system_db_bg_color,
        external_system_db_border_color, external_system_queue_bg_color,
        external_system_queue_border_color,
    );
}

/// Apply the colour options for containers.
fn apply_c4_colors_containers(config: &mut Config, c4: &mut C4ConfigFile) {
    take_set!(config.layout.c4, c4;
        container_bg_color, container_border_color, container_db_bg_color,
        container_db_border_color, container_queue_bg_color, container_queue_border_color,
        external_container_bg_color, external_container_border_color,
        external_container_db_bg_color, external_container_db_border_color,
        external_container_queue_bg_color, external_container_queue_border_color,
    );
}

/// Apply the colour options for components.
fn apply_c4_colors_components(config: &mut Config, c4: &mut C4ConfigFile) {
    take_set!(config.layout.c4, c4;
        component_bg_color, component_border_color, component_db_bg_color,
        component_db_border_color, component_queue_bg_color, component_queue_border_color,
        external_component_bg_color, external_component_border_color,
        external_component_db_bg_color, external_component_db_border_color,
        external_component_queue_bg_color, external_component_queue_border_color,
    );
}
