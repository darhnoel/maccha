//! Swaps the stand-ins [`super::encode_escapes`] left in a parsed diagram back
//! for their characters, in every string it holds: labels, and the IDs and
//! names they were read alongside, so a reference still finds its target.
//!
//! Each type names all of its fields, so a field added to the parsed diagram
//! does not compile until it is listed here, as text or not.

use std::collections::{BTreeMap, HashMap};

use crate::ir::{
    BlockDiagram, BlockNode, C4Boundary, C4Data, C4Rel, C4Shape, Edge, EdgeStyleOverride,
    GanttTask, GitGraphBranch, GitGraphCommit, GitGraphData, Graph, MindmapData, MindmapNode, Node,
    NodeLink, NodeStyle, PieSlice, QuadrantData, QuadrantPoint, RadarCurve, RadarData, RadarEntry,
    SequenceActivation, SequenceBox, SequenceFrame, SequenceFrameSection, SequenceNote, StateNote,
    Subgraph, TimelineData, TimelineEvent, XYChartData, XYSeries,
};

pub(in crate::parser) trait RestoreText {
    fn restore_text(&mut self);
}

impl RestoreText for String {
    fn restore_text(&mut self) {
        super::restore(self);
    }
}

/// A count or an index holds no text.
impl RestoreText for usize {
    fn restore_text(&mut self) {}
}

impl<T: RestoreText> RestoreText for Option<T> {
    fn restore_text(&mut self) {
        if let Some(value) = self {
            value.restore_text();
        }
    }
}

impl<T: RestoreText> RestoreText for Vec<T> {
    fn restore_text(&mut self) {
        self.iter_mut().for_each(RestoreText::restore_text);
    }
}

impl<T: RestoreText, const N: usize> RestoreText for [T; N] {
    fn restore_text(&mut self) {
        self.iter_mut().for_each(RestoreText::restore_text);
    }
}

impl<V: RestoreText> RestoreText for BTreeMap<String, V> {
    fn restore_text(&mut self) {
        restore_keys_and_values(self);
    }
}

impl<V: RestoreText> RestoreText for HashMap<String, V> {
    fn restore_text(&mut self) {
        restore_keys_and_values(self);
    }
}

impl<V: RestoreText> RestoreText for HashMap<usize, V> {
    fn restore_text(&mut self) {
        self.values_mut().for_each(RestoreText::restore_text);
    }
}

/// Rebuilds a map keyed by text, since a key's text may change.
fn restore_keys_and_values<M, V>(map: &mut M)
where
    M: Default + IntoIterator<Item = (String, V)> + FromIterator<(String, V)>,
    V: RestoreText,
{
    *map = std::mem::take(map)
        .into_iter()
        .map(|(mut key, mut value)| {
            key.restore_text();
            value.restore_text();
            (key, value)
        })
        .collect();
}

impl RestoreText for Graph {
    fn restore_text(&mut self) {
        let Graph {
            kind: _,
            direction: _,
            nodes,
            node_order,
            edges,
            subgraphs,
            sequence_participants,
            sequence_frames,
            sequence_notes,
            sequence_activations,
            sequence_autonumber: _,
            sequence_boxes,
            state_notes,
            pie_slices,
            pie_title,
            pie_show_data: _,
            quadrant,
            gantt_tasks,
            gantt_title,
            gantt_sections,
            gantt_display_mode,
            journey_title,
            radar,
            gitgraph,
            class_defs,
            node_classes,
            node_styles,
            subgraph_styles,
            subgraph_classes,
            node_links,
            edge_styles,
            edge_style_default,
            c4,
            mindmap,
            xychart,
            timeline,
            block,
            arch_edge_ports: _,
        } = self;
        nodes.restore_text();
        node_order.restore_text();
        edges.restore_text();
        subgraphs.restore_text();
        sequence_participants.restore_text();
        sequence_frames.restore_text();
        sequence_notes.restore_text();
        sequence_activations.restore_text();
        sequence_boxes.restore_text();
        state_notes.restore_text();
        pie_slices.restore_text();
        pie_title.restore_text();
        quadrant.restore_text();
        gantt_tasks.restore_text();
        gantt_title.restore_text();
        gantt_sections.restore_text();
        gantt_display_mode.restore_text();
        journey_title.restore_text();
        radar.restore_text();
        gitgraph.restore_text();
        class_defs.restore_text();
        node_classes.restore_text();
        node_styles.restore_text();
        subgraph_styles.restore_text();
        subgraph_classes.restore_text();
        node_links.restore_text();
        edge_styles.restore_text();
        edge_style_default.restore_text();
        c4.restore_text();
        mindmap.restore_text();
        xychart.restore_text();
        timeline.restore_text();
        block.restore_text();
    }
}

impl RestoreText for Node {
    fn restore_text(&mut self) {
        let Node {
            id,
            label,
            shape: _,
            value: _,
            icon,
        } = self;
        id.restore_text();
        label.restore_text();
        icon.restore_text();
    }
}

