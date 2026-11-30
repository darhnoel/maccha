//! State-diagram builder: the state `parse_state_diagram` accumulates while it
//! reads statements, with one method per statement kind.

use super::{
    normalize_state_token, parse_state_id_with_classes, state_display_label,
    state_display_label_option,
};
use crate::ir::{Graph, NodeStyle, Subgraph};
use crate::parser::graph_syntax::{
    EdgeMeta, add_node_to_subgraphs, apply_node_classes, split_inline_classes,
};
use std::collections::{HashMap, VecDeque};

#[derive(Debug)]
struct CompositeContext {
    subgraph_idx: usize,
    regions: Vec<Vec<String>>,
    current_region: usize,
    has_separator: bool,
}

/// A block-form note being collected: position, raw target text and body lines.
pub(super) type PendingNote = (crate::ir::StateNotePosition, String, Vec<String>);

pub(super) struct StateBuilder {
    pub(super) graph: Graph,
    labels: HashMap<String, String>,
    descriptions: HashMap<String, Vec<String>>,
    start_states: HashMap<String, String>,
    end_states: HashMap<String, String>,
    subgraph_stack: Vec<usize>,
    region_counter: usize,
    composite_stack: Vec<CompositeContext>,
    /// Active block-form note (`note right of X` ... `end note`).
    pub(super) pending_note: Option<PendingNote>,
}

/// Adds `node_id` to the current region of every open composite that does not hold it yet.
fn record_region_node(stack: &mut [CompositeContext], node_id: &str) {
    for ctx in stack.iter_mut() {
        if ctx
            .regions
            .iter()
            .any(|region| region.iter().any(|id| id == node_id))
        {
            continue;
        }
        let region = &mut ctx.regions[ctx.current_region];
        region.push(node_id.to_string());
    }
}

/// True for an `end note` line (any case).
fn is_end_note(line: &str) -> bool {
    let mut words = line.split_whitespace();
    matches!(
        (words.next(), words.next(), words.next()),
        (Some(end), Some(note), None)
            if end.eq_ignore_ascii_case("end") && note.eq_ignore_ascii_case("note")
    )
}

/// Turns the regions of a closed composite that used `--` into borderless region subgraphs.
fn finalize_regions(ctx: CompositeContext, graph: &mut Graph, region_counter: &mut usize) {
    if !ctx.has_separator {
        return;
    }
    let mut regions: Vec<Vec<String>> = ctx
        .regions
        .into_iter()
        .filter(|region| !region.is_empty())
        .collect();
    if regions.len() <= 1 {
        return;
    }
    for region_nodes in regions.drain(..) {
        let id = format!("__region_{}__", *region_counter);
        *region_counter += 1;
        graph.subgraphs.push(Subgraph {
            id: Some(id.clone()),
            label: String::new(),
            nodes: region_nodes,
            direction: None,
            icon: None,
        });
        graph.subgraph_styles.insert(
            id,
            NodeStyle {
                fill: Some("none".to_string()),
                stroke: Some("none".to_string()),
                text_color: None,
                stroke_width: Some(0.0),
                stroke_dasharray: None,
                line_color: None,
            },
        );
    }
}

impl StateBuilder {
    pub(super) fn new(graph: Graph) -> Self {
        Self {
            graph,
            labels: HashMap::new(),
            descriptions: HashMap::new(),
            start_states: HashMap::new(),
            end_states: HashMap::new(),
            subgraph_stack: Vec::new(),
            region_counter: 0,
            composite_stack: Vec::new(),
            pending_note: None,
        }
    }

    /// Attaches a note to `target_raw` (creating the state if needed); skips empty targets or labels.
    fn commit_state_note(
        &mut self,
        position: crate::ir::StateNotePosition,
        target_raw: &str,
        label: String,
    ) {
        let (target, classes) = parse_state_id_with_classes(target_raw);
        if target.is_empty() || label.is_empty() {
            return;
        }
        let shape = if self.graph.nodes.contains_key(&target) {
            None
        } else {
            Some(crate::ir::NodeShape::RoundRect)
        };
        self.graph.ensure_node(
            &target,
            state_display_label_option(&target, &self.labels, &self.descriptions),
            shape,
        );
        apply_node_classes(&mut self.graph, &target, &classes);
        self.graph.state_notes.push(crate::ir::StateNote {
            position,
            target: target.clone(),
            label,
        });
        add_node_to_subgraphs(&mut self.graph, &self.subgraph_stack, &target);
        record_region_node(&mut self.composite_stack, &target);
    }

    /// Inside a block-form note: commits it on `end note`, else collects the raw line.
    pub(super) fn collect_note_line(
        &mut self,
        raw_line: &str,
        position: crate::ir::StateNotePosition,
        target_raw: String,
        mut note_lines: Vec<String>,
    ) {
        if is_end_note(raw_line) {
            self.commit_state_note(position, &target_raw, note_lines.join("\n"));
        } else {
            note_lines.push(raw_line.to_string());
            self.pending_note = Some((position, target_raw, note_lines));
        }
    }

