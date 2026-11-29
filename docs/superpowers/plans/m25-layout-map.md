# M2.5 layout map: split plan inputs and dense-routing hot spots

Read-only research against the working tree on branch `m2-text`, 2026-11-29. Line numbers are current. M2 is editing `src/layout/mod.rs`, `c4.rs` and `text.rs` right now, so re-derive those ranges from the post-M2 base before executing.
Item ranges come from a brace-matching scanner (`items.py`/`refs.py` in the scratchpad). Each range includes the item's doc comments and attributes. Cross-group usage was found by identifier matching, so expect a few false positives, e.g. the field `port_offset_candidates` vs the fn of the same name.

---

## 0. Global rules for an output-neutral layout split (derived from M1 + this code)

M1's house style (docs/superpowers/plans/2026-11-28-m1-restructure.md):
- After every task, `scripts/compare_renders.py --base <task base>` must report `0 differences`, and `tests/snapshots/` stays untouched.
- Function bodies move byte for byte. Only four kinds of edit are allowed: visibility, `use` lines, path prefixes, and `#[cfg(test)] mod tests` moving with its code.
- Any function over about 400 lines moves whole (M1 kept `load_config_with_theme` and `render_svg_with_dimensions` whole).
- Per-task verification:
  ```
  cargo clippy --workspace --all-targets --all-features -- -D warnings
  cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast -q
  python3 scripts/compare_renders.py --base <base>
  python3 scripts/check_file_sizes.py --update
  python3 scripts/check_file_sizes.py
  ```
- Record the test count per module before and after (counts are in each section below).
- `check_file_sizes.py --update` only lowers or drops budget entries and never adds one. A new file over 1,000 lines would need a hand-written entry, but none is needed here (see §3).

Rules specific to `src/layout`, which follow from the code:
1. **`X.rs` becomes `X/mod.rs`. The module path does not change.** Inside `X/mod.rs`, every `super::` keeps its meaning, so code that stays in mod.rs needs no path edits. Code moved into `X/child.rs` gains one level: `super::super::foo` becomes `super::super::super::foo`. Prefer rewriting these as absolute `crate::layout::…` paths, which counts as an allowed path-prefix edit. This affects every file under `flowchart/`, because they all use `super::super::` for `crate::layout`.
2. **Keep shared types and constants in `X/mod.rs`; move the leaf functions down into children.** Rust privacy is per module and covers descendants: a child can read its parent's private consts, private structs, their private fields and private methods. Leaving shared types in mod.rs therefore needs **no field or method widening**. Only functions defined in a child and called by the parent or a sibling become `pub(super)`.
3. **Visibility mapping.**
   - In a top-level `layout/X.rs`, an item marked `pub(super)` reaches all of `crate::layout`. After the move it must be declared `pub(in crate::layout)` in the child, and `X/mod.rs` re-exports it with a **named** `pub(super) use child::{…}`. (`pub(super)` in the child would only reach `X`.)
   - Items under `layout/flowchart/X.rs` are already `pub(in crate::layout)`. They keep that visibility and are re-exported with `pub(in crate::layout) use child::{…}`.
4. **Re-export exactly the names used outside `X`.** A restricted re-export (`pub(super) use` / `pub(in …) use`) that nothing outside uses triggers `unused_imports`, which `-D warnings` turns into a CI failure. Items used only by tests are imported from the child path inside the test module (`use super::child::{…}`), or put behind `#[cfg(test)] use …`.
5. **Glob hazard.** `layout/mod.rs` glob-imports `architecture, block, c4, error, gantt, gitgraph, journey, kanban, mindmap, pie, quadrant, radar, routing, sankey, sequence, subgraphs, text, timeline, treemap, types, xychart`. `sequence.rs`, `mindmap.rs`, `gitgraph.rs` and `c4.rs` start with `use super::*;`, and `edge_pipeline.rs` does `use super::super::routing::*;`. Local definitions shadow glob names. When a helper moves into a child, its callers must import it **by name**. Otherwise the call can silently bind to a different glob-visible function with the same signature:
   - **Concrete case:** `sequence.rs:1350 segments_intersect` (its own `EPS` handling, ends with a `!=` test) and `geometry::segments_intersect`. The geometry version is re-exported by `routing.rs:8-12` and glob-visible to sequence through `use super::*`. Both have the signature `(f32,f32)×4 -> bool`, so a wrong binding compiles and quietly changes output.
   - `label_placement.rs` has private copies of `segments_intersect`, `segment_intersects_rect`, `point_segment_distance`, `point_rect_distance`, `orientation` and `point_on_segment`. It imports `super::{…}` by name and never globs. Keep it that way, and never add `use crate::layout::*` there.
   - In `layout/mod.rs`, import the new submodules by name, not by glob. The 26 moved function names were checked and none collides with another glob, but named imports are future-proof.
6. **Attributes move with their items.** Examples: `#[allow(clippy::too_many_arguments)]`, `#[cfg(debug_assertions)] use super::stage_validation;` (edge_pipeline.rs:21-22), `#[derive]`, and doc comments. The scanner ranges already include the attributes.
7. **`include_str!` depth.** `layout/mod.rs` tests contain 13 `include_str!("../../tests/fixtures/layout_regressions/…")` calls (mod.rs:2076-2588). Moving them into `src/layout/tests/*.rs` needs `../../../tests/…`, a path-prefix edit. Moving them into `src/layout/tests.rs` (same directory) needs no change.
8. A nested inline module (`mindmap.rs:3-249 mod tidy_tree { … }`) can move whole into another file as an inline `mod` with no dedent. It has no `super::` or `use` lines.
9. The `scripts/file_size_budget.json` edit (one line removed per task) is the only file every task touches. Merge the tasks serially.

---

## 1. Per-file maps and proposed splits

Sizes are in lines. "≈" estimates include about 10-30 lines of new `mod`/`use`/re-export headers.

### 1.1 `src/layout/label_placement.rs`: 4,530 lines (budget 4,530)

- **Tests:** `#[cfg(test)] mod tests` at **4104-4530** (427 lines, 21 `#[test]`). Non-test code is 4,103 lines.
- **Functions over 400 lines (stay whole):** `resolve_center_labels` 255-758 (**504**), `deoverlap_flowchart_center_labels` 893-1336 (**444**).
- **External API (paths must not change):**
  - `pub fn resolve_all_label_positions` (159-213), called from `layout/mod.rs:224`.
  - `pub(crate) fn edge_label_padding` (138), called from `layout/mod.rs:335`, `render/requirement.rs:7`, `render/graph.rs:28`, `flowchart/route_labels.rs:89`, `flowchart/edge_pipeline.rs:2735` and `flowchart/manual_layout.rs:108`.
  - `pub(crate) fn endpoint_label_padding` (150) and `pub(crate) fn edge_endpoint_label_position` (3964), both used by `render/graph.rs:28`.
  - The module is declared `pub(crate) mod label_placement;` (mod.rs:12).
  - `resolve_all_label_positions` calls `super::sequence::resolve_sequence_label_positions` (line 170). That call stays in label_placement/mod.rs, so the path is unchanged.

| Responsibility | Items (ranges) | ≈ lines |
|---|---|---|
| A. Shared consts/types | consts 11-17; `type Rect` 19, `type EdgeObstacle` 20; structs `CenterLabelOverlapScore`+impl 22-37, `FlowchartCenterLabelEntry` 39-50, `FlowchartCenterCandidate` 52-66, `FlowchartBeamState` 68-74; `ObstacleGrid`+impl 3718-3775; penalty consts 3779-3806; `LabelPenaltyContext` 3818-3828; `EndpointLabelAvoidContext` 3830-3839 | 190 |
| B. Entry + small padding helpers | `edge_distance_weight` 76, `center_label_node_obstacle_pad` 100, `edge_target_distance` 117, `flowchart_own_gap_allowed` 126, `sweep_bias` 130, `edge_label_padding` 138, `endpoint_label_padding` 150, `resolve_all_label_positions` 159-213, `move_flowchart_labels_off_own_edges` 215-253 | 180 |
| C. Center-label solver | `resolve_center_labels` 255-758, `center_label_overlap_score` 760, `label_core_rect` 797, `path_intersects_rect` 806, `nudge_flowchart_labels_clear_of_own_paths` 812-891 | 638 |
| D. Flowchart center de-overlap | `deoverlap_flowchart_center_labels` 893-1336; `flowchart_path_span` 2543, `flowchart_entry_label_overlap_score` 2560, `flowchart_pair_separation_candidates` 2593, `flowchart_center_label_candidates` 2637-2743 | 647 |
| E. Gap tightening / attachment caps | `center_label_gap_limits` 1338 … `enforce_center_label_attachment_caps` 1757-1924 (6 fns) | 588 |
| F. Component assignment (beam search) | `apply_flowchart_component_assignment` 1926, `solve_flowchart_component_assignment` 1984-2177, `build_flowchart_candidate_set` 2179-2309, `flowchart_entry_components` 2311-2368 | 444 |
| G. Pose + refine cost | `edge_relative_pose` 2370 … `push_center_unique` 2534 (8 fns, 2370-2541); `flowchart_center_label_refine_cost` 2745-2924 | 354 |
| H. Endpoint labels | `resolve_endpoint_labels` 2926-3089; `edge_endpoint_label_position` 3964, `edge_endpoint_label_position_with_avoid` 3995-4102 | 305 |
| I. Pure geometry + obstacle builders | 3095-3259 (`edge_path_length` … `polyline_rect_distance`, 13 fns); `subgraph_label_rect` 3261, `build_label_obstacles` 3283, `build_node_text_obstacles` 3316, `build_edge_obstacles` 3337; `overlap_area` … `clamp_label_center_to_bounds` 3612-3716 | 365 |
| J. Anchors | `edge_label_anchor` 3352 … `edge_label_bundle_fractions` 3579-3610 (7 fns) | 260 |
| K. Penalties | `center_label_hard_max_gap` 3808, `label_penalties` 3841-3955, `candidate_better` 3957 | 135 |

