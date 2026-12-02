use crate::ir::Direction;

/// An arrow's end points and corner arcs: `arc` sweeps counter-clockwise,
/// `arc2` clockwise, both with `radius`; `offset` is how far a corner's arc
/// carries the path past the corner.
struct ArrowGeometry {
    p1x: f32,
    p1y: f32,
    p2x: f32,
    p2y: f32,
    arc: String,
    arc2: String,
    radius: f32,
    offset: f32,
}

pub(super) fn gitgraph_arrow_path(
    dir: Direction,
    commit_a: &crate::ir::GitGraphCommit,
    commit_b: &crate::ir::GitGraphCommit,
    p1: (f32, f32),
    p2: (f32, f32),
    commits: &[crate::ir::GitGraphCommit],
    config: &crate::config::GitGraphConfig,
    lanes: &mut Vec<f32>,
) -> String {
    let (p1x, p1y) = p1;
    let (p2x, p2y) = p2;
    let arrow_needs_reroute = should_reroute_arrow(dir, commit_a, commit_b, p1, p2, commits);
    let (arc, arc2, radius, offset) = if arrow_needs_reroute {
        let radius = config.arrow_reroute_radius;
        (
            format!("A {radius} {radius}, 0, 0, 0,"),
            format!("A {radius} {radius}, 0, 0, 1,"),
            radius,
            radius,
        )
    } else {
        let radius = config.arrow_radius;
        (
            format!("A {radius} {radius}, 0, 0, 0,"),
            format!("A {radius} {radius}, 0, 0, 1,"),
            radius,
            radius,
        )
    };
    let geom = ArrowGeometry {
        p1x,
        p1y,
        p2x,
        p2y,
        arc,
        arc2,
        radius,
        offset,
    };

    if arrow_needs_reroute {
        return rerouted_arrow_path(dir, &geom, config, lanes);
    }

    let mut line_def = match dir {
        Direction::TopDown => top_down_arrow_path(commit_a, commit_b, &geom),
        Direction::BottomTop => bottom_top_arrow_path(commit_a, commit_b, &geom),
        _ => left_right_arrow_path(commit_a, commit_b, &geom),
    };

    if line_def.is_empty() {
        line_def = format!("M {p1x} {p1y} L {p2x} {p2y}");
    }
    line_def
}

/// The path of an arrow that would cross a commit on its branch: it leaves
/// along a free lane between the two commits (the lane is reserved in
/// `lanes`).
fn rerouted_arrow_path(
    dir: Direction,
    geom: &ArrowGeometry,
    config: &crate::config::GitGraphConfig,
    lanes: &mut Vec<f32>,
) -> String {
    let ArrowGeometry {
        p1x,
        p1y,
        p2x,
        p2y,
        ref arc,
        ref arc2,
        radius,
        offset,
    } = *geom;
    let line_y = if p1y < p2y {
        find_lane(p1y, p2y, lanes, config, 0)
    } else {
        find_lane(p2y, p1y, lanes, config, 0)
    };
    let line_x = if p1x < p2x {
        find_lane(p1x, p2x, lanes, config, 0)
    } else {
        find_lane(p2x, p1x, lanes, config, 0)
    };
    match dir {
        Direction::TopDown => {
            if p1x < p2x {
                format!(
                    "M {p1x} {p1y} L {x1} {p1y} {arc2} {line_x} {y1} L {line_x} {y2} {arc} {x2} {p2y} L {p2x} {p2y}",
                    x1 = line_x - radius,
                    y1 = p1y + offset,
                    y2 = p2y - radius,
                    x2 = line_x + offset
                )
            } else {
                format!(
                    "M {p1x} {p1y} L {x1} {p1y} {arc} {line_x} {y1} L {line_x} {y2} {arc2} {x2} {p2y} L {p2x} {p2y}",
                    x1 = line_x + radius,
                    y1 = p1y + offset,
                    y2 = p2y - radius,
                    x2 = line_x - offset
                )
            }
        }
        Direction::BottomTop => {
            if p1x < p2x {
                format!(
                    "M {p1x} {p1y} L {x1} {p1y} {arc} {line_x} {y1} L {line_x} {y2} {arc2} {x2} {p2y} L {p2x} {p2y}",
                    x1 = line_x - radius,
                    y1 = p1y - offset,
                    y2 = p2y + radius,
                    x2 = line_x + offset
                )
            } else {
                format!(
                    "M {p1x} {p1y} L {x1} {p1y} {arc2} {line_x} {y1} L {line_x} {y2} {arc} {x2} {p2y} L {p2x} {p2y}",
                    x1 = line_x + radius,
                    y1 = p1y - offset,
                    y2 = p2y + radius,
                    x2 = line_x - offset
                )
            }
        }
        _ => {
            if p1y < p2y {
                format!(
                    "M {p1x} {p1y} L {p1x} {y1} {arc} {x1} {line_y} L {x2} {line_y} {arc2} {p2x} {y2} L {p2x} {p2y}",
                    y1 = line_y - radius,
                    x1 = p1x + offset,
                    x2 = p2x - radius,
                    y2 = line_y + offset
                )
            } else {
                format!(
                    "M {p1x} {p1y} L {p1x} {y1} {arc2} {x1} {line_y} L {x2} {line_y} {arc} {p2x} {y2} L {p2x} {p2y}",
                    y1 = line_y + radius,
                    x1 = p1x + offset,
                    x2 = p2x - radius,
                    y2 = line_y - offset
                )
            }
        }
    }
}

