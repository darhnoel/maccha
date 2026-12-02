use super::element::{ElementKind, ElementTag, ElementWriter, Tagger};
use super::util::{
    TextAt, escape_xml, normalize_font_family, text_content_svg, text_content_svg_in_italic,
};
use crate::config::LayoutConfig;
use crate::element_ids::ElementIds;
use crate::layout::{C4BoundaryLayout, C4Layout, C4RelLayout, C4ShapeLayout, C4TextLayout};
use crate::text::measure::{NORMAL_WEIGHT, css_font_weight};

pub(super) fn render_c4(c4: &C4Layout, config: &LayoutConfig, ids: &ElementIds) -> String {
    let conf = &config.c4;
    let mut svg = String::new();
    let mut tags = Tagger::new(ids);

    svg.push_str("<defs><symbol id=\"computer\" width=\"24\" height=\"24\"><path transform=\"scale(.5)\" d=\"M2 2v13h20v-13h-20zm18 11h-16v-9h16v9zm-10.228 6l.466-1h3.524l.467 1h-4.457zm14.228 3h-24l2-6h2.104l-1.33 4h18.45l-1.297-4h2.073l2 6zm-5-10h-14v-7h14v7z\"/></symbol></defs>");
    svg.push_str("<defs><symbol id=\"database\" fill-rule=\"evenodd\" clip-rule=\"evenodd\"><path transform=\"scale(.5)\" d=\"M12.258.001l.256.004.255.005.253.008.251.01.249.012.247.015.246.016.242.019.241.02.239.023.236.024.233.027.231.028.229.031.225.032.223.034.22.036.217.038.214.04.211.041.208.043.205.045.201.046.198.048.194.05.191.051.187.053.183.054.18.056.175.057.172.059.168.06.163.061.16.063.155.064.15.066.074.033.073.033.071.034.07.034.069.035.068.035.067.035.066.035.064.036.064.036.062.036.06.036.06.037.058.037.058.037.055.038.055.038.053.038.052.038.051.039.05.039.048.039.047.039.045.04.044.04.043.04.041.04.04.041.039.041.037.041.036.041.034.041.033.042.032.042.03.042.029.042.027.042.026.043.024.043.023.043.021.043.02.043.018.044.017.043.015.044.013.044.012.044.011.045.009.044.007.045.006.045.004.045.002.045.001.045v17l-.001.045-.002.045-.004.045-.006.045-.007.045-.009.044-.011.045-.012.044-.013.044-.015.044-.017.043-.018.044-.02.043-.021.043-.023.043-.024.043-.026.043-.027.042-.029.042-.03.042-.032.042-.033.042-.034.041-.036.041-.037.041-.039.041-.04.041-.041.04-.043.04-.044.04-.045.04-.047.039-.048.039-.05.039-.051.039-.052.038-.053.038-.055.038-.055.038-.058.037-.058.037-.06.037-.06.036-.062.036-.064.036-.064.036-.066.035-.067.035-.068.035-.069.035-.07.034-.071.034-.073.033-.074.033-.15.066-.155.064-.16.063-.163.061-.168.06-.172.059-.175.057-.18.056-.183.054-.187.053-.191.051-.194.05-.198.048-.201.046-.205.045-.208.043-.211.041-.214.04-.217.038-.22.036-.223.034-.225.032-.229.031-.231.028-.233.027-.236.024-.239.023-.241.02-.242.019-.246.016-.247.015-.249.012-.251.01-.253.008-.255.005-.256.004-.258.001-.258-.001-.256-.004-.255-.005-.253-.008-.251-.01-.249-.012-.247-.015-.245-.016-.243-.019-.241-.02-.238-.023-.236-.024-.234-.027-.231-.028-.228-.031-.226-.032-.223-.034-.22-.036-.217-.038-.214-.04-.211-.041-.208-.043-.204-.045-.201-.046-.198-.048-.195-.05-.19-.051-.187-.053-.184-.054-.179-.056-.176-.057-.172-.059-.167-.06-.164-.061-.159-.063-.155-.064-.151-.066-.074-.033-.072-.033-.072-.034-.07-.034-.069-.035-.068-.035-.067-.035-.066-.035-.064-.036-.063-.036-.062-.036-.061-.036-.06-.037-.058-.037-.057-.037-.056-.038-.055-.038-.053-.038-.052-.038-.051-.039-.049-.039-.049-.039-.046-.039-.046-.04-.044-.04-.043-.04-.041-.04-.04-.041-.039-.041-.037-.041-.036-.041-.034-.041-.033-.042-.032-.042-.03-.042-.029-.042-.027-.042-.026-.043-.024-.043-.023-.043-.021-.043-.02-.043-.018-.044-.017-.043-.015-.044-.013-.044-.012-.044-.011-.045-.009-.044-.007-.045-.006-.045-.004-.045-.002-.045-.001-.045v-17l.001-.045.002-.045.004-.045.006-.045.007-.045.009-.044.011-.045.012-.044.013-.044.015-.044.017-.043.018-.044.02-.043.021-.043.023-.043.024-.043.026-.043.027-.042.029-.042.03-.042.032-.042.033-.042.034-.041.036-.041.037-.041.039-.041.04-.041.041-.04.043-.04.044-.04.046-.04.046-.039.049-.039.049-.039.051-.039.052-.038.053-.038.055-.038.056-.038.057-.037.058-.037.06-.037.061-.036.062-.036.063-.036.064-.036.066-.035.067-.035.068-.035.069-.035.07-.034.072-.034.072-.033.074-.033.151-.066.155-.064.159-.063.164-.061.167-.06.172-.059.176-.057.179-.056.184-.054.187-.053.19-.051.195-.05.198-.048.201-.046.204-.045.208-.043.211-.041.214-.04.217-.038.22-.036.223-.034.226-.032.228-.031.231-.028.234-.027.236-.024.238-.023.241-.02.243-.019.245-.016.247-.015.249-.012.251-.01.253-.008.255-.005.256-.004.258-.001.258.001z\"/></symbol></defs>");
    svg.push_str("<defs><symbol id=\"clock\" width=\"24\" height=\"24\"><path transform=\"scale(.5)\" d=\"M12 2c5.514 0 10 4.486 10 10s-4.486 10-10 10-10-4.486-10-10 4.486-10 10-10zm0-2c-6.627 0-12 5.373-12 12s5.373 12 12 12 12-5.373 12-12-5.373-12-12-12zm5.848 12.459c.202.038.202.333.001.372-1.907.361-6.045 1.111-6.547 1.111-.719 0-1.301-.582-1.301-1.301 0-.512.77-5.447 1.125-7.445.034-.192.312-.181.343.014l.985 6.238 5.394 1.011z\"/></symbol></defs>");

    for shape in &c4.shapes {
        let shape_svg = render_c4_shape(shape, conf);
        tags.wrap(
            &mut svg,
            ElementKind::Node,
            ids.node(&shape.id),
            None,
            &shape_svg,
        );
    }

    for boundary in &c4.boundaries {
        // A boundary is named by its Mermaid ID.
        let boundary_svg = render_c4_boundary(boundary, conf);
        tags.wrap(
            &mut svg,
            ElementKind::Cluster,
            &boundary.id,
            None,
            &boundary_svg,
        );
    }

    svg.push_str("<defs><marker id=\"arrowhead\" refX=\"9\" refY=\"5\" markerUnits=\"userSpaceOnUse\" markerWidth=\"12\" markerHeight=\"12\" orient=\"auto\"><path d=\"M 0 0 L 10 5 L 0 10 z\"/></marker></defs>");
    svg.push_str("<defs><marker id=\"arrowend\" refX=\"1\" refY=\"5\" markerUnits=\"userSpaceOnUse\" markerWidth=\"12\" markerHeight=\"12\" orient=\"auto\"><path d=\"M 10 0 L 0 5 L 10 10 z\"/></marker></defs>");
    svg.push_str("<defs><marker id=\"crosshead\" markerWidth=\"15\" markerHeight=\"8\" orient=\"auto\" refX=\"16\" refY=\"4\"><path fill=\"black\" stroke=\"#000000\" stroke-width=\"1px\" d=\"M 9,2 V 6 L16,4 Z\" style=\"stroke-dasharray: 0, 0;\"/><path fill=\"none\" stroke=\"#000000\" stroke-width=\"1px\" d=\"M 0,1 L 6,7 M 6,1 L 0,7\" style=\"stroke-dasharray: 0, 0;\"/></marker></defs>");
    svg.push_str("<defs><marker id=\"filled-head\" refX=\"18\" refY=\"7\" markerWidth=\"20\" markerHeight=\"28\" orient=\"auto\"><path d=\"M 18,7 L9,13 L14,7 L9,1 Z\"/></marker></defs>");

    svg.push_str("<g>");
    for (idx, rel) in c4.rels.iter().enumerate() {
        // The relation's line and its label, as one element.
        tags.writer.open(
            &mut svg,
            &ElementTag {
                source: Some(ids.node(&rel.from)),
                target: Some(ids.node(&rel.to)),
                index: Some(rel.index),
                ..ElementTag::new(ElementKind::Edge, ids.edge(rel.index))
            },
        );
        svg.push_str(&render_c4_rel(rel, conf, idx == 0));
        ElementWriter::close(&mut svg);
    }
    svg.push_str("</g>");

    svg
}