**Proposed files (`src/layout/label_placement/`):**

| File | Contents | ≈ lines incl. tests |
|---|---|---|
| `mod.rs` | A + B, `mod` decls, `pub(crate) use endpoint::edge_endpoint_label_position;` | 400 |
| `center.rs` | C | 655 |
| `center_deoverlap.rs` | D | 665 |
| `center_tighten.rs` | E | 600 |
| `center_assignment.rs` | F | 460 |
| `center_pose.rs` | G + test `flowchart_refine_cost_penalizes_along_edge_drift` (4485-4530) | 415 |
| `endpoint.rs` | H + test `class_endpoint_label_anchor_stays_near_endpoint` (4392-4442) | 375 |
| `geometry.rs` | I + tests overlap/outside/polyline/clamp/grid (4132-4193, 4284-4324) | 485 |
| `anchors.rs` | J + tests 4325-4391, 4443-4484 | 385 |
| `penalties.rs` | K + helper `test_label_penalty_context` (4108-4131) + 3 `label_penalties_*` tests (4194-4283) | 255 |

Alternative: one `label_placement/tests.rs` (≈435) that uses `use super::*;` plus named child imports.

**Visibility changes.** Everything stays inside `label_placement`, so the most any item needs is `pub(super)`. No struct fields widen, because every struct stays in mod.rs.
- **Private → `pub(super)` (functions):**
  - C: `resolve_center_labels`.
  - D: `deoverlap_flowchart_center_labels`.
  - E: `tighten_center_label_gaps`, `enforce_center_label_attachment_caps`.
  - F: `apply_flowchart_component_assignment`.
  - G: `edge_relative_pose`, `flowchart_center_distance_limits`, `flowchart_pose_center_target`, `flowchart_pose_center_hard_max`, `flowchart_center_label_rect`, `flowchart_center_label_obstacle_rect`, `push_center_unique`, `flowchart_center_label_refine_cost`.
  - H: `resolve_endpoint_labels`, and `edge_endpoint_label_position_with_avoid` (tests only).
  - I: `edge_path_length`, `polyline_path_length`, `point_polyline_distance`, `segment_intersects_rect`, `polyline_rect_distance`, `build_label_obstacles`, `build_node_text_obstacles`, `build_edge_obstacles`, `overlap_area`, `overlap_stats`, `rect_gap`, `inflate_rect`, `outside_area`, `clamp_label_center_to_bounds`.
  - J: all 7 anchor functions.
  - K: `center_label_hard_max_gap`, `label_penalties`, `candidate_better`.
- **No widening needed:** items in B (mod.rs) are used by children, and parent-private items are visible to them.
- **`pub(crate)` stays:** `edge_endpoint_label_position` keeps `pub(crate)` in `endpoint.rs` and is re-exported `pub(crate) use` from mod.rs, so `crate::layout::label_placement::edge_endpoint_label_position` still resolves.

**Coupling hazards.**
- The flowchart center-label path (C-G) is one tightly coupled cluster. `resolve_center_labels` calls D, E and the anchor/geometry/penalty helpers; F, G and D call each other. This is fine with `pub(super)`, but it is the largest import fan-in of the split. Plan explicit `use super::{center_pose::…, geometry::…}` lists per file.
- No statics, macros, interior mutability or impl blocks split across files.
- Do not let a child call `crate::layout::geometry::segments_intersect` by accident: it has different tolerances (rule 5).

**Order dependency:** independent of every other split (no glob consumers).

---

### 1.2 `src/layout/flowchart/edge_pipeline.rs`: 3,511 lines (budget 3,511)

- **Tests:** **3153-3511** (359 lines, 9 tests). Shared test helpers `edge()` 3159 and `node()` 3177.
- **Function over 400 lines:** `build_routed_edges` 2262-3151 (**890**). It moves whole into its own file.
- **External API:** `pub(in crate::layout) struct RoutedEdgeBuildContext` (2248-2260) and `fn build_routed_edges`, both used from `layout/mod.rs:786-787` as `flowchart::edge_pipeline::{build_routed_edges, RoutedEdgeBuildContext}`.
- **Imports:** `use super::super::routing::*` (glob), `super::super::label_placement`, `super::super::geometry::{…}`, `super::super::{EDGE_OCCUPANCY_CELL_RATIO, …, anchor_layout_for_edge_towards}`, and `super::{path_cleanup, plan, post_route, roles, route_labels, stage_validation}`.

| Responsibility | Items (ranges) | ≈ lines |
|---|---|---|
| A. Shared types/consts | `enum PortTrack` 24, `struct NodeBounds` 111, consts 119-122, `EndpointRepairScore` 366, `BRANCHING_FAN_READABILITY_BONUS` 691, `RoutedSideSearchProfile` 710, contexts `RoutedSideChoiceContext` 720, `PortRouteCandidateContext` 735, `PortRefinementContext` 747, `EndpointRerouteRepairContext` 763, `FlowchartRoutingTier` 775, `FlowchartRoutingPerformanceProfile` 783, `PortRouteScore` 1153, `GlobalRouteScore` 1706, `RoutedEdgeBuildContext` 2248 | 175 |
| B. Port tracks + endpoint port enforcement | 30-109 (6 fns), `visible_node_bounds` 261, `enforce_flowchart_endpoint_ports` 282-348 | 170 |
| C. Reserved channels | `push_reserved_channel` 124, `build_flowchart_reserved_channels` 146-259 | 136 |
| D. Endpoint-reentry rerouting | `collect_other_flowchart_segments` 350, `endpoint_repair_score` 376, `score_is_better` 405, `endpoint_score_repairs_baseline` 424, `repair_flowchart_endpoint_reentries_by_rerouting` 433-565 | 210 |
| E. Side choice | 567-687 (`choose_outer_back_edge_sides` … `branching_fan_side_candidates`), `is_branching_fan_candidate` 693, 894-1151 (`push_*_side_candidate_limited`, `collect_routed_side_candidates`, `allow_low_degree_balancing_for_edge`, `routed_side_candidate_score`, `choose_routed_flowchart_sides`) | 400 |
| F. Performance profile | `flowchart_routing_performance_profile` 793-892 | 100 |
| G. Port refinement | `port_route_score_is_better` 1167, `effective_edge_endpoint_layouts` 1201, 1228-1481 (port offset/collision/score helpers), `refine_flowchart_ports_with_route_candidates` 1483-1704 | 525 |
| H. Global optimisation + congestion | `global_route_score_is_better` 1718 … `negotiate_flowchart_route_congestion` 2055-2246 | 530 |
| I. Orchestrator | `build_routed_edges` 2262-3151 | 890 |

**Proposed files (`src/layout/flowchart/edge_pipeline/`):**

| File | Contents | ≈ lines incl. tests |
|---|---|---|
| `mod.rs` | A, `mod` decls, `pub(in crate::layout) use build::build_routed_edges;` (keep `RoutedEdgeBuildContext` in mod.rs) | 210 |
| `ports.rs` | B + tests 3199-3228, 3351-3430 | 290 |
| `channels.rs` | C + test 3431-3477 | 195 |
| `endpoint_repair.rs` | D | 225 |
| `side_choice.rs` | E + test 3229-3304 | 490 |
| `profile.rs` | F + tests 3305-3350 | 160 |
| `port_refine.rs` | G | 540 |
| `global.rs` | H + test 3478-3511 | 580 |
| `build.rs` | I only | **≈ 930** (over the 800 headroom but under 1,000; forced by the 890-line fn) |
| `test_support.rs` (`#[cfg(test)]`) | `edge()`, `node()` helpers (3159-3198) as `pub(super)` | 45 |

Alternative: a single `edge_pipeline/tests.rs` (≈370) with named imports, which avoids `test_support.rs`.

**Visibility changes (private → `pub(super)`):**
- B: `port_track_for_assignment`, `port_track_node_len`, `port_track_node_start`, `visible_node_bounds`, `enforce_flowchart_endpoint_ports`, and `use_axis_wide_port_track` (tests).
- C: `build_flowchart_reserved_channels`.
- D: `collect_other_flowchart_segments`, `repair_flowchart_endpoint_reentries_by_rerouting`.
- E: `choose_outer_back_edge_sides`, `node_center`, `branching_fan_side_candidates`, `is_branching_fan_candidate`, `collect_routed_side_candidates`, `allow_low_degree_balancing_for_edge`, `choose_routed_flowchart_sides`.
- F: `flowchart_routing_performance_profile`.
- G: `effective_edge_endpoint_layouts`, `refine_flowchart_ports_with_route_candidates`, and `port_offset_candidates` (tests).
- H: `optimize_flowchart_routes_globally`, `negotiate_flowchart_route_congestion`, and `congestion_improves_enough` (tests).
- No struct field widens: all structs stay in mod.rs.

**Path edits.**
- In children, `super::super::X` becomes `crate::layout::X`.
- `super::path_cleanup` becomes `crate::layout::flowchart::path_cleanup`. The same applies to `plan`, `post_route`, `roles`, `route_labels`, and to `stage_validation` (keep its `#[cfg(debug_assertions)]`).
- Each child that needs routing names keeps `use crate::layout::routing::*;`. That glob was checked and collides with no edge_pipeline name.

**Coupling hazards.**
- `build_routed_edges` touches nearly every helper (B, C, D, E, F, G, H) and `path_cleanup::*` (13 calls), so `build.rs` carries the long import list.
- `#[allow(clippy::too_many_arguments)]` sits on H's functions.

**Order dependency:**
- Do this after `routing.rs` and `path_cleanup.rs`, so the child imports are written against their final re-export sets.
- The only consumer is `layout/mod.rs` (one path), which the re-export keeps working.

