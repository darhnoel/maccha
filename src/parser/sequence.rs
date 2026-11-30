use super::graph_syntax::tokenize_quoted;
use super::{ParseOutput, preprocess_input, split_label, strip_quotes};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;
use std::collections::HashMap;

fn parse_sequence_participant(
    line: &str,
) -> Option<(String, Option<String>, crate::ir::NodeShape)> {
    let lowered = line.to_ascii_lowercase();
    let keywords = [
        ("participant ", crate::ir::NodeShape::ActorBox),
        ("actor ", crate::ir::NodeShape::ActorBox),
        ("boundary ", crate::ir::NodeShape::ActorBox),
        ("control ", crate::ir::NodeShape::ActorBox),
        ("entity ", crate::ir::NodeShape::ActorBox),
        ("database ", crate::ir::NodeShape::Cylinder),
    ];
    let mut rest = None;
    let mut shape = crate::ir::NodeShape::ActorBox;
    for (keyword, keyword_shape) in keywords {
        if lowered.starts_with(keyword) {
            rest = Some(line[keyword.len()..].trim());
            shape = keyword_shape;
            break;
        }
    }
    let rest = rest?;
    if rest.is_empty() {
        return None;
    }

    let lower_rest = rest.to_ascii_lowercase();
    if let Some(as_idx) = lower_rest.find(" as ") {
        let label_part = rest[..as_idx].trim();
        let id_part = rest[as_idx + 4..].trim();
        if id_part.is_empty() {
            return None;
        }
        let id = strip_quotes(label_part);
        let display_label = strip_quotes(id_part);
        return Some((id, Some(display_label), shape));
    }

    if rest.starts_with('"') && rest.ends_with('"') {
        let label = strip_quotes(rest);
        return Some((label.clone(), Some(label), shape));
    }

    Some((strip_quotes(rest), None, shape))
}

fn is_color_token(token: &str) -> bool {
    let lower = token.trim().to_ascii_lowercase();
    lower == "transparent"
        || lower.starts_with('#')
        || lower.starts_with("rgb(")
        || lower.starts_with("rgba(")
        || lower.starts_with("hsl(")
        || lower.starts_with("hsla(")
}

fn parse_sequence_box_line(line: &str) -> Option<(Option<String>, Option<String>)> {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("box") {
        return None;
    }
    let rest = trimmed[3..].trim();
    if rest.is_empty() {
        return Some((None, None));
    }
    let tokens = tokenize_quoted(rest);
    if tokens.is_empty() {
        return Some((None, None));
    }
    let first = tokens[0].clone();
    if first.eq_ignore_ascii_case("transparent") {
        let label = tokens[1..].join(" ");
        let label = if label.trim().is_empty() {
            None
        } else {
            Some(label)
        };
        return Some((None, label));
    }
    let color = if tokens.len() > 1 {
        Some(first.clone())
    } else if is_color_token(&first) {
        Some(first.clone())
    } else {
        None
    };
    let label = if tokens.len() > 1 {
        Some(tokens[1..].join(" "))
    } else if color.is_none() {
        Some(first.clone())
    } else {
        None
    };
    let label = label.filter(|value| !value.trim().is_empty());
    let color = color.filter(|value| !value.eq_ignore_ascii_case("transparent"));
    Some((color, label))
}

pub(super) fn ensure_sequence_node(
    graph: &mut Graph,
    labels: &HashMap<String, String>,
    id: &str,
    shape: Option<crate::ir::NodeShape>,
) {
    let label = labels.get(id).cloned();
    if let Some(shape) = shape {
        graph.ensure_node(id, label, Some(shape));
        return;
    }
    if graph.nodes.contains_key(id) {
        graph.ensure_node(id, label, None);
    } else {
        graph.ensure_node(id, label, Some(crate::ir::NodeShape::ActorBox));
    }
}

fn parse_sequence_message(
    line: &str,
) -> Option<(
    String,
    String,
    Option<String>,
    crate::ir::EdgeStyle,
    Option<crate::ir::SequenceActivationKind>,
)> {
    let tokens = [
        "-->>+", "->>+", "-->+", "->+", "-->>-", "->>-", "-->-", "->-", "<--+", "<-+", "<--", "<-",
        "-->>", "->>", "-->", "->",
    ];
    for token in tokens {
        if let Some(pos) = line.find(token) {
            let left = line[..pos].trim();
            let right_part = line[pos + token.len()..].trim();
            if left.is_empty() || right_part.is_empty() {
                continue;
            }
            let (right, label) = split_label(right_part);
            let mut from = left.to_string();
            let mut to = right.to_string();
            if token.starts_with('<') {
                std::mem::swap(&mut from, &mut to);
            }
            let trimmed = token.trim_start_matches('<').trim_end_matches(['+', '-']);
            let style = if trimmed.starts_with("--") {
                crate::ir::EdgeStyle::Dotted
            } else {
                crate::ir::EdgeStyle::Solid
            };
            let activation = if token.ends_with('+') {
                Some(crate::ir::SequenceActivationKind::Activate)
            } else if token.ends_with('-') {
                Some(crate::ir::SequenceActivationKind::Deactivate)
            } else {
                None
            };
            return Some((from, to, label, style, activation));
        }
    }
    None
}

