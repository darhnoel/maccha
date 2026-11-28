pub(super) fn points_to_path(points: &[(f32, f32)]) -> String {
    if points.is_empty() {
        return String::new();
    }
    let deduped = dedupe_points(points);
    if deduped.len() == 1 {
        return format!("M {:.3},{:.3}", deduped[0].0, deduped[0].1);
    }
    let mut d = format!("M {:.3},{:.3}", deduped[0].0, deduped[0].1);
    for (x, y) in deduped.iter().skip(1) {
        d.push_str(&format!(" L {:.3},{:.3}", x, y));
    }
    d
}

/// Render a routed polyline with rounded interior corners.
///
/// Flowchart routing still produces orthogonal/polyline control points because the
/// router needs explicit topology for obstacle avoidance, port validation, and
/// edge-overlap scoring. This presentation helper only trims interior corners and
/// inserts quadratic curves, leaving the first and last endpoint segments straight
/// so arrowhead tangents stay aligned with the validated route.
pub(super) fn rounded_polyline_path(points: &[(f32, f32)], radius: f32) -> String {
    let pts = dedupe_points(points);
    if pts.len() <= 2 || radius <= 0.0 {
        return points_to_path(&pts);
    }

    let mut d = format!("M {:.3},{:.3}", pts[0].0, pts[0].1);
    for idx in 1..pts.len() - 1 {
        let prev = pts[idx - 1];
        let cur = pts[idx];
        let next = pts[idx + 1];
        let in_vec = (cur.0 - prev.0, cur.1 - prev.1);
        let out_vec = (next.0 - cur.0, next.1 - cur.1);
        let in_len = in_vec.0.hypot(in_vec.1);
        let out_len = out_vec.0.hypot(out_vec.1);
        if in_len <= 1e-3 || out_len <= 1e-3 {
            continue;
        }

        let in_unit = (in_vec.0 / in_len, in_vec.1 / in_len);
        let out_unit = (out_vec.0 / out_len, out_vec.1 / out_len);
        let cross = in_unit.0 * out_unit.1 - in_unit.1 * out_unit.0;
        let dot = in_unit.0 * out_unit.0 + in_unit.1 * out_unit.1;

        // Do not curve straight-through points or near U-turns: those are either
        // cleanup artifacts or tight route topology where a curve would imply a
        // different path than the router validated.
        if cross.abs() <= 1e-3 || dot < -0.95 {
            d.push_str(&format!(" L {:.3},{:.3}", cur.0, cur.1));
            continue;
        }

        let trim = radius.min(in_len * 0.45).min(out_len * 0.45);
        if trim <= 0.5 {
            d.push_str(&format!(" L {:.3},{:.3}", cur.0, cur.1));
            continue;
        }

        let before = (cur.0 - in_unit.0 * trim, cur.1 - in_unit.1 * trim);
        let after = (cur.0 + out_unit.0 * trim, cur.1 + out_unit.1 * trim);
        d.push_str(&format!(
            " L {:.3},{:.3} Q {:.3},{:.3} {:.3},{:.3}",
            before.0, before.1, cur.0, cur.1, after.0, after.1
        ));
    }

    let last = pts[pts.len() - 1];
    d.push_str(&format!(" L {:.3},{:.3}", last.0, last.1));
    d
}