---

### 1.3 `src/layout/mod.rs`: 3,096 lines (budget 3,096; **M2 in flight, rebase first**)

- **Tests:** **1600-3096** (1,497 lines, 42 tests). Non-test code is 1,599 lines.
- **No function over 400 lines.** The largest is `compute_flowchart_layout` 435-803 (369).
- **Public API:** `LayoutStageMetrics`, `compute_layout` and `compute_layout_with_metrics` (re-exported at `lib.rs:117-122`); `pub use invariants::{…}`, `pub use types::*` and `pub use flowchart::layered_engine::{…}` (27-58).

| Responsibility | Items (ranges) | ≈ lines |
|---|---|---|
| A. Module tree, globs, consts, entry | `mod` decls 1-26, uses 27-67, consts 69-145, `LayoutStageMetrics`+impl 147-163, `compute_layout` 165, `compute_layout_with_metrics` 169-241, `normalize_graph_for_layout` 243, `include_rect_bounds` 276, `translate_graph_layout` 292, `finalize_graph_label_bounds` 330-433 | 433 |
| B. Flowchart-family pipeline | `compute_flowchart_layout` 435-803, `assign_positions` 838-889, `separate_state_pseudostate_markers` 1277-1338, `push_non_members_out_of_subgraphs` 1340-1427, `requirement_edge_label_text` 1584-1598 | 586 |
| C. Geometry transforms / bounds | `bounds_without_padding` 891, `bounds_with_edges` 898, `apply_preferred_aspect_ratio_layout` 929, `reanchor_edge_endpoints` 997, `scale_graph_geometry` 1044, `graph_layout_dimensions` 1081, `apply_direction_mirror` 1095, `normalize_layout` 1148-1208 | 318 |
| D. Node/edge style + sizing | `resolve_edge_style` 805, `sanitize_stroke_width` 816, `merge_edge_style` 820, `resolve_node_style` 1210, `build_node_layout` 1228, `build_graph_node_layouts` 1255, `merge_node_style` 1429, `shape_padding_factors` 1450, `has_divider_line` 1460, `shape_size` 1464-1582 | 252 |

**Proposed files:**

| File | Contents | ≈ lines |
|---|---|---|
| `layout/mod.rs` | A + `mod graph_layout; mod nodes; mod transform;`, named imports `use graph_layout::{assign_positions, compute_flowchart_layout}; use nodes::{…}; use transform::{…};`, `#[cfg(test)] mod tests;` | 450 |
| `layout/graph_layout.rs` (starts `use super::*;` like sequence.rs, so no body edits) | B | 600 |
| `layout/transform.rs` (`use super::*;`) | C | 330 |
| `layout/nodes.rs` (`use super::*;`) | D | 265 |
| `layout/tests/mod.rs` | the 4 test `use` lines (1602-1605), helpers `point_inside_node_strict` 1607, `segment_hits_node_interior` 1623, `endpoint_reenters_node` 1631, `labeled_layout_edge` 1655, `has_axis_oscillation` 2214, `make_node` 2656, `make_edge` 2677 (helpers stay private, since children see them), plus `mod basics; mod fixtures; mod routing;` | 140 |
| `layout/tests/basics.rs` | 1647-1654, 1684-1934, 2476-2586 (normalize/mirror/places/subgraphs/assign_positions/edge_style) | 375 |
| `layout/tests/fixtures.rs` | 1935-2213, 2239-2475, 2587-2655, 2696-2761 (cycle/opaque/dense/ER fixtures; **13 `include_str!` paths become `../../../tests/…`**) | 660 |
| `layout/tests/routing.rs` | 2762-3096 (path_bend/anchor/rank_edges/routing/grid tests) | 340 |

**Visibility (private → `pub(super)`, i.e. crate::layout):**
- `compute_flowchart_layout` (kanban.rs uses it through the glob), `assign_positions` (subgraphs.rs via glob, plus tests), `apply_preferred_aspect_ratio_layout` (mod.rs).
- `resolve_node_style` (sequence, treemap, mindmap, sankey, architecture via glob), `build_node_layout` (architecture), `build_graph_node_layouts` (block, kanban), `merge_node_style` (subgraphs.rs:13-18 named import), `shape_size` (graph_layout + nodes).
- Already `pub(in crate::layout)`, unchanged: `resolve_edge_style`, `bounds_with_edges`, `apply_direction_mirror`, `normalize_layout`.
- Stay private inside their new file: `sanitize_stroke_width`, `merge_edge_style`, `bounds_without_padding`, `reanchor_edge_endpoints`, `scale_graph_geometry`, `graph_layout_dimensions`, `separate_state_pseudostate_markers`, `push_non_members_out_of_subgraphs`, `shape_padding_factors`, `has_divider_line`, `requirement_edge_label_text`.

**Hazards.**
- `compute_flowchart_layout` calls `flowchart::manual_layout::assign_positions_manual` (622-690), `flowchart::subgraph_spacing::*` (741-764) and `flowchart::edge_pipeline::build_routed_edges` (786) by relative path. These resolve from `graph_layout.rs` because `use super::*` imports the module name `flowchart`.
- The sibling files reach moved names through `use super::*` → mod.rs's private named imports; that chain works, the repo already relies on it, e.g. `edge_pipeline` reaching `super::super::anchor_layout_for_edge_towards`.
- **M2 is editing this file now.** Do it last, and recompute ranges.

**Order dependency:** do last. It owns the glob/import lines that the other splits rely on, though those need no edits if the re-export sets are right.

---

### 1.4 `src/layout/routing.rs`: 3,002 lines (budget 3,002)

- **Tests:** **2786-3002** (217 lines, 3 tests). Helpers `node` 2792, `obstacle` 2813, `crossing_key` 2932, which builds `RouteCandidateOrderKey` with a full struct literal.
- **Function over 400 lines:** `route_edge_with_avoidance` 1754-2351 (**598**).
- **External consumers:**
  - `layout/mod.rs` `use routing::*;` and `edge_pipeline.rs:10` `use super::super::routing::*;`.
  - `path_cleanup.rs:12-15` (named list), `subgraphs.rs:10` and `subgraph_spacing.rs:8` (`is_horizontal`).
  - `path_cleanup` tests (`crate::layout::routing::edge_crossings_with_existing`), and `manual_layout` via the mod.rs glob (`super::super::is_horizontal`).
  - The re-export `pub(super) use super::geometry::{EdgeSide, path_bend_count, path_length, path_point_at_progress, ray_ellipse_intersection, ray_polygon_intersection, segment_hits_node_shape_interior, segments_intersect, shape_polygon_points}` (8-12) must stay in `routing/mod.rs` verbatim. `super` there still means `layout`.
- **The 51 `pub(super)` names** (all must stay reachable as `crate::layout::routing::X` and through the globs):

  PortAxis EdgePortInfo PortCandidate Obstacle ReservedRoutingChannelAxis ReservedRoutingChannel is_horizontal side_is_vertical port_axis edge_sides edge_axis_is_horizontal side_slot side_load_for_node bump_side_load edge_sides_balanced RouteContext PreferredLabelMetrics EdgeOccupancy RoutingGrid GridState GridEntry apply_port_offset port_stub_length port_stub_point ideal_port_pos anchor_point_for_node routing_cell_size build_routing_grid cell_blocked insert_label_via_point compress_path route_edge_with_grid path_coords_reasonable polyline_point_distance route_edge_with_avoidance path_obstacle_intersections path_label_intersections edge_label_anchor_from_points route_self_loop route_self_loop_candidates build_obstacles build_label_obstacles_for_routing edge_pair_key build_edge_pair_counts segment_intersects_rect Segment collinear_overlap_length edge_crossings_with_existing.

  Re-export only those actually used outside routing (rule 4). The compiler's unused-import warnings identify the rest; keep those as `pub(in crate::layout)` items without a re-export.

| Responsibility | Items (ranges) | ≈ lines |
|---|---|---|
| A. Consts + shared types | consts 16-106; `PortAxis`…`ReservedRoutingChannel` 108-153; `RouteContext` 416-443; `RouteEndpoints`+impl 445-474; `PreferredLabelMetrics` 476; `RouteCandidate` 482; `RouteCandidateOrderKey` 496; `EdgeOccupancy`+impl 646-769; `RoutingGrid`+impl 771-860; `GridState`/`GridEntry`+`Ord`/`PartialOrd` impls 862-892; `type Segment` 2729 | 470 |
| B. Side selection + port geometry | 155-414 (`is_horizontal` … `edge_sides_balanced`); 894-999 (`apply_port_offset` … `anchor_point_for_node`) | 365 |
| C. Grid router | `routing_cell_size` 1001, `build_routing_grid` 1009, `build_fallback_routing_grid` 1019, `cell_blocked` 1035, `insert_label_via_point` 1074, `compress_path` 1121, `route_edge_with_grid` 1160-1327 | 327 |
| D. Candidate generation + ranking | `expand_obstacle` 509 … `route_candidate_better` 565-644; `push_route_candidate` 1329, `path_coords_reasonable` 1392, `path_endpoint_intrusions` 1399; `point_segment_distance` 1459 … `push_exterior_fallback_candidates` 1684-1752 | 525 |
| E. Avoidance router | `resolve_route_endpoints` 1422-1457, `route_edge_with_avoidance` 1754-2351 | 635 |
| F. Path metrics, obstacles, crossings | 2353-2523 (intersections, proximity, `edge_label_anchor_from_points`), 2525-2602 (self loops), 2604-2727 (`build_obstacles`, `build_label_obstacles_for_routing`, pair keys, `segment_intersects_rect`), 2731-2784 (`collinear_overlap_length`, `edge_crossings_with_existing`) | 430 |

