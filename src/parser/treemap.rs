use super::{ParseOutput, count_indent, preprocess_input_keep_indent, strip_quotes};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;

pub(super) fn parse_treemap_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Treemap;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input_keep_indent(input)?;
    let mut stack: Vec<String> = Vec::new();
    let mut base_indent: Option<usize> = None;

    for raw_line in lines {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("treemap") {
            continue;
        }
        let indent = count_indent(&raw_line);
        let base = *base_indent.get_or_insert(indent);
        let rel_indent = indent.saturating_sub(base);
        let mut level = rel_indent / 2;
        if level > stack.len() {
            level = stack.len();
        }

        let (label, value) = parse_treemap_item(trimmed);
        let numeric_value = value
            .as_ref()
            .and_then(|raw| raw.trim().parse::<f32>().ok());
        let node_id = format!("treemap_{}", graph.nodes.len());
        let node_label = if let Some(value) = value {
            format!("{}\n{}", label, value)
        } else {
            label.clone()
        };
        graph.ensure_node(
            &node_id,
            Some(node_label),
            Some(crate::ir::NodeShape::Rectangle),
        );
        if let Some(parsed) = numeric_value
            && let Some(node) = graph.nodes.get_mut(&node_id)
        {
            node.value = Some(parsed);
        }

        if level > 0 {
            if stack.len() > level {
                stack.truncate(level);
            }
            if let Some(parent) = stack.last().cloned() {
                graph.edges.push(crate::ir::Edge {
                    id: None,
                    from: parent,
                    to: node_id.clone(),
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
            }
        } else {
            stack.clear();
        }
        stack.push(node_id);
    }

    Ok(ParseOutput { graph, init_config })
}

fn parse_treemap_item(line: &str) -> (String, Option<String>) {
    if let Some((left, right)) = line.split_once(':') {
        let label = strip_quotes(left.trim());
        let value = right.trim();
        let value = if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        };
        return (
            if label.is_empty() {
                left.trim().to_string()
            } else {
                label
            },
            value,
        );
    }
    (strip_quotes(line.trim()), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_treemap_basic() {
        let input = "treemap-beta\n  Root: 100\n    Child: 40";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Treemap);
        assert_eq!(parsed.graph.nodes.len(), 2);
        assert_eq!(parsed.graph.edges.len(), 1);
    }
}
