//! `c4` section of the config file.

use crate::config::Config;
use crate::config::file::C4ConfigFile;

pub(super) fn apply_c4(config: &mut Config, c4: C4ConfigFile) {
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
