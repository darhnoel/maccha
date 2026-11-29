//! `merge_init_config` helper for the `c4` section.

use crate::config::Config;

/// Apply the `c4` section of an init directive.
pub(super) fn merge_c4(config: &mut Config, init: &serde_json::Value) {
    if let Some(c4) = init.get("c4").and_then(|v| v.as_object()) {
        let get_f32 =
            |map: &serde_json::Map<String, serde_json::Value>, key: &str| -> Option<f32> {
                map.get(key).and_then(|val| match val {
                    serde_json::Value::Number(num) => num.as_f64().map(|v| v as f32),
                    serde_json::Value::String(text) => text.trim().parse::<f32>().ok(),
                    _ => None,
                })
            };
        let get_usize =
            |map: &serde_json::Map<String, serde_json::Value>, key: &str| -> Option<usize> {
                map.get(key).and_then(|val| match val {
                    serde_json::Value::Number(num) => num.as_u64().map(|v| v as usize),
                    serde_json::Value::String(text) => text.trim().parse::<usize>().ok(),
                    _ => None,
                })
            };
        let get_bool = |map: &serde_json::Map<String, serde_json::Value>,
                        key: &str|
         -> Option<bool> { map.get(key).and_then(|val| val.as_bool()) };
        let get_string =
            |map: &serde_json::Map<String, serde_json::Value>, key: &str| -> Option<String> {
                map.get(key)
                    .and_then(|val| val.as_str())
                    .map(|val| val.to_string())
            };
        let get_num_or_string_f32 =
            |map: &serde_json::Map<String, serde_json::Value>, key: &str| -> Option<f32> {
                map.get(key).and_then(|val| match val {
                    serde_json::Value::Number(num) => num.as_f64().map(|v| v as f32),
                    serde_json::Value::String(text) => text.trim().parse::<f32>().ok(),
                    _ => None,
                })
            };
        let get_num_or_string_string =
            |map: &serde_json::Map<String, serde_json::Value>, key: &str| -> Option<String> {
                map.get(key).and_then(|val| match val {
                    serde_json::Value::String(text) => Some(text.to_string()),
                    serde_json::Value::Number(num) => num.as_f64().map(|v| v.to_string()),
                    _ => None,
                })
            };

        if let Some(val) = get_bool(c4, "useMaxWidth") {
            config.layout.c4.use_max_width = val;
        }
        if let Some(val) = get_f32(c4, "diagramMarginX") {
            config.layout.c4.diagram_margin_x = val;
        }
        if let Some(val) = get_f32(c4, "diagramMarginY") {
            config.layout.c4.diagram_margin_y = val;
        }
        if let Some(val) = get_f32(c4, "c4ShapeMargin") {
            config.layout.c4.c4_shape_margin = val;
        }
        if let Some(val) = get_f32(c4, "c4ShapePadding") {
            config.layout.c4.c4_shape_padding = val;
        }
        if let Some(val) = get_f32(c4, "width") {
            config.layout.c4.width = val;
        }
        if let Some(val) = get_f32(c4, "height") {
            config.layout.c4.height = val;
        }
        if let Some(val) = get_f32(c4, "boxMargin") {
            config.layout.c4.box_margin = val;
        }
        if let Some(val) = get_usize(c4, "c4ShapeInRow") {
            config.layout.c4.c4_shape_in_row = val;
        }
        if let Some(val) = get_f32(c4, "nextLinePaddingX") {
            config.layout.c4.next_line_padding_x = val;
        }
        if let Some(val) = get_usize(c4, "c4BoundaryInRow") {
            config.layout.c4.c4_boundary_in_row = val;
        }
        if let Some(val) = get_bool(c4, "wrap") {
            config.layout.c4.wrap = val;
        }
        if let Some(val) = get_f32(c4, "wrapPadding") {
            config.layout.c4.wrap_padding = val;
        }
        if let Some(val) = get_f32(c4, "textLineHeight") {
            config.layout.c4.text_line_height = val;
        }
        if let Some(val) = get_f32(c4, "textLineHeightSmallAdd") {
            config.layout.c4.text_line_height_small_add = val;
        }
        if let Some(val) = get_f32(c4, "textLineHeightSmallThreshold") {
            config.layout.c4.text_line_height_small_threshold = val;
        }
        if let Some(val) = get_f32(c4, "shapeCornerRadius") {
            config.layout.c4.shape_corner_radius = val;
        }
        if let Some(val) = get_f32(c4, "shapeStrokeWidth") {
            config.layout.c4.shape_stroke_width = val;
        }
        if let Some(val) = get_f32(c4, "boundaryCornerRadius") {
            config.layout.c4.boundary_corner_radius = val;
        }
        if let Some(val) = get_f32(c4, "personIconSize") {
            config.layout.c4.person_icon_size = val;
        }
        if let Some(val) = get_f32(c4, "dbEllipseHeight") {
            config.layout.c4.db_ellipse_height = val;
        }
        if let Some(val) = get_f32(c4, "queueCurveRadius") {
            config.layout.c4.queue_curve_radius = val;
        }
        if let Some(val) = get_string(c4, "boundaryStroke") {
            config.layout.c4.boundary_stroke = val;
        }
        if let Some(val) = get_string(c4, "boundaryDasharray") {
            config.layout.c4.boundary_dasharray = val;
        }
        if let Some(val) = get_f32(c4, "boundaryStrokeWidth") {
            config.layout.c4.boundary_stroke_width = val;
        }
        if let Some(val) = get_string(c4, "boundaryFill") {
            config.layout.c4.boundary_fill = val;
        }
        if let Some(val) = get_f32(c4, "boundaryFillOpacity") {
            config.layout.c4.boundary_fill_opacity = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "personFontSize") {
            config.layout.c4.person_font_size = val;
        }
        if let Some(val) = get_string(c4, "personFontFamily") {
            config.layout.c4.person_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "personFontWeight") {
            config.layout.c4.person_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalPersonFontSize") {
            config.layout.c4.external_person_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalPersonFontFamily") {
            config.layout.c4.external_person_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalPersonFontWeight") {
            config.layout.c4.external_person_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "systemFontSize") {
            config.layout.c4.system_font_size = val;
        }
        if let Some(val) = get_string(c4, "systemFontFamily") {
            config.layout.c4.system_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "systemFontWeight") {
            config.layout.c4.system_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalSystemFontSize") {
            config.layout.c4.external_system_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalSystemFontFamily") {
            config.layout.c4.external_system_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalSystemFontWeight") {
            config.layout.c4.external_system_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "systemDbFontSize") {
            config.layout.c4.system_db_font_size = val;
        }
        if let Some(val) = get_string(c4, "systemDbFontFamily") {
            config.layout.c4.system_db_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "systemDbFontWeight") {
            config.layout.c4.system_db_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalSystemDbFontSize") {
            config.layout.c4.external_system_db_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalSystemDbFontFamily") {
            config.layout.c4.external_system_db_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalSystemDbFontWeight") {
            config.layout.c4.external_system_db_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "systemQueueFontSize") {
            config.layout.c4.system_queue_font_size = val;
        }
        if let Some(val) = get_string(c4, "systemQueueFontFamily") {
            config.layout.c4.system_queue_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "systemQueueFontWeight") {
            config.layout.c4.system_queue_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalSystemQueueFontSize") {
            config.layout.c4.external_system_queue_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalSystemQueueFontFamily") {
            config.layout.c4.external_system_queue_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalSystemQueueFontWeight") {
            config.layout.c4.external_system_queue_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "boundaryFontSize") {
            config.layout.c4.boundary_font_size = val;
        }
        if let Some(val) = get_string(c4, "boundaryFontFamily") {
            config.layout.c4.boundary_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "boundaryFontWeight") {
            config.layout.c4.boundary_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "messageFontSize") {
            config.layout.c4.message_font_size = val;
        }
        if let Some(val) = get_string(c4, "messageFontFamily") {
            config.layout.c4.message_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "messageFontWeight") {
            config.layout.c4.message_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "containerFontSize") {
            config.layout.c4.container_font_size = val;
        }
        if let Some(val) = get_string(c4, "containerFontFamily") {
            config.layout.c4.container_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "containerFontWeight") {
            config.layout.c4.container_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalContainerFontSize") {
            config.layout.c4.external_container_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalContainerFontFamily") {
            config.layout.c4.external_container_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalContainerFontWeight") {
            config.layout.c4.external_container_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "containerDbFontSize") {
            config.layout.c4.container_db_font_size = val;
        }
        if let Some(val) = get_string(c4, "containerDbFontFamily") {
            config.layout.c4.container_db_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "containerDbFontWeight") {
            config.layout.c4.container_db_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalContainerDbFontSize") {
            config.layout.c4.external_container_db_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalContainerDbFontFamily") {
            config.layout.c4.external_container_db_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalContainerDbFontWeight") {
            config.layout.c4.external_container_db_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "containerQueueFontSize") {
            config.layout.c4.container_queue_font_size = val;
        }
        if let Some(val) = get_string(c4, "containerQueueFontFamily") {
            config.layout.c4.container_queue_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "containerQueueFontWeight") {
            config.layout.c4.container_queue_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalContainerQueueFontSize") {
            config.layout.c4.external_container_queue_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalContainerQueueFontFamily") {
            config.layout.c4.external_container_queue_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalContainerQueueFontWeight") {
            config.layout.c4.external_container_queue_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "componentFontSize") {
            config.layout.c4.component_font_size = val;
        }
        if let Some(val) = get_string(c4, "componentFontFamily") {
            config.layout.c4.component_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "componentFontWeight") {
            config.layout.c4.component_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalComponentFontSize") {
            config.layout.c4.external_component_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalComponentFontFamily") {
            config.layout.c4.external_component_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalComponentFontWeight") {
            config.layout.c4.external_component_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "componentDbFontSize") {
            config.layout.c4.component_db_font_size = val;
        }
        if let Some(val) = get_string(c4, "componentDbFontFamily") {
            config.layout.c4.component_db_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "componentDbFontWeight") {
            config.layout.c4.component_db_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalComponentDbFontSize") {
            config.layout.c4.external_component_db_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalComponentDbFontFamily") {
            config.layout.c4.external_component_db_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalComponentDbFontWeight") {
            config.layout.c4.external_component_db_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "componentQueueFontSize") {
            config.layout.c4.component_queue_font_size = val;
        }
        if let Some(val) = get_string(c4, "componentQueueFontFamily") {
            config.layout.c4.component_queue_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "componentQueueFontWeight") {
            config.layout.c4.component_queue_font_weight = val;
        }
        if let Some(val) = get_num_or_string_f32(c4, "externalComponentQueueFontSize") {
            config.layout.c4.external_component_queue_font_size = val;
        }
        if let Some(val) = get_string(c4, "externalComponentQueueFontFamily") {
            config.layout.c4.external_component_queue_font_family = val;
        }
        if let Some(val) = get_num_or_string_string(c4, "externalComponentQueueFontWeight") {
            config.layout.c4.external_component_queue_font_weight = val;
        }
        if let Some(val) = get_string(c4, "personBgColor") {
            config.layout.c4.person_bg_color = val;
        }
        if let Some(val) = get_string(c4, "personBorderColor") {
            config.layout.c4.person_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalPersonBgColor") {
            config.layout.c4.external_person_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalPersonBorderColor") {
            config.layout.c4.external_person_border_color = val;
        }
        if let Some(val) = get_string(c4, "systemBgColor") {
            config.layout.c4.system_bg_color = val;
        }
        if let Some(val) = get_string(c4, "systemBorderColor") {
            config.layout.c4.system_border_color = val;
        }
        if let Some(val) = get_string(c4, "systemDbBgColor") {
            config.layout.c4.system_db_bg_color = val;
        }
        if let Some(val) = get_string(c4, "systemDbBorderColor") {
            config.layout.c4.system_db_border_color = val;
        }
        if let Some(val) = get_string(c4, "systemQueueBgColor") {
            config.layout.c4.system_queue_bg_color = val;
        }
        if let Some(val) = get_string(c4, "systemQueueBorderColor") {
            config.layout.c4.system_queue_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalSystemBgColor") {
            config.layout.c4.external_system_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalSystemBorderColor") {
            config.layout.c4.external_system_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalSystemDbBgColor") {
            config.layout.c4.external_system_db_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalSystemDbBorderColor") {
            config.layout.c4.external_system_db_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalSystemQueueBgColor") {
            config.layout.c4.external_system_queue_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalSystemQueueBorderColor") {
            config.layout.c4.external_system_queue_border_color = val;
        }
        if let Some(val) = get_string(c4, "containerBgColor") {
            config.layout.c4.container_bg_color = val;
        }
        if let Some(val) = get_string(c4, "containerBorderColor") {
            config.layout.c4.container_border_color = val;
        }
        if let Some(val) = get_string(c4, "containerDbBgColor") {
            config.layout.c4.container_db_bg_color = val;
        }
        if let Some(val) = get_string(c4, "containerDbBorderColor") {
            config.layout.c4.container_db_border_color = val;
        }
        if let Some(val) = get_string(c4, "containerQueueBgColor") {
            config.layout.c4.container_queue_bg_color = val;
        }
        if let Some(val) = get_string(c4, "containerQueueBorderColor") {
            config.layout.c4.container_queue_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalContainerBgColor") {
            config.layout.c4.external_container_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalContainerBorderColor") {
            config.layout.c4.external_container_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalContainerDbBgColor") {
            config.layout.c4.external_container_db_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalContainerDbBorderColor") {
            config.layout.c4.external_container_db_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalContainerQueueBgColor") {
            config.layout.c4.external_container_queue_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalContainerQueueBorderColor") {
            config.layout.c4.external_container_queue_border_color = val;
        }
        if let Some(val) = get_string(c4, "componentBgColor") {
            config.layout.c4.component_bg_color = val;
        }
        if let Some(val) = get_string(c4, "componentBorderColor") {
            config.layout.c4.component_border_color = val;
        }
        if let Some(val) = get_string(c4, "componentDbBgColor") {
            config.layout.c4.component_db_bg_color = val;
        }
        if let Some(val) = get_string(c4, "componentDbBorderColor") {
            config.layout.c4.component_db_border_color = val;
        }
        if let Some(val) = get_string(c4, "componentQueueBgColor") {
            config.layout.c4.component_queue_bg_color = val;
        }
        if let Some(val) = get_string(c4, "componentQueueBorderColor") {
            config.layout.c4.component_queue_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalComponentBgColor") {
            config.layout.c4.external_component_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalComponentBorderColor") {
            config.layout.c4.external_component_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalComponentDbBgColor") {
            config.layout.c4.external_component_db_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalComponentDbBorderColor") {
            config.layout.c4.external_component_db_border_color = val;
        }
        if let Some(val) = get_string(c4, "externalComponentQueueBgColor") {
            config.layout.c4.external_component_queue_bg_color = val;
        }
        if let Some(val) = get_string(c4, "externalComponentQueueBorderColor") {
            config.layout.c4.external_component_queue_border_color = val;
        }
    }
}
