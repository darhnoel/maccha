use super::graph_syntax::{
    COMPACT_DOTTED_LABEL_ARROW_RE, LABEL_ARROW_RE, PIPE_LABEL_RE, QUOTED_LABEL_ARROW_RE,
    add_node_to_subgraphs, apply_node_classes, parse_class_def, parse_class_line,
    parse_direction_line, parse_edge_line, parse_edge_style, parse_node_token, parse_style_line,
    split_id_label, split_inline_classes, split_on_ampersand, split_statements, tokenize_quoted,
};
use super::{
    ARROW_TOKEN_RE, ParseOutput, has_missing_flowchart_edge_endpoint,
    looks_like_flowchart_edge_syntax, mask_bracket_content, preprocess_input, strip_quotes,
};
use crate::ir::{DiagramKind, Direction, Graph, Subgraph};
use anyhow::{Result, bail};
use once_cell::sync::Lazy;
use regex::Regex;

type NodeTokenParts = (
    String,
    Option<String>,
    Option<crate::ir::NodeShape>,
    Vec<String>,
);

#[expect(
    clippy::unwrap_used,
    reason = "constant regex literal, independent of user input; a syntax error would panic on first use in any parser test, never on user input"
)]
static HEADER_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(flowchart|graph)\s+(\w+)").unwrap());

#[expect(
    clippy::unwrap_used,
    reason = "constant regex literal, independent of user input; a syntax error would panic on first use in any parser test, never on user input"
)]
static EDGE_ID_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\s([A-Za-z0-9_-]+)@(?:[-=.<]|[ox][-=.])").unwrap());

#[expect(
    clippy::unwrap_used,
    reason = "constant regex literal, independent of user input; a syntax error would panic on first use in any parser test, never on user input"
)]
static SUBGRAPH_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^subgraph\s+(.*)$").unwrap());

pub(super) fn parse_flowchart(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Flowchart;
    let mut subgraph_stack: Vec<usize> = Vec::new();

    let (lines, init_config) = preprocess_input(input)?;

    for raw_line in lines {
        for line in split_statements(&raw_line) {
            if line.is_empty() {
                continue;
            }

            if let Some(caps) = HEADER_RE.captures(&line) {
                if let Some(dir) = caps.get(2).and_then(|m| Direction::from_token(m.as_str())) {
                    graph.direction = dir;
                }
                continue;
            }

            if line == "end" {
                subgraph_stack.pop();
                continue;
            }

            if let Some(caps) = SUBGRAPH_RE.captures(&line) {
                let rest = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let (id, label, classes) = parse_subgraph_header(rest);
                graph.subgraphs.push(Subgraph {
                    id: id.clone(),
                    label,
                    nodes: Vec::new(),
                    direction: None,
                    icon: None,
                });
                subgraph_stack.push(graph.subgraphs.len() - 1);
                if let Some(id) = id {
                    apply_subgraph_classes(&mut graph, &id, &classes);
                }
                continue;
            }

            if let Some(direction) = parse_direction_line(&line) {
                if let Some(idx) = subgraph_stack.last().copied() {
                    if let Some(sub) = graph.subgraphs.get_mut(idx) {
                        sub.direction = Some(direction);
                    }
                } else {
                    graph.direction = direction;
                }
                continue;
            }

            if line.starts_with("classDef") {
                parse_class_def(&line, &mut graph);
                continue;
            }

            if line.starts_with("class ") {
                parse_class_line(&line, &mut graph);
                continue;
            }

            if line.starts_with("style ") {
                parse_style_line(&line, &mut graph);
                continue;
            }

            if line.starts_with("linkStyle") {
                parse_link_style_line(&line, &mut graph);
                continue;
            }

            if let Some((id, link)) = parse_click_line(&line) {
                graph.node_links.insert(id, link);
                continue;
            }

            if line.starts_with("accTitle")
                || line.starts_with("accDescr")
                || line.starts_with("title ")
            {
                continue;
            }

            let (line, edge_ids) = extract_edge_ids(&line);
            if has_missing_flowchart_edge_endpoint(&line) {
                bail!("invalid flowchart edge syntax: {line}");
            }

            if let Some(chain_lines) = split_edge_chain(&line) {
                let mut added = false;
                let arrow_ids = ids_per_arrow(&line, &edge_ids);
                for (i, edge_line) in chain_lines.into_iter().enumerate() {
                    let id = arrow_ids.get(i).and_then(|id| id.as_deref());
                    if add_flowchart_edge(&edge_line, &mut graph, &subgraph_stack, id) {
                        added = true;
                    } else if looks_like_flowchart_edge_syntax(&edge_line) {
                        bail!("invalid flowchart edge syntax: {edge_line}");
                    }
                }
                if added {
                    continue;
                }
            }

            let id = edge_ids.first().map(|(_, id)| id.as_str());
            if add_flowchart_edge(&line, &mut graph, &subgraph_stack, id) {
                continue;
            }

            if looks_like_flowchart_edge_syntax(&line) {
                bail!("invalid flowchart edge syntax: {line}");
            }

            if let Some((node_id, node_label, node_shape, node_classes)) = parse_node_only(&line) {
                graph.ensure_node(&node_id, node_label, node_shape);
                apply_node_classes(&mut graph, &node_id, &node_classes);
                add_node_to_subgraphs(&mut graph, &subgraph_stack, &node_id);
            }
        }
    }

    Ok(ParseOutput { graph, init_config })
}

