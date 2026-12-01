use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use crate::config::LayoutConfig;
use crate::ir::Graph;
use crate::theme::Theme;

use super::text::measure_label_with_font_size;
use super::{
    DiagramData, Layout, PieData, PieLegendItem, PieSliceLayout, PieTitleLayout, TextBlock,
};
use crate::text::extent::label_extent;
use crate::text::measure::NORMAL_WEIGHT;

fn pie_palette(theme: &Theme) -> Vec<String> {
    theme.pie_colors.to_vec()
}

/// Shared geometry for pie percent/category labels that are rendered outside
/// the pie (small slices). The layout (which reserves horizontal space so
/// outside labels never overlap the legend or clip at the edges) and the
/// renderer (which draws the labels) must agree on these values, so they live
/// in one place. See issue #69 where the two sides used different formulas and
/// the "Rats" label overlapped the legend.
pub(crate) fn pie_outside_label_bump(font_size: f32, radius: f32) -> f32 {
    (font_size * 1.6).max(radius * 0.18)
}

/// Horizontal padding of the outside-label background rect.
pub(crate) fn pie_outside_label_pad_x(font_size: f32) -> f32 {
    (font_size * 0.35).max(4.0)
}

/// Whether a slice's percent label has to be moved outside the pie.
pub(crate) fn pie_label_is_outside(arc_len: f32, percent_width: f32, span: f32) -> bool {
    arc_len < percent_width * 1.35 || span < 0.4
}

/// Horizontal extent of an outside label measured from the pie center,
/// including the label background rect padding.
pub(crate) fn pie_outside_label_extent(radius: f32, font_size: f32, label_width: f32) -> f32 {
    radius
        + pie_outside_label_bump(font_size, radius)
        + label_width
        + pie_outside_label_pad_x(font_size)
}

/// Room between a title's lowest ink and the pie, and between two legend
/// rows' ink, in px.
const INK_GAP: f32 = 2.0;

/// The pitch of the legend rows' text: `1.25 em` (Latin metrics), or, when a
/// legend line is non-ASCII, enough for the tallest ink above the baseline
/// plus the deepest below it (a Khmer stack reaches about 1.5 em in all),
/// under the extra lines of the longest label.
fn legend_row_height(labels: &[&TextBlock], theme: &Theme, config: &LayoutConfig) -> f32 {
    let size = theme.pie_legend_text_size;
    let latin = size * 1.25;
    let lines: Vec<&String> = labels.iter().flat_map(|label| &label.lines).collect();
    let Some(ink) = label_extent(&lines, size, &theme.font_family, NORMAL_WEIGHT) else {
        return latin;
    };
    let most = labels
        .iter()
        .map(|l| l.lines.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let extra = (most - 1) as f32 * size * config.label_line_height;
    latin.max(ink.height() + INK_GAP + extra)
}

/// The title baseline and how far to move the pie down for a non-ASCII
/// title, whose ink may reach far below the baseline (Khmer subscripts) or
/// above `title_y` (tall vowels). An ASCII title, or none, keeps `title_y`
/// and the pie where they are.
fn title_room(
    title: Option<&TextBlock>,
    title_y: f32,
    pie_top: f32,
    theme: &Theme,
    config: &LayoutConfig,
) -> (f32, f32) {
    let Some(title) = title else {
        return (title_y, 0.0);
    };
    let size = theme.pie_title_text_size;
    let Some(ink) = label_extent(&title.lines, size, &theme.font_family, NORMAL_WEIGHT) else {
        return (title_y, 0.0);
    };
    let title_y = title_y.max((ink.above + INK_GAP).ceil());
    // The renderer draws line i of the title `i × line height` lower.
    let last = (title.lines.len().max(1) - 1) as f32 * size * config.label_line_height;
    let drop = (title_y + last + ink.below + INK_GAP - pie_top)
        .max(0.0)
        .ceil();
    (title_y, drop)
}

fn sanitize_pie_value(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

#[allow(dead_code)]
fn format_pie_value(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 0.001 {
        format!("{:.0}", rounded)
    } else {
        format!("{:.2}", rounded)
    }
}

#[derive(Clone)]
struct PieDatum {
    index: usize,
    label: String,
    value: f32,
}

/// Assigns palette colours to labels in first-use order; a label keeps the
/// colour it was first given.
struct PieColors {
    palette: Vec<String>,
    color_map: HashMap<String, String>,
    color_index: usize,
}

impl PieColors {
    fn new(palette: Vec<String>) -> Self {
        Self {
            palette,
            color_map: HashMap::new(),
            color_index: 0,
        }
    }

    fn resolve(&mut self, label: &str) -> String {
        if let Some(color) = self.color_map.get(label) {
            return color.clone();
        }
        let color = self.palette[self.color_index % self.palette.len()].clone();
        self.color_index += 1;
        self.color_map.insert(label.to_string(), color.clone());
        color
    }
}

/// The sum of the sanitised slice values, or the equal-slice fallback total
/// (and `true`) when that sum is not positive.
fn pie_total(graph: &Graph) -> (f32, bool) {
    let total: f32 = graph
        .pie_slices
        .iter()
        .map(|slice| sanitize_pie_value(slice.value))
        .sum();
    let fallback_total = graph.pie_slices.len().max(1) as f32;
    let use_equal_fallback = total <= 0.0;
    let total = if use_equal_fallback {
        fallback_total
    } else {
        total
    };
    (total, use_equal_fallback)
}

/// The slices that reach `min_percent`, largest first (ties in source order).
fn filter_and_sort_pie_data(
    graph: &Graph,
    total: f32,
    use_equal_fallback: bool,
    min_percent: f32,
) -> Vec<PieDatum> {
    let mut filtered: Vec<PieDatum> = Vec::new();
    for (idx, slice) in graph.pie_slices.iter().enumerate() {
        let value = if use_equal_fallback {
            1.0
        } else {
            sanitize_pie_value(slice.value)
        };
        let percent = if total > 0.0 {
            value / total * 100.0
        } else {
            0.0
        };
        if percent >= min_percent {
            filtered.push(PieDatum {
                index: idx,
                label: slice.label.clone(),
                value,
            });
        }
    }
    filtered.sort_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.index.cmp(&b.index))
    });
    filtered
}