**Proposed files (`src/layout/routing/`):**

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | A, `mod` decls, named `pub(super) use {sides,grid,candidates,avoidance,metrics}::{…};`, geometry re-export | 500 |
| `sides.rs` | B | 375 |
| `grid.rs` | C | 340 |
| `candidates.rs` | D | 540 |
| `avoidance.rs` | E | 650 |
| `metrics.rs` | F | 445 |
| `tests.rs` | 2786-3002; `use super::*;` + `use super::candidates::{own_label_score, route_candidate_better};` | 225 |

**Visibility.**
- Formerly-`pub(super)` items that move into a child (B, C, E, F, and `polyline_point_distance` in D) become `pub(in crate::layout)` and are re-exported.
- **Private → `pub(super)`:**
  - D: `expand_obstacle` (used by C `cell_blocked`), `own_label_score`, `route_candidate_key`, `route_candidate_better`, `push_route_candidate`, `point_segment_distance` (used by F `segment_to_segment_distance`), `enforce_preferred_label_via`, `push_preferred_label_detour_candidates`, `push_reserved_channel_candidates`, `push_exterior_fallback_candidates`.
  - C: `build_fallback_routing_grid`.
  - E: `resolve_route_endpoints`.
  - F: `path_obstacle_near_intersections`, `path_label_near_intersections`, `path_existing_proximity_penalty`.
- **Field/method widening avoided** by keeping every struct in mod.rs. This covers `RouteEndpoints::{direct_path, finish}` (private methods), the private fields of `RouteCandidate` and `RouteCandidateOrderKey` (the tests build a struct literal), `EdgeOccupancy.cell` (read in `route_edge_with_avoidance`) and `RoutingGrid.cell`.
  - If `EdgeOccupancy` or `RoutingGrid` were moved out instead, their `cell` fields and private `RoutingGrid::new` would need `pub(super)`.

**Hazards.**
- `geometry::segments_intersect` is re-exported here, and that re-export is the glob source behind the sequence.rs shadow hazard (rule 5). Keep it byte-identical.
- No statics or macros.

**Order dependency:** do before `edge_pipeline.rs`. It is independent of `path_cleanup` as long as the names used in `path_cleanup.rs:12-15` stay re-exported.

---

### 1.5 `src/layout/flowchart/path_cleanup.rs`: 2,471 lines (budget 2,471)

- **Tests:** **2158-2471** (314 lines, 7 tests). They use an explicit `use super::{…}` list (2167-2175) and `crate::layout::routing::edge_crossings_with_existing`.
- **No function over 400 lines.** The largest is `reduce_crossing_sweep` 85-223 (139).
- **External (`pub(in crate::layout)`), 13 functions:**
  - `reduce_orthogonal_path_crossings` 225, `collapse_axis_aligned_flowchart_handoffs` 312, `repair_flowchart_orthogonal_crossings` 405.
  - `flowchart_path_hits_non_endpoint_nodes` 937, `detour_flowchart_paths_around_non_endpoint_nodes` 1204.
  - `flowchart_path_foreign_subgraph_hit_count` 1337, `detour_flowchart_paths_around_foreign_subgraphs` 1367.
  - `flowchart_endpoint_reentry_count` 1466, `flowchart_endpoint_direction_violation_count` 1534, `repair_flowchart_endpoint_reentries` 1701.
  - `deoverlap_flowchart_paths` 1750, `simplify_flowchart_axis_oscillations` 1916, `simplify_flowchart_detour_rectangles` 2079.
  - Consumers: `edge_pipeline.rs` (path calls), `post_route.rs:8-12` (named list) and `stage_validation.rs:8`.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Shared helpers | `append_path_segments` 32, `perimeter_route_candidates` 41-83, `bump_orthogonal_segment` 1720-1748 | 80 |
| B. Crossing sweep | `reduce_crossing_sweep` 85-223, `reduce_orthogonal_path_crossings` 225-310 | 226 |
| C. Orthogonal crossing repair | 405-935 (`repair_flowchart_orthogonal_crossings`, `best_pair_priority_crossing_candidate`, `orthogonal_crossing`, `best_crossing_notch_candidate`, `crossing_candidate_clearance_variants`, `crossing_notch_candidates`, `outer_crossing_detour_candidates`) | 531 |
| D. Non-endpoint node detours | 937-1283 (hit tests, `merge_obstacle`, detour candidate generators, `detour_flowchart_paths_around_non_endpoint_nodes`) | 347 |
| E. Foreign subgraph detours | 1285-1434 | 150 |
| F. Endpoint re-entry | 1436-1718 | 283 |
| G. Path de-overlap | `flowchart_path_overlap_with_prior` 18-30, `deoverlap_flowchart_paths` 1750-1828 | 92 |
| H. Simplification | `collapse_axis_aligned_flowchart_handoffs` 312-403, 1830-2156 (`is_axis_aligned_segment` … `simplify_flowchart_detour_rectangles`) | 419 |

**Proposed files (`src/layout/flowchart/path_cleanup/`):**

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | imports, A (stays private, children see it), `mod` decls, `pub(in crate::layout) use child::{…}` for the 13 external functions | 150 |
| `crossing_sweep.rs` | B | 240 |
| `crossing_repair.rs` | C | 545 |
| `node_detours.rs` | D | 360 |
| `subgraph_detours.rs` | E | 165 |
| `endpoint_reentry.rs` | F | 295 |
| `deoverlap.rs` | G | 105 |
| `simplify.rs` | H | 435 |
| `tests.rs` | 2158-2471 (the `use super::{…}` list gains child paths for private test targets) | 320 |

**Visibility (private → `pub(super)`):**
- D: `flowchart_path_non_endpoint_hit_count` (used by E), `first_non_endpoint_node_hit` (C), `node_detour_candidates` (C, E, F).
- C: `best_pair_priority_crossing_candidate` (tests).
- H: `collapse_near_axis_aligned_path` and `collapse_axis_aligned_runs` (tests).
- A's helpers stay private in mod.rs.

**Paths:** in children, `super::super::{NodeLayout, geometry, routing, types}` (7-16) becomes `crate::layout::…`.

**Hazards:** none structural. D's hit-test helpers are the ones flagged as allocation hot spots (§4, H6). Do not change them in the split.

**Order dependency:** before `edge_pipeline.rs`. `post_route.rs` and `stage_validation.rs` keep working through the re-exports.

---

### 1.6 `src/layout/subgraphs.rs`: 1,892 lines (budget 1,892)

- **Tests:** **1528-1892** (365 lines, 9 tests).
- **No function over 400 lines.** The largest is `apply_subgraph_bands` 29-340 (312).
- **Consumers:**
  - `layout/mod.rs` `use subgraphs::*;`. All 20 `pub(super)` items are reachable through it.
  - `edge_pipeline` reaches `anchor_layout_for_edge_towards` as `super::super::anchor_layout_for_edge_towards`.
- **Imports:** `super::{consts…, merge_node_style}` (13-18), `super::ranking::compute_ranks_subset`, `super::routing::is_horizontal`, `super::text::measure_subgraph_label`.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Shared + layouts | `is_region_subgraph` 20, `SubgraphTree`+impl 442-497, `top_level_subgraph_indices` 499, `SubgraphAnchorInfo` 709, `resolve_subgraph_style` 1372, `build_subgraph_layouts` 1396-1526 | 230 |
| B. Bands | `apply_subgraph_bands` 29-340, `apply_orthogonal_region_bands` 342-440 | 412 |
| C. Layout passes / direction overrides | `apply_subgraph_node_layout_passes` 503, `apply_subgraph_direction_overrides` 534-615, `subgraph_layout_direction` 716, `subgraph_layout_config` 723, `mirror_subgraph_nodes` 1333-1370 | 170 |
| D. Anchors | 617-707 (`subgraph_is_anchorable` … `pick_subgraph_anchor_child`), `apply_subgraph_anchors` 1183, `anchor_layout_for_edge` 1225, `anchor_layout_for_edge_towards` 1259-1331 | 240 |
| E. Sizing / padding / alignment | `flowchart_subgraph_padding` 731, `flowchart_subgraph_internal_edge_count` 739, `subgraph_padding_from_label` 748, `estimate_subgraph_box_size` 827, `apply_subgraph_anchor_sizes` 888, `align_subgraphs_to_anchor_nodes` 926-996 | 266 |
| F. State subgraphs | `apply_state_subgraph_layouts` 998-1181 | 184 |

**Proposed files (`src/layout/subgraphs/`):** `mod.rs` (A + re-exports) ≈ 280, `bands.rs` ≈ 425, `passes.rs` ≈ 185, `anchors.rs` ≈ 255, `sizing.rs` ≈ 280, `state.rs` ≈ 195, `tests.rs` ≈ 370.

**Visibility.**
- All 20 formerly-`pub(super)` items in children become `pub(in crate::layout)`, re-exported with a named `pub(super) use`. Only names used outside need re-exporting: check `layout/mod.rs`, the `flowchart/*` files and the tests.
- **Private → `pub(super)`:** `subgraph_layout_direction`, `subgraph_layout_config` (used by C; can live in C itself), `mirror_subgraph_nodes` (in C, with its only caller).
- `SubgraphTree` and `SubgraphAnchorInfo` stay in mod.rs, so no field widening.
- `is_region_subgraph` stays in mod.rs. Note that `flowchart/subgraph_spacing.rs:14` has its **own private copy** of the same name. Do not merge the two in this pass.

**Order dependency:** independent. The `mod.rs` glob keeps working if the re-exports are complete.

---

### 1.7 `src/layout/sequence.rs`: 1,678 lines (budget 1,678)

