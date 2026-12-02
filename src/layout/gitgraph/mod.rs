use super::*;

mod arrows;
mod commits;
mod positions;

use arrows::gitgraph_arrow_path;
use commits::layout_commits;
use positions::{update_bounds_line, update_bounds_points, update_bounds_rect};

/// What every gitgraph layout stage reads: the inputs and the orientation.
struct GitGraphCtx<'a> {
    graph: &'a Graph,
    theme: &'a Theme,
    config: &'a LayoutConfig,
    gg: &'a crate::config::GitGraphConfig,
    is_vertical: bool,
    is_bottom_top: bool,
}

/// The drawing's bounding box.
struct GitGraphBounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

pub(super) fn compute_gitgraph_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> Layout {
    let gg = &config.gitgraph;
    let is_vertical = matches!(graph.direction, Direction::TopDown | Direction::BottomTop);
    let is_bottom_top = graph.direction == Direction::BottomTop;
    let ctx = GitGraphCtx {
        graph,
        theme,
        config,
        gg,
        is_vertical,
        is_bottom_top,
    };
    let branch_entries = sorted_branch_entries(graph, gg);
    let (branch_pos, mut branch_layouts) = layout_branches(&ctx, &branch_entries);
    let (mut commit_layouts, commit_pos, max_pos) = layout_commits(&ctx, &branch_pos);

    if is_bottom_top {
        for branch in &mut branch_layouts {
            branch.label.bg_y = max_pos + gg.branch_label_bt_offset_y;
            branch.label.text_y = max_pos + gg.branch_label_bt_offset_y;
        }
    }

    let arrows = build_gitgraph_arrows(&ctx, &commit_pos, &branch_pos);
    if !is_vertical {
        let links: Vec<Vec<(f32, f32)>> = arrows
            .iter()
            .map(|arrow| arrows::arrow_polyline(&arrow.path))
            .collect();
        let clearance = gg.arrow_stroke_width / 2.0 + 1.0;
        commits::clear_branch_links(&mut commit_layouts, &links, clearance);
        commits::clear_branch_names(&mut branch_layouts, &commit_layouts);
    }
    let GitGraphBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    } = gitgraph_bounds(&ctx, &branch_layouts, &commit_layouts, max_pos);

    let width = (max_x - min_x).max(1.0);
    let height = (max_y - min_y).max(1.0);

    let nodes = gitgraph_metrics_nodes(gg, width, height);

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes,
        edges: Vec::new(),
        subgraphs: Vec::new(),
        diagram: DiagramData::GitGraph(GitGraphLayout {
            branches: branch_layouts,
            commits: commit_layouts,
            arrows,
            width,
            height,
            offset_x: -min_x,
            offset_y: -min_y,
            max_pos,
            direction: graph.direction,
        }),
        width,
        height,
    }
}

/// The declared branches (or the main branch alone) with their order,
/// sorted by that order.
fn sorted_branch_entries(
    graph: &Graph,
    gg: &crate::config::GitGraphConfig,
) -> Vec<(crate::ir::GitGraphBranch, f32)> {
    let mut branches = graph.gitgraph.branches.clone();
    if branches.is_empty() {
        branches.push(crate::ir::GitGraphBranch {
            name: gg.main_branch_name.clone(),
            order: Some(gg.main_branch_order),
            insertion_index: 0,
        });
    }

    let mut branch_entries: Vec<(crate::ir::GitGraphBranch, f32)> = branches
        .into_iter()
        .map(|branch| {
            let order = branch
                .order
                .unwrap_or_else(|| default_branch_order(branch.insertion_index));
            (branch, order)
        })
        .collect();
    branch_entries.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal));
    branch_entries
}

