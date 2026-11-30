use super::{ParseOutput, preprocess_input};
use crate::ir::{DiagramKind, Direction, Graph, Subgraph};
use anyhow::Result;

fn extract_frontmatter_value(input: &str, key: &str) -> Option<String> {
    let mut in_frontmatter = false;
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            if in_frontmatter {
                return None;
            }
            in_frontmatter = true;
            continue;
        }
        if in_frontmatter
            && let Some((k, v)) = trimmed.split_once(':')
            && k.trim() == key
        {
            let val = v.trim().to_string();
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    None
}

pub(super) fn parse_gantt_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Gantt;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;

    graph.gantt_display_mode = extract_frontmatter_value(input, "displayMode");

    let mut current_section: Option<usize> = None;
    let mut current_section_name: Option<String> = None;
    let mut last_task: Option<String> = None;

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("gantt") {
            continue;
        }
        if lower.starts_with("title") {
            let title = line.get(5..).unwrap_or("").trim();
            if !title.is_empty() {
                graph.gantt_title = Some(title.to_string());
            }
            continue;
        }
        if lower.starts_with("dateformat")
            || lower.starts_with("axisformat")
            || lower.starts_with("tickinterval")
            || lower.starts_with("todaymarker")
            || lower.starts_with("excludes")
            || lower.starts_with("includes")
        {
            continue;
        }
        if lower.starts_with("section") {
            let label = line.get(7..).unwrap_or("").trim();
            let id = format!("section_{}", graph.subgraphs.len());
            graph.subgraphs.push(Subgraph {
                id: Some(id),
                label: label.to_string(),
                nodes: Vec::new(),
                direction: None,
                icon: None,
            });
            current_section = Some(graph.subgraphs.len() - 1);
            current_section_name = Some(label.to_string());
            graph.gantt_sections.push(label.to_string());
            last_task = None;
            continue;
        }

        if let Some((task_label, meta)) = line.split_once(':') {
            let label = task_label.trim();
            if label.is_empty() {
                continue;
            }
            let (id, details, after, status) = parse_gantt_task_meta(meta);
            let node_id = id
                .clone()
                .unwrap_or_else(|| format!("gantt_{}", graph.nodes.len()));
            let mut node_label = label.to_string();
            if !details.is_empty() {
                node_label.push_str(&format!("\n{}", details.join(" | ")));
            }

            // Add to gantt_tasks
            let (start, duration) = extract_gantt_timing(&details);
            graph.gantt_tasks.push(crate::ir::GanttTask {
                id: node_id.clone(),
                label: label.to_string(),
                start,
                duration,
                after: after.clone(),
                section: current_section_name.clone(),
                status,
            });

            graph.ensure_node(
                &node_id,
                Some(node_label),
                Some(crate::ir::NodeShape::Rectangle),
            );
            if let Some(idx) = current_section
                && let Some(subgraph) = graph.subgraphs.get_mut(idx)
            {
                subgraph.nodes.push(node_id.clone());
            }

            if let Some(after_id) = after {
                graph.ensure_node(&after_id, None, Some(crate::ir::NodeShape::Rectangle));
                graph.edges.push(crate::ir::Edge {
                    id: None,
                    from: after_id,
                    to: node_id.clone(),
                    label: None,
                    start_label: None,
                    end_label: None,
                    directed: true,
                    arrow_start: false,
                    arrow_end: true,
                    arrow_start_kind: None,
                    arrow_end_kind: None,
                    start_decoration: None,
                    end_decoration: None,
                    style: crate::ir::EdgeStyle::Solid,
                });
            } else if let Some(prev) = last_task.take() {
                graph.edges.push(crate::ir::Edge {
                    id: None,
                    from: prev,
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

            last_task = Some(node_id);
        }
    }

    Ok(ParseOutput { graph, init_config })
}

fn parse_gantt_task_meta(
    meta: &str,
) -> (
    Option<String>,
    Vec<String>,
    Option<String>,
    Option<crate::ir::GanttStatus>,
) {
    let mut id: Option<String> = None;
    let mut details: Vec<String> = Vec::new();
    let mut after: Option<String> = None;
    let mut status: Option<crate::ir::GanttStatus> = None;

    for raw_token in meta.split(',') {
        let token = raw_token.trim();
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("after ") {
            let dep = rest.trim().to_string();
            if !dep.is_empty() {
                after = Some(dep);
            }
            continue;
        }
        if let Some(token_status) = gantt_status_from_token(&lower) {
            status = Some(token_status);
            details.push(token.to_string());
            continue;
        }
        if looks_like_date(token) || looks_like_duration(token) {
            details.push(token.to_string());
            continue;
        }
        if id.is_none() {
            id = Some(token.to_string());
        } else {
            details.push(token.to_string());
        }
    }

    (id, details, after, status)
}

fn gantt_status_from_token(token: &str) -> Option<crate::ir::GanttStatus> {
    match token {
        "done" => Some(crate::ir::GanttStatus::Done),
        "active" => Some(crate::ir::GanttStatus::Active),
        "crit" => Some(crate::ir::GanttStatus::Crit),
        "milestone" => Some(crate::ir::GanttStatus::Milestone),
        _ => None,
    }
}

fn looks_like_date(token: &str) -> bool {
    token.contains('-') || token.contains('/') || token.contains('.')
}

fn looks_like_duration(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    // A duration is a number followed by a unit (d/h/w/m/y), e.g. "7d", "1.5w".
    // Requiring the leading digits avoids misreading task ids that merely end
    // in one of those letters (e.g. "arch" ending in 'h', "day" in 'y').
    let unit = lower.chars().last();
    if !matches!(
        unit,
        Some('d') | Some('h') | Some('w') | Some('m') | Some('y')
    ) {
        return false;
    }
    let digits = &lower[..lower.len() - 1];
    !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
        && digits.chars().any(|c| c.is_ascii_digit())
}

fn extract_gantt_timing(details: &[String]) -> (Option<String>, Option<String>) {
    let mut start: Option<String> = None;
    let mut duration: Option<String> = None;
    for detail in details {
        if looks_like_date(detail) && start.is_none() {
            start = Some(detail.clone());
        } else if looks_like_duration(detail) && duration.is_none() {
            duration = Some(detail.clone());
        }
    }
    (start, duration)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_gantt_basic() {
        let input = "gantt\n  title Plan\n  section Alpha\n  Task A : done, a1, 2020-01-01, 5d\n  Task B : after a1, 3d";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Gantt);
        assert!(parsed.graph.nodes.len() >= 2);
        assert_eq!(parsed.graph.edges.len(), 1);
    }

    #[test]
    fn parse_gantt_frontmatter_display_mode() {
        let input = "---\ndisplayMode: compact\n---\ngantt\n  title Plan\n  section Alpha\n  Task A : a1, 2020-01-01, 5d";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Gantt);
        assert_eq!(parsed.graph.gantt_display_mode.as_deref(), Some("compact"),);
        assert!(
            !parsed
                .graph
                .gantt_tasks
                .iter()
                .any(|t| t.label.contains("displayMode")),
            "displayMode should not appear as a task"
        );
    }
}
