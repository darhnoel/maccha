//! Ink boxes for the i18n suite's ink gate: the canvas boxes of drawn
//! glyph outlines and of the shapes text sits in or beside.

use usvg::fontdb::{Database, ID};

/// An axis-aligned box in canvas px: `[x0, x1] × [y0, y1]`.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Ink {
    /// Whether `self` lies inside `other`, give or take `t` px.
    pub fn inside(self, other: Ink, t: f32) -> bool {
        self.x0 >= other.x0 - t
            && self.y0 >= other.y0 - t
            && self.x1 <= other.x1 + t
            && self.y1 <= other.y1 + t
    }

    pub fn union(self, other: Ink) -> Ink {
        Ink {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    /// How far the two boxes overlap along x and along y (negative: apart).
    pub fn overlap(self, other: Ink) -> (f32, f32) {
        (
            self.x1.min(other.x1) - self.x0.max(other.x0),
            self.y1.min(other.y1) - self.y0.max(other.y0),
        )
    }
}

/// Shapes smaller than this many px² (arrowheads, dots) are ignored.
pub const MIN_SHAPE_AREA: f32 = 150.0;

pub fn collect_shapes(group: &usvg::Group, out: &mut Vec<Ink>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => collect_shapes(group, out),
            usvg::Node::Path(path) if path.is_visible() => {
                let closed = path
                    .data()
                    .segments()
                    .any(|seg| matches!(seg, usvg::tiny_skia_path::PathSegment::Close));
                let Some(rect) = path.abs_bounding_box() else {
                    continue;
                };
                if (path.fill().is_some() || closed)
                    && !is_rotated(path.abs_transform())
                    && rect.width() * rect.height() >= MIN_SHAPE_AREA
                {
                    out.push(Ink {
                        x0: rect.left(),
                        y0: rect.top(),
                        x1: rect.right(),
                        y1: rect.bottom(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// Whether `ts` rotates or skews (its box of a shape is not the shape).
pub fn is_rotated(ts: usvg::Transform) -> bool {
    ts.kx.abs() > 1e-4 || ts.ky.abs() > 1e-4
}

/// The bounding box of glyph `id`'s outline in font units, y up.
pub fn outline_box(db: &Database, font: ID, glyph: u32) -> Option<ttf_parser::Rect> {
    let glyph = u16::try_from(glyph).ok()?;
    db.with_face_data(font, |data, index| {
        let face = ttf_parser::Face::parse(data, index).ok()?;
        face.glyph_bounding_box(ttf_parser::GlyphId(glyph))
    })
    .flatten()
}

/// `rect` (font units) through `ts`, as an axis-aligned canvas box.
pub fn map_box(ts: usvg::Transform, rect: ttf_parser::Rect) -> Ink {
    let corners = [
        (rect.x_min, rect.y_min),
        (rect.x_min, rect.y_max),
        (rect.x_max, rect.y_min),
        (rect.x_max, rect.y_max),
    ];
    let mapped = corners.map(|(x, y)| {
        let (x, y) = (f32::from(x), f32::from(y));
        (ts.sx * x + ts.kx * y + ts.tx, ts.ky * x + ts.sy * y + ts.ty)
    });
    let (xs, ys): (Vec<f32>, Vec<f32>) = mapped.into_iter().unzip();
    Ink {
        x0: xs.iter().copied().fold(f32::INFINITY, f32::min),
        y0: ys.iter().copied().fold(f32::INFINITY, f32::min),
        x1: xs.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        y1: ys.iter().copied().fold(f32::NEG_INFINITY, f32::max),
    }
}
