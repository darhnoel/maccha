use super::*;

mod tidy;

use tidy::{MindmapSide, place_radial_layout, place_tidy_tree, tidy_tree_edge_points};

#[derive(Clone)]
struct MindmapPalette {
    section_fills: Vec<String>,
    section_labels: Vec<String>,
    section_lines: Vec<String>,
    root_fill: String,
    root_text: String,
}

#[derive(Clone)]
struct MindmapNodeInfo {
    level: usize,
    section: Option<usize>,
    children: Vec<String>,
}

fn sanitize_mindmap_children(
    root_id: Option<&str>,
    info_map: &mut HashMap<String, MindmapNodeInfo>,
) {
    let valid_ids: HashSet<String> = info_map.keys().cloned().collect();
    for info in info_map.values_mut() {
        info.children.retain(|child| valid_ids.contains(child));
    }

    if let Some(root_id) = root_id {
        let mut visiting = HashSet::new();
        let mut visited = HashSet::new();
        prune_mindmap_cycles(root_id, info_map, &mut visiting, &mut visited);
    }
}

fn prune_mindmap_cycles(
    node_id: &str,
    info_map: &mut HashMap<String, MindmapNodeInfo>,
    visiting: &mut HashSet<String>,
    visited: &mut HashSet<String>,
) {
    if visited.contains(node_id) || !visiting.insert(node_id.to_string()) {
        return;
    }

    let children = info_map
        .get(node_id)
        .map(|info| info.children.clone())
        .unwrap_or_default();
    let mut retained = Vec::with_capacity(children.len());
    for child in children {
        if visiting.contains(&child) {
            continue;
        }
        prune_mindmap_cycles(&child, info_map, visiting, visited);
        retained.push(child);
    }
    if let Some(info) = info_map.get_mut(node_id) {
        info.children = retained;
    }

    visiting.remove(node_id);
    visited.insert(node_id.to_string());
}

fn mindmap_palette(theme: &Theme, config: &LayoutConfig) -> MindmapPalette {
    let mindmap = &config.mindmap;
    let section_fills = if mindmap.section_colors.is_empty() {
        vec!["#ECECFF".to_string()]
    } else {
        mindmap.section_colors.clone()
    };
    let section_labels = if mindmap.section_label_colors.is_empty() {
        vec![theme.primary_text_color.clone()]
    } else {
        mindmap.section_label_colors.clone()
    };
    let section_lines = if mindmap.section_line_colors.is_empty() {
        vec![theme.primary_border_color.clone()]
    } else {
        mindmap.section_line_colors.clone()
    };
    let root_fill = mindmap
        .root_fill
        .clone()
        .unwrap_or_else(|| theme.git_colors[0].clone());
    let root_text = mindmap
        .root_text
        .clone()
        .unwrap_or_else(|| theme.git_branch_label_colors[0].clone());
    MindmapPalette {
        section_fills,
        section_labels,
        section_lines,
        root_fill,
        root_text,
    }
}

fn pick_palette_color(values: &[String], idx: usize) -> String {
    if values.is_empty() {
        return String::new();
    }
    let index = idx % values.len();
    values[index].clone()
}

fn mindmap_node_size(
    shape: crate::ir::NodeShape,
    label: &TextBlock,
    config: &LayoutConfig,
) -> (f32, f32) {
    let mindmap = &config.mindmap;
    match shape {
        crate::ir::NodeShape::MindmapDefault => (
            label.width + mindmap.padding * 4.0,
            label.height + mindmap.padding,
        ),
        crate::ir::NodeShape::Rectangle => {
            let pad = mindmap.rect_padding;
            (label.width + pad * 2.0, label.height + pad * 2.0)
        }
        crate::ir::NodeShape::RoundRect => {
            let pad = mindmap.rounded_padding;
            (label.width + pad * 2.0, label.height + pad * 2.0)
        }
        crate::ir::NodeShape::Circle | crate::ir::NodeShape::DoubleCircle => {
            let pad = mindmap.circle_padding;
            let size = label.width.max(label.height) + pad * 2.0;
            (size, size)
        }
        crate::ir::NodeShape::Hexagon => {
            let pad_x = mindmap.rect_padding * mindmap.hexagon_padding_multiplier;
            let pad_y = mindmap.rect_padding;
            (label.width + pad_x * 2.0, label.height + pad_y * 2.0)
        }
        _ => {
            let pad = mindmap.rect_padding;
            (label.width + pad * 2.0, label.height + pad * 2.0)
        }
    }
}

