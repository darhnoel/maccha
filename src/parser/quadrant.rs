use super::{ParseOutput, preprocess_input};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;

pub(super) fn parse_quadrant_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::Quadrant;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("quadrantchart") {
            continue;
        }
        if lower.starts_with("title") {
            let title = line.get(5..).unwrap_or("").trim();
            if !title.is_empty() {
                graph.quadrant.title = Some(title.to_string());
            }
            continue;
        }
        if lower.starts_with("x-axis") {
            // Format: x-axis Low Reach --> High Reach
            let rest = line.get(6..).unwrap_or("").trim();
            if let Some((left, right)) = rest.split_once("-->") {
                graph.quadrant.x_axis_left = Some(left.trim().to_string());
                graph.quadrant.x_axis_right = Some(right.trim().to_string());
            }
            continue;
        }
        if lower.starts_with("y-axis") {
            // Format: y-axis Low Engagement --> High Engagement
            let rest = line.get(6..).unwrap_or("").trim();
            if let Some((bottom, top)) = rest.split_once("-->") {
                graph.quadrant.y_axis_bottom = Some(bottom.trim().to_string());
                graph.quadrant.y_axis_top = Some(top.trim().to_string());
            }
            continue;
        }
        if lower.starts_with("quadrant-") {
            // Format: quadrant-1 We should expand
            if let Some(rest) = line.get(10..) {
                let label = rest.trim().to_string();
                if lower.starts_with("quadrant-1") {
                    graph.quadrant.quadrant_labels[0] = Some(label);
                } else if lower.starts_with("quadrant-2") {
                    graph.quadrant.quadrant_labels[1] = Some(label);
                } else if lower.starts_with("quadrant-3") {
                    graph.quadrant.quadrant_labels[2] = Some(label);
                } else if lower.starts_with("quadrant-4") {
                    graph.quadrant.quadrant_labels[3] = Some(label);
                }
            }
            continue;
        }
        // Parse data points: Campaign A: [0.3, 0.6]
        if let Some((label, x, y)) = parse_quadrant_point_coords(line) {
            let node_id = format!("quadrant_{}", graph.nodes.len());
            graph.ensure_node(
                &node_id,
                Some(label.clone()),
                Some(crate::ir::NodeShape::Rectangle),
            );
            graph
                .quadrant
                .points
                .push(crate::ir::QuadrantPoint { label, x, y });
        }
    }

    Ok(ParseOutput { graph, init_config })
}

fn parse_quadrant_point_coords(line: &str) -> Option<(String, f32, f32)> {
    let (left, right) = line.split_once(':')?;
    let label = left.trim().to_string();
    if label.is_empty() {
        return None;
    }
    let coords = right
        .trim()
        .trim_matches(|ch| ch == '[' || ch == ']' || ch == '(' || ch == ')');
    let mut parts = coords.split(',').map(|p| p.trim());
    let x: f32 = parts.next()?.parse().ok()?;
    let y: f32 = parts.next()?.parse().ok()?;
    Some((label, x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_quadrant_basic() {
        let input = "quadrantChart\n  title Sample\n  A : [0.2, 0.8]\n  B : [0.7, 0.3]";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::Quadrant);
        assert_eq!(parsed.graph.nodes.len(), 2);
    }
}
