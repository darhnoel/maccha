use crate::layout::NodeLayout;
use std::collections::{BTreeMap, HashMap};

use super::{MindmapNodeInfo, mindmap_subtree_height, place_mindmap_children};

mod tidy_tree {
    /// Port of the `non-layered-tidy-tree-layout` algorithm by A. J. van der Ploeg /
    /// J. van Roosmalen used by Mermaid JS for the `tidy-tree` mindmap layout.
    /// Indices into `Arena::nodes` are used in place of the original linked-list
    /// pointers so the structure can live in a single vector.
    pub struct TidyNode {
        pub w: f32,
        pub h: f32,
        pub y: f32,
        pub children: Vec<usize>,
        pub x: f32,
        prelim: f32,
        modf: f32,
        shift: f32,
        change: f32,
        tl: Option<usize>,
        tr: Option<usize>,
        el: Option<usize>,
        er: Option<usize>,
        msel: f32,
        mser: f32,
    }

    pub struct Arena {
        pub nodes: Vec<TidyNode>,
    }

    impl Arena {
        pub fn new() -> Self {
            Self { nodes: Vec::new() }
        }

        pub fn alloc(&mut self, w: f32, h: f32, y: f32, children: Vec<usize>) -> usize {
            let idx = self.nodes.len();
            self.nodes.push(TidyNode {
                w,
                h,
                y,
                children,
                x: 0.0,
                prelim: 0.0,
                modf: 0.0,
                shift: 0.0,
                change: 0.0,
                tl: None,
                tr: None,
                el: None,
                er: None,
                msel: 0.0,
                mser: 0.0,
            });
            idx
        }
    }

    fn bottom(arena: &Arena, t: usize) -> f32 {
        arena.nodes[t].y + arena.nodes[t].h
    }

    fn set_extremes(arena: &mut Arena, t: usize) {
        let cs = arena.nodes[t].children.len();
        if cs == 0 {
            arena.nodes[t].el = Some(t);
            arena.nodes[t].er = Some(t);
            arena.nodes[t].msel = 0.0;
            arena.nodes[t].mser = 0.0;
        } else {
            let first = arena.nodes[t].children[0];
            let last = arena.nodes[t].children[cs - 1];
            arena.nodes[t].el = arena.nodes[first].el;
            arena.nodes[t].msel = arena.nodes[first].msel;
            arena.nodes[t].er = arena.nodes[last].er;
            arena.nodes[t].mser = arena.nodes[last].mser;
        }
    }

    fn next_left_contour(arena: &Arena, t: usize) -> Option<usize> {
        if arena.nodes[t].children.is_empty() {
            arena.nodes[t].tl
        } else {
            Some(arena.nodes[t].children[0])
        }
    }

    fn next_right_contour(arena: &Arena, t: usize) -> Option<usize> {
        let cs = arena.nodes[t].children.len();
        if cs == 0 {
            arena.nodes[t].tr
        } else {
            Some(arena.nodes[t].children[cs - 1])
        }
    }

    fn distribute_extra(arena: &mut Arena, t: usize, i: usize, si: usize, distance: f32) {
        if si + 1 != i {
            let nr = (i - si) as f32;
            let mid = arena.nodes[t].children[si + 1];
            let target = arena.nodes[t].children[i];
            arena.nodes[mid].shift += distance / nr;
            arena.nodes[target].shift -= distance / nr;
            arena.nodes[target].change -= distance - distance / nr;
        }
    }

    fn move_subtree(arena: &mut Arena, t: usize, i: usize, si: usize, distance: f32) {
        let child = arena.nodes[t].children[i];
        arena.nodes[child].modf += distance;
        arena.nodes[child].msel += distance;
        arena.nodes[child].mser += distance;
        distribute_extra(arena, t, i, si, distance);
    }

