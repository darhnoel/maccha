use super::graph_syntax::{
    EdgeMeta, parse_class_def, parse_class_line, parse_direction_line, parse_style_line,
    split_inline_classes, split_statements,
};
use super::{ParseOutput, preprocess_input, split_label, strip_quotes};
use crate::ir::{DiagramKind, Graph};
use anyhow::Result;
use builder::StateBuilder;
use std::collections::{HashMap, VecDeque};

mod builder;

fn parse_state_alias_line(line: &str) -> Option<(String, String, Vec<String>)> {
    let trimmed = line.trim();
    if !trimmed.starts_with("state ") {
        return None;
    }
    if trimmed.contains('{') {
        return None;
    }
    let rest = trimmed.trim_start_matches("state ").trim();
    if !rest.starts_with('"') {
        return None;
    }
    let end_quote = rest[1..].find('"')? + 1;
    let label = rest[1..end_quote].to_string();
    let remaining = rest[end_quote + 1..].trim();
    if !remaining.to_ascii_lowercase().starts_with("as ") {
        return None;
    }
    let id = remaining[3..].trim();
    let (id, classes) = parse_state_id_with_classes(id);
    if id.is_empty() {
        return None;
    }
    Some((id, label, classes))
}

fn parse_state_stereotype(line: &str) -> (String, Option<crate::ir::NodeShape>, Option<String>) {
    let trimmed = line.trim();
    if !trimmed.starts_with("state ") {
        return (trimmed.to_string(), None, None);
    }
    let Some(start) = trimmed.find("<<") else {
        return (trimmed.to_string(), None, None);
    };
    let Some(end) = trimmed[start + 2..].find(">>") else {
        return (trimmed.to_string(), None, None);
    };
    let stereo_raw = &trimmed[start + 2..start + 2 + end];
    let stereo = stereo_raw.trim().to_ascii_lowercase();

    let before = trimmed[..start].trim_end();
    let after = trimmed[start + 2 + end + 2..].trim_start();
    let cleaned = if after.is_empty() {
        before.to_string()
    } else if before.is_empty() {
        after.to_string()
    } else {
        format!("{before} {after}")
    };

    let (shape, label_override) = match stereo.as_str() {
        "choice" => (Some(crate::ir::NodeShape::Diamond), None),
        "fork" | "join" => (Some(crate::ir::NodeShape::ForkJoin), Some(String::new())),
        _ => (None, None),
    };

    (cleaned, shape, label_override)
}

fn parse_state_description_line(line: &str) -> Option<(String, String, Vec<String>)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.to_ascii_lowercase().starts_with("note ") {
        return None;
    }
    let rest = if trimmed.starts_with("state ") {
        trimmed[6..].trim()
    } else {
        trimmed
    };
    if rest.to_ascii_lowercase().contains(" as ") {
        return None;
    }
    let mut sep = None;
    let bytes = rest.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b':' {
            if idx + 2 < bytes.len() && bytes[idx + 1] == b':' && bytes[idx + 2] == b':' {
                idx += 3;
                continue;
            }
            sep = Some(idx);
            break;
        }
        idx += 1;
    }
    let sep = sep?;
    let (id_part, desc_part) = rest.split_at(sep);
    let desc_part = desc_part.get(1..).unwrap_or("");
    let (id, classes) = parse_state_id_with_classes(id_part.trim());
    let desc = strip_quotes(desc_part.trim());
    if id.is_empty() || desc.is_empty() {
        return None;
    }
    Some((id, desc, classes))
}

fn state_display_label(
    id: &str,
    labels: &HashMap<String, String>,
    descriptions: &HashMap<String, Vec<String>>,
) -> String {
    let title = labels.get(id).map(String::as_str).unwrap_or(id);
    let Some(descriptions) = descriptions.get(id) else {
        return title.to_string();
    };
    if descriptions.is_empty() {
        return title.to_string();
    }

    let mut label = String::with_capacity(
        title.len() + descriptions.iter().map(String::len).sum::<usize>() + descriptions.len() + 4,
    );
    label.push_str(title);
    label.push_str("\n---");
    for description in descriptions {
        label.push('\n');
        label.push_str(description);
    }
    label
}

fn state_display_label_option(
    id: &str,
    labels: &HashMap<String, String>,
    descriptions: &HashMap<String, Vec<String>>,
) -> Option<String> {
    if labels.contains_key(id) || descriptions.contains_key(id) {
        Some(state_display_label(id, labels, descriptions))
    } else {
        None
    }
}

fn parse_state_id_with_classes(input: &str) -> (String, Vec<String>) {
    let (base, classes) = split_inline_classes(input);
    (strip_quotes(base.trim()), classes)
}

