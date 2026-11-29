use super::anchors::subgraph_anchor_id;
use super::{is_region_subgraph, top_level_subgraph_indices};
use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::layout::routing::is_horizontal;
use crate::layout::types::NodeLayout;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

/// `(group index, min_x, min_y, max_x, max_y)` of one band group; group 0
/// holds the nodes outside every top-level subgraph.
type BandGroupBox = (usize, f32, f32, f32, f32);

pub(super) fn apply_subgraph_bands(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) {
    let (group_nodes, node_group) = assign_subgraph_band_groups(graph, nodes);

    let mut groups = subgraph_band_group_boxes(&group_nodes, nodes);

    let (grid_pack, align_cross) = classify_subgraph_band_links(graph, &node_group, &groups);

    sort_subgraph_band_groups(graph, &mut groups);

    let spacing = config.rank_spacing * 0.8;
    if is_horizontal(graph.direction) {
        if align_cross && !groups.is_empty() {
            align_band_groups_top(&groups, &group_nodes, nodes);
        } else if grid_pack && groups.len() > 1 {
            grid_pack_band_groups_in_rows(&groups, &group_nodes, nodes, spacing);
        } else {
            stack_band_groups_along_x(groups, &group_nodes, nodes, spacing);
        }
    } else if align_cross && !groups.is_empty() {
        align_band_groups_left(&groups, &group_nodes, nodes);
    } else if grid_pack && groups.len() > 1 {
        grid_pack_band_groups_in_columns(&groups, &group_nodes, nodes, spacing);
    } else {
        stack_band_groups_along_y(groups, &group_nodes, nodes, spacing);
    }
}

/// Buckets every node into a band group: group `pos + 1` for the members (and
/// anchor) of the `pos`-th top-level subgraph, group 0 for the rest. Returns
/// `(group_nodes, node_group)`.
fn assign_subgraph_band_groups(
    graph: &Graph,
    nodes: &BTreeMap<String, NodeLayout>,
) -> (Vec<Vec<String>>, HashMap<String, usize>) {
    let mut group_nodes: Vec<Vec<String>> = Vec::new();
    let mut node_group: HashMap<String, usize> = HashMap::new();

    group_nodes.push(Vec::new());

    let top_level = top_level_subgraph_indices(graph);
    for (pos, idx) in top_level.iter().enumerate() {
        let group_idx = pos + 1;
        let sub = &graph.subgraphs[*idx];
        group_nodes.push(Vec::new());
        for node_id in &sub.nodes {
            if nodes.contains_key(node_id) {
                node_group.insert(node_id.clone(), group_idx);
            }
        }
        if let Some(anchor_id) = subgraph_anchor_id(sub, nodes)
            && nodes.contains_key(anchor_id)
        {
            node_group.insert(anchor_id.to_string(), group_idx);
        }
    }

    for node_id in graph.nodes.keys() {
        if !node_group.contains_key(node_id) {
            node_group.insert(node_id.clone(), 0);
        }
    }

    for (node_id, group_idx) in &node_group {
        if let Some(bucket) = group_nodes.get_mut(*group_idx) {
            bucket.push(node_id.clone());
        }
    }
    (group_nodes, node_group)
}

