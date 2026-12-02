use std::collections::BTreeMap;

use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::theme::Theme;

use super::text::{measure_label, measure_label_with_max_width};
use super::{DiagramData, Layout, QuadrantLayout, QuadrantPointLayout, TextBlock};

fn quadrant_palette(_theme: &Theme) -> Vec<String> {
    vec![
        "#6366f1".to_string(), // indigo
        "#f59e0b".to_string(), // amber
        "#10b981".to_string(), // emerald
        "#ef4444".to_string(), // red
        "#8b5cf6".to_string(), // violet
        "#06b6d4".to_string(), // cyan
    ]
}

fn finite_unit_interval(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// How far under its point a label's centre is drawn (and how far over it,
/// when the label goes above).
const LABEL_DROP: f32 = 15.0;
/// Room kept between a point label and a line between quadrants.
const DIVIDER_GAP: f32 = 4.0;

/// Where the centre of a point's label goes, as an offset from the point at
/// `at`. `grid` is the chart's `(left, top, size)`.
///
/// A label is centred under its point, as in mermaid.js. It moves sideways
/// only as far as it needs to stay on its point's side of the vertical
/// line between quadrants, and goes above the point when under it would
/// cross the horizontal line or cover the quadrant's name, and just under
/// that name when neither place is free.
fn point_label_shift(
    at: (f32, f32),
    label: &TextBlock,
    grid: (f32, f32, f32),
    quadrant_labels: &[Option<TextBlock>; 4],
) -> (f32, f32) {
    let (px, py) = at;
    let (left, top, size) = grid;
    let (mid_x, mid_y) = (left + size / 2.0, top + size / 2.0);
    let (half_w, half_h) = (label.width / 2.0, label.height / 2.0);

    let mut x = px;
    if px < mid_x {
        x = x.min(mid_x - DIVIDER_GAP - half_w);
    } else if px > mid_x {
        x = x.max(mid_x + DIVIDER_GAP + half_w);
    }

    // The quadrant's name is centred in the quadrant's width, at its top.
    let right_half = px > mid_x;
    let lower_half = py > mid_y;
    let index = match (right_half, lower_half) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    let name = quadrant_labels[index].as_ref().map(|name| {
        let cx = if right_half {
            mid_x + size / 4.0
        } else {
            left + size / 4.0
        };
        let cy = if lower_half { mid_y } else { top } + LABEL_DROP;
        (cx, cy, name.width / 2.0, name.height / 2.0)
    });
    let fits = |y: f32| {
        let on_its_side = if py < mid_y {
            y + half_h <= mid_y - DIVIDER_GAP
        } else if py > mid_y {
            y - half_h >= mid_y + DIVIDER_GAP
        } else {
            true
        };
        let clear_of_name = name.is_none_or(|(cx, cy, name_w, name_h)| {
            (x - cx).abs() >= half_w + name_w || (y - cy).abs() >= half_h + name_h
        });
        on_its_side && clear_of_name
    };
    // Under the point, else over it, else just under the quadrant's name.
    // Offsets from the point, so that a label left under its point is
    // exactly `LABEL_DROP` under it.
    let under_name = name.map(|(_, cy, _, name_h)| cy + name_h + half_h - py);
    let dy = [Some(LABEL_DROP), Some(-LABEL_DROP), under_name]
        .into_iter()
        .flatten()
        .find(|&dy| fits(py + dy) && py + dy - half_h >= top)
        .unwrap_or(LABEL_DROP);
    (x - px, dy)
}

/// The centre of `point`'s label in `layout`. Layout reserves room for the
/// label there and the renderer draws it there.
pub(crate) fn point_label_centre(
    layout: &QuadrantLayout,
    point: &QuadrantPointLayout,
) -> (f32, f32) {
    let grid = (layout.grid_x, layout.grid_y, layout.grid_width);
    let (dx, dy) = point_label_shift(
        (point.x, point.y),
        &point.label,
        grid,
        &layout.quadrant_labels,
    );
    (point.x + dx, point.y + dy)
}

pub(super) fn compute_quadrant_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> Layout {
    let padding = theme.font_size * 1.6;
    let grid_size = 360.0;
    // Measure axis labels
    let x_left = graph
        .quadrant
        .x_axis_left
        .as_ref()
        .map(|t| measure_label(t, theme, config));
    let x_right = graph
        .quadrant
        .x_axis_right
        .as_ref()
        .map(|t| measure_label(t, theme, config));
    let y_bottom = graph
        .quadrant
        .y_axis_bottom
        .as_ref()
        .map(|t| measure_label(t, theme, config));
    let y_top = graph
        .quadrant
        .y_axis_top
        .as_ref()
        .map(|t| measure_label(t, theme, config));

    // Measure quadrant labels
    let q_labels: [Option<TextBlock>; 4] = [
        graph.quadrant.quadrant_labels[0]
            .as_ref()
            .map(|t| measure_label(t, theme, config)),
        graph.quadrant.quadrant_labels[1]
            .as_ref()
            .map(|t| measure_label(t, theme, config)),
        graph.quadrant.quadrant_labels[2]
            .as_ref()
            .map(|t| measure_label(t, theme, config)),
        graph.quadrant.quadrant_labels[3]
            .as_ref()
            .map(|t| measure_label(t, theme, config)),
    ];

    let y_axis_label_width = y_bottom
        .as_ref()
        .map(|t| t.width)
        .unwrap_or(0.0)
        .max(y_top.as_ref().map(|t| t.width).unwrap_or(0.0));
    let y_axis_width = if y_axis_label_width > 0.0 {
        y_axis_label_width + padding
    } else {
        padding
    };
    let x_axis_height = x_left
        .as_ref()
        .map(|t| t.height + padding)
        .unwrap_or(padding);

    let base_grid_x = y_axis_width + padding;
    let base_width = base_grid_x + grid_size + padding * 2.0;

    // The title wraps only when it is wider than the chart.
    let title = graph.quadrant.title.as_ref().map(|t| {
        measure_label_with_max_width(
            t,
            // The size every label is measured at (see `measure_label`).
            theme.font_size.max(16.0),
            base_width - padding * 2.0,
            config,
            true,
            theme.font_family.as_str(),
        )
    });
    let title_height = title.as_ref().map(|t| t.height + padding).unwrap_or(0.0);
    let base_grid_y = title_height + padding;

    // Measure points before fixing the canvas bounds. QuadrantPointLayout has a
    // single anchor shared by the marker and its label, so reserve any label
    // overflow by translating/expanding the canvas rather than clamping that
    // anchor and changing the point's data mapping.
    let palette = quadrant_palette(theme);
    let grid = (base_grid_x, base_grid_y, grid_size);
    let measured_points: Vec<(f32, f32, TextBlock, String, (f32, f32))> = graph
        .quadrant
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let x = finite_unit_interval(p.x);
            let y = finite_unit_interval(p.y);
            let label = measure_label(&p.label, theme, config);
            let at = (
                base_grid_x + x * grid_size,
                base_grid_y + (1.0 - y) * grid_size,
            );
            let shift = point_label_shift(at, &label, grid, &q_labels);
            (x, y, label, palette[i % palette.len()].clone(), shift)
        })
        .collect();

    let left_overflow = measured_points
        .iter()
        .map(|(x, _, label, _, (dx, _))| {
            (label.width / 2.0 - (base_grid_x + x * grid_size + dx)).max(0.0)
        })
        .fold(0.0, f32::max);
    let grid_x = base_grid_x + left_overflow;
    let right_overflow = measured_points
        .iter()
        .map(|(x, _, label, _, (dx, _))| {
            (base_grid_x + x * grid_size + dx + label.width / 2.0 - base_width).max(0.0)
        })
        .fold(0.0, f32::max);

    // Same for the vertical axis: a wrapped label centred on a point at the
    // top (y = 1) or bottom (y = 0) edge can extend past the canvas.
    let base_height = base_grid_y + grid_size + x_axis_height + padding;
    let top_overflow = measured_points
        .iter()
        .map(|(_, y, label, _, (_, dy))| {
            (label.height / 2.0 - (base_grid_y + (1.0 - y) * grid_size + (dy - LABEL_DROP)))
                .max(0.0)
        })
        .fold(0.0, f32::max);
    let grid_y = base_grid_y + top_overflow;
    let bottom_overflow = measured_points
        .iter()
        .map(|(_, y, label, _, (_, dy))| {
            (base_grid_y + (1.0 - y) * grid_size + (dy - LABEL_DROP) + label.height / 2.0
                - base_height)
                .max(0.0)
        })
        .fold(0.0, f32::max);

    let points: Vec<QuadrantPointLayout> = measured_points
        .into_iter()
        .map(|(x, y, label, color, _)| QuadrantPointLayout {
            label,
            x: grid_x + x * grid_size,
            y: grid_y + (1.0 - y) * grid_size,
            color,
        })
        .collect();

    let width = base_width + left_overflow + right_overflow;
    let height = base_height + top_overflow + bottom_overflow;

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes: BTreeMap::new(),
        edges: Vec::new(),
        subgraphs: Vec::new(),
        width,
        height,
        diagram: DiagramData::Quadrant(QuadrantLayout {
            title,
            title_y: title_height / 2.0,
            x_axis_left: x_left,
            x_axis_right: x_right,
            y_axis_bottom: y_bottom,
            y_axis_top: y_top,
            quadrant_labels: q_labels,
            points,
            grid_x,
            grid_y,
            grid_width: grid_size,
            grid_height: grid_size,
        }),
    }
}