/// Port of d3's `curveBasis` (open uniform cubic B-spline). Given control
/// points `P0..Pn-1`, emits an SVG path that mirrors d3's output exactly:
/// `M P0` → `L (5*P0 + P1)/6` → `C (2*Pi-1+Pi)/3, (Pi-1+2*Pi)/3, (Pi-1+4*Pi+Pi+1)/6`
/// for the interior, finishing with a closing cubic to `(Pn-2 + 5*Pn-1)/6`
/// and a `L Pn-1`. Used by tidy-tree / lr-tree mindmap edges to match the
/// curved style Mermaid JS produces.
pub(super) fn basis_curve_path(points: &[(f32, f32)]) -> String {
    let pts = dedupe_points(points);
    let n = pts.len();
    if n == 0 {
        return String::new();
    }
    if n == 1 {
        return format!("M {:.3},{:.3}", pts[0].0, pts[0].1);
    }
    if n == 2 {
        return format!(
            "M {:.3},{:.3} L {:.3},{:.3}",
            pts[0].0, pts[0].1, pts[1].0, pts[1].1
        );
    }
    let mut d = format!("M {:.3},{:.3}", pts[0].0, pts[0].1);
    let p0 = pts[0];
    let p1 = pts[1];
    d.push_str(&format!(
        " L {:.3},{:.3}",
        (5.0 * p0.0 + p1.0) / 6.0,
        (5.0 * p0.1 + p1.1) / 6.0
    ));
    let mut x0 = p0.0;
    let mut y0 = p0.1;
    let mut x1 = p1.0;
    let mut y1 = p1.1;
    for i in 2..n {
        let (x, y) = pts[i];
        d.push_str(&format!(
            " C {:.3},{:.3} {:.3},{:.3} {:.3},{:.3}",
            (2.0 * x0 + x1) / 3.0,
            (2.0 * y0 + y1) / 3.0,
            (x0 + 2.0 * x1) / 3.0,
            (y0 + 2.0 * y1) / 3.0,
            (x0 + 4.0 * x1 + x) / 6.0,
            (y0 + 4.0 * y1 + y) / 6.0
        ));
        x0 = x1;
        y0 = y1;
        x1 = x;
        y1 = y;
    }
    // Closing segment, matching d3's lineEnd for `case 3`: another cubic
    // pretending the final point is repeated, then a straight line to it.
    d.push_str(&format!(
        " C {:.3},{:.3} {:.3},{:.3} {:.3},{:.3}",
        (2.0 * x0 + x1) / 3.0,
        (2.0 * y0 + y1) / 3.0,
        (x0 + 2.0 * x1) / 3.0,
        (y0 + 2.0 * y1) / 3.0,
        (x0 + 5.0 * x1) / 6.0,
        (y0 + 5.0 * y1) / 6.0
    ));
    d.push_str(&format!(" L {:.3},{:.3}", x1, y1));
    d
}