/// Lays the filtered data out as consecutive arcs from angle 0.
fn build_pie_slice_layouts(
    filtered: &[PieDatum],
    total: f32,
    theme: &Theme,
    config: &LayoutConfig,
    colors: &mut PieColors,
) -> Vec<PieSliceLayout> {
    let mut slices = Vec::new();
    let mut angle = 0.0_f32;
    for datum in filtered {
        let span = datum.value / total * std::f32::consts::PI * 2.0;
        let label = measure_label_with_font_size(
            &datum.label,
            theme.pie_section_text_size,
            config,
            false,
            theme.font_family.as_str(),
        );
        let color = colors.resolve(&datum.label);
        slices.push(PieSliceLayout {
            source: datum.index,
            label,
            value: datum.value,
            start_angle: angle,
            end_angle: angle + span,
            color,
        });
        angle += span;
    }
    slices
}

/// Measures every legend label (in source order) and returns the widest width
/// with the `(label, colour)` pairs.
fn build_pie_legend_items(
    graph: &Graph,
    theme: &Theme,
    config: &LayoutConfig,
    colors: &mut PieColors,
) -> (f32, Vec<(TextBlock, String)>) {
    let mut legend_width: f32 = 0.0;
    let mut legend_items: Vec<(TextBlock, String)> = Vec::new();
    for slice in &graph.pie_slices {
        let value_text = format_pie_value(sanitize_pie_value(slice.value));
        let label_text = if graph.pie_show_data {
            format!("{} [{}]", slice.label, value_text)
        } else {
            slice.label.clone()
        };
        let label = measure_label_with_font_size(
            &label_text,
            theme.pie_legend_text_size,
            config,
            false,
            theme.font_family.as_str(),
        );
        legend_width = legend_width.max(label.width);
        let color = colors.resolve(&slice.label);
        legend_items.push((label, color));
    }
    (legend_width, legend_items)
}

