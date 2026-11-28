use super::graph_syntax::parse_node_token;
use super::{ParseOutput, count_indent, preprocess_input_keep_indent};
use crate::ir::{DiagramKind, Direction, Graph, Subgraph};
use anyhow::Result;

pub(super) fn parse_kanban_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Kanban;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input_keep_indent(input)?;
    let mut current_section: Option<usize> = None;
    let mut base_indent: Option<usize> = None;

    for raw_line in lines {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("kanban") {
            continue;
        }
        let indent = count_indent(&raw_line);
        let base = *base_indent.get_or_insert(indent);
        if indent <= base {
            let (id, label, _shape, _classes) = parse_node_token(trimmed);
            let col_label = label.unwrap_or_else(|| id.clone());
            graph.subgraphs.push(Subgraph {
                id: Some(id),
                label: col_label,
                nodes: Vec::new(),
                direction: None,
                icon: None,
            });
            current_section = Some(graph.subgraphs.len() - 1);
            continue;
        }

        let (task_part, meta) = if let Some((left, right)) = trimmed.split_once("@{") {
            let meta = right.trim_end_matches('}').trim();
            (left.trim(), Some(meta.to_string()))
        } else {
            (trimmed, None)
        };
        let (mut id, label, _shape, _classes) = parse_node_token(task_part);
        if graph.nodes.contains_key(&id) {
            id = format!("{}_{}", id, graph.nodes.len());
        }
        let mut node_label = label.unwrap_or_else(|| id.clone());
        if let Some(meta) = meta
            && !meta.is_empty()
        {
            node_label.push_str(&format!("\n{}", meta));
        }
        graph.ensure_node(&id, Some(node_label), Some(crate::ir::NodeShape::Rectangle));
        if let Some(idx) = current_section
            && let Some(subgraph) = graph.subgraphs.get_mut(idx)
        {
            subgraph.nodes.push(id);
        }
    }

    Ok(ParseOutput { graph, init_config })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_kanban_basic() {
        let input = "kanban\n  todo[To Do]\n    t1[Task 1]\n  done[Done]\n    t2[Task 2]";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Kanban);
        assert_eq!(parsed.graph.subgraphs.len(), 2);
        assert_eq!(parsed.graph.nodes.len(), 2);
    }
}
