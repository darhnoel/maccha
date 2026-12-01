use super::*;
use crate::text::extent::label_extent;
use crate::text::measure::NORMAL_WEIGHT;

/// How far below a column's top `render::graph` puts the top of its title
/// block (`subgraph.y + 12 + height / 2` is the block's middle).
const TITLE_RENDER_OFFSET: f32 = 12.0;

/// The top padding of a kanban column: room for its title, then the cards.
///
/// An ASCII title keeps `label_height + SUBGRAPH_LABEL_GAP_KANBAN` (at least
/// `pad_y`). A title with a non-ASCII line also gets room for its real ink:
/// the cards start [`SUBGRAPH_LABEL_GAP_KANBAN`] below the lowest ink of its
/// last line, as the renderer places it, so a Khmer subscript is never
/// drawn under the first card.
pub(super) fn title_top_padding(
    theme: &Theme,
    label_block: &TextBlock,
    label_height: f32,
    pad_y: f32,
) -> f32 {
    let latin = pad_y.max(label_height + SUBGRAPH_LABEL_GAP_KANBAN);
    let font_size = theme.font_size;
    let Some(extent) = label_extent(
        &label_block.lines,
        font_size,
        &theme.font_family,
        NORMAL_WEIGHT,
    ) else {
        return latin;
    };
    // `text_block_svg` draws at `font_size` with the block's line height,
    // measured at `font_size.max(16)`: its first baseline sits `font_size`
    // below the top of a block `lines × pitch` high, centred on the slot.
    let lines = label_block.lines.len().max(1) as f32;
    let pitch = label_height / lines * font_size / font_size.max(16.0);
    let drawn_top = TITLE_RENDER_OFFSET + label_height / 2.0 - lines * pitch / 2.0;
    let last_baseline = drawn_top + font_size + (lines - 1.0) * pitch;
    latin.max(last_baseline + extent.below + SUBGRAPH_LABEL_GAP_KANBAN)
}

pub(super) fn compute_kanban_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
    stage_metrics: Option<&mut LayoutStageMetrics>,
) -> Layout {
    if !graph.edges.is_empty() {
        return compute_flowchart_layout(graph, theme, config, stage_metrics);
    }

    let mut nodes = build_graph_node_layouts(graph, theme, config);
    if graph.kind == crate::ir::DiagramKind::Requirement {
        for node in nodes.values_mut() {
            if node.style.fill.is_none() {
                node.style.fill = Some(config.requirement.fill.clone());
            }
            if node.style.stroke.is_none() {
                node.style.stroke = Some(config.requirement.box_stroke.clone());
            }
            if node.style.stroke_width.is_none() {
                node.style.stroke_width = Some(config.requirement.box_stroke_width);
            }
            if node.style.text_color.is_none() {
                node.style.text_color = Some(config.requirement.label_color.clone());
            }
        }
    }

    let node_gap = (theme.font_size * 0.45).max(4.0);
    let column_gap = (theme.font_size * 0.3).max(3.0);
    let origin_x = 6.0;
    let origin_y = 6.0;
    let mut column_x = origin_x;
    let mut assigned: HashSet<String> = HashSet::new();

    for sub in &graph.subgraphs {
        let column_nodes: Vec<String> = sub
            .nodes
            .iter()
            .filter(|id| nodes.contains_key(*id))
            .cloned()
            .collect();
        if column_nodes.is_empty() {
            continue;
        }
        assigned.extend(column_nodes.iter().cloned());

        let label_empty = sub.label.trim().is_empty();
        let mut label_block = measure_label(&sub.label, theme, config);
        if label_empty {
            label_block.width = 0.0;
            label_block.height = 0.0;
        }
        let (pad_x, _pad_y, top_padding) =
            subgraph_padding_from_label(graph, sub, theme, &label_block);

        let max_node_width = column_nodes
            .iter()
            .filter_map(|id| nodes.get(id).map(|n| n.width))
            .fold(0.0_f32, f32::max);
        let inner_width = max_node_width.max(label_block.width);
        let column_width = inner_width + pad_x * 2.0;

        let mut y_cursor = origin_y + top_padding;
        let last_idx = column_nodes.len().saturating_sub(1);
        for (idx, node_id) in column_nodes.iter().enumerate() {
            if let Some(node) = nodes.get_mut(node_id) {
                let x = column_x + pad_x + (inner_width - node.width) / 2.0;
                node.x = x;
                node.y = y_cursor;
                y_cursor += node.height;
                if idx < last_idx {
                    y_cursor += node_gap;
                }
            }
        }

        column_x += column_width + column_gap;
    }

    let mut free_x = column_x;
    for node in nodes.values_mut() {
        if assigned.contains(&node.id) {
            continue;
        }
        node.x = free_x;
        node.y = origin_y;
        free_x += node.width + column_gap;
    }

    let mut edges: Vec<EdgeLayout> = Vec::new();
    let mut subgraphs = build_subgraph_layouts(graph, &nodes, theme, config);
    normalize_layout(&mut nodes, edges.as_mut_slice(), &mut subgraphs);

    let (max_x, max_y) = bounds_without_padding(&nodes, &subgraphs);
    let width = max_x + 6.0;
    let height = max_y + 6.0;

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes,
        edges,
        subgraphs,
        width,
        height,
        diagram: DiagramData::Graph {
            state_notes: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::Theme;
    use crate::text::extent::label_extent;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::{i18n_fixture, layout_with_test_fonts, test_font_set};

    /// The top of the first card of each column, below the column's top.
    fn card_offsets(source: &str) -> Vec<(String, Vec<String>, f32)> {
        let layout = layout_with_test_fonts(source);
        layout
            .subgraphs
            .iter()
            .map(|sub| {
                let top = sub
                    .nodes
                    .iter()
                    .map(|id| layout.nodes[id].y)
                    .fold(f32::MAX, f32::min);
                (
                    sub.label.clone(),
                    sub.label_block.lines.clone(),
                    top - sub.y,
                )
            })
            .collect()
    }

    #[test]
    fn khmer_column_titles_clear_the_first_card() {
        let theme = Theme::modern();
        let fs = theme.font_size;
        let columns = card_offsets(&i18n_fixture("km/kanban.mmd"));
        assert_eq!(columns.len(), 3);
        for (label, lines, offset) in columns {
            let (extent, _) = with_font_set(test_font_set(), || {
                label_extent(&lines, fs, &theme.font_family, 400)
            });
            let extent = extent.expect("a Khmer title");
            // The renderer puts the (one-line) title's baseline 12px + fs
            // below the column top; its ink must end above the card.
            let baseline = 12.0 + fs;
            assert!(
                offset >= baseline + extent.below + 2.0,
                "{label}: card at {offset}, ink to {}",
                baseline + extent.below
            );
        }
    }

    #[test]
    fn ascii_column_titles_keep_their_padding() {
        let source = "kanban\n  todo[To do]\n    t1[Write the guide]\n  doing[In progress]\n    t2[Fix the bug]\n";
        for (label, _, offset) in card_offsets(source) {
            // label height (16 × 1.5) + the 4px kanban gap.
            assert_eq!(offset, 28.0, "{label}");
        }
    }
}
