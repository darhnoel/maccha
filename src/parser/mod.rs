mod architecture;
mod block;
mod c4;
mod class;
mod er;
mod flowchart;
mod gantt;
mod gitgraph;
mod graph_syntax;
mod journey;
mod kanban;
mod mindmap;
mod packet;
mod pie;
mod quadrant;
mod radar;
mod requirement;
mod sankey;
mod sequence;
mod state;
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::{Result, bail};
use architecture::parse_architecture_diagram;
use block::parse_block_diagram;
use c4::parse_c4_diagram;
use class::parse_class_diagram;
use er::parse_er_diagram;
use flowchart::parse_flowchart;
use gantt::parse_gantt_diagram;
use gitgraph::parse_gitgraph_diagram;
use journey::parse_journey_diagram;
use kanban::parse_kanban_diagram;
use mindmap::parse_mindmap_diagram;
use once_cell::sync::Lazy;
use packet::parse_packet_diagram;
use pie::parse_pie_diagram;
use quadrant::parse_quadrant_diagram;
use radar::parse_radar_diagram;
use regex::Regex;
use requirement::parse_requirement_diagram;
use sankey::parse_sankey_diagram;
use sequence::{ensure_sequence_node, parse_sequence_diagram};
use state::parse_state_diagram;
use std::collections::HashMap;

static INIT_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^%%\{\s*init\s*:\s*(\{.*\})\s*\}%%").unwrap());

static ARROW_TOKEN_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"<[-.=ox]*[-=]+[-.=ox]*>|<[-.=ox]*[-=]+[-.=ox]*|[-.=ox]*[-=]+[-.=ox]*>|[-.=ox]*[-=]+[-.=ox]*").unwrap()
});

#[derive(Debug, Default)]
pub struct ParseOutput {
    pub graph: Graph,
    pub init_config: Option<serde_json::Value>,
}

pub fn parse_mermaid(input: &str) -> Result<ParseOutput> {
    validate_init_directives(input)?;
    let Some(kind) = detect_diagram_kind(input) else {
        bail!("unknown or missing Mermaid diagram header");
    };
    match kind {
        DiagramKind::Class => parse_class_diagram(input),
        DiagramKind::State => parse_state_diagram(input),
        DiagramKind::Sequence => parse_sequence_diagram(input),
        DiagramKind::Er => parse_er_diagram(input),
        DiagramKind::Pie => parse_pie_diagram(input),
        DiagramKind::Mindmap => parse_mindmap_diagram(input),
        DiagramKind::Journey => parse_journey_diagram(input),
        DiagramKind::Timeline => parse_timeline_diagram(input),
        DiagramKind::Gantt => parse_gantt_diagram(input),
        DiagramKind::Requirement => parse_requirement_diagram(input),
        DiagramKind::GitGraph => parse_gitgraph_diagram(input),
        DiagramKind::C4 => parse_c4_diagram(input),
        DiagramKind::Sankey => parse_sankey_diagram(input),
        DiagramKind::Quadrant => parse_quadrant_diagram(input),
        DiagramKind::ZenUML => parse_zenuml_diagram(input),
        DiagramKind::Block => parse_block_diagram(input),
        DiagramKind::Packet => parse_packet_diagram(input),
        DiagramKind::Kanban => parse_kanban_diagram(input),
        DiagramKind::Architecture => parse_architecture_diagram(input),
        DiagramKind::Radar => parse_radar_diagram(input),
        DiagramKind::Treemap => parse_treemap_diagram(input),
        DiagramKind::XYChart => parse_xy_chart_diagram(input),
        DiagramKind::Flowchart => parse_flowchart(input),
    }
}

fn validate_init_directives(input: &str) -> Result<()> {
    let mut in_frontmatter = false;
    for raw_line in input.lines() {
        let trimmed_line = raw_line.trim();
        if trimmed_line.is_empty() {
            continue;
        }
        if trimmed_line == "---" {
            in_frontmatter = !in_frontmatter;
            continue;
        }
        if in_frontmatter {
            continue;
        }
        let _ = parse_init_directive(trimmed_line)?;
    }
    Ok(())
}

