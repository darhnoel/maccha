use super::{ParseOutput, preprocess_input, strip_quotes};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;

fn parse_timeline_header_direction(line: &str) -> Option<Direction> {
    let mut parts = line.split_whitespace();
    let header = parts.next()?;
    if !header.eq_ignore_ascii_case("timeline") {
        return None;
    }
    parts.next().and_then(Direction::from_timeline_token)
}

pub(super) fn parse_timeline_diagram(input: &str) -> Result<ParseOutput> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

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
}
