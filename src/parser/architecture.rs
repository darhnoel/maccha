use super::{ParseOutput, preprocess_input, strip_quotes};
use crate::ir::{DiagramKind, Direction, Graph, Subgraph};
use anyhow::Result;
use std::collections::HashMap;

pub(super) fn parse_architecture_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Architecture;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;
    let mut groups: HashMap<String, usize> = HashMap::new();

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("architecture") {
            continue;
        }
        if lower.starts_with("group ") || lower.starts_with("service ") {
            if let Some((kind, id, label, parent, icon)) = parse_architecture_node(line) {
                if kind == "group" {
                    graph.subgraphs.push(Subgraph {
                        id: Some(id.clone()),
                        label: label.clone(),
                        nodes: Vec::new(),
                        direction: None,
                        icon,
                    });
                    groups.insert(id, graph.subgraphs.len() - 1);
                } else {
                    graph.ensure_node(&id, Some(label), Some(crate::ir::NodeShape::Rectangle));
                    if let Some(icon_type) = icon
                        && let Some(node) = graph.nodes.get_mut(&id)
                    {
                        node.icon = Some(icon_type);
                    }
                    if let Some(parent_id) = parent
                        && let Some(idx) = groups.get(&parent_id).copied()
                        && let Some(subgraph) = graph.subgraphs.get_mut(idx)
                    {
                        subgraph.nodes.push(id.clone());
                    }
                }
            }
            continue;
        }
        if lower.starts_with("junction ") {
            if let Some((id, parent)) = parse_architecture_junction(line) {
                graph.ensure_node(&id, Some(String::new()), Some(crate::ir::NodeShape::Circle));
                if let Some(node) = graph.nodes.get_mut(&id) {
                    node.icon = Some("junction".to_string());
                }
                if let Some(parent_id) = parent
                    && let Some(idx) = groups.get(&parent_id).copied()
                    && let Some(subgraph) = graph.subgraphs.get_mut(idx)
                {
                    subgraph.nodes.push(id.clone());
                }
            }
            continue;
        }
        if let Some(edge_spec) = parse_architecture_edge(line) {
            graph.ensure_node(&edge_spec.from, None, None);
            graph.ensure_node(&edge_spec.to, None, None);
            let edge_index = graph.edges.len();
            if edge_spec.from_port.is_some() || edge_spec.to_port.is_some() {
                graph
                    .arch_edge_ports
                    .insert(edge_index, (edge_spec.from_port, edge_spec.to_port));
            }
            graph.edges.push(crate::ir::Edge {
                id: None,
                from: edge_spec.from,
                to: edge_spec.to,
                label: None,
                start_label: None,
                end_label: None,
                directed: edge_spec.arrow_start || edge_spec.arrow_end,
                arrow_start: edge_spec.arrow_start,
                arrow_end: edge_spec.arrow_end,
                arrow_start_kind: None,
                arrow_end_kind: None,
                start_decoration: None,
                end_decoration: None,
                style: crate::ir::EdgeStyle::Solid,
            });
        }
    }

    Ok(ParseOutput { graph, init_config })
}

#[derive(Debug, Clone)]
struct ArchitectureEdgeSpec {
    from: String,
    to: String,
    from_port: Option<crate::ir::ArchDir>,
    to_port: Option<crate::ir::ArchDir>,
    arrow_start: bool,
    arrow_end: bool,
}

