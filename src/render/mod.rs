mod architecture;
mod c4;
#[allow(
    dead_code,
    reason = "written into the SVG by the themeCSS task that follows"
)]
mod css;
#[allow(dead_code)] // the renderers adopt it kind by kind (M3a)
mod element;
mod er;
mod error;
mod gantt;
mod gitgraph;
mod graph;
mod journey;
mod paths;
mod pie;
#[cfg(feature = "png")]
mod png;
mod quadrant;
mod radar;
mod requirement;
mod sankey;
mod shapes;
mod text;
mod timeline;
mod util;
mod xychart;
use crate::config::LayoutConfig;
use crate::layout::{DiagramData, Layout};
use crate::theme::Theme;
use anyhow::Result;
pub use graph::render_svg_with_dimensions;
#[cfg(feature = "png")]
pub use png::write_output_png;
#[cfg(feature = "png")]
pub(crate) use png::{check_scale, is_hex_color, rasterize_png};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct SvgDimensions {
    pub width: f32,
    pub height: f32,
    pub viewbox_x: f32,
    pub viewbox_y: f32,
    pub viewbox_width: f32,
    pub viewbox_height: f32,
}

impl SvgDimensions {
    pub fn aspect_ratio(self) -> f32 {
        self.width / self.height.max(1.0)
    }

    pub fn viewbox_aspect_ratio(self) -> f32 {
        self.viewbox_width / self.viewbox_height.max(1.0)
    }
}

fn fit_dimensions_to_preferred_ratio(
    width: f32,
    height: f32,
    preferred_ratio: Option<f32>,
) -> (f32, f32) {
    let mut width = width.max(1.0);
    let mut height = height.max(1.0);
    let Some(target_ratio) = preferred_ratio else {
        return (width, height);
    };
    if !target_ratio.is_finite() || target_ratio <= 0.0 {
        return (width, height);
    }
    let current_ratio = width / height;
    if (current_ratio - target_ratio).abs() < 1e-6 {
        return (width, height);
    }
    if current_ratio < target_ratio {
        width = height * target_ratio;
    } else {
        height = width / target_ratio;
    }
    (width.max(1.0), height.max(1.0))
}

/// How many pixels the arrowhead marker penetrates past the path endpoint.
///
/// Kept as a public rendering helper for compatibility. The source of truth now
/// lives in `edge_geometry`, so layout routing and SVG marker rendering cannot
/// drift independently.
pub fn arrowhead_inset(
    kind: crate::ir::DiagramKind,
    arrow_kind: Option<crate::ir::EdgeArrowhead>,
) -> f32 {
    crate::edge_geometry::arrowhead_inset(kind, arrow_kind)
}

const SEQUENCE_VIEWBOX_PAD_LEFT: f32 = 50.0;
const SEQUENCE_VIEWBOX_PAD_RIGHT: f32 = 50.0;
const SEQUENCE_VIEWBOX_PAD_TOP: f32 = 10.0;
const SEQUENCE_VIEWBOX_PAD_BOTTOM: f32 = 11.0;

pub fn render_svg(layout: &Layout, theme: &Theme, config: &LayoutConfig) -> String {
    render_svg_with_dimensions(layout, theme, config, None)
}