- **Tests:** **1610-1678** (69 lines, 2 tests). They use `choose_sequence_center_label_anchor`, `sequence_center_gap_profile`, `label_rect`, `polyline_rect_gap` and the consts.
- **Function over 400 lines:** `compute_sequence_layout` 158-734 (**577**).
- **Consumers:**
  - `layout/mod.rs` `use sequence::*;` plus `sequence::finalize_sequence_layout_bounds` (mod.rs:226).
  - `label_placement.rs:170` `super::sequence::resolve_sequence_label_positions`.
- The file starts with `use super::*;`.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Types, consts, lanes, main layout | `Rect` 3, consts 5-20, `SequenceLabelPlacementMode` 22, `SequenceGeometry`+impl 28-62, `measure_sequence_text` 64, `sequence_lane_center` 76, `compute_sequence_lane_centers` 80, `compute_sequence_layout` 158-734 | 734 |
| B. Label placement | 736-1218 (`resolve_sequence_label_positions` … `sequence_edge_overlap_penalty`) | 483 |
| C. Private geometry | 1220-1398 (`label_rect`, `rect_overlap_area`, distances, `segment_intersects_rect`, `point_in_rect`, **`segments_intersect`, `orient`, `on_segment`**, `extend_bounds`) | 179 |
| D. Bounds | `finalize_sequence_layout_bounds` 1400-1608 | 209 |

**Proposed files (`src/layout/sequence/`):** `mod.rs` (A + decls + `pub(super) use labels::resolve_sequence_label_positions; pub(super) use bounds::finalize_sequence_layout_bounds;`) ≈ 750, `labels.rs` (B + tests) ≈ 565, `geometry.rs` (C) ≈ 185, `bounds.rs` (D) ≈ 215.

**Visibility.**
- `resolve_sequence_label_positions` and `finalize_sequence_layout_bounds` become `pub(in crate::layout)`.
- C's functions used by B and D (`label_rect`, `rect_overlap_area`, `point_to_polyline_distance`, `polyline_rect_gap`, `distance`, `segment_intersects_rect`, `extend_bounds`) become `pub(super)`.
- B's `choose_sequence_center_label_anchor` and `sequence_center_gap_profile` go with their tests in labels.rs, so nothing widens.

**Hazard (rule 5, highest silent-change risk in the whole split):**
- C's `segments_intersect`, `orient` and `on_segment` must move **together**. Every child that calls C's helpers must import them **by name** (`use super::geometry::{…}`).
- `labels.rs` and `bounds.rs` also `use super::*`, which brings in the layout-wide glob names, including `geometry::segments_intersect` via routing and `segment_intersects_rect` via routing.
- `segment_intersects_rect(a,b,&Rect)` (here) vs `segment_intersects_rect(a,b,&Obstacle)` (routing) would fail to compile, which is safe. `segments_intersect` has identical signatures in both places and would bind **silently**.

**Order dependency:** independent. The cross-file callers (mod.rs, label_placement) are covered by the two re-exports.

---

### 1.8 `src/layout/mindmap.rs`: 1,214 lines (budget 1,214)

- **Tests:** none. Coverage comes through compare_renders fixtures in `tests/fixtures/mindmap`, `benches/fixtures/mindmap_medium.mmd` and `expanded/mindmap_program.mmd`.
- **No function over 400 lines.** The largest is `compute_mindmap_layout` 970-1214 (245) and the nested `mod tidy_tree` 3-249 (247, inline).

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Mindmap model + main layout | `MindmapPalette` 704, `MindmapNodeInfo` 713, `sanitize_mindmap_children` 720 … `place_mindmap_children` 927-968, `compute_mindmap_layout` 970-1214 | 511 |
| B. Tidy-tree / radial placement | `mod tidy_tree` 3-249 (inline), `place_radial_layout` 251, `MindmapSide` 307, `CIRCLE_ANCHOR_GAP` 315, `place_tidy_tree` 320, `tidy_tree_edge_points` 398, `clip_to_rect` 469, `layout_horizontal_subtrees` 583-702 | 700 |

**Proposed files (`src/layout/mindmap/`):** `mod.rs` (A, `use super::*;`, `mod tidy;`, `use tidy::{…}`) ≈ 525, `tidy.rs` (B with the `mod tidy_tree { … }` block kept inline byte for byte, `use super::*;`) ≈ 705.

**Visibility.**
- `place_radial_layout`, `MindmapSide`, `place_tidy_tree` and `tidy_tree_edge_points` become `pub(super)`.
- `MindmapNodeInfo`, `mindmap_subtree_height` and `place_mindmap_children` stay private in mod.rs; the child can use them.
- `compute_mindmap_layout` stays `pub(super)` in mod.rs, so no re-export is needed.

**Hazards:** none. `tidy_tree` uses no `super::` paths.

---

### 1.9 `src/layout/gitgraph.rs`: 1,137 lines (budget 1,137)

- **Tests:** none. Coverage comes through `tests/fixtures/gitgraph`, `gitgraph_medium.mmd` and `expanded/gitgraph_hotfix.mmd`.
- **Function over 400 lines:** `compute_gitgraph_layout` 3-513 (**511**).

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Main layout + commit lookup | `compute_gitgraph_layout` 3-513, `default_branch_order` 515, `measure_gitgraph_text` 528, `commit_by_id` 546, `gitgraph_find_closest_parent(_bt/_pos)` 553-609 | 607 |
| B. Positioning + bounds | `gitgraph_calculate_commit_position` 611 … `gitgraph_commit_position` 735-758, `update_bounds_line/rect/points` 760-811, `apply_transform_point` 813-830 | 220 |
| C. Arrows | `gitgraph_arrow_path` 832-1091, `should_reroute_arrow` 1093, `find_lane` 1117-1137 | 306 |

**Proposed files (`src/layout/gitgraph/`):** `mod.rs` (A) ≈ 620, `positions.rs` (B) ≈ 230, `arrows.rs` (C) ≈ 315.

**Visibility (private → `pub(super)`):** `gitgraph_set_parallel_bt_pos`, `gitgraph_calculate_position`, `gitgraph_commit_position`, `update_bounds_line/rect/points` and `gitgraph_arrow_path`. Children may call A's private helpers freely. Check during the task whether `apply_transform_point` is called from A.

**Hazards:** none.

---

### 1.10 `src/layout/flowchart/manual_layout.rs`: 1,133 lines (budget 1,133)

- **Tests:** **861-1133** (273 lines, 6 tests).
- **Function over 400 lines:** `assign_positions_manual` 342-859 (**518**).
- **Consumers:** `layout/mod.rs:622-690` (`flowchart::manual_layout::assign_positions_manual`, 4 calls); `layered_engine.rs:12` and `aspect_fold.rs:32` (`super::manual_layout::ManualLayoutRanks`). Both stay in `manual_layout/mod.rs`, so no re-exports are needed.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Ranks type + main placement | consts 16-21, `ManualLayoutRanks` 328-340, `assign_positions_manual` 342-859 | 538 |
| B. Centering / ordering helpers | `median_center` 23, `weighted_median_center` 36, `bounded_edge_aware_desired_center` 68, `node_cross_spacing_half` 83, `flowchart_label_main_gap_budgets` 96, `build_ordering_edges` 161, `balance_rank_cross_offsets` 251-326 | 304 |

**Proposed files (`src/layout/flowchart/manual_layout/`):** `mod.rs` (A + uses) ≈ 560, `centering.rs` (B) ≈ 320, `tests.rs` ≈ 280. The test helpers `make_node_layout`, `make_graph_node` and `make_edge` (865-913) move with the tests.

**Visibility:** all 7 functions in B become `pub(super)`. Tests use `weighted_median_center`, `node_cross_spacing_half`, `build_ordering_edges`, `balance_rank_cross_offsets` and `assign_positions_manual`.

**Paths:** in centering.rs, `super::super::…` (if used) becomes `crate::layout::…`. mod.rs keeps its `super::super::{label_placement, ranking, NodeLayout, TextBlock, is_horizontal}` and `super::analysis` paths unchanged.

**Hazards:** none.

---

### 1.11 `src/layout/ranking.rs`: 1,109 lines (budget 1,109)

- **Tests:** **886-1109** (224 lines, 13 tests).
- **No function over 400 lines.** The largest is `compute_ranks_dagre_style` 506-697 (192).
- **Consumers:**
  - `manual_layout.rs:9-12` (`compute_ranks_dagre_style`, `compute_ranks_subset`, `order_rank_nodes`, `order_rank_nodes_dagre_style`, `rank_edges_for_manual_layout`).
  - `subgraphs.rs:9` and `roles.rs:5` (`compute_ranks_subset`), and `layout/mod.rs` tests (`rank_edges_for_manual_layout`).
  - `adjacent_rank_crossing_count` and `median_position` are used only inside ranking and its tests.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Ranking | `rank_edges_for_manual_layout` 6-35, `compute_ranks_subset` 368-504, `compute_ranks_dagre_style` 506-697, `layered_ranks_from_order` 699, `stable_component_node_order` 728, `stable_topology_order` 753, `strongly_connected_components` 824, `dfs_finish_order` 869-884 | 548 |
| B. Ordering / crossing minimisation | `order_rank_nodes` 37, `order_rank_nodes_dagre_style` 123, `adjacent_rank_crossing_count` 226, `pair_crossings` 272, `transpose_bucket` 309, `median_position` 341-366 | 330 |

**Proposed files (`src/layout/ranking/`):** `mod.rs` (A + `pub(super) use ordering::{order_rank_nodes, order_rank_nodes_dagre_style};`) ≈ 565, `ordering.rs` (B + its 4 tests 1045-1109) ≈ 400, `tests.rs` (the remaining 9 rank tests 888-1044 with the `edge()` helper) ≈ 165. Alternatively keep all tests in one `tests.rs` (≈230).

**Visibility:**
- `order_rank_nodes` and `order_rank_nodes_dagre_style` become `pub(in crate::layout)` plus a re-export.
- `adjacent_rank_crossing_count` and `median_position` become `pub(super)` with no re-export (rule 4). Check whether A calls them.