fn render_c4_shape(shape: &C4ShapeLayout, conf: &crate::config::C4Config) -> String {
    let (default_fill, default_stroke) = c4_shape_colors(conf, shape.kind);
    let fill = shape.bg_color.as_deref().unwrap_or(default_fill);
    let stroke = shape.border_color.as_deref().unwrap_or(default_stroke);
    let font_color = shape.font_color.as_deref().unwrap_or("#FFFFFF");
    let fill = escape_xml(fill);
    let stroke = escape_xml(stroke);
    let font_color = escape_xml(font_color);
    let mut svg = String::new();
    svg.push_str("<g class=\"person-man\">");
    match shape.kind {
        crate::ir::C4ShapeKind::SystemDb
        | crate::ir::C4ShapeKind::ExternalSystemDb
        | crate::ir::C4ShapeKind::ContainerDb
        | crate::ir::C4ShapeKind::ExternalContainerDb
        | crate::ir::C4ShapeKind::ComponentDb
        | crate::ir::C4ShapeKind::ExternalComponentDb => {
            let half = shape.width / 2.0;
            let ellipse = conf.db_ellipse_height;
            svg.push_str(&format!(
                "<path fill=\"{}\" stroke-width=\"{}\" stroke=\"{}\" d=\"M{:.0},{:.0}c0,-{ellipse} {half:.0},-{ellipse} {half:.0},-{ellipse}c0,0 {half:.0},0 {half:.0},{ellipse}l0,{:.0}c0,{ellipse} -{half:.0},{ellipse} -{half:.0},{ellipse}c0,0 -{half:.0},0 -{half:.0},-{ellipse}l0,-{:.0}\"/>",
                fill,
                conf.shape_stroke_width,
                stroke,
                shape.x,
                shape.y,
                shape.height,
                shape.height
            ));
            svg.push_str(&format!(
                "<path fill=\"none\" stroke-width=\"{}\" stroke=\"{}\" d=\"M{:.0},{:.0}c0,{ellipse} {half:.0},{ellipse} {half:.0},{ellipse}c0,0 {half:.0},0 {half:.0},-{ellipse}\"/>",
                conf.shape_stroke_width,
                stroke,
                shape.x,
                shape.y,
            ));
        }
        crate::ir::C4ShapeKind::SystemQueue
        | crate::ir::C4ShapeKind::ExternalSystemQueue
        | crate::ir::C4ShapeKind::ContainerQueue
        | crate::ir::C4ShapeKind::ExternalContainerQueue
        | crate::ir::C4ShapeKind::ComponentQueue
        | crate::ir::C4ShapeKind::ExternalComponentQueue => {
            let half = shape.height / 2.0;
            let curve = conf.queue_curve_radius;
            svg.push_str(&format!(
                "<path fill=\"{}\" stroke-width=\"{}\" stroke=\"{}\" d=\"M{:.0},{:.0}l{:.0},0c{curve},0 {curve},{half} {curve},{half}c0,0 0,{half} -{curve},{half}l-{:.0},0c-{curve},0 -{curve},-{half} -{curve},-{half}c0,0 0,-{half} {curve},-{half}\"/>",
                fill,
                conf.shape_stroke_width,
                stroke,
                shape.x,
                shape.y,
                shape.width,
                shape.width
            ));
            svg.push_str(&format!(
                "<path fill=\"none\" stroke-width=\"{}\" stroke=\"{}\" d=\"M{:.0},{:.0}c-{curve},0 -{curve},{half} -{curve},{half}c0,{half} {curve},{half} {curve},{half}\"/>",
                conf.shape_stroke_width,
                stroke,
                shape.x + shape.width,
                shape.y,
            ));
        }
        _ => {
            svg.push_str(&format!(
                "<rect x=\"{:.0}\" y=\"{:.0}\" fill=\"{}\" stroke=\"{}\" width=\"{:.0}\" height=\"{:.0}\" rx=\"{:.1}\" ry=\"{:.1}\" stroke-width=\"{}\"/>",
                shape.x,
                shape.y,
                fill,
                stroke,
                shape.width,
                shape.height,
                conf.shape_corner_radius,
                conf.shape_corner_radius,
                conf.shape_stroke_width
            ));
        }
    }

    let type_font_size = conf.shape_font_size(shape.kind) - 2.0;
    let type_font_family = conf.shape_font_family(shape.kind);
    svg.push_str(&format!(
        "<text fill=\"{}\" font-family=\"{}\" font-size=\"{}\" font-style=\"italic\" lengthAdjust=\"spacing\" textLength=\"{:.0}\" x=\"{:.0}\" y=\"{:.0}\">{}</text>",
        font_color,
        normalize_font_family(type_font_family),
        type_font_size,
        shape.type_label.width.round(),
        shape.x + shape.width / 2.0 - shape.type_label.width / 2.0,
        shape.y + shape.type_label.y,
        text_content_svg(&shape.type_label.text, type_font_family, TextAt { x: shape.x + shape.width / 2.0 - shape.type_label.width / 2.0, anchor: "start", font_size: type_font_size, weight: NORMAL_WEIGHT })
    ));

    if let Some(image_y) = shape.image_y
        && matches!(
            shape.kind,
            crate::ir::C4ShapeKind::Person | crate::ir::C4ShapeKind::ExternalPerson
        )
    {
        // Shared vector silhouette, replacing the former embedded 48px PNG.
        // Both SVG and native scene output now remain sharp at any scale.
        let icon_size = conf.person_icon_size;
        svg.push_str(&format!(
            "<g class=\"c4-person-icon\" transform=\"translate({:.3} {:.3}) scale({:.6})\" fill=\"{}\"><circle cx=\"24\" cy=\"13\" r=\"10.5\"/><path d=\"M5 42V38C5 31 10 27 16 27H32C38 27 43 31 43 38V42Q43 46 39 46H9Q5 46 5 42Z\"/></g>",
            shape.x + shape.width / 2.0 - icon_size / 2.0,
            shape.y + image_y,
            icon_size / 48.0,
            font_color,
        ));
    }

    let label_font_size = conf.shape_font_size(shape.kind) + 2.0;
    let label_font_family = conf.shape_font_family(shape.kind);
    let label_font_weight = "bold";
    svg.push_str(&c4_text_svg(
        shape.x + shape.width / 2.0,
        first_line_y(shape.y + shape.label.y, &shape.label, label_font_size),
        &shape.label,
        label_font_family,
        label_font_size,
        label_font_weight,
        &font_color,
        false,
    ));

    if let Some(type_or_techn) = &shape.type_or_techn {
        let font_family = conf.shape_font_family(shape.kind);
        let font_weight = conf.shape_font_weight(shape.kind);
        let font_size = conf.shape_font_size(shape.kind);
        svg.push_str(&c4_text_svg(
            shape.x + shape.width / 2.0,
            first_line_y(shape.y + type_or_techn.y, type_or_techn, font_size),
            type_or_techn,
            font_family,
            font_size,
            font_weight,
            &font_color,
            true,
        ));
    }

    if let Some(descr) = &shape.descr {
        let font_family = conf.shape_font_family(shape.kind);
        let font_weight = conf.shape_font_weight(shape.kind);
        let font_size = conf.shape_font_size(shape.kind);
        svg.push_str(&c4_text_svg(
            shape.x + shape.width / 2.0,
            first_line_y(shape.y + descr.y, descr, font_size),
            descr,
            font_family,
            font_size,
            font_weight,
            &font_color,
            false,
        ));
    }

    svg.push_str("</g>");
    svg
}