fn parse_sequence_note(
    line: &str,
) -> Option<(crate::ir::SequenceNotePosition, Vec<String>, String)> {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("note ") {
        return None;
    }
    let rest = trimmed[4..].trim();
    let lower_rest = rest.to_ascii_lowercase();
    let (position, targets_part) = if lower_rest.starts_with("left of ") {
        (crate::ir::SequenceNotePosition::LeftOf, rest[8..].trim())
    } else if lower_rest.starts_with("right of ") {
        (crate::ir::SequenceNotePosition::RightOf, rest[9..].trim())
    } else if lower_rest.starts_with("over ") {
        (crate::ir::SequenceNotePosition::Over, rest[5..].trim())
    } else {
        return None;
    };

    let (targets, label) = targets_part.split_once(':')?;
    let label = label.trim();
    if label.is_empty() {
        return None;
    }
    let participants = targets
        .split(',')
        .map(|part| strip_quotes(part.trim()))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if participants.is_empty() {
        return None;
    }

    Some((position, participants, label.to_string()))
}

/// The state `parse_sequence_diagram` builds up line by line.
struct SequenceParser {
    graph: Graph,
    labels: HashMap<String, String>,
    order: Vec<String>,
    open_frames: Vec<crate::ir::SequenceFrame>,
    frames: Vec<crate::ir::SequenceFrame>,
    open_boxes: Vec<crate::ir::SequenceBox>,
}

impl SequenceParser {
    /// Registers a declared participant (and adds it to the open box).
    fn add_participant(&mut self, id: String, label: Option<String>, shape: crate::ir::NodeShape) {
        if !self.order.contains(&id) {
            self.order.push(id.clone());
        }
        if let Some(label) = label.clone() {
            self.labels.insert(id.clone(), label);
        }
        ensure_sequence_node(&mut self.graph, &self.labels, &id, Some(shape));
        if let Some(box_ctx) = self.open_boxes.last_mut()
            && !box_ctx.participants.contains(&id)
        {
            box_ctx.participants.push(id.clone());
        }
    }

    /// Opens a `box` that collects the participants declared inside it.
    fn open_box(&mut self, color: Option<String>, label: Option<String>) {
        self.open_boxes.push(crate::ir::SequenceBox {
            label,
            color,
            participants: Vec::new(),
        });
    }

    /// Opens an `alt`/`opt`/`loop`/`par`/`rect`/`critical`/`break` frame.
    fn open_frame(&mut self, line: &str, lower: &str) {
        let (kind, offset) = if lower.starts_with("opt") {
            (crate::ir::SequenceFrameKind::Opt, 3)
        } else if lower.starts_with("loop") {
            (crate::ir::SequenceFrameKind::Loop, 4)
        } else if lower.starts_with("par") {
            (crate::ir::SequenceFrameKind::Par, 3)
        } else if lower.starts_with("rect") {
            (crate::ir::SequenceFrameKind::Rect, 4)
        } else if lower.starts_with("critical") {
            (crate::ir::SequenceFrameKind::Critical, 8)
        } else if lower.starts_with("break") {
            (crate::ir::SequenceFrameKind::Break, 5)
        } else {
            (crate::ir::SequenceFrameKind::Alt, 3)
        };
        let label = line.get(offset..).map(str::trim).unwrap_or_default();
        let label = if label.is_empty() {
            None
        } else {
            Some(strip_quotes(label))
        };
        let start_idx = self.graph.edges.len();
        self.open_frames.push(crate::ir::SequenceFrame {
            kind,
            sections: vec![crate::ir::SequenceFrameSection {
                label,
                start_idx,
                end_idx: start_idx,
            }],
            start_idx,
            end_idx: start_idx,
        });
    }