**Hazards:** none.

---

### 1.12 `src/layout/invariants.rs`: 1,083 lines (budget 1,083)

- **Tests:** none in the file. `validate_layout_invariants` is exercised by `layout/mod.rs` tests and by debug `stage_validation`.
- **Function over 400 lines:** `validate_layout_invariants` 152-786 (**635**).
- **Consumers:**
  - `layout/mod.rs:37-40` `pub use invariants::{FlowchartQualityMetrics, LayoutInvariantError, flowchart_quality_metrics, validate_layout_invariants}` (public API).
  - `stage_validation.rs:5` `super::super::invariants::{flowchart_quality_metrics, validate_layout_invariants}`.
  - mod.rs test `crate::layout::invariants::validate_layout_invariants` (2432).

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Error type + main validator | consts 13-16, `LayoutInvariantError` 18 + impls 137-150, `validate_layout_invariants` 152-786 | 676 |
| B. Flowchart quality metrics | `FlowchartQualityMetrics`+impl 24-54, `flowchart_quality_metrics` 56-135, `flowchart_quality_score` 874, `endpoint_reentry_count` 885, `edge_crossing_count` 904-922 | 161 |
| C. Per-kind validators + check helpers | `validate_flowchart_invariants` 788, `validate_sequence_invariants` 841, `check_rect` … `rects_overlap` 924-1083 | 245 |

**Proposed files (`src/layout/invariants/`):** `mod.rs` (A + `pub use quality::{FlowchartQualityMetrics, flowchart_quality_metrics};`) ≈ 700, `quality.rs` (B, `pub` items) ≈ 175, `checks.rs` (C) ≈ 255.

**Visibility:**
- The public items in `quality.rs` keep `pub`, so the public path `mermaidrs::layout::…` / `crate::layout::FlowchartQualityMetrics` is unchanged through the two-level `pub use`.
- C's 15 functions become `pub(super)` (all called from `validate_layout_invariants`). C uses A's private consts, which needs no change.

**Hazards:** none. This is the cleanest split and a good pilot task.

---

### 1.13 `src/layout/c4.rs`: 1,054 lines (budget 1,054; **M2 in flight**)

- **Tests:** none. Coverage comes through `tests/fixtures/c4` and `c4_medium.mmd`.
- **No function over 400 lines.** The largest is `compute_c4_layout` 6-210 (205).
- The file starts with `use super::*; use crate::text::measure::{NORMAL_WEIGHT, css_font_weight};`. The second import is M2 territory.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Entry + bounds model | `BOLD` 3, `compute_c4_layout` 6-210, `C4BoundsData` 212, `C4BoundsNext` 221, `C4Bounds`+impl 230-321 | 321 |
| B. Boundary/shape layout | `layout_c4_boundaries` 323-482, `layout_c4_shapes` 484-616 | 294 |
| C. Text | `c4_text_line_height` 618, `c4_text_layout` 626, `wrap_text_to_width` 672, `estimate_text_width` 707, `c4_char_width_factor` 721-727 | 110 |
| D. Relationship geometry + labels | `c4_intersect_points` 729 … `c4_rect_overlap_area` 1043-1054 (incl. `C4Rect` 902) | 326 |

**Proposed files (`src/layout/c4/`):** `mod.rs` (A) ≈ 335, `shapes.rs` (B) ≈ 305, `text.rs` (C) ≈ 120, `relations.rs` (D) ≈ 335.

Minimal alternative: move only D to `c4/relations.rs` (c4.rs drops to about 730), which keeps clear of M2's text edits.

**Visibility (private → `pub(super)`):** `layout_c4_boundaries` (and `layout_c4_shapes`, if called from A), `c4_text_line_height`, `c4_text_layout`, `estimate_text_width`, `c4_intersect_points`, `c4_route_around_shapes`, `resolve_c4_rel_label_offsets`. `C4Bounds*` and their impl stay in mod.rs, so no field widening.

**Hazards:**
- Do it after M2 merges. M2 may rename or move the text-width helpers (C), so re-check C's boundary with M2's changes.
- `c4_*` names are unique, so there is no glob shadowing.

---

### 1.14 `src/layout/flowchart/subgraph_spacing.rs`: 1,066 lines (budget 1,066)

- **Tests:** none.
- **No function over 400 lines.** The largest is `align_disconnected_top_level_subgraphs` 650-808 (159).
- **Consumers:** `layout/mod.rs:741-764` uses `flowchart::subgraph_spacing::{apply_flowchart_node_layout_cleanup, enforce_top_level_subgraph_gap, separate_sibling_subgraphs, evict_non_member_nodes_from_subgraphs, debug_assert_flowchart_node_layout_invariants}`. Nothing outside uses `align_*`.