/// Extents (from the pie center) of outside labels on each side, using the
/// same formulas as the renderer so reserved space matches drawn pixels.
/// Returns `(right, left)`.
fn pie_outside_label_extents(
    slices: &[PieSliceLayout],
    total: f32,
    radius: f32,
    theme: &Theme,
) -> (f32, f32) {
    let mut right_outside_extent: f32 = 0.0;
    let mut left_outside_extent: f32 = 0.0;
    for slice in slices {
        let span = (slice.end_angle - slice.start_angle).abs();
        if span <= 0.0001 || total <= 0.0 {
            continue;
        }
        let percent_text = format!("{:.0}%", slice.value / total * 100.0);
        let percent_width = crate::text::metrics::measure_text_width(
            percent_text.as_str(),
            theme.pie_section_text_size,
            theme.font_family.as_str(),
        )
        .unwrap_or(
            crate::text::segment::label_len(&percent_text) as f32
                * theme.pie_section_text_size
                * 0.55,
        );
        let arc_len = radius * span;
        let outside = pie_label_is_outside(arc_len, percent_width, span);
        if !outside {
            continue;
        }
        let extent =
            pie_outside_label_extent(radius, theme.pie_section_text_size, slice.label.width);
        let mid_angle = (slice.start_angle + slice.end_angle) / 2.0;
        if mid_angle.cos() >= 0.0 {
            right_outside_extent = right_outside_extent.max(extent);
        } else {
            left_outside_extent = left_outside_extent.max(extent);
        }
    }
    (right_outside_extent, left_outside_extent)
}

pub(super) fn compute_pie_layout(graph: &Graph, theme: &Theme, config: &LayoutConfig) -> Layout {
    let pie_cfg = &config.pie;
    let mut legend = Vec::new();
    let title_block = graph.pie_title.as_ref().map(|title| {
        measure_label_with_font_size(
            title,
            theme.pie_title_text_size,
            config,
            false,
            theme.font_family.as_str(),
        )
    });

    let palette = pie_palette(theme);
    let (total, use_equal_fallback) = pie_total(graph);
    let filtered = filter_and_sort_pie_data(graph, total, use_equal_fallback, pie_cfg.min_percent);

    let mut colors = PieColors::new(palette);
    let slices = build_pie_slice_layouts(&filtered, total, theme, config, &mut colors);

    let (legend_width, legend_items) = build_pie_legend_items(graph, theme, config, &mut colors);

    let legend_labels: Vec<&TextBlock> = legend_items.iter().map(|(label, _)| label).collect();
    let legend_text_height = legend_row_height(&legend_labels, theme, config);
    let legend_item_height =
        (pie_cfg.legend_rect_size + pie_cfg.legend_spacing).max(legend_text_height);
    let legend_offset = legend_item_height * legend_items.len() as f32 / 2.0;

    let height = pie_cfg.height.max(1.0);
    let pie_width = height;
    let radius = (pie_width.min(height) / 2.0 - pie_cfg.margin).max(1.0);
    let mut center_x = pie_width / 2.0;
    let center_y = height / 2.0;
    let title_y = center_y - (height - 50.0) / 2.0;
    let (title_y, drop) = title_room(
        title_block.as_ref(),
        title_y,
        center_y - radius,
        theme,
        config,
    );
    let (center_y, height) = (center_y + drop, height + drop);
    let suppress_outside_labels = graph.pie_slices.len() >= 4;
    let (right_outside_extent, left_outside_extent) = if !suppress_outside_labels {
        pie_outside_label_extents(&slices, total, radius, theme)
    } else {
        (0.0, 0.0)
    };

    // Shift the pie right when left-side outside labels or a wide (e.g. CJK)
    // title would otherwise clip at x = 0 (issue #112).
    let title_half_width = title_block
        .as_ref()
        .map(|text| text.width / 2.0)
        .unwrap_or(0.0);
    let left_needed =
        (left_outside_extent + pie_cfg.margin * 0.35).max(title_half_width + pie_cfg.margin * 0.25);
    let left_shift = (left_needed - center_x).max(0.0);
    center_x += left_shift;

    let legend_x = center_x
        + (radius + pie_cfg.margin * 0.6).max(right_outside_extent + pie_cfg.margin * 0.35);

    for (idx, (label, color)) in legend_items.into_iter().enumerate() {
        let vertical = idx as f32 * legend_item_height - legend_offset;
        legend.push(PieLegendItem {
            x: legend_x,
            y: center_y + vertical,
            label,
            color,
            marker_size: pie_cfg.legend_rect_size,
            value: sanitize_pie_value(graph.pie_slices[idx].value),
        });
    }

    let width = (legend_x
        + pie_cfg.legend_rect_size
        + pie_cfg.legend_spacing
        + legend_width
        + pie_cfg.margin * 0.4)
        // A wide title (e.g. CJK, issue #112) must also fit in the viewbox.
        .max(center_x + title_half_width + pie_cfg.margin * 0.25);
    let title_layout = title_block.map(|text| PieTitleLayout {
        x: center_x,
        y: title_y,
        text,
    });

    Layout {
        elements: Default::default(),
        kind: graph.kind,
        nodes: BTreeMap::new(),
        edges: Vec::new(),
        subgraphs: Vec::new(),
        width: width.max(200.0),
        height: height.max(1.0),
        diagram: DiagramData::Pie(PieData {
            slices,
            legend,
            center: (center_x, center_y),
            radius,
            title: title_layout,
        }),
    }
}