/// Give each branch its lane position and label box. Returns the branch
/// lookup (name to lane position, index and label size) and the layouts.
fn layout_branches(
    ctx: &GitGraphCtx,
    branch_entries: &[(crate::ir::GitGraphBranch, f32)],
) -> (
    HashMap<String, (f32, usize, f32, f32)>,
    Vec<GitGraphBranchLayout>,
) {
    let (gg, theme, config) = (ctx.gg, ctx.theme, ctx.config);
    let (is_vertical, is_bottom_top) = (ctx.is_vertical, ctx.is_bottom_top);
    let mut branch_pos: HashMap<String, (f32, usize, f32, f32)> = HashMap::new();
    let mut branch_layouts = Vec::new();
    let mut pos = 0.0f32;
    for (index, (branch, _order)) in branch_entries.iter().enumerate() {
        let measure_font_size = if gg.branch_label_font_size > 0.0 {
            gg.branch_label_font_size
        } else {
            theme.font_size
        };
        let (label_width, label_height) = measure_gitgraph_text(
            &branch.name,
            measure_font_size,
            gg.branch_label_line_height,
            gg.text_width_scale,
            theme.font_family.as_str(),
            config.fast_text_metrics,
        );
        let spacing_rotate_extra = if gg.rotate_commit_label {
            gg.branch_spacing_rotate_extra
        } else {
            0.0
        };
        let label_rotate_extra = if gg.rotate_commit_label {
            gg.branch_label_rotate_extra
        } else {
            0.0
        };
        let bg_width = label_width + gg.branch_label_bg_pad_x;
        let bg_height = label_height + gg.branch_label_bg_pad_y;
        let (bg_final_x, bg_final_y, text_x, text_y) = if is_vertical {
            let bg_x = pos - label_width / 2.0 - gg.branch_label_tb_bg_offset_x;
            let text_x = pos - label_width / 2.0 - gg.branch_label_tb_text_offset_x;
            let base_y = if is_bottom_top {
                0.0
            } else {
                gg.branch_label_tb_offset_y
            };
            (bg_x, base_y, text_x, base_y)
        } else {
            let bg_x = -label_width - gg.branch_label_bg_offset_x - label_rotate_extra;
            let bg_y = -label_height / 2.0 + gg.branch_label_bg_offset_y;
            let bg_final_x = bg_x + gg.branch_label_translate_x;
            let bg_final_y = bg_y + (pos - label_height / 2.0);
            let text_x = -label_width - gg.branch_label_text_offset_x - label_rotate_extra;
            let text_y = pos - label_height / 2.0 + gg.branch_label_text_offset_y;
            (bg_final_x, bg_final_y, text_x, text_y)
        };
        let label = GitGraphBranchLabelLayout {
            bg_x: bg_final_x,
            bg_y: bg_final_y,
            bg_width,
            bg_height,
            text_x,
            text_y,
            text_width: label_width,
            text_height: label_height,
        };
        branch_layouts.push(GitGraphBranchLayout {
            name: branch.name.clone(),
            index,
            pos,
            label,
        });
        branch_pos.insert(branch.name.clone(), (pos, index, label_width, label_height));
        let width_extra = if is_vertical { label_width / 2.0 } else { 0.0 };
        pos += gg.branch_spacing + spacing_rotate_extra + width_extra;
    }
    (branch_pos, branch_layouts)
}

/// One arrow per (parent, commit) pair with both ends placed, in commit
/// file order, coloured by the child's branch (a merge's non-first parent
/// takes the parent's branch colour).
fn build_gitgraph_arrows(
    ctx: &GitGraphCtx,
    commit_pos: &HashMap<String, (f32, f32)>,
    branch_pos: &HashMap<String, (f32, usize, f32, f32)>,
) -> Vec<GitGraphArrowLayout> {
    let (graph, gg) = (ctx.graph, ctx.gg);
    let mut arrows = Vec::new();
    let mut lanes = Vec::new();
    // The index `ElementIds` gives each parent link, drawn or not.
    let mut index = graph.edges.len() + graph.c4.rels.len();
    for commit in &graph.gitgraph.commits {
        if commit.parents.is_empty() {
            continue;
        }
        for parent in &commit.parents {
            let link = index;
            index += 1;
            if let (Some((p1x, p1y)), Some((p2x, p2y))) =
                (commit_pos.get(parent), commit_pos.get(&commit.id))
            {
                let commit_a = commit_by_id(&graph.gitgraph.commits, parent);
                let commit_b = commit_by_id(&graph.gitgraph.commits, &commit.id);
                if let (Some(commit_a), Some(commit_b)) = (commit_a, commit_b) {
                    let path = gitgraph_arrow_path(
                        graph.direction,
                        commit_a,
                        commit_b,
                        (*p1x, *p1y),
                        (*p2x, *p2y),
                        &graph.gitgraph.commits,
                        gg,
                        &mut lanes,
                    );
                    let mut color_index =
                        branch_pos.get(&commit_b.branch).map(|v| v.1).unwrap_or(0);
                    if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
                        && commit_a.id != commit_b.parents.first().cloned().unwrap_or_default()
                    {
                        color_index = branch_pos
                            .get(&commit_a.branch)
                            .map(|v| v.1)
                            .unwrap_or(color_index);
                    }
                    arrows.push(GitGraphArrowLayout {
                        index: link,
                        from: parent.clone(),
                        to: commit.id.clone(),
                        path,
                        color_index,
                    });
                }
            }
        }
    }
    arrows
}