fn render_c4_boundary(boundary: &C4BoundaryLayout, conf: &crate::config::C4Config) -> String {
    let mut svg = String::new();
    svg.push_str("<g>");
    let fill = boundary.bg_color.as_deref().unwrap_or(&conf.boundary_fill);
    let stroke = boundary
        .border_color
        .as_deref()
        .unwrap_or(&conf.boundary_stroke);
    let font_color = boundary
        .font_color
        .as_deref()
        .unwrap_or(&conf.boundary_stroke);
    let fill_attr = escape_xml(fill);
    let stroke_attr = escape_xml(stroke);
    let font_color_attr = escape_xml(font_color);
    let mut rect_attrs = format!(
        "<rect x=\"{:.0}\" y=\"{:.0}\" fill=\"{}\" stroke=\"{}\" width=\"{:.0}\" height=\"{:.0}\" rx=\"{:.1}\" ry=\"{:.1}\" stroke-width=\"{}\"",
        boundary.x,
        boundary.y,
        fill_attr,
        stroke_attr,
        boundary.width,
        boundary.height,
        conf.boundary_corner_radius,
        conf.boundary_corner_radius,
        conf.boundary_stroke_width
    );
    if !conf.boundary_dasharray.is_empty() {
        rect_attrs.push_str(&format!(
            " stroke-dasharray=\"{}\"",
            escape_xml(&conf.boundary_dasharray)
        ));
    }
    if conf.boundary_fill != "none" && conf.boundary_fill_opacity < 1.0 {
        rect_attrs.push_str(&format!(
            " fill-opacity=\"{:.2}\"",
            conf.boundary_fill_opacity
        ));
    }
    rect_attrs.push_str("/>");
    svg.push_str(&rect_attrs);

    let label_font_size = conf.boundary_font_size + 2.0;
    svg.push_str(&c4_text_svg(
        boundary.x + boundary.width / 2.0,
        boundary.y + boundary.label.y,
        &boundary.label,
        &conf.boundary_font_family,
        label_font_size,
        "bold",
        &font_color_attr,
        false,
    ));

    if let Some(boundary_type) = &boundary.boundary_type {
        svg.push_str(&c4_text_svg(
            boundary.x + boundary.width / 2.0,
            boundary.y + boundary_type.y,
            boundary_type,
            &conf.boundary_font_family,
            conf.boundary_font_size,
            &conf.boundary_font_weight,
            &font_color_attr,
            false,
        ));
    }

    if let Some(descr) = &boundary.descr {
        svg.push_str(&c4_text_svg(
            boundary.x + boundary.width / 2.0,
            boundary.y + descr.y,
            descr,
            &conf.boundary_font_family,
            conf.boundary_font_size - 2.0,
            &conf.boundary_font_weight,
            &font_color_attr,
            false,
        ));
    }

    svg.push_str("</g>");
    svg
}

