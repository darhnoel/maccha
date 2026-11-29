use super::geom::{outside_area, overlap_area, polyline_rect_distance};
use super::{
    CLASS_OWN_EDGE_HARD_MAX_GAP, DEFAULT_OWN_EDGE_HARD_MAX_GAP,
    FLOWCHART_FOREIGN_EDGE_OVERLAP_WEIGHT, FLOWCHART_FOREIGN_EDGE_TOUCH_HARD_PENALTY,
    FLOWCHART_OWN_EDGE_HARD_MAX_GAP, FLOWCHART_OWN_EDGE_HARD_MAX_GAP_WEIGHT,
    FLOWCHART_OWN_EDGE_SOFT_MAX_GAP, FLOWCHART_OWN_EDGE_SOFT_MAX_GAP_WEIGHT, LabelPenaltyContext,
    OWN_EDGE_GAP_OVER_WEIGHT, OWN_EDGE_GAP_OVER_WEIGHT_CLASS, OWN_EDGE_GAP_OVER_WEIGHT_FLOWCHART,
    OWN_EDGE_GAP_TARGET, OWN_EDGE_GAP_TARGET_CLASS, OWN_EDGE_GAP_TARGET_FLOWCHART,
    OWN_EDGE_GAP_UNDER_WEIGHT, OWN_EDGE_GAP_UNDER_WEIGHT_CLASS,
    OWN_EDGE_GAP_UNDER_WEIGHT_FLOWCHART, OWN_EDGE_TOUCH_HARD_PENALTY,
    OWN_EDGE_TOUCH_HARD_PENALTY_CLASS, OWN_EDGE_TOUCH_HARD_PENALTY_FLOWCHART, Rect,
    STATE_OWN_EDGE_HARD_MAX_GAP, WEIGHT_EDGE_OVERLAP, WEIGHT_FLOWCHART_EDGE_OVERLAP,
    WEIGHT_FLOWCHART_LABEL_OVERLAP, WEIGHT_LABEL_OVERLAP, WEIGHT_NODE_OVERLAP,
    WEIGHT_NODE_OVERLAP_FLOWCHART, WEIGHT_OUTSIDE,
};
use crate::ir::DiagramKind;

pub(super) fn center_label_hard_max_gap(kind: DiagramKind) -> Option<f32> {
    match kind {
        DiagramKind::Flowchart => Some(FLOWCHART_OWN_EDGE_HARD_MAX_GAP),
        DiagramKind::State => Some(STATE_OWN_EDGE_HARD_MAX_GAP),
        DiagramKind::Class => Some(CLASS_OWN_EDGE_HARD_MAX_GAP),
        DiagramKind::Sequence | DiagramKind::ZenUML => None,
        _ => Some(DEFAULT_OWN_EDGE_HARD_MAX_GAP),
    }
}