impl RestoreText for NodeLink {
    fn restore_text(&mut self) {
        let NodeLink { url, title, target } = self;
        url.restore_text();
        title.restore_text();
        target.restore_text();
    }
}

impl RestoreText for Edge {
    fn restore_text(&mut self) {
        let Edge {
            id,
            from,
            to,
            label,
            start_label,
            end_label,
            directed: _,
            arrow_start: _,
            arrow_end: _,
            arrow_start_kind: _,
            arrow_end_kind: _,
            start_decoration: _,
            end_decoration: _,
            style: _,
        } = self;
        id.restore_text();
        from.restore_text();
        to.restore_text();
        label.restore_text();
        start_label.restore_text();
        end_label.restore_text();
    }
}

impl RestoreText for Subgraph {
    fn restore_text(&mut self) {
        let Subgraph {
            id,
            label,
            nodes,
            direction: _,
            icon,
        } = self;
        id.restore_text();
        label.restore_text();
        nodes.restore_text();
        icon.restore_text();
    }
}

impl RestoreText for NodeStyle {
    fn restore_text(&mut self) {
        let NodeStyle {
            fill,
            stroke,
            text_color,
            stroke_width: _,
            stroke_dasharray,
            line_color,
        } = self;
        fill.restore_text();
        stroke.restore_text();
        text_color.restore_text();
        stroke_dasharray.restore_text();
        line_color.restore_text();
    }
}

impl RestoreText for EdgeStyleOverride {
    fn restore_text(&mut self) {
        let EdgeStyleOverride {
            stroke,
            stroke_width: _,
            dasharray,
            label_color,
        } = self;
        stroke.restore_text();
        dasharray.restore_text();
        label_color.restore_text();
    }
}

impl RestoreText for SequenceFrame {
    fn restore_text(&mut self) {
        let SequenceFrame {
            kind: _,
            sections,
            start_idx: _,
            end_idx: _,
        } = self;
        sections.restore_text();
    }
}

impl RestoreText for SequenceFrameSection {
    fn restore_text(&mut self) {
        let SequenceFrameSection {
            label,
            start_idx: _,
            end_idx: _,
        } = self;
        label.restore_text();
    }
}

impl RestoreText for SequenceNote {
    fn restore_text(&mut self) {
        let SequenceNote {
            position: _,
            participants,
            label,
            index: _,
        } = self;
        participants.restore_text();
        label.restore_text();
    }
}

impl RestoreText for SequenceActivation {
    fn restore_text(&mut self) {
        let SequenceActivation {
            participant,
            index: _,
            kind: _,
        } = self;
        participant.restore_text();
    }
}

impl RestoreText for SequenceBox {
    fn restore_text(&mut self) {
        let SequenceBox {
            label,
            color,
            participants,
        } = self;
        label.restore_text();
        color.restore_text();
        participants.restore_text();
    }
}

impl RestoreText for StateNote {
    fn restore_text(&mut self) {
        let StateNote {
            position: _,
            target,
            label,
        } = self;
        target.restore_text();
        label.restore_text();
    }
}

impl RestoreText for PieSlice {
    fn restore_text(&mut self) {
        let PieSlice { label, value: _ } = self;
        label.restore_text();
    }
}

impl RestoreText for QuadrantData {
    fn restore_text(&mut self) {
        let QuadrantData {
            title,
            x_axis_left,
            x_axis_right,
            y_axis_bottom,
            y_axis_top,
            quadrant_labels,
            points,
        } = self;
        title.restore_text();
        x_axis_left.restore_text();
        x_axis_right.restore_text();
        y_axis_bottom.restore_text();
        y_axis_top.restore_text();
        quadrant_labels.restore_text();
        points.restore_text();
    }
}

impl RestoreText for QuadrantPoint {
    fn restore_text(&mut self) {
        let QuadrantPoint { label, x: _, y: _ } = self;
        label.restore_text();
    }
}

impl RestoreText for GanttTask {
    fn restore_text(&mut self) {
        let GanttTask {
            id,
            label,
            start,
            duration,
            after,
            section,
            status: _,
        } = self;
        id.restore_text();
        label.restore_text();
        start.restore_text();
        duration.restore_text();
        after.restore_text();
        section.restore_text();
    }
}

impl RestoreText for RadarData {
    fn restore_text(&mut self) {
        let RadarData {
            title,
            axes,
            curves,
            max: _,
            min: _,
            ticks: _,
            graticule: _,
        } = self;
        title.restore_text();
        axes.restore_text();
        curves.restore_text();
    }
}

impl RestoreText for RadarCurve {
    fn restore_text(&mut self) {
        let RadarCurve { name, entries } = self;
        name.restore_text();
        entries.restore_text();
    }
}

impl RestoreText for RadarEntry {
    fn restore_text(&mut self) {
        match self {
            RadarEntry::Positional(_) => {}
            RadarEntry::Named(axis, _) => axis.restore_text(),
        }
    }
}

