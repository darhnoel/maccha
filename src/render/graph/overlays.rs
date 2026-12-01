use crate::config::LayoutConfig;
use crate::element_ids::ItemGroup;
use crate::layout::{DiagramData, Layout, SequenceData};
use crate::render::element::{ElementKind, ElementTag, ElementWriter, with_class};
use crate::render::text::{text_block_svg, text_block_svg_anchor, text_block_svg_with_font_size};
use crate::theme::Theme;

/// Sequence backdrop: boxes, frames, lifelines, activations and notes.
pub(super) fn draw_sequence_overlays(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    seq_data: Option<&SequenceData>,
) {
    let ids = &layout.elements.ids;
    if let Some(seq) = seq_data {
        for seq_box in &seq.boxes {
            let stroke = theme.primary_border_color.as_str();
            let fill = seq_box.color.as_deref().unwrap_or("none");
            let mut fill_attr = format!("fill=\"{}\"", fill);
            if seq_box.color.is_some() && fill != "none" {
                fill_attr.push_str(" fill-opacity=\"0.12\"");
            }
            svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" {fill_attr} stroke=\"{}\" stroke-width=\"1.2\"/>",
                seq_box.x, seq_box.y, seq_box.width, seq_box.height, stroke
            ));
            if let Some(label) = seq_box.label.as_ref() {
                let pad_x = theme.font_size * 0.8;
                let pad_y = theme.font_size * 0.9;
                let label_x = seq_box.x + pad_x;
                let label_y = seq_box.y + pad_y + label.height / 2.0;
                svg.push_str(&text_block_svg_anchor(
                    label_x,
                    label_y,
                    label,
                    theme,
                    config,
                    "start",
                    Some(theme.primary_text_color.as_str()),
                ));
            }
        }
    }

    for frame in seq_data.map(|s| s.frames.as_slice()).unwrap_or_default() {
        let stroke = theme.primary_border_color.as_str();
        tags.open(
            svg,
            &ElementTag::new(ElementKind::Cluster, ids.cluster(frame.source)),
        );
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.0\" stroke-dasharray=\"2 2\" class=\"loopLine\"/>",
            frame.x, frame.y, frame.width, frame.height, stroke
        ));
        for divider_y in &frame.dividers {
            svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"2.0\" stroke-dasharray=\"3 3\" class=\"loopLine\"/>",
                frame.x,
                divider_y,
                frame.x + frame.width,
                divider_y,
                stroke
            ));
        }
        let (box_x, box_y, box_w, box_h) = frame.label_box;
        let notch_x = box_x + box_w * 0.8;
        let notch_y = box_y + box_h;
        let mid_y = box_y + box_h * 0.65;
        svg.push_str(&format!(
            "<polygon points=\"{box_x:.2},{box_y:.2} {end_x:.2},{box_y:.2} {end_x:.2},{mid_y:.2} {notch_x:.2},{notch_y:.2} {box_x:.2},{notch_y:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.1\" class=\"labelBox\"/>",
            theme.primary_color,
            stroke,
            end_x = box_x + box_w,
            mid_y = mid_y,
            notch_x = notch_x,
            notch_y = notch_y
        ));
        let keyword = text_block_svg(
            frame.label.x,
            frame.label.y,
            &frame.label.text,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        );
        svg.push_str(&with_class(&keyword, &["text"], "labelText"));
        for label in &frame.section_labels {
            let title = text_block_svg(label.x, label.y, &label.text, theme, config, false, None);
            svg.push_str(&with_class(&title, &["text"], "loopText"));
        }
        ElementWriter::close(svg);
    }

    for lifeline in seq_data.map(|s| s.lifelines.as_slice()).unwrap_or_default() {
        tags.open(
            svg,
            &ElementTag::new(ElementKind::Node, ids.node(&lifeline.id)),
        );
        svg.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"0.5\" class=\"actor-line\"/>",
            lifeline.x,
            lifeline.y1,
            lifeline.x,
            lifeline.y2,
            theme.sequence_actor_line
        ));
        ElementWriter::close(svg);
    }

    for activation in seq_data
        .map(|s| s.activations.as_slice())
        .unwrap_or_default()
    {
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            activation.x,
            activation.y,
            activation.width,
            activation.height,
            theme.sequence_activation_fill,
            theme.sequence_activation_border
        ));
    }

    // Notes are laid out in source order: a note's message index never
    // decreases through the source, and the layout keeps ties in order.
    let notes = seq_data.map(|s| s.notes.as_slice()).unwrap_or_default();
    for (index, note) in notes.iter().enumerate() {
        tags.open(
            svg,
            &ElementTag::new(ElementKind::Label, ids.item(ItemGroup::SequenceNote, index)),
        );
        let fill = theme.sequence_note_fill.as_str();
        let stroke = theme.sequence_note_border.as_str();
        let fold = (theme.font_size * 0.8)
            .max(8.0)
            .min(note.width.min(note.height) * 0.3);
        let x = note.x;
        let y = note.y;
        let x2 = note.x + note.width;
        let y2 = note.y + note.height;
        let fold_x = x2 - fold;
        let fold_y = y + fold;
        svg.push_str(&format!(
            "<path d=\"M {x:.2} {y:.2} L {fold_x:.2} {y:.2} L {x2:.2} {fold_y:.2} L {x2:.2} {y2:.2} L {x:.2} {y2:.2} Z\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.1\" class=\"note\"/>"
        ));
        svg.push_str(&format!(
            "<polyline points=\"{fold_x:.2},{y:.2} {fold_x:.2},{fold_y:.2} {x2:.2},{fold_y:.2}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"1.0\"/>"
        ));
        let center_x = note.x + note.width / 2.0;
        let center_y = note.y + note.height / 2.0;
        let text = text_block_svg(
            center_x,
            center_y,
            &note.label,
            theme,
            config,
            false,
            Some(theme.primary_text_color.as_str()),
        );
        svg.push_str(&with_class(&text, &["text"], "noteText"));
        ElementWriter::close(svg);
    }
}

