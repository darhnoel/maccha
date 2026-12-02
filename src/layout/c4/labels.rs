//! Relationship labels: the room they need between two shapes, and where
//! each one is drawn beside its arrow.

use super::super::{C4BoundaryLayout, C4RelLayout, C4ShapeLayout};
use super::c4_segment_hits_box;
use super::text::estimate_text_width;
use crate::text::measure::css_font_weight;
use std::collections::HashMap;

/// Room kept between a label and its arrow, and on each side of a label
/// between two shapes.
const LABEL_GAP: f32 = 4.0;
/// Score of a label crossing one leg of an arrow: worse than moving it
/// anywhere the search reaches, not as bad as covering a shape.
const ARROW_CROSSING_COST: f32 = 1_000.0;

/// The gap two shapes need between them for the labels of the relations
/// joining them, either way.
#[derive(Default)]
pub(super) struct C4RelGaps(HashMap<(String, String), f32>);

impl C4RelGaps {
    pub(super) fn get(&self, a: &str, b: &str) -> Option<f32> {
        self.0.get(&(a.to_string(), b.to_string())).copied()
    }
}

/// The widest label (or technology) of the relations between each pair of
/// shapes, plus room on both sides.
pub(super) fn c4_rel_label_gaps(
    c4: &crate::ir::C4Data,
    conf: &crate::config::C4Config,
    fast_metrics: bool,
) -> C4RelGaps {
    let weight = css_font_weight(&conf.message_font_weight);
    let width = |text: &str| {
        estimate_text_width(
            text,
            conf.message_font_size,
            &conf.message_font_family,
            weight,
            fast_metrics,
        )
    };
    let mut gaps = HashMap::new();
    for rel in &c4.rels {
        let widest = rel
            .techn
            .as_deref()
            .map_or(0.0, width)
            .max(width(&rel.label));
        let need = widest + LABEL_GAP * 4.0;
        for key in [
            (rel.from.clone(), rel.to.clone()),
            (rel.to.clone(), rel.from.clone()),
        ] {
            let gap = gaps.entry(key).or_insert(0.0f32);
            *gap = gap.max(need);
        }
    }
    C4RelGaps(gaps)
}

/// Places every relationship's label beside its arrow, clear of shapes,
/// other labels and arrows where it can. Returns the right and bottom
/// edges of the labels, for the canvas.
pub(super) fn place_c4_rel_labels(
    rels: &mut [C4RelLayout],
    shapes: &[C4ShapeLayout],
    boundaries: &[C4BoundaryLayout],
    conf: &crate::config::C4Config,
) -> (f32, f32) {
    for rel in rels.iter_mut() {
        let (dx, dy) = beside_arrow(rel, conf);
        rel.offset_x += dx;
        rel.offset_y += dy;
    }
    resolve_c4_rel_label_offsets(rels, shapes, boundaries, conf);
    rels.iter()
        .map(|rel| c4_rel_label_rect(rel, conf, (0.0, 0.0)))
        .fold((0.0f32, 0.0f32), |(right, bottom), r| {
            (right.max(r.x + r.width), bottom.max(r.y + r.height))
        })
}