    fn set_left_thread(arena: &mut Arena, t: usize, i: usize, cl: usize, modsumcl: f32) {
        let first = arena.nodes[t].children[0];
        #[expect(
            clippy::unwrap_used,
            reason = "`first` was walked by `first_walk`, whose closing `set_extremes` sets `el` to Some for a leaf and copies a walked child's `el` otherwise; `set_left_thread` only assigns another node's Some `el`"
        )]
        let li = arena.nodes[first].el.unwrap();
        arena.nodes[li].tl = Some(cl);
        let diff = (modsumcl - arena.nodes[cl].modf) - arena.nodes[first].msel;
        arena.nodes[li].modf += diff;
        arena.nodes[li].prelim -= diff;
        let target = arena.nodes[t].children[i];
        arena.nodes[first].el = arena.nodes[target].el;
        arena.nodes[first].msel = arena.nodes[target].msel;
    }

    fn set_right_thread(arena: &mut Arena, t: usize, i: usize, sr: usize, modsumsr: f32) {
        let cur = arena.nodes[t].children[i];
        let prev = arena.nodes[t].children[i - 1];
        #[expect(
            clippy::unwrap_used,
            reason = "`cur` was walked by `first_walk` before `separate` ran, so its `er` is Some (same induction as `el` in `set_left_thread`)"
        )]
        let ri = arena.nodes[cur].er.unwrap();
        arena.nodes[ri].tr = Some(sr);
        let diff = (modsumsr - arena.nodes[sr].modf) - arena.nodes[cur].mser;
        arena.nodes[ri].modf += diff;
        arena.nodes[ri].prelim -= diff;
        arena.nodes[cur].er = arena.nodes[prev].er;
        arena.nodes[cur].mser = arena.nodes[prev].mser;
    }

    fn separate(arena: &mut Arena, t: usize, i: usize, ih_stack: &mut Vec<(f32, usize)>) {
        let sr0 = arena.nodes[t].children[i - 1];
        let mut sr = Some(sr0);
        let mut mssr = arena.nodes[sr0].modf;
        let cl0 = arena.nodes[t].children[i];
        let mut cl = Some(cl0);
        let mut mscl = arena.nodes[cl0].modf;
        while let (Some(srv), Some(clv)) = (sr, cl) {
            #[expect(
                clippy::unwrap_used,
                reason = "`ih_stack` is never empty here: `first_walk` seeds it and pushes after each `separate`; its oldest entry holds the deepest bottom of the forest (`el`/`er` point at the deepest extreme because `set_left_thread`/`set_right_thread` re-point them to the deeper side, and `bottom` strictly increases from parent to child, which `build` guarantees by giving each child `y = depth_y + tt_h` with `tt_h = width + horizontal_gap`, so a child starts at its parent's bottom and ends below it), so the strict `bottom(srv) > low_y` pop below never removes it"
            )]
            let top_low_y = ih_stack.last().unwrap().0;
            if bottom(arena, srv) > top_low_y {
                ih_stack.pop();
            }
            let distance = mssr + arena.nodes[srv].prelim + arena.nodes[srv].w
                - (mscl + arena.nodes[clv].prelim);
            if distance > 0.0 {
                mscl += distance;
                #[expect(
                    clippy::unwrap_used,
                    reason = "the stack was non-empty at the top of this iteration and the only pop since cannot remove its oldest entry (see `top_low_y`)"
                )]
                let ih_index = ih_stack.last().unwrap().1;
                move_subtree(arena, t, i, ih_index, distance);
            }
            let sy = bottom(arena, srv);
            let cy = bottom(arena, clv);
            if sy <= cy {
                sr = next_right_contour(arena, srv);
                if let Some(s) = sr {
                    mssr += arena.nodes[s].modf;
                }
            }
            if sy >= cy {
                cl = next_left_contour(arena, clv);
                if let Some(c) = cl {
                    mscl += arena.nodes[c].modf;
                }
            }
        }
        match (sr, cl) {
            (None, Some(clv)) => set_left_thread(arena, t, i, clv, mscl),
            (Some(srv), None) => set_right_thread(arena, t, i, srv, mssr),
            _ => {}
        }
    }

    fn position_root(arena: &mut Arena, t: usize) {
        let cs = arena.nodes[t].children.len();
        let first = arena.nodes[t].children[0];
        let last = arena.nodes[t].children[cs - 1];
        let prelim = (arena.nodes[first].prelim
            + arena.nodes[first].modf
            + arena.nodes[last].modf
            + arena.nodes[last].prelim
            + arena.nodes[last].w)
            / 2.0
            - arena.nodes[t].w / 2.0;
        arena.nodes[t].prelim = prelim;
    }

    fn first_walk(arena: &mut Arena, t: usize) {
        let cs = arena.nodes[t].children.len();
        if cs == 0 {
            set_extremes(arena, t);
            return;
        }
        let first = arena.nodes[t].children[0];
        first_walk(arena, first);
        let mut ih_stack: Vec<(f32, usize)> = Vec::new();
        #[expect(
            clippy::unwrap_used,
            reason = "`first_walk(arena, first)` just ran, and its closing `set_extremes` leaves `el` Some"
        )]
        let first_el = arena.nodes[first].el.unwrap();
        let low_y = bottom(arena, first_el);
        ih_stack.push((low_y, 0));
        for i in 1..cs {
            let child = arena.nodes[t].children[i];
            first_walk(arena, child);
            #[expect(
                clippy::unwrap_used,
                reason = "`first_walk(arena, child)` just ran, and its closing `set_extremes` leaves `er` Some"
            )]
            let er = arena.nodes[child].er.unwrap();
            let min_y = bottom(arena, er);
            separate(arena, t, i, &mut ih_stack);
            // updateIYL: pop hidden then push (min_y, i)
            while let Some(&(low_y, _)) = ih_stack.last() {
                if min_y >= low_y {
                    ih_stack.pop();
                } else {
                    break;
                }
            }
            ih_stack.push((min_y, i));
        }
        position_root(arena, t);
        set_extremes(arena, t);
    }

    fn add_child_spacing(arena: &mut Arena, t: usize) {
        let cs = arena.nodes[t].children.len();
        let mut d = 0.0;
        let mut modsumdelta = 0.0;
        for i in 0..cs {
            let c = arena.nodes[t].children[i];
            d += arena.nodes[c].shift;
            modsumdelta += d + arena.nodes[c].change;
            arena.nodes[c].modf += modsumdelta;
        }
    }

    fn second_walk(arena: &mut Arena, t: usize, modsum: f32) {
        let modsum = modsum + arena.nodes[t].modf;
        arena.nodes[t].x = arena.nodes[t].prelim + modsum;
        add_child_spacing(arena, t);
        let cs = arena.nodes[t].children.len();
        for i in 0..cs {
            let c = arena.nodes[t].children[i];
            second_walk(arena, c, modsum);
        }
    }

    pub fn layout(arena: &mut Arena, root: usize) {
        first_walk(arena, root);
        second_walk(arena, root, 0.0);
    }
}

