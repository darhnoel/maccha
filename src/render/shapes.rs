use crate::config::LayoutConfig;
use crate::theme::Theme;

pub(super) fn edge_decoration_svg(
    point: (f32, f32),
    angle_deg: f32,
    decoration: crate::ir::EdgeDecoration,
    stroke: &str,
    stroke_width: f32,
    at_start: bool,
) -> String {
    let (x, y) = point;
    let mut angle = angle_deg;
    if matches!(
        decoration,
        crate::ir::EdgeDecoration::Diamond | crate::ir::EdgeDecoration::DiamondFilled
    ) && !at_start
    {
        angle += 180.0;
    }
    let join = " stroke-linejoin=\"round\" stroke-linecap=\"round\"";
    let shape = match decoration {
        crate::ir::EdgeDecoration::Circle => format!(
            "<circle cx=\"0\" cy=\"0\" r=\"5\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
            stroke, stroke_width
        ),
        crate::ir::EdgeDecoration::Cross => format!(
            "<path d=\"M -5 -5 L 5 5 M -5 5 L 5 -5\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{join}/>",
            stroke, stroke_width
        ),
        crate::ir::EdgeDecoration::Diamond => {
            let points = "0,0 9,6 18,0 9,-6";
            format!(
                "<polygon points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{join}/>",
                points, stroke, stroke_width
            )
        }
        crate::ir::EdgeDecoration::DiamondFilled => {
            let points = "0,0 9,6 18,0 9,-6";
            format!(
                "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{join}/>",
                points, stroke, stroke, stroke_width
            )
        }
        // Crow's foot notation for ER diagrams
        crate::ir::EdgeDecoration::CrowsFootOne => format!(
            "<path d=\"M 0 -6 L 0 6 M 5 -6 L 5 6\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{join}/>",
            stroke, stroke_width
        ),
        crate::ir::EdgeDecoration::CrowsFootZeroOne => format!(
            "<g><circle cx=\"-4\" cy=\"0\" r=\"4\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/><path d=\"M 4 -6 L 4 6\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{join}/></g>",
            stroke, stroke_width, stroke, stroke_width
        ),
        crate::ir::EdgeDecoration::CrowsFootMany => format!(
            "<path d=\"M 0 -6 L 0 6 M 0 0 L 8 -6 M 0 0 L 8 6\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{join}/>",
            stroke, stroke_width
        ),
        crate::ir::EdgeDecoration::CrowsFootZeroMany => format!(
            "<g><circle cx=\"-4\" cy=\"0\" r=\"4\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/><path d=\"M 4 0 L 12 -6 M 4 0 L 12 6\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{join}/></g>",
            stroke, stroke_width, stroke, stroke_width
        ),
    };
    format!("<g transform=\"translate({x:.2} {y:.2}) rotate({angle:.2})\">{shape}</g>")
}

pub(super) fn arrowhead_svg(
    point: (f32, f32),
    angle_deg: f32,
    stroke: &str,
    stroke_width: f32,
) -> String {
    let size = (stroke_width * 1.5 + 4.5).clamp(5.5, 10.0);
    let half = size * 0.52;
    let (x, y) = point;
    format!(
        "<g transform=\"translate({x:.2} {y:.2}) rotate({angle_deg:.2})\"><polygon points=\"0,0 {neg_size:.2},{half:.2} {neg_size:.2},{neg_half:.2}\" fill=\"{stroke}\"/></g>",
        neg_size = -size,
        half = half,
        neg_half = -half,
    )
}

const SHAPE_JOIN: &str = " stroke-linejoin=\"round\" stroke-linecap=\"round\"";

/// Resolved paint and geometry shared by every per-shape emitter.
struct ShapeCtx<'a> {
    node: &'a crate::layout::NodeLayout,
    theme: &'a Theme,
    config: &'a LayoutConfig,
    stroke: &'a String,
    fill: &'a String,
    dash: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

pub(super) fn shape_svg(
    node: &crate::layout::NodeLayout,
    theme: &Theme,
    config: &LayoutConfig,
) -> String {
    let stroke = node
        .style
        .stroke
        .as_ref()
        .unwrap_or(&theme.primary_border_color);
    let fill = node.style.fill.as_ref().unwrap_or(&theme.primary_color);
    let dash = node
        .style
        .stroke_dasharray
        .as_ref()
        .map(|value| format!(" stroke-dasharray=\"{}\"", value))
        .unwrap_or_default();
    let ctx = ShapeCtx {
        node,
        theme,
        config,
        stroke,
        fill,
        dash,
        x: node.x,
        y: node.y,
        w: node.width,
        h: node.height,
    };
    match node.shape {
        crate::ir::NodeShape::Rectangle => rectangle_svg(&ctx),
        crate::ir::NodeShape::ForkJoin => fork_join_svg(&ctx),
        crate::ir::NodeShape::ActorBox => actor_box_svg(&ctx),
        crate::ir::NodeShape::Diamond => diamond_svg(&ctx),
        crate::ir::NodeShape::Circle | crate::ir::NodeShape::DoubleCircle => circle_svg(&ctx),
        crate::ir::NodeShape::Stadium => stadium_svg(&ctx),
        crate::ir::NodeShape::RoundRect => round_rect_svg(&ctx),
        crate::ir::NodeShape::Cylinder => cylinder_svg(&ctx),
        crate::ir::NodeShape::Subroutine => subroutine_svg(&ctx),
        crate::ir::NodeShape::Hexagon => hexagon_svg(&ctx),
        crate::ir::NodeShape::Parallelogram | crate::ir::NodeShape::ParallelogramAlt => {
            parallelogram_svg(&ctx)
        }
        crate::ir::NodeShape::Trapezoid | crate::ir::NodeShape::TrapezoidAlt => trapezoid_svg(&ctx),
        crate::ir::NodeShape::Asymmetric => asymmetric_svg(&ctx),
        crate::ir::NodeShape::MindmapDefault => mindmap_default_svg(&ctx),
        _ => default_shape_svg(&ctx),
    }
}

