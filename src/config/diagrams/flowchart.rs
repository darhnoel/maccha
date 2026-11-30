use crate::config::FlowchartLayoutEngine;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