pub(super) fn place_radial_layout(
    root_id: &str,
    info_map: &HashMap<String, MindmapNodeInfo>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    horizontal_gap: f32,
    vertical_gap: f32,
) -> HashMap<String, MindmapSide> {
    let mut subtree_heights: HashMap<String, f32> = HashMap::new();
    mindmap_subtree_height(root_id, info_map, nodes, &mut subtree_heights, vertical_gap);
    let root_center = (0.0_f32, 0.0_f32);
    if let Some(root_node) = nodes.get_mut(root_id) {
        root_node.x = root_center.0 - root_node.width / 2.0;
        root_node.y = root_center.1 - root_node.height / 2.0;
    }
    let mut left_children: Vec<String> = Vec::new();
    let mut right_children: Vec<String> = Vec::new();
    if let Some(info) = info_map.get(root_id) {
        for child_id in &info.children {
            let section = info_map
                .get(child_id)
                .and_then(|child| child.section)
                .unwrap_or(0);
            if section.is_multiple_of(2) {
                right_children.push(child_id.clone());
            } else {
                left_children.push(child_id.clone());
            }
        }
    }
    let root_width = nodes.get(root_id).map(|n| n.width).unwrap_or(0.0);

    place_mindmap_children(
        &right_children,
        1.0,
        root_center,
        root_width,
        info_map,
        nodes,
        &subtree_heights,
        horizontal_gap,
        vertical_gap,
    );
    place_mindmap_children(
        &left_children,
        -1.0,
        root_center,
        root_width,
        info_map,
        nodes,
        &subtree_heights,
        horizontal_gap,
        vertical_gap,
    );
    HashMap::new()
}

/// Lay out a mindmap using the non-layered tidy-tree algorithm. When
/// `lr_only` is true, every branch grows to the right of the root (matching
#[derive(Copy, Clone, Debug)]
pub(super) enum MindmapSide {
    Left,
    Right,
}

/// Pixel offset between the visible boundary of a circular root and the
/// edge anchor. Pushed outward so the curveBasis spline visibly leaves the
/// circumference instead of touching it.
const CIRCLE_ANCHOR_GAP: f32 = 15.0;