fn parse_architecture_node(
    line: &str,
) -> Option<(String, String, String, Option<String>, Option<String>)> {
    let mut parts = line.splitn(2, ' ');
    let kind = parts.next()?.trim().to_ascii_lowercase();
    let rest = parts.next()?.trim();
    let (node_part, parent) = if let Some((left, right)) = rest.split_once(" in ") {
        (left.trim(), Some(right.trim().to_string()))
    } else {
        (rest, None)
    };
    let label = if let Some(start) = node_part.find('[') {
        if let Some(end) = node_part.rfind(']') {
            strip_quotes(node_part[start + 1..end].trim())
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    let id_part = node_part.split('[').next().unwrap_or(node_part).trim();
    let icon = if let Some(paren_start) = id_part.find('(') {
        id_part
            .find(')')
            .map(|paren_end| id_part[paren_start + 1..paren_end].trim().to_string())
    } else {
        None
    };
    let id = id_part
        .split('(')
        .next()
        .unwrap_or(id_part)
        .trim()
        .to_string();
    if id.is_empty() {
        return None;
    }
    let label = if label.is_empty() { id.clone() } else { label };
    Some((kind, id, label, parent, icon))
}

fn parse_architecture_junction(line: &str) -> Option<(String, Option<String>)> {
    let rest = line.get("junction".len()..)?.trim();
    if rest.is_empty() {
        return None;
    }
    let (id_part, parent) = if let Some((left, right)) = rest.split_once(" in ") {
        (left.trim(), Some(right.trim().to_string()))
    } else {
        (rest, None)
    };
    let id = strip_quotes(id_part);
    if id.is_empty() {
        None
    } else {
        Some((id, parent))
    }
}

fn parse_architecture_edge(line: &str) -> Option<ArchitectureEdgeSpec> {
    let arrows = [
        ("<-->", true, true),
        ("<--", true, false),
        ("-->", false, true),
        ("--", false, false),
        ("->", false, true),
    ];
    for (arrow, arrow_start, arrow_end) in arrows {
        if let Some(idx) = line.find(arrow) {
            let left = line[..idx].trim();
            let right = line[idx + arrow.len()..].trim();
            // Left side format: ID:Port (e.g., "gateway:R")
            let (from, from_port) = split_arch_port_left(left);
            // Right side format: Port:ID (e.g., "L:app")
            let (to, to_port) = split_arch_port_right(right);
            if from.is_empty() || to.is_empty() {
                return None;
            }
            return Some(ArchitectureEdgeSpec {
                from: from.to_string(),
                to: to.to_string(),
                from_port,
                to_port,
                arrow_start,
                arrow_end,
            });
        }
    }
    None
}

fn strip_arch_group_modifier(token: &str) -> &str {
    token.trim().strip_suffix("{group}").unwrap_or(token).trim()
}

fn parse_arch_port(token: &str) -> Option<crate::ir::ArchDir> {
    let trimmed = token.trim();
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    crate::ir::ArchDir::from_char(first)
}

fn split_arch_port_left(token: &str) -> (&str, Option<crate::ir::ArchDir>) {
    // "gateway:R" -> ("gateway", Some(Right))
    match token.split_once(':') {
        Some((id, port)) => (strip_arch_group_modifier(id.trim()), parse_arch_port(port)),
        None => (strip_arch_group_modifier(token.trim()), None),
    }
}

fn split_arch_port_right(token: &str) -> (&str, Option<crate::ir::ArchDir>) {
    // "L:app" -> ("app", Some(Left))
    match token.split_once(':') {
        Some((port, id)) => (strip_arch_group_modifier(id.trim()), parse_arch_port(port)),
        None => (strip_arch_group_modifier(token.trim()), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_architecture_basic() {
        let input = "architecture-beta\n  group api(icon)[API]\n  service web(icon)[Web] in api\n  service db(icon)[DB] in api\n  web:R --> L:db";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Architecture);
        assert_eq!(parsed.graph.subgraphs.len(), 1);
        assert_eq!(parsed.graph.edges.len(), 1);
    }

    #[test]
    fn parse_architecture_edge_ports() {
        use crate::ir::ArchDir;
        let input = "architecture-beta\n  service db(database)[DB]\n  service server(server)[Server]\n  service disk(disk)[Disk]\n  db:L -- R:server\n  disk:T --> B:db";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
        assert_eq!(
            parsed.graph.arch_edge_ports.get(&0),
            Some(&(Some(ArchDir::Left), Some(ArchDir::Right)))
        );
        assert_eq!(
            parsed.graph.arch_edge_ports.get(&1),
            Some(&(Some(ArchDir::Top), Some(ArchDir::Bottom)))
        );
        assert!(parsed.graph.edges[1].arrow_end);
    }
}