fn mindmap_subtree_height(
    node_id: &str,
    info: &HashMap<String, MindmapNodeInfo>,
    nodes: &BTreeMap<String, NodeLayout>,
    memo: &mut HashMap<String, f32>,
    spacing: f32,
) -> f32 {
    if let Some(value) = memo.get(node_id) {
        return *value;
    }
    let Some(node) = nodes.get(node_id) else {
        return 0.0;
    };
    let mut height = node.height;
    if let Some(node_info) = info.get(node_id)
        && !node_info.children.is_empty()
    {
        let mut total = 0.0;
        for child in &node_info.children {
            total += mindmap_subtree_height(child, info, nodes, memo, spacing);
        }
        if node_info.children.len() > 1 {
            total += spacing * (node_info.children.len() as f32 - 1.0);
        }
        height = height.max(total);
    }
    memo.insert(node_id.to_string(), height);
    height
}

fn assign_mindmap_positions(
    node_id: &str,
    direction: f32,
    center_x: f32,
    center_y: f32,
    info: &HashMap<String, MindmapNodeInfo>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    subtree_heights: &HashMap<String, f32>,
    horizontal_gap: f32,
    vertical_gap: f32,
) {
    let parent_width = if let Some(node) = nodes.get_mut(node_id) {
        node.x = center_x - node.width / 2.0;
        node.y = center_y - node.height / 2.0;
        node.width
    } else {
        return;
    };
    let Some(node_info) = info.get(node_id) else {
        return;
    };
    if node_info.children.is_empty() {
        return;
    }
    let mut total = 0.0;
    for child in &node_info.children {
        total += subtree_heights.get(child).copied().unwrap_or(0.0);
    }
    if node_info.children.len() > 1 {
        total += vertical_gap * (node_info.children.len() as f32 - 1.0);
    }
    let mut cursor = center_y - total / 2.0;
    for child_id in &node_info.children {
        let child_height = subtree_heights.get(child_id).copied().unwrap_or(0.0);
        let child_width = nodes.get(child_id).map(|node| node.width).unwrap_or(0.0);
        let child_center_y = cursor + child_height / 2.0;
        let child_center_x =
            center_x + direction * (parent_width / 2.0 + child_width / 2.0 + horizontal_gap);
        assign_mindmap_positions(
            child_id,
            direction,
            child_center_x,
            child_center_y,
            info,
            nodes,
            subtree_heights,
            horizontal_gap,
            vertical_gap,
        );
        cursor += child_height + vertical_gap;
    }
}

fn place_mindmap_children(
    children: &[String],
    direction: f32,
    parent_center: (f32, f32),
    parent_width: f32,
    info: &HashMap<String, MindmapNodeInfo>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    subtree_heights: &HashMap<String, f32>,
    horizontal_gap: f32,
    vertical_gap: f32,
) {
    if children.is_empty() {
        return;
    }
    let mut total = 0.0;
    for child in children {
        total += subtree_heights.get(child).copied().unwrap_or(0.0);
    }
    if children.len() > 1 {
        total += vertical_gap * (children.len() as f32 - 1.0);
    }
    let mut cursor = parent_center.1 - total / 2.0;
    for child_id in children {
        let child_height = subtree_heights.get(child_id).copied().unwrap_or(0.0);
        let child_width = nodes.get(child_id).map(|node| node.width).unwrap_or(0.0);
        let child_center_y = cursor + child_height / 2.0;
        let child_center_x =
            parent_center.0 + direction * (parent_width / 2.0 + child_width / 2.0 + horizontal_gap);
        assign_mindmap_positions(
            child_id,
            direction,
            child_center_x,
            child_center_y,
            info,
            nodes,
            subtree_heights,
            horizontal_gap,
            vertical_gap,
        );
        cursor += child_height + vertical_gap;
    }
}

pub(super) fn compute_mindmap_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> Layout {
    let palette = mindmap_palette(theme, config);
    let (mut nodes, mut info_map) = build_mindmap_nodes(graph, theme, config, &palette);

    let root_id = graph
        .mindmap
        .root_id
        .clone()
        .or_else(|| graph.mindmap.nodes.first().map(|node| node.id.clone()));
    sanitize_mindmap_children(root_id.as_deref(), &mut info_map);

    let (horizontal_gap, vertical_gap) = mindmap_gaps(graph, theme, config);

    let algorithm = config.mindmap.layout_algorithm.to_ascii_lowercase();
    let mut side_map: HashMap<String, MindmapSide> = HashMap::new();
    let mut curve_edges = false;
    if let Some(root_id) = root_id.as_ref() {
        (side_map, curve_edges) = place_mindmap_tree(
            root_id,
            &algorithm,
            &info_map,
            &mut nodes,
            horizontal_gap,
            vertical_gap,
        );
    }

    let mut edges = build_mindmap_edges(
        graph,
        config,
        &palette,
        &nodes,
        &info_map,
        &side_map,
        curve_edges,
    );

    let (width, height) = fit_mindmap_bounds(&mut nodes, &mut edges, config);

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes,
        edges,
        subgraphs: Vec::new(),
        width,
        height,
        diagram: DiagramData::Graph {
            state_notes: Vec::new(),
        },
    }
}

