use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::ir::Graph;

mod ordering;

pub(super) use ordering::{order_rank_nodes, order_rank_nodes_dagre_style};

pub(super) fn rank_edges_for_manual_layout(
    graph: &Graph,
    layout_node_ids: &[String],
    layout_edges: &[crate::ir::Edge],
) -> Vec<crate::ir::Edge> {
    if graph.kind != crate::ir::DiagramKind::Flowchart || layout_edges.len() < 3 {
        return layout_edges.to_vec();
    }

    let primary: Vec<crate::ir::Edge> = layout_edges
        .iter()
        .filter(|edge| edge.style != crate::ir::EdgeStyle::Dotted)
        .cloned()
        .collect();
    if primary.is_empty() {
        return layout_edges.to_vec();
    }

    let mut covered: HashSet<&str> = HashSet::new();
    for edge in &primary {
        covered.insert(edge.from.as_str());
        covered.insert(edge.to.as_str());
    }
    let min_covered = layout_node_ids.len().div_ceil(2);
    if covered.len() >= min_covered {
        return primary;
    }

    layout_edges.to_vec()
}

pub(super) fn compute_ranks_subset(
    node_ids: &[String],
    edges: &[crate::ir::Edge],
    node_order: &HashMap<String, usize>,
) -> HashMap<String, usize> {
    let set: HashSet<String> = node_ids.iter().cloned().collect();
    let subset_edges: Vec<crate::ir::Edge> = edges
        .iter()
        .filter(|edge| set.contains(&edge.from) && set.contains(&edge.to))
        .cloned()
        .collect();

    let mut fallback_order: HashMap<&str, usize> = HashMap::new();
    for (idx, id) in node_ids.iter().enumerate() {
        fallback_order.insert(id.as_str(), idx);
    }
    let order_key = |id: &str| -> usize {
        node_order
            .get(id)
            .copied()
            .unwrap_or_else(|| fallback_order.get(id).copied().unwrap_or(usize::MAX))
    };

    let components = strongly_connected_components(node_ids, &subset_edges);
    let mut node_to_component: HashMap<String, usize> = HashMap::new();
    for (comp_idx, component) in components.iter().enumerate() {
        for node_id in component {
            node_to_component.insert(node_id.clone(), comp_idx);
        }
    }

    let mut comp_adj: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut comp_rev: HashMap<usize, Vec<usize>> = HashMap::new();
    for edge in &subset_edges {
        let Some(&from_comp) = node_to_component.get(&edge.from) else {
            continue;
        };
        let Some(&to_comp) = node_to_component.get(&edge.to) else {
            continue;
        };
        if from_comp == to_comp {
            continue;
        }
        comp_adj.entry(from_comp).or_default().push(to_comp);
        comp_rev.entry(to_comp).or_default().push(from_comp);
    }
    for nexts in comp_adj.values_mut() {
        nexts.sort_unstable();
        nexts.dedup();
    }
    for prevs in comp_rev.values_mut() {
        prevs.sort_unstable();
        prevs.dedup();
    }

    let component_order = stable_topology_order(
        &(0..components.len()).collect::<Vec<_>>(),
        &comp_adj,
        &comp_rev,
        |comp_idx| {
            components[*comp_idx]
                .iter()
                .map(|id| order_key(id.as_str()))
                .min()
                .unwrap_or(usize::MAX)
        },
    );

    let mut local_ranks_by_component: Vec<HashMap<String, usize>> =
        vec![HashMap::new(); components.len()];
    for (comp_idx, component) in components.iter().enumerate() {
        let internal_order = stable_component_node_order(component, &subset_edges, &order_key);
        let component_set: HashSet<&str> = component.iter().map(String::as_str).collect();
        let mut internal_adj: HashMap<String, Vec<String>> = HashMap::new();
        for edge in &subset_edges {
            if component_set.contains(edge.from.as_str())
                && component_set.contains(edge.to.as_str())
            {
                internal_adj
                    .entry(edge.from.clone())
                    .or_default()
                    .push(edge.to.clone());
            }
        }
        local_ranks_by_component[comp_idx] =
            layered_ranks_from_order(&internal_order, &internal_adj);
    }

    let mut weighted_comp_edges: HashMap<usize, Vec<(usize, isize)>> = HashMap::new();
    for edge in &subset_edges {
        let Some(&from_comp) = node_to_component.get(&edge.from) else {
            continue;
        };
        let Some(&to_comp) = node_to_component.get(&edge.to) else {
            continue;
        };
        if from_comp == to_comp {
            continue;
        }
        let from_local = local_ranks_by_component[from_comp]
            .get(&edge.from)
            .copied()
            .unwrap_or(0) as isize;
        let to_local = local_ranks_by_component[to_comp]
            .get(&edge.to)
            .copied()
            .unwrap_or(0) as isize;
        weighted_comp_edges
            .entry(from_comp)
            .or_default()
            .push((to_comp, from_local + 1 - to_local));
    }

    let mut component_start = vec![0isize; components.len()];
    for comp_idx in &component_order {
        let start = component_start[*comp_idx];
        if let Some(nexts) = weighted_comp_edges.get(comp_idx) {
            for (next, weight) in nexts {
                component_start[*next] = component_start[*next].max(start + *weight);
            }
        }
    }

    let mut ranks: HashMap<String, usize> = HashMap::new();
    for (comp_idx, component) in components.iter().enumerate() {
        let base_rank = component_start[comp_idx].max(0) as usize;
        for node_id in component {
            let local_rank = local_ranks_by_component[comp_idx]
                .get(node_id)
                .copied()
                .unwrap_or(0);
            ranks.insert(node_id.clone(), base_rank + local_rank);
        }
    }

    ranks
}