fn detect_diagram_kind(input: &str) -> Option<DiagramKind> {
    let mut in_frontmatter = false;
    for raw_line in input.lines() {
        let trimmed_line = raw_line.trim();
        if trimmed_line.is_empty() {
            continue;
        }
        if trimmed_line == "---" {
            in_frontmatter = !in_frontmatter;
            continue;
        }
        if in_frontmatter {
            continue;
        }
        if trimmed_line.starts_with("%%") {
            continue;
        }
        if trimmed_line.starts_with("%%{") {
            continue;
        }
        let without_comment = strip_trailing_comment(trimmed_line);
        if without_comment.is_empty() {
            continue;
        }
        let lower = without_comment.to_ascii_lowercase();
        if starts_with_diagram_header(&lower, "sequencediagram") {
            return Some(DiagramKind::Sequence);
        }
        if starts_with_diagram_header(&lower, "classdiagram") {
            return Some(DiagramKind::Class);
        }
        if starts_with_diagram_header(&lower, "statediagram") {
            return Some(DiagramKind::State);
        }
        if starts_with_diagram_header(&lower, "erdiagram") {
            return Some(DiagramKind::Er);
        }
        if starts_with_diagram_header(&lower, "pie") {
            return Some(DiagramKind::Pie);
        }
        if starts_with_diagram_header(&lower, "mindmap") {
            return Some(DiagramKind::Mindmap);
        }
        if starts_with_diagram_header(&lower, "journey") {
            return Some(DiagramKind::Journey);
        }
        if starts_with_diagram_header(&lower, "timeline") {
            return Some(DiagramKind::Timeline);
        }
        if starts_with_diagram_header(&lower, "gantt") {
            return Some(DiagramKind::Gantt);
        }
        if starts_with_diagram_header(&lower, "requirementdiagram") {
            return Some(DiagramKind::Requirement);
        }
        if starts_with_diagram_header(&lower, "gitgraph") {
            return Some(DiagramKind::GitGraph);
        }
        if starts_with_c4_header(&lower) {
            return Some(DiagramKind::C4);
        }
        if starts_with_diagram_header(&lower, "sankey") {
            return Some(DiagramKind::Sankey);
        }
        if starts_with_diagram_header(&lower, "quadrantchart") {
            return Some(DiagramKind::Quadrant);
        }
        if starts_with_diagram_header(&lower, "zenuml") {
            return Some(DiagramKind::ZenUML);
        }
        if starts_with_diagram_header(&lower, "block") {
            return Some(DiagramKind::Block);
        }
        if starts_with_diagram_header(&lower, "packet") {
            return Some(DiagramKind::Packet);
        }
        if starts_with_diagram_header(&lower, "kanban") {
            return Some(DiagramKind::Kanban);
        }
        if starts_with_diagram_header(&lower, "architecture") {
            return Some(DiagramKind::Architecture);
        }
        if starts_with_diagram_header(&lower, "radar") {
            return Some(DiagramKind::Radar);
        }
        if starts_with_diagram_header(&lower, "treemap") {
            return Some(DiagramKind::Treemap);
        }
        if starts_with_diagram_header(&lower, "xychart") {
            return Some(DiagramKind::XYChart);
        }
        if starts_with_diagram_header(&lower, "flowchart")
            || starts_with_diagram_header(&lower, "graph")
        {
            return Some(DiagramKind::Flowchart);
        }
        if looks_like_flowchart_edge_syntax(&without_comment) {
            return Some(DiagramKind::Flowchart);
        }
        return None;
    }
    None
}

fn starts_with_diagram_header(line: &str, keyword: &str) -> bool {
    let Some(rest) = line.strip_prefix(keyword) else {
        return false;
    };
    rest.chars()
        .next()
        .is_none_or(|ch| !ch.is_ascii_alphanumeric())
}

fn starts_with_c4_header(line: &str) -> bool {
    [
        "c4",
        "c4context",
        "c4container",
        "c4component",
        "c4dynamic",
        "c4deployment",
    ]
    .iter()
    .any(|keyword| starts_with_diagram_header(line, keyword))
}

fn parse_init_directive(trimmed_line: &str) -> Result<Option<serde_json::Value>> {
    if let Some(caps) = INIT_RE.captures(trimmed_line) {
        if let Some(json_str) = caps.get(1).map(|m| m.as_str()) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(json_str) {
                return Ok(Some(value));
            }
            if let Ok(value) = json5::from_str::<serde_json::Value>(json_str) {
                return Ok(Some(value));
            }
            bail!("invalid Mermaid init directive: could not parse JSON/JSON5 config");
        }
        bail!("invalid Mermaid init directive: missing config object");
    }

    if trimmed_line.starts_with("%%{") && trimmed_line.to_ascii_lowercase().contains("init") {
        bail!("invalid Mermaid init directive syntax");
    }

    Ok(None)
}

