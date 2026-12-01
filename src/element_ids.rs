//! Stable, Mermaid-derived IDs for every drawn element.
//!
//! Renderers never invent IDs: they look them up here. The rules follow the
//! M3 spec (section 6.3):
//!
//! - A node's ID is its Mermaid ID (`B` in `B[Text]`). For diagrams without
//!   explicit IDs it is the source label.
//! - Duplicates: the first occurrence has no suffix, the second is `#1`, the
//!   third `#2`, in source order.
//! - An edge's ID is its explicit Mermaid 11 edge ID (`A e1@--> B`) when given,
//!   otherwise `A->B`, with duplicates `A->B#1`, ... in source order. Explicit
//!   edges do not count toward a pair's duplicates. A second use of an
//!   explicit ID is ignored, as mermaid.js does.
//! - A cluster's ID is the subgraph ID, or its title, with `#n` for duplicates.

use crate::ir::{DiagramKind, Graph, SequenceFrameKind};
use std::collections::{HashMap, HashSet};

/// Elements that are not keyed in `Graph::nodes` and are looked up by index
/// within their group, in source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ItemGroup {
    /// `Graph::pie_slices[i]`.
    PieSlice,
    /// `Graph::quadrant.points[i]`.
    QuadrantPoint,
    /// `Graph::radar.curves[i]`.
    RadarCurve,
    /// `Graph::xychart.series[i]`.
    XySeries,
    /// `Graph::gantt_tasks[i]`.
    GanttTask,
    /// `Graph::timeline.events[i]` (the period).
    TimelinePeriod,
    /// Every event text of every period, flattened in source order.
    TimelineEvent,
    /// `Graph::gitgraph.branches[i]`.
    GitBranch,
    /// `Graph::sequence_notes[i]`.
    SequenceNote,
    /// `Graph::state_notes[i]`.
    StateNote,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ElementIds {
    /// `Graph::nodes` key (or C4 shape / gitgraph commit ID) to element ID.
    nodes: HashMap<String, String>,
    /// `edges[i]` is the ID of edge `i` (`Graph::edges`, or the C4 relations,
    /// or the gitgraph parent links in commit order).
    edges: Vec<String>,
    /// Subgraphs in `Graph::subgraphs` order; for Sequence the frames, for
    /// Timeline the sections, for C4 the boundaries.
    clusters: Vec<String>,
    items: HashMap<ItemGroup, Vec<String>>,
    /// The XY chart's x-axis categories, with `#n` for repeats.
    xy_categories: Vec<String>,
}

/// What the renderers need to tag elements, taken from the parsed graph when
/// the layout is computed (the renderers see only the layout).
#[derive(Debug, Clone, Default)]
pub struct ElementMeta {
    pub(crate) ids: ElementIds,
    /// `classDef` names assigned to each node, in assignment order.
    node_classes: HashMap<String, Vec<String>>,
    /// Node key to the index (in `Graph::subgraphs`) of its innermost cluster.
    node_parents: HashMap<String, usize>,
    /// `cluster_parents[i]` is the index of the cluster enclosing cluster `i`.
    cluster_parents: Vec<Option<usize>>,
    /// Nodes, edges (by index) and clusters (by `Graph::subgraphs` index)
    /// whose colours or strokes the source set with `classDef`, `style` or
    /// `linkStyle`.
    styled_nodes: HashSet<String>,
    styled_edges: HashSet<usize>,
    all_edges_styled: bool,
    styled_clusters: HashSet<usize>,
}

impl ElementMeta {
    pub(crate) fn for_graph(graph: &Graph) -> ElementMeta {
        let mut meta = ElementMeta {
            ids: ElementIds::for_graph(graph),
            node_classes: graph.node_classes.clone(),
            ..ElementMeta::default()
        };
        // Only where `Graph::subgraphs` are the clusters (see `fill_clusters`).
        if !matches!(
            graph.kind,
            DiagramKind::Sequence | DiagramKind::ZenUML | DiagramKind::Timeline | DiagramKind::C4
        ) {
            meta.fill_parents(graph);
        }
        meta.fill_styled(graph);
        meta
    }

