# CSS styling (mermaid.js class names + `themeCSS`): Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** CSS written for mermaid.js 11 restyles a maccha diagram: the SVG carries mermaid's class names, `themeCSS` is emitted as a scoped `<style>` block, and a diagram rendered without CSS looks exactly as it does today.

**Architecture:**
- **Finish M3a's wrappers, with classes.** Every node, edge, edge label and cluster gets the M3a wrapper `<g>` (branch `m3a-ids`, Tasks 1–2 done). The wrapper also carries mermaid's group class (`node default`, `cluster`, `edgeLabel`).
- **Mermaid's classes on inner elements.** Where mermaid puts a class on the shape itself (`flowchart-link` on an edge path, `actor` on a sequence box), the same class goes on our counterpart element.
- **`themeCSS` as a scoped `<style>` block.** A small pure module prefixes every selector with a per-CSS scope class, as mermaid.js prefixes with `#<svg id>`.
- **Everything is additive.** Wrappers, `class` attributes and `!important` style attributes are only added. A normalizer strips exactly those three; the result must equal the base byte for byte, and every PNG must be identical unstripped.

**Tech Stack:** Rust 2024; Python 3 stdlib for scripts; mermaid-cli 11.12.0 (`node_modules/.bin/mmdc`) as a reference only, never in CI.

**Spec:**
- `docs/TODO.md`, section "CSS styling parity with mermaid.js" (the finding and the agreed plan).
- `docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md` §6.3 and §6.5 gate 1 (wrappers).
- `docs/superpowers/plans/2026-11-30-m3a-element-identity.md` (on the branch). Its Tasks 3–7 are executed here as Tasks 2–5 and 9, each with the additions below. Its Global Constraints still bind, except where this plan says otherwise.

**Facts measured on 2026-11-30 with mermaid-cli 11.12.0 driving mermaid.js 11.16.0** (the reason for each rule below):
- Mermaid scopes all CSS, `themeCSS` included, under the root: `#my-svg .node rect{stroke-width:9px;}`.
- A flowchart node is `<g class="node default hot" id="…"><rect class="basic label-container"/><g class="label">…`. An edge is a bare `<path class="edge-thickness-normal edge-pattern-solid flowchart-link">`. `.edgePath` is no longer written.
- `classDef hot fill:#f96` becomes `.hot>*{fill:…!important}`; `style A fill:#bbf` becomes `style="fill:#bbf !important"`. So user styles beat `themeCSS`.
- Class names differ per diagram type. Sequence, pie, gantt and radar put classes straight on shapes (`rect.actor`, `line.messageLine0`, `path.pieCircle`, `rect.task`) and have no `node` group.
- Root classes exist for six types only: `flowchart`, `classDiagram`, `statediagram`, `erDiagram`, `mindmapDiagram`, `requirementDiagram`.
- resvg/usvg 0.50 applies `<style>` blocks and honours `!important` (`usvg/src/parser/svgtree/parse.rs`). It supports type, class, id, attribute, descendant and child selectors, not `:not()` or `:hover`.
- Our SVG today: classes `edgePath`, `edgeLabel`, `edgeLabel sequenceEdgeLabel`, `node` and `link` (sankey), `architecture-*`, `person-man`, `commit-*`. No `<style>` except the error page. No `!important` anywhere in `tests/snapshots`.

## Global Constraints

**Additive only.** No existing byte of output is removed or reordered. The only additions are:
1. M3a wrapper `<g>`s (format in the M3a plan), now with an optional last attribute ` class="…"`.
2. `class` attributes on existing elements. An existing `class` value is kept as the prefix; new tokens are appended after one space.
3. One attribute ` style="<prop>:<value> !important;<prop>:<value> !important"` on an element whose presentation attributes include a user-specified property (Task 6). The presentation attributes stay.
4. Only when `themeCSS` is non-empty: one `<style>` element as the first child of `<svg>`, and the scope token appended to the root `class`.

