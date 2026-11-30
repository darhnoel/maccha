use super::graph_syntax::{
    apply_node_classes, parse_edge_line, parse_node_token, split_on_ampersand,
};
use super::{ParseOutput, preprocess_input};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;

pub(super) fn parse_block_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Block;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;
    let mut block = crate::ir::BlockDiagram::default();
    // Depth of nested `block:id ... end` groups currently being
    // skipped. The group node itself represents the section; its
    // inner nodes are not laid out individually.
    let mut group_depth = 0usize;

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if group_depth > 0 {
            // Inside a named group: only track nesting until the
            // matching `end`.
            if lower.starts_with("block:") {
                group_depth += 1;
            } else if lower == "end" || lower.starts_with("end ") || lower.starts_with("end\t") {
                group_depth -= 1;
            }
            continue;
        }
        if let Some(group_token) = line.strip_prefix("block:") {
            // Named nested group: `block:id["Label"]` (optionally
            // with a `:span` suffix). The group becomes a regular
            // node so edges referencing its id resolve; the inner
            // nodes are skipped (issue #102).
            let mut token = group_token.trim();
            let mut span = 1usize;
            if let Some((base, span_str)) = token.rsplit_once(':')
                && let Ok(parsed_span) = span_str.parse::<usize>()
                && parsed_span > 0
            {
                span = parsed_span;
                token = base;
            }
            let (id, label, shape, classes) = parse_node_token(token);
            if !id.is_empty() {
                graph.ensure_node(&id, label, shape);
                if !classes.is_empty() {
                    apply_node_classes(&mut graph, &id, &classes);
                }
                block.nodes.push(crate::ir::BlockNode {
                    id,
                    span,
                    is_space: false,
                });
            }
            group_depth = 1;
            continue;
        }
        if lower.starts_with("block") {
            // Diagram header (`block-beta` / `block`).
            continue;
        }
        if lower.starts_with("classdef ")
            || lower.starts_with("class ")
            || lower.starts_with("style ")
            || lower.starts_with("linkstyle ")
        {
            // Styling directives are not block nodes; ignore them
            // so their tokens never become phantom nodes.
            continue;
        }
        if lower.starts_with("columns") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2
                && let Ok(cols) = parts[1].parse::<usize>()
                && cols > 0
            {
                block.columns = Some(cols);
            }
            continue;
        }
        if lower == "end" {
            continue;
        }
        if let Some((left, label, right, edge_meta)) = parse_edge_line(line) {
            let sources = split_on_ampersand(&left);
            let targets = split_on_ampersand(&right);

            for source in &sources {
                let (source_id, source_label, source_shape, source_classes) =
                    parse_node_token(source);
                graph.ensure_node(&source_id, source_label, source_shape);
                if !source_classes.is_empty() {
                    apply_node_classes(&mut graph, &source_id, &source_classes);
                }
            }
            for target in &targets {
                let (target_id, target_label, target_shape, target_classes) =
                    parse_node_token(target);
                graph.ensure_node(&target_id, target_label, target_shape);
                if !target_classes.is_empty() {
                    apply_node_classes(&mut graph, &target_id, &target_classes);
                }
            }

            for source in &sources {
                let (source_id, _, _, _) = parse_node_token(source);
                for target in &targets {
                    let (target_id, _, _, _) = parse_node_token(target);
                    graph.edges.push(crate::ir::Edge {
                        id: None,
                        from: source_id.clone(),
                        to: target_id.clone(),
                        label: label.clone(),
                        start_label: None,
                        end_label: None,
                        directed: edge_meta.directed,
                        arrow_start: edge_meta.arrow_start,
                        arrow_end: edge_meta.arrow_end,
                        arrow_start_kind: edge_meta.arrow_start_kind,
                        arrow_end_kind: edge_meta.arrow_end_kind,
                        start_decoration: edge_meta.start_decoration,
                        end_decoration: edge_meta.end_decoration,
                        style: edge_meta.style,
                    });
                }
            }
            continue;
        }

        let mut tokens = line.split_whitespace().collect::<Vec<_>>();
        if tokens.is_empty() {
            continue;
        }
        for raw in tokens.drain(..) {
            let mut token = raw.trim();
            if token.is_empty() {
                continue;
            }
            let mut span = 1usize;
            if let Some((base, span_str)) = token.rsplit_once(':')
                && let Ok(parsed_span) = span_str.parse::<usize>()
                && parsed_span > 0
            {
                span = parsed_span;
                token = base;
            }
            let is_space = token.eq_ignore_ascii_case("space");
            if is_space {
                block.nodes.push(crate::ir::BlockNode {
                    id: "__space".to_string(),
                    span,
                    is_space: true,
                });
                continue;
            }
            let (id, label, shape, classes) = parse_node_token(token);
            if id.is_empty() {
                continue;
            }
            graph.ensure_node(&id, label, shape);
            if !classes.is_empty() {
                apply_node_classes(&mut graph, &id, &classes);
            }
            block.nodes.push(crate::ir::BlockNode {
                id,
                span,
                is_space: false,
            });
        }
    }

    // Keep block metadata even when the DSL only contains edge lines.
    // The layout stage infers an implicit grid from graph topology in that case.
    graph.block = Some(block);

    Ok(ParseOutput { graph, init_config })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_block_basic() {
        let input = "block\n  A --> B";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Block);
        assert_eq!(parsed.graph.edges.len(), 1);
    }

    #[test]
    fn parse_block_named_nested_group() {
        // Issue #102: `block:id["Label"] ... end` groups must become
        // nodes so edges referencing the group id resolve; the inner
        // nodes are represented by the group node.
        let input = "block-beta\n  columns 3\n  a b c\n  block:group1[\"Group One\"]\n    d\n    e\n  end\n  f\n  group1 --> f";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Block);
        let group = parsed.graph.nodes.get("group1").expect("group1 node");
        assert_eq!(group.label, "Group One");
        assert!(!parsed.graph.nodes.contains_key("d"));
        assert!(!parsed.graph.nodes.contains_key("e"));
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].from, "group1");
        assert_eq!(parsed.graph.edges[0].to, "f");
        let block = parsed.graph.block.as_ref().expect("block metadata");
        let ids: Vec<&str> = block.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "group1", "f"]);
    }

    #[test]
    fn parse_block_unlabeled_nested_group() {
        let input = "block-beta\n  block:grp\n    x y\n  end\n  z\n  grp --> z";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.nodes.contains_key("grp"));
        assert!(!parsed.graph.nodes.contains_key("x"));
        assert_eq!(parsed.graph.edges.len(), 1);
    }

    #[test]
    fn parse_block_skips_style_directives() {
        let input = "block-beta\n  a b\n  classDef hot fill:#f00\n  class a hot\n  style b fill:#0f0\n  linkStyle 0 stroke:#00f";
        let parsed = parse_mermaid(input).unwrap();
        let block = parsed.graph.block.as_ref().expect("block metadata");
        let ids: Vec<&str> = block.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert!(!parsed.graph.nodes.contains_key("classDef"));
        assert!(!parsed.graph.nodes.contains_key("hot"));
    }
}