fn looks_like_flowchart_edge_syntax(line: &str) -> bool {
    ARROW_TOKEN_RE.is_match(&mask_bracket_content(line))
}

fn has_missing_flowchart_edge_endpoint(line: &str) -> bool {
    let masked = mask_bracket_content(line);
    let trimmed = masked.trim();
    ARROW_TOKEN_RE
        .find_iter(trimmed)
        .any(|m| trimmed[..m.start()].trim().is_empty() || trimmed[m.end()..].trim().is_empty())
}

fn preprocess_input(input: &str) -> Result<(Vec<String>, Option<serde_json::Value>)> {
    let mut init_config: Option<serde_json::Value> = None;
    let mut lines = Vec::new();
    let mut in_frontmatter = false;

    for raw_line in input.lines() {
        let trimmed_line = raw_line.trim();
        if trimmed_line.is_empty() {
            continue;
        }
        if trimmed_line == "---" {
            in_frontmatter = !in_frontmatter;
            continue;
        }
        if in_frontmatter {
            continue;
        }
        if let Some(value) = parse_init_directive(trimmed_line)? {
            init_config = Some(value);
            continue;
        }
        if trimmed_line.starts_with("%%") {
            continue;
        }
        let without_comment = strip_trailing_comment(trimmed_line);
        if without_comment.is_empty() {
            continue;
        }
        lines.push(without_comment.to_string());
    }

    Ok((lines, init_config))
}

fn preprocess_input_keep_indent(input: &str) -> Result<(Vec<String>, Option<serde_json::Value>)> {
    let mut init_config: Option<serde_json::Value> = None;
    let mut lines = Vec::new();
    let mut in_frontmatter = false;

    for raw_line in input.lines() {
        let trimmed_line = raw_line.trim();
        if trimmed_line.is_empty() {
            continue;
        }
        if trimmed_line == "---" {
            in_frontmatter = !in_frontmatter;
            continue;
        }
        if in_frontmatter {
            continue;
        }
        if let Some(value) = parse_init_directive(trimmed_line)? {
            init_config = Some(value);
            continue;
        }
        if trimmed_line.starts_with("%%") {
            continue;
        }
        let without_comment = strip_trailing_comment_keep_indent(raw_line);
        if without_comment.trim().is_empty() {
            continue;
        }
        lines.push(without_comment);
    }

    Ok((lines, init_config))
}

fn split_label(input: &str) -> (String, Option<String>) {
    if let Some((left, right)) = input.split_once(':') {
        let label = right.trim();
        let target = left.trim();
        if !label.is_empty() {
            return (target.to_string(), Some(label.to_string()));
        }
        return (target.to_string(), None);
    }
    (input.trim().to_string(), None)
}

fn parse_timeline_header_direction(line: &str) -> Option<Direction> {
    let mut parts = line.split_whitespace();
    let header = parts.next()?;
    if !header.eq_ignore_ascii_case("timeline") {
        return None;
    }
    parts.next().and_then(Direction::from_timeline_token)
}

fn parse_timeline_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Timeline;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;

    let mut current_section: Option<String> = None;
    let mut pending_time: Option<String> = None;
    let mut pending_events: Vec<String> = Vec::new();

    let flush_pending = |graph: &mut Graph,
                         pending_time: &mut Option<String>,
                         pending_events: &mut Vec<String>,
                         current_section: &Option<String>| {
        if let Some(time) = pending_time.take() {
            graph.timeline.events.push(crate::ir::TimelineEvent {
                time,
                events: std::mem::take(pending_events),
                section: current_section.clone(),
            });
        }
        pending_events.clear();
    };

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("timeline") {
            if let Some(direction) = parse_timeline_header_direction(line) {
                graph.direction = direction;
                graph.timeline.direction = Some(direction);
            }
            continue;
        }
        if lower.starts_with("title") {
            let rest = line.get(5..).unwrap_or("").trim();
            if !rest.is_empty() {
                graph.timeline.title = Some(strip_quotes(rest));
            }
            continue;
        }
        if lower.starts_with("section") {
            // Flush any pending event before starting new section
            flush_pending(
                &mut graph,
                &mut pending_time,
                &mut pending_events,
                &current_section,
            );

            let label = line.get(7..).unwrap_or("").trim();
            graph.timeline.sections.push(label.to_string());
            current_section = Some(label.to_string());
            continue;
        }

        // Parse timeline event line: "time : event" or "time : event1 : event2"
        if let Some(colon_idx) = line.find(':') {
            let time_part = line[..colon_idx].trim();
            let events_part = line[colon_idx + 1..].trim();

            if !time_part.is_empty() {
                // New time entry - flush any previous
                flush_pending(
                    &mut graph,
                    &mut pending_time,
                    &mut pending_events,
                    &current_section,
                );
                pending_time = Some(time_part.to_string());

                // Parse events (can be multiple separated by :)
                for event in events_part.split(':') {
                    let event = event.trim();
                    if !event.is_empty() {
                        pending_events.push(event.to_string());
                    }
                }
            }
        }
    }

    // Flush any remaining pending event
    flush_pending(
        &mut graph,
        &mut pending_time,
        &mut pending_events,
        &current_section,
    );

    Ok(ParseOutput { graph, init_config })
}

fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in input.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            current.push(ch);
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            current.push(ch);
            continue;
        }
        if ch == ',' {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                args.push(trimmed.to_string());
            }
            current.clear();
            continue;
        }
        current.push(ch);
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        args.push(trimmed.to_string());
    }
    args
}

fn parse_zenuml_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::ZenUML;
    let (lines, init_config) = preprocess_input(input)?;
    let mut order: Vec<String> = Vec::new();
    let labels: HashMap<String, String> = HashMap::new();

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("zenuml") || lower.starts_with("title") {
            continue;
        }
        if let Some((from, to, label, style)) = parse_zenuml_message_line(line) {
            ensure_sequence_node(&mut graph, &labels, &from, None);
            ensure_sequence_node(&mut graph, &labels, &to, None);
            if !order.contains(&from) {
                order.push(from.clone());
            }
            if !order.contains(&to) {
                order.push(to.clone());
            }
            graph.edges.push(crate::ir::Edge {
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
        }
    }

    graph.sequence_participants = order;

    Ok(ParseOutput { graph, init_config })
}

fn parse_zenuml_message_line(
    line: &str,
) -> Option<(String, String, Option<String>, crate::ir::EdgeStyle)> {
    let arrows = ["-->>", "->>", "-->", "->", "==>", "=>"];
    let mut found = None;
    for arrow in &arrows {
        if let Some(idx) = line.find(arrow) {
            found = Some((idx, *arrow));
            break;
        }
    }
    let (idx, arrow) = found?;
    let left = line[..idx].trim();
    let rest = line[idx + arrow.len()..].trim();
    if left.is_empty() || rest.is_empty() {
        return None;
    }
    let (right, label) = if let Some((r, l)) = rest.split_once(':') {
        let lbl = l.trim();
        let lbl = if lbl.is_empty() {
            None
        } else {
            Some(lbl.to_string())
        };
        (r.trim(), lbl)
    } else {
        (rest, None)
    };
    if right.is_empty() {
        return None;
    }
    let style = if arrow.contains("--") {
        crate::ir::EdgeStyle::Dotted
    } else {
        crate::ir::EdgeStyle::Solid
    };
    Some((left.to_string(), right.to_string(), label, style))
}