**Which mermaid classes are mirrored.**
- A class is mirrored when our SVG has an element with the same role. It goes on that element, or on the wrapper when mermaid's element is the group around shape and label.
- No element is added only to carry a class. Mermaid's layer groups (`root`, `nodes`, `edgePaths`, `edgeLabels`, `clusters`) are not mirrored.
- Tokens are copied verbatim from `tests/css/mermaid-11.16.0-classes.txt` (Task 1). Repeated tokens are written once. The tokens `undefined` and `__APA__` are mermaid bugs and are never written.
- Numbered tokens (`section-0`, `task1`, `messageLine0`) are written only when the numbering rule is confirmed by a second source in `tests/css/mermaid/`. Otherwise the token is left out and `docs/css.md` says so.
- Every decision is one row in `docs/css.md` (kind, our element, classes). Renderers write what the table says.

**Class attribute values.** `&`, `<`, `>` and `"` are written as `&amp;`, `&lt;`, `&gt;`, `&quot;`. A user `classDef` name is written only if it matches `[A-Za-z_][A-Za-z0-9_-]*`; any other name is skipped.

**Precedence** (lowest first), as in mermaid.js: presentation attributes, `themeCSS`, user styles (`classDef`, `class`, `:::`, `style`, `linkStyle`).

**`themeCSS`.**
- It lives in `Theme::theme_css: Option<String>` (`#[serde(default)]`), set from the top-level `themeCSS` key of the config JSON and of an `%%{init}%%` directive or frontmatter config.
- Config `themeCSS` is trusted. Unbalanced braces are a config error: `themeCSS has unbalanced braces`.
- Directive `themeCSS` is untrusted. It is dropped whole, and the diagram still renders, when it contains `<`, `>`, `url(` or `@import` (ASCII case-insensitive), or has unbalanced braces.
- Scope token: `mmdr-css-` plus 8 lowercase hex digits of the 32-bit FNV-1a hash of the CSS bytes.
- Written as `<style>` + scoped CSS with `&`, `<`, `>` escaped as `&amp;`, `&lt;`, `&gt;` + `</style>`.
- Layout never reads CSS. `docs/css.md` states that font, size and padding changes do not re-layout and that text colour is `fill`, not `color`.

**The gate.** It must hold at the end of every task. `N` and `M` are the counts printed in Task 0 and recorded in the ledger.
- `python3 scripts/compare_renders.py --base css-base --strip-element-groups --strip-css-hooks` prints `N fixtures, 0 differences`.
- `python3 scripts/compare_renders.py --base css-base --format png` prints `N fixtures, 0 differences`.
- `MACCHA_RENDER_GOLDEN=check` (goldens recorded at `css-base`, head output stripped the same way) reports all `M` identical.
- `python3 scripts/check_element_wrappers.py --base css-base` passes.

**Snapshots.** `tests/snapshots` is re-recorded only for the diagram kinds a task touches, never in bulk.

**Repo limits.** Files ≤ 1000 lines, functions ≤ 200 lines (`scripts/check_file_sizes.py`, `scripts/check_fn_sizes.py`). The public API stays the 47 names in `scripts/public_api.txt`. `#![deny(clippy::unwrap_used, clippy::expect_used)]` holds. No new crate in `Cargo.lock`.

**Commits.** Branch `m3a-ids`, one commit per task, trailer `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`. Never push; never touch `upstream`.

## Review Focus