#[cfg(test)]
mod tests {
    use crate::Theme;
    use crate::layout::{DiagramData, PieData};
    use crate::text::extent::{Extent, label_extent};
    use crate::text::scope::with_font_set;
    use crate::text::test_support::{i18n_fixture, layout_with_test_fonts, test_font_set};

    fn pie(source: &str) -> (PieData, f32) {
        let layout = layout_with_test_fonts(source);
        match layout.diagram {
            DiagramData::Pie(pie) => (pie, layout.height),
            _ => panic!("not a pie"),
        }
    }

    fn extent(lines: &[String], size: f32) -> Option<Extent> {
        let theme = Theme::modern();
        let (extent, _) = with_font_set(test_font_set(), || {
            label_extent(lines, size, &theme.font_family, 400)
        });
        extent
    }

    #[test]
    fn non_ascii_legend_rows_leave_room_for_their_ink() {
        let size = Theme::modern().pie_legend_text_size;
        for fixture in ["km/pie.mmd", "km-en/pie.mmd", "th/pie.mmd"] {
            let (pie, _) = pie(&i18n_fixture(fixture));
            let lines: Vec<String> = pie
                .legend
                .iter()
                .flat_map(|item| item.label.lines.clone())
                .collect();
            let ink = extent(&lines, size).expect("non-ASCII legend");
            for pair in pie.legend.windows(2) {
                let pitch = pair[1].y - pair[0].y;
                assert!(
                    pitch >= ink.height() + 1.0,
                    "{fixture}: rows {pitch}px apart, ink {ink:?}"
                );
            }
        }
    }

    #[test]
    fn non_ascii_title_ink_clears_the_pie() {
        let size = Theme::modern().pie_title_text_size;
        for fixture in ["km/pie.mmd", "km-en/pie.mmd", "ko/pie.mmd", "ja/pie.mmd"] {
            let (pie, height) = pie(&i18n_fixture(fixture));
            let title = pie.title.expect("a title");
            let ink = extent(&title.text.lines, size).expect("non-ASCII title");
            let pie_top = pie.center.1 - pie.radius;
            assert!(
                title.y + ink.below + 2.0 <= pie_top,
                "{fixture}: title ink to {}, pie from {pie_top}",
                title.y + ink.below
            );
            assert!(
                title.y - ink.above >= 0.0,
                "{fixture}: title above the canvas"
            );
            assert!(
                pie.center.1 + pie.radius <= height,
                "{fixture}: pie below the canvas"
            );
        }
    }

    #[test]
    fn ascii_pie_geometry_is_unchanged() {
        let source = "pie title Monthly budget of my family\n  \"Rent\" : 40\n  \"Food\" : 30\n  \"Commute\" : 20\n";
        let (pie, height) = pie(source);
        let title = pie.title.unwrap();
        assert_eq!((title.y, pie.center.1, height), (25.0, 180.0, 360.0));
        for pair in pie.legend.windows(2) {
            assert_eq!(pair[1].y - pair[0].y, 17.0 * 1.25);
        }
    }
}
