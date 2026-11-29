//! `merge_init_config` helpers for the smaller layout sections.

use crate::config::file::PieConfigFile;
use crate::config::load::{apply_pie_config_file, parse_aspect_ratio_json};
use crate::config::{Config, FlowchartLayoutEngine};

/// Apply `preferredAspectRatio` of an init directive.
pub(super) fn merge_preferred_aspect_ratio(config: &mut Config, init: &serde_json::Value) {
    if let Some(ratio) = init
        .get("preferredAspectRatio")
        .and_then(parse_aspect_ratio_json)
    {
        config.layout.preferred_aspect_ratio = Some(ratio);
    }
}

/// Apply the `pie` section of an init directive.
pub(super) fn merge_pie(config: &mut Config, init: &serde_json::Value) {
    if let Some(pie) = init.get("pie")
        && let Ok(pie_file) = serde_json::from_value::<PieConfigFile>(pie.clone())
    {
        apply_pie_config_file(&mut config.layout.pie, pie_file);
    }
}

/// Apply the `flowchart` section of an init directive.
pub(super) fn merge_flowchart(config: &mut Config, init: &serde_json::Value) {
    if let Some(flowchart) = init.get("flowchart") {
        if let Some(val) = flowchart.get("nodeSpacing").and_then(|v| v.as_f64()) {
            config.layout.node_spacing = val as f32;
        }
        if let Some(val) = flowchart.get("rankSpacing").and_then(|v| v.as_f64()) {
            config.layout.rank_spacing = val as f32;
        }
        if let Some(val) = flowchart.get("engine").and_then(|v| v.as_str()) {
            config.layout.flowchart.engine = match val.to_ascii_lowercase().as_str() {
                "current" => FlowchartLayoutEngine::Current,
                "dagre" => FlowchartLayoutEngine::Dagre,
                "auto" => FlowchartLayoutEngine::Auto,
                _ => config.layout.flowchart.engine,
            };
        }
        if let Some(val) = flowchart.get("orderPasses").and_then(|v| v.as_u64()) {
            config.layout.flowchart.order_passes = val as usize;
        }
        if let Some(val) = flowchart.get("portPadRatio").and_then(|v| v.as_f64()) {
            config.layout.flowchart.port_pad_ratio = val as f32;
        }
        if let Some(val) = flowchart.get("portPadMin").and_then(|v| v.as_f64()) {
            config.layout.flowchart.port_pad_min = val as f32;
        }
        if let Some(val) = flowchart.get("portPadMax").and_then(|v| v.as_f64()) {
            config.layout.flowchart.port_pad_max = val as f32;
        }
        if let Some(val) = flowchart.get("portSideBias").and_then(|v| v.as_f64()) {
            config.layout.flowchart.port_side_bias = val as f32;
        }
    }
}

/// Apply `timeline.defaultDirection` of an init directive.
pub(super) fn merge_timeline(config: &mut Config, init: &serde_json::Value) {
    if let Some(direction) = init
        .get("timeline")
        .and_then(|timeline| timeline.get("defaultDirection"))
        .and_then(|v| v.as_str())
    {
        config.layout.timeline.direction = direction.to_ascii_uppercase();
    }
}

/// Apply `mindmap.layoutAlgorithm` of an init directive.
pub(super) fn merge_mindmap(config: &mut Config, init: &serde_json::Value) {
    if let Some(mindmap) = init.get("mindmap").and_then(|v| v.as_object())
        && let Some(val) = mindmap.get("layoutAlgorithm").and_then(|v| v.as_str())
    {
        config.layout.mindmap.layout_algorithm = val.to_string();
    }
}