/// Measure every mindmap node, give it its root / section palette style, and
/// record its tree info.
fn build_mindmap_nodes(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
    palette: &MindmapPalette,
) -> (
    BTreeMap<String, NodeLayout>,
    HashMap<String, MindmapNodeInfo>,
) {
    let mut nodes: BTreeMap<String, NodeLayout> = BTreeMap::new();
    let mut info_map: HashMap<String, MindmapNodeInfo> = HashMap::new();

    for node in &graph.mindmap.nodes {
        let label_text = graph
            .nodes
            .get(&node.id)
            .map(|n| n.label.clone())
            .unwrap_or_else(|| node.label.clone());
        let mut label = measure_label(&label_text, theme, config);
        label.width *= config.mindmap.text_width_scale;
        if config.mindmap.use_max_width {
            label.width = label.width.min(config.mindmap.max_node_width);
        }
        let shape = graph
            .nodes
            .get(&node.id)
            .map(|n| n.shape)
            .unwrap_or(crate::ir::NodeShape::MindmapDefault);
        let (width, height) = mindmap_node_size(shape, &label, config);
        let style = mindmap_node_style(node, graph, palette);

        nodes.insert(
            node.id.clone(),
            NodeLayout {
                id: node.id.clone(),
                x: 0.0,
                y: 0.0,
                width,
                height,
                label,
                shape,
                style,
                link: graph.node_links.get(&node.id).cloned(),
                anchor_subgraph: None,
                hidden: false,
                icon: None,
            },
        );

        info_map.insert(
            node.id.clone(),
            MindmapNodeInfo {
                level: node.level,
                section: node.section,
                children: node.children.clone(),
            },
        );
    }
    (nodes, info_map)
}

/// A node's resolved style, with the root / section palette colours and a
/// stroke-less default filled in where the diagram set none.
fn mindmap_node_style(
    node: &crate::ir::MindmapNode,
    graph: &Graph,
    palette: &MindmapPalette,
) -> crate::ir::NodeStyle {
    let mut style = resolve_node_style(node.id.as_str(), graph);
    let is_root = node.level == 0;
    if is_root {
        if style.fill.is_none() {
            style.fill = Some(palette.root_fill.clone());
        }
        if style.text_color.is_none() {
            style.text_color = Some(palette.root_text.clone());
        }
    } else if let Some(section) = node.section {
        let index = section + 1;
        if style.fill.is_none() {
            style.fill = Some(pick_palette_color(&palette.section_fills, index));
        }
        if style.text_color.is_none() {
            style.text_color = Some(pick_palette_color(&palette.section_labels, index));
        }
        if style.line_color.is_none() {
            style.line_color = Some(pick_palette_color(&palette.section_lines, index));
        }
    }
    if style.stroke.is_none() {
        style.stroke = Some("none".to_string());
    }
    if style.stroke_width.is_none() {
        style.stroke_width = Some(0.0);
    }
    style
}

/// The radial layout's (horizontal, vertical) gaps, tightened for dense maps.
fn mindmap_gaps(graph: &Graph, theme: &Theme, config: &LayoutConfig) -> (f32, f32) {
    let mut horizontal_gap = config.mindmap.rank_spacing * config.mindmap.rank_spacing_multiplier;
    let mut vertical_gap = config.mindmap.node_spacing * config.mindmap.node_spacing_multiplier;
    let node_count = graph.mindmap.nodes.len();
    let density_scale = if node_count >= 10 {
        0.7
    } else if node_count >= 6 {
        0.8
    } else {
        1.0
    };
    horizontal_gap = (horizontal_gap * density_scale).max(theme.font_size * 1.1);
    vertical_gap = (vertical_gap * density_scale).max(theme.font_size * 0.9);
    (horizontal_gap, vertical_gap)
}

/// Place the tree below `root_id` with the configured algorithm. Returns the
/// side map and whether edges are drawn as tidy-tree curves.
fn place_mindmap_tree(
    root_id: &str,
    algorithm: &str,
    info_map: &HashMap<String, MindmapNodeInfo>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    horizontal_gap: f32,
    vertical_gap: f32,
) -> (HashMap<String, MindmapSide>, bool) {
    let mut curve_edges = false;
    // Match Mermaid JS's tidy-tree spacing exactly: BoundingBox(20, 40)
    // for sibling/depth gaps and a +30 root padding via `treeSpacing`.
    // The tidy algorithm packs efficiently on its own, so we ignore the
    // density scaling that the radial layout uses.
    let tidy_h_gap = 40.0_f32;
    let tidy_v_gap = 20.0_f32;
    let side_map = match algorithm {
        "tidy-tree" | "tidy_tree" | "tidytree" => {
            curve_edges = true;
            place_tidy_tree(root_id, info_map, nodes, tidy_h_gap, tidy_v_gap, false)
        }
        "lr-tree" | "lr_tree" | "lrtree" => {
            curve_edges = true;
            place_tidy_tree(root_id, info_map, nodes, tidy_h_gap, tidy_v_gap, true)
        }
        _ => place_radial_layout(root_id, info_map, nodes, horizontal_gap, vertical_gap),
    };
    (side_map, curve_edges)
}