1. **CSS with markup characters.** Config `themeCSS` of `.a>.b{fill:red}/* </style><script> & */` gives a well-formed SVG whose style text round-trips. Tested in Task 8 (`theme_css_is_escaped_and_round_trips`).
2. **CSS the scoper must not mangle.** Selector lists, `@media`, `@keyframes`, comments and strings that contain `{`, `}` or `,`. Tested in Task 7 (`scope_css_vectors`).
3. **Untrusted directive CSS.** `%%{init: {"themeCSS": "@import url(http://x)"}}%%` renders the diagram with no `<style>`. Tested in Task 8 (`directive_theme_css_is_dropped_when_unsafe`).
4. **Hostile classDef names.** `classDef a"b fill:red` and `classDef 9x fill:red` never reach a `class` attribute, and the SVG stays well-formed. Tested in Task 2 (`classdef_names_outside_the_identifier_grammar_are_skipped`).
5. **CSS the PNG renderer cannot parse.** `themeCSS` of `.node:hover rect{fill:red}.node rect{fill:#000000}` still gives a PNG, and the second rule applies. Tested in Task 8 (`png_ignores_unsupported_selectors`).

---

### Task 0: Resume the branch on today's master

**Files:** every file of commits `727aa5e`, `76fb660`, `34948d8` on `m3a-ids`; `docs/superpowers/plans/2026-11-30-m3a-element-identity.md`.

- [ ] **Step 1:** `git tag css-base master` (local tag), then `git rebase master m3a-ids`. Resolve the rename: crate `mermaidrs` → `maccha`, `MERMAIDRS_` → `MACCHA_`, `-p mermaidrs` → `-p maccha`, 44 public names → 47.
- [ ] **Step 2:** Replace `m3-step0` with `css-base` in the scripts, the CI step, `scripts/check_repo.py` and the M3a plan. Add this plan file to the branch.
- [ ] **Step 3:** Record the render goldens at `css-base` into `target/m3a/render-golden/` (`MACCHA_RENDER_GOLDEN=record` in a `css-base` worktree).
- [ ] **Step 4:** Run the M3a gate (the three commands of the M3a plan, base `css-base`), `cargo test --workspace --locked`, both clippy runs, `cargo fmt --check`, `python3 -m unittest discover -s scripts/tests`, `python3 scripts/check_repo.py`, `python3 scripts/check_public_api.py`. Expected: 0 differences, all green. Write `N` and `M` to the ledger.
- [ ] **Step 5:** Commit: `chore: rebase M3a onto maccha; gate base is css-base`.

The task review of this task is the deferred review of M3a Tasks 1–2 (ledger ruling P-DEFER-REVIEW): its package is `css-base..HEAD`.

### Task 1: Writer and gate learn about classes; the mermaid class inventory

**Files:**
- Modify: `src/render/element.rs`: `ElementTag` gains `class: Option<&'a str>`, written last as ` class="<escaped>"`.
- Modify: `scripts/element_groups.py` and `tests/common/element_groups.rs`: add `strip_css_hooks(svg) -> str`. It removes every ` class="…"` attribute, and every ` style="…"` attribute whose value contains `!important`. Extend `tests/element_groups_vectors.txt` with pairs for both.
- Modify: `scripts/compare_renders.py`: flag `--strip-css-hooks`. Before stripping it also checks, per fixture, that the multiset of class tokens of the base is contained in that of the head (after removing wrappers); a lost token is a difference named `class token lost: <token>`.
- Modify: `scripts/check_element_wrappers.py` and `tests/render_golden.rs`: always apply `strip_css_hooks` after `strip`, to both sides.
- Create: `scripts/mermaid_classes.py`: `extract(svg: str) -> list[tuple[str, str]]` returns sorted unique `(tag, class value)` pairs; `main` runs `mmdc` (`--mmdc PATH`, `--puppeteer-config PATH`) over `tests/css/mermaid/*.mmd` and writes `tests/css/mermaid-11.16.0-classes.txt`, one line `kind<TAB>tag<TAB>classes`.
- Create: `tests/css/mermaid/<kind>.mmd`, one source that mermaid-cli 11.12.0 accepts for each of our 23 kinds except ZenUML (not in mermaid-cli), plus `flowchart2.mmd`, `sequence2.mmd`, `gantt2.mmd`, `journey2.mmd`, `mindmap2.mmd` as second sources for numbered tokens. Start from `benches/fixtures/<kind>_medium.mmd`; XY chart needs `x-axis [a, b]` and treemap needs `treemap-beta` syntax mermaid accepts.
- Create: `tests/css/mermaid-11.16.0-classes.txt` (generated, committed).
- Create: `docs/css.md` with the title, the mirroring rules from Global Constraints, and an empty table `| Diagram | Our element | Classes |`.
- Test: `src/render/element.rs` inline; `scripts/tests/test_element_groups.py`; `scripts/tests/test_compare_renders.py`; `scripts/tests/test_mermaid_classes.py`.

