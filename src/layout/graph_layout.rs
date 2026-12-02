use super::flowchart::layered_engine::LayeredLayoutSnapshot;
use super::flowchart::manual_layout::ManualLayoutRanks;
use super::nodes::{build_node_layout, resolve_node_style, shape_size};
use super::{
    FLOWCHART_EDGE_LABEL_WRAP_MAX_CHARS, FLOWCHART_EDGE_LABEL_WRAP_TRIGGER_CHARS, Layout,
    LayoutStageMetrics, NodeLayout, STATE_MARKER_SIZE_SCALE, SubgraphAnchorInfo, TextBlock,
    apply_subgraph_anchor_sizes, apply_subgraph_anchors, apply_subgraph_direction_overrides,
    apply_subgraph_node_layout_passes, build_subgraph_layouts, flowchart, is_horizontal,
    mark_subgraph_anchor_nodes_hidden, measure_label, measure_label_with_font_size,
    measure_node_label, pick_subgraph_anchor_child, subgraph_anchor_id,
    subgraph_padding_from_label,
};
use crate::config::{FlowchartLayoutEngine, LayoutConfig};
use crate::ir::{Direction, Graph};
use crate::text::segment::label_len;
use crate::theme::Theme;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

/// Edge labels measured once and reused by layout, routing and edge building.
struct MeasuredEdgeLabels {
    route: Vec<Option<TextBlock>>,
    start: Vec<Option<TextBlock>>,
    end: Vec<Option<TextBlock>>,
}

/// The read-only inputs of the layered node-placement engines.
#[derive(Clone, Copy)]
struct LayeredLayoutInputs<'a> {
    graph: &'a Graph,
    theme: &'a Theme,
    config: &'a LayoutConfig,
    layout_node_ids: &'a [String],
    layout_set: &'a HashSet<String>,
    layout_edges: &'a [crate::ir::Edge],
    edge_route_labels: &'a [Option<TextBlock>],
}