/// Removes the Mermaid 11 explicit edge IDs (`A e1@--> B`) from `line`.
///
/// An ID is `[A-Za-z0-9_-]+` after whitespace, immediately followed by `@` and
/// the start of an arrow. Text inside brackets, quotes and `|pipe labels|` is
/// never read as an ID (`A[user@example]`). Returns the line without the
/// `id@` prefixes and, for each, the byte offset in that line where the arrow
/// begins together with the ID.
fn extract_edge_ids(line: &str) -> (String, Vec<(usize, String)>) {
    if !line.contains('@') {
        return (line.to_string(), Vec::new());
    }
    let masked = mask_bracket_content(line);
    let mut out = String::with_capacity(line.len());
    let mut ids = Vec::new();
    let mut copied = 0usize;
    for caps in EDGE_ID_RE.captures_iter(&masked) {
        let (Some(whole), Some(id)) = (caps.get(0), caps.get(1)) else {
            continue;
        };
        if masked[..whole.start()].matches('|').count() % 2 == 1 {
            continue;
        }
        if in_edge_text(&masked[..id.start()]) {
            continue;
        }
        out.push_str(&line[copied..id.start()]);
        ids.push((out.len(), id.as_str().to_string()));
        copied = id.end() + 1; // the `@`
    }
    if ids.is_empty() {
        return (line.to_string(), ids);
    }
    out.push_str(&line[copied..]);
    (out, ids)
}

/// Whether the end of `before` (bracket-masked) lies inside the text of a
/// `A -- text --> B` edge: a text opener (`--`, `==` or `-.` on its own) has
/// not been closed by an arrow yet.
pub(super) fn in_edge_text(before: &str) -> bool {
    let mut open = false;
    for token in ARROW_TOKEN_RE.find_iter(before) {
        let token = token.as_str();
        let bare = token.trim_start_matches(['<', 'x', 'o']);
        let strokes = token.bytes().filter(|b| b"-=.".contains(b)).count();
        if !open {
            open = matches!(bare, "--" | "==" | "-.");
        } else if strokes >= 2 {
            // A lone `-` (`e-mail`) is text, not the closing arrow.
            open = false;
        }
    }
    open
}