/// State-diagram notes.
pub(super) fn draw_state_notes(
    svg: &mut String,
    tags: &mut ElementWriter,
    layout: &Layout,
    theme: &Theme,
    config: &LayoutConfig,
    state_font_size: f32,
) {
    if let DiagramData::Graph { state_notes } = &layout.diagram {
        for (index, note) in state_notes.iter().enumerate() {
            let id = layout.elements.ids.item(ItemGroup::StateNote, index);
            tags.open(
                svg,
                &ElementTag {
                    class: Some("node statediagram-note"),
                    ..ElementTag::new(ElementKind::Label, id)
                },
            );
            let fill = theme.sequence_note_fill.as_str();
            let stroke = theme.sequence_note_border.as_str();
            let fold = (theme.font_size * 0.8)
                .max(8.0)
                .min(note.width.min(note.height) * 0.3);
            let x = note.x;
            let y = note.y;
            let x2 = note.x + note.width;
            let y2 = note.y + note.height;
            let fold_x = x2 - fold;
            let fold_y = y + fold;
            svg.push_str(&format!(
                "<path d=\"M {x:.2} {y:.2} L {fold_x:.2} {y:.2} L {x2:.2} {fold_y:.2} L {x2:.2} {y2:.2} L {x:.2} {y2:.2} Z\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.1\"/>"
            ));
            svg.push_str(&format!(
                "<polyline points=\"{fold_x:.2},{y:.2} {fold_x:.2},{fold_y:.2} {x2:.2},{fold_y:.2}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"1.0\"/>"
            ));
            let center_x = note.x + note.width / 2.0;
            let center_y = note.y + note.height / 2.0;
            svg.push_str(&text_block_svg_with_font_size(
                center_x,
                center_y,
                &note.label,
                theme,
                config,
                state_font_size,
                "middle",
                Some(theme.primary_text_color.as_str()),
                false,
            ));
            ElementWriter::close(svg);
        }
    }
}