/// The bounding box of every non-empty group that has at least one laid-out node.
fn subgraph_band_group_boxes(
    group_nodes: &[Vec<String>],
    nodes: &BTreeMap<String, NodeLayout>,
) -> Vec<BandGroupBox> {
    let mut groups: Vec<(usize, f32, f32, f32, f32)> = Vec::new();
    for (idx, bucket) in group_nodes.iter().enumerate() {
        if bucket.is_empty() {
            continue;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for node_id in bucket {
            if let Some(node) = nodes.get(node_id) {
                min_x = min_x.min(node.x);
                min_y = min_y.min(node.y);
                max_x = max_x.max(node.x + node.width);
                max_y = max_y.max(node.y + node.height);
            }
        }
        if min_x != f32::MAX {
            groups.push((idx, min_x, min_y, max_x, max_y));
        }
    }
    groups
}

/// Classifies the inter-group edges; returns `(grid_pack, align_cross)`:
/// grid-pack when no edge crosses groups, cross-axis alignment when the
/// groups form a path.
fn classify_subgraph_band_links(
    graph: &Graph,
    node_group: &HashMap<String, usize>,
    groups: &[BandGroupBox],
) -> (bool, bool) {
    let mut inter_group_edges = 0usize;
    let mut group_links: HashSet<(usize, usize)> = HashSet::new();
    let mut group_degree: HashMap<usize, usize> = HashMap::new();
    for edge in &graph.edges {
        let from_group = node_group.get(&edge.from);
        let to_group = node_group.get(&edge.to);
        if let (Some(a), Some(b)) = (from_group, to_group)
            && a != b
        {
            inter_group_edges += 1;
            let (min_g, max_g) = if a < b { (*a, *b) } else { (*b, *a) };
            group_links.insert((min_g, max_g));
            *group_degree.entry(*a).or_insert(0) += 1;
            *group_degree.entry(*b).or_insert(0) += 1;
        }
    }
    let max_degree = group_degree.values().copied().max().unwrap_or(0);
    let path_like = inter_group_edges > 0
        && group_links.len() <= groups.len().saturating_sub(1)
        && max_degree <= 2;
    let grid_pack = inter_group_edges == 0;
    let align_cross = path_like;
    (grid_pack, align_cross)
}

/// Group 0 first, then the groups by their leading edge along the flow axis.
fn sort_subgraph_band_groups(graph: &Graph, groups: &mut [BandGroupBox]) {
    if is_horizontal(graph.direction) {
        groups.sort_by(|a, b| {
            let a_primary = if a.0 == 0 { 0 } else { 1 };
            let b_primary = if b.0 == 0 { 0 } else { 1 };
            a_primary
                .cmp(&b_primary)
                .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal))
        });
    } else {
        groups.sort_by(|a, b| {
            let a_primary = if a.0 == 0 { 0 } else { 1 };
            let b_primary = if b.0 == 0 { 0 } else { 1 };
            a_primary
                .cmp(&b_primary)
                .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(Ordering::Equal))
        });
    }
}

/// Horizontal flow, path-like groups: align every group's top edge.
fn align_band_groups_top(
    groups: &[BandGroupBox],
    group_nodes: &[Vec<String>],
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    let target_y = groups.iter().map(|group| group.2).fold(f32::MAX, f32::min);
    for (group_idx, _min_x, min_y, _max_x, _max_y) in groups {
        let offset_y = target_y - *min_y;
        for node_id in &group_nodes[*group_idx] {
            if let Some(node) = nodes.get_mut(node_id) {
                node.y += offset_y;
            }
        }
    }
}

/// Horizontal flow, unlinked groups: pack the groups row by row into the
/// smallest-area grid.
fn grid_pack_band_groups_in_rows(
    groups: &[BandGroupBox],
    group_nodes: &[Vec<String>],
    nodes: &mut BTreeMap<String, NodeLayout>,
    spacing: f32,
) {
    let mut bounds: HashMap<usize, (f32, f32, f32, f32)> = HashMap::new();
    for (group_idx, min_x, min_y, max_x, max_y) in groups {
        bounds.insert(*group_idx, (*min_x, *min_y, max_x - min_x, max_y - min_y));
    }
    let origin_x = groups.iter().map(|group| group.1).fold(f32::MAX, f32::min);
    let origin_y = groups.iter().map(|group| group.2).fold(f32::MAX, f32::min);

    let best_rows = best_band_group_rows(groups, &bounds, spacing);

    let mut cursor_y = origin_y;
    for row in best_rows {
        let mut row_height = 0.0f32;
        let mut cursor_x = origin_x;
        for group_idx in row {
            let Some((min_x, min_y, width, height)) = bounds.get(&group_idx) else {
                continue;
            };
            let offset_x = cursor_x - min_x;
            let offset_y = cursor_y - min_y;
            for node_id in &group_nodes[group_idx] {
                if let Some(node) = nodes.get_mut(node_id) {
                    node.x += offset_x;
                    node.y += offset_y;
                }
            }
            cursor_x += width + spacing;
            row_height = row_height.max(*height);
        }
        cursor_y += row_height + spacing;
    }
}

/// Tries every column count and returns the row split (group indices per row)
/// with the smallest bounding area; the first one wins ties.
fn best_band_group_rows(
    groups: &[BandGroupBox],
    bounds: &HashMap<usize, (f32, f32, f32, f32)>,
    spacing: f32,
) -> Vec<Vec<usize>> {
    let mut best_area = f32::MAX;
    let mut best_rows: Vec<Vec<usize>> = Vec::new();
    for cols in 1..=groups.len() {
        let mut rows: Vec<Vec<usize>> = Vec::new();
        let mut idx = 0usize;
        while idx < groups.len() {
            let mut row = Vec::new();
            for _ in 0..cols {
                if idx >= groups.len() {
                    break;
                }
                row.push(groups[idx].0);
                idx += 1;
            }
            rows.push(row);
        }
        let mut max_row_width = 0.0f32;
        let mut total_height = 0.0f32;
        for row in &rows {
            let mut row_width = 0.0f32;
            let mut row_height = 0.0f32;
            for (pos, group_idx) in row.iter().enumerate() {
                if let Some((_, _, width, height)) = bounds.get(group_idx) {
                    row_width += *width;
                    if pos + 1 < row.len() {
                        row_width += spacing;
                    }
                    row_height = row_height.max(*height);
                }
            }
            max_row_width = max_row_width.max(row_width);
            total_height += row_height;
        }
        if !rows.is_empty() {
            total_height += spacing * (rows.len().saturating_sub(1) as f32);
        }
        let area = max_row_width * total_height;
        if area < best_area {
            best_area = area;
            best_rows = rows;
        }
    }
    best_rows
}