/// Parses a `note left of X` / `note right of X` line.
///
/// Returns the note position, raw target text, and the inline label when the
/// line uses the inline `: text` form. A `None` label indicates the block
/// form header (`note right of X` ... `end note`), whose body lines are
/// collected by the caller until the closing `end note`.
fn parse_state_note(line: &str) -> Option<(crate::ir::StateNotePosition, String, Option<String>)> {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("note ") {
        return None;
    }
    let rest = trimmed[4..].trim();
    let lower_rest = rest.to_ascii_lowercase();
    let (position, targets_part) = if lower_rest.starts_with("right of ") {
        (crate::ir::StateNotePosition::RightOf, rest[9..].trim())
    } else if lower_rest.starts_with("left of ") {
        (crate::ir::StateNotePosition::LeftOf, rest[8..].trim())
    } else {
        return None;
    };
    match targets_part.split_once(':') {
        Some((target, label)) => {
            let target = target.trim();
            let label = label.trim();
            if target.is_empty() || label.is_empty() {
                return None;
            }
            Some((position, target.to_string(), Some(label.to_string())))
        }
        None => {
            let target = targets_part.trim();
            if target.is_empty() {
                return None;
            }
            Some((position, target.to_string(), None))
        }
    }
}

fn parse_state_transition(line: &str) -> Option<(String, EdgeMeta, String, Option<String>)> {
    let tokens = ["<-->", "<--", "-->", "<->", "->", "<-", "..>", "<.."];
    for token in tokens {
        if let Some(pos) = line.find(token) {
            let left = line[..pos].trim();
            let right_part = line[pos + token.len()..].trim();
            if left.is_empty() || right_part.is_empty() {
                continue;
            }
            let (right, label) = split_label(right_part);
            let meta = edge_meta_from_state_token(token);
            return Some((left.to_string(), meta, right.to_string(), label));
        }
    }
    None
}

fn edge_meta_from_state_token(token: &str) -> EdgeMeta {
    let arrow_start = token.contains('<');
    let arrow_end = token.contains('>');
    let directed = arrow_start || arrow_end;
    let style = if token.contains("..") {
        crate::ir::EdgeStyle::Dotted
    } else {
        crate::ir::EdgeStyle::Solid
    };
    EdgeMeta {
        directed,
        arrow_start,
        arrow_end,
        arrow_start_kind: None,
        arrow_end_kind: None,
        start_decoration: None,
        end_decoration: None,
        style,
    }
}

fn normalize_state_token(
    token: &str,
    is_start: bool,
    start_states: &mut HashMap<String, String>,
    end_states: &mut HashMap<String, String>,
    scope: &str,
) -> (String, crate::ir::NodeShape, Option<String>) {
    let trimmed = token.trim();
    if trimmed == "[*]" || trimmed == "*" {
        let (id, shape) = if is_start {
            // Start states are shared per scope. This lets fan-out/fan-in
            // patterns be recognized and rendered as fork/join bars.
            let id = start_states
                .entry(scope.to_string())
                .or_insert_with(|| format!("__start_{}__", scope))
                .clone();
            (id, crate::ir::NodeShape::Circle)
        } else {
            // End states are shared per scope - all X --> [*] in same scope go to same node
            let id = end_states
                .entry(scope.to_string())
                .or_insert_with(|| format!("__end_{}__", scope))
                .clone();
            (id, crate::ir::NodeShape::DoubleCircle)
        };
        return (id, shape, Some(String::new()));
    }
    (strip_quotes(trimmed), crate::ir::NodeShape::RoundRect, None)
}

fn parse_state_simple(line: &str) -> Option<(String, Vec<String>)> {
    let trimmed = line.trim();
    if !trimmed.starts_with("state ") {
        return None;
    }
    if trimmed.contains('{') {
        return None;
    }
    let mut rest = trimmed.trim_start_matches("state ").trim();
    if rest.to_ascii_lowercase().contains(" as ") {
        return None;
    }
    if let Some(idx) = rest.find('{') {
        rest = rest[..idx].trim();
    }
    if rest.is_empty() {
        return None;
    }
    let (id, classes) = parse_state_id_with_classes(rest);
    if id.is_empty() {
        return None;
    }
    Some((id, classes))
}