**Interfaces:**
- Produces: `ElementTag.class`; `strip_css_hooks` (Python and Rust); `--strip-css-hooks`; the inventory file; `docs/css.md`.

- [ ] **Step 1: Write the failing tests.**
  - `open_writes_class_last`: a node tag with `class: Some("node default a&b")` ends with ` data-mmdr-kind="node" class="node default a&amp;b">`. With `class: None` the output equals today's.
  - `strip_css_hooks_vectors` (Python and Rust, same vectors): `<path class="edgePath x" d="M0 0"/>` → `<path d="M0 0"/>`; `<rect fill="#f96" style="fill:#f96 !important"/>` → `<rect fill="#f96"/>`; `<svg style="max-width: 10px;">` is unchanged.
  - `test_lost_class_token_is_a_difference`: base `<path class="edgePath"/>`, head `<path class="flowchart-link"/>` reports `class token lost: edgePath`; head `<path class="edgePath flowchart-link"/>` reports nothing.
  - `test_extract_lists_tag_and_class_pairs`: `extract('<g class="node default"><rect class="basic"/></g>')` equals `[("g", "node default"), ("rect", "basic")]`.
- [ ] **Step 2:** Run them; each fails.
- [ ] **Step 3:** Implement. Generate the inventory with `python3 scripts/mermaid_classes.py --mmdc node_modules/.bin/mmdc --puppeteer-config <file with executablePath>`; every kind except ZenUML has lines.
- [ ] **Step 4:** Run the gate (renderers unchanged, so 0 differences) and the script unittests.
- [ ] **Step 5:** Commit: `feat(css): class attribute on element tags, css-hook stripping, mermaid 11.12 class inventory`.

### Task 2: Graph-family diagrams: wrappers and classes

Do M3a Task 3 exactly as written in `docs/superpowers/plans/2026-11-30-m3a-element-identity.md` (kinds: Flowchart, Class, State, Er, Block, Kanban, Packet, Mindmap, Treemap, ZenUML), plus the following.

**Files:** as M3a Task 3, plus `src/render/graph/setup.rs` (root class), `docs/css.md` (rows for these kinds).

**Interfaces:**
- Consumes: `ElementTag.class`, the inventory, `--strip-css-hooks`.
- Produces: `pub(crate) fn root_class(kind: DiagramKind) -> Option<&'static str>` in `src/render/graph/setup.rs`; `pub(crate) fn valid_class_name(name: &str) -> bool` in `src/render/element.rs`.

**Flowchart rows (fixed):**

| Our element | Classes |
|---|---|
| root `<svg>` | `flowchart` |
| node wrapper | `node default`, then each valid user class name in assignment order |
| node shape element | `label-container`; `basic label-container` for the rectangle and rounded shapes |
| node label `<text>` | `nodeLabel` |
| cluster wrapper | `cluster` |
| cluster title `<text>` | `cluster-label` |
| edge `<path>` | `edgePath` (existing), then `edge-thickness-<normal\|thick\|invisible> edge-pattern-<solid\|dotted\|dashed> flowchart-link` |
| edge label wrapper | `edgeLabel` |
| `<marker>` | `marker flowchart-v2`; its shape: `arrowMarkerPath` |

For the other nine kinds, derive the rows from the inventory by the mirroring rules and write them into `docs/css.md` before changing the renderer. Root classes: `classDiagram`, `statediagram`, `erDiagram`, `mindmapDiagram`; the others have none.