/// Horizontal flow, linked non-path groups: stack the groups after group 0
/// left to right.
fn stack_band_groups_along_x(
    groups: Vec<BandGroupBox>,
    group_nodes: &[Vec<String>],
    nodes: &mut BTreeMap<String, NodeLayout>,
    spacing: f32,
) {
    let mut cursor = groups
        .iter()
        .find(|group| group.0 == 0)
        .map(|group| group.3)
        .unwrap_or(0.0)
        + spacing;
    for (group_idx, min_x, _min_y, max_x, _max_y) in groups {
        if group_idx == 0 {
            continue;
        }
        let width = max_x - min_x;
        let offset = cursor - min_x;
        for node_id in &group_nodes[group_idx] {
            if let Some(node) = nodes.get_mut(node_id) {
                node.x += offset;
            }
        }
        cursor += width + spacing;
    }
}

/// Vertical flow, path-like groups: align every group's left edge.
fn align_band_groups_left(
    groups: &[BandGroupBox],
    group_nodes: &[Vec<String>],
    nodes: &mut BTreeMap<String, NodeLayout>,
) {
    let target_x = groups.iter().map(|group| group.1).fold(f32::MAX, f32::min);
    for (group_idx, min_x, _min_y, _max_x, _max_y) in groups {
        let offset_x = target_x - *min_x;
        for node_id in &group_nodes[*group_idx] {
            if let Some(node) = nodes.get_mut(node_id) {
                node.x += offset_x;
            }
        }
    }
}

/// Vertical flow, unlinked groups: pack the groups column by column into the
/// smallest-area grid.
fn grid_pack_band_groups_in_columns(
    groups: &[BandGroupBox],
    group_nodes: &[Vec<String>],
    nodes: &mut BTreeMap<String, NodeLayout>,
    spacing: f32,
) {
    let mut bounds: HashMap<usize, (f32, f32, f32, f32)> = HashMap::new();
    for (group_idx, min_x, min_y, max_x, max_y) in groups {
        bounds.insert(*group_idx, (*min_x, *min_y, max_x - min_x, max_y - min_y));
    }
    let origin_x = groups.iter().map(|group| group.1).fold(f32::MAX, f32::min);
    let origin_y = groups.iter().map(|group| group.2).fold(f32::MAX, f32::min);

    let best_rows = best_band_group_columns(groups, &bounds, spacing);

    let mut cursor_x = origin_x;
    for col in best_rows {
        let mut col_width = 0.0f32;
        let mut cursor_y = origin_y;
        for group_idx in col {
            let Some((min_x, min_y, width, height)) = bounds.get(&group_idx) else {
                continue;
            };
            let offset_x = cursor_x - min_x;
            let offset_y = cursor_y - min_y;
            for node_id in &group_nodes[group_idx] {
                if let Some(node) = nodes.get_mut(node_id) {
                    node.x += offset_x;
                    node.y += offset_y;
                }
            }
            cursor_y += height + spacing;
            col_width = col_width.max(*width);
        }
        cursor_x += col_width + spacing;
    }
}

/// Tries every row count and returns the column split (group indices per
/// column) with the smallest bounding area; the first one wins ties.
fn best_band_group_columns(
    groups: &[BandGroupBox],
    bounds: &HashMap<usize, (f32, f32, f32, f32)>,
    spacing: f32,
) -> Vec<Vec<usize>> {
    let mut best_rows = Vec::new();
    let mut best_area = f32::MAX;
    for rows in 1..=groups.len() {
        let cols = groups.len().div_ceil(rows);
        let mut grid: Vec<Vec<usize>> = Vec::new();
        let mut idx = 0usize;
        for _ in 0..rows {
            let mut col = Vec::new();
            for _ in 0..cols {
                if idx >= groups.len() {
                    break;
                }
                col.push(groups[idx].0);
                idx += 1;
            }
            grid.push(col);
        }
        let mut max_col_height = 0.0f32;
        let mut total_width = 0.0f32;
        for col in &grid {
            let mut col_height = 0.0f32;
            let mut col_width = 0.0f32;
            for (pos, group_idx) in col.iter().enumerate() {
                if let Some((_, _, width, height)) = bounds.get(group_idx) {
                    col_height += *height;
                    if pos + 1 < col.len() {
                        col_height += spacing;
                    }
                    col_width = col_width.max(*width);
                }
            }
            max_col_height = max_col_height.max(col_height);
            total_width += col_width;
        }
        if !grid.is_empty() {
            total_width += spacing * (grid.len().saturating_sub(1) as f32);
        }
        let area = total_width * max_col_height;
        if area < best_area {
            best_area = area;
            best_rows = grid;
        }
    }
    best_rows
}