fn parse_treemap_diagram(input: &str) -> Result<ParseOutput> {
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

fn parse_xy_chart_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::XYChart;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("xychart") {
            continue;
        }
        if lower.starts_with("title") {
            let rest = line.get(5..).unwrap_or("").trim();
            if !rest.is_empty() {
                graph.xychart.title = Some(strip_quotes(rest));
            }
            continue;
        }
        if lower.starts_with("x-axis") {
            let rest = line.get(6..).unwrap_or("").trim();
            // Check if it's a label followed by categories or just categories
            if let Some(bracket_idx) = rest.find('[') {
                let label_part = rest[..bracket_idx].trim();
                if !label_part.is_empty() {
                    graph.xychart.x_axis_label = Some(strip_quotes(label_part));
                }
                graph.xychart.x_axis_categories = parse_xy_axis_categories(&rest[bracket_idx..]);
            } else {
                // Just categories without brackets or a label
                graph.xychart.x_axis_categories = parse_xy_axis_categories(rest);
            }
            continue;
        }
        if lower.starts_with("y-axis") {
            let rest = line.get(6..).unwrap_or("").trim();
            if !rest.is_empty() {
                // Parse y-axis which can have label and/or range
                // Format: y-axis "Label" min --> max  OR  y-axis min --> max  OR  y-axis "Label"
                let rest_lower = rest.to_ascii_lowercase();
                if let Some(arrow_idx) = rest_lower.find("-->") {
                    // Has range
                    let before_arrow = rest[..arrow_idx].trim();
                    let after_arrow = rest[arrow_idx + 3..].trim();

                    // Parse min value (might have label before it)
                    let min_str = before_arrow.split_whitespace().last().unwrap_or("0");
                    if let Ok(min) = min_str.parse::<f32>() {
                        graph.xychart.y_axis_min = Some(min);
                    }
                    if let Ok(max) = after_arrow.parse::<f32>() {
                        graph.xychart.y_axis_max = Some(max);
                    }
                    // Check for label before the min value
                    let label_part = before_arrow.trim_end_matches(min_str).trim();
                    if !label_part.is_empty() {
                        graph.xychart.y_axis_label = Some(strip_quotes(label_part));
                    }
                } else {
                    graph.xychart.y_axis_label = Some(strip_quotes(rest));
                }
            }
            continue;
        }
        if let Some((series_kind, label, values)) = parse_xy_series_line_v2(line) {
            graph.xychart.series.push(crate::ir::XYSeries {
                kind: series_kind,
                label,
                values,
            });
        }
    }

    Ok(ParseOutput { graph, init_config })
}

fn parse_xy_series_line_v2(
    line: &str,
) -> Option<(crate::ir::XYSeriesKind, Option<String>, Vec<f32>)> {
    let lower = line.to_ascii_lowercase();
    let (kind, rest) = if lower.starts_with("bar") {
        (
            crate::ir::XYSeriesKind::Bar,
            line.get(3..).unwrap_or("").trim(),
        )
    } else if lower.starts_with("line") {
        (
            crate::ir::XYSeriesKind::Line,
            line.get(4..).unwrap_or("").trim(),
        )
    } else {
        return None;
    };

    // Parse optional label and values: [1, 2, 3] or "Label" [1, 2, 3]
    let (label, values_str) = if let Some(bracket_idx) = rest.find('[') {
        let label_part = rest[..bracket_idx].trim();
        let label = if label_part.is_empty() {
            None
        } else {
            Some(strip_quotes(label_part))
        };
        (label, &rest[bracket_idx..])
    } else {
        (None, rest)
    };

    let values: Vec<f32> = values_str
        .trim_matches(|ch| ch == '[' || ch == ']')
        .split(',')
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect();

    if values.is_empty() {
        None
    } else {
        Some((kind, label, values))
    }
}