/// One undirected edge layout per graph edge whose two ends were laid out.
fn build_mindmap_edges(
    graph: &Graph,
    config: &LayoutConfig,
    palette: &MindmapPalette,
    nodes: &BTreeMap<String, NodeLayout>,
    info_map: &HashMap<String, MindmapNodeInfo>,
    side_map: &HashMap<String, MindmapSide>,
    curve_edges: bool,
) -> Vec<EdgeLayout> {
    let mut edges = Vec::new();
    for edge in &graph.edges {
        let Some(from_layout) = nodes.get(&edge.from) else {
            continue;
        };
        let Some(to_layout) = nodes.get(&edge.to) else {
            continue;
        };
        let from_center = (
            from_layout.x + from_layout.width / 2.0,
            from_layout.y + from_layout.height / 2.0,
        );
        let to_center = (
            to_layout.x + to_layout.width / 2.0,
            to_layout.y + to_layout.height / 2.0,
        );
        let mut override_style = crate::ir::EdgeStyleOverride::default();
        if let Some(edge_color) = &config.mindmap.edge_color {
            // Config override (mindmap.edgeColor): force one stroke color for
            // every mindmap edge, independent of the node/section palette.
            override_style.stroke = Some(edge_color.clone());
        } else if let Some(child_info) = info_map.get(&edge.to)
            && let Some(section) = child_info.section
        {
            let index = section + 1;
            override_style.stroke = Some(pick_palette_color(&palette.section_fills, index));
        }
        let parent_level = info_map.get(&edge.from).map(|info| info.level).unwrap_or(0);
        let edge_depth = parent_level + 1;
        override_style.stroke_width = Some(
            config.mindmap.edge_depth_base_width
                + config.mindmap.edge_depth_step * (edge_depth as f32 + 1.0),
        );
        let points = if curve_edges {
            tidy_tree_edge_points(from_layout, to_layout, side_map, &edge.from, &edge.to)
        } else {
            vec![from_center, to_center]
        };
        edges.push(EdgeLayout {
            from: edge.from.clone(),
            to: edge.to.clone(),
            label: None,
            start_label: None,
            end_label: None,
            label_anchor: None,
            start_label_anchor: None,
            end_label_anchor: None,
            points,
            directed: false,
            arrow_start: false,
            arrow_end: false,
            arrow_start_kind: None,
            arrow_end_kind: None,
            start_decoration: None,
            end_decoration: None,
            style: crate::ir::EdgeStyle::Solid,
            override_style,
        });
    }
    edges
}

/// Shift the nodes and edges so the drawing starts at the padding, and return
/// the padded canvas (width, height).
fn fit_mindmap_bounds(
    nodes: &mut BTreeMap<String, NodeLayout>,
    edges: &mut [EdgeLayout],
    config: &LayoutConfig,
) -> (f32, f32) {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for node in nodes.values() {
        min_x = min_x.min(node.x);
        min_y = min_y.min(node.y);
        max_x = max_x.max(node.x + node.width);
        max_y = max_y.max(node.y + node.height);
    }
    for edge in edges.iter() {
        for point in &edge.points {
            min_x = min_x.min(point.0);
            min_y = min_y.min(point.1);
            max_x = max_x.max(point.0);
            max_y = max_y.max(point.1);
        }
    }
    if min_x == f32::MAX || min_y == f32::MAX {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 1.0;
        max_y = 1.0;
    }
    let pad = config.mindmap.padding.max(8.0);
    let shift_x = pad - min_x;
    let shift_y = pad - min_y;
    if shift_x.abs() > 1e-3 || shift_y.abs() > 1e-3 {
        for node in nodes.values_mut() {
            node.x += shift_x;
            node.y += shift_y;
        }
        for edge in edges.iter_mut() {
            for point in &mut edge.points {
                point.0 += shift_x;
                point.1 += shift_y;
            }
        }
        min_x += shift_x;
        min_y += shift_y;
        max_x += shift_x;
        max_y += shift_y;
    }
    let width = (max_x - min_x + pad * 2.0).max(1.0);
    let height = (max_y - min_y + pad * 2.0).max(1.0);
    (width, height)
}
