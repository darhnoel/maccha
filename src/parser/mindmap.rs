use super::graph_syntax::{apply_node_classes, split_inline_classes};
use super::{ParseOutput, count_indent, preprocess_input_keep_indent, strip_quotes};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;
use std::collections::HashMap;

pub(super) fn parse_mindmap_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Mindmap;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input_keep_indent(input)?;
    let mut stack: Vec<String> = Vec::new();
    let mut base_indent: Option<usize> = None;
    let mut node_index: HashMap<String, usize> = HashMap::new();

    for raw_line in lines {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("mindmap") {
            continue;
        }

        let indent = count_indent(&raw_line);
        let base = *base_indent.get_or_insert(indent);
        let rel_indent = indent.saturating_sub(base);
        let mut level = rel_indent / 2;
        if level > stack.len() {
            level = stack.len();
        }

        let (raw_id, label, node_type, classes) = parse_mindmap_node_token(trimmed);
        let mut id = raw_id;
        if id.is_empty() {
            id = sanitize_id(&label);
        }
        if id.is_empty() {
            id = format!("mindmap_{}", graph.mindmap.nodes.len());
        }
        if graph.nodes.contains_key(&id) {
            id = format!("{}_{}", id, graph.nodes.len());
        }

        let shape = match node_type {
            crate::ir::MindmapNodeType::Circle => crate::ir::NodeShape::Circle,
            crate::ir::MindmapNodeType::RoundedRect => crate::ir::NodeShape::RoundRect,
            crate::ir::MindmapNodeType::Rect => crate::ir::NodeShape::Rectangle,
            crate::ir::MindmapNodeType::Hexagon => crate::ir::NodeShape::Hexagon,
            crate::ir::MindmapNodeType::Cloud | crate::ir::MindmapNodeType::Bang => {
                crate::ir::NodeShape::RoundRect
            }
            crate::ir::MindmapNodeType::Default => crate::ir::NodeShape::MindmapDefault,
        };

        graph.ensure_node(&id, Some(label.clone()), Some(shape));
        if !classes.is_empty() {
            apply_node_classes(&mut graph, &id, &classes);
        }

        if graph.mindmap.root_id.is_none() {
            graph.mindmap.root_id = Some(id.clone());
        }

        if level > 0 && stack.len() > level {
            stack.truncate(level);
        }

        let parent_id = if level > 0 {
            stack.last().cloned()
        } else {
            None
        };

        let section = if level == 0 {
            None
        } else if let Some(parent_id) = parent_id.as_ref() {
            let parent_idx = node_index.get(parent_id).copied();
            if let Some(parent_idx) = parent_idx {
                let parent = &graph.mindmap.nodes[parent_idx];
                if parent.level == 0 {
                    Some(parent.children.len())
                } else {
                    parent.section
                }
            } else {
                None
            }
        } else {
            None
        };

        let node = crate::ir::MindmapNode {
            id: id.clone(),
            label: label.clone(),
            level,
            section,
            node_type,
            icon: None,
            class: None,
            children: Vec::new(),
        };

        let idx = graph.mindmap.nodes.len();
        graph.mindmap.nodes.push(node);
        node_index.insert(id.clone(), idx);

        if let Some(parent_id) = parent_id {
            if let Some(parent_idx) = node_index.get(&parent_id).copied() {
                graph.mindmap.nodes[parent_idx].children.push(id.clone());
            }
            graph.edges.push(crate::ir::Edge {
                id: None,
                from: parent_id,
                to: id.clone(),
                label: None,
                start_label: None,
                end_label: None,
                directed: false,
                arrow_start: false,
                arrow_end: false,
                arrow_start_kind: None,
                arrow_end_kind: None,
                start_decoration: None,
                end_decoration: None,
                style: crate::ir::EdgeStyle::Solid,
            });
        } else {
            stack.clear();
        }

        stack.push(id);
    }

    Ok(ParseOutput { graph, init_config })
}

fn parse_mindmap_node_token(
    token: &str,
) -> (String, String, crate::ir::MindmapNodeType, Vec<String>) {
    let (base, classes) = split_inline_classes(token);
    let trimmed = base.trim();
    if trimmed.is_empty() {
        return (
            String::new(),
            String::new(),
            crate::ir::MindmapNodeType::Default,
            classes,
        );
    }

    let mut id = String::new();
    let mut label = trimmed.to_string();
    let mut node_type = crate::ir::MindmapNodeType::Default;

    let shape_start = trimmed.find(['[', '(', '{']).unwrap_or(0);
    if shape_start > 0 && !trimmed[..shape_start].contains(' ') {
        id = trimmed[..shape_start].trim().to_string();
        let raw = trimmed[shape_start..].trim();
        if let Some((shape_label, shape_type)) = parse_mindmap_shape(raw) {
            label = shape_label;
            node_type = shape_type;
        }
    } else if let Some((shape_label, shape_type)) = parse_mindmap_shape(trimmed) {
        label = shape_label;
        node_type = shape_type;
    }

    if id.is_empty() {
        id = sanitize_id(&label);
    }

    (id, label, node_type, classes)
}

fn parse_mindmap_shape(raw: &str) -> Option<(String, crate::ir::MindmapNodeType)> {
    let trimmed = raw.trim();
    if trimmed.starts_with("((") && trimmed.ends_with("))") {
        return Some((
            strip_quotes(&trimmed[2..trimmed.len() - 2]),
            crate::ir::MindmapNodeType::Circle,
        ));
    }
    if trimmed.starts_with("{{") && trimmed.ends_with("}}") {
        return Some((
            strip_quotes(&trimmed[2..trimmed.len() - 2]),
            crate::ir::MindmapNodeType::Hexagon,
        ));
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        return Some((
            strip_quotes(&trimmed[1..trimmed.len() - 1]),
            crate::ir::MindmapNodeType::Rect,
        ));
    }
    if trimmed.starts_with('(') && trimmed.ends_with(')') {
        return Some((
            strip_quotes(&trimmed[1..trimmed.len() - 1]),
            crate::ir::MindmapNodeType::RoundedRect,
        ));
    }
    None
}

fn sanitize_id(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_mindmap_basic() {
        let input = "mindmap\n  root((Root))\n    Child A\n    Child B\n      Grandchild";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Mindmap);
        assert!(parsed.graph.nodes.len() >= 4);
        assert_eq!(parsed.graph.edges.len(), 3);
    }
}