/// How far to move a label from the middle of its two ends to sit beside
/// its arrow: just above a level leg (the middle leg of a detour, which
/// runs above or below the shapes, or a level arrow), just right of an
/// upright one. A slanted arrow keeps its label on its middle.
fn beside_arrow(rel: &C4RelLayout, conf: &crate::config::C4Config) -> (f32, f32) {
    let at = c4_rel_label_rect(rel, conf, (0.0, 0.0));
    let (cx, cy) = (at.x + at.width / 2.0, at.y + at.height / 2.0);
    let w = &rel.waypoints;
    let leg = if w.len() > 2 {
        let mid = (w.len() - 1) / 2;
        (w[mid], w[mid + 1])
    } else {
        (rel.start, rel.end)
    };
    let ((x1, y1), (x2, y2)) = leg;
    if (y1 - y2).abs() < f32::EPSILON {
        let mid_x = (x1 + x2) / 2.0;
        let above = !(w.len() > 2 && y1 > rel.start.1);
        let target_y = if above {
            y1 - LABEL_GAP - at.height / 2.0
        } else {
            y1 + LABEL_GAP + at.height / 2.0
        };
        // The label block's centre is not the primary label's, when a
        // technology hangs under it: move the block, keep the shape.
        (mid_x - cx, target_y - cy)
    } else if (x1 - x2).abs() < f32::EPSILON {
        (x1 + LABEL_GAP + at.width / 2.0 - cx, (y1 + y2) / 2.0 - cy)
    } else {
        (0.0, 0.0)
    }
}

#[derive(Clone, Copy)]
struct C4Rect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn resolve_c4_rel_label_offsets(
    rels: &mut [C4RelLayout],
    shapes: &[C4ShapeLayout],
    boundaries: &[C4BoundaryLayout],
    conf: &crate::config::C4Config,
) {
    if rels.is_empty() {
        return;
    }
    let shape_obstacles: Vec<C4Rect> = shapes
        .iter()
        .map(|shape| C4Rect {
            x: shape.x,
            y: shape.y,
            width: shape.width,
            height: shape.height,
        })
        .chain(boundaries.iter().flat_map(boundary_text_rects))
        .collect();
    let mut placed_labels: Vec<C4Rect> = Vec::with_capacity(rels.len());
    let paths: Vec<Vec<(f32, f32)>> = rels.iter().map(|rel| rel.waypoints.clone()).collect();
    let step = (conf.message_font_size * 1.2).max(10.0);

    for rel in rels.iter_mut() {
        let dx = rel.end.0 - rel.start.0;
        let dy = rel.end.1 - rel.start.1;
        let len = (dx * dx + dy * dy).sqrt();
        let (tangent_x, tangent_y, normal_x, normal_y) = if len > 1e-3 {
            let tx = dx / len;
            let ty = dy / len;
            (tx, ty, -ty, tx)
        } else {
            (1.0, 0.0, 0.0, -1.0)
        };

        let mut candidates = Vec::with_capacity(64);
        candidates.push((0.0, 0.0));
        for ring in 1..=6 {
            let dist = step * ring as f32;
            for normal_sign in [-1.0f32, 1.0f32] {
                candidates.push((normal_x * dist * normal_sign, normal_y * dist * normal_sign));
                if ring <= 3 {
                    for tangent_sign in [-1.0f32, 1.0f32] {
                        let tangent_dist = dist * 0.75 * tangent_sign;
                        candidates.push((
                            normal_x * dist * normal_sign + tangent_x * tangent_dist,
                            normal_y * dist * normal_sign + tangent_y * tangent_dist,
                        ));
                    }
                }
            }
        }

        let mut best_delta = (0.0f32, 0.0f32);
        let mut best_rect = c4_rel_label_rect(rel, conf, (0.0, 0.0));
        let mut best_score = c4_rel_label_score(&best_rect, &shape_obstacles, &placed_labels, 0.0)
            + arrow_crossings(&best_rect, &paths) * ARROW_CROSSING_COST;

        for delta in candidates.into_iter().skip(1) {
            let rect = c4_rel_label_rect(rel, conf, delta);
            let displacement = (delta.0 * delta.0 + delta.1 * delta.1).sqrt();
            let score = c4_rel_label_score(&rect, &shape_obstacles, &placed_labels, displacement)
                + arrow_crossings(&rect, &paths) * ARROW_CROSSING_COST;
            if score < best_score {
                best_score = score;
                best_delta = delta;
                best_rect = rect;
                if best_score < 1e-3 {
                    break;
                }
            }
        }

        rel.offset_x += best_delta.0;
        rel.offset_y += best_delta.1;
        placed_labels.push(best_rect);
    }
}