pub(super) fn compute_flowchart_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
    mut stage_metrics: Option<&mut LayoutStageMetrics>,
) -> Layout {
    let mut effective_config = flowchart::policy::apply_initial_config_heuristics(graph, config);
    let tiny_graph = flowchart::policy::is_tiny_graph_layout(graph);
    let mut nodes = measure_flowchart_nodes(graph, theme, &effective_config);

    flowchart::policy::apply_measured_spacing_heuristics(
        graph,
        theme,
        &mut effective_config,
        &nodes,
    );

    let config = &effective_config;

    let anchor_ids = mark_subgraph_anchor_nodes_hidden(graph, &mut nodes);
    let mut anchor_info = apply_subgraph_anchor_sizes(graph, &mut nodes, theme, config);
    let mut anchored_subgraph_nodes = anchored_subgraph_node_ids(graph, &anchor_info);

    let anchored_indices: HashSet<usize> = anchor_info.values().map(|info| info.sub_idx).collect();
    let edge_redirects =
        subgraph_anchor_edge_redirects(graph, &nodes, &anchored_indices, &anchor_ids);
    let layout_edges = redirect_layout_edges(graph, &edge_redirects);

    let mut layout_node_ids = ordered_layout_node_ids(graph, &anchored_subgraph_nodes);
    let mut layout_set: HashSet<String> = layout_node_ids.iter().cloned().collect();

    if anchor_info.is_empty() {
        anchor_info = apply_subgraph_anchor_sizes(graph, &mut nodes, theme, config);
        anchored_subgraph_nodes.clear();
        for info in anchor_info.values() {
            if let Some(sub) = graph.subgraphs.get(info.sub_idx) {
                anchored_subgraph_nodes.extend(sub.nodes.iter().cloned());
            }
        }
        if !anchored_subgraph_nodes.is_empty() {
            layout_node_ids.retain(|id| !anchored_subgraph_nodes.contains(id));
        }
        layout_set = layout_node_ids.iter().cloned().collect();
    }

    let edge_labels = measure_flowchart_edge_labels(graph, theme, config);

    let mut label_dummy_ids: Vec<Option<String>> = vec![None; graph.edges.len()];
    let layered_layout_started = Instant::now();
    let (rank_info, layered_snapshot) = run_layered_layout(
        &LayeredLayoutInputs {
            graph,
            theme,
            config,
            layout_node_ids: &layout_node_ids,
            layout_set: &layout_set,
            layout_edges: &layout_edges,
            edge_route_labels: &edge_labels.route,
        },
        &mut nodes,
        &mut label_dummy_ids,
    );
    if let Some(metrics) = stage_metrics.as_deref_mut() {
        metrics.layered_layout_us = layered_layout_started.elapsed().as_micros();
        metrics.layered_layout = Some(layered_snapshot);
    }

    // Opt-in aspect-ratio goal: fold over-wide flowcharts into serpentine
    // bands before the downstream passes see the geometry. No-op unless
    // `preferred_aspect_ratio` is set and the fold is scored as an
    // improvement; the stretch pass in `apply_preferred_aspect_ratio_layout`
    // remains the residual refiner either way.
    let fold_outcome = flowchart::aspect_fold::apply_aspect_ratio_band_fold(
        graph,
        &rank_info,
        &layout_edges,
        &mut nodes,
        config,
    );

    apply_flowchart_node_passes(
        graph,
        &mut nodes,
        theme,
        config,
        &layout_edges,
        (&anchored_indices, &anchor_info),
        fold_outcome.is_some(),
    );

    let subgraphs = build_subgraph_layouts(graph, &nodes, theme, config);
    apply_subgraph_anchors(graph, &subgraphs, &mut nodes);
    #[cfg(debug_assertions)]
    if graph.kind == crate::ir::DiagramKind::Flowchart {
        let report = flowchart::stage_validation::validate_node_placement(graph, &nodes);
        flowchart::stage_validation::debug_assert_structural("node-placement", report);
    }

    let edges = flowchart::edge_pipeline::build_routed_edges(
        flowchart::edge_pipeline::RoutedEdgeBuildContext {
            graph,
            nodes: &nodes,
            subgraphs: &subgraphs,
            config,
            layout_node_count: layout_node_ids.len(),
            edge_route_labels: &edge_labels.route,
            edge_start_labels: &edge_labels.start,
            edge_end_labels: &edge_labels.end,
            label_dummy_ids: &label_dummy_ids,
            tiny_graph,
            stage_metrics,
        },
    );

    flowchart::finalize::finalize_graph_layout(graph, nodes, edges, subgraphs, theme, config)
}

/// Measures every node's label and builds its initial (unplaced) layout.
fn measure_flowchart_nodes(
    graph: &Graph,
    theme: &Theme,
    effective_config: &LayoutConfig,
) -> BTreeMap<String, NodeLayout> {
    let mut nodes = BTreeMap::new();
    let measure_font_size = theme.font_size;
    let mut label_config = effective_config.clone();
    if graph.kind == crate::ir::DiagramKind::Class {
        label_config.label_line_height = label_config.class_label_line_height();
    }

    for node in graph.nodes.values() {
        let label = measure_node_label(
            &node.label,
            graph.kind,
            measure_font_size,
            &label_config,
            theme.font_family.as_str(),
        );
        let label_empty = label.lines.len() == 1 && label.lines[0].trim().is_empty();
        let (mut width, mut height) =
            shape_size(node.shape, &label, effective_config, theme, graph.kind);
        if graph.kind == crate::ir::DiagramKind::State
            && label_empty
            && matches!(
                node.shape,
                crate::ir::NodeShape::Circle | crate::ir::NodeShape::DoubleCircle
            )
        {
            let size = theme.font_size * STATE_MARKER_SIZE_SCALE;
            width = size;
            height = size;
        }
        let mut style = resolve_node_style(node.id.as_str(), graph);
        if graph.kind == crate::ir::DiagramKind::State
            && node.shape == crate::ir::NodeShape::ForkJoin
            && label_empty
        {
            // Fork/join bars in state diagrams should render as solid markers.
            if style.fill.is_none() {
                style.fill = Some(theme.line_color.clone());
            }
            if style.stroke.is_none() {
                style.stroke = Some(theme.line_color.clone());
            }
            if style.stroke_width.is_none() {
                style.stroke_width = Some(1.0);
            }
        }
        nodes.insert(
            node.id.clone(),
            build_node_layout(node, label, width, height, style, graph),
        );
    }
    nodes
}