    /// `}`: closes the innermost composite and finalizes its regions.
    pub(super) fn close_composite(&mut self) {
        if let Some(ctx) = self.composite_stack.pop() {
            if let Some(idx) = self.subgraph_stack.pop()
                && idx != ctx.subgraph_idx
            {
                self.subgraph_stack.push(idx);
            }
            finalize_regions(ctx, &mut self.graph, &mut self.region_counter);
        }
    }

    /// `--`: starts a new concurrent region in the innermost composite.
    pub(super) fn start_region(&mut self) {
        if let Some(ctx) = self.composite_stack.last_mut() {
            ctx.has_separator = true;
            ctx.regions.push(Vec::new());
            ctx.current_region = ctx.regions.len().saturating_sub(1);
        }
    }

    /// `state X {`: opens a composite and queues any statements after the brace.
    pub(super) fn open_composite(
        &mut self,
        id: Option<String>,
        label: String,
        tail: String,
        pending: &mut VecDeque<String>,
    ) {
        if let Some(id) = id.clone() {
            self.labels.insert(id.clone(), label.clone());
        }
        self.graph.subgraphs.push(Subgraph {
            id: id.clone(),
            label: label.clone(),
            nodes: Vec::new(),
            direction: None,
            icon: None,
        });
        self.subgraph_stack.push(self.graph.subgraphs.len() - 1);
        self.composite_stack.push(CompositeContext {
            subgraph_idx: self.graph.subgraphs.len() - 1,
            regions: vec![Vec::new()],
            current_region: 0,
            has_separator: false,
        });

        if !tail.is_empty() {
            if let Some(close_idx) = tail.find('}') {
                let body = tail[..close_idx].trim();
                let after = tail[close_idx + 1..].trim();
                if !after.is_empty() {
                    pending.push_front(after.to_string());
                }
                pending.push_front("}".to_string());
                if !body.is_empty() {
                    pending.push_front(body.to_string());
                }
            } else {
                pending.push_front(tail);
            }
        }
    }

    /// `state "Label" as X`.
    pub(super) fn add_alias_state(
        &mut self,
        id: String,
        label: String,
        classes: Vec<String>,
        state_shape: Option<crate::ir::NodeShape>,
        label_override: &Option<String>,
    ) {
        let label = label_override.clone().unwrap_or(label);
        self.labels.insert(id.clone(), label);
        self.graph.ensure_node(
            &id,
            Some(state_display_label(&id, &self.labels, &self.descriptions)),
            state_shape.or(Some(crate::ir::NodeShape::RoundRect)),
        );
        apply_node_classes(&mut self.graph, &id, &classes);
        add_node_to_subgraphs(&mut self.graph, &self.subgraph_stack, &id);
        record_region_node(&mut self.composite_stack, &id);
    }

    /// `A --> B : label`: ensures both ends (handling `[*]` per scope) and pushes the edge.
    pub(super) fn add_transition(
        &mut self,
        left: String,
        meta: EdgeMeta,
        right: String,
        label: Option<String>,
    ) {
        // Determine current scope for start/end state tracking
        let scope = self
            .subgraph_stack
            .last()
            .and_then(|&idx| self.graph.subgraphs.get(idx))
            .and_then(|sub| sub.id.clone())
            .unwrap_or_else(|| "root".to_string());
        // Concurrent regions ('--') get their own [*] scope so each
        // region keeps an independent start/end pseudostate instead
        // of merging into one shared fork/join node.
        let scope = match self.composite_stack.last() {
            Some(ctx) if ctx.current_region > 0 => {
                format!("{}::r{}", scope, ctx.current_region)
            }
            _ => scope,
        };
        let (left_token, left_classes) = split_inline_classes(&left);
        let (right_token, right_classes) = split_inline_classes(&right);
        let (left_id, left_shape, left_label_override) = normalize_state_token(
            &left_token,
            true,
            &mut self.start_states,
            &mut self.end_states,
            &scope,
        );
        let (right_id, right_shape, right_label_override) = normalize_state_token(
            &right_token,
            false,
            &mut self.start_states,
            &mut self.end_states,
            &scope,
        );

        let left_label = left_label_override
            .or_else(|| state_display_label_option(&left_id, &self.labels, &self.descriptions));
        let right_label = right_label_override
            .or_else(|| state_display_label_option(&right_id, &self.labels, &self.descriptions));
        let left_shape = if left_shape == crate::ir::NodeShape::RoundRect
            && self.graph.nodes.contains_key(&left_id)
        {
            None
        } else {
            Some(left_shape)
        };
        let right_shape = if right_shape == crate::ir::NodeShape::RoundRect
            && self.graph.nodes.contains_key(&right_id)
        {
            None
        } else {
            Some(right_shape)
        };
        self.graph.ensure_node(&left_id, left_label, left_shape);
        self.graph.ensure_node(&right_id, right_label, right_shape);
        apply_node_classes(&mut self.graph, &left_id, &left_classes);
        apply_node_classes(&mut self.graph, &right_id, &right_classes);
        add_node_to_subgraphs(&mut self.graph, &self.subgraph_stack, &left_id);
        add_node_to_subgraphs(&mut self.graph, &self.subgraph_stack, &right_id);
        record_region_node(&mut self.composite_stack, &left_id);
        record_region_node(&mut self.composite_stack, &right_id);
        self.graph.edges.push(crate::ir::Edge {
            id: None,
            from: left_id,
            to: right_id,
            label,
            start_label: None,
            end_label: None,
            directed: meta.directed,
            arrow_start: meta.arrow_start,
            arrow_end: meta.arrow_end,
            arrow_start_kind: meta.arrow_start_kind,
            arrow_end_kind: meta.arrow_end_kind,
            start_decoration: meta.start_decoration,
            end_decoration: meta.end_decoration,
            style: meta.style,
        });
    }

