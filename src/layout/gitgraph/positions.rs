use crate::ir::Direction;
use crate::layout::GitGraphTransform;
use std::collections::HashMap;

use super::{
    gitgraph_find_closest_parent, gitgraph_find_closest_parent_bt, gitgraph_find_closest_parent_pos,
};

fn gitgraph_calculate_commit_position(
    commit: &crate::ir::GitGraphCommit,
    commit_step: f32,
    commit_pos: &HashMap<String, (f32, f32)>,
) -> f32 {
    let closest_parent_pos = gitgraph_find_closest_parent_pos(commit, commit_pos).unwrap_or(0.0);
    closest_parent_pos + commit_step
}

fn gitgraph_set_commit_position(
    commit: &crate::ir::GitGraphCommit,
    cur_pos: f32,
    layout_offset: f32,
    branch_pos: &HashMap<String, (f32, usize, f32, f32)>,
    commit_pos: &mut HashMap<String, (f32, f32)>,
) -> (f32, f32) {
    let x = branch_pos
        .get(&commit.branch)
        .map(|value| value.0)
        .unwrap_or(0.0);
    let y = cur_pos + layout_offset;
    commit_pos.insert(commit.id.clone(), (x, y));
    (x, y)
}

fn gitgraph_set_root_position(
    commit: &crate::ir::GitGraphCommit,
    cur_pos: f32,
    default_pos: f32,
    branch_pos: &HashMap<String, (f32, usize, f32, f32)>,
    commit_pos: &mut HashMap<String, (f32, f32)>,
) {
    let x = branch_pos
        .get(&commit.branch)
        .map(|value| value.0)
        .unwrap_or(0.0);
    let y = cur_pos + default_pos;
    commit_pos.insert(commit.id.clone(), (x, y));
}

pub(super) fn gitgraph_set_parallel_bt_pos(
    commits: &[&crate::ir::GitGraphCommit],
    default_pos: f32,
    commit_step: f32,
    layout_offset: f32,
    branch_pos: &HashMap<String, (f32, usize, f32, f32)>,
    commit_pos: &mut HashMap<String, (f32, f32)>,
) {
    let mut cur_pos = default_pos;
    let mut max_position = default_pos;
    let mut roots = Vec::new();
    for commit in commits {
        if !commit.parents.is_empty() {
            cur_pos = gitgraph_calculate_commit_position(commit, commit_step, commit_pos);
            max_position = max_position.max(cur_pos);
        } else {
            roots.push(*commit);
        }
        gitgraph_set_commit_position(commit, cur_pos, layout_offset, branch_pos, commit_pos);
    }
    cur_pos = max_position;
    for commit in roots {
        gitgraph_set_root_position(commit, cur_pos, default_pos, branch_pos, commit_pos);
    }
    for commit in commits {
        if !commit.parents.is_empty()
            && let Some(closest_parent) =
                gitgraph_find_closest_parent_bt(&commit.parents, commit_pos)
            && let Some((_x, y)) = commit_pos.get(&closest_parent)
        {
            cur_pos = *y - commit_step;
            if cur_pos <= max_position {
                max_position = cur_pos;
            }
            let x = branch_pos
                .get(&commit.branch)
                .map(|value| value.0)
                .unwrap_or(0.0);
            let y = cur_pos - layout_offset;
            commit_pos.insert(commit.id.clone(), (x, y));
        }
    }
}

pub(super) fn gitgraph_calculate_position(
    commit: &crate::ir::GitGraphCommit,
    dir: Direction,
    default_pos: f32,
    commit_step: f32,
    commit_pos: &HashMap<String, (f32, f32)>,
) -> f32 {
    let default_commit_pos = (0.0, 0.0);
    if !commit.parents.is_empty() {
        if let Some(parent) = gitgraph_find_closest_parent(&commit.parents, commit_pos, dir) {
            let parent_pos = commit_pos
                .get(&parent)
                .cloned()
                .unwrap_or(default_commit_pos);
            if dir == Direction::TopDown {
                return parent_pos.1 + commit_step;
            } else if dir == Direction::BottomTop {
                let current = commit_pos
                    .get(&commit.id)
                    .cloned()
                    .unwrap_or(default_commit_pos);
                return current.1 - commit_step;
            } else {
                return parent_pos.0 + commit_step;
            }
        }
    } else if dir == Direction::TopDown {
        return default_pos;
    } else if dir == Direction::BottomTop {
        let current = commit_pos
            .get(&commit.id)
            .cloned()
            .unwrap_or(default_commit_pos);
        return current.1 - commit_step;
    } else {
        return 0.0;
    }
    0.0
}

pub(super) fn gitgraph_commit_position(
    commit: &crate::ir::GitGraphCommit,
    pos: f32,
    is_parallel: bool,
    dir: Direction,
    layout_offset: f32,
    branch_pos: &HashMap<String, (f32, usize, f32, f32)>,
) -> (f32, f32, f32) {
    let pos_with_offset = if dir == Direction::BottomTop && is_parallel {
        pos
    } else {
        pos + layout_offset
    };
    let branch_axis_pos = branch_pos
        .get(&commit.branch)
        .map(|value| value.0)
        .unwrap_or(0.0);
    let (x, y) = if matches!(dir, Direction::TopDown | Direction::BottomTop) {
        (branch_axis_pos, pos_with_offset)
    } else {
        (pos_with_offset, branch_axis_pos)
    };
    (x, y, pos_with_offset)
}

pub(super) fn update_bounds_line(
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
) {
    *min_x = min_x.min(x1.min(x2));
    *min_y = min_y.min(y1.min(y2));
    *max_x = max_x.max(x1.max(x2));
    *max_y = max_y.max(y1.max(y2));
}

pub(super) fn update_bounds_rect(
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    transform: Option<&GitGraphTransform>,
) {
    let corners = [
        (x, y),
        (x + width, y),
        (x + width, y + height),
        (x, y + height),
    ];
    update_bounds_points(min_x, min_y, max_x, max_y, &corners, transform);
}

pub(super) fn update_bounds_points(
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
    points: &[(f32, f32)],
    transform: Option<&GitGraphTransform>,
) {
    for (x, y) in points {
        let (px, py) = apply_transform_point(*x, *y, transform);
        *min_x = min_x.min(px);
        *min_y = min_y.min(py);
        *max_x = max_x.max(px);
        *max_y = max_y.max(py);
    }
}

/// Where SVG draws `(x, y)` under `transform="translate(t) rotate(a, c)"`:
/// rotated about `c` first, then translated.
pub(super) fn apply_transform_point(
    x: f32,
    y: f32,
    transform: Option<&GitGraphTransform>,
) -> (f32, f32) {
    let Some(transform) = transform else {
        return (x, y);
    };
    let (mut px, mut py) = (x, y);
    if transform.rotate_deg.abs() > f32::EPSILON {
        let (sin, cos) = transform.rotate_deg.to_radians().sin_cos();
        let dx = x - transform.rotate_cx;
        let dy = y - transform.rotate_cy;
        px = transform.rotate_cx + dx * cos - dy * sin;
        py = transform.rotate_cy + dx * sin + dy * cos;
    }
    (px + transform.translate_x, py + transform.translate_y)
}