/// The direct arrow path on a top-down graph (empty when no case applies).
fn top_down_arrow_path(
    commit_a: &crate::ir::GitGraphCommit,
    commit_b: &crate::ir::GitGraphCommit,
    geom: &ArrowGeometry,
) -> String {
    let ArrowGeometry {
        p1x,
        p1y,
        p2x,
        p2y,
        ref arc,
        ref arc2,
        radius,
        offset,
    } = *geom;
    let mut line_def = String::new();
    if p1x < p2x {
        if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
            && commit_a.id
                != commit_b
                    .parents
                    .first()
                    .cloned()
                    .unwrap_or_else(String::new)
        {
            line_def = format!(
                "M {p1x} {p1y} L {p1x} {y1} {arc} {x1} {p2y} L {p2x} {p2y}",
                y1 = p2y - radius,
                x1 = p1x + offset
            );
        } else {
            line_def = format!(
                "M {p1x} {p1y} L {x1} {p1y} {arc2} {p2x} {y1} L {p2x} {p2y}",
                x1 = p2x - radius,
                y1 = p1y + offset
            );
        }
    }
    if p1x > p2x {
        if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
            && commit_a.id
                != commit_b
                    .parents
                    .first()
                    .cloned()
                    .unwrap_or_else(String::new)
        {
            line_def = format!(
                "M {p1x} {p1y} L {p1x} {y1} {arc2} {x1} {p2y} L {p2x} {p2y}",
                y1 = p2y - radius,
                x1 = p1x - offset
            );
        } else {
            line_def = format!(
                "M {p1x} {p1y} L {x1} {p1y} {arc} {p2x} {y1} L {p2x} {p2y}",
                x1 = p2x + radius,
                y1 = p1y + offset
            );
        }
    }
    if (p1x - p2x).abs() < f32::EPSILON {
        line_def = format!("M {p1x} {p1y} L {p2x} {p2y}");
    }
    line_def
}

/// The direct arrow path on a bottom-to-top graph (empty when no case
/// applies).
fn bottom_top_arrow_path(
    commit_a: &crate::ir::GitGraphCommit,
    commit_b: &crate::ir::GitGraphCommit,
    geom: &ArrowGeometry,
) -> String {
    let ArrowGeometry {
        p1x,
        p1y,
        p2x,
        p2y,
        ref arc,
        ref arc2,
        radius,
        offset,
    } = *geom;
    let mut line_def = String::new();
    if p1x < p2x {
        if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
            && commit_a.id
                != commit_b
                    .parents
                    .first()
                    .cloned()
                    .unwrap_or_else(String::new)
        {
            line_def = format!(
                "M {p1x} {p1y} L {p1x} {y1} {arc2} {x1} {p2y} L {p2x} {p2y}",
                y1 = p2y + radius,
                x1 = p1x + offset
            );
        } else {
            line_def = format!(
                "M {p1x} {p1y} L {x1} {p1y} {arc} {p2x} {y1} L {p2x} {p2y}",
                x1 = p2x - radius,
                y1 = p1y - offset
            );
        }
    }
    if p1x > p2x {
        if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
            && commit_a.id
                != commit_b
                    .parents
                    .first()
                    .cloned()
                    .unwrap_or_else(String::new)
        {
            line_def = format!(
                "M {p1x} {p1y} L {p1x} {y1} {arc} {x1} {p2y} L {p2x} {p2y}",
                y1 = p2y + radius,
                x1 = p1x - offset
            );
        } else {
            line_def = format!(
                "M {p1x} {p1y} L {x1} {p1y} {arc} {p2x} {y1} L {p2x} {p2y}",
                x1 = p2x - radius,
                y1 = p1y - offset
            );
        }
    }
    if (p1x - p2x).abs() < f32::EPSILON {
        line_def = format!("M {p1x} {p1y} L {p2x} {p2y}");
    }
    line_def
}