/// Dagre-style rank assignment for the experimental layered engine.
///
/// The implementation follows the same staged contract as Dagre without
/// importing a graph runtime: a deterministic greedy feedback-arc ordering
/// makes the graph acyclic, longest-path ranking establishes a feasible
/// solution, and bounded median relaxation reduces weighted edge span while
/// preserving every unit `minlen` constraint.
pub(super) fn compute_ranks_dagre_style(
    node_ids: &[String],
    edges: &[crate::ir::Edge],
    node_order: &HashMap<String, usize>,
) -> (HashMap<String, usize>, Vec<(String, String)>) {
    let node_set: HashSet<&str> = node_ids.iter().map(String::as_str).collect();
    let subset_edges = edges
        .iter()
        .filter(|edge| node_set.contains(edge.from.as_str()) && node_set.contains(edge.to.as_str()))
        .collect::<Vec<_>>();

    let mut fallback_order = HashMap::new();
    for (index, id) in node_ids.iter().enumerate() {
        fallback_order.insert(id.as_str(), index);
    }
    let order_key = |id: &str| {
        node_order
            .get(id)
            .copied()
            .unwrap_or_else(|| fallback_order.get(id).copied().unwrap_or(usize::MAX))
    };

    // Eades-style greedy feedback-arc ordering. Sinks are peeled to the right,
    // sources to the left, then the node with maximum out-in balance is chosen.
    let mut active: HashSet<&str> = node_ids.iter().map(String::as_str).collect();
    let mut left = Vec::with_capacity(node_ids.len());
    let mut right = Vec::new();
    while !active.is_empty() {
        let mut degrees = active
            .iter()
            .map(|id| {
                let mut incoming = 0usize;
                let mut outgoing = 0usize;
                for edge in &subset_edges {
                    if edge.from == **id && edge.to != **id && active.contains(edge.to.as_str()) {
                        outgoing += 1;
                    }
                    if edge.to == **id && edge.from != **id && active.contains(edge.from.as_str()) {
                        incoming += 1;
                    }
                }
                (*id, incoming, outgoing)
            })
            .collect::<Vec<_>>();
        degrees.sort_by_key(|(id, _, _)| (order_key(id), *id));

        let selected = if let Some((id, _, _)) = degrees.iter().find(|(_, _, out)| *out == 0) {
            right.push((*id).to_string());
            *id
        } else if let Some((id, _, _)) = degrees.iter().find(|(_, incoming, _)| *incoming == 0) {
            left.push((*id).to_string());
            *id
        } else {
            #[expect(
                clippy::expect_used,
                reason = "`degrees` has one entry per node in `active`, and the enclosing `while !active.is_empty()` guarantees at least one"
            )]
            let (id, _, _) = degrees
                .iter()
                .max_by(|(a_id, a_in, a_out), (b_id, b_in, b_out)| {
                    let a_balance = *a_out as isize - *a_in as isize;
                    let b_balance = *b_out as isize - *b_in as isize;
                    a_balance.cmp(&b_balance).then_with(|| {
                        order_key(b_id)
                            .cmp(&order_key(a_id))
                            .then_with(|| b_id.cmp(a_id))
                    })
                })
                .expect("active graph has a node");
            left.push((*id).to_string());
            *id
        };
        active.remove(selected);
    }
    right.reverse();
    left.extend(right);

    let positions = left
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let mut feedback_edges = Vec::new();
    let mut oriented_weights: HashMap<(String, String), usize> = HashMap::new();
    for edge in subset_edges {
        if edge.from == edge.to {
            feedback_edges.push((edge.from.clone(), edge.to.clone()));
            continue;
        }
        let from_pos = positions.get(edge.from.as_str()).copied().unwrap_or(0);
        let to_pos = positions.get(edge.to.as_str()).copied().unwrap_or(0);
        let (from, to) = if from_pos < to_pos {
            (edge.from.clone(), edge.to.clone())
        } else {
            feedback_edges.push((edge.from.clone(), edge.to.clone()));
            (edge.to.clone(), edge.from.clone())
        };
        *oriented_weights.entry((from, to)).or_insert(0) += 1;
    }
    feedback_edges.sort();
    feedback_edges.dedup();

    let mut incoming: HashMap<String, Vec<(String, usize)>> = HashMap::new();
    let mut outgoing: HashMap<String, Vec<(String, usize)>> = HashMap::new();
    for ((from, to), weight) in &oriented_weights {
        outgoing
            .entry(from.clone())
            .or_default()
            .push((to.clone(), *weight));
        incoming
            .entry(to.clone())
            .or_default()
            .push((from.clone(), *weight));
    }

    let mut ranks = HashMap::new();
    for node in &left {
        let rank = incoming
            .get(node)
            .into_iter()
            .flatten()
            .filter_map(|(pred, _)| ranks.get(pred).copied())
            .map(|rank: usize| rank + 1)
            .max()
            .unwrap_or(0);
        ranks.insert(node.clone(), rank);
    }

    // Network-simplex-inspired feasible relaxation. Every move is clamped by
    // predecessor/successor constraints, so the rank assignment remains valid.
    let max_rank = ranks.values().copied().max().unwrap_or(0);
    for pass in 0..8 {
        let traversal: Box<dyn Iterator<Item = &String>> = if pass % 2 == 0 {
            Box::new(left.iter().rev())
        } else {
            Box::new(left.iter())
        };
        for node in traversal {
            let lower = incoming
                .get(node)
                .into_iter()
                .flatten()
                .filter_map(|(pred, _)| ranks.get(pred).copied())
                .map(|rank| rank + 1)
                .max()
                .unwrap_or(0);
            let upper = outgoing
                .get(node)
                .into_iter()
                .flatten()
                .filter_map(|(succ, _)| ranks.get(succ).copied())
                .map(|rank| rank.saturating_sub(1))
                .min()
                .unwrap_or(max_rank);
            if lower > upper {
                continue;
            }
            let mut targets = Vec::new();
            if let Some(preds) = incoming.get(node) {
                for (pred, weight) in preds {
                    if let Some(rank) = ranks.get(pred) {
                        targets.extend(std::iter::repeat_n(rank + 1, *weight));
                    }
                }
            }
            if let Some(succs) = outgoing.get(node) {
                for (succ, weight) in succs {
                    if let Some(rank) = ranks.get(succ) {
                        targets.extend(std::iter::repeat_n(rank.saturating_sub(1), *weight));
                    }
                }
            }
            if targets.is_empty() {
                continue;
            }
            targets.sort_unstable();
            let desired = targets[targets.len() / 2].clamp(lower, upper);
            ranks.insert(node.clone(), desired);
        }
    }

    let min_rank = ranks.values().copied().min().unwrap_or(0);
    if min_rank > 0 {
        for rank in ranks.values_mut() {
            *rank -= min_rank;
        }
    }
    (ranks, feedback_edges)
}

