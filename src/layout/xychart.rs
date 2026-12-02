use super::*;
use crate::ir::XYChartData;

/// Number of decimals needed so that `step`-spaced tick labels stay distinct.
fn tick_decimals(step: f32) -> usize {
    let step = step.abs();
    if step == 0.0 {
        return 0;
    }
    let mut decimals = 0usize;
    while decimals < 6 {
        let scale = 10f32.powi(decimals as i32);
        if ((step * scale).round() / scale - step).abs() <= step * 1e-3 {
            break;
        }
        decimals += 1;
    }
    decimals
}

/// The y-axis minimum and the (non-degenerate) span, from the explicit axis
/// range or else the finite series values.
fn y_axis_range(data: &XYChartData) -> (f32, f32) {
    // Find min/max values
    let all_values: Vec<f32> = data
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied().filter(|v| v.is_finite()))
        .collect();
    let min_val = data
        .y_axis_min
        .filter(|v| v.is_finite())
        .unwrap_or_else(|| all_values.iter().copied().fold(0.0_f32, f32::min).min(0.0));
    let max_val = data
        .y_axis_max
        .filter(|v| v.is_finite())
        .unwrap_or_else(|| all_values.iter().copied().fold(0.0_f32, f32::max));
    // Guard only against degenerate (zero/near-zero) ranges; sub-1 explicit
    // ranges like `y-axis 0 --> 0.5` must keep their true span.
    let raw_range = max_val - min_val;
    let range = if raw_range.abs() < 1e-6 {
        1.0
    } else {
        raw_range
    };
    (min_val, range)
}

/// The plot rectangle, value scale and per-category bar geometry shared by
/// the series passes.
#[derive(Clone, Copy)]
struct XyPlotGeometry {
    plot_x: f32,
    plot_y: f32,
    plot_height: f32,
    min_val: f32,
    range: f32,
    bar_group_width: f32,
    bar_padding: f32,
    bar_width: f32,
}

/// Lays out every series as bars or a polyline, in series order.
fn build_series_layouts(
    data: &XYChartData,
    geom: &XyPlotGeometry,
) -> (Vec<XYChartBarLayout>, Vec<XYChartLineLayout>) {
    let XyPlotGeometry {
        plot_x,
        plot_y,
        plot_height,
        min_val,
        range,
        bar_group_width,
        bar_padding,
        bar_width,
    } = *geom;
    let colors = [
        "#4e79a7".to_string(),
        "#f28e2c".to_string(),
        "#e15759".to_string(),
        "#76b7b2".to_string(),
        "#59a14f".to_string(),
        "#edc949".to_string(),
        "#af7aa1".to_string(),
        "#ff9da7".to_string(),
    ];

    let mut bars = Vec::new();
    let mut lines = Vec::new();
    let mut bar_series_idx = 0;

    for (series_idx, series) in data.series.iter().enumerate() {
        let color = colors
            .get(series_idx % colors.len())
            .cloned()
            .unwrap_or_else(|| "#333".to_string());

        match series.kind {
            crate::ir::XYSeriesKind::Bar => {
                for (i, value) in series.values.iter().copied().enumerate() {
                    if !value.is_finite() {
                        // Skip NaN/Infinity instead of fabricating a bar at 0.
                        continue;
                    }
                    // Keep bars at (or below) the axis minimum visible, like
                    // mermaid-js which enforces a minimum bar height.
                    let bar_height = (((value - min_val) / range) * plot_height).max(2.0);
                    let x = plot_x
                        + i as f32 * bar_group_width
                        + bar_padding
                        + bar_series_idx as f32 * bar_width;
                    let y = plot_y + plot_height - bar_height;

                    bars.push(XYChartBarLayout {
                        series: series_idx,
                        index: i,
                        x,
                        y,
                        width: bar_width,
                        height: bar_height,
                        value,
                        color: color.clone(),
                    });
                }
                bar_series_idx += 1;
            }
            crate::ir::XYSeriesKind::Line => {
                let finite = || {
                    series
                        .values
                        .iter()
                        .copied()
                        .enumerate()
                        .filter(|(_, value)| value.is_finite())
                };
                let indices: Vec<usize> = finite().map(|(i, _)| i).collect();
                let points: Vec<(f32, f32)> = finite()
                    .map(|(i, value)| {
                        let x = plot_x + i as f32 * bar_group_width + bar_group_width / 2.0;
                        let y = plot_y + plot_height - ((value - min_val) / range) * plot_height;
                        (x, y)
                    })
                    .collect();

                lines.push(XYChartLineLayout {
                    series: series_idx,
                    indices,
                    points,
                    color,
                });
            }
        }
    }
    (bars, lines)
}

/// X-axis category labels with their centre x.
fn build_x_axis_categories(
    data: &XYChartData,
    plot_x: f32,
    bar_group_width: f32,
) -> Vec<(String, f32)> {
    data.x_axis_categories
        .iter()
        .enumerate()
        .map(|(i, cat)| {
            let x = plot_x + i as f32 * bar_group_width + bar_group_width / 2.0;
            (cat.clone(), x)
        })
        .collect()
}

/// Five evenly spaced y-axis tick labels with their y positions.
fn build_y_axis_ticks(
    plot_y: f32,
    plot_height: f32,
    min_val: f32,
    range: f32,
) -> Vec<(String, f32)> {
    let num_ticks = 5;
    let tick_step = range / num_ticks as f32;
    let decimals = tick_decimals(tick_step);
    (0..=num_ticks)
        .map(|i| {
            let value = min_val + (i as f32 / num_ticks as f32) * range;
            let y = plot_y + plot_height - (i as f32 / num_ticks as f32) * plot_height;
            (format!("{:.*}", decimals, value), y)
        })
        .collect()
}