    /// Whether the source styled the node stored under `key`.
    pub(crate) fn node_is_styled(&self, key: &str) -> bool {
        self.styled_nodes.contains(key)
    }

    /// Whether the source styled edge `index`.
    pub(crate) fn edge_is_styled(&self, index: usize) -> bool {
        self.all_edges_styled || self.styled_edges.contains(&index)
    }

    /// Whether the source styled cluster `index` (of `Graph::subgraphs`).
    pub(crate) fn cluster_is_styled(&self, index: usize) -> bool {
        self.styled_clusters.contains(&index)
    }

    fn fill_styled(&mut self, graph: &Graph) {
        let has_class_def = |classes: &Vec<String>| {
            classes
                .iter()
                .any(|name| graph.class_defs.contains_key(name))
        };
        self.styled_nodes = graph.node_styles.keys().cloned().collect();
        self.styled_nodes.extend(
            graph
                .node_classes
                .iter()
                .filter(|(_, classes)| has_class_def(classes))
                .map(|(key, _)| key.clone()),
        );
        self.styled_edges = graph.edge_styles.keys().copied().collect();
        self.all_edges_styled = graph.edge_style_default.is_some();
        for (index, sub) in graph.subgraphs.iter().enumerate() {
            let Some(id) = sub.id.as_ref() else {
                continue;
            };
            if graph.subgraph_styles.contains_key(id)
                || graph.subgraph_classes.get(id).is_some_and(has_class_def)
            {
                self.styled_clusters.insert(index);
            }
        }
    }

    /// The `classDef` names assigned to the node stored under `key`.
    pub(crate) fn node_classes(&self, key: &str) -> &[String] {
        self.node_classes.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    /// ID of the innermost cluster holding the node stored under `key`.
    pub(crate) fn node_parent(&self, key: &str) -> Option<&str> {
        self.node_parents.get(key).map(|&i| self.ids.cluster(i))
    }

    /// ID of the cluster enclosing cluster `index` (of `Graph::subgraphs`).
    pub(crate) fn cluster_parent(&self, index: usize) -> Option<&str> {
        let parent = self.cluster_parents.get(index).copied().flatten()?;
        Some(self.ids.cluster(parent))
    }

    /// A cluster's parent is the nearest cluster around it: the smallest
    /// whose nodes contain its own. Two clusters with the same nodes are
    /// nested (one holds only the other), and the parsers add a cluster
    /// when it opens, so the earlier one is the outer one. A node's parent
    /// is the innermost cluster listing it.
    ///
    /// Clusters that draw nothing (a state diagram's concurrent regions,
    /// a cluster without nodes) are skipped: their members belong to the
    /// cluster around them.
    fn fill_parents(&mut self, graph: &Graph) {
        let sets: Vec<HashSet<&str>> = graph
            .subgraphs
            .iter()
            .map(|sub| sub.nodes.iter().map(String::as_str).collect())
            .collect();
        let drawn = |i: usize| {
            let sub = &graph.subgraphs[i];
            let region = sub.label.trim().is_empty()
                && sub
                    .id
                    .as_deref()
                    .is_some_and(|id| id.starts_with("__region_"));
            !region && !sets[i].is_empty()
        };
        // Innermost first: fewer nodes, then (for equal nodes) opened later.
        let mut inner_first: Vec<usize> = (0..sets.len()).filter(|&i| drawn(i)).collect();
        inner_first.sort_by_key(|&i| (sets[i].len(), std::cmp::Reverse(i)));

        self.cluster_parents = vec![None; sets.len()];
        for (pos, &i) in inner_first.iter().enumerate() {
            self.cluster_parents[i] = inner_first[pos + 1..]
                .iter()
                .copied()
                .find(|&j| sets[i].is_subset(&sets[j]));
        }
        for &i in &inner_first {
            for node in &sets[i] {
                self.node_parents.entry((*node).to_string()).or_insert(i);
            }
        }
    }
}

/// Hands out `raw`, `raw#1`, `raw#2`, ... in call order. A suffixed ID that
/// was already handed out (a source that names something `X#1` itself) is
/// skipped, so no two results are equal.
#[derive(Default)]
struct Dedup {
    next: HashMap<String, u32>,
    used: HashSet<String>,
}

impl Dedup {
    fn unique(&mut self, raw: &str) -> String {
        let n = self.next.entry(raw.to_string()).or_insert(0);
        loop {
            let out = if *n == 0 {
                raw.to_string()
            } else {
                format!("{raw}#{n}")
            };
            *n += 1;
            if self.used.insert(out.clone()) {
                return out;
            }
        }
    }
}

impl ElementIds {
    pub(crate) fn for_graph(graph: &Graph) -> ElementIds {
        let mut ids = ElementIds::default();
        ids.fill_nodes(graph);
        ids.fill_items(graph);
        ids.fill_clusters(graph);
        ids.fill_edges(graph);
        ids
    }