fn layered_ranks_from_order(
    order: &[String],
    adj: &HashMap<String, Vec<String>>,
) -> HashMap<String, usize> {
    let order_index: HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(idx, id)| (id.as_str(), idx))
        .collect();

    let mut ranks: HashMap<String, usize> = HashMap::new();
    for node in order {
        let rank = *ranks.get(node).unwrap_or(&0);
        ranks.entry(node.clone()).or_insert(rank);
        if let Some(nexts) = adj.get(node) {
            let from_idx = *order_index.get(node.as_str()).unwrap_or(&0);
            for next in nexts {
                let to_idx = *order_index.get(next.as_str()).unwrap_or(&from_idx);
                if to_idx <= from_idx {
                    continue;
                }
                let entry = ranks.entry(next.clone()).or_insert(0);
                *entry = (*entry).max(rank + 1);
            }
        }
    }
    ranks
}

fn stable_component_node_order<F>(
    component: &[String],
    edges: &[crate::ir::Edge],
    order_key: &F,
) -> Vec<String>
where
    F: Fn(&str) -> usize,
{
    let component_set: HashSet<&str> = component.iter().map(String::as_str).collect();
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    let mut rev: HashMap<String, Vec<String>> = HashMap::new();
    for edge in edges {
        if component_set.contains(edge.from.as_str()) && component_set.contains(edge.to.as_str()) {
            adj.entry(edge.from.clone())
                .or_default()
                .push(edge.to.clone());
            rev.entry(edge.to.clone())
                .or_default()
                .push(edge.from.clone());
        }
    }

    stable_topology_order(component, &adj, &rev, |node_id| order_key(node_id.as_str()))
}

