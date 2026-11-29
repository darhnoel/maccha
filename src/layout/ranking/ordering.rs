use std::collections::HashMap;

pub(in crate::layout) fn order_rank_nodes(
    rank_nodes: &mut [Vec<String>],
    edges: &[crate::ir::Edge],
    node_order: &HashMap<String, usize>,
    passes: usize,
) {
    if rank_nodes.len() <= 1 {
        return;
    }
    let mut incoming: HashMap<String, Vec<String>> = HashMap::new();
    let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();

    for edge in edges {
        outgoing
            .entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
        incoming
            .entry(edge.to.clone())
            .or_default()
            .push(edge.from.clone());
    }

    let mut positions: HashMap<String, usize> = HashMap::new();
    let update_positions = |rank_nodes: &mut [Vec<String>],
                            positions: &mut HashMap<String, usize>| {
        positions.clear();
        for bucket in rank_nodes.iter() {
            for (idx, node_id) in bucket.iter().enumerate() {
                positions.insert(node_id.clone(), idx);
            }
        }
    };

    update_positions(rank_nodes, &mut positions);

    let sort_bucket = |bucket: &mut Vec<String>,
                       neighbors: &HashMap<String, Vec<String>>,
                       positions: &HashMap<String, usize>| {
        let current_positions: HashMap<String, usize> = bucket
            .iter()
            .enumerate()
            .map(|(idx, id)| (id.clone(), idx))
            .collect();
        bucket.sort_by(|a, b| {
            let a_score = median_position(a, neighbors, positions, &current_positions);
            let b_score = median_position(b, neighbors, positions, &current_positions);
            match a_score.partial_cmp(&b_score) {
                Some(std::cmp::Ordering::Equal) | None => {
                    let a_pos = current_positions.get(a).copied().unwrap_or(0);
                    let b_pos = current_positions.get(b).copied().unwrap_or(0);
                    match a_pos.cmp(&b_pos) {
                        std::cmp::Ordering::Equal => node_order
                            .get(a)
                            .copied()
                            .unwrap_or(usize::MAX)
                            .cmp(&node_order.get(b).copied().unwrap_or(usize::MAX)),
                        other => other,
                    }
                }
                Some(ordering) => ordering,
            }
        });
    };

    let passes = passes.max(1);
    for _ in 0..passes {
        for rank in 1..rank_nodes.len() {
            if rank_nodes[rank].len() <= 1 {
                continue;
            }
            sort_bucket(&mut rank_nodes[rank], &incoming, &positions);
            transpose_bucket(&mut rank_nodes[rank], &incoming, &positions, node_order);
            update_positions(rank_nodes, &mut positions);
        }
        for rank in (0..rank_nodes.len().saturating_sub(1)).rev() {
            if rank_nodes[rank].len() <= 1 {
                continue;
            }
            sort_bucket(&mut rank_nodes[rank], &outgoing, &positions);
            transpose_bucket(&mut rank_nodes[rank], &outgoing, &positions, node_order);
            update_positions(rank_nodes, &mut positions);
        }
    }
}

/// Alternating median sweeps with Dagre-style bias changes and explicit
/// retention of the best crossing count seen during the search.
pub(in crate::layout) fn order_rank_nodes_dagre_style(
    rank_nodes: &mut [Vec<String>],
    edges: &[crate::ir::Edge],
    node_order: &HashMap<String, usize>,
    passes: usize,
) {
    if rank_nodes.len() <= 1 {
        return;
    }
    let mut incoming: HashMap<String, Vec<String>> = HashMap::new();
    let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();
    for edge in edges {
        outgoing
            .entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
        incoming
            .entry(edge.to.clone())
            .or_default()
            .push(edge.from.clone());
    }

    let mut work = rank_nodes.to_vec();
    let mut best = work.clone();
    let mut best_crossings = adjacent_rank_crossing_count(&best, edges);
    let mut positions = HashMap::new();
    let update_positions = |layers: &[Vec<String>], positions: &mut HashMap<String, usize>| {
        positions.clear();
        for bucket in layers {
            for (index, id) in bucket.iter().enumerate() {
                positions.insert(id.clone(), index);
            }
        }
    };
    update_positions(&work, &mut positions);

    let sweep_count = passes.max(4) * 2;
    let mut since_improvement = 0usize;
    for sweep in 0..sweep_count {
        let downward = sweep % 2 == 0;
        let bias_right = sweep % 4 >= 2;
        let neighbors = if downward { &incoming } else { &outgoing };
        let ranks: Vec<usize> = if downward {
            (1..work.len()).collect()
        } else {
            (0..work.len().saturating_sub(1)).rev().collect()
        };
        for rank in ranks {
            if work[rank].len() <= 1 {
                continue;
            }
            let current_positions = work[rank]
                .iter()
                .enumerate()
                .map(|(index, id)| (id.clone(), index))
                .collect::<HashMap<_, _>>();
            work[rank].sort_by(|a, b| {
                let a_score = median_position(a, neighbors, &positions, &current_positions);
                let b_score = median_position(b, neighbors, &positions, &current_positions);
                match a_score.partial_cmp(&b_score) {
                    Some(std::cmp::Ordering::Equal) | None => {
                        let a_pos = current_positions.get(a).copied().unwrap_or(0);
                        let b_pos = current_positions.get(b).copied().unwrap_or(0);
                        let biased = if bias_right {
                            b_pos.cmp(&a_pos)
                        } else {
                            a_pos.cmp(&b_pos)
                        };
                        biased.then_with(|| {
                            node_order
                                .get(a)
                                .copied()
                                .unwrap_or(usize::MAX)
                                .cmp(&node_order.get(b).copied().unwrap_or(usize::MAX))
                        })
                    }
                    Some(ordering) => ordering,
                }
            });
            transpose_bucket(&mut work[rank], neighbors, &positions, node_order);
            update_positions(&work, &mut positions);
        }

        let crossings = adjacent_rank_crossing_count(&work, edges);
        if crossings < best_crossings {
            best_crossings = crossings;
            best.clone_from(&work);
            since_improvement = 0;
        } else {
            since_improvement += 1;
            if crossings == best_crossings && work < best {
                best.clone_from(&work);
            }
        }
        if since_improvement >= 4 {
            break;
        }
    }
    rank_nodes.clone_from_slice(&best);
}