fn parse_xy_axis_categories(rest: &str) -> Vec<String> {
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let categories = if let Some(open) = trimmed.find('[') {
        if let Some(close) = trimmed.rfind(']') {
            if close > open {
                &trimmed[open + 1..close]
            } else {
                trimmed
            }
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    split_args(categories)
        .into_iter()
        .map(|value| {
            let cleaned = value
                .trim()
                .trim_matches(|ch| ch == '[' || ch == ']')
                .trim();
            strip_quotes(cleaned)
        })
        .filter(|value| !value.is_empty())
        .collect()
}

#[allow(dead_code)]
fn parse_xy_series_line(line: &str) -> Option<(String, Vec<String>)> {
    let mut parts = line.splitn(2, ' ');
    let series = parts.next()?.trim().to_string();
    let rest = parts.next()?.trim();
    let values = rest
        .trim_matches(|ch| ch == '[' || ch == ']')
        .split(',')
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    if series.is_empty() {
        None
    } else {
        Some((series, values))
    }
}

fn strip_trailing_comment(line: &str) -> String {
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            out.push(ch);
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            out.push(ch);
            continue;
        }
        if ch == '%'
            && let Some('%') = chars.peek().copied()
        {
            break;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn strip_trailing_comment_keep_indent(line: &str) -> String {
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            out.push(ch);
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            out.push(ch);
            continue;
        }
        if ch == '%'
            && let Some('%') = chars.peek().copied()
        {
            break;
        }
        out.push(ch);
    }
    out.trim_end().to_string()
}

/// Mask content inside brackets to prevent edge detection from matching dashes in labels.
/// Returns a string where characters inside [...], (...), {...}, "...", '...' are replaced with spaces.
fn mask_bracket_content(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut depth_square = 0;
    let mut depth_paren = 0;
    let mut depth_curly = 0;
    let mut in_double_quote = false;
    let mut in_single_quote = false;
    let mut prev_char = '\0';

    for ch in line.chars() {
        let in_bracket = depth_square > 0 || depth_paren > 0 || depth_curly > 0;
        let in_quote = in_double_quote || in_single_quote;

        match ch {
            '[' if !in_quote => {
                depth_square += 1;
                result.push(ch);
            }
            ']' if !in_quote && depth_square > 0 => {
                depth_square -= 1;
                result.push(ch);
            }
            '(' if !in_quote && !in_bracket => {
                depth_paren += 1;
                result.push(ch);
            }
            ')' if !in_quote && depth_paren > 0 => {
                depth_paren -= 1;
                result.push(ch);
            }
            '{' if !in_quote && !in_bracket => {
                depth_curly += 1;
                result.push(ch);
            }
            '}' if !in_quote && depth_curly > 0 => {
                depth_curly -= 1;
                result.push(ch);
            }
            '"' if prev_char != '\\' => {
                in_double_quote = !in_double_quote;
                if in_bracket || in_quote {
                    // Preserve byte length by adding spaces equal to character's UTF-8 byte count
                    for _ in 0..ch.len_utf8() {
                        result.push(' ');
                    }
                } else {
                    result.push(ch);
                }
            }
            '\'' if prev_char != '\\' => {
                in_single_quote = !in_single_quote;
                if in_bracket || in_quote {
                    // Preserve byte length by adding spaces equal to character's UTF-8 byte count
                    for _ in 0..ch.len_utf8() {
                        result.push(' ');
                    }
                } else {
                    result.push(ch);
                }
            }
            _ => {
                if in_bracket || in_quote {
                    // Preserve byte length by adding spaces equal to character's UTF-8 byte count
                    for _ in 0..ch.len_utf8() {
                        result.push(' ');
                    }
                } else {
                    result.push(ch);
                }
            }
        }
        prev_char = ch;
    }
    result
}

fn strip_quotes(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].to_string()
    } else if trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn count_indent(line: &str) -> usize {
    let mut count = 0;
    for ch in line.chars() {
        match ch {
            ' ' => count += 1,
            '\t' => count += 2,
            _ => break,
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::DiagramKind;

    #[test]
    fn bare_edge_shorthand_is_still_accepted_as_flowchart() {
        let parsed = parse_mermaid("A --> B").unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Flowchart);
        assert_eq!(parsed.graph.edges.len(), 1);
    }

    #[test]
    fn malformed_flowchart_edges_are_errors() {
        for input in ["flowchart LR\nA-->\n", "flowchart LR\n-->B\n"] {
            assert!(
                parse_mermaid(input).is_err(),
                "malformed edge should fail: {input:?}"
            );
        }
    }

    #[test]
    fn unknown_non_mermaid_input_is_an_error() {
        assert!(parse_mermaid("notMermaid\nA --> B").is_err());
    }

    #[test]
    fn invalid_header_prefixes_are_not_accepted() {
        for input in [
            "piece of text\nA-->B",
            "graphite LR\nA-->B",
            "flowchartish LR\nA-->B",
            "classDiagramExtra\nA-->B",
            "sequenceDiagramExtra\nA->>B: hi",
            "stateDiagramExtra\nA --> B",
            "erDiagramExtra\nA ||--|| B : owns",
            "quadrantChartExtra\nP: [0.5, 0.5]",
            "blockbuster\nA --> B",
            "c4not\nPerson(a, \"A\")",
        ] {
            assert!(
                parse_mermaid(input).is_err(),
                "invalid header accepted: {input:?}"
            );
        }
    }

    #[test]
    fn beta_and_c4_headers_remain_accepted() {
        for input in [
            "stateDiagram-v2\nA --> B",
            "xychart-beta\nx-axis [a]\nbar [1]",
            "block-beta\nA --> B",
            "C4Context\nPerson(a, \"A\")",
            "pie showData\nA: 1",
        ] {
            assert!(
                parse_mermaid(input).is_ok(),
                "valid header rejected: {input:?}"
            );
        }
    }

    #[test]
    fn invalid_init_directive_is_an_error() {
        let err = parse_mermaid("%%{init: {invalid json}}%%\nflowchart LR\nA-->B")
            .expect_err("invalid init directive should fail before rendering");
        assert!(
            err.to_string().contains("invalid Mermaid init directive"),
            "unexpected error: {err:#}"
        );
    }

    #[test]
    fn preprocess_keep_indent_skips_yaml_frontmatter() {
        let input = "---\ntitle: Roadmap\ndisplayMode: compact\n---\nmindmap\n  root\n    child";
        let (lines, init_config) = preprocess_input_keep_indent(input).unwrap();

        assert_eq!(init_config, None);
        assert_eq!(lines, vec!["mindmap", "  root", "    child"]);
    }

    #[test]
    fn parse_indent_sensitive_diagram_with_frontmatter() {
        let input = "---\ntitle: Roadmap\n---\nmindmap\n  root\n    child";
        let parsed = parse_mermaid(input).unwrap();

        assert_eq!(parsed.graph.kind, DiagramKind::Mindmap);
        assert!(parsed.graph.nodes.contains_key("root"));
        assert!(parsed.graph.nodes.contains_key("child"));
    }

    #[test]
    fn indent_sensitive_diagrams_skip_yaml_frontmatter() {
        for input in [
            "---\ntitle: Hidden\n---\nmindmap\n  root\n    Child",
            "---\ntitle: Hidden\n---\nkanban\n  Todo\n    [Task]",
            "---\ntitle: Hidden\n---\ntreemap-beta\n  Root\n    Leaf: 1",
        ] {
            let parsed = parse_mermaid(input).unwrap();
            assert!(
                parsed.graph.nodes.values().all(|node| {
                    !node.id.contains("Hidden")
                        && !node.id.contains("title:")
                        && !node.label.contains("Hidden")
                        && !node.label.contains("title:")
                }),
                "frontmatter leaked into parsed nodes for {input:?}"
            );
        }
    }

    #[test]
    fn parse_timeline_basic() {
        let input = "timeline\n  title History\n  2020 : Launch\n  2021 : Growth";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Timeline);
        assert_eq!(parsed.graph.timeline.direction, None);
        assert_eq!(parsed.graph.timeline.events.len(), 2);
        assert_eq!(parsed.graph.timeline.title.as_deref(), Some("History"));
        assert_eq!(parsed.graph.timeline.events[0].time, "2020");
        assert_eq!(parsed.graph.timeline.events[0].events, vec!["Launch"]);
    }

    #[test]
    fn parse_timeline_direction_headers() {
        let parsed = parse_mermaid("timeline TD\n  2020 : Launch").unwrap();
        assert_eq!(parsed.graph.direction, Direction::TopDown);
        assert_eq!(parsed.graph.timeline.direction, Some(Direction::TopDown));

        let parsed = parse_mermaid("timeline LR\n  2020 : Launch").unwrap();
        assert_eq!(parsed.graph.direction, Direction::LeftRight);
        assert_eq!(parsed.graph.timeline.direction, Some(Direction::LeftRight));
    }

    #[test]
    fn parse_zenuml_basic() {
        let input = "zenuml\n  Alice->Bob: Hello\n  Bob-->Alice: Reply";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::ZenUML);
        assert_eq!(parsed.graph.sequence_participants.len(), 2);
        assert_eq!(parsed.graph.edges.len(), 2);
    }

    #[test]
    fn parse_treemap_basic() {
        let input = "treemap-beta\n  Root: 100\n    Child: 40";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Treemap);
        assert_eq!(parsed.graph.nodes.len(), 2);
        assert_eq!(parsed.graph.edges.len(), 1);
    }

    #[test]
    fn parse_xy_chart_basic() {
        let input = "xychart-beta\n  x-axis Q1, Q2\n  y-axis Units\n  bar [10, 20]";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::XYChart);
        let xychart = &parsed.graph.xychart;
        assert_eq!(xychart.x_axis_categories, vec!["Q1", "Q2"]);
        assert_eq!(xychart.y_axis_label.as_deref(), Some("Units"));
        assert_eq!(xychart.series.len(), 1);
    }

    #[test]
    fn mask_bracket_content_preserves_byte_positions() {
        // Test that masking preserves byte length for proper regex extraction
        let line = r#"Speaker["🔊"]"#;
        let masked = super::mask_bracket_content(line);
        assert_eq!(
            line.len(),
            masked.len(),
            "masked string should have same byte length as original"
        );
    }
}