/// The padded bounding box of the branch lines and labels, the commit dots,
/// labels and tags (a unit box when there is nothing to draw).
fn gitgraph_bounds(
    ctx: &GitGraphCtx,
    branch_layouts: &[GitGraphBranchLayout],
    commit_layouts: &[GitGraphCommitLayout],
    max_pos: f32,
) -> GitGraphBounds {
    let gg = ctx.gg;
    let mut bounds = GitGraphBounds {
        min_x: f32::INFINITY,
        min_y: f32::INFINITY,
        max_x: f32::NEG_INFINITY,
        max_y: f32::NEG_INFINITY,
    };

    extend_bounds_with_branches(ctx, &mut bounds, branch_layouts, max_pos);
    extend_bounds_with_commits(gg, &mut bounds, commit_layouts);

    let GitGraphBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    } = &mut bounds;
    if !min_x.is_finite() {
        *min_x = 0.0;
        *min_y = 0.0;
        *max_x = 1.0;
        *max_y = 1.0;
    }

    *min_x -= gg.diagram_padding;
    *min_y -= gg.diagram_padding;
    *max_x += gg.diagram_padding;
    *max_y += gg.diagram_padding;
    bounds
}

/// Grow `bounds` by each branch's line and label box.
fn extend_bounds_with_branches(
    ctx: &GitGraphCtx,
    bounds: &mut GitGraphBounds,
    branch_layouts: &[GitGraphBranchLayout],
    max_pos: f32,
) {
    let gg = ctx.gg;
    let GitGraphBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    } = bounds;
    for branch in branch_layouts {
        let (x1, y1, x2, y2) = if ctx.is_vertical {
            let start = if ctx.is_bottom_top {
                max_pos
            } else {
                gg.default_pos
            };
            let end = if ctx.is_bottom_top {
                gg.default_pos
            } else {
                max_pos
            };
            (branch.pos, start, branch.pos, end)
        } else {
            (0.0, branch.pos, max_pos, branch.pos)
        };
        update_bounds_line(min_x, min_y, max_x, max_y, x1, y1, x2, y2);
        update_bounds_rect(
            min_x,
            min_y,
            max_x,
            max_y,
            branch.label.bg_x,
            branch.label.bg_y,
            branch.label.bg_width,
            branch.label.bg_height,
            None,
        );
    }
}

/// Grow `bounds` by each commit's dot, label box and tag boxes.
fn extend_bounds_with_commits(
    gg: &crate::config::GitGraphConfig,
    bounds: &mut GitGraphBounds,
    commit_layouts: &[GitGraphCommitLayout],
) {
    let GitGraphBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    } = bounds;
    for commit in commit_layouts {
        let radius = if commit.commit_type == crate::ir::GitGraphCommitType::Merge {
            gg.merge_radius_outer
        } else {
            gg.commit_radius
        };
        update_bounds_rect(
            min_x,
            min_y,
            max_x,
            max_y,
            commit.x - radius,
            commit.y - radius,
            radius * 2.0,
            radius * 2.0,
            None,
        );
        if let Some(label) = &commit.label {
            update_bounds_rect(
                min_x,
                min_y,
                max_x,
                max_y,
                label.bg_x,
                label.bg_y,
                label.bg_width,
                label.bg_height,
                label.transform.as_ref(),
            );
        }
        for tag in &commit.tags {
            update_bounds_points(
                min_x,
                min_y,
                max_x,
                max_y,
                &tag.points,
                tag.transform.as_ref(),
            );
        }
    }
}