pub fn measure_svg_dimensions(
    layout: &Layout,
    config: &LayoutConfig,
    dimensions: Option<(f32, f32)>,
) -> SvgDimensions {
    let is_sequence = matches!(layout.diagram, DiagramData::Sequence(_));
    let (width, height, viewbox_x, viewbox_y, viewbox_width, viewbox_height) =
        if let DiagramData::Error(error) = &layout.diagram {
            (
                error.render_width,
                error.render_height,
                0.0,
                0.0,
                error.viewbox_width,
                error.viewbox_height,
            )
        } else if layout.kind == crate::ir::DiagramKind::Requirement {
            let pad_x = config.requirement.render_padding_x;
            let pad_y = config.requirement.render_padding_y;
            let mut width = layout.width + pad_x * 2.0;
            let mut height = layout.height + pad_y * 2.0;
            width = width.max(1.0);
            height = height.max(1.0);
            (width, height, 0.0, 0.0, width, height)
        } else if let DiagramData::C4(c4) = &layout.diagram {
            let width = layout.width.max(1.0);
            let height = layout.height.max(1.0);
            (
                width,
                height,
                c4.viewbox_x,
                c4.viewbox_y,
                c4.viewbox_width,
                c4.viewbox_height,
            )
        } else if let DiagramData::GitGraph(gitgraph) = &layout.diagram {
            let width = layout.width.max(1.0);
            let height = layout.height.max(1.0);
            let viewbox_x = -gitgraph.offset_x;
            let viewbox_y = -gitgraph.offset_y;
            (
                width,
                height,
                viewbox_x,
                viewbox_y,
                gitgraph.width,
                gitgraph.height,
            )
        } else if layout.kind == crate::ir::DiagramKind::Mindmap {
            let pad = config.mindmap.padding;
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;
            for node in layout.nodes.values() {
                min_x = min_x.min(node.x);
                min_y = min_y.min(node.y);
                max_x = max_x.max(node.x + node.width);
                max_y = max_y.max(node.y + node.height);
            }
            if min_x == f32::MAX {
                min_x = 0.0;
                max_x = 1.0;
            }
            if min_y == f32::MAX {
                min_y = 0.0;
                max_y = 1.0;
            }
            let width = (max_x - min_x + pad * 2.0).max(1.0);
            let height = (max_y - min_y + pad * 2.0).max(1.0);
            let viewbox_x = min_x - pad;
            let viewbox_y = min_y - pad;
            (width, height, viewbox_x, viewbox_y, width, height)
        } else if is_sequence {
            let width =
                (layout.width + SEQUENCE_VIEWBOX_PAD_LEFT + SEQUENCE_VIEWBOX_PAD_RIGHT).max(1.0);
            let height =
                (layout.height + SEQUENCE_VIEWBOX_PAD_TOP + SEQUENCE_VIEWBOX_PAD_BOTTOM).max(1.0);
            (
                width,
                height,
                -SEQUENCE_VIEWBOX_PAD_LEFT,
                -SEQUENCE_VIEWBOX_PAD_TOP,
                width,
                height,
            )
        } else {
            let width = layout.width.max(1.0);
            let height = layout.height.max(1.0);
            (width, height, 0.0, 0.0, width, height)
        };

    let preferred_ratio = config
        .preferred_aspect_ratio
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    let (mut target_width, mut target_height) =
        fit_dimensions_to_preferred_ratio(width, height, preferred_ratio);
    if let Some((width, height)) = dimensions
        && width.is_finite()
        && height.is_finite()
        && width > 0.0
        && height > 0.0
    {
        target_width = width;
        target_height = height;
    }

    SvgDimensions {
        width: target_width,
        height: target_height,
        viewbox_x,
        viewbox_y,
        viewbox_width,
        viewbox_height,
    }
}

