# M3a – Element identity in the SVG: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every node, edge, edge label, cluster and label that mermaidrs draws, in all 23 diagram types, is wrapped in an SVG `<g>`. Each wrapper carries a stable Mermaid-derived ID, and nothing else in the output changes.

**Architecture:**
- **One tag writer.** A small `render::element` module opens and closes the wrapper groups and keeps generated `id`s unique per document.
- **One ID module.** An `element_ids` module computes the stable IDs from the parsed IR: duplicates get `#n`, edges are `A->B#n`, and explicit Mermaid 11 edge IDs are used when given.
- **Renderers call both.** Each renderer calls the writer around what it already draws, without reordering any paint.
- **A gate proves nothing else changed.** A normalizer strips exactly those wrappers. Every SVG must then equal tag `m3-step0` byte for byte, and every PNG must be byte-identical with no stripping.

**Tech Stack:** Rust 2024; Python 3 stdlib for scripts.

**Spec:** docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md §6.3 "Addressable elements" (kinds, the per-diagram table, ID rules, SVG structure, multi-pass elements, invariants 4–5) and §6.5 gate 1 ("the M3 diff is checked by a normalizer that strips the new wrappers and must then match M2 exactly").

**Scope.** This plan is M3a. The rest of the spec's M3 comes in later plans, built on M3a's tags:
- **M3b:** `SceneElement` (spans, bbox, centerlines), invariants 1–3, `serde`.
- **M3c:** `TextMode::Runs`.
- **M3d:** `libm`, the WebAssembly build and the determinism gate.
- **M3e:** the first crates.io release.

## Global Constraints

**Wrapper format.** The wrapper is exactly:

```xml
<g id="mmdr-<kind>-<escaped>" data-mmdr-id="<raw, XML-escaped>" data-mmdr-kind="<kind>"[ data-mmdr-source="…" data-mmdr-target="…"][ data-mmdr-parent="…"][ data-index="<n>"]>…</g>
```

- `<kind>` is one of `node`, `edge`, `edge_label`, `cluster`, `label`, `decoration`.
- In `data-mmdr-*` values, the XML characters `&`, `<`, `>` and `"` are written as `&amp;`, `&lt;`, `&gt;` and `&quot;`. Nothing else is escaped.
- Attribute order is fixed as written. Write nothing between attributes but single spaces.

**ID rules (spec §6.3, verbatim):**
- A node's ID is its Mermaid ID (`B` in `B[Text]`). For diagrams without explicit IDs, it is the source label.
- **Duplicates:** the first occurrence has no suffix, the second is `#1`, the third `#2`, in source order.
- An edge's ID is its explicit Mermaid 11 edge ID when given (`A e1@--> B`). Otherwise it is `A->B`, with duplicates `A->B#1`, … in source order.
- An edge label's ID is `<edge-id>/label`, `/start-label` or `/end-label`.
- A cluster's ID is the subgraph ID, or its title, with `#n` for duplicates.
- A sequence message uses the `A->B#n` scheme.

**The `id` attribute.**
- It is `mmdr-<kind>-` followed by the raw ID with every character outside `[A-Za-z0-9_-]` written as `.HH` (UTF-8 bytes in uppercase hex, e.g. `>` is `.3E`). This makes it lossless and valid as an XML ID.
- It is unique per document. A repeat of the same element (a multi-pass element) appends `/part-N` as `.2Fpart-N`, with N counting from 2.

**What must not change.**
- No existing byte of output changes. Wrappers only *surround* existing markup; existing `id`, `class` and `data-*` attributes (e.g. `id="edge-0"`) stay as they are. The old index lives on as `data-index` on edge wrappers.
- Paint order never changes.
- Clusters are their own `<g>` (frame plus title). They never wrap their members; membership is `data-mmdr-parent`.
- Shared `<defs>` (markers, gradients, clip paths, symbols) are never wrapped.
- Anything drawn that is not a named element (backgrounds, grids, axes, legends) is wrapped with kind `decoration` only when a renderer already groups it. Otherwise it stays unwrapped. M3b synthesizes `_decoration/n` in the scene.

**The gate.** These must hold at the end of every task:
- **Stripped SVG equals the base.** `python3 scripts/compare_renders.py --base m3-step0 --strip-element-groups` prints `293 fixtures, 0 differences`.
- **PNG equals the base, unstripped.** `python3 scripts/compare_renders.py --base m3-step0 --format png` prints `293 fixtures, 0 differences`.
- **Render golden.** `MERMAIDRS_RENDER_GOLDEN=check` compares stripped output against goldens recorded at `m3-step0` and reports all 10,255 identical.