/// Lay out a mindmap using the non-layered tidy-tree algorithm. When
/// `lr_only` is true, every branch grows to the right of the root (matching
/// the requested `lr-tree` algorithm). Otherwise children alternate between
/// the left and right halves like Mermaid JS's `tidy-tree` algorithm.
///
/// Returns a map from each non-root node id to the side of the root it
/// landed on, so the caller can route edges with the same `curveBasis` style
/// curves Mermaid JS uses for `tidy-tree` mindmaps.
pub(super) fn place_tidy_tree(
    root_id: &str,
    info_map: &HashMap<String, MindmapNodeInfo>,
    nodes: &mut BTreeMap<String, NodeLayout>,
    horizontal_gap: f32,
    vertical_gap: f32,
    lr_only: bool,
) -> HashMap<String, MindmapSide> {
    let mut side_map: HashMap<String, MindmapSide> = HashMap::new();
    let root_center = (0.0_f32, 0.0_f32);
    let root_width = nodes.get(root_id).map(|n| n.width).unwrap_or(0.0);

    if let Some(root_node) = nodes.get_mut(root_id) {
        root_node.x = root_center.0 - root_node.width / 2.0;
        root_node.y = root_center.1 - root_node.height / 2.0;
    }

    let Some(info) = info_map.get(root_id) else {
        return side_map;
    };

    let mut left_children: Vec<String> = Vec::new();
    let mut right_children: Vec<String> = Vec::new();
    if lr_only {
        right_children = info.children.clone();
    } else {
        for (idx, child_id) in info.children.iter().enumerate() {
            if idx.is_multiple_of(2) {
                left_children.push(child_id.clone());
            } else {
                right_children.push(child_id.clone());
            }
        }
    }

    let h_gap = horizontal_gap.max(1.0);
    let v_gap = vertical_gap.max(1.0);
    // Mermaid JS's `treeSpacing = rootNode.width / 2 + 30` adds an extra
    // 30px clearance between the root shape and its first-level children
    // beyond the regular depth gap, giving the curveBasis edges room to
    // sweep around the root.
    let root_extra_pad = 30.0_f32;

    if !right_children.is_empty() {
        let positions = layout_horizontal_subtrees(&right_children, info_map, nodes, h_gap, v_gap);
        let edge_x = root_center.0 + root_width / 2.0 + h_gap + root_extra_pad;
        for (id, dx, cy) in positions {
            if let Some(node) = nodes.get_mut(&id) {
                node.x = edge_x + dx;
                node.y = root_center.1 + cy - node.height / 2.0;
            }
            side_map.insert(id, MindmapSide::Right);
        }
    }

    if !left_children.is_empty() {
        let positions = layout_horizontal_subtrees(&left_children, info_map, nodes, h_gap, v_gap);
        let edge_x = root_center.0 - root_width / 2.0 - h_gap - root_extra_pad;
        for (id, dx, cy) in positions {
            if let Some(node) = nodes.get_mut(&id) {
                node.x = edge_x - dx - node.width;
                node.y = root_center.1 + cy - node.height / 2.0;
            }
            side_map.insert(id, MindmapSide::Left);
        }
    }

    side_map
}

/// Build the control polyline that Mermaid JS feeds to its `curveBasis`
/// line generator for tidy-tree edges.
///
/// We deliberately match the *older* (pre-#7572) Mermaid layout where
/// root-sourced edges only push the *target*'s middle point (`mid_b` at the
/// target's `y`). The start anchor is then the intersection of the line
/// `root_center → mid_b` with the root's bounding rectangle, which lets
/// each child's edge anchor on a different side / corner of the root box
/// instead of stacking on the horizontal midline. Non-root edges use the
/// usual four-point routing so the curve leaves the source horizontally.
pub(super) fn tidy_tree_edge_points(
    from_layout: &NodeLayout,
    to_layout: &NodeLayout,
    side_map: &HashMap<String, MindmapSide>,
    from_id: &str,
    to_id: &str,
) -> Vec<(f32, f32)> {
    let from_center = (
        from_layout.x + from_layout.width / 2.0,
        from_layout.y + from_layout.height / 2.0,
    );
    let to_center = (
        to_layout.x + to_layout.width / 2.0,
        to_layout.y + to_layout.height / 2.0,
    );
    let intersection_shift = 30.0_f32;

    let from_is_root = !side_map.contains_key(from_id);
    let to_is_root = !side_map.contains_key(to_id);
    let side = side_map
        .get(to_id)
        .copied()
        .or_else(|| side_map.get(from_id).copied())
        .unwrap_or(MindmapSide::Right);
    let direction = match side {
        MindmapSide::Right => 1.0,
        MindmapSide::Left => -1.0,
    };

    let mut points: Vec<(f32, f32)> = Vec::with_capacity(4);
    // Placeholder for start; clipped after the middle points are known.
    points.push(from_center);
    if !from_is_root {
        // mid_a — sits at the source's center y so the spline leaves the
        // source rectangle horizontally.
        points.push((
            from_center.0 + direction * (from_layout.width / 2.0 + intersection_shift),
            from_center.1,
        ));
    }
    if !to_is_root {
        // mid_b — sits at the target's center y so the spline arrives
        // horizontally at the target rectangle.
        points.push((
            to_center.0 - direction * (to_layout.width / 2.0 + intersection_shift),
            to_center.1,
        ));
    }
    points.push(to_center);

    // Recompute the start anchor toward the next control point and the end
    // anchor toward the previous control point, matching Mermaid JS's
    // post-loop second-pass intersection in `calculateEdgePositions`.
    let second = points[1];
    points[0] = clip_to_rect(from_layout, from_center, second);
    let last = points.len() - 1;
    let second_last = points[last - 1];
    points[last] = clip_to_rect(to_layout, to_center, second_last);
    points
}

