use super::{FlowchartRoutingPerformanceProfile, FlowchartRoutingTier, RoutedSideSearchProfile};
use crate::ir::{DiagramKind, Graph};

pub(super) fn flowchart_routing_performance_profile(
    graph: &Graph,
    layout_node_count: usize,
    tiny_graph: bool,
) -> FlowchartRoutingPerformanceProfile {
    let edge_count = graph.edges.len();
    let use_route_occupancy = !tiny_graph && edge_count > 2;
    if graph.kind != DiagramKind::Flowchart || graph.edges.is_empty() {
        return FlowchartRoutingPerformanceProfile {
            tier: FlowchartRoutingTier::Disabled,
            side_search: None,
            global_route_passes: 0,
            negotiated_congestion_passes: 0,
            use_route_occupancy,
            allow_exterior_fallback: false,
        };
    }

    let node_count = layout_node_count.max(1);
    let dense = edge_count.saturating_mul(2) >= node_count.saturating_mul(3);
    let compound = !graph.subgraphs.is_empty();

    // Port-side scoring is available for every flowchart, including compound
    // graphs. The tier makes the tradeoff explicit: exact search for small
    // diagrams, bounded fast scoring for dense medium diagrams, and linear caps
    // for very large diagrams so worst-case routing remains predictable.
    let (tier, side_search) = if edge_count <= 64 {
        let offset_candidates = if edge_count <= 32 { 4 } else { 3 };
        (
            FlowchartRoutingTier::Exact,
            RoutedSideSearchProfile {
                max_candidates: 5,
                port_offset_candidates: offset_candidates,
                max_refined_edges: None,
                fast_route: tiny_graph,
                use_grid: !tiny_graph,
                use_existing_segments: true,
            },
        )
    } else if edge_count > 320 {
        (
            FlowchartRoutingTier::Linear,
            RoutedSideSearchProfile {
                max_candidates: 3,
                port_offset_candidates: 2,
                max_refined_edges: Some(320),
                fast_route: true,
                use_grid: false,
                use_existing_segments: false,
            },
        )
    } else if edge_count <= 160 || compound || dense {
        (
            FlowchartRoutingTier::Bounded,
            RoutedSideSearchProfile {
                max_candidates: 4,
                port_offset_candidates: 3,
                max_refined_edges: None,
                fast_route: true,
                use_grid: false,
                use_existing_segments: edge_count <= 160,
            },
        )
    } else {
        (
            FlowchartRoutingTier::Linear,
            RoutedSideSearchProfile {
                max_candidates: 3,
                port_offset_candidates: 2,
                max_refined_edges: Some(320),
                fast_route: true,
                use_grid: false,
                use_existing_segments: false,
            },
        )
    };

    let global_route_passes = match tier {
        FlowchartRoutingTier::Exact if (3..=48).contains(&edge_count) => 2,
        FlowchartRoutingTier::Exact if edge_count >= 3 => 1,
        FlowchartRoutingTier::Bounded if (3..=128).contains(&edge_count) => 1,
        _ => 0,
    };

    let density = edge_count as f32 / node_count as f32;
    let negotiated_congestion_passes = match tier {
        FlowchartRoutingTier::Exact if edge_count >= 12 && density >= 1.1 => 2,
        FlowchartRoutingTier::Bounded if edge_count <= 160 && density >= 1.35 => 1,
        _ => 0,
    };

    FlowchartRoutingPerformanceProfile {
        tier,
        side_search: Some(side_search),
        global_route_passes,
        negotiated_congestion_passes,
        use_route_occupancy,
        allow_exterior_fallback: true,
    }
}