    /// `else`: starts a new section of the innermost open frame.
    fn split_frame_on_else(&mut self, line: &str) {
        if let Some(frame) = self.open_frames.last_mut() {
            let split_idx = self.graph.edges.len();
            if let Some(last) = frame.sections.last_mut() {
                last.end_idx = split_idx;
            }
            let label = line.get(4..).map(str::trim).unwrap_or_default();
            let label = if label.is_empty() {
                None
            } else {
                Some(strip_quotes(label))
            };
            frame.sections.push(crate::ir::SequenceFrameSection {
                label,
                start_idx: split_idx,
                end_idx: split_idx,
            });
        }
    }

    /// `and`: starts a new section of the innermost open frame when it is a `par`.
    fn split_frame_on_and(&mut self, line: &str) {
        if let Some(frame) = self.open_frames.last_mut()
            && frame.kind == crate::ir::SequenceFrameKind::Par
        {
            let split_idx = self.graph.edges.len();
            if let Some(last) = frame.sections.last_mut() {
                last.end_idx = split_idx;
            }
            let label = line.get(3..).map(str::trim).unwrap_or_default();
            let label = if label.is_empty() {
                None
            } else {
                Some(strip_quotes(label))
            };
            frame.sections.push(crate::ir::SequenceFrameSection {
                label,
                start_idx: split_idx,
                end_idx: split_idx,
            });
        }
    }

    /// `option`: starts a new section of the innermost open frame when it is a `critical`.
    fn split_frame_on_option(&mut self, line: &str) {
        if let Some(frame) = self.open_frames.last_mut()
            && frame.kind == crate::ir::SequenceFrameKind::Critical
        {
            let split_idx = self.graph.edges.len();
            if let Some(last) = frame.sections.last_mut() {
                last.end_idx = split_idx;
            }
            let label = line.get(6..).map(str::trim).unwrap_or_default();
            let label = if label.is_empty() {
                None
            } else {
                Some(strip_quotes(label))
            };
            frame.sections.push(crate::ir::SequenceFrameSection {
                label,
                start_idx: split_idx,
                end_idx: split_idx,
            });
        }
    }

    /// `end`: closes the innermost open frame, else the innermost open box.
    fn close_frame_or_box(&mut self) {
        if let Some(mut frame) = self.open_frames.pop() {
            let end_idx = self.graph.edges.len();
            if let Some(last) = frame.sections.last_mut() {
                last.end_idx = end_idx;
            }
            frame.end_idx = end_idx;
            self.frames.push(frame);
        } else if let Some(seq_box) = self.open_boxes.pop() {
            self.graph.sequence_boxes.push(seq_box);
        }
    }

    /// Records a note and ensures its participants exist.
    fn add_note(
        &mut self,
        position: crate::ir::SequenceNotePosition,
        participants: Vec<String>,
        label: String,
    ) {
        for id in &participants {
            if !self.order.contains(id) {
                self.order.push(id.clone());
            }
            ensure_sequence_node(&mut self.graph, &self.labels, id, None);
        }
        self.graph.sequence_notes.push(crate::ir::SequenceNote {
            position,
            participants,
            label,
            index: self.graph.edges.len(),
        });
    }

    /// `activate <id>`.
    fn add_activate(&mut self, line: &str) {
        let id = line[9..].trim();
        if !id.is_empty() {
            let id = strip_quotes(id);
            if !self.order.contains(&id) {
                self.order.push(id.clone());
            }
            ensure_sequence_node(&mut self.graph, &self.labels, &id, None);
            self.graph
                .sequence_activations
                .push(crate::ir::SequenceActivation {
                    participant: id,
                    index: self.graph.edges.len(),
                    kind: crate::ir::SequenceActivationKind::Activate,
                });
        }
    }

    /// `deactivate <id>`.
    fn add_deactivate(&mut self, line: &str) {
        let id = line[11..].trim();
        if !id.is_empty() {
            let id = strip_quotes(id);
            if !self.order.contains(&id) {
                self.order.push(id.clone());
            }
            ensure_sequence_node(&mut self.graph, &self.labels, &id, None);
            self.graph
                .sequence_activations
                .push(crate::ir::SequenceActivation {
                    participant: id,
                    index: self.graph.edges.len(),
                    kind: crate::ir::SequenceActivationKind::Deactivate,
                });
        }
    }

    /// `autonumber [off|stop|disable|<start>]`.
    fn set_autonumber(&mut self, line: &str) {
        let parts = line.split_whitespace().collect::<Vec<_>>();
        if parts.len() >= 2 {
            let token = parts[1].to_ascii_lowercase();
            if token == "off" || token == "stop" || token == "disable" {
                self.graph.sequence_autonumber = None;
            } else if let Ok(start) = parts[1].parse::<usize>() {
                self.graph.sequence_autonumber = Some(start);
            } else {
                self.graph.sequence_autonumber = Some(1);
            }
        } else {
            self.graph.sequence_autonumber = Some(1);
        }
    }