/// Clip a line that exits `node` toward `outside` to the node's boundary.
///
/// For circular nodes (`Circle` / `DoubleCircle`) we use a true
/// circle-intersection so the anchor lands on the visible circumference at
/// the angle facing `outside`. This gives uniformly-spaced anchors around
/// the root for both tidy-tree and lr-tree, rather than the bbox corners
/// Mermaid JS happens to land on (its renderer attaches a generic
/// rectangle `intersect` to every shape, but that's a quirk we're free to
/// improve on without affecting the layout itself).
///
/// For every other shape we mirror Mermaid JS's `intersection()` from
/// `mermaid-layout-tidy-tree/src/layout.ts` verbatim — including its quirk
/// where the top/bottom branch returns a point that does *not* lie on the
/// straight inside→outside line. Reproducing that quirk is necessary for
/// the per-node rectangle anchors to line up with what Mermaid JS renders.
fn clip_to_rect(node: &NodeLayout, center: (f32, f32), outside: (f32, f32)) -> (f32, f32) {
    if node.width == 0.0 || node.height == 0.0 {
        return outside;
    }
    if matches!(
        node.shape,
        crate::ir::NodeShape::Circle | crate::ir::NodeShape::DoubleCircle
    ) {
        let dx = outside.0 - center.0;
        let dy = outside.1 - center.1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-3 {
            return center;
        }
        // Anchor a small distance *outside* the circle so the curveBasis
        // edge visibly leaves the circumference instead of touching it.
        let radius = (node.width.min(node.height)) / 2.0 + CIRCLE_ANCHOR_GAP;
        return (center.0 + dx / len * radius, center.1 + dy / len * radius);
    }
    let x = center.0;
    let y = center.1;
    let inside = center;
    let w = node.width / 2.0;
    let h = node.height / 2.0;
    let big_q = (outside.1 - inside.1).abs();
    let big_r = (outside.0 - inside.0).abs();

    // Branch on which side of the rect the line crosses first. The
    // condition `|Δy|·w > |Δx|·h` is equivalent to "the line is steeper than
    // the rect's diagonal" — i.e., it exits through the top or bottom edge.
    if (y - outside.1).abs() * w > (x - outside.0).abs() * h {
        // Top / bottom edge.
        let q = if inside.1 < outside.1 {
            outside.1 - h - y
        } else {
            y - h - outside.1
        };
        let r = if big_q == 0.0 {
            0.0
        } else {
            (big_r * q) / big_q
        };
        let mut res_x = if inside.0 < outside.0 {
            inside.0 + r
        } else {
            inside.0 - big_r + r
        };
        let mut res_y = if inside.1 < outside.1 {
            inside.1 + big_q - q
        } else {
            inside.1 - big_q + q
        };
        if r == 0.0 {
            res_x = outside.0;
            res_y = outside.1;
        }
        if big_r == 0.0 {
            res_x = outside.0;
        }
        if big_q == 0.0 {
            res_y = outside.1;
        }
        (res_x, res_y)
    } else {
        // Left / right edge.
        let r = if inside.0 < outside.0 {
            outside.0 - w - x
        } else {
            x - w - outside.0
        };
        let q = if big_r == 0.0 {
            0.0
        } else {
            (big_q * r) / big_r
        };
        let mut res_x = if inside.0 < outside.0 {
            inside.0 + big_r - r
        } else {
            inside.0 - big_r + r
        };
        let mut res_y = if inside.1 < outside.1 {
            inside.1 + q
        } else {
            inside.1 - q
        };
        if r == 0.0 {
            res_x = outside.0;
            res_y = outside.1;
        }
        if big_r == 0.0 {
            res_x = outside.0;
        }
        if big_q == 0.0 {
            res_y = outside.1;
        }
        (res_x, res_y)
    }
}