fn render_c4_rel(rel: &C4RelLayout, conf: &crate::config::C4Config, straight: bool) -> String {
    let mut svg = String::new();
    let stroke = rel.line_color.as_deref().unwrap_or(&conf.boundary_stroke);
    if rel.waypoints.len() > 2 {
        // Connector detours around an intervening shape: draw the routed
        // orthogonal polyline rather than a straight/curved 2-point line.
        let mut d = format!("M{:.2},{:.2}", rel.waypoints[0].0, rel.waypoints[0].1);
        for pt in &rel.waypoints[1..] {
            d.push_str(&format!(" L{:.2},{:.2}", pt.0, pt.1));
        }
        let mut path = format!(
            "<path fill=\"none\" stroke-width=\"1\" stroke=\"{}\" d=\"{}\"",
            escape_xml(stroke),
            d
        );
        if rel.kind != crate::ir::C4RelKind::RelBack {
            path.push_str(" marker-end=\"url(#arrowhead)\"");
        }
        if matches!(
            rel.kind,
            crate::ir::C4RelKind::BiRel | crate::ir::C4RelKind::RelBack
        ) {
            path.push_str(" marker-start=\"url(#arrowend)\"");
        }
        path.push_str("/>");
        svg.push_str(&path);
    } else if straight {
        let mut attrs = String::new();
        if rel.kind != crate::ir::C4RelKind::RelBack {
            attrs.push_str(" marker-end=\"url(#arrowhead)\"");
        }
        if matches!(
            rel.kind,
            crate::ir::C4RelKind::BiRel | crate::ir::C4RelKind::RelBack
        ) {
            attrs.push_str(" marker-start=\"url(#arrowend)\"");
        }
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke-width=\"1\" stroke=\"{}\" style=\"fill: none;\"{attrs} />",
            rel.start.0,
            rel.start.1,
            rel.end.0,
            rel.end.1,
            escape_xml(stroke),
        ));
    } else {
        let control_x = rel.start.0 + (rel.end.0 - rel.start.0) / 4.0;
        let control_y = rel.start.1 + (rel.end.1 - rel.start.1) / 2.0;
        let mut path = format!(
            "<path fill=\"none\" stroke-width=\"1\" stroke=\"{}\" d=\"M{:.2},{:.2} Q{:.2},{:.2} {:.2},{:.2}\"",
            escape_xml(stroke),
            rel.start.0,
            rel.start.1,
            control_x,
            control_y,
            rel.end.0,
            rel.end.1
        );
        if rel.kind != crate::ir::C4RelKind::RelBack {
            path.push_str(" marker-end=\"url(#arrowhead)\"");
        }
        if matches!(
            rel.kind,
            crate::ir::C4RelKind::BiRel | crate::ir::C4RelKind::RelBack
        ) {
            path.push_str(" marker-start=\"url(#arrowend)\"");
        }
        path.push_str("/>");
        svg.push_str(&path);
    }

    let text_color = rel.text_color.as_deref().unwrap_or(&conf.boundary_stroke);
    let mid_x = rel.start.0.min(rel.end.0) + (rel.start.0 - rel.end.0).abs() / 2.0 + rel.offset_x;
    let mid_y = rel.start.1.min(rel.end.1) + (rel.start.1 - rel.end.1).abs() / 2.0 + rel.offset_y;
    svg.push_str(&c4_text_svg(
        mid_x,
        mid_y,
        &rel.label,
        &conf.message_font_family,
        conf.message_font_size,
        &conf.message_font_weight,
        text_color,
        false,
    ));
    if let Some(techn) = &rel.techn {
        svg.push_str(&c4_text_svg(
            mid_x,
            mid_y + conf.message_font_size + 5.0,
            techn,
            &conf.message_font_family,
            conf.message_font_size,
            &conf.message_font_weight,
            text_color,
            true,
        ));
    }
    svg
}