    /// ID of the node stored under `key`. An unknown key is returned as is.
    pub(crate) fn node<'a>(&'a self, key: &'a str) -> &'a str {
        self.nodes.get(key).map(String::as_str).unwrap_or(key)
    }

    /// ID of edge `i`; empty when out of range.
    pub(crate) fn edge(&self, i: usize) -> &str {
        self.edges.get(i).map(String::as_str).unwrap_or("")
    }

    /// ID of cluster `i`; empty when out of range.
    pub(crate) fn cluster(&self, i: usize) -> &str {
        self.clusters.get(i).map(String::as_str).unwrap_or("")
    }

    /// ID of item `i` of `group`; empty when out of range.
    pub(crate) fn item(&self, group: ItemGroup, i: usize) -> &str {
        self.items
            .get(&group)
            .and_then(|v| v.get(i))
            .map(String::as_str)
            .unwrap_or("")
    }

    /// ID of the bar or line vertex of XY series `series` at x position
    /// `x`: `<series>/<category>`, or `<series>/<x>` where the axis names no
    /// category.
    pub(crate) fn xy_point(&self, series: usize, x: usize) -> String {
        let series = self.item(ItemGroup::XySeries, series);
        match self.xy_categories.get(x) {
            Some(category) => format!("{series}/{category}"),
            None => format!("{series}/{x}"),
        }
    }

    /// ID of the legend entry of the element named `id`.
    pub(crate) fn legend(id: &str) -> String {
        format!("{id}/legend")
    }

    #[cfg(test)]
    pub(crate) fn node_ids(&self) -> impl Iterator<Item = &str> {
        self.nodes.values().map(String::as_str)
    }

    #[cfg(test)]
    pub(crate) fn edge_ids(&self) -> &[String] {
        &self.edges
    }

    #[cfg(test)]
    pub(crate) fn cluster_ids(&self) -> &[String] {
        &self.clusters
    }

    /// Every item ID of every group.
    #[cfg(test)]
    pub(crate) fn all_item_ids(&self) -> impl Iterator<Item = &str> {
        self.items.values().flatten().map(String::as_str)
    }

    #[cfg(test)]
    pub(crate) fn item_ids(&self, group: ItemGroup) -> &[String] {
        self.items.get(&group).map(Vec::as_slice).unwrap_or(&[])
    }