fn dedupe_points(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(points.len());
    for point in points.iter().copied() {
        if out
            .last()
            .map(|prev: &(f32, f32)| {
                (prev.0 - point.0).abs() < 1e-3 && (prev.1 - point.1).abs() < 1e-3
            })
            .unwrap_or(false)
        {
            continue;
        }
        out.push(point);
    }
    out
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LabelRect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

impl LabelRect {
    pub(super) fn from_center(
        center_x: f32,
        center_y: f32,
        label_w: f32,
        label_h: f32,
        pad_x: f32,
        pad_y: f32,
    ) -> Self {
        let width = (label_w + pad_x * 2.0).max(0.0);
        let height = (label_h + pad_y * 2.0).max(0.0);
        Self {
            x: center_x - width * 0.5,
            y: center_y - height * 0.5,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EdgeLabelKind {
    Center,
    Start,
    End,
}

pub(super) fn edge_label_background_visible(
    diagram_kind: crate::ir::DiagramKind,
    label_kind: EdgeLabelKind,
    edge_points: &[(f32, f32)],
    rect: LabelRect,
) -> bool {
    if edge_points.len() < 2 || rect.width <= 0.0 || rect.height <= 0.0 {
        return true;
    }
    let gap = polyline_rect_gap(edge_points, &rect);
    match label_kind {
        EdgeLabelKind::Center => {
            let gap_limit = match diagram_kind {
                crate::ir::DiagramKind::Flowchart => 1.2,
                crate::ir::DiagramKind::Sequence => (rect.height * 0.16).clamp(1.2, 2.4),
                crate::ir::DiagramKind::Requirement => 1.0,
                _ => 0.9,
            };
            gap <= gap_limit
        }
        EdgeLabelKind::Start | EdgeLabelKind::End => match diagram_kind {
            crate::ir::DiagramKind::Sequence => gap <= (rect.height * 0.12).clamp(0.6, 1.4),
            crate::ir::DiagramKind::Flowchart | crate::ir::DiagramKind::Requirement => gap <= 0.35,
            _ => false,
        },
    }
}

fn polyline_rect_gap(points: &[(f32, f32)], rect: &LabelRect) -> f32 {
    if points.len() < 2 {
        return f32::INFINITY;
    }
    let mut best = f32::INFINITY;
    for segment in points.windows(2) {
        let dist = segment_rect_gap(segment[0], segment[1], rect);
        best = best.min(dist);
        if best <= 1e-6 {
            return 0.0;
        }
    }
    best
}

fn segment_rect_gap(a: (f32, f32), b: (f32, f32), rect: &LabelRect) -> f32 {
    if segment_intersects_rect(a, b, rect) {
        return 0.0;
    }
    let mut best = point_rect_distance(a, rect).min(point_rect_distance(b, rect));
    let corners = [
        (rect.x, rect.y),
        (rect.x + rect.width, rect.y),
        (rect.x + rect.width, rect.y + rect.height),
        (rect.x, rect.y + rect.height),
    ];
    for corner in corners {
        best = best.min(point_segment_distance(corner, a, b));
    }
    best
}

fn point_rect_distance(point: (f32, f32), rect: &LabelRect) -> f32 {
    let (px, py) = point;
    let x1 = rect.x;
    let y1 = rect.y;
    let x2 = rect.x + rect.width;
    let y2 = rect.y + rect.height;
    let dx = if px < x1 {
        x1 - px
    } else if px > x2 {
        px - x2
    } else {
        0.0
    };
    let dy = if py < y1 {
        y1 - py
    } else if py > y2 {
        py - y2
    } else {
        0.0
    };
    (dx * dx + dy * dy).sqrt()
}

fn point_segment_distance(point: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let ab_x = b.0 - a.0;
    let ab_y = b.1 - a.1;
    let len_sq = ab_x * ab_x + ab_y * ab_y;
    if len_sq <= 1e-9 {
        let dx = point.0 - a.0;
        let dy = point.1 - a.1;
        return (dx * dx + dy * dy).sqrt();
    }
    let t = ((point.0 - a.0) * ab_x + (point.1 - a.1) * ab_y) / len_sq;
    let t = t.clamp(0.0, 1.0);
    let proj_x = a.0 + ab_x * t;
    let proj_y = a.1 + ab_y * t;
    let dx = point.0 - proj_x;
    let dy = point.1 - proj_y;
    (dx * dx + dy * dy).sqrt()
}

fn segment_intersects_rect(a: (f32, f32), b: (f32, f32), rect: &LabelRect) -> bool {
    if point_in_rect(a, rect) || point_in_rect(b, rect) {
        return true;
    }
    let corners = [
        (rect.x, rect.y),
        (rect.x + rect.width, rect.y),
        (rect.x + rect.width, rect.y + rect.height),
        (rect.x, rect.y + rect.height),
    ];
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];
    edges
        .iter()
        .any(|(c0, c1)| segments_intersect(a, b, *c0, *c1))
}

fn point_in_rect(point: (f32, f32), rect: &LabelRect) -> bool {
    point.0 >= rect.x
        && point.0 <= rect.x + rect.width
        && point.1 >= rect.y
        && point.1 <= rect.y + rect.height
}

fn segments_intersect(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> bool {
    let eps = 1e-6;
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);

    if o1.abs() < eps && on_segment(a, b, c, eps) {
        return true;
    }
    if o2.abs() < eps && on_segment(a, b, d, eps) {
        return true;
    }
    if o3.abs() < eps && on_segment(c, d, a, eps) {
        return true;
    }
    if o4.abs() < eps && on_segment(c, d, b, eps) {
        return true;
    }

    (o1 > 0.0) != (o2 > 0.0) && (o3 > 0.0) != (o4 > 0.0)
}

fn orient(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn on_segment(a: (f32, f32), b: (f32, f32), c: (f32, f32), eps: f32) -> bool {
    c.0 >= a.0.min(b.0) - eps
        && c.0 <= a.0.max(b.0) + eps
        && c.1 >= a.1.min(b.1) - eps
        && c.1 <= a.1.max(b.1) + eps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_label_background_hidden_when_path_is_clear() {
        let points = vec![(0.0, 0.0), (120.0, 0.0)];
        let touching = LabelRect {
            x: 40.0,
            y: -5.0,
            width: 24.0,
            height: 10.0,
        };
        assert!(edge_label_background_visible(
            crate::ir::DiagramKind::Flowchart,
            EdgeLabelKind::Center,
            &points,
            touching
        ));

        let detached = LabelRect {
            x: 40.0,
            y: -30.0,
            width: 24.0,
            height: 10.0,
        };
        assert!(!edge_label_background_visible(
            crate::ir::DiagramKind::Flowchart,
            EdgeLabelKind::Center,
            &points,
            detached
        ));
    }

    #[test]
    fn endpoint_label_background_prefers_no_box_when_not_touching() {
        let points = vec![(0.0, 0.0), (120.0, 0.0)];
        let detached = LabelRect {
            x: 8.0,
            y: -14.0,
            width: 16.0,
            height: 8.0,
        };
        assert!(!edge_label_background_visible(
            crate::ir::DiagramKind::Class,
            EdgeLabelKind::Start,
            &points,
            detached
        ));

        let touching = LabelRect {
            x: 8.0,
            y: -4.0,
            width: 16.0,
            height: 8.0,
        };
        assert!(!edge_label_background_visible(
            crate::ir::DiagramKind::Class,
            EdgeLabelKind::Start,
            &points,
            touching
        ));
        assert!(edge_label_background_visible(
            crate::ir::DiagramKind::Sequence,
            EdgeLabelKind::Start,
            &points,
            touching
        ));
    }

    #[test]
    fn sequence_center_label_background_visible_for_near_clearance() {
        let points = vec![(0.0, 0.0), (120.0, 0.0)];
        let near = LabelRect {
            x: 40.0,
            y: -11.5,
            width: 24.0,
            height: 10.0,
        };
        assert!(edge_label_background_visible(
            crate::ir::DiagramKind::Sequence,
            EdgeLabelKind::Center,
            &points,
            near
        ));
        assert!(!edge_label_background_visible(
            crate::ir::DiagramKind::Flowchart,
            EdgeLabelKind::Center,
            &points,
            near
        ));
    }

    #[test]
    fn sequence_endpoint_label_background_visible_for_small_non_touch_gap() {
        let points = vec![(0.0, 0.0), (120.0, 0.0)];
        let near = LabelRect {
            x: 8.0,
            y: -8.9,
            width: 16.0,
            height: 8.0,
        };
        assert!(edge_label_background_visible(
            crate::ir::DiagramKind::Sequence,
            EdgeLabelKind::Start,
            &points,
            near
        ));
        assert!(!edge_label_background_visible(
            crate::ir::DiagramKind::Class,
            EdgeLabelKind::Start,
            &points,
            near
        ));
    }

    #[test]
    fn rounded_polyline_path_preserves_endpoints_and_rounds_interior_corner() {
        let path = rounded_polyline_path(&[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0)], 10.0);

        assert!(path.starts_with("M 0.000,0.000 L 30.000,0.000"));
        assert!(path.contains(" Q 40.000,0.000 40.000,10.000"));
        assert!(path.ends_with(" L 40.000,40.000"));
    }

    #[test]
    fn rounded_polyline_path_keeps_straight_segments_straight() {
        let path = rounded_polyline_path(&[(0.0, 0.0), (20.0, 0.0), (40.0, 0.0)], 10.0);

        assert_eq!(path, "M 0.000,0.000 L 20.000,0.000 L 40.000,0.000");
    }
}