/// The single placeholder node that carries the content box for layout
/// metrics.
fn gitgraph_metrics_nodes(
    gg: &crate::config::GitGraphConfig,
    width: f32,
    height: f32,
) -> BTreeMap<String, NodeLayout> {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "__gitgraph_metrics_content".to_string(),
        NodeLayout {
            id: "__gitgraph_metrics_content".to_string(),
            x: gg.diagram_padding,
            y: gg.diagram_padding,
            width: (width - gg.diagram_padding * 2.0).max(1.0),
            height: (height - gg.diagram_padding * 2.0).max(1.0),
            label: TextBlock {
                lines: vec![String::new()],
                width: 0.0,
                height: 0.0,
            },
            shape: crate::ir::NodeShape::Rectangle,
            style: crate::ir::NodeStyle::default(),
            link: None,
            anchor_subgraph: None,
            hidden: false,
            icon: None,
        },
    );
    nodes
}

fn default_branch_order(index: usize) -> f32 {
    if index == 0 {
        return 0.0;
    }
    let mut denom = 1.0f32;
    let mut value = index;
    while value > 0 {
        denom *= 10.0;
        value /= 10;
    }
    (index as f32) / denom
}

fn measure_gitgraph_text(
    text: &str,
    font_size: f32,
    line_height: f32,
    width_scale: f32,
    font_family: &str,
    fast_metrics: bool,
) -> (f32, f32) {
    let lines = split_lines(text);
    let max_width = lines
        .iter()
        .map(|line| text_width(line, font_size, font_family, fast_metrics))
        .fold(0.0, f32::max);
    let width = max_width * width_scale;
    let height = lines.len() as f32 * font_size * line_height;
    (width, height)
}

fn commit_by_id<'a>(
    commits: &'a [crate::ir::GitGraphCommit],
    id: &str,
) -> Option<&'a crate::ir::GitGraphCommit> {
    commits.iter().find(|commit| commit.id == id)
}

fn gitgraph_find_closest_parent(
    parents: &[String],
    commit_pos: &HashMap<String, (f32, f32)>,
    dir: Direction,
) -> Option<String> {
    let mut chosen: Option<String> = None;
    let mut target = if dir == Direction::BottomTop {
        f32::INFINITY
    } else {
        0.0
    };
    for parent in parents {
        if let Some((x, y)) = commit_pos.get(parent) {
            let pos = if matches!(dir, Direction::TopDown | Direction::BottomTop) {
                *y
            } else {
                *x
            };
            let accept = if dir == Direction::BottomTop {
                pos <= target
            } else {
                pos >= target
            };
            if accept {
                target = pos;
                chosen = Some(parent.clone());
            }
        }
    }
    chosen
}

fn gitgraph_find_closest_parent_bt(
    parents: &[String],
    commit_pos: &HashMap<String, (f32, f32)>,
) -> Option<String> {
    let mut chosen: Option<String> = None;
    let mut max_pos = f32::INFINITY;
    for parent in parents {
        if let Some((_x, y)) = commit_pos.get(parent)
            && *y <= max_pos
        {
            max_pos = *y;
            chosen = Some(parent.clone());
        }
    }
    chosen
}

fn gitgraph_find_closest_parent_pos(
    commit: &crate::ir::GitGraphCommit,
    commit_pos: &HashMap<String, (f32, f32)>,
) -> Option<f32> {
    let closest_parent =
        gitgraph_find_closest_parent(&commit.parents, commit_pos, Direction::BottomTop)?;
    commit_pos.get(&closest_parent).map(|(_x, y)| *y)
}