    /// Pushes a message edge and its `+`/`-` activation shorthand.
    fn add_message(
        &mut self,
        from: String,
        to: String,
        label: Option<String>,
        style: crate::ir::EdgeStyle,
        activation: Option<crate::ir::SequenceActivationKind>,
    ) {
        if !self.order.contains(&from) {
            self.order.push(from.clone());
        }
        if !self.order.contains(&to) {
            self.order.push(to.clone());
        }
        ensure_sequence_node(&mut self.graph, &self.labels, &from, None);
        ensure_sequence_node(&mut self.graph, &self.labels, &to, None);
        self.graph.edges.push(crate::ir::Edge {
            id: None,
            from,
            to,
            label,
            start_label: None,
            end_label: None,
            directed: true,
            arrow_start: false,
            arrow_end: true,
            arrow_start_kind: None,
            arrow_end_kind: None,
            start_decoration: None,
            end_decoration: None,
            style,
        });
        if let Some(kind) = activation
            && let Some(last) = self.graph.edges.len().checked_sub(1)
        {
            let participant = self.graph.edges[last].to.clone();
            self.graph
                .sequence_activations
                .push(crate::ir::SequenceActivation {
                    participant,
                    index: last,
                    kind,
                });
        }
    }

    /// Closes unterminated frames and boxes and stores the collected participants and frames.
    fn finish(mut self) -> Graph {
        while let Some(mut frame) = self.open_frames.pop() {
            let end_idx = self.graph.edges.len();
            if let Some(last) = frame.sections.last_mut() {
                last.end_idx = end_idx;
            }
            frame.end_idx = end_idx;
            self.frames.push(frame);
        }
        while let Some(seq_box) = self.open_boxes.pop() {
            self.graph.sequence_boxes.push(seq_box);
        }

        self.graph.sequence_participants = self.order;
        self.graph.sequence_frames = self.frames;
        self.graph
    }
}

