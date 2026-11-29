//! Deterministic pruning edge cases shared by the Task B4 equivalence tests
//! in `routing` and `flowchart::path_cleanup`.

use crate::layout::routing::Segment;

/// Deterministic generator of pruning edge cases (fixed-seed LCG).
pub(in crate::layout) struct PruneCaseGen(u64);

impl PruneCaseGen {
    pub(in crate::layout) fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn below(&mut self, n: u32) -> u32 {
        self.next_u32() % n
    }

    fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    fn pick(&mut self, values: &[f32]) -> f32 {
        values[self.below(values.len() as u32) as usize]
    }

    /// A query path: mostly orthogonal polylines, sometimes diagonal ones,
    /// with segment lengths from 1e-3 to 1e3.
    pub(in crate::layout) fn path(&mut self) -> Vec<(f32, f32)> {
        let origin = (
            self.pick(&[0.0, 37.25, -512.5, 1000.0, 8123.375]),
            self.pick(&[0.0, 12.5, -40.0, 333.3, 4000.0]),
        );
        let count = 2 + self.below(4) as usize;
        let diagonal = self.below(5) == 0;
        let mut points = vec![origin];
        for i in 1..count {
            let len = self.pick(&[1e-3, 0.5, 7.0, 40.0, 120.0, 1e3]);
            let sign = if self.below(2) == 0 { 1.0 } else { -1.0 };
            let last = points[i - 1];
            let next = if diagonal {
                (last.0 + len * sign, last.1 + len * 0.37 * sign)
            } else if (i + self.below(2) as usize).is_multiple_of(2) {
                (last.0 + len * sign, last.1)
            } else {
                (last.0, last.1 + len * sign)
            };
            points.push(next);
        }
        points
    }

    fn path_box(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
        points
            .iter()
            .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| {
                (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
            })
    }

    /// Existing segments around `path`: shifted copies at gaps of 0, 1e-3,
    /// 1e-2, 1e-1, 1, 4 and 12 (collinear overlaps among them), shared
    /// endpoints within 1e-6, segments touching or just clearing the path
    /// box, diagonals (also collinear ones), and far segments.
    pub(in crate::layout) fn segments(&mut self, path: &[(f32, f32)]) -> Vec<Segment> {
        let bounds = Self::path_box(path);
        let count = 1 + self.below(24) as usize;
        let gaps = [
            0.0, 1e-3, 1e-2, 1e-1, 0.99, 1.0, 1.01, 4.0, 4.004, 12.0, 12.012, 13.1,
        ];
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let seg = path[self.below(path.len() as u32 - 1) as usize..][..2].to_vec();
            let (a, b) = (seg[0], seg[1]);
            let gap = self.pick(&gaps);
            let sign = if self.below(2) == 0 { 1.0 } else { -1.0 };
            let segment = match self.below(9) {
                // Shifted copy across the segment: parallel at `gap`.
                0 => {
                    if (a.1 - b.1).abs() <= (a.0 - b.0).abs() {
                        ((a.0, a.1 + gap * sign), (b.0, b.1 + gap * sign))
                    } else {
                        ((a.0 + gap * sign, a.1), (b.0 + gap * sign, b.1))
                    }
                }
                // Shifted copy along the segment: collinear, overlapping or
                // separated by `gap`.
                1 => {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let len = dx.hypot(dy).max(1e-6);
                    let shift = if self.below(2) == 0 {
                        len + gap
                    } else {
                        len * self.unit()
                    };
                    let (ux, uy) = (dx / len * shift * sign, dy / len * shift * sign);
                    ((a.0 + ux, a.1 + uy), (b.0 + ux, b.1 + uy))
                }
                // Shared endpoint within 1e-6.
                2 => {
                    let jitter = self.pick(&[0.0, 5e-7, 1e-6]);
                    let start = (a.0 + jitter, a.1 - jitter);
                    let len = self.pick(&[1e-3, 3.0, 50.0]);
                    if self.below(2) == 0 {
                        (start, (start.0, start.1 + len * sign))
                    } else {
                        (start, (start.0 + len * sign, start.1))
                    }
                }
                // Vertical segment touching or clearing the path box.
                3 => {
                    let x = if sign > 0.0 {
                        bounds.2 + gap
                    } else {
                        bounds.0 - gap
                    };
                    let y = bounds.1 + (bounds.3 - bounds.1) * self.unit();
                    ((x, y - 20.0), (x, y + 20.0 * self.unit()))
                }
                // Horizontal segment touching or clearing the path box.
                4 => {
                    let y = if sign > 0.0 {
                        bounds.3 + gap
                    } else {
                        bounds.1 - gap
                    };
                    let x = bounds.0 + (bounds.2 - bounds.0) * self.unit();
                    ((x - 30.0 * self.unit(), y), (x + 30.0, y))
                }
                // Diagonal through or near the path box.
                5 => {
                    let x = bounds.0 + (bounds.2 - bounds.0 + 40.0) * self.unit() - 20.0;
                    let y = bounds.1 + (bounds.3 - bounds.1 + 40.0) * self.unit() - 20.0;
                    (
                        (x, y),
                        (x + 25.0 * self.unit() - 12.5, y + 25.0 * self.unit() - 12.5),
                    )
                }
                // Collinear diagonal continuation beyond an endpoint.
                6 => {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let start = (b.0 + dx * (gap + 1e-3), b.1 + dy * (gap + 1e-3));
                    (start, (start.0 + dx * 0.5, start.1 + dy * 0.5))
                }
                // Crossing segment through the middle of the path segment.
                7 => {
                    let mid = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                    let half = self.pick(&[1e-3, 2.0, 60.0]);
                    if (a.1 - b.1).abs() <= (a.0 - b.0).abs() {
                        ((mid.0, mid.1 - half), (mid.0, mid.1 + half))
                    } else {
                        ((mid.0 - half, mid.1), (mid.0 + half, mid.1))
                    }
                }
                // Far segment.
                _ => {
                    let x = bounds.2 + 50.0 + 500.0 * self.unit();
                    let y = bounds.1 - 300.0 + 600.0 * self.unit();
                    ((x, y), (x + 80.0 * self.unit(), y))
                }
            };
            out.push(segment);
        }
        out
    }

    pub(in crate::layout) fn clearance(&mut self) -> f32 {
        self.pick(&[0.0, 4.0, 12.0])
    }
}