impl RestoreText for GitGraphData {
    fn restore_text(&mut self) {
        let GitGraphData {
            main_branch,
            commits,
            branches,
        } = self;
        main_branch.restore_text();
        commits.restore_text();
        branches.restore_text();
    }
}

impl RestoreText for GitGraphCommit {
    fn restore_text(&mut self) {
        let GitGraphCommit {
            id,
            message,
            seq: _,
            commit_type: _,
            custom_type: _,
            tags,
            parents,
            branch,
            custom_id: _,
        } = self;
        id.restore_text();
        message.restore_text();
        tags.restore_text();
        parents.restore_text();
        branch.restore_text();
    }
}

impl RestoreText for GitGraphBranch {
    fn restore_text(&mut self) {
        let GitGraphBranch {
            name,
            order: _,
            insertion_index: _,
        } = self;
        name.restore_text();
    }
}

impl RestoreText for C4Data {
    fn restore_text(&mut self) {
        let C4Data {
            shapes,
            boundaries,
            rels,
            c4_type,
            c4_shape_in_row_override: _,
            c4_boundary_in_row_override: _,
        } = self;
        shapes.restore_text();
        boundaries.restore_text();
        rels.restore_text();
        c4_type.restore_text();
    }
}

impl RestoreText for C4Shape {
    fn restore_text(&mut self) {
        let C4Shape {
            id,
            label,
            type_label,
            techn,
            descr,
            sprite,
            tags,
            link,
            parent_boundary,
            kind: _,
            bg_color,
            border_color,
            font_color,
        } = self;
        id.restore_text();
        label.restore_text();
        type_label.restore_text();
        techn.restore_text();
        descr.restore_text();
        sprite.restore_text();
        tags.restore_text();
        link.restore_text();
        parent_boundary.restore_text();
        bg_color.restore_text();
        border_color.restore_text();
        font_color.restore_text();
    }
}

impl RestoreText for C4Boundary {
    fn restore_text(&mut self) {
        let C4Boundary {
            id,
            label,
            boundary_type,
            descr,
            sprite,
            tags,
            link,
            parent_boundary,
            bg_color,
            border_color,
            font_color,
        } = self;
        id.restore_text();
        label.restore_text();
        boundary_type.restore_text();
        descr.restore_text();
        sprite.restore_text();
        tags.restore_text();
        link.restore_text();
        parent_boundary.restore_text();
        bg_color.restore_text();
        border_color.restore_text();
        font_color.restore_text();
    }
}

impl RestoreText for C4Rel {
    fn restore_text(&mut self) {
        let C4Rel {
            kind: _,
            from,
            to,
            label,
            techn,
            descr,
            sprite,
            tags,
            link,
            offset_x: _,
            offset_y: _,
            line_color,
            text_color,
        } = self;
        from.restore_text();
        to.restore_text();
        label.restore_text();
        techn.restore_text();
        descr.restore_text();
        sprite.restore_text();
        tags.restore_text();
        link.restore_text();
        line_color.restore_text();
        text_color.restore_text();
    }
}

impl RestoreText for MindmapData {
    fn restore_text(&mut self) {
        let MindmapData { nodes, root_id } = self;
        nodes.restore_text();
        root_id.restore_text();
    }
}

impl RestoreText for MindmapNode {
    fn restore_text(&mut self) {
        let MindmapNode {
            id,
            label,
            level: _,
            section: _,
            node_type: _,
            icon,
            class,
            children,
        } = self;
        id.restore_text();
        label.restore_text();
        icon.restore_text();
        class.restore_text();
        children.restore_text();
    }
}

impl RestoreText for XYChartData {
    fn restore_text(&mut self) {
        let XYChartData {
            title,
            x_axis_label,
            x_axis_categories,
            y_axis_label,
            y_axis_min: _,
            y_axis_max: _,
            series,
        } = self;
        title.restore_text();
        x_axis_label.restore_text();
        x_axis_categories.restore_text();
        y_axis_label.restore_text();
        series.restore_text();
    }
}

impl RestoreText for XYSeries {
    fn restore_text(&mut self) {
        let XYSeries {
            kind: _,
            label,
            values: _,
        } = self;
        label.restore_text();
    }
}

impl RestoreText for TimelineData {
    fn restore_text(&mut self) {
        let TimelineData {
            title,
            events,
            sections,
            direction: _,
        } = self;
        title.restore_text();
        events.restore_text();
        sections.restore_text();
    }
}

impl RestoreText for TimelineEvent {
    fn restore_text(&mut self) {
        let TimelineEvent {
            time,
            events,
            section,
        } = self;
        time.restore_text();
        events.restore_text();
        section.restore_text();
    }
}

impl RestoreText for BlockDiagram {
    fn restore_text(&mut self) {
        let BlockDiagram { columns: _, nodes } = self;
        nodes.restore_text();
    }
}

impl RestoreText for BlockNode {
    fn restore_text(&mut self) {
        let BlockNode {
            id,
            span: _,
            is_space: _,
        } = self;
        id.restore_text();
    }
}