    fn fill_nodes(&mut self, graph: &Graph) {
        let mut keys: Vec<&String> = graph.nodes.keys().collect();
        keys.sort_by_key(|k| graph.node_order.get(*k).copied().unwrap_or(usize::MAX));

        match graph.kind {
            // Label-ID kinds whose nodes carry a derived label.
            DiagramKind::Journey
            | DiagramKind::Treemap
            | DiagramKind::Packet
            | DiagramKind::Mindmap => {
                let mut dedup = Dedup::default();
                for key in keys {
                    let raw = label_id(graph, key);
                    self.nodes.insert(key.clone(), dedup.unique(&raw));
                }
            }
            DiagramKind::Quadrant => {
                // `quadrant_<i>` is point `i`; share the point IDs.
                let points = quadrant_point_ids(graph);
                for key in keys {
                    let id = key
                        .strip_prefix("quadrant_")
                        .and_then(|n| n.parse::<usize>().ok())
                        .and_then(|i| points.get(i))
                        .cloned()
                        .unwrap_or_else(|| key.clone());
                    self.nodes.insert(key.clone(), id);
                }
            }
            DiagramKind::Gantt => {
                let tasks = gantt_task_ids(graph);
                for key in keys {
                    let id = graph
                        .gantt_tasks
                        .iter()
                        .position(|t| &t.id == key)
                        .and_then(|i| tasks.get(i))
                        .cloned()
                        .unwrap_or_else(|| key.clone());
                    self.nodes.insert(key.clone(), id);
                }
            }
            _ => {
                for key in keys {
                    self.nodes.insert(key.clone(), key.clone());
                }
            }
        }

        if graph.kind == DiagramKind::C4 {
            let mut dedup = Dedup::default();
            for shape in &graph.c4.shapes {
                if !self.nodes.contains_key(&shape.id) {
                    self.nodes.insert(shape.id.clone(), dedup.unique(&shape.id));
                }
            }
        }
        if graph.kind == DiagramKind::GitGraph {
            let mut dedup = Dedup::default();
            for commit in &graph.gitgraph.commits {
                if !self.nodes.contains_key(&commit.id) {
                    self.nodes
                        .insert(commit.id.clone(), dedup.unique(&commit.id));
                }
            }
        }
    }

    fn fill_items(&mut self, graph: &Graph) {
        self.xy_categories = unique_all(graph.xychart.x_axis_categories.iter().map(String::as_str));
        let mut put = |group: ItemGroup, ids: Vec<String>| {
            if !ids.is_empty() {
                self.items.insert(group, ids);
            }
        };

        let mut dedup = Dedup::default();
        put(
            ItemGroup::PieSlice,
            graph
                .pie_slices
                .iter()
                .map(|s| dedup.unique(&s.label))
                .collect(),
        );
        put(ItemGroup::QuadrantPoint, quadrant_point_ids(graph));
        let mut dedup = Dedup::default();
        put(
            ItemGroup::RadarCurve,
            graph
                .radar
                .curves
                .iter()
                .map(|c| dedup.unique(&c.name))
                .collect(),
        );
        let mut dedup = Dedup::default();
        put(
            ItemGroup::XySeries,
            graph
                .xychart
                .series
                .iter()
                .map(|s| {
                    let raw = match (&s.label, s.kind) {
                        (Some(label), _) if !label.is_empty() => label.as_str(),
                        (_, crate::ir::XYSeriesKind::Bar) => "bar",
                        (_, crate::ir::XYSeriesKind::Line) => "line",
                    };
                    dedup.unique(raw)
                })
                .collect(),
        );
        put(ItemGroup::GanttTask, gantt_task_ids(graph));

        // Periods and their events share one namespace: both are `node`s.
        let mut dedup = Dedup::default();
        let mut periods = Vec::new();
        let mut events = Vec::new();
        for period in &graph.timeline.events {
            periods.push(dedup.unique(&period.time));
            for event in &period.events {
                events.push(dedup.unique(event));
            }
        }
        put(ItemGroup::TimelinePeriod, periods);
        put(ItemGroup::TimelineEvent, events);

        put(
            ItemGroup::GitBranch,
            unique_all(graph.gitgraph.branches.iter().map(|b| b.name.as_str())),
        );
        put(
            ItemGroup::SequenceNote,
            (0..graph.sequence_notes.len())
                .map(|i| format!("note/{i}"))
                .collect(),
        );
        put(
            ItemGroup::StateNote,
            (0..graph.state_notes.len())
                .map(|i| format!("note/{i}"))
                .collect(),
        );
    }