| Responsibility | Items | ≈ lines |
|---|---|---|
| A. Cleanup driver + eviction + debug invariants + linear compression | `is_region_subgraph` 14 (private duplicate of subgraphs'), `apply_flowchart_node_layout_cleanup` 23, `evict_non_member_nodes_from_subgraphs` 48, `debug_assert_flowchart_node_layout_invariants` 165, `compress_linear_subgraphs` 263-354 | 340 |
| B. Gap enforcement | `enforce_top_level_subgraph_gap` 356-508, `separate_sibling_subgraphs` 510-648 | 293 |
| C. Alignment | `align_disconnected_top_level_subgraphs` 650, `align_single_entry_top_level_subgraphs` 810, `align_disconnected_components` 919-1066 | 417 |

**Proposed files (`src/layout/flowchart/subgraph_spacing/`):** `mod.rs` (A + `pub(in crate::layout) use gaps::{enforce_top_level_subgraph_gap, separate_sibling_subgraphs};` and a private named `use alignment::{…}`) ≈ 365, `gaps.rs` ≈ 305, `alignment.rs` ≈ 430.

**Visibility:** no changes. Every moved function is already `pub(in crate::layout)`, and children may use mod.rs's private `is_region_subgraph`.

**Paths:** in children, `super::super::{routing::is_horizontal, …}` becomes `crate::layout::…`.

**Hazards:** none.

---

## 2. Order dependencies (summary)

| File | Depended on by | What must stay stable |
|---|---|---|
| routing | layout/mod.rs glob; edge_pipeline glob; path_cleanup named list; subgraphs/subgraph_spacing (`is_horizontal`); path_cleanup tests | every formerly-`pub(super)` name used outside, plus the geometry re-export |
| path_cleanup | edge_pipeline (13 path calls), post_route (named list), stage_validation | 13 `pub(in crate::layout)` re-exports |
| edge_pipeline | layout/mod.rs:786 | `build_routed_edges`, `RoutedEdgeBuildContext` |
| label_placement | layout/mod.rs, render/graph.rs, render/requirement.rs, route_labels, edge_pipeline, manual_layout | `resolve_all_label_positions`, `edge_label_padding`, `endpoint_label_padding`, `edge_endpoint_label_position` |
| sequence | layout/mod.rs (glob + `sequence::finalize_sequence_layout_bounds`), label_placement (`super::sequence::resolve_sequence_label_positions`) | 2 re-exports |
| subgraphs | layout/mod.rs glob → edge_pipeline (`anchor_layout_for_edge_towards`), and others | 20 names |
| ranking | manual_layout, subgraphs, roles, mod.rs tests | `compute_ranks_subset`, `compute_ranks_dagre_style`, `order_rank_nodes(_dagre_style)`, `rank_edges_for_manual_layout` |
| manual_layout | layout/mod.rs, layered_engine, aspect_fold | `assign_positions_manual`, `ManualLayoutRanks` (stay in mod.rs) |
| subgraph_spacing | layout/mod.rs | 5 functions |
| invariants | layout/mod.rs `pub use`, stage_validation, mod.rs tests | 4 names, 2 of them public API |
| mindmap, gitgraph, c4 | layout/mod.rs glob (`compute_*_layout`) | the entry function, which stays in mod.rs |
| layout/mod.rs | everything (globs, consts, `super::super::X` from flowchart/*) | do last; M2 conflict |

There are no circular ordering constraints. With complete re-exports, every split is independent, apart from the ordering preferences below.

## 3. Recommended task order (one task per file; smallest risk first)

| # | Task | Why this position | Files after | Budget entry |
|---|---|---|---|---|
| 1 | invariants.rs | pilot: no tests, 3 cohesive groups, only rule-3 re-exports | 3 | dropped |
| 2 | ranking.rs | 2 groups, 13 local tests | 3 | dropped |
| 3 | flowchart/subgraph_spacing.rs | no visibility change at all | 3 | dropped |
| 4 | flowchart/manual_layout.rs | consumers untouched | 3 | dropped |
| 5 | gitgraph.rs | no tests (snapshot gate only) | 3 | dropped |
| 6 | mindmap.rs | no tests; inline `mod tidy_tree` moves whole | 2 | dropped |
| 7 | sequence.rs | **shadowing hazard** (rule 5); test it carefully | 4 | dropped |
| 8 | subgraphs.rs | glob consumer; 20 re-exports | 7 | dropped |
| 9 | flowchart/path_cleanup.rs | 13 re-exports; prerequisite for 11 | 9 | dropped |
| 10 | routing.rs | large re-export set; prerequisite for 11 | 7 | dropped |
| 11 | flowchart/edge_pipeline.rs | depends on 9 and 10; `build.rs` ≈ 930 lines | 10 (11 with test_support) | dropped |
| 12 | label_placement.rs | biggest, but self-contained (no globs) | 10 | dropped |
| 13 | c4.rs | **after M2 merges** | 4 (or 2, minimal) | dropped |
| 14 | layout/mod.rs | **after M2 merges**; tests move into `layout/tests/` with `include_str!` depth +1 | 4 + 4 test files | dropped |

**Proposed module counts per file** (non-test files / including test files):
- label_placement 10/10, edge_pipeline 9/10, mod.rs 4/8, routing 6/7, path_cleanup 8/9, subgraphs 6/7, sequence 4/4.
- mindmap 2/2, gitgraph 3/3, manual_layout 2/3, ranking 2/3, invariants 3/3, c4 4/4, subgraph_spacing 3/3.

**Can any file stay over 1,000?** No. Every unsplittable function (890, 635, 598, 577, 518, 511, 504, 444 lines) fits in a file under 1,000 lines. The tightest is `flowchart/edge_pipeline/build.rs` at about 930 lines for the 890-line `build_routed_edges`. After M2.5, every `src/layout/*` entry can leave `scripts/file_size_budget.json`. What remains is `src/config/load.rs`, `src/config/merge.rs` and `src/render/graph.rs`.

**Gate coverage caveats.**
- gitgraph, mindmap, c4, invariants and subgraph_spacing have no unit tests. They rely on compare_renders, which covers `tests/fixtures`, `docs/comparison_sources`, `benches/fixtures` and `tests/i18n/fixtures`, and on the debug `stage_validation` assertions.
- Run the test suite in debug as well, so the `#[cfg(debug_assertions)]` paths compile.

---

## 4. Dense-routing performance (for the later, separate speed-up step; nothing run)

### 4.1 What the "68 s" benchmark actually is
- Bench: `benches/renderer.rs:473-493` `layout_edge_routing/dense_80_320`. The input generator `dense_flowchart_source(80, 320)` is at `benches/renderer.rs:69-94`.
- It produces `flowchart LR` with nodes N0..N79, a 79-edge chain N_i→N_{i+1}, and 320 extra edges N_i→N_j (j ≥ i+2) taken in row order. That is N0→N2..N79 (78), N1→… (77), N2→… (76), N3→… (75) and N4→N6..N19 (14).
- So the "80-node / 320-edge" graph actually has **399 edges**, with 4 hubs of degree about 78 and edges spanning up to the whole 80-rank chain.
- Baseline `benches/baselines/m0-dense-arm64-Darwin.json`:

  | Bench | Mean |
  |---|---|
  | dense_80_320 | 67.96 s |
  | grid mode | 68.91 s |
  | heuristic mode (`enable_grid_router=false`) | 68.30 s |
  | dense_60_180 (239 edges) | 21.9 s |
  | dense_40_80 (119 edges) | 7.9 s |

  Grid ≈ heuristic means **the A\* grid router is not the bottleneck**. Growth from 239 to 399 edges is about ×3.1, roughly E² to E³.
- **Tier selection** (`edge_pipeline.rs:793-892` `flowchart_routing_performance_profile`):
  - **dense_80_320 (E=399 > 320) uses the Linear tier:** `max_candidates 3`, `port_offset_candidates 2`, `max_refined_edges Some(320)`, `fast_route true`, `use_grid false` and `use_existing_segments false` for side search. Global route passes and negotiated congestion passes are both 0. Those two passes are **off**, so the cost lies in the main routing loop and the post-route cleanup.
  - dense_60_180 (E=239) uses Bounded (because dense), with `use_existing_segments false` and global/negotiation 0.
  - dense_40_80 (E=119) uses Bounded with `use_existing_segments true`, global 1 pass and negotiation 1 pass (density 2.98).
- The main route call uses `fast_route: tiny_graph`, i.e. `false` (`edge_pipeline.rs:2832`), so every edge gets the full candidate search even in the Linear tier.

### 4.2 Hot spots (ranked by expected cost for E=399, k ≈ 4-6 points per route, N=80 nodes; to be confirmed by profiling)

Notation: S = total segments ≈ E·k ≈ 2,000; C = candidates per edge.

| # | Location | What it does | Complexity |
|---|---|---|---|
| H1 | `flowchart/path_cleanup.rs:405-461` `repair_flowchart_orthogonal_crossings`, first loop (called at `edge_pipeline.rs:3087`) | Up to `repair_budget = clamp(2E, 4, 64)` = **64 full rescans**. Each rescan loops all E² ordered (fixed, repair) pairs × kf×kr segment pairs (`orthogonal_crossing`). For every crossing it calls `best_crossing_notch_candidate` (628-702), which **rebuilds `other_segments` (S pushes, fresh Vec) and recomputes baseline crossings O(k·S)** every call, then scores about 6-10 notch + 4 outer candidates × clearance variants × (`flowchart_endpoint_reentry_count` + direction + subgraph checks + `edge_crossings_with_existing` O(k·S)). On success it does `break 'pairs` and **restarts from (0,0)**, re-evaluating every previously failing pair. | per rescan O(E²k² + X·(S + C·k·S)), where X = crossings met before the first success. Worst case ≈ 64·X·C·k·S, i.e. 10⁹-10¹⁰ segment-pair tests on this graph |
| H2 | `path_cleanup.rs:470-496` + `best_pair_priority_crossing_candidate` 499-595 | One deterministic pass over all E² pairs. For each crossing pair it **rebuilds `other_segments`** (521-526) and scores notch + outer candidates against it | O(E²·k²) scan + P·(S + C·k·S), P = crossing pairs |
| H3 | `path_cleanup.rs:225-310` `reduce_orthogonal_path_crossings` → `reduce_crossing_sweep` 85-223; **called twice** (`post_route.rs:22`, `edge_pipeline.rs:3085`) | Up to 3 iterations × 2 sweeps per call (12 sweeps). Per edge: k segments × 10 bumps + 4 perimeter candidates, each with `flowchart_path_hits_non_endpoint_nodes` (k·N) and `edge_crossings_with_existing` against the growing prefix (≤ S) | ≈ 12·E·(10k+4)·k·S/2 ≈ 10⁹ segment-pair tests |
| H4 | Main routing loop `edge_pipeline.rs:2763-2950` → `routing.rs:1754-2351` `route_edge_with_avoidance` → `push_route_candidate` 1329-1390 | Per edge ≈ 35-55 candidates (13 offsets × 2 orientations, +8 near-start/end channel variants, +6 detours 2195-2224, +4 backward, + label/reserved/exterior). Each candidate runs hard+soft obstacle tests O(k·N) twice, label tests twice, `edge_crossings_with_existing` O(k·S_e) and `path_existing_proximity_penalty` O(k·S_e) (2497-2517: `segment_to_segment_distance` = intersect + 4 point-segment distances with sqrt), plus `EdgeOccupancy::score_path` HashMap probes, twice per candidate in the selection loops (2187, 2322) | Σ_e C·k·S_e ≈ 50·5·(E·S/2) ≈ 10⁸ seg-seg distance evaluations |
| H5 | `edge_pipeline.rs:433-565` `repair_flowchart_endpoint_reentries_by_rerouting`, **called twice** (3059, 3097) | For **every** edge: `collect_other_flowchart_segments` (350-364) allocates S segments plus the baseline score O(k·S), even when no repair is needed. For edges with endpoint debt: **16 side pairs × full `route_edge_with_avoidance`** (fast_route false) against all S other segments, plus scoring | O(E·S) alloc + R·16·H4-per-edge, R = edges needing repair |
| H6 | `path_cleanup.rs:937-1062` `flowchart_path_hits_non_endpoint_nodes`, `flowchart_path_non_endpoint_hit_count`, `first_non_endpoint_node_hit` | Build a throwaway `Obstacle` with **`id: node.id.clone()` (heap String) for every (segment, node)** (954, 986, 1020, 1042), plus a BTreeSet<String> insert clone (997). These are called inside nearly every candidate loop in H1-H3, H5, the detours, `score_port_route_candidate` and `endpoint_repair_score` | O(k·N) allocations per call; tens of millions of allocations overall |
| H7 | `path_cleanup.rs:1750-1828` `deoverlap_flowchart_paths` (`post_route.rs:23`) | Up to 4 iterations × E edges × (k × 8 bumps) candidates, each `flowchart_path_overlap_with_prior` (18-30) over all prior routes (O(idx·k) collinear tests) | ≈ 4·8·k²·E²/2 ≈ 10⁸ |
| H8 | `edge_pipeline.rs:1201-1226` `effective_edge_endpoint_layouts` | Clones two `NodeLayout`s (id String, TextBlock lines, style strings) per call. Called at 2294, 2329, 2429, 2635, 2763 (once per edge each), 1508 (refine), 464 (repair), 1376 (`collect_port_choice_segments`: **E² clones per refine pass** when `use_existing_segments`, i.e. dense_40_80), 1916, 2114 (global/negotiation) | O(10·E) clones; O(E²) in Bounded ≤ 160 edges |
| H9 | `path_cleanup.rs:2079-2156` `simplify_flowchart_detour_rectangles`; `collapse_axis_aligned_flowchart_handoffs` 312-403 | Per edge, rebuild `other_segments` (O(S)) and score candidates against it | O(E·S + E·C·k·S) |
| H10 | `routing.rs:2285` `build_fallback_routing_grid` inside `route_edge_with_avoidance` | Rebuilds a coarse `RoutingGrid` (obstacle rasterisation) **per edge** whenever coarse retry triggers. Inputs (`ctx.obstacles`, `config`, `grid.cell`) are constant within one `build_routed_edges` | O(E·grid cells). Only relevant when the grid router is enabled and the grid fits `max_cells` |
| H11 | `path_cleanup.rs:1204-1283` `detour_flowchart_paths_around_non_endpoint_nodes` (5 call sites: `edge_pipeline.rs:3016`, `3023`, `3040`; `post_route.rs:26`, `51`) | ≤ 8 iterations × 5 clearance scales × (node + graph detour candidates) × hit count O(k·N), with H6 allocations | O(E·N·k·const) |
| H12 (dense_40_80 only) | `edge_pipeline.rs:1874-2053` `optimize_flowchart_routes_globally`, 2055-2246 `negotiate_flowchart_route_congestion`; `occupancy_from_other_routes` 1781, `combined_occupancy_from_other_routes` 1807 | For each edge, rebuild an `EdgeOccupancy` HashMap from all other routes, then re-route | O(E²·k·cells/segment) per pass |

The layered placement stage is outside "routing". `assign_positions_manual` can run up to 4 times (`mod.rs:622-690`), and there are ordering sweeps in `ranking.rs`. It is unmeasured here; check `layered_layout_us` (see 4.4) before assuming routing is 100% of the 68 s.

### 4.3 Candidate optimisations and output classification

**Output-neutral:** the same floats, bit for bit, as long as the stated condition holds. Every one still needs a byte-compare on the dense inputs.

| Id | Applies to | Change | Why it is neutral |
|---|---|---|---|
| N1 | H1, H2, H9 | Hoist `other_segments` and the baseline crossing count per `repair_idx` out of `best_crossing_notch_candidate` / `best_pair_priority_crossing_candidate`. Build them once per rescan; any accepted change already breaks out of the rescan, so the cache is valid for the whole rescan. If `baseline_crossings(repair_idx)==0`, skip every `fixed_idx` for that `repair_idx`, since the function returns `None` regardless of `fixed_idx`. | Only `.0` (an integer count) of `edge_crossings_with_existing` is used at these call sites |
| N2 | H1, H2 | Bounding-box prefilter per route pair before the kf×kr `orthogonal_crossing` loop | `orthogonal_crossing` needs strict interior overlap with `EPS = 1e-3`, so disjoint boxes (with a margin ≥ 1e-3) can never cross |
| N3 | H1-H5, H7, H9 | Prune segment pairs whose boxes are disjoint by more than a margin before calling `segments_intersect` / `collinear_overlap_length`, either via a uniform-grid or x-sorted index, or a plain per-segment box check | A pruned pair contributes `false` / exactly `+0.0`. `segments_intersect` tolerances are absolute (`GEOM_EPS = 1e-6`, `geometry.rs:6`). The collinear test uses `|cross| ≤ 1e-6` with segment length ≥ 1e-3, which bounds the perpendicular gap to ≤ 1e-3, so a margin of ≥ 1e-2 is safe. Adding `+0.0` to an f32 sum that starts at `+0.0` never changes it. Surviving terms must be added **in the original order**, so iterate surviving indices in ascending order and never re-sort |
| N4 | H4 | Prefilter `path_existing_proximity_penalty` by box gap > `clearance` + margin | Such pairs fail `dist < clearance` and add nothing; same ordering rule as N3 |
| N5 | H5, H9 | Replace per-edge `collect_other_flowchart_segments` with one flat segment array plus an owner index range, and pass "all except my range" as two slices (`[..start]`, `[end..]`) | Iteration order is identical. Needs `edge_crossings_with_existing` and `route_edge_with_avoidance` to accept two slices or an iterator, which is a signature change |
| N6 | H6 | Use `geometry::segment_intersects_rect_bounds(a, b, (x, y, w, h))` directly and drop the `node.id.clone()` / throwaway `Obstacle`. In `first_non_endpoint_node_hit`, allocate the id only on a hit, building the merged id string exactly as today. Precompute the filtered visible-node rect list once per pass | Same predicate on the same values |
| N7 | H8 | Compute `effective_edge_endpoint_layouts` once per edge per `build_routed_edges` (`Vec<Option<(NodeLayout, NodeLayout)>>`) and pass references | `nodes` and `subgraphs` are immutable during routing. Inside the global/negotiation passes it is still immutable input |
| N8 | H10 | Cache the coarse fallback grid once per `build_routed_edges` | A deterministic function of constant inputs |
| N9 | H4 | Hoist the per-obstacle "skip endpoint / member" filter (string compares plus `HashSet<String>::contains`) out of the segment × candidate loops: build the filtered obstacle list once per edge, before candidates are generated. Cache `path_length` / `path_bend_count` per candidate | Pure functions of the same inputs, and the summation order is unchanged (lengths are computed once instead of twice) |
| N10 | H12 | Incremental occupancy: one global `EdgeOccupancy`, then subtract and re-add the edge's own path | Neutral only if the integer `u16` weights and their saturation behave exactly as a fresh rebuild. Must be proven; otherwise treat it as output-changing |

**Output-changing:** each must be listed and reviewed per snapshot diff.

| Id | Change | Effect |
|---|---|---|
| C1 | H1: continue scanning from the successful pair (or use a worklist) instead of restarting at (0,0) after each repair | A different repair order gives different routes |
| C2 | H1/H2: lower `repair_budget` above an edge-count threshold, or skip the pair-priority pass for E > N | Fewer crossings are repaired |
| C3 | H3: fewer sweeps or deltas, or skip perimeter candidates for large E | Changed routes |
| C4 | H4: use `fast_route` in the main loop for the Linear tier, or cut the offset fan (13 → fewer) / channel candidates | Changed routes |
| C5 | H5: limit the 16 side pairs to the current + primary + balanced pairs | Changed repairs |
| C6 | A spatial index that re-orders float accumulation (`overlap` sums) | Last-ulp changes that can flip `+0.05` / `+0.03` threshold comparisons (`path_cleanup.rs:140`, `1812`) |
| C7 | Tier-threshold tuning in `flowchart_routing_performance_profile` (e.g. global passes for Bounded/Linear) | Changes which passes run |

**Suggested sequencing for the speed-up step:**
1. N6 + N7 (trivial, neutral).
2. N1 + N2 (likely the largest win, neutral).
3. N3 / N4 / N5 (neutral, with the ordering proof).
4. Re-measure, and only then consider C1-C7.

### 4.4 Fixtures, benches and how to reproduce (commands only; not run)

- **Bench harness:** `benches/renderer.rs`. Criterion runs only with `MMDR_RUN_CRITERION_BENCHES=1`; otherwise `main()` smoke-validates the 40_80 and 60_180 inputs (721). The `[[bench]] renderer` target requires feature `benchmark` (`Cargo.toml:111-114`). Groups: `layout_edge_routing` (default config) and `layout_edge_routing_grid_modes/{grid,heuristic}`, each with `dense_40_80`, `dense_60_180` and `dense_80_320`.
- **Baselines:** `benches/baselines/m0-dense-arm64-Darwin.json` (dense) and `m0-arm64-Darwin.json` (fast groups).
- **Script:** `scripts/bench_baseline.py`. Its default filter `^(parse|layout|render_svg|end_to_end)/` excludes the dense groups. It uses 30 samples, 1 s warm-up and 3 s measurement, and results are advisory (±25 % run to run on a laptop).
- **There is no checked-in 80/320 fixture.** The closest corpus fixtures are:
  - `benches/fixtures/flowchart_large.mmd` (420 lines, about 199 edges, Bounded/Linear boundary), which is in the compare_renders and snapshot corpus;
  - `flowchart_mega_*.mmd` (16-36 edges) and `expanded/flowchart_bipartite_dense.mmd`;
  - `tests/fixtures/layout_regressions/flowchart_dense.mmd` (16 lines; used by mod.rs tests 2320-2384).
- **No snapshot exercises the Linear tier (> 320 edges)**, so the snapshot gate cannot catch output changes on the 80/320 path. Before the speed-up work, render the three generated dense inputs once at the base commit and byte-compare after each optimisation. Keep them outside `CORPUS_DIRS` so the normal gate does not take 100 s or more.
- **Reproduce the 68 s figure:**
  ```sh
  # Criterion, single bench (harness default 10 samples => >= ~11 min)
  MMDR_RUN_CRITERION_BENCHES=1 cargo bench --locked --features benchmark --bench renderer -- 'layout_edge_routing/dense_80_320'
  # or compare against the M0 dense baseline (30 samples => ~35+ min)
  python3 scripts/bench_baseline.py compare --baseline benches/baselines/m0-dense-arm64-Darwin.json --filter 'layout_edge_routing/dense_80_320'
  ```
- **Single shot with a per-stage split** (faster, and shows whether layered placement or routing dominates):
  ```sh
  python3 - > /tmp/dense_80_320.mmd <<'EOF'
  nodes, extra = 80, 320
  out = ["flowchart LR"] + [f"  N{i}[Node {i}]" for i in range(nodes)]
  out += [f"  N{i} --> N{i+1}" for i in range(nodes - 1)]
  count = 0
  for i in range(nodes):
      for j in range(i + 2, nodes):
          if count >= extra: break
          out.append(f"  N{i} --> N{j}"); count += 1
      if count >= extra: break
  print("\n".join(out))
  EOF
  cargo build --release --locked -p mmdr
  ./target/release/mmdr -i /tmp/dense_80_320.mmd -o /tmp/dense_80_320.svg -e svg --timing
  # stderr JSON: layout_stage_us.{layered_layout_us, port_assignment_us, edge_routing_us, label_placement_us, total_us}
  # (crates/mmdr/src/cli.rs:300-312). edge_routing_us spans edge_pipeline.rs:2623-3139, i.e. H1-H11.
  ```
  `scripts/profile_summary.py` wraps the same `--timing` call across fixtures. For a function-level profile, use `samply record ./target/release/mmdr …` or `cargo flamegraph --bin mmdr -- …`.

---

## 5. Blockers / open points
- **M2 in flight** on `layout/mod.rs`, `c4.rs` and `text.rs`. Tasks 13-14 must start from the post-M2 base with re-derived ranges. The other 12 tasks touch none of the files M2 is editing; only the budget JSON is shared.
- No blocker for the split itself. Every file can drop below 1,000 lines without splitting a function.
- The speed-up step needs dense-input byte baselines (above), because the snapshot corpus has no graph over about 200 edges.