**Snapshots.** `tests/snapshots` is re-recorded only for the diagram kinds a task tags. `scripts/check_element_wrappers.py --base m3-step0` must pass: for every snapshot, stripped(current) equals the base's bytes.

**Repo limits:**
- Files ≤ 1000 lines (`scripts/check_file_sizes.py`). Functions ≤ 200 lines (`scripts/check_fn_sizes.py`). No glob imports in `src/layout` outside `tests.rs`.
- The public API stays the 44 names in `scripts/public_api.txt`; M3a adds nothing public.

**Commits:** branch `m3a-ids` from `master` (tag `m3-step0`), one commit per task. Message trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push.

## Review Focus

1. **Labels with XML or ID-breaking characters.** A label containing `"`, `<`, `&`, `/`, `#`, `.`, a space or Khmer produces a well-formed SVG whose `data-mmdr-id` round-trips the raw text. Its `id` is unique and valid. Tested in Task 1 (`escape_round_trips_and_ids_are_unique`) and Task 7 (the invariant test parses every fixture's SVG).
2. **Duplicate labels in label-ID diagrams.** Two pie slices or two gantt tasks with the same name get `X` and `X#1` in source order. Tested in Task 2 (`duplicate_labels_get_hash_suffix_in_source_order`).
3. **Explicit edge IDs.** `A e1@--> B` gives the edge ID `e1`. `A-->B` and `A e1@-->B` together give `e1` and `A->B`, with no `#1`, because the explicit one does not count toward the pair's duplicates. The old syntax without `@` parses exactly as before. Tested in Task 2.
4. **Multi-pass sequence participants.** A participant drawn in three passes gets three wrappers with the same `data-mmdr-id` and ids `…`, `….2Fpart-2`, `….2Fpart-3`. Tested in Task 4.
5. **No silent miss.** Every node and edge of the parsed diagram appears in exactly one wrapper (or one set of `/part-N` wrappers), unless it is hidden. Tested on every fixture in Task 7.

---

### Task 1: Tag writer, stripper, and the gate

**Files:**
- Create: `src/render/element.rs`:
  - `pub(crate) enum ElementKind { Node, Edge, EdgeLabel, Cluster, Label, Decoration }` with `fn as_str(&self) -> &'static str`;
  - `pub(crate) struct ElementTag<'a> { kind, id: &'a str, source: Option<&'a str>, target: Option<&'a str>, parent: Option<&'a str>, index: Option<usize> }`;
  - `pub(crate) struct ElementWriter { seen: HashMap<(ElementKind, String), u32> }` with `fn open(&mut self, svg: &mut String, tag: &ElementTag)` and `fn close(svg: &mut String)`;
  - `pub(crate) fn escape_id(raw: &str) -> String`.
- Create: `scripts/element_groups.py`: `strip(svg: str) -> str` removes every `<g …data-mmdr-kind=…>` open tag and its matching `</g>` with a tag stack (no XML re-serialization; every other byte is kept).
- Create: `scripts/check_element_wrappers.py`: `--base <ref>`; for each `tests/snapshots/*.snap`, the stripped current file must equal `git show <ref>:<path>`. Exit 0 / 1 / 2.
- Modify: `scripts/compare_renders.py`: add `--strip-element-groups` (apply `strip` to both sides) and `--format svg|png` (default `svg`; `png` compares PNG bytes, never stripped).
- Modify: `tests/render_golden.rs`: in check mode, strip the head output with a Rust port of the same algorithm in `tests/common/element_groups.rs` before comparing.
- Create: `tests/element_groups_vectors.txt`, shared test vectors (input SVG / stripped SVG pairs) used by both the Python and the Rust strip tests.
- Modify: `.github/workflows/ci.yml` and `scripts/check_repo.py`: add the step `python3 scripts/check_element_wrappers.py --base m3-step0` (CI needs `fetch-depth: 0` or a tag fetch for that job).
- Test: `src/render/element.rs` inline tests; `scripts/tests/test_element_groups.py`; `scripts/tests/test_check_element_wrappers.py`.

**Interfaces:**
- Produces: `ElementWriter::open/close`, `escape_id`, `ElementKind`, `ElementTag`; `strip()` in Python and Rust; the two `compare_renders` flags.
- Produces: the record step. Before any renderer changes, re-record the render goldens at `m3-step0` with `MERMAIDRS_RENDER_GOLDEN=record` (into `target/m3a/render-golden/`; document the path).

- [ ] **Step 1: Write the failing tests.**
  - `escape_round_trips_and_ids_are_unique`: `escape_id("A->B#1")` gives exactly `"A-.3EB.231"`, and `escape_id("a.b")` gives `"a.2Eb"`, because `.` is the escape character and is itself escaped. `escape_id("សួស្តី")` uses only `[A-Za-z0-9_.-]`. Two `open` calls with the same `(Edge, "A->B")` give ids `mmdr-edge-A-.3EB` and `mmdr-edge-A-.3EB.2Fpart-2`.
  - `open_writes_exact_attribute_order`: with all optional fields set, assert the exact string `<g id="mmdr-edge-A-.3EB" data-mmdr-id="A-&gt;B" data-mmdr-kind="edge" data-mmdr-source="A" data-mmdr-target="B" data-mmdr-parent="S" data-index="3">`.
  - Python `test_strip_removes_only_wrappers`: nested plain `<g>` inside a wrapper survive; a wrapper inside a wrapper is removed; bytes outside are identical. Load `tests/element_groups_vectors.txt`.
  - Rust `strip_matches_python_vectors`: the same vectors file.
  - `test_check_element_wrappers_reports_a_changed_byte`: in a temp git repo, a snapshot that differs after stripping exits 1 and names the file.
- [ ] **Step 2:** run them and see each fail: `cargo test --locked -p mermaidrs --lib render::element` and `python3 -m unittest discover -s scripts/tests`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the gate on the unchanged renderers.** All three gate commands print 0 differences. `python3 scripts/check_element_wrappers.py --base m3-step0` passes. `cargo clippy --workspace --all-targets --all-features -- -D warnings` is clean.
- [ ] **Step 5: Commit.** `feat(render): element tag writer and the strip-wrappers gate`

### Task 2: Stable element IDs, and explicit edge IDs in the flowchart parser

**Files:**
- Modify: `src/ir.rs`: add `pub id: Option<String>` to `Edge`, `None` everywhere today.
- Modify: the flowchart edge parser (find it with `rg -n "fn parse_edge|edge_re|ARROW" src/parser/flowchart.rs src/parser/graph_syntax.rs`): accept `<from> <id>@<arrow> <to>` as Mermaid 11 does. `<id>` is `[A-Za-z0-9_-]+` written directly before `@` and the arrow, and it is stored in `Edge.id`. Do not parse `e1@{ … }` metadata lines in this task; they keep today's behaviour.
- Create: `src/element_ids.rs` (private module): `pub(crate) struct ElementIds { nodes: HashMap<String, String>, edges: Vec<String>, clusters: Vec<String> }` with `pub(crate) fn for_graph(graph: &Graph) -> ElementIds`.
  - `edges[i]` is edge i's ID.
  - Node IDs come from `graph.nodes` keys, except for the label-ID kinds, where the ID is the label with `#n` in source order.
  - **Label-ID kinds:** Pie, Gantt (tasks without an ID), Timeline, Journey, Mindmap, Kanban (if the IR has no item ID), Treemap, Radar, XYChart, Quadrant, Packet, Sankey. For each kind, look at the parser and IR first; where the syntax has real IDs, use them. Record each decision in the Task 7 table.
- Test: `src/element_ids.rs` inline; `src/parser/flowchart.rs` (or its tests file).

**Interfaces:**
- Consumes: nothing from Task 1.
- Produces: `ElementIds::for_graph`, `Edge.id`. Renderers in Tasks 3–6 look IDs up from here; they never invent IDs.

- [ ] **Step 1: Write the failing tests.**
  - `explicit_edge_id_is_used`: parsing `flowchart LR\nA e1@--> B\nA --> B` gives edge IDs `["e1", "A->B"]`.
  - `duplicate_pair_edges_get_hash_suffix`: `A-->B; A-->B; A-->B` gives `["A->B", "A->B#1", "A->B#2"]`.
  - `duplicate_labels_get_hash_suffix_in_source_order`: `pie\n"X": 1\n"Y": 2\n"X": 3` gives node IDs `X`, `Y`, `X#1`, in slice order.
  - `edge_syntax_without_id_is_unchanged`: for every `tests/fixtures/**/*flowchart*.mmd`, the parsed `Graph` equals the one at `m3-step0`, compared with `Debug` output and ignoring the new `Edge.id` (always `None` there).
- [ ] **Step 2:** run and see them fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** The gate (all three outputs 0 differences; no renderer changed), workspace tests and clippy.
- [ ] **Step 5: Commit.** `feat(ids): stable element IDs; Mermaid 11 explicit edge IDs`

### Task 3: Tag the generic graph renderer

**Diagram kinds:** Flowchart, Class, State, Er, Block, Kanban, Packet, Mindmap, Treemap, ZenUML: everything drawn by `draw_clusters`, `draw_graph_edges`, `draw_graph_nodes` and `draw_state_notes` in `src/render/graph/`. Sequence is Task 4.

**Files:**
- Modify: `src/render/graph/{clusters,edges,edges/labels,nodes,overlays,mod}.rs`.
- Modify: `tests/snapshots/*.snap`, re-recorded only for the kinds above.

- [ ] **Step 1: Write the failing test** `graph_kinds_tag_every_node_edge_and_cluster`. For one small fixture per kind, render the SVG, parse it with the Task 1 Rust tag scanner, and assert:
  - the set of `(kind, data-mmdr-id)` equals `ElementIds::for_graph`'s nodes, edges and clusters;
  - each edge wrapper has `data-mmdr-source`/`target` equal to its endpoints;
  - every edge label is `<edge-id>/label`.
  Run it and see it fail.
- [ ] **Step 2: Implement.**
  - Node wrapper: around the node's shape and its label.
  - Edge wrapper: around the path. The label gets its own `edge_label` wrapper, after the edge's, in the order it is drawn today.
  - Cluster wrapper: around the frame and title only, with `data-mmdr-parent` set to the enclosing cluster.
  - State notes: kind `label`, ID `note/<n>`, recorded in Task 7's table.
- [ ] **Step 3: Gate.**
  - `--strip-element-groups` SVG: 0 differences.
  - PNG: 0 differences.
  - Render golden: stripped, identical.
  - Re-record the snapshots of these kinds only (`MERMAIDRS_SNAPSHOTS=update` on the listed files), then `check_element_wrappers.py --base m3-step0` must pass.
- [ ] **Step 4: Commit.** `feat(render): element wrappers for graph-family diagrams`

### Task 4: Tag sequence diagrams

**Files:** `src/render/graph/{edges.rs (draw_sequence_edges), nodes.rs (draw_sequence_actors), overlays.rs (draw_sequence_overlays)}`, and the sequence snapshots.

- [ ] **Step 1: Write the failing tests.**
  - `sequence_participant_parts_share_one_id`: a participant gets wrappers `mmdr-node-Alice`, `mmdr-node-Alice.2Fpart-2` and `…part-3` for lifeline, head and footbox. Each has `data-mmdr-id="Alice"`, in today's paint order.
  - `sequence_messages_use_pair_ids`: `A->>B: x; A->>B: y` gives `A->B` and `A->B#1`.
  - `sequence_frames_and_notes_are_tagged`: `loop`, `alt` and `opt` frames are `cluster`, with IDs as in Task 7's table. Notes are `label` `note/<n>`.
- [ ] **Step 2: Implement.** Never reorder passes.
- [ ] **Step 3: Gate** as in Task 3 Step 3, re-recording the sequence snapshots only.
- [ ] **Step 4: Commit.** `feat(render): element wrappers for sequence diagrams`

### Task 5: Tag the chart renderers

**Kinds:** Pie (slices: `node`; legend entries: `label`), Radar (series: `node`; axes and grid: `decoration`), XYChart (bars and points: `node` `<series>/<x>`; axes: `decoration`), Quadrant (points: `node`), Sankey (flow nodes: `node`; links: `edge` `A->B#n`). The files are `src/render/{pie,radar,xychart,quadrant,sankey}.rs`.

**The XYChart plot clip.** The plot area's shared `clipPath` stays where it is. Bars inside it are wrapped *inside* the clipped group, which is legal SVG. M3b's invariant 2 decides whether to move the clip per element.

- [ ] **Step 1: Write the failing test** `chart_kinds_tag_every_data_element`, one fixture per kind, asserting the IDs from `ElementIds`. Run it and see it fail.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Gate** as in Task 3 Step 3, re-recording these kinds' snapshots only.
- [ ] **Step 4: Commit.** `feat(render): element wrappers for chart diagrams`

### Task 6: Tag the remaining dedicated renderers

**Kinds:** Gantt (tasks: `node`; sections: `cluster`; dependencies: `edge`, if drawn), Timeline (events: `node`; sections: `cluster`), Journey (steps: `node`; sections: `cluster`), GitGraph (commits: `node` by commit ID; branch lines: `edge`), C4 (elements: `node`; boundaries: `cluster`; relations: `edge`), Architecture (services: `node`; groups: `cluster`; edges), Requirement (requirements and elements: `node`; relations: `edge`), Error (the whole message: `decoration`). The files are `src/render/{gantt,timeline,journey,gitgraph,c4,architecture,requirement,error}.rs`.

- [ ] **Step 1: Write the failing test** `dedicated_kinds_tag_every_element`, one fixture per kind. Run it and see it fail.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Gate** as in Task 3 Step 3, re-recording these kinds' snapshots only.
- [ ] **Step 4: Commit.** `feat(render): element wrappers for timeline, C4, architecture, requirement and gitgraph diagrams`

### Task 7: `docs/elements.md` and the all-fixture invariant test

**Files:**
- Create: `docs/elements.md`: the public contract.
  - the wrapper format;
  - the escaping rule;
  - the ID rules;
  - the sequence renumbering note (the spec says inserting an earlier same-pair message renumbers the later ones, and this is accepted);
  - the full table for all 23 kinds (node / edge / edge label / cluster / label / decoration), with each Task 2–6 decision.
- Create: `tests/element_suite.rs`, with `every_fixture_has_unique_ids_and_tags_every_parsed_element`. For every fixture in `tests/fixtures`, `docs/comparison_sources`, `benches/fixtures` and `tests/i18n/fixtures`, it renders the SVG and asserts:
  - (a) the SVG is well-formed (use `roxmltree` as a dev-dependency; usvg already pulls it in, so `Cargo.lock` gains no new crate — check that);
  - (b) every `id` is unique;
  - (c) every `data-mmdr-kind` is one of the six kinds;
  - (d) the multiset of `(kind, data-mmdr-id)` covers `ElementIds::for_graph` exactly. Each node and edge appears once, or as one `/part-N` set.
- Modify: README "Good to know": one line linking `docs/elements.md`.

- [ ] **Step 1: Write the test.** Run it on Task 6's tree; it must pass. Then show it catches a miss: comment out one renderer's wrapper, see it fail, restore. Record both outputs in the report.
- [ ] **Step 2: Write `docs/elements.md`.**
- [ ] **Step 3: Run the full gate plus everything.** Workspace tests, doc tests, no-default lib tests, clippy (both), fmt, `check_public_api.py` (still 44 names), the size checks, the script unittests, and `check_element_wrappers.py`.
- [ ] **Step 4: Commit.** `docs: element ID contract (docs/elements.md); invariant test over every fixture`

## Self-review (done while writing)

- **Spec coverage, §6.3:**
  - Kinds: Task 1.
  - Per-diagram table: Tasks 3–6, then Task 7's `docs/elements.md`.
  - ID rules and duplicates: Task 2.
  - Explicit edge IDs: Task 2.
  - Edge label IDs: Task 3.
  - Cluster IDs: Tasks 2–3.
  - SVG `id` / `data-*` and lossless escaping: Task 1.
  - `data-index`: Task 1 / Task 3.
  - No cluster nesting: Task 3.
  - Multi-pass `/part-N`: Tasks 1 and 4.
  - Invariants 4–5 (unique IDs, every element once): Task 7.
- **Spec coverage, §6.5 gate 1** (strip wrappers equals the base): Task 1, then checked in every task.
- **Deferred to M3b–M3e:**
  - `SceneElement`, spans, bbox, centerlines;
  - invariants 1–3;
  - `TextMode::Runs`;
  - `serde`;
  - `libm`, WebAssembly and determinism;
  - the crates.io release.
- **The base is `m3-step0`, not `m2`.** All M2.5 and step-0 output equals `m2`, so this is the same check the spec names.
- **Left to the implementer:**
  - the exact Rust names of local helpers;
  - which IR field holds each label-ID kind's label (Task 2 records it).
