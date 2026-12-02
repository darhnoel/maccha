//! A rotated commit label starts clear of its commit dot and branch line.

use super::*;

fn gitgraph(source: &str) -> (GitGraphLayout, f32) {
    let graph = parse_mermaid(source).unwrap().graph;
    let config = LayoutConfig::default();
    let layout = compute_layout(&graph, &crate::theme::Theme::modern(), &config);
    let DiagramData::GitGraph(gg) = layout.diagram else {
        panic!("not a gitgraph layout");
    };
    (gg, config.gitgraph.commit_radius)
}

/// A point of a label as SVG draws it: `translate(t) rotate(a, c)` rotates
/// about `c` first, then translates.
fn drawn(t: &GitGraphTransform, (x, y): (f32, f32)) -> (f32, f32) {
    let (sin, cos) = t.rotate_deg.to_radians().sin_cos();
    let (dx, dy) = (x - t.rotate_cx, y - t.rotate_cy);
    (
        t.rotate_cx + dx * cos - dy * sin + t.translate_x,
        t.rotate_cy + dx * sin + dy * cos + t.translate_y,
    )
}

#[test]
fn a_rotated_commit_label_starts_below_its_dot() {
    // Audit row 26: the label's upper end lay on the dot and the line.
    for source in [
        crate::text::test_support::i18n_fixture("km/gitgraph.mmd"),
        "gitGraph\n  commit id: \"initial setup\"\n  commit id: \"add a much longer commit message\"\n  branch develop\n  commit id: \"x\"\n".to_string(),
    ] {
        let (gg, radius) = gitgraph(&source);
        for commit in &gg.commits {
            let Some(label) = &commit.label else { continue };
            let Some(t) = &label.transform else { continue };
            let corners = [
                (label.bg_x, label.bg_y),
                (label.bg_x + label.bg_width, label.bg_y),
                (label.bg_x, label.bg_y + label.bg_height),
                (label.bg_x + label.bg_width, label.bg_y + label.bg_height),
            ];
            let top = corners.iter().map(|&p| drawn(t, p).1).fold(f32::INFINITY, f32::min);
            assert!(top >= commit.y + radius + 1.0, "{}: label top {top}, dot bottom {}", commit.id, commit.y + radius);
            assert!(top <= commit.y + radius + 16.0, "{}: label top {top} far below the dot", commit.id);
        }
    }
}

#[test]
fn a_long_first_label_does_not_run_into_a_branch_name() {
    let (gg, _) = gitgraph(&crate::text::test_support::i18n_fixture("km/gitgraph.mmd"));
    for commit in &gg.commits {
        let Some(label) = &commit.label else { continue };
        let Some(t) = &label.transform else { continue };
        let (x0, y0, w, h) = (label.bg_x, label.bg_y, label.bg_width, label.bg_height);
        let corners = [(x0, y0), (x0 + w, y0), (x0 + w, y0 + h), (x0, y0 + h)];
        for branch in &gg.branches {
            let b = &branch.label;
            for i in 0..4 {
                let (a, c) = (corners[i], corners[(i + 1) % 4]);
                for step in 0..=20 {
                    let s = step as f32 / 20.0;
                    let (px, py) = drawn(t, (a.0 + (c.0 - a.0) * s, a.1 + (c.1 - a.1) * s));
                    let inside = px > b.bg_x
                        && px < b.bg_x + b.bg_width
                        && py > b.bg_y
                        && py < b.bg_y + b.bg_height;
                    assert!(
                        !inside,
                        "label of {} runs into the name of {}",
                        commit.id, branch.name
                    );
                }
            }
        }
    }
}

/// The corner points of an arrow path (`M`, `L` and the ends of `A`).
fn arrow_points(path: &str) -> Vec<(f32, f32)> {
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
        let (x, y) = (
            tokens[i + 1 + skip].parse().unwrap(),
            tokens[i + 2 + skip].parse().unwrap(),
        );
        points.push((x, y));
        i += 3 + skip;
    }
    points
}

fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

#[test]
fn rotated_commit_labels_keep_clear_of_the_branch_links() {
    for source in [
        crate::text::test_support::i18n_fixture("km/gitgraph.mmd"),
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("docs/comparison_sources/gitgraph_parallel.mmd"),
        )
        .unwrap(),
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("docs/comparison_sources/gitgraph_release.mmd"),
        )
        .unwrap(),
    ] {
        let (gg, _) = gitgraph(&source);
        let links: Vec<Vec<(f32, f32)>> = gg.arrows.iter().map(|a| arrow_points(&a.path)).collect();
        for commit in &gg.commits {
            let Some(label) = &commit.label else { continue };
            let Some(t) = &label.transform else { continue };
            let (x0, y0, w, h) = (label.bg_x, label.bg_y, label.bg_width, label.bg_height);
            let corners = [(x0, y0), (x0 + w, y0), (x0 + w, y0 + h), (x0, y0 + h)];
            for i in 0..4 {
                let (a, c) = (corners[i], corners[(i + 1) % 4]);
                for step in 0..=20 {
                    let s = step as f32 / 20.0;
                    let p = drawn(t, (a.0 + (c.0 - a.0) * s, a.1 + (c.1 - a.1) * s));
                    for link in &links {
                        for seg in link.windows(2) {
                            let d = distance_to_segment(p, seg[0], seg[1]);
                            assert!(d >= 3.0, "label of {} is {d} from a link", commit.id);
                        }
                    }
                }
            }
        }
    }
}