/// The member nodes of every anchored subgraph.
fn anchored_subgraph_node_ids(
    graph: &Graph,
    anchor_info: &HashMap<String, SubgraphAnchorInfo>,
) -> HashSet<String> {
    let mut anchored_subgraph_nodes: HashSet<String> = HashSet::new();
    for info in anchor_info.values() {
        if let Some(sub) = graph.subgraphs.get(info.sub_idx) {
            anchored_subgraph_nodes.extend(sub.nodes.iter().cloned());
        }
    }
    anchored_subgraph_nodes
}

/// Maps the anchor node of each non-anchored subgraph to the child that edges
/// to it should attach to instead.
fn subgraph_anchor_edge_redirects(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
    anchored_indices: &HashSet<usize>,
    anchor_ids: &HashSet<String>,
) -> HashMap<String, String> {
    let mut edge_redirects: HashMap<String, String> = HashMap::new();
    if !graph.subgraphs.is_empty() {
        for (idx, sub) in graph.subgraphs.iter().enumerate() {
            let Some(anchor_id) = subgraph_anchor_id(sub, nodes) else {
                continue;
            };
            if anchored_indices.contains(&idx) {
                continue;
            }
            if let Some(anchor_child) = pick_subgraph_anchor_child(sub, graph, anchor_ids)
                && anchor_child != anchor_id
            {
                edge_redirects.insert(anchor_id.to_string(), anchor_child);
            }
        }
    }
    edge_redirects
}

fn redirect_layout_edges(
    graph: &Graph,
    edge_redirects: &HashMap<String, String>,
) -> Vec<crate::ir::Edge> {
    let mut layout_edges: Vec<crate::ir::Edge> = Vec::with_capacity(graph.edges.len());
    for edge in &graph.edges {
        let mut layout_edge = edge.clone();
        if let Some(new_from) = edge_redirects.get(&layout_edge.from) {
            layout_edge.from = new_from.clone();
        }
        if let Some(new_to) = edge_redirects.get(&layout_edge.to) {
            layout_edge.to = new_to.clone();
        }
        layout_edges.push(layout_edge);
    }
    layout_edges
}

/// Node ids in declaration order (ties by id), minus anchored subgraph members.
fn ordered_layout_node_ids(
    graph: &Graph,
    anchored_subgraph_nodes: &HashSet<String>,
) -> Vec<String> {
    let mut layout_node_ids: Vec<String> = graph.nodes.keys().cloned().collect();
    layout_node_ids.sort_by(|a, b| {
        graph
            .node_order
            .get(a)
            .copied()
            .unwrap_or(usize::MAX)
            .cmp(&graph.node_order.get(b).copied().unwrap_or(usize::MAX))
            .then_with(|| a.cmp(b))
    });
    if !anchored_subgraph_nodes.is_empty() {
        layout_node_ids.retain(|id| !anchored_subgraph_nodes.contains(id));
    }
    layout_node_ids
}