/// For each arrow token of `line` (in the order `split_edge_chain` splits
/// them), the explicit ID written directly before it, if any.
fn ids_per_arrow(line: &str, ids: &[(usize, String)]) -> Vec<Option<String>> {
    let masked = mask_bracket_content(line);
    let mut prev_end = 0usize;
    ARROW_TOKEN_RE
        .find_iter(&masked)
        .map(|m| {
            let found = ids
                .iter()
                .find(|(pos, _)| (prev_end..=m.start()).contains(pos))
                .map(|(_, id)| id.clone());
            prev_end = m.end();
            found
        })
        .collect()
}

fn add_flowchart_edge(
    line: &str,
    graph: &mut Graph,
    subgraph_stack: &[usize],
    explicit_id: Option<&str>,
) -> bool {
    let Some((left, label, right, edge_meta)) = parse_edge_line(line) else {
        return false;
    };

    let sources = split_on_ampersand(&left);
    let targets = split_on_ampersand(&right);

    let mut source_ids = Vec::new();
    for source in sources {
        let (left_id, left_label, left_shape, left_classes) = parse_node_token(source);
        graph.ensure_node(&left_id, left_label, left_shape);
        apply_node_classes(graph, &left_id, &left_classes);
        add_node_to_subgraphs(graph, subgraph_stack, &left_id);
        source_ids.push(left_id);
    }

    let mut target_ids = Vec::new();
    for target in targets {
        let (right_id, right_label, right_shape, right_classes) = parse_node_token(target);
        graph.ensure_node(&right_id, right_label, right_shape);
        apply_node_classes(graph, &right_id, &right_classes);
        add_node_to_subgraphs(graph, subgraph_stack, &right_id);
        target_ids.push(right_id);
    }

    // As in mermaid.js (`flowDb.addLink`), of an `&` expansion only the edge
    // from the last source to the first target takes the explicit ID.
    let last_source = source_ids.len().saturating_sub(1);
    for (source_idx, left_id) in source_ids.iter().enumerate() {
        for (target_idx, right_id) in target_ids.iter().enumerate() {
            let takes_id = source_idx == last_source && target_idx == 0;
            graph.edges.push(crate::ir::Edge {
                id: explicit_id.filter(|_| takes_id).map(str::to_string),
                from: left_id.clone(),
                to: right_id.clone(),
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

    true
}

pub(super) fn extract_leading_decoration(right: &str) -> Option<(char, String)> {
    let mut chars = right.chars();
    let first = chars.next()?;
    if first != 'o' && first != 'x' {
        return None;
    }
    let rest: String = chars.collect();
    if rest.is_empty() {
        return None;
    }
    if rest
        .chars()
        .next()
        .map(|c| c.is_whitespace())
        .unwrap_or(false)
    {
        return Some((first, rest.trim_start().to_string()));
    }
    None
}

fn parse_subgraph_header(input: &str) -> (Option<String>, String, Vec<String>) {
    let (base, classes) = split_inline_classes(input);
    let trimmed = base.trim();
    if trimmed.is_empty() {
        return (None, "Subgraph".to_string(), classes);
    }

    if let Some((id, label, _shape)) = split_id_label(trimmed) {
        return (Some(id.to_string()), label, classes);
    }

    if !trimmed.contains(['"', '\'']) {
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() == 1 {
            let token = parts[0];
            return (Some(token.to_string()), token.to_string(), classes);
        }
    }

    (None, strip_quotes(trimmed), classes)
}

fn parse_node_only(line: &str) -> Option<NodeTokenParts> {
    if line.contains("--") {
        return None;
    }
    let (id, label, shape, classes) = parse_node_token(line);
    if id.is_empty() {
        None
    } else {
        Some((id, label, shape, classes))
    }
}

fn split_edge_chain(line: &str) -> Option<Vec<String>> {
    let masked = mask_bracket_content(line);
    if PIPE_LABEL_RE.is_match(&masked)
        || QUOTED_LABEL_ARROW_RE.is_match(line)
        || LABEL_ARROW_RE.is_match(&masked)
        || COMPACT_DOTTED_LABEL_ARROW_RE.is_match(&masked)
    {
        return None;
    }

    let matches: Vec<regex::Match> = ARROW_TOKEN_RE.find_iter(&masked).collect();
    if matches.len() < 2 {
        return None;
    }

    let mut nodes: Vec<String> = Vec::with_capacity(matches.len() + 1);
    let mut arrows: Vec<String> = Vec::with_capacity(matches.len());
    let mut last_idx = 0usize;

    for m in matches {
        nodes.push(line[last_idx..m.start()].trim().to_string());
        arrows.push(line[m.start()..m.end()].trim().to_string());
        last_idx = m.end();
    }
    nodes.push(line[last_idx..].trim().to_string());

    if nodes.len() != arrows.len() + 1 {
        return None;
    }

    // Attach leading pipe labels to the preceding arrow and strip them from the node token.
    for i in 1..nodes.len() {
        let trimmed = nodes[i].trim_start();
        if let Some(stripped) = trimmed.strip_prefix('|')
            && let Some(end_idx) = stripped.find('|')
        {
            let label_len = end_idx + 2;
            let label = &trimmed[..label_len];
            let rest = trimmed[label_len..].trim_start();
            arrows[i - 1].push_str(label);
            nodes[i] = rest.to_string();
        }
    }

    if nodes.iter().any(|node| node.is_empty()) {
        return None;
    }

    let mut statements = Vec::with_capacity(arrows.len());
    for i in 0..arrows.len() {
        statements.push(format!("{} {} {}", nodes[i], arrows[i], nodes[i + 1]));
    }
    Some(statements)
}

fn apply_subgraph_classes(graph: &mut Graph, subgraph_id: &str, classes: &[String]) {
    for class_name in classes {
        if class_name.is_empty() {
            continue;
        }
        graph
            .subgraph_classes
            .entry(subgraph_id.to_string())
            .or_default()
            .push(class_name.clone());
    }
}

fn parse_link_style_line(line: &str, graph: &mut Graph) {
    let trimmed = line.trim();
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() < 3 {
        return;
    }

    let mut style_idx = None;
    for (idx, token) in tokens.iter().enumerate().skip(1) {
        if token.contains(':') {
            style_idx = Some(idx);
            break;
        }
    }
    let Some(style_idx) = style_idx else {
        return;
    };
    let index_tokens = &tokens[1..style_idx];
    let style_str = tokens[style_idx..].join(" ");
    if style_str.is_empty() {
        return;
    }

    let style = parse_edge_style(&style_str);
    if index_tokens.len() == 1 && index_tokens[0] == "default" {
        graph.edge_style_default = Some(style);
        return;
    }

    for raw in index_tokens.iter().flat_map(|token| token.split(',')) {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        if let Ok(index) = token.parse::<usize>() {
            graph.edge_styles.insert(index, style.clone());
        }
    }
}

fn parse_click_line(line: &str) -> Option<(String, crate::ir::NodeLink)> {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    let keyword_len = if lower.starts_with("click ") {
        5
    } else if lower.starts_with("link ") {
        4
    } else {
        return None;
    };
    let rest = trimmed[keyword_len..].trim();
    let tokens = tokenize_quoted(rest);
    if tokens.len() < 2 {
        return None;
    }
    let id = tokens[0].clone();
    let mut idx = 1usize;
    if tokens[idx].eq_ignore_ascii_case("call") {
        return None;
    }
    if tokens[idx].eq_ignore_ascii_case("href") {
        idx += 1;
    }
    let url = tokens.get(idx)?.clone();
    idx += 1;
    let mut title = None;
    let mut target = None;
    if let Some(token) = tokens.get(idx) {
        if token.starts_with('_') {
            target = Some(token.clone());
            idx += 1;
        } else {
            title = Some(token.clone());
            idx += 1;
        }
    }
    if target.is_none()
        && let Some(token) = tokens.get(idx)
        && token.starts_with('_')
    {
        target = Some(token.clone());
    }

    Some((id, crate::ir::NodeLink { url, title, target }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn subgraph_membership_first_claim_wins() {
        // Mermaid-js parity: a node referenced inside a second, unrelated
        // subgraph stays in the subgraph that first claimed it.
        let input = "flowchart TD\nsubgraph One\n  A --> B\nend\nsubgraph Two\n  B --> C\nend";
        let parsed = parse_mermaid(input).unwrap();
        let one = parsed
            .graph
            .subgraphs
            .iter()
            .find(|s| s.id.as_deref() == Some("One"))
            .unwrap();
        let two = parsed
            .graph
            .subgraphs
            .iter()
            .find(|s| s.id.as_deref() == Some("Two"))
            .unwrap();
        assert_eq!(one.nodes, vec!["A", "B"]);
        assert_eq!(two.nodes, vec!["C"], "B must not join a second subgraph");
    }

    #[test]
    fn subgraph_membership_nested_chain_keeps_ancestors() {
        // Nested subgraphs still record the node in the whole stack chain.
        let input =
            "flowchart TD\nsubgraph Outer\n  subgraph Inner\n    A --> B\n  end\nend\nB --> C";
        let parsed = parse_mermaid(input).unwrap();
        let outer = parsed
            .graph
            .subgraphs
            .iter()
            .find(|s| s.id.as_deref() == Some("Outer"))
            .unwrap();
        let inner = parsed
            .graph
            .subgraphs
            .iter()
            .find(|s| s.id.as_deref() == Some("Inner"))
            .unwrap();
        assert!(outer.nodes.contains(&"A".to_string()));
        assert!(outer.nodes.contains(&"B".to_string()));
        assert!(inner.nodes.contains(&"A".to_string()));
        assert!(inner.nodes.contains(&"B".to_string()));
        assert!(!outer.nodes.contains(&"C".to_string()));
    }

    #[test]
    fn parse_ampersand_in_node_label_not_split() {
        let input = r#"flowchart LR
A["reads artifacts & computes deps"] --> B"#;
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(
            parsed.graph.nodes.len(),
            2,
            "ampersand in label must not create extra nodes"
        );
        assert_eq!(parsed.graph.edges.len(), 1);
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
        assert_eq!(
            parsed.graph.nodes["A"].label,
            "reads artifacts & computes deps"
        );
    }

    #[test]
    fn parse_parallel_ampersand_with_label_ampersand() {
        let input = r#"flowchart LR
A["foo & bar"] & B --> C"#;
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2, "two parallel edges expected");
        assert_eq!(parsed.graph.nodes.len(), 3);
        assert_eq!(parsed.graph.nodes["A"].label, "foo & bar");
    }

    #[test]
    fn parse_simple_flowchart() {
        let input = "flowchart lr\nA[Start] -->|go| B(End)";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.nodes.len(), 2);
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("go"));
        assert_eq!(parsed.graph.direction, Direction::LeftRight);
        assert_eq!(
            parsed.graph.nodes.get("B").unwrap().shape,
            crate::ir::NodeShape::RoundRect
        );
    }

    #[test]
    fn parse_subgraph() {
        let input = "flowchart TD\nsubgraph Group[\"My Group\"]\nA --> B\nend";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.subgraphs.len(), 1);
        let sg = &parsed.graph.subgraphs[0];
        assert_eq!(sg.label, "My Group");
        assert_eq!(sg.nodes.len(), 2);
    }

    #[test]
    fn parse_nested_subgraphs() {
        let input = "flowchart LR\nsubgraph Outer\n  subgraph Inner\n    A --> B\n  end\nend";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.subgraphs.len(), 2);
        let outer = &parsed.graph.subgraphs[0];
        let inner = &parsed.graph.subgraphs[1];
        assert!(outer.nodes.contains(&"A".to_string()));
        assert!(outer.nodes.contains(&"B".to_string()));
        assert!(inner.nodes.contains(&"A".to_string()));
        assert!(inner.nodes.contains(&"B".to_string()));
    }

    #[test]
    fn parse_edge_styles() {
        let input = "flowchart LR\nA -.-> B\nC ==> D\nE <--> F\nG --- H\nlinkStyle 0 stroke:#0ff,stroke-width:2,color:#f00";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 4);
        assert_eq!(parsed.graph.edges[0].style, crate::ir::EdgeStyle::Dotted);
        assert_eq!(parsed.graph.edges[1].style, crate::ir::EdgeStyle::Thick);
        assert!(parsed.graph.edges[2].arrow_start);
        assert!(parsed.graph.edges[2].arrow_end);
        assert!(!parsed.graph.edges[3].directed);
        let style = parsed.graph.edge_styles.get(&0).unwrap();
        assert_eq!(style.label_color.as_deref(), Some("#f00"));
    }

    #[test]
    fn parse_class_and_styles() {
        let input = "flowchart LR\nclassDef hot fill:#f00,stroke:#000,color:#fff,stroke-width:2\nA[One]\nclass A hot\nstyle A fill:#0f0,stroke:#00f,stroke-width:3,color:#111\nA --> B\nlinkStyle 0 stroke:#0ff,stroke-width:4,stroke-dasharray:5 5";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.class_defs.contains_key("hot"));
        assert!(parsed.graph.node_classes.contains_key("A"));
        assert!(parsed.graph.node_styles.contains_key("A"));
        assert!(parsed.graph.edge_styles.contains_key(&0));
        let edge_style = parsed.graph.edge_styles.get(&0).unwrap();
        assert_eq!(edge_style.stroke.as_deref(), Some("#0ff"));
    }

    #[test]
    fn parse_inline_class_and_linkstyle_default() {
        let input = "flowchart LR\nclassDef hot fill:#f00\nA[Alpha]:::hot --> B\nB --> C\nlinkStyle default stroke:#0ff,stroke-width:3\nlinkStyle 1 stroke:#00f";
        let parsed = parse_mermaid(input).unwrap();
        let classes = parsed
            .graph
            .node_classes
            .get("A")
            .cloned()
            .unwrap_or_default();
        assert!(classes.iter().any(|c| c == "hot"));
        assert!(parsed.graph.edge_style_default.is_some());
        let edge_style = parsed.graph.edge_styles.get(&1).unwrap();
        assert_eq!(edge_style.stroke.as_deref(), Some("#00f"));
    }

    #[test]
    fn parse_edge_label_in_arrow() {
        let input = "flowchart LR\nA -- needs review --> B\nC --|ship it|--> D";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("needs review"));
        assert_eq!(parsed.graph.edges[1].label.as_deref(), Some("ship it"));
    }

    #[test]
    fn parse_compact_dotted_edge_label_without_spaces() {
        let input = "flowchart LR\nN01 -.audit.-> N16";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("audit"));
        assert_eq!(parsed.graph.edges[0].style, crate::ir::EdgeStyle::Dotted);
        assert!(parsed.graph.edges[0].arrow_end);
        assert!(parsed.graph.nodes.contains_key("N01"));
        assert!(parsed.graph.nodes.contains_key("N16"));
        assert!(!parsed.graph.nodes.contains_key(".audit"));
    }

    #[test]
    fn parse_compact_dotted_edge_label_with_dotted_ids() {
        let input = "flowchart LR\nsvc.api -.db-sync.-> db.main";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("db-sync"));
        assert!(parsed.graph.nodes.contains_key("svc.api"));
        assert!(parsed.graph.nodes.contains_key("db.main"));
        assert!(!parsed.graph.nodes.contains_key(".db-sync"));
    }

    #[test]
    fn parse_dotted_edge_label_with_br_and_hyphen() {
        // Issue #28: `-. Ingress-managed <br> load balancer .->` must
        // keep the whole label (including the <br>) intact instead of
        // splitting it at the hyphen or dots.
        let input = "graph LR;\n  client([client])-. Ingress-managed <br> load balancer .->ingress[Ingress];";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        let edge = &parsed.graph.edges[0];
        assert_eq!(edge.from, "client");
        assert_eq!(edge.to, "ingress");
        assert_eq!(
            edge.label.as_deref(),
            Some("Ingress-managed <br> load balancer")
        );
        assert_eq!(edge.style, crate::ir::EdgeStyle::Dotted);
        assert!(edge.arrow_end);
        assert_eq!(parsed.graph.nodes.len(), 2);
        assert!(!parsed.graph.nodes.contains_key("managed"));
    }

    #[test]
    fn parse_pipe_edge_label() {
        let input = "flowchart LR\nA -->|yes| B";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("yes"));
    }

    #[test]
    fn parse_pipe_edge_label_with_hyphen_does_not_create_phantom_nodes() {
        let input = "flowchart LR\nC3 -->|high-risk order| D2";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(
            parsed.graph.edges[0].label.as_deref(),
            Some("high-risk order")
        );
        assert!(parsed.graph.nodes.contains_key("C3"));
        assert!(parsed.graph.nodes.contains_key("D2"));
        assert!(!parsed.graph.nodes.contains_key("risk"));
        assert!(!parsed.graph.nodes.contains_key("|high"));
    }

    #[test]
    fn parse_pipe_edge_label_with_cross_decoration() {
        let input = "graph TD;A--x|text including URL space|B;";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(
            parsed.graph.edges[0].label.as_deref(),
            Some("text including URL space")
        );
        assert_eq!(
            parsed.graph.edges[0].end_decoration,
            Some(crate::ir::EdgeDecoration::Cross)
        );
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
        assert!(!parsed.graph.nodes.contains_key("x|text"));
    }

    #[test]
    fn parse_pipe_edge_label_with_circle_decoration() {
        let input = "graph TD;A--o|text space|B;";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("text space"));
        assert_eq!(
            parsed.graph.edges[0].end_decoration,
            Some(crate::ir::EdgeDecoration::Circle)
        );
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
        assert!(!parsed.graph.nodes.contains_key("o|text"));
    }

    #[test]
    fn parse_quoted_inline_edge_label() {
        let input = "flowchart LR\n  A[Node 1] -- \"Some text\" --> B[Node 2]";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 1);
        assert_eq!(parsed.graph.edges[0].label.as_deref(), Some("Some text"));
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
    }

    #[test]
    fn parse_multi_target_edges() {
        let input = "flowchart LR\nA --> B & C";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
        assert!(parsed.graph.nodes.contains_key("B"));
        assert!(parsed.graph.nodes.contains_key("C"));
    }

    #[test]
    fn parse_multi_source_edges() {
        let input = "flowchart LR\nA & B --> C";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
        assert!(parsed.graph.nodes.contains_key("C"));
    }

    #[test]
    fn parse_subgraph_style() {
        let input = "flowchart LR\nclassDef hot fill:#f00,stroke:#0f0\nsubgraph SG[Group]:::hot\nA --> B\nend\nclass SG hot\nstyle SG fill:#faf,stroke:#111";
        let parsed = parse_mermaid(input).unwrap();
        let style = parsed.graph.subgraph_styles.get("SG").unwrap();
        assert_eq!(style.fill.as_deref(), Some("#faf"));
        assert_eq!(style.stroke.as_deref(), Some("#111"));
        let classes = parsed.graph.subgraph_classes.get("SG").unwrap();
        assert!(classes.iter().any(|c| c == "hot"));
    }

    #[test]
    fn parse_semicolon_statements() {
        let input = "flowchart LR; A --> B; B --> C";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
    }

    #[test]
    fn parse_subgraph_single_token_id() {
        let input = "flowchart LR\nsubgraph Alpha\nA --> B\nend\nstyle Alpha fill:#fff";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.subgraphs.len(), 1);
        assert_eq!(parsed.graph.subgraphs[0].id.as_deref(), Some("Alpha"));
        assert!(parsed.graph.subgraph_styles.contains_key("Alpha"));
    }

    #[test]
    fn parse_style_multiple_nodes() {
        let input = "flowchart LR\nA-->B\nstyle A,B fill:#f00";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.node_styles.contains_key("A"));
        assert!(parsed.graph.node_styles.contains_key("B"));
    }

    #[test]
    fn parse_edge_decorations() {
        let input = "flowchart LR\nA o--o B\nC x--> D";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
        assert_eq!(
            parsed.graph.edges[0].start_decoration,
            Some(crate::ir::EdgeDecoration::Circle)
        );
        assert_eq!(
            parsed.graph.edges[0].end_decoration,
            Some(crate::ir::EdgeDecoration::Circle)
        );
        assert_eq!(
            parsed.graph.edges[1].start_decoration,
            Some(crate::ir::EdgeDecoration::Cross)
        );
        assert!(parsed.graph.edges[1].arrow_end);
    }

    #[test]
    fn parse_multiple_classes() {
        let input =
            "flowchart LR\nclassDef hot fill:#f00\nclassDef cold fill:#00f\nA\nclass A hot,cold";
        let parsed = parse_mermaid(input).unwrap();
        let classes = parsed.graph.node_classes.get("A").unwrap();
        assert!(classes.iter().any(|c| c == "hot"));
        assert!(classes.iter().any(|c| c == "cold"));
    }

    #[test]
    fn parse_node_id_with_dot() {
        let input = "flowchart LR\nsvc.api[Service] --> db.main[(DB)]";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.nodes.contains_key("svc.api"));
        assert!(parsed.graph.nodes.contains_key("db.main"));
    }

    #[test]
    fn parse_init_with_single_quotes() {
        let input = "%%{init: {'themeVariables': {'primaryColor': '#fff'}}}%%\nflowchart LR\nA-->B";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.init_config.is_some());
    }

    #[test]
    fn parses_click_directive() {
        let input = "flowchart LR\nA-->B\nclick A \"https://example.com\"";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.nodes.len(), 2);
        assert_eq!(parsed.graph.edges.len(), 1);
        let link = parsed.graph.node_links.get("A").unwrap();
        assert_eq!(link.url, "https://example.com");
        assert!(link.title.is_none());
        assert!(link.target.is_none());
    }

    #[test]
    fn strips_inline_comments() {
        let input = "flowchart LR\nA-->B %% comment\nB-->C";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.edges.len(), 2);
    }

    #[test]
    fn parse_link_style_whitespace_indexes() {
        let input = "flowchart LR\nA-->B\nB-->C\nlinkStyle 0 1 stroke:#0f0";
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.edge_styles.contains_key(&0));
        assert!(parsed.graph.edge_styles.contains_key(&1));
    }

    #[test]
    fn parse_emoji_in_node_label() {
        // Emoji characters are multi-byte UTF-8, this tests that mask_bracket_content
        // preserves byte positions correctly when masking content inside brackets
        let input = r#"flowchart LR
    YT -->|"Streams audio"| Speaker["🔊"]
    A["🎵 Music"] --> B["🔈 Sound"]"#;
        let parsed = parse_mermaid(input).unwrap();
        assert!(parsed.graph.nodes.contains_key("Speaker"));
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
        assert!(parsed.graph.nodes.contains_key("YT"));
        assert_eq!(parsed.graph.edges.len(), 2);
    }
}