pub(super) fn adjacent_rank_crossing_count(
    rank_nodes: &[Vec<String>],
    edges: &[crate::ir::Edge],
) -> usize {
    let mut positions: HashMap<&str, (usize, usize)> = HashMap::new();
    for (rank, bucket) in rank_nodes.iter().enumerate() {
        for (order, id) in bucket.iter().enumerate() {
            positions.insert(id.as_str(), (rank, order));
        }
    }
    let mut by_gap: HashMap<usize, Vec<(&str, &str, usize, usize)>> = HashMap::new();
    for edge in edges {
        let Some(&(from_rank, from_order)) = positions.get(edge.from.as_str()) else {
            continue;
        };
        let Some(&(to_rank, to_order)) = positions.get(edge.to.as_str()) else {
            continue;
        };
        if to_rank != from_rank + 1 {
            continue;
        }
        by_gap.entry(from_rank).or_default().push((
            edge.from.as_str(),
            edge.to.as_str(),
            from_order,
            to_order,
        ));
    }
    let mut crossings = 0usize;
    for edges in by_gap.values() {
        for i in 0..edges.len() {
            for j in (i + 1)..edges.len() {
                let (a_from, a_to, a0, a1) = edges[i];
                let (b_from, b_to, b0, b1) = edges[j];
                if a_from == b_from || a_to == b_to {
                    continue;
                }
                if (a0 < b0 && a1 > b1) || (a0 > b0 && a1 < b1) {
                    crossings += 1;
                }
            }
        }
    }
    crossings
}

fn pair_crossings(
    a: &str,
    b: &str,
    neighbors: &HashMap<String, Vec<String>>,
    positions: &HashMap<String, usize>,
) -> (usize, usize) {
    let mut a_pos: Vec<usize> = neighbors
        .get(a)
        .into_iter()
        .flatten()
        .filter_map(|id| positions.get(id).copied())
        .collect();
    let mut b_pos: Vec<usize> = neighbors
        .get(b)
        .into_iter()
        .flatten()
        .filter_map(|id| positions.get(id).copied())
        .collect();
    if a_pos.is_empty() || b_pos.is_empty() {
        return (0, 0);
    }
    a_pos.sort_unstable();
    b_pos.sort_unstable();
    let mut crossings_ab = 0usize;
    let mut crossings_ba = 0usize;
    for pa in &a_pos {
        for pb in &b_pos {
            if pa > pb {
                crossings_ab += 1;
            } else if pb > pa {
                crossings_ba += 1;
            }
        }
    }
    (crossings_ab, crossings_ba)
}

fn transpose_bucket(
    bucket: &mut [String],
    neighbors: &HashMap<String, Vec<String>>,
    positions: &HashMap<String, usize>,
    node_order: &HashMap<String, usize>,
) {
    if bucket.len() <= 1 {
        return;
    }
    let mut improved = true;
    while improved {
        improved = false;
        for i in 0..bucket.len().saturating_sub(1) {
            let a = bucket[i].as_str();
            let b = bucket[i + 1].as_str();
            let (crossings_ab, crossings_ba) = pair_crossings(a, b, neighbors, positions);
            let should_swap = if crossings_ba < crossings_ab {
                true
            } else if crossings_ba > crossings_ab {
                false
            } else {
                node_order.get(a).copied().unwrap_or(usize::MAX)
                    > node_order.get(b).copied().unwrap_or(usize::MAX)
            };
            if should_swap {
                bucket.swap(i, i + 1);
                improved = true;
            }
        }
    }
}

pub(super) fn median_position(
    node_id: &str,
    neighbors: &HashMap<String, Vec<String>>,
    positions: &HashMap<String, usize>,
    current_positions: &HashMap<String, usize>,
) -> f32 {
    let Some(list) = neighbors.get(node_id) else {
        return *current_positions.get(node_id).unwrap_or(&0) as f32;
    };
    let mut values = Vec::new();
    for neighbor in list {
        if let Some(pos) = positions.get(neighbor) {
            values.push(*pos as f32);
        }
    }
    if values.is_empty() {
        return *current_positions.get(node_id).unwrap_or(&0) as f32;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) * 0.5
    }
}