pub fn write_output_svg(svg: &str, output: Option<&Path>) -> Result<()> {
    match output {
        Some(path) => {
            std::fs::write(path, svg)?;
        }
        None => {
            print!("{}", svg);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LayoutConfig;
    use crate::ir::{Direction, Graph};
    use crate::layout::compute_layout;

    #[test]
    fn render_svg_basic() {
        let mut graph = Graph::new();
        graph.direction = Direction::LeftRight;
        graph.ensure_node(
            "A",
            Some("Alpha".to_string()),
            Some(crate::ir::NodeShape::Rectangle),
        );
        graph.ensure_node(
            "B",
            Some("Beta".to_string()),
            Some(crate::ir::NodeShape::Rectangle),
        );
        graph.edges.push(crate::ir::Edge {
            id: None,
            from: "A".to_string(),
            to: "B".to_string(),
            label: Some("go".to_string()),
            start_label: None,
            end_label: None,
            directed: true,
            arrow_start: false,
            arrow_end: true,
            arrow_start_kind: None,
            arrow_end_kind: None,
            start_decoration: None,
            end_decoration: None,
            style: crate::ir::EdgeStyle::Solid,
        });
        let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());
        let svg = render_svg(&layout, &Theme::modern(), &LayoutConfig::default());
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Alpha"));
        assert!(svg.contains("id=\"edge-0\""));
        assert!(svg.contains("data-edge-id=\"edge-0\""));
        assert!(svg.contains("data-label-kind=\"center\""));
    }

    #[test]
    fn unsafe_node_link_schemes_do_not_emit_svg_anchors() {
        for url in [
            "javascript:alert(document.domain)",
            "JAVASCRIPT:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
        ] {
            let source =
                format!("flowchart LR\n  A[Click me]\n  click A \"{url}\" \"tip\" _blank\n");
            let parsed = crate::parser::parse_mermaid(&source).expect("flowchart parses");
            let theme = Theme::modern();
            let config = LayoutConfig::default();
            let layout = compute_layout(&parsed.graph, &theme, &config);
            let svg = render_svg(&layout, &theme, &config);

            assert!(
                svg.contains("Click me"),
                "node should still render for {url}"
            );
            assert!(
                !svg.contains("<a "),
                "unsafe link should be omitted for {url}"
            );
            assert!(!svg.to_ascii_lowercase().contains("javascript:"));
            assert!(!svg.to_ascii_lowercase().contains("data:text/html"));
            assert!(!svg.to_ascii_lowercase().contains("vbscript:"));
        }
    }

    #[test]
    fn safe_node_links_remain_escaped_and_hardened() {
        let parsed = crate::parser::parse_mermaid(
            "flowchart LR\n  A[Docs]\n  click A \"https://example.com/a?x=1&y=2\" \"tip\" _blank\n",
        )
        .expect("flowchart parses");
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let layout = compute_layout(&parsed.graph, &theme, &config);
        let svg = render_svg(&layout, &theme, &config);

        assert!(svg.contains("href=\"https://example.com/a?x=1&amp;y=2\""));
        assert!(svg.contains("target=\"_blank\" rel=\"noopener noreferrer\""));
    }

    #[test]
    fn flowchart_arrowhead_angle_uses_endpoint_tangent() {
        let points = vec![(10.0, 10.0), (20.0, 10.0), (40.0, 30.0)];
        assert_eq!(
            crate::edge_geometry::edge_endpoint_angle(&points, true),
            0.0
        );
        assert_eq!(
            crate::edge_geometry::edge_endpoint_angle(&points, false),
            45.0
        );
    }

    #[test]
    fn explicit_aspect_mismatch_fills_letterbox_without_distorting_viewbox() {
        let parsed = crate::parser::parse_mermaid("flowchart LR\n  A --> B\n").unwrap();
        let theme = Theme::modern();
        let config = LayoutConfig::default();
        let layout = compute_layout(&parsed.graph, &theme, &config);

        let explicit = render_svg_with_dimensions(&layout, &theme, &config, Some((900.0, 120.0)));
        assert!(explicit.contains("width=\"900\" height=\"120\""));
        assert!(explicit.contains("style=\"background-color:#FFFFFF;\""));
        assert!(!explicit.contains("preserveAspectRatio=\"none\""));

        let natural = render_svg(&layout, &theme, &config);
        assert!(!natural.contains("style=\"background-color:#FFFFFF;\""));
    }

    #[test]
    fn render_svg_normalizes_quoted_font_family() {
        let mut graph = Graph::new();
        graph.direction = Direction::LeftRight;
        graph.ensure_node(
            "A",
            Some("Alpha".to_string()),
            Some(crate::ir::NodeShape::Rectangle),
        );

        let layout = compute_layout(&graph, &Theme::modern(), &LayoutConfig::default());

        let mut theme = Theme::modern();
        theme.font_family = "'trebuchet ms', verdana, arial, sans-serif".to_string();
        let svg = render_svg(&layout, &theme, &LayoutConfig::default());
        assert!(svg.contains("font-family=\"trebuchet ms,verdana,arial,sans-serif\""));

        theme.font_family = "   ".to_string();
        let svg = render_svg(&layout, &theme, &LayoutConfig::default());
        assert!(svg.contains("font-family=\"sans-serif\""));
    }

    #[test]
    fn default_theme_keeps_emoji_font_fallbacks_in_svg() {
        let mut graph = Graph::new();
        graph.direction = Direction::LeftRight;
        graph.ensure_node(
            "A",
            Some("🎉 Yes it does!".to_string()),
            Some(crate::ir::NodeShape::Rectangle),
        );

        let theme = Theme::mermaid_default();
        let layout = compute_layout(&graph, &theme, &LayoutConfig::default());
        let svg = render_svg(&layout, &theme, &LayoutConfig::default());

        assert!(svg.contains("Noto Color Emoji"));
        assert!(svg.contains("Apple Color Emoji"));
        assert!(svg.contains("Segoe UI Emoji"));
    }
}