pub(super) fn parse_sequence_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Sequence;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;

    let mut parser = SequenceParser {
        graph,
        labels: HashMap::new(),
        order: Vec::new(),
        open_frames: Vec::new(),
        frames: Vec::new(),
        open_boxes: Vec::new(),
    };

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("sequencediagram") {
            continue;
        }
        if let Some((id, label, shape)) = parse_sequence_participant(line) {
            parser.add_participant(id, label, shape);
            continue;
        }

        if let Some((color, label)) = parse_sequence_box_line(line) {
            parser.open_box(color, label);
            continue;
        }

        if lower == "alt"
            || lower.starts_with("alt ")
            || lower == "opt"
            || lower.starts_with("opt ")
            || lower == "loop"
            || lower.starts_with("loop ")
            || lower == "par"
            || lower.starts_with("par ")
            || lower == "rect"
            || lower.starts_with("rect ")
            || lower == "critical"
            || lower.starts_with("critical ")
            || lower == "break"
            || lower.starts_with("break ")
        {
            parser.open_frame(line, &lower);
            continue;
        }

        if lower == "else" || lower.starts_with("else ") {
            parser.split_frame_on_else(line);
            continue;
        }

        if lower == "and" || lower.starts_with("and ") {
            parser.split_frame_on_and(line);
            continue;
        }

        if lower == "option" || lower.starts_with("option ") {
            parser.split_frame_on_option(line);
            continue;
        }

        if lower == "end" {
            parser.close_frame_or_box();
            continue;
        }

        if let Some((position, participants, label)) = parse_sequence_note(line) {
            parser.add_note(position, participants, label);
            continue;
        }

        if lower.starts_with("activate ") {
            parser.add_activate(line);
            continue;
        }
        if lower.starts_with("deactivate ") {
            parser.add_deactivate(line);
            continue;
        }
        if lower.starts_with("autonumber") {
            parser.set_autonumber(line);
            continue;
        }

        if let Some((from, to, label, style, activation)) = parse_sequence_message(line) {
            parser.add_message(from, to, label, style, activation);
        }
    }

    let graph = parser.finish();
    Ok(ParseOutput { graph, init_config })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_sequence_diagram_basic() {
        let input = "sequenceDiagram\nparticipant A as Alice\nparticipant Bob\nA->>Bob: Hello\nBob-->>A: Hi";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Sequence);
        assert_eq!(parsed.graph.sequence_participants.len(), 2);
        assert_eq!(parsed.graph.sequence_participants[0], "A");
        assert_eq!(parsed.graph.sequence_participants[1], "Bob");
        // Verify the display label is "Alice" (right side of "as")
        let node = parsed.graph.nodes.get("A").unwrap();
        assert_eq!(node.label, "Alice");
        assert_eq!(parsed.graph.edges.len(), 2);
        assert_eq!(parsed.graph.edges[1].style, crate::ir::EdgeStyle::Dotted);
    }

    #[test]
    fn parse_sequence_database_participant() {
        let input = "sequenceDiagram\ndatabase DB\nDB->>DB: ping";
        let parsed = parse_mermaid(input).unwrap();
        let node = parsed.graph.nodes.get("DB").unwrap();
        assert_eq!(node.shape, crate::ir::NodeShape::Cylinder);
    }

    #[test]
    fn parse_sequence_autonumber_off() {
        let input = "sequenceDiagram\nautonumber off\nA->>B: ping";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.sequence_autonumber.is_none());
    }

    #[test]
    fn parse_sequence_alt_sections() {
        let input = "sequenceDiagram\nA->>B: req\nalt ok\nB-->>A: yes\nelse bad\nB-->>A: no\nend";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Sequence);
        assert_eq!(parsed.graph.edges.len(), 3);
        assert_eq!(parsed.graph.sequence_frames.len(), 1);
        let frame = &parsed.graph.sequence_frames[0];
        assert_eq!(frame.sections.len(), 2);
        assert_eq!(frame.sections[0].label.as_deref(), Some("ok"));
        assert_eq!(frame.sections[0].start_idx, 1);
        assert_eq!(frame.sections[0].end_idx, 2);
        assert_eq!(frame.sections[1].label.as_deref(), Some("bad"));
        assert_eq!(frame.sections[1].start_idx, 2);
        assert_eq!(frame.sections[1].end_idx, 3);
    }

    #[test]
    fn parse_sequence_par_sections() {
        let input =
            "sequenceDiagram\nA->>B: req\npar first\nB-->>A: yes\nand second\nB-->>A: no\nend";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.sequence_frames.len(), 1);
        let frame = &parsed.graph.sequence_frames[0];
        assert_eq!(frame.kind, crate::ir::SequenceFrameKind::Par);
        assert_eq!(frame.sections.len(), 2);
        assert_eq!(frame.sections[0].label.as_deref(), Some("first"));
        assert_eq!(frame.sections[1].label.as_deref(), Some("second"));
    }

    #[test]
    fn parse_sequence_critical_sections() {
        let input =
            "sequenceDiagram\nA->>B: req\ncritical ok\nB-->>A: yes\noption fail\nB-->>A: no\nend";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.sequence_frames.len(), 1);
        let frame = &parsed.graph.sequence_frames[0];
        assert_eq!(frame.kind, crate::ir::SequenceFrameKind::Critical);
        assert_eq!(frame.sections.len(), 2);
        assert_eq!(frame.sections[0].label.as_deref(), Some("ok"));
        assert_eq!(frame.sections[1].label.as_deref(), Some("fail"));
    }

    #[test]
    fn parse_sequence_box() {
        let input = "sequenceDiagram\nbox Aqua Group\nparticipant A\nparticipant B\nend";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.sequence_boxes.len(), 1);
        let seq_box = &parsed.graph.sequence_boxes[0];
        assert_eq!(seq_box.color.as_deref(), Some("Aqua"));
        assert_eq!(seq_box.label.as_deref(), Some("Group"));
        assert_eq!(seq_box.participants.len(), 2);
        assert!(seq_box.participants.iter().any(|id| id == "A"));
        assert!(seq_box.participants.iter().any(|id| id == "B"));
    }

    #[test]
    fn parse_sequence_notes() {
        let input = "sequenceDiagram\nparticipant Alice\nparticipant Bob\nAlice->>Bob: Hello\nNote over Alice,Bob: ping\nBob-->>Alice: Hi\nNote right of Bob: done";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.sequence_notes.len(), 2);
        let first = &parsed.graph.sequence_notes[0];
        assert_eq!(first.index, 1);
        assert_eq!(first.label, "ping");
        assert_eq!(first.position, crate::ir::SequenceNotePosition::Over);
        let second = &parsed.graph.sequence_notes[1];
        assert_eq!(second.index, 2);
        assert_eq!(second.label, "done");
        assert_eq!(second.position, crate::ir::SequenceNotePosition::RightOf);
    }
}