- [ ] **Step 1: Write the failing tests** (in the graph renderer's tests).
  - M3a Task 3's `graph_kinds_tag_every_node_edge_and_cluster`.
  - `flowchart_carries_mermaid_classes`: rendering `flowchart LR\nsubgraph S[G]\nA[a]-->|x|B(b)\nend\nB-.->C:::hot\nclassDef hot fill:#f96` gives a root with `class="flowchart"`, a wrapper with `class="node default hot"`, wrappers with `class="cluster"` and `class="edgeLabel"`, a path whose class is `edgePath edge-thickness-normal edge-pattern-dotted flowchart-link`, and a `<text class="nodeLabel"`.
  - `classdef_names_outside_the_identifier_grammar_are_skipped`: `valid_class_name` is true for `hot`, `_a-1`; false for `9x`, `a"b`, `a b`, `` (empty). A node given class `9x` has wrapper `class="node default"`.
  - `graph_kinds_follow_the_css_table`: for one fixture per kind, every row of that kind in `docs/css.md` matches at least one element of the SVG.
- [ ] **Step 2:** Run them; each fails.
- [ ] **Step 3:** Fill the `docs/css.md` rows, then implement.
- [ ] **Step 4:** Gate (all four commands). Re-record these kinds' snapshots only, then `check_element_wrappers.py --base css-base` passes.
- [ ] **Step 5:** Commit: `feat(render): wrappers and mermaid classes for graph-family diagrams`.

### Task 3: Sequence diagrams: wrappers and classes

Do M3a Task 4 as written, plus the classes.

**Sequence rows (fixed, from the inventory):** actor box `actor actor-top` / `actor actor-bottom`; actor name `<text>` `actor actor-box`; lifeline `actor-line`; solid message line `messageLine0`, dotted `messageLine1`; message text keeps `edgeLabel sequenceEdgeLabel` and gains `messageText`; note box `note`; note text `noteText`; frame lines `loopLine`; frame title `loopText`; frame label box `labelBox`; frame label text `labelText`. Activation boxes and anything else: derive from the inventory into `docs/css.md`.

- [ ] **Step 1: Write the failing tests.** M3a Task 4's three tests, plus `sequence_carries_mermaid_classes`: `sequenceDiagram\nAlice->>Bob: hi\nNote right of Bob: n\nloop l\nBob-->>Alice: ok\nend` contains each class above, `messageLine0` once and `messageLine1` once.
- [ ] **Step 2:** Run them; each fails. **Step 3:** Fill the rows, implement, never reorder passes.
- [ ] **Step 4:** Gate; re-record the sequence snapshots only. **Step 5:** Commit: `feat(render): wrappers and mermaid classes for sequence diagrams`.

### Task 4: Chart diagrams: wrappers and classes

Do M3a Task 5 as written (Pie, Radar, XYChart, Quadrant, Sankey), plus the classes.

**Pie rows (fixed):** slice `<path>` `pieCircle`; slice label `<text>` `slice`; title `pieTitleText`; legend entry group `legend`; outer circle `pieOuterCircle`. Radar, XYChart, Quadrant, Sankey: derive from the inventory (`radarCurve-N`, `radarAxisLine`, `radarGraticule`, `bar-plot-N`, `line-plot-N`, `data-point`, sankey's existing `node` and `link`).

- [ ] **Step 1: Write the failing tests.** M3a Task 5's test, plus `chart_kinds_follow_the_css_table` (same shape as Task 2's table test).
- [ ] **Step 2:** Run; fail. **Step 3:** Fill the rows, implement.
- [ ] **Step 4:** Gate; re-record these kinds only. **Step 5:** Commit: `feat(render): wrappers and mermaid classes for chart diagrams`.

### Task 5: Remaining diagrams: wrappers and classes

Do M3a Task 6 as written (Gantt, Timeline, Journey, GitGraph, C4, Architecture, Requirement, Error), plus the classes derived from the inventory. Requirement's root class is `requirementDiagram`. Existing classes (`architecture-*`, `person-man`, `commit-*`) stay as prefixes.

- [ ] **Step 1: Write the failing tests.** M3a Task 6's test, plus `dedicated_kinds_follow_the_css_table`.
- [ ] **Step 2:** Run; fail. **Step 3:** Fill the rows, implement.
- [ ] **Step 4:** Gate; re-record these kinds only. **Step 5:** Commit: `feat(render): wrappers and mermaid classes for the remaining diagrams`.

### Task 6: User styles outrank CSS

**Files:**
- Modify: the writers in `src/render/graph/` and `src/render/shapes.rs` that turn a node's, edge's or cluster's user style into presentation attributes. Find them with `rg -n "style\.(fill|stroke|color)|link_style|class_def" src/render src/layout`.
- Create: `tests/css_suite.rs` (integration tests, shared with Tasks 8–9).
- Modify: the snapshots of fixtures that use `classDef`, `class`, `:::`, `style` or `linkStyle`.

**Interfaces:**
- Produces: `pub(crate) fn important_style(pairs: &[(&str, &str)]) -> String` in `src/render/element.rs`. It returns `""` for no pairs, else ` style="fill:#f96 !important;stroke:#333 !important"` (values XML-escaped, order as given).

**Rule:** on each element where a user-specified property decides a presentation attribute, add `important_style` listing exactly those properties, in the order the attributes are written. Theme defaults are never listed. An element that already has a `style` attribute is a bug: assert it in a test, not at run time.

- [ ] **Step 1: Write the failing tests.**
  - `important_style_formats_pairs`: the two strings above.
  - `classdef_and_style_get_important_styles`: `flowchart LR\nA-->B:::hot\nclassDef hot fill:#f96,stroke:#333\nstyle A fill:#bbf\nlinkStyle 0 stroke:#f00` gives a shape with `fill="#f96"` and `style="fill:#f96 !important;stroke:#333 !important"`, a shape with `style="fill:#bbf !important"`, and an edge path with `style="stroke:#f00 !important"`.
  - `plain_diagram_has_no_important_style`: `flowchart LR\nA-->B` contains no `!important`.
- [ ] **Step 2:** Run; fail. **Step 3:** Implement.
- [ ] **Step 4:** Gate. Re-record only the snapshots that gained a style attribute; `git diff --stat tests/snapshots` lists no file whose source lacks the five keywords.
- [ ] **Step 5:** Commit: `feat(css): classDef, style and linkStyle outrank CSS, as in mermaid.js`.

### Task 7: The CSS scoper and the directive check

**Files:**
- Create: `src/render/css.rs`. Modify: `src/render/mod.rs` (`mod css;`).
- Create: `tests/css/scope_vectors.txt` (input / scope / output triples).

**Interfaces:**
- Produces, all `pub(crate)` in `render::css`:
  - `fn scope_token(css: &str) -> String`: `mmdr-css-` + 8 lowercase hex of FNV-1a 32 (offset `0x811c9dc5`, prime `0x01000193`).
  - `fn braces_balanced(css: &str) -> bool`: counts `{` and `}` outside comments and strings; never negative, zero at the end.
  - `fn scope_css(css: &str, scope: &str) -> Option<String>`: `None` when not balanced.
  - `fn directive_css_is_safe(css: &str) -> bool`.

**Scoping rules.** Comments and strings are copied verbatim and never searched. For a style rule, each comma-separated selector gets the prefix `.<scope> ` (commas inside `()` or `[]` do not split). `@media`, `@supports`, `@container` and `@layer` blocks are scoped recursively. `@keyframes`, `@font-face`, `@page`, `@property`, `@counter-style` blocks and every at-rule that ends in `;` are copied verbatim. Declarations are never touched.

- [ ] **Step 1: Write the failing tests.**
  - `scope_token_is_fnv1a`: `scope_token("")` is `mmdr-css-811c9dc5`; `scope_token("a")` is `mmdr-css-e40c292c`; two different strings give two tokens.
  - `scope_css_vectors`, scope `s`:
    - `.node rect{fill:red}` → `.s .node rect{fill:red}`
    - `a,b>c{x:1}` → `.s a,.s b>c{x:1}`
    - `:is(a,b) c{x:1}` → `.s :is(a,b) c{x:1}`
    - `@media (min-width:1px){.a{x:1}}` → `@media (min-width:1px){.s .a{x:1}}`
    - `@keyframes k{from{x:1}to{x:2}}` → unchanged
    - `@import url(x.css);.a{x:1}` → `@import url(x.css);.s .a{x:1}`
    - `/* } */.a{content:"}{,"}` → `/* } */.s .a{content:"}{,"}`
    - `.a{x:1` → `None`; `}` → `None`
  - `directive_css_is_safe_cases`: true for `.node rect{fill:red}`; false for `a>b{x:1}`, `a{background:URL(x)}`, `@IMPORT "x";`, `a{<}`, `a{x:1`.
- [ ] **Step 2:** Run `cargo test --locked -p maccha --lib render::css`; each fails.
- [ ] **Step 3:** Implement as one hand-written scanner; no regex crate use in this module, no new dependency.
- [ ] **Step 4:** Tests pass; gate (nothing calls the module yet, so 0 differences); clippy clean without `allow(dead_code)` on more than the module (remove it in Task 8).
- [ ] **Step 5:** Commit: `feat(css): selector scoping and the untrusted-CSS check`.

### Task 8: `themeCSS` end to end

**Files:**
- Modify: `src/theme.rs`: `#[serde(default)] pub theme_css: Option<String>`, `None` in every constructor.
- Modify: `src/config/file.rs` and `src/config/load/mod.rs`: read top-level `themeCSS`; empty or whitespace-only is `None`; unbalanced is the error `themeCSS has unbalanced braces`.
- Modify: `src/config/merge/mod.rs` (`merge_init_config`): take `themeCSS` only when `directive_css_is_safe`; otherwise leave the base value.
- Modify: `src/render/graph/setup.rs`: after the `<svg …>` open tag write the `<style>` block; append the scope token to the root `class` (creating the attribute when the kind has no root class).
- Modify: `Cargo.toml`: dev-dependency `roxmltree`, at the version usvg 0.50 already uses (`Cargo.lock` has two; pick the one under `usvg`), so the lock file gains no crate. Task 9 reuses it.
- Modify: `tests/css_suite.rs` (the two PNG tests are `#[cfg(feature = "png")]`); `python/tests/` (one test); `docs/css.md`; `README.md` ("Good to know": one line linking `docs/css.md`); `docs/TODO.md` (remove the CSS section).

**Interfaces:**
- Consumes: `scope_token`, `scope_css`, `braces_balanced`, `directive_css_is_safe`, `root_class`.

- [ ] **Step 1: Write the failing tests** (`tests/css_suite.rs` unless noted). `HOT` is `flowchart LR\nA[a]-->B[b]:::hot\nclassDef hot fill:#ff9966`, `CSS` is `.node rect{fill:#000000}`.
  - `no_theme_css_means_no_style_block`: rendering `HOT` with the default theme has no `<style` and no `mmdr-css-`.
  - `theme_css_is_scoped_and_emitted_first`: with `theme_css = Some(CSS)`, the SVG contains `<style>.mmdr-css-XXXXXXXX .node rect{fill:#000000}</style>` directly after the `<svg …>` tag, and the root class is `flowchart mmdr-css-XXXXXXXX`, where `XXXXXXXX` is `scope_token(CSS)`'s suffix.
  - `theme_css_is_escaped_and_round_trips`: Review Focus 1; parse the SVG with `roxmltree` and compare the style text with `scope_css` of the input.
  - `different_css_gets_a_different_scope`: two CSS strings give two root classes; the same string gives the same one.
  - `png_applies_theme_css_but_not_over_user_styles`: render `HOT` with `CSS` to PNG at scale 1, decode with `resvg::tiny_skia::Pixmap::decode_png`. The pixel at node A's centre is `#000000`; at node B's centre it is `#ff9966`. Without CSS, A's centre is the theme's node fill. Take the centres from the wrapper's shape `x`, `y`, `width`, `height`.
  - `png_ignores_unsupported_selectors`: Review Focus 5.
  - `config_json_theme_css_is_loaded`: `load_config_from_str(r#"{"themeCSS": ".a{x:1}"}"#, None)` gives `Some(".a{x:1}")`; `"  "` gives `None`; `".a{"` is an error containing `themeCSS has unbalanced braces`.
  - `directive_theme_css_applies_when_safe`: `%%{init: {"themeCSS": ".node rect{fill:#000000}"}}%%` + a flowchart has the style block.
  - `directive_theme_css_is_dropped_when_unsafe`: Review Focus 3; also `a>b{x:1}` and `.a{`.
  - Python `test_theme_css_reaches_svg_and_png`: `render_svg(src, config={"themeCSS": CSS})` contains `<style>`; `render_png` with and without it differ.
- [ ] **Step 2:** Run; each fails.
- [ ] **Step 3:** Implement. Finish `docs/css.md`: how to pass CSS (config file, Python `config=`, directive), the scope class, precedence, the directive rules, what does not work (re-layout, `color` on text, `:hover`/`:not()` in PNG), and the universal hooks `[data-mmdr-kind="node"]`.
- [ ] **Step 4:** Gate (no fixture sets `themeCSS`, so 0 differences), workspace tests, Python tests (`maturin develop` + `pytest python/tests`), `check_public_api.py` (47 names).
- [ ] **Step 5:** Commit: `feat(css): themeCSS as a scoped style block`.

### Task 9: `docs/elements.md` and the all-fixture invariants

Do M3a Task 7 as written, plus two assertions in `every_fixture_has_unique_ids_and_tags_every_parsed_element`:
- (e) every `class` attribute is non-empty, has single spaces only, and no repeated token;
- (f) no fixture output contains `<style` (the Error kind excepted) or `mmdr-css-`.

- [ ] **Step 1:** Write the test; it passes on Task 8's tree. Show it catches a miss by writing a doubled token in one renderer, see it fail, restore. Record both outputs.
- [ ] **Step 2:** Write `docs/elements.md`; link `docs/css.md` from it.
- [ ] **Step 3:** Full gate plus everything: workspace tests, doc tests, no-default-features lib tests, both clippy runs, fmt, `check_public_api.py`, size checks, script unittests, `check_repo.py`, `check_element_wrappers.py`, Python tests.
- [ ] **Step 4:** Commit: `docs: element and CSS contracts; invariant test over every fixture`.

## Self-review (done while writing)

- **Spec coverage (`docs/TODO.md`):** class names on every element: Tasks 2–5. `themeCSS`: Tasks 7–8. Documented limit: Task 8 (`docs/css.md`). Gate (reviewed snapshot change, PNG identical without CSS): Global Constraints, checked in every task; Task 9 (f).
- **Found during recon, not in the TODO:** CSS scoping (Task 7), user styles outranking CSS (Task 6), untrusted directive CSS (Tasks 7–8), root type classes (Task 2).
- **M3a coverage:** its Tasks 3–7 are Tasks 2–5 and 9; its deferred Task 1–2 reviews are Task 0's review.
- **Not in this plan:** a `--cssFile` CLI flag, an `svg_id` option, layer groups, mapping `color` to `fill`, M3b–M3e.
- **Left to the implementer:** the `docs/css.md` rows for kinds without a fixed table here (each is checked against the inventory by the task reviewer); local helper names; which writer functions carry user styles (Task 6 names the search).