    fn fill_clusters(&mut self, graph: &Graph) {
        let mut dedup = Dedup::default();
        match graph.kind {
            DiagramKind::Sequence | DiagramKind::ZenUML => {
                for frame in &graph.sequence_frames {
                    let title = frame
                        .sections
                        .first()
                        .and_then(|s| s.label.as_deref())
                        .filter(|l| !l.is_empty());
                    let raw = title.unwrap_or_else(|| frame_keyword(frame.kind));
                    self.clusters.push(dedup.unique(raw));
                }
            }
            DiagramKind::Timeline => {
                for section in &graph.timeline.sections {
                    self.clusters.push(dedup.unique(section));
                }
            }
            DiagramKind::C4 => {
                for boundary in &graph.c4.boundaries {
                    self.clusters.push(dedup.unique(&boundary.id));
                }
            }
            // Gantt and journey sections get a synthetic `section_<n>` ID in
            // the IR; their title is the only name the source gives them.
            DiagramKind::Gantt | DiagramKind::Journey => {
                for sub in &graph.subgraphs {
                    self.clusters.push(dedup.unique(&sub.label));
                }
            }
            _ => {
                for sub in &graph.subgraphs {
                    let raw = sub.id.as_deref().unwrap_or(&sub.label);
                    self.clusters.push(dedup.unique(raw));
                }
            }
        }
    }

    fn fill_edges(&mut self, graph: &Graph) {
        // (explicit id, from, to) for every edge, in the order renderers index.
        let mut raw: Vec<(Option<&str>, &str, &str)> = graph
            .edges
            .iter()
            .map(|e| (e.id.as_deref(), e.from.as_str(), e.to.as_str()))
            .collect();
        raw.extend(
            graph
                .c4
                .rels
                .iter()
                .map(|r| (None, r.from.as_str(), r.to.as_str())),
        );
        for commit in &graph.gitgraph.commits {
            raw.extend(
                commit
                    .parents
                    .iter()
                    .map(|p| (None, p.as_str(), commit.id.as_str())),
            );
        }

        // As in mermaid.js, an explicit ID that is already taken is ignored:
        // that edge is named by its pair.
        let mut explicit: HashSet<&str> = HashSet::new();
        let mut pairs = Dedup::default();
        for (id, from, to) in raw {
            let id = match id.filter(|i| !i.is_empty() && explicit.insert(i)) {
                Some(id) => id.to_string(),
                None => pairs.unique(&format!("{}->{}", self.node(from), self.node(to))),
            };
            self.edges.push(id);
        }
    }
}

fn unique_all<'a>(raws: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut dedup = Dedup::default();
    raws.map(|r| dedup.unique(r)).collect()
}

fn frame_keyword(kind: SequenceFrameKind) -> &'static str {
    match kind {
        SequenceFrameKind::Alt => "alt",
        SequenceFrameKind::Opt => "opt",
        SequenceFrameKind::Loop => "loop",
        SequenceFrameKind::Par => "par",
        SequenceFrameKind::Rect => "rect",
        SequenceFrameKind::Critical => "critical",
        SequenceFrameKind::Break => "break",
    }
}

fn quadrant_point_ids(graph: &Graph) -> Vec<String> {
    unique_all(graph.quadrant.points.iter().map(|p| p.label.as_str()))
}

/// The explicit task ID when the source gave one, otherwise the label.
fn gantt_task_ids(graph: &Graph) -> Vec<String> {
    let mut dedup = Dedup::default();
    graph
        .gantt_tasks
        .iter()
        .map(|task| {
            // The parser names ID-less tasks `gantt_<n>`.
            let synthetic = task
                .id
                .strip_prefix("gantt_")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            let raw = if synthetic || task.id.is_empty() {
                task.label.as_str()
            } else {
                task.id.as_str()
            };
            dedup.unique(raw)
        })
        .collect()
}