fn rectangle_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" ry=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y,
        w,
        h,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn fork_join_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" ry=\"2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y,
        w,
        h,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn actor_box_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" ry=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y,
        w,
        h,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn diamond_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let points = format!(
        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
        cx,
        y,
        x + w,
        cy,
        cx,
        y + h,
        x,
        cy
    );
    format!(
        "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        points,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn circle_svg(ctx: &ShapeCtx) -> String {
    let (node, theme, stroke, fill, dash, join) = (
        ctx.node, ctx.theme, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN,
    );
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let label_empty = node.label.lines.iter().all(|line| line.trim().is_empty());
    let is_state_start = node.id.starts_with("__start_");
    let is_state_end = node.id.starts_with("__end_");
    let (circle_fill, circle_stroke) = if is_state_start {
        (theme.line_color.as_str(), theme.line_color.as_str())
    } else if is_state_end {
        // Final-state marker: outer ring stroke; the filled dot is added below.
        (
            theme.background.as_str(),
            theme.primary_border_color.as_str(),
        )
    } else if label_empty {
        if node.shape == crate::ir::NodeShape::Circle {
            (
                theme.primary_text_color.as_str(),
                theme.primary_text_color.as_str(),
            )
        } else {
            (
                theme.primary_border_color.as_str(),
                theme.background.as_str(),
            )
        }
    } else {
        (fill.as_str(), stroke.as_str())
    };
    let stroke_width = node.style.stroke_width.unwrap_or(1.0);
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let r = (w.min(h)) / 2.0;
    let mut svg = format!(
        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        cx, cy, r, circle_fill, circle_stroke, stroke_width
    );
    if node.shape == crate::ir::NodeShape::DoubleCircle {
        if is_state_end {
            // Filled inner dot to complete the final-state bullseye,
            // matching upstream mermaid (outer ring r, inner dot ~5/7 r).
            let r_dot = (r - 2.0).max(r * 0.5);
            if r_dot > 0.0 {
                svg.push_str(&format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"none\"{join}/>",
                    cx, cy, r_dot, theme.primary_border_color
                ));
            }
        } else {
            let r2 = r - 4.0;
            if r2 > 0.0 {
                let inner_fill = if label_empty {
                    theme.background.as_str()
                } else {
                    "none"
                };
                let inner_stroke = if label_empty {
                    theme.background.as_str()
                } else {
                    circle_stroke
                };
                let inner_stroke_width = if label_empty { 1.2 } else { 1.0 };
                svg.push_str(&format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{join}/>",
                    cx, cy, r2, inner_fill, inner_stroke, inner_stroke_width
                ));
            }
        }
    }
    svg
}

fn stadium_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y,
        w,
        h,
        h / 2.0,
        h / 2.0,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn round_rect_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"10\" ry=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y,
        w,
        h,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn cylinder_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let stroke_width = node.style.stroke_width.unwrap_or(1.0);
    let cx = x + w / 2.0;
    let ry = (h * 0.12).clamp(6.0, 14.0);
    let rx = w / 2.0;
    let mut svg = String::new();
    svg.push_str(&format!(
        "<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        cx,
        y + ry,
        rx,
        ry,
        fill,
        stroke,
        stroke_width
    ));
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y + ry,
        w,
        (h - 2.0 * ry).max(0.0),
        fill,
        stroke,
        stroke_width
    ));
    svg.push_str(&format!(
        "<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        cx,
        y + h - ry,
        rx,
        ry,
        stroke,
        stroke_width
    ));
    svg
}

fn subroutine_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let stroke_width = node.style.stroke_width.unwrap_or(1.0);
    let inset = 6.0;
    let mut svg = format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" ry=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x, y, w, h, fill, stroke, stroke_width
    );
    let y1 = y + 2.0;
    let y2 = y + h - 2.0;
    let x1 = x + inset;
    let x2 = x + w - inset;
    svg.push_str(&format!(
        "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x1:.2}\" y2=\"{y2:.2}\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"{join}/>"
    ));
    svg.push_str(&format!(
        "<line x1=\"{x2:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"{join}/>"
    ));
    svg
}