/// One `<text>` per line of `text`, centred on `x`. ASCII lines are one em
/// apart, centred on `y`. A label with a non-ASCII line is drawn as layout
/// reserved it: its first line at `y`, the next ones `text.height / lines`
/// (the ink-sized pitch) apart.
fn c4_text_svg(
    x: f32,
    y: f32,
    text: &C4TextLayout,
    font_family: &str,
    font_size: f32,
    font_weight: &str,
    fill: &str,
    italic: bool,
) -> String {
    let mut out = String::new();
    let lines = &text.lines;
    let line_count = lines.len() as f32;
    let ascii = lines.iter().all(|line| line.is_ascii());
    let content = if italic {
        text_content_svg_in_italic
    } else {
        text_content_svg
    };
    for (idx, line) in lines.iter().enumerate() {
        let dy = if ascii {
            idx as f32 * font_size - font_size * (line_count - 1.0) / 2.0
        } else {
            idx as f32 * text.height / line_count
        };
        out.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{y:.2}\" dominant-baseline=\"middle\" fill=\"{}\" style=\"text-anchor: middle; font-size: {}px; font-weight: {}; font-family: {}\"{}><tspan dy=\"{dy:.2}\" alignment-baseline=\"mathematical\">{}</tspan></text>",
            escape_xml(fill),
            font_size,
            escape_xml(font_weight),
            normalize_font_family(font_family),
            if italic { " font-style=\"italic\"" } else { "" },
            content(line, font_family, TextAt { x, anchor: "middle", font_size, weight: css_font_weight(font_weight) })
        ));
    }
    out
}

