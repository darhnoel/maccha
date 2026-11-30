# `unwrap` / `expect` audit

Library code (`src/`, outside `#[cfg(test)]`) may not call `unwrap()` or
`expect()` unless the call site says why it cannot fail.

**Scope.** The lint covers the `mermaidrs` library crate only, not `crates/mmdr`.

**The lint enforces this.** `src/lib.rs` has
`#![deny(clippy::unwrap_used, clippy::expect_used)]`, and `clippy.toml` sets
`allow-unwrap-in-tests` and `allow-expect-in-tests` so test code is exempt.
A new site needs `#[expect(clippy::unwrap_used, reason = "...")]` (or
`clippy::expect_used`) on the smallest statement or item that holds it, with a
`reason` that names the code guaranteeing the invariant. CI runs clippy with
`-D warnings`, so an `#[expect]` whose call was later removed fails the build
as an unfulfilled expectation. Prefer removing the call (a `let ... else`, an
index after a length check, `map_or`) when that does not change output.

This replaces the 2026-04 audit, which covered the parser only. The table
below covers all of `src/` as of the M3 step 0 work. It was produced from the
clippy report, not from `grep`: 26 sites, of which 21 are kept and 5 removed.

## Kept (`#[expect]`)

| Site | Invariant and the code that guarantees it |
| --- | --- |
| `src/parser/flowchart.rs:27` `HEADER_RE` | Constant regex literal. It does not depend on user input; a syntax error would panic on first use in any parser test. |
| `src/parser/flowchart.rs:33` `SUBGRAPH_RE` | Same. |
| `src/parser/graph_syntax.rs:11` `PIPE_LABEL_RE` | Same. |
| `src/parser/graph_syntax.rs:22` `QUOTED_LABEL_ARROW_RE` | Same. |
| `src/parser/graph_syntax.rs:33` `LABEL_ARROW_RE` | Same. |
| `src/parser/graph_syntax.rs:44` `COMPACT_DOTTED_LABEL_ARROW_RE` | Same. |
| `src/parser/graph_syntax.rs:55` `ARROW_RE` | Same. |
| `src/parser/mod.rs:57` `INIT_RE` | Same. |
| `src/parser/mod.rs:64` `ARROW_TOKEN_RE` | Same. |
| `src/render/png.rs:27` `Size::from_wh(800.0, 600.0)` | `from_wh` returns `None` only for a non-positive or non-finite side; both literals are positive and finite. |
| `src/layout/ranking/mod.rs:243` `max_by(..).expect` | `degrees` has one entry per node of `active`, and the enclosing `while !active.is_empty()` guarantees at least one. |
| `src/layout/sequence/rows.rs:34` `nodes.get(id)` | `id` comes from `collect_sequence_participants` (the `graph.nodes` keys plus `sequence_participants`). `normalize_graph_for_layout`, which `compute_layout_with_metrics` runs before `compute_sequence_layout`, inserts every `sequence_participants` entry into `graph.nodes`. |
| `src/layout/sequence/rows.rs:64` `nodes.get(id)` | Same participants as above. |
| `src/layout/sequence/rows.rs:243` `nodes.get(&edge.from)` | `normalize_graph_for_layout` inserts every edge endpoint into `graph.nodes`; `collect_sequence_participants` lists every `graph.nodes` key; `place_sequence_participant_nodes` inserts one `state.nodes` entry per participant. |
| `src/layout/sequence/rows.rs:248` `nodes.get(&edge.to)` | Same. |
| `src/layout/mindmap/tidy.rs:124` `el.unwrap()` in `set_left_thread` | `first` was walked by `first_walk`; its closing `set_extremes` sets `el` to `Some` for a leaf and copies a walked child's `el` otherwise. `set_left_thread` only assigns another node's `Some` `el`. |
| `src/layout/mindmap/tidy.rs:141` `er.unwrap()` in `set_right_thread` | `cur` was walked before `separate` ran; same induction on `er`. |
| `src/layout/mindmap/tidy.rs:162` `ih_stack.last().unwrap()` | The stack is never empty: `first_walk` seeds it and pushes after each `separate`. Its oldest entry holds the deepest bottom of the forest, because `set_left_thread` and `set_right_thread` re-point `el`/`er` at the deeper side and `bottom` strictly increases from parent to child: `build` (in `tidy.rs`) gives each child `y = depth_y + tt_h`, where `tt_h = width + horizontal_gap`, so a child starts at its parent's bottom and ends below it. The strict `bottom(srv) > low_y` pop therefore never removes it. This is the least local invariant here; `tests/robustness_suite.rs::mindmap_tidy_layouts_never_panic` exercises it with 3000 generated trees. |
| `src/layout/mindmap/tidy.rs:174` `ih_stack.last().unwrap()` | The stack was non-empty at the top of the iteration and the only pop since cannot remove its oldest entry (see the previous row). |
| `src/layout/mindmap/tidy.rs:226` `el.unwrap()` in `first_walk` | `first_walk(arena, first)` just ran; its closing `set_extremes` leaves `el` `Some`. |
| `src/layout/mindmap/tidy.rs:236` `er.unwrap()` in `first_walk` | `first_walk(arena, child)` just ran; same. |

## Removed

| Site (before) | Replacement |
| --- | --- |
| `src/layout/invariants/quality.rs` `points.last().unwrap()` | `edge.points[edge.points.len() - 1]`; the `len() < 2` guard above already `continue`s. |
| `src/layout/mindmap/tidy.rs` `separate`: `sr.unwrap()`, `cl.unwrap()` (two sites) | Keep the child indices in `sr0` and `cl0` and use those before wrapping them in `Some`. |
| `src/parser/graph_syntax.rs` `parse_class_line`: `parts.last().expect(..)` | `parts[parts.len() - 1]`, after the existing `parts.len() < 3` return. |
| `src/text/resolve.rs` `find_face`: `db.face(id).expect(..)` | The `min_by_key` key is now `db.face(id).map(..)`. Every `id` comes from `by_family_name`, which lists the same database, so the key is always `Some` and the ordering is unchanged. |

## Test code

`unwrap`/`expect` in `#[cfg(test)]` modules, `tests/`, `benches/`, `examples/`
and doc-comment examples is allowed and not tracked here.