fn parse_state_container_header(line: &str) -> Option<(Option<String>, String, String)> {
    let trimmed = line.trim();
    if !trimmed.starts_with("state ") {
        return None;
    }
    let brace_idx = trimmed.find('{')?;
    let head = trimmed[..brace_idx].trim();
    let tail = trimmed[brace_idx + 1..].trim().to_string();

    let rest = head.trim_start_matches("state ").trim();
    if rest.is_empty() {
        return None;
    }

    if rest.starts_with('"') {
        let end_quote = rest[1..].find('"')? + 1;
        let label = rest[1..end_quote].to_string();
        let remaining = rest[end_quote + 1..].trim();
        if remaining.to_ascii_lowercase().starts_with("as ") {
            let id = remaining[3..].trim();
            if id.is_empty() {
                return None;
            }
            return Some((Some(id.to_string()), label, tail));
        }
        return Some((None, label, tail));
    }

    let lower = rest.to_ascii_lowercase();
    if let Some(as_idx) = lower.find(" as ") {
        let id_part = rest[..as_idx].trim();
        let label_part = rest[as_idx + 4..].trim();
        if id_part.is_empty() || label_part.is_empty() {
            return None;
        }
        let id = strip_quotes(id_part);
        let label = strip_quotes(label_part);
        return Some((Some(id), label, tail));
    }

    let id = strip_quotes(rest);
    Some((Some(id.clone()), id, tail))
}