/// Vertical flow, linked non-path groups: stack the groups after group 0
/// top to bottom.
fn stack_band_groups_along_y(
    groups: Vec<BandGroupBox>,
    group_nodes: &[Vec<String>],
    nodes: &mut BTreeMap<String, NodeLayout>,
    spacing: f32,
) {
    let mut cursor = groups
        .iter()
        .find(|group| group.0 == 0)
        .map(|group| group.4)
        .unwrap_or(0.0)
        + spacing;
    for (group_idx, _min_x, min_y, _max_x, max_y) in groups {
        if group_idx == 0 {
            continue;
        }
        let height = max_y - min_y;
        let offset = cursor - min_y;
        for node_id in &group_nodes[group_idx] {
            if let Some(node) = nodes.get_mut(node_id) {
                node.y += offset;
            }
        }
        cursor += height + spacing;
    }
}

pub(super) fn apply_orthogonal_region_bands(
    graph: &Graph,
    nodes: &mut BTreeMap<String, NodeLayout>,
    config: &LayoutConfig,
) {
    let mut region_indices = Vec::new();
    for (idx, sub) in graph.subgraphs.iter().enumerate() {
        if is_region_subgraph(sub) {
            region_indices.push(idx);
        }
    }
    if region_indices.is_empty() {
        return;
    }

    let sets: Vec<HashSet<String>> = graph
        .subgraphs
        .iter()
        .map(|sub| sub.nodes.iter().cloned().collect())
        .collect();

    let mut parent_map: HashMap<usize, Vec<usize>> = HashMap::new();
    for region_idx in region_indices {
        let region_set = &sets[region_idx];
        let mut parent: Option<usize> = None;
        for (idx, set) in sets.iter().enumerate() {
            if idx == region_idx || set.len() <= region_set.len() || !region_set.is_subset(set) {
                continue;
            }
            if is_region_subgraph(&graph.subgraphs[idx]) {
                continue;
            }
            match parent {
                None => parent = Some(idx),
                Some(current) => {
                    if set.len() < sets[current].len() {
                        parent = Some(idx);
                    }
                }
            }
        }
        if let Some(parent_idx) = parent {
            parent_map.entry(parent_idx).or_default().push(region_idx);
        }
    }

    let spacing = config.rank_spacing * 0.6;
    let stack_along_x = is_horizontal(graph.direction);

    for region_list in parent_map.values() {
        let mut region_boxes: Vec<(usize, f32, f32, f32, f32)> = Vec::new();
        for &region_idx in region_list {
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;
            for node_id in &graph.subgraphs[region_idx].nodes {
                if let Some(node) = nodes.get(node_id) {
                    min_x = min_x.min(node.x);
                    min_y = min_y.min(node.y);
                    max_x = max_x.max(node.x + node.width);
                    max_y = max_y.max(node.y + node.height);
                }
            }
            if min_x != f32::MAX {
                region_boxes.push((region_idx, min_x, min_y, max_x, max_y));
            }
        }
        if region_boxes.len() <= 1 {
            continue;
        }

        if stack_along_x {
            region_boxes.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal));
            let mut cursor = region_boxes.first().map(|entry| entry.1).unwrap_or(0.0);
            for (region_idx, min_x, _min_y, max_x, _max_y) in region_boxes {
                let offset = cursor - min_x;
                for node_id in &graph.subgraphs[region_idx].nodes {
                    if let Some(node) = nodes.get_mut(node_id) {
                        node.x += offset;
                    }
                }
                cursor += (max_x - min_x) + spacing;
            }
        } else {
            region_boxes.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(Ordering::Equal));
            let mut cursor = region_boxes.first().map(|entry| entry.2).unwrap_or(0.0);
            for (region_idx, _min_x, min_y, _max_x, max_y) in region_boxes {
                let offset = cursor - min_y;
                for node_id in &graph.subgraphs[region_idx].nodes {
                    if let Some(node) = nodes.get_mut(node_id) {
                        node.y += offset;
                    }
                }
                cursor += (max_y - min_y) + spacing;
            }
        }
    }
}