    /// `X : description`.
    pub(super) fn add_description(
        &mut self,
        id: String,
        label: String,
        classes: Vec<String>,
        state_shape: Option<crate::ir::NodeShape>,
        label_override: &Option<String>,
    ) {
        let label = label_override.clone().unwrap_or(label);
        self.descriptions.entry(id.clone()).or_default().push(label);
        self.graph.ensure_node(
            &id,
            Some(state_display_label(&id, &self.labels, &self.descriptions)),
            state_shape.or(Some(crate::ir::NodeShape::RoundRect)),
        );
        apply_node_classes(&mut self.graph, &id, &classes);
        add_node_to_subgraphs(&mut self.graph, &self.subgraph_stack, &id);
        record_region_node(&mut self.composite_stack, &id);
    }

    /// `note left of X : text`, or the start of a block-form note.
    pub(super) fn add_note(
        &mut self,
        position: crate::ir::StateNotePosition,
        target_raw: String,
        label: Option<String>,
    ) {
        match label {
            Some(label) => self.commit_state_note(position, &target_raw, label),
            // Block form: collect body lines until `end note`.
            None => self.pending_note = Some((position, target_raw, Vec::new())),
        }
    }

    /// `state X`.
    pub(super) fn add_simple_state(
        &mut self,
        id: String,
        classes: Vec<String>,
        state_shape: Option<crate::ir::NodeShape>,
        label_override: &Option<String>,
    ) {
        if let Some(label) = label_override.clone() {
            self.labels.insert(id.clone(), label);
        }
        self.graph.ensure_node(
            &id,
            state_display_label_option(&id, &self.labels, &self.descriptions),
            state_shape.or(Some(crate::ir::NodeShape::RoundRect)),
        );
        apply_node_classes(&mut self.graph, &id, &classes);
        add_node_to_subgraphs(&mut self.graph, &self.subgraph_stack, &id);
        record_region_node(&mut self.composite_stack, &id);
    }

    /// Commits a block-form note still open at end of input.
    pub(super) fn flush_pending_note(&mut self) {
        if let Some((position, target_raw, note_lines)) = self.pending_note.take() {
            self.commit_state_note(position, &target_raw, note_lines.join("\n"));
        }
    }

    /// Converts scoped `[*]` fan-out/fan-in nodes into fork/join bars.
    pub(super) fn mark_fork_join_nodes(&mut self) {
        let mut outgoing_counts: HashMap<&str, usize> = HashMap::new();
        let mut incoming_counts: HashMap<&str, usize> = HashMap::new();
        for edge in &self.graph.edges {
            *outgoing_counts.entry(edge.from.as_str()).or_insert(0) += 1;
            *incoming_counts.entry(edge.to.as_str()).or_insert(0) += 1;
        }
        let fork_ids: Vec<String> = self
            .start_states
            .iter()
            .filter_map(|(scope, id)| {
                if scope == "root" {
                    return None;
                }
                if outgoing_counts.get(id.as_str()).copied().unwrap_or(0) > 1 {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();
        let join_ids: Vec<String> = self
            .end_states
            .iter()
            .filter_map(|(scope, id)| {
                if scope == "root" {
                    return None;
                }
                if incoming_counts.get(id.as_str()).copied().unwrap_or(0) > 1 {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();
        for id in fork_ids.into_iter().chain(join_ids) {
            if let Some(node) = self.graph.nodes.get_mut(&id) {
                node.shape = crate::ir::NodeShape::ForkJoin;
                node.label.clear();
            }
        }
    }
}