fn hexagon_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let x1 = x + w * 0.25;
    let x2 = x + w * 0.75;
    let y_mid = y + h / 2.0;
    let points = format!(
        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
        x1,
        y,
        x2,
        y,
        x + w,
        y_mid,
        x2,
        y + h,
        x1,
        y + h,
        x,
        y_mid
    );
    format!(
        "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        points,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn parallelogram_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let offset = w * 0.18;
    let (p1, p2, p3, p4) = if node.shape == crate::ir::NodeShape::Parallelogram {
        (
            (x + offset, y),
            (x + w, y),
            (x + w - offset, y + h),
            (x, y + h),
        )
    } else {
        (
            (x, y),
            (x + w - offset, y),
            (x + w, y + h),
            (x + offset, y + h),
        )
    };
    let points = format!(
        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
        p1.0, p1.1, p2.0, p2.1, p3.0, p3.1, p4.0, p4.1
    );
    format!(
        "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        points,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn trapezoid_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let offset = w * 0.18;
    let (p1, p2, p3, p4) = if node.shape == crate::ir::NodeShape::Trapezoid {
        (
            (x + offset, y),
            (x + w - offset, y),
            (x + w, y + h),
            (x, y + h),
        )
    } else {
        (
            (x, y),
            (x + w, y),
            (x + w - offset, y + h),
            (x + offset, y + h),
        )
    };
    let points = format!(
        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
        p1.0, p1.1, p2.0, p2.1, p3.0, p3.1, p4.0, p4.1
    );
    format!(
        "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        points,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn asymmetric_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let slant = w * 0.22;
    let points = format!(
        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
        x,
        y,
        x + w - slant,
        y,
        x + w,
        y + h / 2.0,
        x + w - slant,
        y + h,
        x,
        y + h
    );
    format!(
        "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        points,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

fn mindmap_default_svg(ctx: &ShapeCtx) -> String {
    let (node, config, stroke, fill, dash, join) = (
        ctx.node, ctx.config, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN,
    );
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    let rd = config.mindmap.default_corner_radius.max(0.0);
    let inner_h = (h - 2.0 * rd).max(0.0);
    let inner_w = (w - 2.0 * rd).max(0.0);
    let rect_path = format!(
        "M{:.2} {:.2} v{:.2} q0,-{rd:.2} {rd:.2},-{rd:.2} h{:.2} q{rd:.2},0 {rd:.2},{rd:.2} v{:.2} q0,{rd:.2} -{rd:.2},{rd:.2} h{:.2} q-{rd:.2},0 -{rd:.2},-{rd:.2} Z",
        x,
        y + h - rd,
        -inner_h,
        inner_w,
        inner_h,
        -inner_w
    );
    let stroke_width = node.style.stroke_width.unwrap_or(1.0);
    let mut svg = format!(
        "<path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        rect_path, fill, stroke, stroke_width
    );
    let line_color = node.style.line_color.as_ref().unwrap_or(stroke);
    let line_width = config.mindmap.divider_line_width;
    let line_y = y + h - stroke_width.max(0.8);
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-opacity=\"0.35\"/>",
        x,
        line_y,
        x + w,
        line_y,
        line_color,
        line_width
    ));
    svg
}

fn default_shape_svg(ctx: &ShapeCtx) -> String {
    let (node, stroke, fill, dash, join) = (ctx.node, ctx.stroke, ctx.fill, &ctx.dash, SHAPE_JOIN);
    let (x, y, w, h) = (ctx.x, ctx.y, ctx.w, ctx.h);
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" ry=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}{join}/>",
        x,
        y,
        w,
        h,
        fill,
        stroke,
        node.style.stroke_width.unwrap_or(1.0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_arrowhead_tip_is_exact_and_body_extends_backward_for_thick_edges() {
        let arrow = arrowhead_svg((80.0, 25.0), 0.0, "#123456", 3.5);
        assert!(arrow.contains("translate(80.00 25.00) rotate(0.00)"));
        assert!(arrow.contains("points=\"0,0 -9.75,5.07 -9.75,-5.07\""));
        assert!(arrow.contains("fill=\"#123456\""));
        assert!(!arrow.contains("stroke-width"));
    }

    #[test]
    fn mindmap_default_shape_honors_zero_corner_radius() {
        let node = crate::layout::NodeLayout {
            id: "mindmap-child".to_string(),
            x: 10.0,
            y: 20.0,
            width: 120.0,
            height: 40.0,
            label: crate::layout::TextBlock {
                lines: vec!["A".to_string()],
                width: 8.0,
                height: 16.0,
            },
            shape: crate::ir::NodeShape::MindmapDefault,
            style: crate::ir::NodeStyle::default(),
            link: None,
            anchor_subgraph: None,
            hidden: false,
            icon: None,
        };
        let mut config = LayoutConfig::default();
        config.mindmap.default_corner_radius = 0.0;

        let svg = shape_svg(&node, &Theme::modern(), &config);

        assert!(svg.contains("q0,-0.00 0.00,-0.00"));
        assert!(svg.contains("h120.00"));
    }
}