/// Run the tidy-tree algorithm over a forest rooted at the given children.
/// Returns triples of `(node id, depth offset from root edge, vertical center)`
/// in the original (un-rotated) frame so the caller can place the nodes either
/// side of the root.
fn layout_horizontal_subtrees(
    roots: &[String],
    info_map: &HashMap<String, MindmapNodeInfo>,
    nodes: &BTreeMap<String, NodeLayout>,
    horizontal_gap: f32,
    vertical_gap: f32,
) -> Vec<(String, f32, f32)> {
    let mut arena = tidy_tree::Arena::new();
    let mut id_lookup: Vec<String> = Vec::new();

    fn build(
        arena: &mut tidy_tree::Arena,
        id_lookup: &mut Vec<String>,
        node_id: &str,
        info_map: &HashMap<String, MindmapNodeInfo>,
        nodes: &BTreeMap<String, NodeLayout>,
        horizontal_gap: f32,
        vertical_gap: f32,
        depth_y: f32,
    ) -> usize {
        let (w, h) = nodes
            .get(node_id)
            .map(|n| (n.width, n.height))
            .unwrap_or((10.0, 10.0));
        // Tidy-tree expects vertical trees; transpose so the rendered tree
        // grows horizontally. Width/height are also padded by gap so the
        // algorithm leaves room for sibling spacing.
        let tt_w = h + vertical_gap;
        let tt_h = w + horizontal_gap;
        let children = info_map
            .get(node_id)
            .map(|i| i.children.clone())
            .unwrap_or_default();
        let mut child_indices = Vec::with_capacity(children.len());
        for child in &children {
            let idx = build(
                arena,
                id_lookup,
                child,
                info_map,
                nodes,
                horizontal_gap,
                vertical_gap,
                depth_y + tt_h,
            );
            child_indices.push(idx);
        }
        let idx = arena.alloc(tt_w, tt_h, depth_y, child_indices);
        debug_assert_eq!(idx, id_lookup.len());
        id_lookup.push(node_id.to_string());
        idx
    }

    let mut child_indices = Vec::with_capacity(roots.len());
    for root in roots {
        let idx = build(
            &mut arena,
            &mut id_lookup,
            root,
            info_map,
            nodes,
            horizontal_gap,
            vertical_gap,
            0.0,
        );
        child_indices.push(idx);
    }

    // Virtual super-root with negligible footprint so the tidy algorithm
    // arranges multiple top-level subtrees together.
    let virt = arena.alloc(0.0, 0.0, -1.0, child_indices);
    id_lookup.push(String::new());

    tidy_tree::layout(&mut arena, virt);

    // Translate & rotate: tidy.x is the position along the perpendicular to
    // the growth axis, tidy.y the depth. After 90° rotation the depth becomes
    // horizontal distance from the root edge and tidy.x becomes vertical center.
    //
    // Center the resulting tree using *only* the first-level subtree roots'
    // y span — matching Mermaid JS's `combineAndPositionTrees`, which picks
    // `treeCenterY` from the children of the virtual root rather than from
    // every descendant. This keeps each first-level child near the global
    // root's center y so the curved edges leaving the root stay short and
    // their gap to the root shape stays uniform.
    let mut first_level_min_y = f32::MAX;
    let mut first_level_max_y = f32::MIN;
    let mut raw: Vec<(String, f32, f32)> = Vec::new();
    for (idx, id) in id_lookup.iter().enumerate() {
        if id.is_empty() || idx == virt {
            continue;
        }
        let n = &arena.nodes[idx];
        let center_along = n.x + n.w / 2.0; // → vertical center after rotation
        let depth_offset = n.y; // → horizontal distance from root edge
        let original_height = (n.w - vertical_gap).max(0.0);
        if depth_offset < 1e-3 {
            // First-level subtree root in the rotated frame.
            first_level_min_y = first_level_min_y.min(center_along - original_height / 2.0);
            first_level_max_y = first_level_max_y.max(center_along + original_height / 2.0);
        }
        raw.push((id.clone(), depth_offset, center_along));
    }

    if raw.is_empty() {
        return Vec::new();
    }
    let mid = if first_level_min_y == f32::MAX {
        0.0
    } else {
        (first_level_min_y + first_level_max_y) / 2.0
    };
    raw.into_iter()
        .map(|(id, dx, cy)| (id, dx, cy - mid))
        .collect()
}