/// Per-category group width, the padding inside a group and the width of one
/// bar, for `plot_width` split over the categories.
fn bar_group_geometry(data: &XYChartData, plot_width: f32) -> (f32, f32, f32) {
    // Number of categories
    let num_categories = data
        .x_axis_categories
        .len()
        .max(
            data.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(0),
        )
        .max(1);

    let bar_group_width = plot_width / num_categories as f32;
    let bar_padding = bar_group_width * 0.1;

    // Count bar series for width calculation
    let bar_count = data
        .series
        .iter()
        .filter(|s| s.kind == crate::ir::XYSeriesKind::Bar)
        .count()
        .max(1);
    let bar_width = (bar_group_width - bar_padding * 2.0) / bar_count as f32;
    (bar_group_width, bar_padding, bar_width)
}

pub(super) fn compute_xychart_layout(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
) -> Layout {
    let data = &graph.xychart;
    let padding = 40.0;
    let y_axis_width = 60.0;
    let category_blocks: Vec<_> = data
        .x_axis_categories
        .iter()
        .map(|category| measure_label(category, theme, config))
        .collect();
    let x_axis_label = data
        .x_axis_label
        .as_ref()
        .map(|label| measure_label(label, theme, config));
    let category_height = category_blocks
        .iter()
        .map(|block| block.height)
        .fold(0.0_f32, f32::max);
    let x_axis_height = (category_height
        + 16.0
        + x_axis_label
            .as_ref()
            .map(|label| label.height + 10.0)
            .unwrap_or(0.0))
    .max(40.0);
    let measured_category_width = category_blocks
        .windows(2)
        .map(|pair| pair[0].width / 2.0 + pair[1].width / 2.0 + 12.0)
        .fold(0.0_f32, f32::max);
    let plot_width = 400.0_f32.max(measured_category_width * category_blocks.len().max(1) as f32);
    let plot_height = 250.0;

    let width = padding * 2.0 + y_axis_width + plot_width;
    // The title wraps only when it is wider than the chart, not at the
    // node-label limit. Size the title band from the measured (possibly
    // wrapped) title so long titles do not overlap the plot area.
    let title = data.title.as_ref().map(|t| {
        measure_label_with_max_width(
            t,
            // The size every label is measured at (see `measure_label`).
            theme.font_size.max(16.0),
            width - padding * 2.0,
            config,
            true,
            theme.font_family.as_str(),
        )
    });
    let title_height = title
        .as_ref()
        .map(|t| (t.height + 12.0).max(30.0))
        .unwrap_or(0.0);
    let height = padding * 2.0 + title_height + plot_height + x_axis_height;

    let plot_x = padding + y_axis_width;
    let plot_y = padding + title_height;

    let (min_val, range) = y_axis_range(data);

    let (bar_group_width, bar_padding, bar_width) = bar_group_geometry(data, plot_width);

    let (bars, lines) = build_series_layouts(
        data,
        &XyPlotGeometry {
            plot_x,
            plot_y,
            plot_height,
            min_val,
            range,
            bar_group_width,
            bar_padding,
            bar_width,
        },
    );

    // X-axis categories
    let x_axis_categories = build_x_axis_categories(data, plot_x, bar_group_width);

    // Y-axis ticks
    let y_axis_ticks = build_y_axis_ticks(plot_y, plot_height, min_val, range);

    let y_axis_label = data
        .y_axis_label
        .as_ref()
        .map(|l| measure_label(l, theme, config));

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes: BTreeMap::new(),
        edges: Vec::new(),
        subgraphs: Vec::new(),
        diagram: DiagramData::XYChart(XYChartLayout {
            title,
            title_y: padding + title_height / 2.0,
            x_axis_label,
            x_axis_label_y: plot_y + plot_height + x_axis_height - 10.0,
            y_axis_label,
            y_axis_label_x: padding,
            x_axis_categories,
            y_axis_ticks,
            bars,
            lines,
            plot_x,
            plot_y,
            plot_width,
            plot_height,
            width,
            height,
        }),
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use crate::config::LayoutConfig;
    use crate::layout::{DiagramData, compute_layout};
    use crate::parser::parse_mermaid;
    use crate::theme::Theme;

    fn title_lines(source: &str) -> (Vec<String>, f32) {
        let graph = parse_mermaid(source).unwrap().graph;
        let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());
        let DiagramData::XYChart(chart) = layout.diagram else {
            panic!("not an XY chart");
        };
        (chart.title.unwrap().lines, chart.width)
    }

    #[test]
    fn a_title_that_fits_the_chart_stays_on_one_line() {
        // It used to wrap at the 22-character node-label limit, whatever
        // the chart's width.
        let (lines, width) = title_lines(
            "xychart-beta\n  title \"Quarterly revenue by product line in 2026\"\n  x-axis [jan, feb, mar, apr, may, jun, jul, aug, sep, oct, nov, dec]\n  bar [2, 4, 6, 8, 5, 3, 2, 4, 6, 8, 5, 3]",
        );
        assert_eq!(
            lines,
            ["Quarterly revenue by product line in 2026"],
            "chart {width} wide"
        );
    }

    #[test]
    fn a_title_wider_than_the_chart_still_wraps() {
        let long = "word ".repeat(60);
        let (lines, _) = title_lines(&format!(
            "xychart-beta\n  title \"{}\"\n  x-axis [a, b]\n  bar [1, 2]",
            long.trim()
        ));
        assert!(lines.len() > 1, "{lines:?}");
    }
}