/// Pre-measures all edge labels once (reused across layout, routing, and edge
/// construction).
fn measure_flowchart_edge_labels(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> MeasuredEdgeLabels {
    let measure_edge_field = |field: &Option<String>| -> Option<TextBlock> {
        field.as_ref().map(|label| {
            let label_text = if graph.kind == crate::ir::DiagramKind::Requirement {
                requirement_edge_label_text(label, config)
            } else {
                label.clone()
            };
            if graph.kind == crate::ir::DiagramKind::Flowchart
                && !label_text.contains('\n')
                && !label_text.contains("<br")
                && label_len(&label_text) >= FLOWCHART_EDGE_LABEL_WRAP_TRIGGER_CHARS
            {
                // Keep very long flowchart edge labels in a narrower block so
                // routing + placement can avoid large cross-label collisions.
                let mut wrap_cfg = config.clone();
                wrap_cfg.max_label_width_chars = wrap_cfg
                    .max_label_width_chars
                    .min(FLOWCHART_EDGE_LABEL_WRAP_MAX_CHARS);
                measure_label_with_font_size(
                    &label_text,
                    theme.font_size.max(16.0),
                    &wrap_cfg,
                    true,
                    theme.font_family.as_str(),
                )
            } else {
                measure_label(&label_text, theme, config)
            }
        })
    };
    let edge_route_labels: Vec<Option<TextBlock>> = graph
        .edges
        .iter()
        .map(|e| measure_edge_field(&e.label))
        .collect();
    let edge_start_labels: Vec<Option<TextBlock>> = graph
        .edges
        .iter()
        .map(|e| measure_edge_field(&e.start_label))
        .collect();
    let edge_end_labels: Vec<Option<TextBlock>> = graph
        .edges
        .iter()
        .map(|e| measure_edge_field(&e.end_label))
        .collect();
    MeasuredEdgeLabels {
        route: edge_route_labels,
        start: edge_start_labels,
        end: edge_end_labels,
    }
}

/// Places the nodes with the configured layered engine and returns its ranks
/// and snapshot.
fn run_layered_layout(
    inputs: &LayeredLayoutInputs<'_>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    label_dummy_ids: &mut Vec<Option<String>>,
) -> (ManualLayoutRanks, LayeredLayoutSnapshot) {
    let LayeredLayoutInputs {
        graph,
        theme,
        config,
        layout_node_ids,
        layout_set,
        layout_edges,
        edge_route_labels,
    } = *inputs;
    match config.flowchart.engine {
        FlowchartLayoutEngine::Current => {
            let rank_info = flowchart::manual_layout::assign_positions_manual(
                graph,
                layout_node_ids,
                layout_set,
                nodes,
                config,
                layout_edges,
                theme,
                edge_route_labels,
                label_dummy_ids,
            );
            let snapshot = flowchart::layered_engine::LayeredLayoutSnapshot::from_stage(
                FlowchartLayoutEngine::Current,
                FlowchartLayoutEngine::Current,
                graph.direction,
                nodes,
                layout_edges,
                &rank_info,
            );
            (rank_info, snapshot)
        }
        FlowchartLayoutEngine::Dagre => {
            let rank_info = flowchart::manual_layout::assign_positions_manual(
                graph,
                layout_node_ids,
                layout_set,
                nodes,
                config,
                layout_edges,
                theme,
                edge_route_labels,
                label_dummy_ids,
            );
            let snapshot = flowchart::layered_engine::LayeredLayoutSnapshot::from_stage(
                FlowchartLayoutEngine::Dagre,
                FlowchartLayoutEngine::Dagre,
                graph.direction,
                nodes,
                layout_edges,
                &rank_info,
            );
            (rank_info, snapshot)
        }
        FlowchartLayoutEngine::Auto => run_auto_layered_layout(inputs, nodes, label_dummy_ids),
    }
}

/// The `Auto` engine: runs the current engine on a copy, then the candidate
/// in place, and keeps the candidate only when it is preferred (otherwise the
/// copy's nodes and label dummies replace the candidate's).
fn run_auto_layered_layout(
    inputs: &LayeredLayoutInputs<'_>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    label_dummy_ids: &mut Vec<Option<String>>,
) -> (ManualLayoutRanks, LayeredLayoutSnapshot) {
    let LayeredLayoutInputs {
        graph,
        theme,
        config,
        layout_node_ids,
        layout_set,
        layout_edges,
        edge_route_labels,
    } = *inputs;
    let mut current_nodes = nodes.clone();
    let mut current_label_dummy_ids = vec![None; graph.edges.len()];
    let mut current_config = config.clone();
    current_config.flowchart.engine = FlowchartLayoutEngine::Current;
    let current_rank_info = flowchart::manual_layout::assign_positions_manual(
        graph,
        layout_node_ids,
        layout_set,
        &mut current_nodes,
        &current_config,
        layout_edges,
        theme,
        edge_route_labels,
        &mut current_label_dummy_ids,
    );
    let current_snapshot = flowchart::layered_engine::LayeredLayoutSnapshot::from_stage(
        FlowchartLayoutEngine::Auto,
        FlowchartLayoutEngine::Current,
        graph.direction,
        &current_nodes,
        layout_edges,
        &current_rank_info,
    );

    let candidate_rank_info = flowchart::manual_layout::assign_positions_manual(
        graph,
        layout_node_ids,
        layout_set,
        nodes,
        config,
        layout_edges,
        theme,
        edge_route_labels,
        label_dummy_ids,
    );
    let candidate_snapshot = flowchart::layered_engine::LayeredLayoutSnapshot::from_stage(
        FlowchartLayoutEngine::Auto,
        FlowchartLayoutEngine::Dagre,
        graph.direction,
        nodes,
        layout_edges,
        &candidate_rank_info,
    );
    if flowchart::layered_engine::candidate_preferred(&current_snapshot, &candidate_snapshot) {
        (candidate_rank_info, candidate_snapshot)
    } else {
        *nodes = current_nodes;
        *label_dummy_ids = current_label_dummy_ids;
        (current_rank_info, current_snapshot)
    }
}

/// The node passes between the layered layout and subgraph materialisation:
/// subgraph passes, cleanup, visual objectives, direction overrides, spacing
/// and eviction, then the state-diagram fix-ups. `anchors` is
/// `(anchored_indices, anchor_info)`.
fn apply_flowchart_node_passes(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    theme: &Theme,
    config: &LayoutConfig,
    layout_edges: &[crate::ir::Edge],
    anchors: (&HashSet<usize>, &HashMap<String, SubgraphAnchorInfo>),
    fold_applied: bool,
) {
    let (anchored_indices, anchor_info) = anchors;
    apply_subgraph_node_layout_passes(graph, nodes, config, anchored_indices, anchor_info);

    flowchart::subgraph_spacing::apply_flowchart_node_layout_cleanup(graph, nodes, theme, config);
    flowchart::objectives::apply_visual_objectives(
        graph,
        layout_edges,
        nodes,
        theme,
        config,
        fold_applied,
    );
    apply_subgraph_direction_overrides(graph, nodes, config, anchored_indices);
    // Objective and direction passes can shift whole top-level groups after the
    // initial subgraph cleanup. Re-apply the non-overlap spacing constraints
    // before subgraph boxes are materialized so dense cross-subgraph flowcharts
    // keep sibling regions visually distinct.
    flowchart::subgraph_spacing::enforce_top_level_subgraph_gap(graph, nodes, theme, config);
    flowchart::subgraph_spacing::separate_sibling_subgraphs(graph, nodes, theme, config);
    // Visual-objective and gap passes can pull free nodes back inside
    // subgraph boxes; evict again right before boxes are materialized.
    flowchart::subgraph_spacing::evict_non_member_nodes_from_subgraphs(graph, nodes, theme, config);
    flowchart::subgraph_spacing::debug_assert_flowchart_node_layout_invariants(graph, nodes);

    // For state diagrams, push non-member nodes outside subgraph bounds
    if graph.kind == crate::ir::DiagramKind::State && !graph.subgraphs.is_empty() {
        push_non_members_out_of_subgraphs(graph, nodes, theme, config);
    }

    // State diagrams can leave a terminal/start pseudostate marker sitting on
    // top of a real state when a cyclic predecessor and a tall composite
    // sibling compress its rank. Nudge any visible marker clear of overlaps.
    if graph.kind == crate::ir::DiagramKind::State {
        separate_state_pseudostate_markers(graph, nodes, config);
        // Moving a marker below its state can put it inside a composite it
        // does not belong to (a root end marker under a nested state):
        // push it back out.
        if !graph.subgraphs.is_empty() {
            push_non_members_out_of_subgraphs(graph, nodes, theme, config);
        }
    }
}

pub(super) fn assign_positions(
    node_ids: &[String],
    ranks: &HashMap<String, usize>,
    direction: Direction,
    config: &LayoutConfig,
    nodes: &mut BTreeMap<String, NodeLayout>,
    origin_x: f32,
    origin_y: f32,
) {
    let node_order: HashMap<&str, usize> = node_ids
        .iter()
        .enumerate()
        .map(|(idx, node_id)| (node_id.as_str(), idx))
        .collect();
    let mut max_rank = 0usize;
    for rank in ranks.values() {
        max_rank = max_rank.max(*rank);
    }

    let mut rank_nodes: Vec<Vec<String>> = vec![Vec::new(); max_rank + 1];
    for node_id in node_ids {
        let rank = *ranks.get(node_id).unwrap_or(&0);
        if let Some(bucket) = rank_nodes.get_mut(rank) {
            bucket.push(node_id.clone());
        }
    }
    for bucket in &mut rank_nodes {
        bucket.sort_by_key(|id| node_order.get(id.as_str()).copied().unwrap_or(usize::MAX));
    }

    let mut main_cursor = 0.0;
    for bucket in rank_nodes {
        let mut cross_cursor = 0.0;
        let mut max_main: f32 = 0.0;
        for node_id in bucket {
            if let Some(node) = nodes.get_mut(&node_id) {
                if is_horizontal(direction) {
                    node.x = origin_x + main_cursor;
                    node.y = origin_y + cross_cursor;
                    cross_cursor += node.height + config.node_spacing;
                    max_main = max_main.max(node.width);
                } else {
                    node.x = origin_x + cross_cursor;
                    node.y = origin_y + main_cursor;
                    cross_cursor += node.width + config.node_spacing;
                    max_main = max_main.max(node.height);
                }
            }
        }
        main_cursor += max_main + config.rank_spacing;
    }
}

/// Nudge visible state start/end pseudostate markers clear of any visible node
/// they overlap. Cyclic predecessors next to tall composite states can compress
/// a terminal marker's rank so it lands on top of a real state. This local
/// pass moves only the small marker (never a real state), along the layout's
/// main axis and away from the node it collides with, by the minimum needed.
fn separate_state_pseudostate_markers(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) {
    let is_marker =
        |id: &str| (id.starts_with("__start_") || id.starts_with("__end_")) && id.ends_with("__");

    // Snapshot visible non-marker node rects to test against.
    let obstacles: Vec<(f32, f32, f32, f32)> = nodes
        .values()
        .filter(|n| !n.hidden && !is_marker(&n.id))
        .map(|n| (n.x, n.y, n.width, n.height))
        .collect();
    if obstacles.is_empty() {
        return;
    }

    let horizontal = is_horizontal(graph.direction);
    let gap = (config.node_spacing * 0.4).max(8.0);

    let marker_ids: Vec<String> = nodes.keys().filter(|id| is_marker(id)).cloned().collect();

    for id in marker_ids {
        let Some(node) = nodes.get(&id) else {
            continue;
        };
        if node.hidden {
            continue;
        }
        let (mut mx, mut my, mw, mh) = (node.x, node.y, node.width, node.height);
        // Resolve against each obstacle, moving along the main axis only.
        for &(ox, oy, ow, oh) in &obstacles {
            let overlaps = mx < ox + ow && ox < mx + mw && my < oy + oh && oy < my + mh;
            if !overlaps {
                continue;
            }
            if horizontal {
                // Move right past the obstacle (LR flows left to right).
                let new_x = ox + ow + gap;
                if new_x > mx {
                    mx = new_x;
                }
            } else {
                // Move down past the obstacle (TD flows top to bottom).
                let new_y = oy + oh + gap;
                if new_y > my {
                    my = new_y;
                }
            }
        }
        // A marker must also sit wholly past the states it joins: an end
        // marker after each state that leads to it, a start marker before
        // each state it leads to. A label that pushes a state along the
        // main axis can leave the marker beside the state (audit row 21).
        // When it has to move, it is centred on that state across the axis.
        let is_end = id.starts_with("__end_");
        for edge in &graph.edges {
            let other = if is_end && edge.to == id {
                &edge.from
            } else if !is_end && edge.from == id {
                &edge.to
            } else {
                continue;
            };
            let Some(state) = nodes.get(other).filter(|n| !n.hidden && !is_marker(&n.id)) else {
                continue;
            };
            let (sx, sy, sw, sh) = (state.x, state.y, state.width, state.height);
            if horizontal {
                let misplaced = if is_end {
                    mx < sx + sw + gap
                } else {
                    mx + mw > sx - gap
                };
                if misplaced {
                    mx = if is_end { sx + sw + gap } else { sx - gap - mw };
                    my = sy + sh / 2.0 - mh / 2.0;
                }
            } else {
                let misplaced = if is_end {
                    my < sy + sh + gap
                } else {
                    my + mh > sy - gap
                };
                if misplaced {
                    my = if is_end { sy + sh + gap } else { sy - gap - mh };
                    mx = sx + sw / 2.0 - mw / 2.0;
                }
            }
        }
        if let Some(node) = nodes.get_mut(&id) {
            node.x = mx;
            node.y = my;
        }
    }
}

/// For state diagrams, push nodes that are not members of any subgraph
/// outside the subgraph bounds so they don't visually appear inside composites.
fn push_non_members_out_of_subgraphs(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    theme: &Theme,
    config: &LayoutConfig,
) {
    if graph.subgraphs.is_empty() {
        return;
    }
    // Collect which nodes belong to which subgraphs
    let mut node_subgraphs: HashSet<String> = HashSet::new();
    for sub in &graph.subgraphs {
        for node_id in &sub.nodes {
            node_subgraphs.insert(node_id.clone());
        }
    }

    // Also treat subgraph IDs/labels as "member" since they're anchor nodes
    let mut subgraph_ids: HashSet<String> = HashSet::new();
    for sub in &graph.subgraphs {
        if let Some(ref id) = sub.id {
            subgraph_ids.insert(id.clone());
        }
        if !sub.label.is_empty() {
            subgraph_ids.insert(sub.label.clone());
        }
    }

    let gap = config.node_spacing * 0.5;

    // Compute subgraph bounds from their member nodes
    let mut sub_bounds: Vec<(f32, f32, f32, f32)> = Vec::new();
    for sub in &graph.subgraphs {
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for node_id in &sub.nodes {
            if let Some(node) = nodes.get(node_id) {
                min_x = min_x.min(node.x);
                min_y = min_y.min(node.y);
                max_x = max_x.max(node.x + node.width);
                max_y = max_y.max(node.y + node.height);
            }
        }
        let (pad_x, pad_y, top_pad) = subgraph_padding_from_label(
            graph,
            sub,
            theme,
            &measure_label(&sub.label, theme, config),
        );
        if min_x < f32::MAX {
            sub_bounds.push((min_x - pad_x, min_y - top_pad, max_x + pad_x, max_y + pad_y));
        } else {
            sub_bounds.push((0.0, 0.0, 0.0, 0.0));
        }
    }

    // For each non-member node, check if it overlaps with any subgraph bounds
    let node_ids: Vec<String> = nodes.keys().cloned().collect();
    for node_id in &node_ids {
        if node_subgraphs.contains(node_id) || subgraph_ids.contains(node_id) {
            continue;
        }
        let node = match nodes.get(node_id) {
            Some(n) => n,
            None => continue,
        };
        let nx = node.x;
        let ny = node.y;
        let nw = node.width;
        let nh = node.height;

        for (sx, sy, sx2, sy2) in &sub_bounds {
            // Check if node rectangle overlaps with subgraph rectangle
            if nx + nw > *sx && nx < *sx2 && ny + nh > *sy && ny < *sy2 {
                // Push node below the subgraph
                let new_y = *sy2 + gap;
                if let Some(node_mut) = nodes.get_mut(node_id) {
                    node_mut.y = new_y;
                }
                break;
            }
        }
    }
}

fn requirement_edge_label_text(label: &str, config: &LayoutConfig) -> String {
    let trimmed = label
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if config.requirement.edge_label_brackets {
        format!("<<{}>>", trimmed)
    } else {
        trimmed.to_string()
    }
}