fn c4_rel_label_rect(
    rel: &C4RelLayout,
    conf: &crate::config::C4Config,
    delta: (f32, f32),
) -> C4Rect {
    let center_x =
        rel.start.0.min(rel.end.0) + (rel.start.0 - rel.end.0).abs() / 2.0 + rel.offset_x + delta.0;
    let center_y =
        rel.start.1.min(rel.end.1) + (rel.start.1 - rel.end.1).abs() / 2.0 + rel.offset_y + delta.1;
    let primary_height = rel.label.height.max(conf.message_font_size);
    let secondary_height = rel
        .techn
        .as_ref()
        .map(|layout| layout.height.max(conf.message_font_size))
        .unwrap_or(0.0);
    let secondary_center_y = center_y + conf.message_font_size + 5.0;
    let top = if secondary_height > 0.0 {
        (center_y - primary_height / 2.0).min(secondary_center_y - secondary_height / 2.0)
    } else {
        center_y - primary_height / 2.0
    };
    let bottom = if secondary_height > 0.0 {
        (center_y + primary_height / 2.0).max(secondary_center_y + secondary_height / 2.0)
    } else {
        center_y + primary_height / 2.0
    };
    let width = rel
        .techn
        .as_ref()
        .map(|layout| layout.width)
        .unwrap_or(0.0)
        .max(rel.label.width)
        .max(conf.message_font_size * 1.2);

    C4Rect {
        x: center_x - width / 2.0,
        y: top,
        width,
        height: (bottom - top).max(primary_height),
    }
}

fn c4_rel_label_score(
    rect: &C4Rect,
    shape_obstacles: &[C4Rect],
    placed_labels: &[C4Rect],
    displacement: f32,
) -> f32 {
    let shape_overlap: f32 = shape_obstacles
        .iter()
        .map(|obstacle| c4_rect_overlap_area(*rect, *obstacle))
        .sum();
    let label_overlap: f32 = placed_labels
        .iter()
        .map(|placed| c4_rect_overlap_area(*rect, *placed))
        .sum();
    shape_overlap * 6.0 + label_overlap * 9.0 + displacement * 0.015
}

fn c4_rect_overlap_area(a: C4Rect, b: C4Rect) -> f32 {
    let ax2 = a.x + a.width;
    let ay2 = a.y + a.height;
    let bx2 = b.x + b.width;
    let by2 = b.y + b.height;
    let ix = ax2.min(bx2) - a.x.max(b.x);
    let iy = ay2.min(by2) - a.y.max(b.y);
    if ix <= 0.0 || iy <= 0.0 {
        return 0.0;
    }
    ix * iy
}

/// How many arrow legs run through `rect`.
fn arrow_crossings(rect: &C4Rect, paths: &[Vec<(f32, f32)>]) -> f32 {
    let bounds = (rect.x, rect.y, rect.width, rect.height);
    paths
        .iter()
        .flat_map(|path| path.windows(2))
        .filter(|leg| c4_segment_hits_box(leg[0], leg[1], bounds, 0.0))
        .count() as f32
}

/// Where a boundary's name, type and description are drawn: centred
/// across the boundary, each `y` below its top (with a little room).
fn boundary_text_rects(boundary: &C4BoundaryLayout) -> Vec<C4Rect> {
    [
        Some(&boundary.label),
        boundary.boundary_type.as_ref(),
        boundary.descr.as_ref(),
    ]
    .into_iter()
    .flatten()
    .map(|text| C4Rect {
        x: boundary.x + boundary.width / 2.0 - text.width / 2.0 - LABEL_GAP,
        y: boundary.y + text.y - text.height / 2.0 - LABEL_GAP,
        width: text.width + LABEL_GAP * 2.0,
        height: text.height + LABEL_GAP * 2.0,
    })
    .collect()
}