pub(super) fn label_penalties(
    rect: Rect,
    anchor: (f32, f32),
    label_w: f32,
    label_h: f32,
    ctx: &LabelPenaltyContext<'_>,
) -> (f32, f32) {
    let kind = ctx.kind;
    let area = (label_w * label_h).max(1.0);
    let mut overlap = 0.0;
    let label_weight = if kind == DiagramKind::Flowchart {
        WEIGHT_FLOWCHART_LABEL_OVERLAP
    } else {
        WEIGHT_LABEL_OVERLAP
    };
    let edge_weight = if kind == DiagramKind::Flowchart {
        WEIGHT_FLOWCHART_EDGE_OVERLAP
    } else {
        WEIGHT_EDGE_OVERLAP
    };
    let mut foreign_edge_overlap = 0.0f32;
    let mut foreign_edge_touch = false;
    for i in ctx.occupied_grid.query(&rect) {
        let ov = overlap_area(&rect, &ctx.occupied[i]);
        if ov > 0.0 {
            let weight = if i < ctx.node_obstacle_count {
                if kind == DiagramKind::Flowchart {
                    WEIGHT_NODE_OVERLAP_FLOWCHART
                } else {
                    WEIGHT_NODE_OVERLAP
                }
            } else {
                label_weight
            };
            overlap += ov * weight;
        }
    }
    for i in ctx.edge_grid.query(&rect) {
        let (idx, ref obs) = ctx.edge_obstacles[i];
        if idx == ctx.edge_idx {
            continue;
        }
        let ov = overlap_area(&rect, obs);
        overlap += ov * edge_weight;
        if kind == DiagramKind::Flowchart && ov > 0.0 {
            foreign_edge_overlap += ov;
            foreign_edge_touch = true;
        }
    }
    if kind == DiagramKind::Flowchart {
        overlap += foreign_edge_overlap * FLOWCHART_FOREIGN_EDGE_OVERLAP_WEIGHT;
        if foreign_edge_touch {
            overlap += area * FLOWCHART_FOREIGN_EDGE_TOUCH_HARD_PENALTY;
        }
    }
    if let Some(bound) = ctx.bounds {
        overlap += outside_area(&rect, bound) * WEIGHT_OUTSIDE;
    }
    let own_edge_rect = if kind == DiagramKind::State {
        let pad_x = ((rect.2 - label_w).max(0.0)) * 0.5;
        let pad_y = ((rect.3 - label_h).max(0.0)) * 0.5;
        (rect.0 + pad_x, rect.1 + pad_y, label_w, label_h)
    } else {
        rect
    };
    let own_edge_dist = polyline_rect_distance(ctx.own_edge_points, &own_edge_rect);
    if own_edge_dist.is_finite() {
        let (target_gap, under_weight, over_weight, hard_penalty) =
            if kind == DiagramKind::Flowchart {
                (
                    OWN_EDGE_GAP_TARGET_FLOWCHART,
                    OWN_EDGE_GAP_UNDER_WEIGHT_FLOWCHART,
                    OWN_EDGE_GAP_OVER_WEIGHT_FLOWCHART,
                    OWN_EDGE_TOUCH_HARD_PENALTY_FLOWCHART,
                )
            } else if kind == DiagramKind::Class {
                (
                    OWN_EDGE_GAP_TARGET_CLASS,
                    OWN_EDGE_GAP_UNDER_WEIGHT_CLASS,
                    OWN_EDGE_GAP_OVER_WEIGHT_CLASS,
                    OWN_EDGE_TOUCH_HARD_PENALTY_CLASS,
                )
            } else {
                (
                    OWN_EDGE_GAP_TARGET,
                    OWN_EDGE_GAP_UNDER_WEIGHT,
                    OWN_EDGE_GAP_OVER_WEIGHT,
                    OWN_EDGE_TOUCH_HARD_PENALTY,
                )
            };
        if own_edge_dist < target_gap {
            let shortage = (target_gap - own_edge_dist) / target_gap.max(1e-3);
            overlap += area * (shortage * shortage * under_weight);
        }
        if own_edge_dist > target_gap {
            let excess = (own_edge_dist - target_gap) / target_gap.max(1e-3);
            overlap += area * (excess * excess * over_weight);
        }
        if kind == DiagramKind::Flowchart && own_edge_dist > FLOWCHART_OWN_EDGE_SOFT_MAX_GAP {
            let over = own_edge_dist - FLOWCHART_OWN_EDGE_SOFT_MAX_GAP;
            overlap += area * (over * over * FLOWCHART_OWN_EDGE_SOFT_MAX_GAP_WEIGHT);
        }
        if kind == DiagramKind::Flowchart && own_edge_dist > FLOWCHART_OWN_EDGE_HARD_MAX_GAP {
            let over = own_edge_dist - FLOWCHART_OWN_EDGE_HARD_MAX_GAP;
            overlap += area * (over * FLOWCHART_OWN_EDGE_HARD_MAX_GAP_WEIGHT);
        }
        if own_edge_dist <= 0.35 {
            overlap += area * hard_penalty;
        }
    }
    let dx = (rect.0 + rect.2 * 0.5) - anchor.0;
    let dy = (rect.1 + rect.3 * 0.5) - anchor.1;
    let dist = (dx * dx + dy * dy).sqrt();
    (overlap / area, dist / (label_w + label_h + 1.0))
}

pub(super) fn candidate_better(candidate: (f32, f32), best: (f32, f32)) -> bool {
    if candidate.0 + 1e-6 < best.0 {
        return true;
    }
    (candidate.0 - best.0).abs() <= 1e-6 && candidate.1 + 1e-6 < best.1
}