fn stable_topology_order<T, F>(
    items: &[T],
    adj: &HashMap<T, Vec<T>>,
    rev: &HashMap<T, Vec<T>>,
    order_key: F,
) -> Vec<T>
where
    T: Clone + Eq + std::hash::Hash + Ord,
    F: Fn(&T) -> usize,
{
    let mut indeg: HashMap<T, usize> = HashMap::new();
    for item in items {
        let count = rev.get(item).map(|v| v.len()).unwrap_or(0);
        indeg.insert(item.clone(), count);
    }

    let mut ready: BinaryHeap<Reverse<(usize, T)>> = BinaryHeap::new();
    for item in items {
        if *indeg.get(item).unwrap_or(&0) == 0 {
            ready.push(Reverse((order_key(item), item.clone())));
        }
    }

    let item_set: HashSet<T> = items.iter().cloned().collect();
    let mut ordered = Vec::with_capacity(items.len());
    let mut processed: HashSet<T> = HashSet::new();
    loop {
        while let Some(Reverse((_key, item))) = ready.pop() {
            if processed.contains(&item) {
                continue;
            }
            ordered.push(item.clone());
            processed.insert(item.clone());
            if let Some(nexts) = adj.get(&item) {
                for next in nexts {
                    if processed.contains(next) {
                        continue;
                    }
                    if let Some(deg) = indeg.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.push(Reverse((order_key(next), next.clone())));
                        }
                    }
                }
            }
        }

        if processed.len() >= items.len() {
            break;
        }

        let mut best: Option<(usize, T)> = None;
        for item in &item_set {
            if !processed.contains(item) {
                let key = order_key(item);
                if best.as_ref().is_none_or(|(best_key, _)| key < *best_key) {
                    best = Some((key, item.clone()));
                }
            }
        }
        if let Some((key, item)) = best {
            ready.push(Reverse((key, item)));
        } else {
            break;
        }
    }

    ordered
}

fn strongly_connected_components(
    node_ids: &[String],
    edges: &[crate::ir::Edge],
) -> Vec<Vec<String>> {
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    let mut rev: HashMap<String, Vec<String>> = HashMap::new();
    for edge in edges {
        adj.entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
        rev.entry(edge.to.clone())
            .or_default()
            .push(edge.from.clone());
    }

    let mut visited: HashSet<String> = HashSet::new();
    let mut finish_order = Vec::with_capacity(node_ids.len());
    for node_id in node_ids {
        dfs_finish_order(node_id, &adj, &mut visited, &mut finish_order);
    }

    let mut assigned: HashSet<String> = HashSet::new();
    let mut components = Vec::new();
    while let Some(node_id) = finish_order.pop() {
        if !assigned.insert(node_id.clone()) {
            continue;
        }
        let mut component = Vec::new();
        let mut stack = vec![node_id];
        while let Some(current) = stack.pop() {
            component.push(current.clone());
            if let Some(prevs) = rev.get(&current) {
                for prev in prevs {
                    if assigned.insert(prev.clone()) {
                        stack.push(prev.clone());
                    }
                }
            }
        }
        components.push(component);
    }

    components
}

fn dfs_finish_order(
    node_id: &str,
    adj: &HashMap<String, Vec<String>>,
    visited: &mut HashSet<String>,
    finish_order: &mut Vec<String>,
) {
    if !visited.insert(node_id.to_string()) {
        return;
    }
    if let Some(nexts) = adj.get(node_id) {
        for next in nexts {
            dfs_finish_order(next, adj, visited, finish_order);
        }
    }
    finish_order.push(node_id.to_string());
}

#[cfg(test)]
mod tests;