pub(super) fn parse_state_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::State;
    let (lines, init_config) = preprocess_input(input)?;

    let mut st = StateBuilder::new(graph);
    let mut pending: VecDeque<String> = lines.into();

    while let Some(raw_line) = pending.pop_front() {
        for raw_statement in split_statements(&raw_line) {
            let raw_line = raw_statement.trim();
            if raw_line.is_empty() {
                continue;
            }
            // Inside a block-form note, collect raw body lines until `end note`.
            if let Some((position, target_raw, note_lines)) = st.pending_note.take() {
                st.collect_note_line(raw_line, position, target_raw, note_lines);
                continue;
            }
            let (line, state_shape, label_override) = parse_state_stereotype(raw_line);
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("statediagram") {
                continue;
            }

            if let Some(direction) = parse_direction_line(line) {
                st.graph.direction = direction;
                continue;
            }

            if line.starts_with("classDef") {
                parse_class_def(line, &mut st.graph);
                continue;
            }

            if line.starts_with("class ") {
                parse_class_line(line, &mut st.graph);
                continue;
            }

            if line.starts_with("style ") {
                parse_style_line(line, &mut st.graph);
                continue;
            }

            if line == "}" {
                st.close_composite();
                continue;
            }

            if line == "--" {
                st.start_region();
                continue;
            }

            if let Some((id, label, tail)) = parse_state_container_header(line) {
                st.open_composite(id, label, tail, &mut pending);
                continue;
            }

            if let Some((id, label, classes)) = parse_state_alias_line(line) {
                st.add_alias_state(id, label, classes, state_shape, &label_override);
                continue;
            }

            if let Some((left, meta, right, label)) = parse_state_transition(line) {
                st.add_transition(left, meta, right, label);
                continue;
            }

            if let Some((id, label, classes)) = parse_state_description_line(line) {
                st.add_description(id, label, classes, state_shape, &label_override);
                continue;
            }

            if let Some((position, target_raw, label)) = parse_state_note(line) {
                st.add_note(position, target_raw, label);
                continue;
            }

            if let Some((id, classes)) = parse_state_simple(line) {
                st.add_simple_state(id, classes, state_shape, &label_override);
                continue;
            }
        }
    }

    // Unterminated block note at end of input: keep the collected text rather
    // than dropping it silently.
    st.flush_pending_note();

    // Convert scoped [*] fan-out/fan-in nodes into fork/join bars.
    st.mark_fork_join_nodes();

    Ok(ParseOutput {
        graph: st.graph,
        init_config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_state_diagram_basic() {
        let input = "stateDiagram-v2\n[*] --> Idle\nIdle --> Active : start\nstate \"Waiting\" as Wait\nWait --> Active";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::State);
        assert!(parsed.graph.nodes.contains_key("Idle"));
        assert!(parsed.graph.nodes.contains_key("Active"));
        assert!(parsed.graph.nodes.contains_key("Wait"));
        let wait_label = &parsed.graph.nodes.get("Wait").unwrap().label;
        assert_eq!(wait_label, "Waiting");
        assert!(parsed.graph.edges.len() >= 2);
    }

    #[test]
    fn parse_state_description_line() {
        let input = "stateDiagram-v2\nstate Idle : Waiting\nIdle --> Done";
        let parsed = parse_mermaid(input).unwrap();
        let node = parsed.graph.nodes.get("Idle").unwrap();
        assert_eq!(node.label, "Idle\n---\nWaiting");
    }

    #[test]
    fn parse_state_descriptions_preserve_title_and_accumulate() {
        let input = "stateDiagram-v2\nCLOSED --> OPEN : fail\nCLOSED : All DB calls pass through\nCLOSED : Counting consecutive failures";
        let parsed = parse_mermaid(input).unwrap();
        let node = parsed.graph.nodes.get("CLOSED").unwrap();
        assert_eq!(
            node.label,
            "CLOSED\n---\nAll DB calls pass through\nCounting consecutive failures"
        );
    }

    #[test]
    fn parse_state_choice_stereotype() {
        let input = "stateDiagram-v2\nstate Decide <<choice>>\n[*] --> Decide";
        let parsed = parse_mermaid(input).unwrap();
        let node = parsed.graph.nodes.get("Decide").unwrap();
        assert_eq!(node.shape, crate::ir::NodeShape::Diamond);
    }

    #[test]
    fn parse_state_fork_stereotype() {
        let input = "stateDiagram-v2\nstate Fork <<fork>>\n[*] --> Fork";
        let parsed = parse_mermaid(input).unwrap();
        let node = parsed.graph.nodes.get("Fork").unwrap();
        assert_eq!(node.shape, crate::ir::NodeShape::ForkJoin);
        assert!(node.label.trim().is_empty());
    }

    #[test]
    fn parse_state_inline_class() {
        let input = "stateDiagram-v2\nclassDef hot fill:#f00\nstate Idle:::hot";
        let parsed = parse_mermaid(input).unwrap();
        let classes = parsed.graph.node_classes.get("Idle").unwrap();
        assert!(classes.iter().any(|c| c == "hot"));
    }

    #[test]
    fn parse_state_note() {
        let input = "stateDiagram-v2\nstate Idle\nnote right of Idle: waiting";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.state_notes.len(), 1);
        let note = &parsed.graph.state_notes[0];
        assert_eq!(note.target, "Idle");
        assert_eq!(note.label, "waiting");
        assert_eq!(note.position, crate::ir::StateNotePosition::RightOf);
    }

    #[test]
    fn parse_state_note_block_right() {
        let input =
            "stateDiagram-v2\nstate Idle\nnote right of Idle\nfirst line\nsecond line\nend note";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.state_notes.len(), 1);
        let note = &parsed.graph.state_notes[0];
        assert_eq!(note.target, "Idle");
        assert_eq!(note.label, "first line\nsecond line");
        assert_eq!(note.position, crate::ir::StateNotePosition::RightOf);
    }

    #[test]
    fn parse_state_note_block_left() {
        let input = "stateDiagram-v2\nstate Active\nnote left of Active\nonly line\nend note\nActive --> Done";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.state_notes.len(), 1);
        let note = &parsed.graph.state_notes[0];
        assert_eq!(note.target, "Active");
        assert_eq!(note.label, "only line");
        assert_eq!(note.position, crate::ir::StateNotePosition::LeftOf);
        // Statements after `end note` are parsed normally.
        assert_eq!(parsed.graph.edges.len(), 1);
        assert!(parsed.graph.nodes.contains_key("Done"));
    }

    #[test]
    fn parse_state_note_block_body_not_parsed_as_statements() {
        // Body lines that look like transitions or states must stay note text.
        let input = "stateDiagram-v2\nstate Idle\nnote right of Idle\nA --> B\nstate C\nend note";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.state_notes.len(), 1);
        assert_eq!(parsed.graph.state_notes[0].label, "A --> B\nstate C");
        assert!(parsed.graph.edges.is_empty());
        assert!(!parsed.graph.nodes.contains_key("A"));
        assert!(!parsed.graph.nodes.contains_key("C"));
    }

    #[test]
    fn parse_state_note_block_composite_target() {
        let input = "stateDiagram-v2\ndirection LR\nstate Comp {\n[*] --> Inner\n}\nnote right of Comp\nnote body\nend note";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.state_notes.len(), 1);
        let note = &parsed.graph.state_notes[0];
        assert_eq!(note.target, "Comp");
        assert_eq!(note.label, "note body");
        assert_eq!(parsed.graph.direction, crate::ir::Direction::LeftRight);
    }

    #[test]
    fn parse_state_note_block_unterminated_keeps_text() {
        let input = "stateDiagram-v2\nstate Idle\nnote left of Idle\ndangling text";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.state_notes.len(), 1);
        assert_eq!(parsed.graph.state_notes[0].label, "dangling text");
        assert_eq!(
            parsed.graph.state_notes[0].position,
            crate::ir::StateNotePosition::LeftOf
        );
    }
}