/// The `y` to give [`c4_text_svg`] so that the first line of `text` is drawn
/// at `y` and the others below it, the way layout reserves a shape's text.
/// `c4_text_svg` centres ASCII lines on its `y`, which lets a title of
/// several lines grow up over the line above it.
fn first_line_y(y: f32, text: &C4TextLayout, font_size: f32) -> f32 {
    if text.lines.iter().all(|line| line.is_ascii()) {
        y + font_size * (text.lines.len() as f32 - 1.0) / 2.0
    } else {
        y
    }
}

fn c4_shape_colors(conf: &crate::config::C4Config, kind: crate::ir::C4ShapeKind) -> (&str, &str) {
    match kind {
        crate::ir::C4ShapeKind::Person => (&conf.person_bg_color, &conf.person_border_color),
        crate::ir::C4ShapeKind::ExternalPerson => (
            &conf.external_person_bg_color,
            &conf.external_person_border_color,
        ),
        crate::ir::C4ShapeKind::System => (&conf.system_bg_color, &conf.system_border_color),
        crate::ir::C4ShapeKind::SystemDb => {
            (&conf.system_db_bg_color, &conf.system_db_border_color)
        }
        crate::ir::C4ShapeKind::SystemQueue => {
            (&conf.system_queue_bg_color, &conf.system_queue_border_color)
        }
        crate::ir::C4ShapeKind::ExternalSystem => (
            &conf.external_system_bg_color,
            &conf.external_system_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalSystemDb => (
            &conf.external_system_db_bg_color,
            &conf.external_system_db_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalSystemQueue => (
            &conf.external_system_queue_bg_color,
            &conf.external_system_queue_border_color,
        ),
        crate::ir::C4ShapeKind::Container => {
            (&conf.container_bg_color, &conf.container_border_color)
        }
        crate::ir::C4ShapeKind::ContainerDb => {
            (&conf.container_db_bg_color, &conf.container_db_border_color)
        }
        crate::ir::C4ShapeKind::ContainerQueue => (
            &conf.container_queue_bg_color,
            &conf.container_queue_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalContainer => (
            &conf.external_container_bg_color,
            &conf.external_container_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalContainerDb => (
            &conf.external_container_db_bg_color,
            &conf.external_container_db_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalContainerQueue => (
            &conf.external_container_queue_bg_color,
            &conf.external_container_queue_border_color,
        ),
        crate::ir::C4ShapeKind::Component => {
            (&conf.component_bg_color, &conf.component_border_color)
        }
        crate::ir::C4ShapeKind::ComponentDb => {
            (&conf.component_db_bg_color, &conf.component_db_border_color)
        }
        crate::ir::C4ShapeKind::ComponentQueue => (
            &conf.component_queue_bg_color,
            &conf.component_queue_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalComponent => (
            &conf.external_component_bg_color,
            &conf.external_component_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalComponentDb => (
            &conf.external_component_db_bg_color,
            &conf.external_component_db_border_color,
        ),
        crate::ir::C4ShapeKind::ExternalComponentQueue => (
            &conf.external_component_queue_bg_color,
            &conf.external_component_queue_border_color,
        ),
    }
}

#[cfg(test)]
mod tests {
    use crate::RenderOptions;
    use crate::text::extent::label_extent;
    use crate::text::scope::with_font_set;
    use crate::text::test_support::test_font_set;

    /// The `dy` of each line of the `<text>` elements whose content holds
    /// `needle`, in order.
    fn line_offsets(svg: &str, needles: &[&str]) -> Vec<f32> {
        needles
            .iter()
            .map(|needle| {
                let at = svg
                    .find(needle)
                    .unwrap_or_else(|| panic!("{needle} not drawn"));
                let start = svg[..at].rfind("<tspan dy=\"").unwrap() + "<tspan dy=\"".len();
                let end = start + svg[start..].find('"').unwrap();
                svg[start..end].parse().unwrap()
            })
            .collect()
    }

    #[test]
    fn khmer_lines_are_drawn_a_full_ink_height_apart() {
        let lines = ["ប្រព័ន្ធធនាគារ", "តាមអ៊ីនធឺណិត", "សម្រាប់អតិថិជន"];
        let source = format!("C4Context\n  System(bank, \"{}\")\n", lines.join("<br>"));
        let options = RenderOptions::default().with_fonts(test_font_set());
        let svg = crate::render_with_options(&source, options).unwrap();
        let conf = crate::LayoutConfig::default().c4;
        let size = conf.shape_font_size(crate::ir::C4ShapeKind::System) + 2.0;
        let family = conf.shape_font_family(crate::ir::C4ShapeKind::System);
        let (ink, _) = with_font_set(test_font_set(), || label_extent(&lines, size, family, 700));
        let ink = ink.unwrap();
        let offsets = line_offsets(&svg, &lines);
        for pair in offsets.windows(2) {
            assert!(
                pair[1] - pair[0] >= ink.height() + 1.0,
                "{offsets:?} for {ink:?}"
            );
        }
        // The first line stays where a one-line label is drawn.
        assert_eq!(offsets[0], 0.0, "{offsets:?}");
    }

    #[test]
    fn ascii_lines_keep_their_centred_one_em_pitch() {
        let source = "C4Context\n  System(bank, \"Internet<br>Banking<br>System\")\n";
        let svg = crate::render(source).unwrap();
        assert_eq!(
            line_offsets(&svg, &[">Internet<", ">Banking<", ">System<"]),
            [-16.0, 0.0, 16.0]
        );
    }

    /// Where the line holding `needle` is drawn: its `<text>`'s `y` plus
    /// its `dy`.
    fn line_y(svg: &str, needle: &str) -> f32 {
        let at = svg
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} not drawn"));
        let text = svg[..at].rfind("<text ").unwrap();
        let start = text + svg[text..].find(" y=\"").unwrap() + 4;
        let end = start + svg[start..].find('"').unwrap();
        let y: f32 = svg[start..end].parse().unwrap();
        y + line_offsets(svg, &[needle])[0]
    }

    #[test]
    fn a_shape_title_of_several_lines_starts_where_one_line_does() {
        // Audit row 10: the title was centred on the first line's place, so
        // a three-line title grew up over the `<<system>>` line.
        let one = crate::render("C4Context\n  System(bank, \"Internet\")\n").unwrap();
        let three = crate::render("C4Context\n  System(bank, \"Internet<br>Banking<br>System\")\n")
            .unwrap();
        assert_eq!(line_y(&three, ">Internet<"), line_y(&one, ">Internet<"));
        assert_eq!(
            line_y(&three, ">System<") - line_y(&three, ">Internet<"),
            32.0
        );
    }

    #[test]
    fn a_shape_description_of_several_lines_starts_where_one_line_does() {
        let one = crate::render("C4Context\n  System(bank, \"Bank\", \"Alpha\")\n").unwrap();
        let two =
            crate::render("C4Context\n  System(bank, \"Bank\", \"Alpha<br>Beta\")\n").unwrap();
        assert_eq!(line_y(&two, ">Alpha<"), line_y(&one, ">Alpha<"));
    }

    /// The run tspans of every `<text font-style="italic">`, as
    /// `(attributes, text)`.
    fn italic_runs(svg: &str) -> Vec<(String, String)> {
        let text =
            regex::Regex::new(r#"<text [^>]*font-style="italic"[^>]*>(.*?)</text>"#).unwrap();
        let run = regex::Regex::new(r#"<tspan x="[^"]*"([^>]*)>([^<]*)</tspan>"#).unwrap();
        text.captures_iter(svg)
            .flat_map(|t| {
                run.captures_iter(&t[1])
                    .map(|r| (r[1].to_string(), r[2].to_string()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn khmer_runs_in_italic_text_are_upright() {
        // A container's technology is the italic text of a shape.
        let source = "C4Container\n  Container(api, \"API\", \"ភាសា Rust\", \"សេវា\")\n";
        let options = RenderOptions::default().with_fonts(test_font_set());
        let svg = crate::render_with_options(source, options).unwrap();
        let runs = italic_runs(&svg);
        assert!(runs.iter().any(|(_, text)| !text.is_ascii()), "{runs:?}");
        for (attrs, text) in runs {
            let upright = attrs.contains(r#"font-style="normal""#);
            assert_eq!(upright, !text.is_ascii(), "{text:?}: {attrs}");
        }
    }

    #[test]
    fn ascii_italic_text_has_no_run_tspans() {
        let source = "C4Context\n  Person(customer, \"Customer\", \"A customer\")\n";
        let svg = crate::render(source).unwrap();
        assert!(!svg.contains(r#"font-style="normal""#));
        assert!(svg.contains(r#"font-style="italic""#));
    }
}