/// The direct arrow path on a left-to-right graph (empty when no case
/// applies).
fn left_right_arrow_path(
    commit_a: &crate::ir::GitGraphCommit,
    commit_b: &crate::ir::GitGraphCommit,
    geom: &ArrowGeometry,
) -> String {
    let ArrowGeometry {
        p1x,
        p1y,
        p2x,
        p2y,
        ref arc,
        ref arc2,
        radius,
        offset,
    } = *geom;
    let mut line_def = String::new();
    if p1y < p2y {
        if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
            && commit_a.id
                != commit_b
                    .parents
                    .first()
                    .cloned()
                    .unwrap_or_else(String::new)
        {
            line_def = format!(
                "M {p1x} {p1y} L {x1} {p1y} {arc2} {p2x} {y1} L {p2x} {p2y}",
                x1 = p2x - radius,
                y1 = p1y + offset
            );
        } else {
            line_def = format!(
                "M {p1x} {p1y} L {p1x} {y1} {arc} {x1} {p2y} L {p2x} {p2y}",
                y1 = p2y - radius,
                x1 = p1x + offset
            );
        }
    }
    if p1y > p2y {
        if commit_b.commit_type == crate::ir::GitGraphCommitType::Merge
            && commit_a.id
                != commit_b
                    .parents
                    .first()
                    .cloned()
                    .unwrap_or_else(String::new)
        {
            line_def = format!(
                "M {p1x} {p1y} L {x1} {p1y} {arc} {p2x} {y1} L {p2x} {p2y}",
                x1 = p2x - radius,
                y1 = p1y - offset
            );
        } else {
            line_def = format!(
                "M {p1x} {p1y} L {p1x} {y1} {arc2} {x1} {p2y} L {p2x} {p2y}",
                y1 = p2y + radius,
                x1 = p1x + offset
            );
        }
    }
    if (p1y - p2y).abs() < f32::EPSILON {
        line_def = format!("M {p1x} {p1y} L {p2x} {p2y}");
    }
    line_def
}

fn should_reroute_arrow(
    dir: Direction,
    commit_a: &crate::ir::GitGraphCommit,
    commit_b: &crate::ir::GitGraphCommit,
    p1: (f32, f32),
    p2: (f32, f32),
    commits: &[crate::ir::GitGraphCommit],
) -> bool {
    let commit_b_is_furthest = match dir {
        Direction::TopDown | Direction::BottomTop => p1.0 < p2.0,
        _ => p1.1 < p2.1,
    };
    let branch_to_get_curve = if commit_b_is_furthest {
        &commit_b.branch
    } else {
        &commit_a.branch
    };
    commits.iter().any(|commit| {
        commit.seq > commit_a.seq
            && commit.seq < commit_b.seq
            && &commit.branch == branch_to_get_curve
    })
}

fn find_lane(
    y1: f32,
    y2: f32,
    lanes: &mut Vec<f32>,
    config: &crate::config::GitGraphConfig,
    depth: usize,
) -> f32 {
    let candidate = y1 + (y2 - y1).abs() / 2.0;
    if depth > config.lane_max_depth {
        return candidate;
    }
    let ok = lanes
        .iter()
        .all(|lane| (lane - candidate).abs() >= config.lane_spacing);
    if ok {
        lanes.push(candidate);
        return candidate;
    }
    let diff = (y1 - y2).abs();
    find_lane(y1, y2 - diff / 5.0, lanes, config, depth + 1)
}

/// The corner points of an arrow path (`M`, `L`, and the end of each `A`):
/// the link as a polyline, each arc cut by its chord.
pub(super) fn arrow_polyline(path: &str) -> Vec<(f32, f32)> {
    let tokens: Vec<&str> = path.split([' ', ',']).filter(|t| !t.is_empty()).collect();
    let mut points = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let skip = match tokens[i] {
            "M" | "L" => 0,
            "A" => 5,
            _ => {
                i += 1;
                continue;
            }
        };
        let x = tokens.get(i + 1 + skip).and_then(|v| v.parse().ok());
        let y = tokens.get(i + 2 + skip).and_then(|v| v.parse().ok());
        if let (Some(x), Some(y)) = (x, y) {
            points.push((x, y));
        }
        i += 3 + skip;
    }
    points
}