/// The source label of a label-ID node. The IR appends extra lines to the
/// label (journey actors, treemap value, packet description), so the first
/// line is the part the source wrote as the name. Falls back to the key.
fn label_id(graph: &Graph, key: &str) -> String {
    graph
        .nodes
        .get(key)
        .map(|n| n.label.lines().next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .unwrap_or(key)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    fn ids(input: &str) -> ElementIds {
        ElementIds::for_graph(&parse_mermaid(input).unwrap().graph)
    }

    #[test]
    fn explicit_edge_id_is_used() {
        let ids = ids("flowchart LR\nA e1@--> B\nA --> B");
        assert_eq!(ids.edge_ids(), ["e1", "A->B"]);
    }

    #[test]
    fn explicit_edge_does_not_count_toward_pair_duplicates() {
        let ids = ids("flowchart LR\nA --> B\nA e1@--> B\nA --> B");
        assert_eq!(ids.edge_ids(), ["A->B", "e1", "A->B#1"]);
    }

    #[test]
    fn a_repeated_explicit_edge_id_falls_back_to_the_pair_id() {
        // mermaid.js ignores an explicit ID that is already taken.
        let ids = ids("flowchart LR\nA e1@--> B\nB e1@--> C\nB --> C");
        assert_eq!(ids.edge_ids(), ["e1", "B->C", "B->C#1"]);
    }

    #[test]
    fn a_suffixed_id_never_repeats_a_literal_one() {
        let after = ids("pie\n\"X\": 1\n\"X\": 2\n\"X#1\": 3");
        assert_eq!(after.item_ids(ItemGroup::PieSlice), ["X", "X#1", "X#1#1"]);
        let before = ids("pie\n\"X#1\": 1\n\"X\": 2\n\"X\": 3");
        assert_eq!(before.item_ids(ItemGroup::PieSlice), ["X#1", "X", "X#2"]);
    }

    #[test]
    fn duplicate_pair_edges_get_hash_suffix() {
        let ids = ids("flowchart LR\nA-->B; A-->B; A-->B");
        assert_eq!(ids.edge_ids(), ["A->B", "A->B#1", "A->B#2"]);
        assert_eq!(ids.edge(1), "A->B#1");
        assert_eq!(ids.edge(9), "");
    }

    #[test]
    fn duplicate_labels_get_hash_suffix_in_source_order() {
        let ids = ids("pie\n\"X\": 1\n\"Y\": 2\n\"X\": 3");
        assert_eq!(ids.item_ids(ItemGroup::PieSlice), ["X", "Y", "X#1"]);
        assert_eq!(ids.item(ItemGroup::PieSlice, 2), "X#1");
    }

    #[test]
    fn flowchart_nodes_and_clusters_use_mermaid_ids() {
        let ids = ids(
            "flowchart TD\nsubgraph one [Title]\nA[Text] --> B\nend\nsubgraph \"Same\"\nC\nend\nsubgraph \"Same\"\nD\nend",
        );
        assert_eq!(ids.node("A"), "A");
        assert_eq!(ids.node("nope"), "nope");
        assert_eq!(ids.cluster_ids(), ["one", "Same", "Same#1"]);
    }

    #[test]
    fn label_id_kinds_use_source_labels() {
        let q =
            ids("quadrantChart\nx-axis L --> R\nP1: [0.1, 0.2]\nP2: [0.3, 0.4]\nP1: [0.5, 0.6]");
        assert_eq!(q.item_ids(ItemGroup::QuadrantPoint), ["P1", "P2", "P1#1"]);
        assert_eq!(q.node("quadrant_2"), "P1#1");

        let j = ids("journey\nsection S\nWork: 5: Me, You\nWork: 3: Me");
        assert_eq!(j.node("journey_0"), "Work");
        assert_eq!(j.node("journey_1"), "Work#1");
        assert_eq!(j.edge_ids(), ["Work->Work#1"]);
        assert_eq!(j.cluster_ids(), ["S"]);

        let t = ids("timeline\nsection Early\n2002 : LinkedIn : Facebook\n2004 : Facebook");
        assert_eq!(t.item_ids(ItemGroup::TimelinePeriod), ["2002", "2004"]);
        assert_eq!(
            t.item_ids(ItemGroup::TimelineEvent),
            ["LinkedIn", "Facebook", "Facebook#1"]
        );
        assert_eq!(t.cluster_ids(), ["Early"]);
    }

    #[test]
    fn gantt_uses_explicit_task_id_else_label() {
        let g =
            ids("gantt\nsection A\nDesign :des1, 2024-01-01, 3d\nBuild :after des1, 2d\nBuild :2d");
        assert_eq!(
            g.item_ids(ItemGroup::GanttTask),
            ["des1", "Build", "Build#1"]
        );
        assert_eq!(g.node("des1"), "des1");
        assert_eq!(g.cluster_ids(), ["A"]);
    }

    #[test]
    fn sequence_messages_use_pair_ids() {
        let s = ids(
            "sequenceDiagram\nA->>B: x\nA->>B: y\nloop Every minute\nB-->>A: z\nend\nNote over A: hi",
        );
        assert_eq!(s.edge_ids(), ["A->B", "A->B#1", "B->A"]);
        assert_eq!(s.cluster_ids(), ["Every minute"]);
        assert_eq!(s.item(ItemGroup::SequenceNote, 0), "note/0");
    }

    #[test]
    fn tree_and_block_kinds_use_labels_or_real_ids() {
        let m = ids("mindmap\n  root((Root))\n    Child A\n    Child A\n      Leaf");
        assert_eq!(m.node("root"), "Root");
        assert_eq!(m.node("Child_A"), "Child A");
        assert_eq!(m.node("Child_A_2"), "Child A#1");
        assert_eq!(m.edge(0), "Root->Child A");
        assert_eq!(m.edge(1), "Root->Child A#1");

        let t = ids("treemap-beta\n  \"Root\": 100\n    \"Kid\": 40\n    \"Kid\": 60");
        assert_eq!(t.node("treemap_1"), "Kid");
        assert_eq!(t.node("treemap_2"), "Kid#1");

        let p = ids("packet\n  0-7: \"Type\"\n  8-15: \"Len\"");
        assert_eq!(p.node("packet_0"), "0-7");
        assert_eq!(p.node("packet_1"), "8-15");

        let k = ids("kanban\n  todo[To Do]\n    t1[Task 1]\n  done[Done]\n    t2[Task 2]");
        assert_eq!(k.node("t1"), "t1");
        assert_eq!(k.cluster_ids(), ["todo", "done"]);

        let s = ids("sankey-beta\n  A, B, 10\n  A, B, 5");
        assert_eq!(s.node("A"), "A");
        assert_eq!(s.edge_ids(), ["A->B", "A->B#1"]);
    }

    #[test]
    fn c4_and_gitgraph_use_their_own_ids() {
        let c = ids(
            "C4Context\nPerson(u, \"User\")\nSystem(s, \"Sys\")\nRel(u, s, \"uses\")\nRel(u, s, \"again\")",
        );
        assert_eq!(c.node("u"), "u");
        assert_eq!(c.edge_ids(), ["u->s", "u->s#1"]);
        assert_eq!(c.cluster(0), "global");

        let g = ids(
            "gitGraph\ncommit id: \"a\"\nbranch dev\ncommit id: \"b\"\ncheckout main\ncommit id: \"c\"",
        );
        assert_eq!(g.node("a"), "a");
        assert_eq!(g.item_ids(ItemGroup::GitBranch), ["main", "dev"]);
        assert_eq!(g.edge_ids(), ["a->b", "a->c"]);
    }

    #[test]
    fn radar_and_xychart_items() {
        let r = ids("radar-beta\naxis a, b, c\ncurve x{1,2,3}\ncurve x{3,2,1}");
        assert_eq!(r.item_ids(ItemGroup::RadarCurve), ["x", "x#1"]);
        let x = ids("xychart-beta\nx-axis [a, b]\nbar [1, 2]\nline [2, 3]\nbar [3, 4]");
        assert_eq!(x.item_ids(ItemGroup::XySeries), ["bar", "line", "bar#1"]);
    }
}
