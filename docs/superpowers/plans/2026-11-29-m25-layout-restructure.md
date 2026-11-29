# M2.5 – Layout restructure (no output change), then routing speed – Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Split every oversized `src/layout` file below the 1,000-line limit with byte-identical output (Part A), then make dense-flowchart routing fast, with every output change visible and reviewed (Part B).

**Architecture:**
- Part A is M1's move discipline applied to `src/layout`. Each task turns one `X.rs` into `X/mod.rs` plus children, moving whole items. Three proofs run after every task:
  - `compare_renders.py --base m2` checks the bytes of all 293 fixtures;
  - a new `check_split.py` proves that every item moved unchanged apart from the four allowed edits;
  - a new `check_layout_imports.py` proves that no call can silently bind to a same-named function through a glob import.
- Part B starts from the split tip (tag `m25-split`). Its first task records byte baselines and timings for the generated dense graphs, which no snapshot covers. Each speed-up after that is labelled output-neutral or output-changing and is gated against those baselines.

**Tech Stack:** Rust 2024 (cargo workspace: `mermaidrs` at the root, `mmdr` in `crates/mmdr`), Python 3 stdlib (repo scripts), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md`, §6.6 (M2.5) and §6.5 (gates 1, 2 and 6). Research map: `docs/superpowers/plans/m25-layout-map.md`. Copy it there from the scratchpad when this plan moves into the repo. It holds the per-file item maps, the line ranges and the hot-spot analysis (H1–H12, N1–N10, C1–C7) that this plan cites by id. Model: `docs/superpowers/plans/2026-11-28-m1-restructure.md`.

**Owner priorities:** "no mistake", test speed, file size.

**Added by the controller when the plan moved into the repo (2026-11-29):** the owner accepted both vetoable decisions (the under-10-s speed target and one `X/tests.rs` per split module). Part C was added for the 11 ASCII-visible layout defects from the M2 Khmer audit (`docs/superpowers/m25-backlog.md`). Since this plan was drafted, M2 added CI gates that every task must keep green: the instruction budget (`scripts/instruction_budget.py`, release profile, vs m0) and `tests/i18n_suite.rs` (53 i18n fixtures, including an ink-box overlap gate). Line ranges for `layout/mod.rs` and `layout/c4.rs` must be re-derived at tag `m2` (M2 Task 13 changed `c4.rs` into `c4.rs` + `c4/text.rs`, 947 lines).

## Decisions made in this plan (owner can veto at plan review)

1. **The tests of a split module go to `X/tests.rs`**, declared `#[cfg(test)] mod tests;` as the last item of `X/mod.rs`. They do not go into each child. The test module path stays `layout::X::tests`, so the full test-name list stays byte-identical, a check that is cheap and exact. The one exception is `layout/mod.rs` (Task A15): its 1,497 test lines need `layout/tests/` with three files.
2. **New child files never use glob imports**, outside `tests.rs` files. They import every name explicitly. The existing glob-importing files (`sequence`, `mindmap`, `gitgraph`, `c4` and `layout/mod.rs`) keep their globs in `X/mod.rs`, because the code that stays there resolves names exactly as before.
3. **One rename is allowed, in its own commit.** `sequence.rs`'s private `segments_intersect` and `segment_intersects_rect` become `sequence_segments_intersect` and `sequence_segment_intersects_rect` (Task A8). A mistaken binding then fails to compile instead of changing output. Precedent: M1 Task 7 renamed `average_char_width` for the same reason.
4. **Child file names never reuse a name visible in the parent's scope.** Hence `sequence/geom.rs` and `label_placement/geom.rs`, not `geometry.rs`, because `layout::geometry` is glob-visible. Hence `c4/text_layout.rs`, not `text.rs`, and `layout/tests/edge_routes.rs`, not `routing.rs`. Also `edge_pipeline/routed_edges.rs`, not `build.rs`, to avoid confusion with a cargo build script.
5. **Two verification tools are added (Task A1, Task A2).** M1 relied on review to confirm "bodies moved byte-for-byte". This plan checks it mechanically.
6. **Part B speed is measured with `mmdr --timing` wall time**, as the median of 3 runs of a release-fast binary on the owner's arm64 Mac. Criterion numbers are recorded only at the start (B1) and the end (B9), because they need about 11 minutes per run for the 80-node case and are ±25 % noisy on a laptop.
7. **Proposed target:** `dense_80_320` with the default config renders in **under 10 s** (it takes about 68 s at M1). This is measured as the median `total_us` of `scripts/dense_outputs.py time --runs 3`, compared with the same command at `m25-split` on the same machine. The secondary goals are reported, not gated: `dense_60_180` under 4 s and `dense_40_80` under 2 s.

## Global Constraints

- **Branch and base.** Branch `m25-layout` from `master` after M2 merges (`git merge-base --is-ancestor m2 HEAD` must succeed). The byte-identity base for all of Part A is tag `m2`. Part A ends with the local tag `m25-split`, which is the base for Part B's dense baselines.
- **Part A is strictly output-neutral.** Every task ends with:
  - `python3 scripts/compare_renders.py --base m2` printing `293 fixtures, 0 differences` (240 ASCII corpus + 53 i18n);
  - `git diff --exit-code m2 -- tests/snapshots` succeeding (no change);
  - the CI snapshot gate on ubuntu-24.04 unchanged when the owner pushes.
- **Moved items are byte-identical apart from four allowed edits** (plus decision 3, plus whitespace-only rustfmt rewrapping of a declaration header caused by a visibility change — `check_split.py` normalises header whitespace and trailing commas; bodies stay byte-exact):
  - visibility on the item's declaration line;
  - `use` lines;
  - path prefixes (`super::…`, `self::…` or `crate::layout::…`);
  - a test module's body moving into `tests.rs` and losing its 4-space indent.

  No logic edits. A function stays whole. `check_split.py` enforces this.
- **File size:**
  - every file is at most 1,000 lines;
  - a new file should be at most 800 lines, except one that holds a single unsplittable function (only `edge_pipeline/routed_edges.rs`, about 930 lines);
  - `scripts/file_size_budget.json` entries may only shrink, and an entry is removed when its file drops under the limit;
  - by the end of Part A, no `src/layout` entry remains; the only exceptions left are `src/config/load.rs`, `src/config/merge.rs` and `src/render/graph.rs`, which Part D removes.
- **Visibility mapping:**
  - Shared types, consts and structs stay in `X/mod.rs`. Children can see the parent's private items, so no struct field or method widens.
  - A function moved into a child and called by the parent or a sibling becomes `pub(super)`.
  - An item that was `pub(super)` in a top-level `layout/X.rs` (it reached all of `crate::layout`) becomes `pub(in crate::layout)` in the child. `X/mod.rs` then re-exports it with a **named** `pub(super) use child::{…}`.
  - Items under `layout/flowchart/` that are already `pub(in crate::layout)` keep that visibility and are re-exported with `pub(in crate::layout) use child::{…}`.
  - Re-export exactly the names used outside `X`: an unused restricted re-export is an `unused_imports` error under `-D warnings`. A formerly-`pub(super)` item that nothing outside `X` uses becomes plain `pub(super)` in the child, with no re-export.
- **Imports:**
  - New non-test files have no glob `use` (decision 2).
  - A file that calls a *homonym* (a module-level `fn`/`const`/`static` name defined in two or more `src/layout` files) must define it locally or import it by name from its **defining** module, never through `super::NAME` of a glob-importing parent.
  - `check_layout_imports.py` enforces both rules, and its `--bindings` report is diffed in every task.
- **Paths:** in a child, rewrite `super::super::X` as `crate::layout::X` and `super::<sibling>` (of the old file) as `crate::layout::flowchart::<sibling>` or the equivalent absolute path. `include_str!` paths gain one `../` per directory level.
- **Attributes move with their items:** `#[allow(clippy::too_many_arguments)]`, `#[cfg(debug_assertions)]` on `use` lines, derives and doc comments. `#[cfg(test)] mod tests;` is the last item in `X/mod.rs` (`clippy::items_after_test_module`).
- **Line numbers in this plan are a guide.** They come from the 2026-11-29 pre-merge tree. Item **names** are authoritative. Before carving, run `python3 scripts/check_split.py --list <file>` at the task base. If an item named here no longer exists at `m2`, or an unnamed item of more than 30 lines appears, stop and report.
- **Part B:**
  - Every task is labelled **output-neutral** or **output-changing**.
  - An output-neutral task keeps all dense baselines (`scripts/dense_outputs.py check`) and `compare_renders --base m2` byte-identical.
  - An output-changing task lists every changed fixture and dense case for owner review, and is never accepted in bulk.
  - No Part B task starts before tag `m25-split` exists.
- **Performance gates stay green:** the CI instruction-count budget (`scripts/instruction_budget.py --base m0`: ASCII within +10 %, Khmer cold cost ≤ 3× ASCII) and `scripts/hard_gate.py`.
- **Workflow:**
  - Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; write them as `git commit -m "<subject>" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"`.
  - Never push, and never push tags, without the owner.
  - Execution is subagent-driven, with a task reviewer per task. Tasks merge serially, because every Part A task edits `scripts/file_size_budget.json`.
- **Shell:** zsh, and `grep` is aliased to ugrep, so commands in this plan use `/usr/bin/grep`. Per-task records go in `target/m25/`, which is git-ignored.

## Review Focus

1. **A sequence diagram whose message label touches a lifeline or another message exactly at the tolerance.** The user expects the same label position as at M2. `sequence.rs`'s private `segments_intersect` (`|o| < 1e-6`) and the glob-visible `geometry::segments_intersect` (`|o| <= 1e-6`) have identical signatures, and they differ only on touching input, which the corpus may not contain. Covered by Task A8 `sequence_segments_intersect_is_strict_on_touching_input` and the rename.
2. **A flowchart with more than 320 edges (the Linear routing tier).** The user expects Part B "output-neutral" changes to leave it byte-identical, but no snapshot exceeds about 200 edges. Covered by Task B1's dense baselines, checked in every Part B task.
3. **A user config with `flowchart.routing.enableGridRouter: false` on a dense graph.** The heuristic path must stay identical too. Covered by Task B1's `*_heuristic` cases.
4. **Non-ASCII labels in a dense graph.** `tests/perf/flowchart_km_40.mmd` lies outside `compare_renders`' corpus, and Part B touches hit-test and crossing code that every label goes through. Covered by Task B1's cases `perf_km_40` and `perf_ascii_40`.
5. **Debug builds.** Library users run `cargo test` in debug, where `#[cfg(debug_assertions)] stage_validation` and `debug_assert_flowchart_node_layout_invariants` run; `compare_renders` builds release-fast and never sees them. Covered by the debug test run in the standard gates, and by Task A12 Step 3, which checks that the `cfg(debug_assertions)` import moved with its users.

---

## Standard procedure for a split task (referenced as SP-1 … SP-4)

Each Part A split task names `<id>` (for example `a3`), the old path `<old>`, the new paths `<new…>`, and its expected numbers. Each SP step is one checkbox in the task.

**SP-1 Baseline.** Record the starting point:

```
mkdir -p target/m25 && git rev-parse HEAD > target/m25/<id>.base
cargo test --locked -p mermaidrs --all-features --lib -- --list 2>/dev/null | /usr/bin/grep ': test$' | sort > target/m25/<id>.tests-before
python3 scripts/check_layout_imports.py --bindings > target/m25/<id>.bindings-before
python3 scripts/check_split.py --list <old>
```

Expected: the item list matches the task's table by name (see Global Constraints on line numbers), and the test count is as the task states.

**SP-2 Carve.** Run `mkdir -p <dir> && git mv <old> <dir>/mod.rs`, then move the items into the children named in the task table, in source order within each child. Apply the task's visibility list, `mod` declarations, named re-exports and path edits. Children import every name explicitly. Do not move code between files outside this module.

**SP-3 Gates.** Run, in order:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --locked -p mermaidrs --no-default-features
cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast -q
cargo test --locked -p mermaidrs --no-default-features --lib -q
cargo test --locked -p mermaidrs --all-features --lib -- --list 2>/dev/null | /usr/bin/grep ': test$' | sort | diff target/m25/<id>.tests-before -
python3 scripts/check_split.py --base "$(cat target/m25/<id>.base)" --old <old> --new <new…>
python3 scripts/check_layout_imports.py
python3 scripts/check_layout_imports.py --bindings | diff target/m25/<id>.bindings-before -
python3 scripts/compare_renders.py --base m2
python3 scripts/check_file_sizes.py --update && python3 scripts/check_file_sizes.py
git diff --exit-code m2 -- tests/snapshots
wc -l <new…>
```

Expected:
- the test-list diff is empty (Task A15 states its own rule);
- `check_split` prints `0 missing, 0 added, 0 changed`;
- `check_layout_imports` prints `0 violations`;
- the bindings diff shows only the rows the task lists;
- `compare_renders` prints `293 fixtures, 0 differences`;
- the budget drops `<old>` and gains nothing;
- the snapshots are unchanged;
- every new file is within the task's stated size.

**SP-4 Commit.** `git add -A <dir> scripts/file_size_budget.json` (omit `<old>`: `git mv` already staged its removal) (plus any consumer files the task lists), then `git commit -m "refactor(layout): split <name> into <dir>/" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"`.

---

# Part A – Split (output-neutral)

### Task A1: `rust_items.py` and `check_split.py`, a mechanical "moved unchanged" check

**Files:**
- Create: `scripts/rust_items.py`, `scripts/check_split.py`, `scripts/tests/test_rust_items.py`, `scripts/tests/test_check_split.py`

**Interfaces:**
- Produces:
  - `rust_items.code_mask(text: str) -> str`: the input with comments, string, byte-string, raw-string and char literals replaced by spaces, keeping newlines and length. Lifetimes (`'a`) are left as they are.
  - `rust_items.Item`, a frozen dataclass with `key: str`, `start: int`, `end: int` (1-based, inclusive) and `text: str`.
  - `rust_items.top_level_items(text: str) -> list[Item]`. Leading `///`, `//`, `/* */` comments and `#[…]` attributes attach to the next item.
    - Keys: `fn NAME`, `struct NAME`, `enum NAME`, `trait NAME`, `type NAME`, `const NAME`, `static NAME`, `mod NAME`, `macro_rules! NAME`, `impl <header up to "{", whitespace collapsed>`, `use#<n>` and `#!inner`.
    - A repeated key gets a `#2`, `#3` suffix.
  - `rust_items.test_module_items(item: Item) -> list[Item]`: for a `#[cfg(test)] mod tests { … }` item, its body dedented by 4 and parsed, with keys prefixed `tests::`.
  - `python3 scripts/check_split.py --list PATH` prints `<start>-<end> <key>` per item.
  - `python3 scripts/check_split.py --base REF --old PATH --new PATH [PATH…]` reads `PATH` at `REF` (`git show REF:PATH`) and the new paths (files, or directories searched recursively for `*.rs`) from the working tree.
    - It compares the item sets, excluding `use` items and body-less `mod x;` declarations, and expanding `mod tests`.
    - Every item of a file named `tests.rs`, or of a file under a `tests/` directory, is keyed `tests::…`.
    - It prints `MISSING <key>`, `ADDED <key>`, `CHANGED <key>` (followed by a unified diff) and `DUPLICATE <key> (<file>, <file>)`, then `<N> items, <M> missing, <A> added, <C> changed`. It exits 1 on any finding.
  - `check_split.normalized(item_text: str) -> str`:
    - removes the visibility token (`pub`, `pub(crate)`, `pub(super)`, `pub(in …)`) from the declaration line;
    - replaces every maximal run matching `((super|self)::)+|crate::layout::` with `⟨p⟩::`;
    - replaces the run of `../` at the start of an `include_str!("…")` argument with `⟨r⟩`;
    - strips trailing whitespace.

- [ ] **Step 1: Write the failing tests**

```python
# scripts/tests/test_rust_items.py
def test_lifetimes_kept_and_char_braces_masked(self):
    items = ri.top_level_items("fn f<'a>(x: &'a str) -> char {\n    '{'\n}\nfn g() {}\n")
    self.assertEqual([(i.key, i.start, i.end) for i in items], [("fn f", 1, 3), ("fn g", 4, 4)])
def test_raw_string_with_braces_does_not_unbalance(self):
    items = ri.top_level_items('const S: &str = r#"{"#;\nfn g() {}\n')
    self.assertEqual([i.key for i in items], ["const S", "fn g"])
def test_docs_and_attributes_attach_to_item(self):
    (item,) = ri.top_level_items("/// doc\n#[inline]\npub(super) fn h() {}\n")
    self.assertEqual((item.key, item.start), ("fn h", 1))
def test_impl_keys_distinguish_trait_impls(self):
    keys = [i.key for i in ri.top_level_items("impl A {}\nimpl Ord for A {}\nimpl A {}\n")]
    self.assertEqual(keys, ["impl A", "impl Ord for A", "impl A#2"])
def test_test_module_items_are_dedented_and_prefixed(self):
    (m,) = ri.top_level_items("#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() {}\n}\n")
    self.assertEqual([(i.key, i.text) for i in ri.test_module_items(m)], [("tests::use#1", "use super::*;\n"), ("tests::fn t", "#[test]\nfn t() {}\n")])
```

```python
# scripts/tests/test_check_split.py   (cs.compare_texts(old: dict[str,str], new: dict[str,str]) -> list[str]; dict = path -> file text)
def test_visibility_and_path_prefix_edits_are_ignored(self):
    old = {"src/layout/x.rs": "fn a() { super::super::geometry::f() }\n"}
    new = {"src/layout/x/mod.rs": "mod c;\n", "src/layout/x/c.rs": "pub(super) fn a() { crate::layout::geometry::f() }\n"}
    self.assertEqual(cs.compare_texts(old, new), [])
def test_body_edit_is_reported(self):
    self.assertEqual(cs.compare_texts({"x.rs": "fn a() { 1 }\n"}, {"x/mod.rs": "fn a() { 2 }\n"})[0], "CHANGED fn a")
def test_missing_added_and_duplicate(self):
    out = cs.compare_texts({"x.rs": "fn a() {}\nfn b() {}\n"}, {"x/mod.rs": "fn a() {}\nfn c() {}\n", "x/d.rs": "fn a() {}\n"})
    self.assertEqual(sorted(l.split(" (")[0] for l in out), ["ADDED fn c", "DUPLICATE fn a", "MISSING fn b"])
def test_test_module_matches_tests_file(self):
    old = {"x.rs": "fn a() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { a() }\n}\n"}
    new = {"x/mod.rs": "fn a() {}\n#[cfg(test)]\nmod tests;\n", "x/tests.rs": "use super::*;\nuse super::c::q;\n#[test]\nfn t() { a() }\n"}
    self.assertEqual(cs.compare_texts(old, new), [])
def test_include_str_depth_is_a_path_edit(self):
    old = {"x.rs": 'fn a() { include_str!("../../tests/f.mmd"); }\n'}
    new = {"x/m.rs": 'fn a() { include_str!("../../../tests/f.mmd"); }\n'}
    self.assertEqual(cs.compare_texts(old, new), [])
def test_dropped_comment_is_a_change(self):
    self.assertEqual(cs.compare_texts({"x.rs": "// why\nfn a() {}\n"}, {"x/mod.rs": "fn a() {}\n"}), ["CHANGED fn a"])
```

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest discover -s scripts/tests -v`
Expected: FAIL with `No module named 'rust_items'` and `No module named 'check_split'`.

- [ ] **Step 3: Implement both scripts (stdlib only)**

- `code_mask` is a single-pass state machine over characters:
  - `//` to end of line;
  - nested `/* */`;
  - `"…"` with `\` escapes, and `b"…"`;
  - `r#*"…"#*`;
  - a char literal is `'` followed by one character or one escape, then `'`; any other `'` is a lifetime.
- `top_level_items` tracks `{}`, `()` and `[]` depth on the masked text. An item ends at the line where depth returns to 0 after its first `{`, or at its `;` at depth 0.
- `compare_texts` is the pure core; `main` adds `git show` and file walking.

- [ ] **Step 4: Run the tests, then a smoke check on the real tree**

Run: `python3 -m unittest discover -s scripts/tests -v && python3 scripts/check_split.py --list src/layout/sequence.rs | head -5 && python3 scripts/check_split.py --base HEAD --old src/layout/routing.rs --new src/layout/routing.rs`
Expected:
- all tests pass;
- the list starts with `3-3 type Rect`;
- the self-compare prints `0 missing, 0 added, 0 changed`.

Also run `--list` on all 14 budgeted layout files. Each must parse with no item spanning more than the file. A parse error here blocks every later task.

- [ ] **Step 5: Commit**

`git add scripts/rust_items.py scripts/check_split.py scripts/tests/test_rust_items.py scripts/tests/test_check_split.py && git commit -m "tools: check_split.py proves split items moved unchanged" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"`

---

### Task A2: `check_layout_imports.py`, the glob-rebind gate, plus the baseline fixes

**Files:**
- Create: `scripts/check_layout_imports.py`, `scripts/tests/test_check_layout_imports.py`
- Modify:
  - `.github/workflows/ci.yml` (`build` job, next to `Check source file sizes`);
  - the `use` lines of the files the tool flags at `m2`. Expected: `src/layout/mod.rs` (test module) and `src/layout/flowchart/objectives.rs`.

**Interfaces:**
- Consumes: `rust_items.code_mask` (Task A1).
- Produces:
  - `GLOB_ALLOWED`, the files allowed to have a column-0 glob `use`. It holds the m2 set: `src/layout/{mod,architecture,block,c4,gantt,gitgraph,journey,kanban,mindmap,sequence,timeline,treemap,xychart}.rs` and `src/layout/flowchart/edge_pipeline.rs`. Entries may only be removed. The edge_pipeline entry goes in Task A12.
    - `X/mod.rs` matches an entry `X.rs`.
    - Files named `tests.rs`, files under a `tests/` directory, and globs indented inside a module (test modules) are always allowed.
  - `homonyms(root: Path) -> dict[str, list[str]]`: module-level (column-0) `fn`, `const` and `static` names defined in two or more non-test `src/layout/**/*.rs` files.
  - `use_bindings(path: Path, text: str) -> dict[str, str]`: local name → resolved `use` path. It expands brace trees and handles `as`, `self::`, `super::` (an indented `use` sits one module deeper) and `crate::`.
  - `resolve(root: Path, from_file: Path, use_path: str) -> str | None`: the file that defines the item. It follows named re-exports up to depth 5, returns `"glob:<file>"` when the name is found only through a glob, and returns `None` when the path leaves `src/`.
  - `violations(root: Path) -> list[str]`, with these messages:
    - `<file>:<line>: glob import outside a test module`;
    - ``<file>: calls homonym `<name>` with no local definition and no named import``;
    - ``<file>: imports homonym `<name>` through glob-importing <file>; import it from its defining module``.
  - CLI: with no flag, print the violations and `<N> violations`, exiting 1 if N > 0. With `--bindings`, print one sorted row per (file, homonym used), `<file>: <name> -> <defining file>|local|glob:<file>`.
  - A call is `\bNAME\s*\(` (or `\bNAME\b` for an all-caps const) not preceded by `.`, `::` or `fn `.

- [ ] **Step 1: Write the failing tests** (each builds a temporary tree under `src/layout/`)

```python
def test_glob_outside_allowlist_fails(self):        # foo/child.rs "use super::*;" -> ["src/layout/foo/child.rs:1: glob import outside a test module"]
def test_glob_in_tests_file_and_test_module_allowed(self):  # foo/tests.rs and an indented "    use super::*;" -> []
def test_allowlisted_file_may_move_to_mod_rs(self): # sequence/mod.rs "use super::*;" -> []
def test_homonym_call_without_named_import_fails(self):     # a.rs and b.rs define "fn seg(", c.rs calls "seg(" -> ["src/layout/c.rs: calls homonym `seg` with no local definition and no named import"]
def test_homonym_through_globbing_parent_fails(self):
    # mod.rs: "mod a; mod b; mod c; use a::*;"  a.rs: "pub(super) fn seg() {}"  b.rs: "pub(super) fn seg() {}"
    # c.rs: "use super::seg;\nfn x() { seg() }" -> ["src/layout/c.rs: imports homonym `seg` through glob-importing src/layout/mod.rs; import it from its defining module"]
    # c.rs: "use super::b::seg;\nfn x() { seg() }" -> []
def test_bindings_report_names_defining_file(self): # second c.rs above -> ["src/layout/c.rs: seg -> src/layout/b.rs"]
def test_use_tree_expansion_handles_alias_and_nesting(self):
    self.assertEqual(cli.use_bindings(Path("src/layout/x.rs"), "use super::{a, b::{c, d as e}};\n"),
                     {"a": "super::a", "c": "super::b::c", "e": "super::b::d"})
```

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest discover -s scripts/tests -v`
Expected: FAIL with `No module named 'check_layout_imports'`.

- [ ] **Step 3: Implement `scripts/check_layout_imports.py` (stdlib only)**

Module path of a file: `src/layout/a/b.rs` is `[layout, a, b]`, and `src/layout/a/mod.rs` is `[layout, a]`. A module path maps to `src/<p>.rs` or `src/<p>/mod.rs`.

- [ ] **Step 4: Run it on the tree and fix only `use` lines**

Run: `python3 scripts/check_layout_imports.py`

Expected at `m2`, from the research probe (other homonyms either have one module-level definition or are already imported from their defining module):
- `src/layout/mod.rs`: its test module calls `segments_intersect` and `segment_intersects_rect` through the glob. Add `use crate::layout::geometry::segments_intersect;` and `use crate::layout::routing::segment_intersects_rect;` to that test module; these are the functions the glob resolves to today.
- `src/layout/flowchart/objectives.rs` imports `is_region_subgraph` through `super::super::{…}`, i.e. through glob-importing `layout/mod.rs`. Import it as `super::super::subgraphs::is_region_subgraph`.

Fix every other reported violation the same way, with `use`-line edits only and the target the glob resolves to today. If a fix would need any other edit, stop and report.

Then run:

```
python3 scripts/check_layout_imports.py
python3 -m unittest discover -s scripts/tests -v
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast -q
python3 scripts/compare_renders.py --base m2
```

Expected: `0 violations`, all green, `293 fixtures, 0 differences`.

- [ ] **Step 5: Wire it into CI and record the baseline report**

- Add the CI step `- name: Check layout imports` with `run: python3 scripts/check_layout_imports.py`.
- Run `python3 scripts/check_layout_imports.py --bindings > target/m25/bindings-m2.txt` and paste the report into the commit body, so that reviewers can see every homonym binding at the start.

- [ ] **Step 6: Commit**

`git commit -m "tools: check_layout_imports.py blocks glob rebinding of same-named layout helpers" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"`

---

### Task A3: Split `invariants.rs` (pilot)

**Files:** `src/layout/invariants.rs` (1,083 lines, 0 tests) → `src/layout/invariants/`

| File | Contents (items by name) | ≈ lines |
|---|---|---|
| `mod.rs` | consts `EPS`, `FLOWCHART_LABEL_ROUTE_CLEARANCE`, `SEQUENCE_LABEL_LIFELINE_PAD_X/Y`; `LayoutInvariantError` and its 2 impls; `validate_layout_invariants` (635 lines, whole); `mod quality; mod checks;`; `pub use quality::{FlowchartQualityMetrics, flowchart_quality_metrics};` | ≈ 700 |
| `quality.rs` | `FlowchartQualityMetrics` and its impl, `flowchart_quality_metrics`, `flowchart_quality_score`, `endpoint_reentry_count`, `edge_crossing_count` | ≈ 175 |
| `checks.rs` | `validate_flowchart_invariants`, `validate_sequence_invariants`, and `check_rect` … `rects_overlap` (15 functions in all) | ≈ 255 |

**Interfaces:**
- Consumes: Tasks A1 and A2 tools.
- Produces: unchanged paths:
  - `crate::layout::{FlowchartQualityMetrics, LayoutInvariantError, flowchart_quality_metrics, validate_layout_invariants}` (the public API through `layout/mod.rs:37-40`);
  - `super::super::invariants::{flowchart_quality_metrics, validate_layout_invariants}` used by `stage_validation.rs`.

- [ ] **Step 1: SP-1** with `<id>=a3`, `<old>=src/layout/invariants.rs`. Expected: the 0 unit tests are unchanged. Coverage comes from `tests/invariant_suite.rs` and the debug `stage_validation`.
- [ ] **Step 2: SP-2.**
  - Visibility: the public items in `quality.rs` stay `pub`; every function in `checks.rs` becomes `pub(super)`; the private helpers in `quality.rs` stay private.
  - Children import `super::{EPS, …}` and `crate::layout::geometry::{…}` by name.
- [ ] **Step 3: SP-3.** Expected:
  - the bindings diff changes only the `invariants.rs` rows, now under `invariants/`: `endpoint_reentry_count` and `path_intersects_rect` stay `local`, and `node_center` and `segments_intersect` resolve to `src/layout/geometry.rs`;
  - each file is at most 800 lines;
  - the budget drops `src/layout/invariants.rs`.
- [ ] **Step 4: SP-4.** Subject: `refactor(layout): split invariants.rs into invariants/`.

---

### Task A4: Split `ranking.rs`

**Files:** `src/layout/ranking.rs` (1,109 lines, 13 tests) → `src/layout/ranking/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `rank_edges_for_manual_layout`, `compute_ranks_subset`, `compute_ranks_dagre_style`, `layered_ranks_from_order`, `stable_component_node_order`, `stable_topology_order`, `strongly_connected_components`, `dfs_finish_order`; `mod ordering;`; `pub(super) use ordering::{order_rank_nodes, order_rank_nodes_dagre_style};`; `#[cfg(test)] mod tests;` | ≈ 565 |
| `ordering.rs` | `order_rank_nodes`, `order_rank_nodes_dagre_style`, `adjacent_rank_crossing_count`, `pair_crossings`, `transpose_bucket`, `median_position` | ≈ 335 |
| `tests.rs` | the whole old test module (13 tests and the `edge()` helper) | ≈ 230 |

**Interfaces:**
- Produces: unchanged `crate::layout::ranking::{rank_edges_for_manual_layout, compute_ranks_subset, compute_ranks_dagre_style, order_rank_nodes, order_rank_nodes_dagre_style}`. Users: `manual_layout`, `subgraphs`, `roles` and the `layout/mod.rs` tests.

- [ ] **Step 1: SP-1** with `<id>=a4`. Expected: 13 tests under `layout::ranking::tests::`.
- [ ] **Step 2: SP-2.**
  - `order_rank_nodes` and `order_rank_nodes_dagre_style` become `pub(in crate::layout)`.
  - `adjacent_rank_crossing_count` and `median_position` become `pub(super)` (used only in `ranking`); `pair_crossings` and `transpose_bucket` stay private unless `mod.rs` calls them.
  - `tests.rs` adds `use super::ordering::{adjacent_rank_crossing_count, median_position};` if its tests use them.
- [ ] **Step 3: SP-3.** Expected: the bindings rows for `dfs_finish_order` and `strongly_connected_components` stay `local` in `ranking/mod.rs`; each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A5: Split `flowchart/subgraph_spacing.rs`

**Files:** `src/layout/flowchart/subgraph_spacing.rs` (1,066 lines, 0 tests) → `src/layout/flowchart/subgraph_spacing/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | the private `is_region_subgraph`, `apply_flowchart_node_layout_cleanup`, `evict_non_member_nodes_from_subgraphs`, `debug_assert_flowchart_node_layout_invariants`, `compress_linear_subgraphs`; `mod gaps; mod alignment;`; `pub(in crate::layout) use gaps::{enforce_top_level_subgraph_gap, separate_sibling_subgraphs};`; `use alignment::{…}` for the align functions that `mod.rs` calls | ≈ 365 |
| `gaps.rs` | `enforce_top_level_subgraph_gap`, `separate_sibling_subgraphs` | ≈ 305 |
| `alignment.rs` | `align_disconnected_top_level_subgraphs`, `align_single_entry_top_level_subgraphs`, `align_disconnected_components` | ≈ 430 |

**Interfaces:**
- Produces: unchanged `flowchart::subgraph_spacing::{apply_flowchart_node_layout_cleanup, enforce_top_level_subgraph_gap, separate_sibling_subgraphs, evict_non_member_nodes_from_subgraphs, debug_assert_flowchart_node_layout_invariants}`. User: `layout/mod.rs:741-764`.

- [ ] **Step 1: SP-1** with `<id>=a5`.
- [ ] **Step 2: SP-2.**
  - No visibility change: the moved functions are already `pub(in crate::layout)`.
  - In the children, `super::super::{routing::is_horizontal, …}` becomes `crate::layout::…`, and the children use `super::is_region_subgraph` (this module's private copy, which `mod.rs` defines).
- [ ] **Step 3: SP-3.** Expected bindings rows: `subgraph_spacing/{gaps,alignment}.rs: is_region_subgraph -> src/layout/flowchart/subgraph_spacing/mod.rs`. Never the `subgraphs` copy (Global Constraints, imports). Each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A6: Split `flowchart/manual_layout.rs`

**Files:** `src/layout/flowchart/manual_layout.rs` (1,133 lines, 6 tests) → `src/layout/flowchart/manual_layout/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | its consts, `ManualLayoutRanks`, `assign_positions_manual` (518 lines, whole); the existing `use` lines unchanged; `mod centering;` plus a named `use centering::{…}`; `#[cfg(test)] mod tests;` | ≈ 560 |
| `centering.rs` | `median_center`, `weighted_median_center`, `bounded_edge_aware_desired_center`, `node_cross_spacing_half`, `flowchart_label_main_gap_budgets`, `build_ordering_edges`, `balance_rank_cross_offsets` | ≈ 320 |
| `tests.rs` | the old test module, including `make_node_layout`, `make_graph_node` and `make_edge` | ≈ 280 |

**Interfaces:**
- Produces: unchanged `flowchart::manual_layout::{assign_positions_manual, ManualLayoutRanks}`. Users: `layout/mod.rs`, `layered_engine.rs` and `aspect_fold.rs`.

- [ ] **Step 1: SP-1** with `<id>=a6`. Expected: 6 tests.
- [ ] **Step 2: SP-2.**
  - All 7 functions in `centering.rs` become `pub(super)`.
  - In `centering.rs`, `super::super::…` becomes `crate::layout::…` and `super::analysis` becomes `crate::layout::flowchart::analysis`.
  - `tests.rs` adds `use super::centering::{weighted_median_center, node_cross_spacing_half, build_ordering_edges, balance_rank_cross_offsets};`.
- [ ] **Step 3: SP-3.** Each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A7: Split `gitgraph.rs` and `mindmap.rs`

These are the two glob-importing diagram layouts with no unit tests, and they share one pattern. Use one commit per file inside the task, and run SP-3 after each.

**Files:**
- `src/layout/gitgraph.rs` (1,137 lines) → `src/layout/gitgraph/`:

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `use super::*;` (kept); `compute_gitgraph_layout` (511 lines, whole), `default_branch_order`, `measure_gitgraph_text`, `commit_by_id`, `gitgraph_find_closest_parent`, `gitgraph_find_closest_parent_bt`, `gitgraph_find_closest_parent_pos`; `mod positions; mod arrows;` with named `use`s | ≈ 620 |
| `positions.rs` | `gitgraph_calculate_commit_position` … `gitgraph_commit_position`, `update_bounds_line`, `update_bounds_rect`, `update_bounds_points`, `apply_transform_point` | ≈ 230 |
| `arrows.rs` | `gitgraph_arrow_path`, `should_reroute_arrow`, `find_lane` | ≈ 315 |

- `src/layout/mindmap.rs` (1,214 lines) → `src/layout/mindmap/`:

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `use super::*;` (kept); `MindmapPalette`, `MindmapNodeInfo`, `sanitize_mindmap_children` … `place_mindmap_children`, `compute_mindmap_layout`; `mod tidy;` with named `use tidy::{…}` | ≈ 525 |
| `tidy.rs` | the inline `mod tidy_tree { … }` (moved whole, byte for byte), `place_radial_layout`, `MindmapSide`, `CIRCLE_ANCHOR_GAP`, `place_tidy_tree`, `tidy_tree_edge_points`, `clip_to_rect`, `layout_horizontal_subtrees` | ≈ 705 |

**Interfaces:**
- Produces: unchanged `compute_gitgraph_layout` and `compute_mindmap_layout`. They stay `pub(super)` in `X/mod.rs` and stay reachable through `layout/mod.rs`'s globs.

- [ ] **Step 1: SP-1** with `<id>=a7g` (`<old>=src/layout/gitgraph.rs`) and `<id>=a7m` (`<old>=src/layout/mindmap.rs`).
- [ ] **Step 2: SP-2 for gitgraph.**
  - Visibility to `pub(super)`: `gitgraph_set_parallel_bt_pos`, `gitgraph_calculate_position`, `gitgraph_commit_position`, `update_bounds_line`, `update_bounds_rect`, `update_bounds_points`, `gitgraph_arrow_path`, plus `apply_transform_point` if `mod.rs` or `arrows.rs` calls it.
  - The children import from `super::{…}` (for items defined in `gitgraph/mod.rs`) and from the defining module for everything else. Neither child has a glob.
- [ ] **Step 3: SP-3 for gitgraph, then SP-4** (subject `refactor(layout): split gitgraph.rs into gitgraph/`).
- [ ] **Step 4: SP-2 for mindmap.**
  - `place_radial_layout`, `MindmapSide`, `place_tidy_tree` and `tidy_tree_edge_points` become `pub(super)`.
  - `tidy.rs` imports `super::{MindmapNodeInfo, mindmap_subtree_height, …}` by name.
- [ ] **Step 5: SP-3 for mindmap, then SP-4.** Expected for both:
  - `check_split` keys `mod tidy_tree` unchanged;
  - no bindings rows change (neither file defines a homonym);
  - each file is at most 800 lines;
  - both budget entries are dropped.

---

### Task A8: Split `sequence.rs` (shadowing hazard)

**Files:** `src/layout/sequence.rs` (1,678 lines, 2 tests) → `src/layout/sequence/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `use super::*;` (kept); `type Rect`, the 16 `SEQUENCE_*` consts, `SequenceLabelPlacementMode`, `SequenceGeometry` and its impl, `measure_sequence_text`, `sequence_lane_center`, `compute_sequence_lane_centers`, `compute_sequence_layout` (577 lines, whole); `mod labels; mod geom; mod bounds;`; `pub(super) use labels::resolve_sequence_label_positions;`; `pub(super) use bounds::finalize_sequence_layout_bounds;`; `#[cfg(test)] mod tests;` | ≈ 750 |
| `labels.rs` | `resolve_sequence_label_positions` … `sequence_edge_overlap_penalty` | ≈ 490 |
| `geom.rs` | `label_rect`, `rect_overlap_area`, `point_to_polyline_distance`, `point_rect_distance`, `segment_rect_distance`, `polyline_rect_gap`, `point_to_segment_distance`, `distance`, `sequence_segment_intersects_rect`, `point_in_rect`, `sequence_segments_intersect`, `orient`, `on_segment`, `extend_bounds` (all together) | ≈ 185 |
| `bounds.rs` | `finalize_sequence_layout_bounds` | ≈ 215 |
| `tests.rs` | the old test module plus the new test below | ≈ 85 |

**Interfaces:**
- Produces:
  - `crate::layout::sequence::resolve_sequence_label_positions` (used by `label_placement`) and `finalize_sequence_layout_bounds` (used by `layout/mod.rs`), both `pub(in crate::layout)` in their children and re-exported;
  - `sequence_segments_intersect` and `sequence_segment_intersects_rect` (private to `sequence`, `pub(super)` in `geom.rs`).

- [ ] **Step 1: SP-1** with `<id>=a8`. Expected: 2 tests.
- [ ] **Step 2: Write the failing test** in the existing `sequence.rs` test module:

```rust
#[test]
fn sequence_segments_intersect_is_strict_on_touching_input() {
    // orient(a, b, c) is exactly 1e-6: geometry's `<= 1e-6` counts c as touching, sequence's `< 1e-6` does not.
    let (a, b, c, d) = ((0.0, 0.0), (1.0, 0.0), (0.5, 1e-6), (0.5, 1.0));
    assert!(!sequence_segments_intersect(a, b, c, d));
    assert!(crate::layout::geometry::segments_intersect(a, b, c, d));
}
```

Run: `cargo test --locked -p mermaidrs --lib sequence_segments_intersect -q`
Expected: compile error `cannot find function sequence_segments_intersect`.

- [ ] **Step 3: Rename only (allowed edit, decision 3).**
  - In `sequence.rs`, rename `fn segments_intersect` to `sequence_segments_intersect` and `fn segment_intersects_rect` to `sequence_segment_intersects_rect`, with their call sites. Before the rename, `/usr/bin/grep -cw segments_intersect src/layout/sequence.rs` prints `2`.
  - Afterwards, `/usr/bin/grep -nw 'segments_intersect\|segment_intersects_rect' src/layout/sequence.rs` must print nothing.
  - Run the Step 2 test (expected: PASS), then `python3 scripts/compare_renders.py --base m2` (expected: `0 differences`).
  - Commit: `refactor(layout): give sequence's private intersection helpers unique names`.
  - Record `git rev-parse HEAD > target/m25/a8.base`: the split's `check_split` base is this rename commit.
- [ ] **Step 4: SP-2.**
  - `geom.rs` functions used by `labels.rs`, `bounds.rs` or `mod.rs` become `pub(super)`.
  - `labels.rs`' `choose_sequence_center_label_anchor` and `sequence_center_gap_profile` become `pub(super)` for `tests.rs`.
  - `labels.rs` and `bounds.rs` have no glob. They import `super::geom::{…}` and `super::{Rect, SEQUENCE_…}` by name, and import layout-wide names (`Layout`, `TextBlock`, `Theme`, …) through `super::{…}`, which resolves exactly as it did in `sequence.rs`.
  - `tests.rs` adds `use super::geom::{label_rect, polyline_rect_gap, sequence_segments_intersect};` and `use super::labels::{choose_sequence_center_label_anchor, sequence_center_gap_profile};`.
- [ ] **Step 5: SP-3.** Expected:
  - the test list equals the before-list plus `layout::sequence::tests::sequence_segments_intersect_is_strict_on_touching_input: test`;
  - the bindings diff loses the old `sequence.rs` rows for `segments_intersect` and `segment_intersects_rect` (no longer homonyms) and adds no `sequence/` row that resolves to `glob:`;
  - `sequence/mod.rs` is at most 800 lines.
- [ ] **Step 6: SP-4.**

---

### Task A9: Split `subgraphs.rs`

**Files:** `src/layout/subgraphs.rs` (1,892 lines, 9 tests) → `src/layout/subgraphs/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `is_region_subgraph`, `SubgraphTree` and its impl, `top_level_subgraph_indices`, `SubgraphAnchorInfo`, `resolve_subgraph_style`, `build_subgraph_layouts`; the existing `use` lines; `mod` declarations, the re-exports below, `#[cfg(test)] mod tests;` | ≈ 280 |
| `bands.rs` | `apply_subgraph_bands` (312 lines), `apply_orthogonal_region_bands` | ≈ 425 |
| `passes.rs` | `apply_subgraph_node_layout_passes`, `apply_subgraph_direction_overrides`, `subgraph_layout_direction`, `subgraph_layout_config`, `mirror_subgraph_nodes` | ≈ 185 |
| `anchors.rs` | `subgraph_is_anchorable` … `pick_subgraph_anchor_child`, `apply_subgraph_anchors`, `anchor_layout_for_edge`, `anchor_layout_for_edge_towards` | ≈ 255 |
| `sizing.rs` | `flowchart_subgraph_padding`, `flowchart_subgraph_internal_edge_count`, `subgraph_padding_from_label`, `estimate_subgraph_box_size`, `apply_subgraph_anchor_sizes`, `align_subgraphs_to_anchor_nodes` | ≈ 280 |
| `state.rs` | `apply_state_subgraph_layouts` | ≈ 195 |
| `tests.rs` | the old test module | ≈ 370 |

**Interfaces:**
- Produces: `subgraphs/mod.rs` has a `pub(super) use` that re-exports exactly the names used outside `subgraphs` (from a grep at the m2-text tree; the compiler is authoritative):
  - `passes::{apply_subgraph_node_layout_passes, apply_subgraph_direction_overrides}`;
  - `anchors::{subgraph_anchor_id, mark_subgraph_anchor_nodes_hidden, pick_subgraph_anchor_child, apply_subgraph_anchors, anchor_layout_for_edge_towards}`;
  - `sizing::{subgraph_padding_from_label, apply_subgraph_anchor_sizes}`.

  The A-group items stay in `mod.rs` with their current `pub(super)`. Outside users reach all of these through `layout/mod.rs`'s `use subgraphs::*`, and `edge_pipeline`, `route_labels` and `plan` reach `anchor_layout_for_edge_towards` as `super::super::anchor_layout_for_edge_towards`.

- [ ] **Step 1: SP-1** with `<id>=a9`. Expected: 9 tests.
- [ ] **Step 2: SP-2.**
  - The re-exported items become `pub(in crate::layout)`.
  - Formerly-`pub(super)` items used only inside `subgraphs` (`apply_subgraph_bands`, `apply_orthogonal_region_bands`, `align_subgraphs_to_anchor_nodes`, `apply_state_subgraph_layouts`, `anchor_layout_for_edge`) become `pub(super)` with no re-export. `subgraph_layout_direction`, `subgraph_layout_config` and `mirror_subgraph_nodes` stay private in `passes.rs` unless a sibling calls them.
  - Keep `super::ranking::compute_ranks_subset`, `super::routing::is_horizontal` and `super::text::measure_subgraph_label` working in the children as `crate::layout::…`.
- [ ] **Step 3: SP-3.** Expected:
  - the bindings row for `objectives.rs: is_region_subgraph` still resolves to `src/layout/subgraphs/mod.rs` (it was `subgraphs.rs`);
  - `subgraph_spacing`'s rows are unchanged;
  - each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A10: Split `flowchart/path_cleanup.rs`

**Files:** `src/layout/flowchart/path_cleanup.rs` (2,471 lines, 7 tests) → `src/layout/flowchart/path_cleanup/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | the existing `use` lines; `append_path_segments`, `perimeter_route_candidates`, `bump_orthogonal_segment` (private; children see them); `mod` declarations; the 13 re-exports; `#[cfg(test)] mod tests;` | ≈ 150 |
| `crossing_sweep.rs` | `reduce_crossing_sweep`, `reduce_orthogonal_path_crossings` | ≈ 240 |
| `crossing_repair.rs` | `repair_flowchart_orthogonal_crossings`, `best_pair_priority_crossing_candidate`, `orthogonal_crossing`, `best_crossing_notch_candidate`, `crossing_candidate_clearance_variants`, `crossing_notch_candidates`, `outer_crossing_detour_candidates` | ≈ 545 |
| `node_detours.rs` | `flowchart_path_hits_non_endpoint_nodes` … `detour_flowchart_paths_around_non_endpoint_nodes` (research lines 937-1283) | ≈ 360 |
| `subgraph_detours.rs` | research lines 1285-1434, including `flowchart_path_foreign_subgraph_hit_count` and `detour_flowchart_paths_around_foreign_subgraphs` | ≈ 165 |
| `endpoint_reentry.rs` | research lines 1436-1718, including `endpoint_reentry_count`, `flowchart_endpoint_reentry_count`, `flowchart_endpoint_direction_violation_count` and `repair_flowchart_endpoint_reentries` | ≈ 295 |
| `deoverlap.rs` | `flowchart_path_overlap_with_prior`, `deoverlap_flowchart_paths` | ≈ 105 |
| `simplify.rs` | `collapse_axis_aligned_flowchart_handoffs`, then `is_axis_aligned_segment` … `simplify_flowchart_detour_rectangles` (1830-2156) | ≈ 435 |
| `tests.rs` | the old test module (its explicit `use super::{…}` list gains child paths) | ≈ 320 |

**Interfaces:**
- Produces: `pub(in crate::layout) use` of the 13 external functions under unchanged paths `crate::layout::flowchart::path_cleanup::X`:
  - `reduce_orthogonal_path_crossings`, `collapse_axis_aligned_flowchart_handoffs`, `repair_flowchart_orthogonal_crossings`;
  - `flowchart_path_hits_non_endpoint_nodes`, `detour_flowchart_paths_around_non_endpoint_nodes`;
  - `flowchart_path_foreign_subgraph_hit_count`, `detour_flowchart_paths_around_foreign_subgraphs`;
  - `flowchart_endpoint_reentry_count`, `flowchart_endpoint_direction_violation_count`, `repair_flowchart_endpoint_reentries`;
  - `deoverlap_flowchart_paths`, `simplify_flowchart_axis_oscillations`, `simplify_flowchart_detour_rectangles`.

  Users: `edge_pipeline.rs`, `post_route.rs:8-12`, `stage_validation.rs` and the `layout/mod.rs` tests. Part B tasks B2–B4 edit `node_detours.rs`, `crossing_repair.rs` and `deoverlap.rs` by these names.

- [ ] **Step 1: SP-1** with `<id>=a10`. Expected: 7 tests.
- [ ] **Step 2: SP-2.**
  - Private → `pub(super)`: `flowchart_path_non_endpoint_hit_count`, `first_non_endpoint_node_hit` and `node_detour_candidates` (all three in `node_detours.rs`; used by siblings); `best_pair_priority_crossing_candidate` (for tests); `collapse_near_axis_aligned_path` and `collapse_axis_aligned_runs` (for tests).
  - In the children, `super::super::{NodeLayout, geometry, routing, types}` becomes `crate::layout::…`.
- [ ] **Step 3: SP-3.** Expected bindings rows:
  - `endpoint_reentry_count` stays `local` in `endpoint_reentry.rs`, and every other `path_cleanup/` caller resolves it to that file;
  - `segment_intersects_rect` resolves to `src/layout/routing.rs` from every `path_cleanup/` file that calls it;
  - each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A11: Split `routing.rs`

**Files:** `src/layout/routing.rs` (3,002 lines, 3 tests) → `src/layout/routing/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | the existing `use` lines; the geometry re-export at lines 8-12, **byte-identical**; consts 16-106; `PortAxis` … `ReservedRoutingChannel`; `RouteContext`; `RouteEndpoints` and its impl; `PreferredLabelMetrics`; `RouteCandidate`; `RouteCandidateOrderKey`; `EdgeOccupancy` and its impl; `RoutingGrid` and its impl; `GridState`/`GridEntry` and their `Ord`/`PartialOrd` impls; `type Segment`; `mod` declarations; named `pub(super) use {sides,grid,candidates,avoidance,metrics}::{…}`; `#[cfg(test)] mod tests;` | ≈ 500 |
| `sides.rs` | `is_horizontal` … `edge_sides_balanced`; `apply_port_offset` … `anchor_point_for_node` | ≈ 375 |
| `grid.rs` | `routing_cell_size`, `build_routing_grid`, `build_fallback_routing_grid`, `cell_blocked`, `insert_label_via_point`, `compress_path`, `route_edge_with_grid` | ≈ 340 |
| `candidates.rs` | `expand_obstacle` … `route_candidate_better`; `push_route_candidate`, `path_coords_reasonable`, `path_endpoint_intrusions`; `point_segment_distance` … `push_exterior_fallback_candidates` | ≈ 540 |
| `avoidance.rs` | `resolve_route_endpoints`, `route_edge_with_avoidance` (598 lines, whole) | ≈ 650 |
| `metrics.rs` | `path_obstacle_intersections` … `edge_label_anchor_from_points`; `route_self_loop`, `route_self_loop_candidates`; `build_obstacles`, `build_label_obstacles_for_routing`, `edge_pair_key`, `build_edge_pair_counts`, `segment_intersects_rect`; `collinear_overlap_length`, `edge_crossings_with_existing` | ≈ 445 |
| `tests.rs` | the old test module; `use super::*;` plus `use super::candidates::{own_label_score, route_candidate_better};` | ≈ 225 |

**Interfaces:**
- Produces: every name used outside `routing` stays reachable as `crate::layout::routing::X` and through the `layout/mod.rs` and `edge_pipeline` globs. From a grep at the m2-text tree (the compiler is authoritative):
  - `sides.rs`: `is_horizontal`, `side_is_vertical`, `port_axis`, `edge_sides`, `edge_axis_is_horizontal`, `side_slot`, `side_load_for_node`, `bump_side_load`, `edge_sides_balanced`, `port_stub_length`, `port_stub_point`, `ideal_port_pos`, `anchor_point_for_node`;
  - `grid.rs`: `routing_cell_size`, `build_routing_grid`, `insert_label_via_point`, `compress_path`, `route_edge_with_grid`;
  - `candidates.rs`: `polyline_point_distance`;
  - `avoidance.rs`: `route_edge_with_avoidance`;
  - `metrics.rs`: `path_obstacle_intersections`, `path_label_intersections`, `edge_label_anchor_from_points`, `build_obstacles`, `build_label_obstacles_for_routing`, `edge_pair_key`, `build_edge_pair_counts`, `segment_intersects_rect`, `collinear_overlap_length`, `edge_crossings_with_existing`.

  Moved formerly-`pub(super)` items that no grep finds outside `routing` (`apply_port_offset`, `cell_blocked`, `path_coords_reasonable`, `route_self_loop`, `route_self_loop_candidates`) become `pub(super)`, with no re-export. Part B edits `metrics.rs`, `grid.rs` and `avoidance.rs` by these names.

- [ ] **Step 1: SP-1** with `<id>=a11`. Expected: 3 tests.
- [ ] **Step 2: SP-2.**
  - Visibility follows the Global Constraints mapping and research §1.4.
  - Private → `pub(super)`:
    - in `candidates.rs`: `expand_obstacle`, `own_label_score`, `route_candidate_key`, `route_candidate_better`, `push_route_candidate`, `point_segment_distance`, `enforce_preferred_label_via`, `push_preferred_label_detour_candidates`, `push_reserved_channel_candidates`, `push_exterior_fallback_candidates`;
    - in `grid.rs`: `build_fallback_routing_grid`;
    - in `avoidance.rs`: `resolve_route_endpoints`;
    - in `metrics.rs`: `path_obstacle_near_intersections`, `path_label_near_intersections`, `path_existing_proximity_penalty`.
  - Every struct stays in `mod.rs`, so `RouteCandidate`, `RouteCandidateOrderKey`, `EdgeOccupancy.cell`, `RoutingGrid.cell` and `RouteEndpoints`' methods do not widen.
- [ ] **Step 3: SP-3.** Expected:
  - the `point_segment_distance` rows resolve to `src/layout/routing/candidates.rs`, never to `label_placement`'s copy, which has the same argument types in a different order;
  - `segments_intersect` rows in `routing/` resolve to `src/layout/geometry.rs`;
  - the rows of other files that resolved to `src/layout/routing.rs` now name the child that holds the item;
  - `/usr/bin/grep -n "pub(super) use super::geometry" src/layout/routing/mod.rs` shows the re-export unchanged;
  - each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A12: Split `flowchart/edge_pipeline.rs`

**Files:**
- `src/layout/flowchart/edge_pipeline.rs` (3,511 lines, 9 tests) → `src/layout/flowchart/edge_pipeline/`
- Modify: `scripts/check_layout_imports.py`: remove `src/layout/flowchart/edge_pipeline.rs` from `GLOB_ALLOWED`.

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `PortTrack`, `NodeBounds`, the consts, `EndpointRepairScore`, `BRANCHING_FAN_READABILITY_BONUS`, `RoutedSideSearchProfile`, the 4 `*Context` structs, `FlowchartRoutingTier`, `FlowchartRoutingPerformanceProfile`, `PortRouteScore`, `GlobalRouteScore`, `RoutedEdgeBuildContext`; named imports replacing the routing glob; `mod` declarations; `pub(in crate::layout) use routed_edges::build_routed_edges;`; `#[cfg(test)] mod tests;` | ≈ 210 |
| `ports.rs` | `is_branching_port_shape`, `opposite_side`, `use_axis_wide_port_track`, `port_track_for_assignment`, `port_track_node_len`, `port_track_node_start`, `visible_node_bounds`, `enforce_flowchart_endpoint_ports` | ≈ 180 |
| `channels.rs` | `push_reserved_channel`, `build_flowchart_reserved_channels` | ≈ 145 |
| `endpoint_repair.rs` | `collect_other_flowchart_segments`, `endpoint_repair_score`, `score_is_better`, `endpoint_score_repairs_baseline`, `repair_flowchart_endpoint_reentries_by_rerouting` | ≈ 225 |
| `side_choice.rs` | `choose_outer_back_edge_sides` … `branching_fan_side_candidates`, `is_branching_fan_candidate`, `push_unique_side_candidate_limited` … `choose_routed_flowchart_sides` | ≈ 410 |
| `profile.rs` | `flowchart_routing_performance_profile` | ≈ 110 |
| `port_refine.rs` | `port_route_score_is_better`, `effective_edge_endpoint_layouts`, `port_axis_center` … `score_port_route_candidate`, `refine_flowchart_ports_with_route_candidates` | ≈ 540 |
| `global.rs` | `global_route_score_is_better` … `negotiate_flowchart_route_congestion` | ≈ 545 |
| `routed_edges.rs` | `build_routed_edges` (890 lines, whole) | ≈ 930 (the one allowed file over 800) |
| `tests.rs` | the old test module, including the `edge()` and `node()` helpers | ≈ 370 |

**Interfaces:**
- Consumes: the re-export sets of Task A10 (`path_cleanup`) and Task A11 (`routing`).
- Produces: unchanged `flowchart::edge_pipeline::{build_routed_edges, RoutedEdgeBuildContext}` (used by `layout/mod.rs:786-787`). Part B edits `routed_edges.rs`, `endpoint_repair.rs` and `port_refine.rs` by these names.

- [ ] **Step 1: SP-1** with `<id>=a12`. Expected: 9 tests.
- [ ] **Step 2: SP-2.**
  - Visibility: the private → `pub(super)` lists of research §1.2 (groups B–H). `build_routed_edges` stays `pub(in crate::layout)`.
  - Replace `use super::super::routing::*;` in `mod.rs`, and in every child, with named `use crate::layout::routing::{…}` lists.
  - Path edits: `super::super::X` becomes `crate::layout::X`, and `super::{path_cleanup, plan, post_route, roles, route_labels}` becomes `crate::layout::flowchart::{…}`.
  - Every child that uses `stage_validation` carries `#[cfg(debug_assertions)] use crate::layout::flowchart::stage_validation;`.
- [ ] **Step 3: SP-3, plus a debug-path check.** Run `/usr/bin/grep -rn "cfg(debug_assertions)" src/layout/flowchart/edge_pipeline/` and compare it with `git show "$(cat target/m25/a12.base)":src/layout/flowchart/edge_pipeline.rs | /usr/bin/grep -c "cfg(debug_assertions)"`. Expected:
  - every `#[cfg(debug_assertions)]` block is present;
  - `check_layout_imports` reports `0 violations` with the allowlist entry removed;
  - the `node_center` rows resolve to `src/layout/flowchart/edge_pipeline/side_choice.rs`;
  - `routed_edges.rs` is at most 1,000 lines and every other file at most 800.
- [ ] **Step 4: SP-4** (include `scripts/check_layout_imports.py` in `git add`).

---

### Task A13: Split `label_placement.rs`

**Files:** `src/layout/label_placement.rs` (4,530 lines, 21 tests) → `src/layout/label_placement/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | research groups A and B:<br>- consts, `type Rect`, `type EdgeObstacle`, the 4 `Flowchart*`/`CenterLabel*` structs, `ObstacleGrid` and its impl, the penalty consts, `LabelPenaltyContext`, `EndpointLabelAvoidContext`;<br>- `edge_distance_weight`, `center_label_node_obstacle_pad`, `edge_target_distance`, `flowchart_own_gap_allowed`, `sweep_bias`, `edge_label_padding`, `endpoint_label_padding`, `resolve_all_label_positions`, `move_flowchart_labels_off_own_edges`;<br>- `mod` declarations, `pub(crate) use endpoint::edge_endpoint_label_position;`, `#[cfg(test)] mod tests;` | ≈ 400 |
| `center.rs` | `resolve_center_labels` (504 lines, whole), `center_label_overlap_score`, `label_core_rect`, `path_intersects_rect`, `nudge_flowchart_labels_clear_of_own_paths` | ≈ 655 |
| `center_deoverlap.rs` | `deoverlap_flowchart_center_labels` (444 lines, whole), `flowchart_path_span`, `flowchart_entry_label_overlap_score`, `flowchart_pair_separation_candidates`, `flowchart_center_label_candidates` | ≈ 665 |
| `center_tighten.rs` | `center_label_gap_limits` … `enforce_center_label_attachment_caps` (6 functions) | ≈ 600 |
| `center_assignment.rs` | `apply_flowchart_component_assignment`, `solve_flowchart_component_assignment`, `build_flowchart_candidate_set`, `flowchart_entry_components` | ≈ 460 |
| `center_pose.rs` | `edge_relative_pose` … `push_center_unique` (8 functions), `flowchart_center_label_refine_cost` | ≈ 370 |
| `endpoint.rs` | `resolve_endpoint_labels`, `edge_endpoint_label_position`, `edge_endpoint_label_position_with_avoid` | ≈ 320 |
| `geom.rs` | `edge_path_length` … `polyline_rect_distance` (13 functions, including this module's private `segments_intersect`, `segment_intersects_rect`, `point_segment_distance`, `point_rect_distance`, `segment_rect_distance`, `orientation`, `point_on_segment`); `subgraph_label_rect`, `build_label_obstacles`, `build_node_text_obstacles`, `build_edge_obstacles`; `overlap_area` … `clamp_label_center_to_bounds` | ≈ 375 |
| `anchors.rs` | `edge_label_anchor` … `edge_label_bundle_fractions` (7 functions) | ≈ 270 |
| `penalties.rs` | `center_label_hard_max_gap`, `label_penalties`, `candidate_better` | ≈ 145 |
| `tests.rs` | the old test module (21 tests, including `test_label_penalty_context`) | ≈ 435 |

**Interfaces:**
- Produces:
  - unchanged `crate::layout::label_placement::{resolve_all_label_positions, edge_label_padding, endpoint_label_padding, edge_endpoint_label_position}`. Users: `layout/mod.rs`, `render/graph.rs:28`, `render/requirement.rs:7`, `route_labels`, `edge_pipeline/routed_edges.rs` and `manual_layout`;
  - `super::sequence::resolve_sequence_label_positions` stays in `mod.rs` (Task A8 re-export).

- [ ] **Step 1: SP-1** with `<id>=a13`. Expected: 21 tests.
- [ ] **Step 2: SP-2.**
  - Visibility: the private → `pub(super)` lists of research §1.1 (groups C–K). `edge_endpoint_label_position` keeps `pub(crate)`.
  - Never add `use crate::layout::*` or `use crate::layout::geometry::segments_intersect` here: this module's copies have different tolerances.
  - Each child carries an explicit `use super::geom::{…}` / `use super::center_pose::{…}` list.
- [ ] **Step 3: SP-3.** Expected:
  - every `label_placement/` row for `segments_intersect`, `segment_intersects_rect`, `point_segment_distance`, `point_rect_distance`, `segment_rect_distance` and `path_intersects_rect` resolves to `src/layout/label_placement/geom.rs` (or to `center.rs` for `path_intersects_rect`) or is `local`, never to `geometry.rs`, `routing/` or `invariants/`;
  - each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A14: Split `c4.rs`

**Files:** `src/layout/c4.rs` (1,054 lines at the m2-text tree; re-derive at `m2`, because M2 edited it) → `src/layout/c4/`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | `use super::*;` (kept); the `crate::text::measure` import if A still uses it; `BOLD`, `compute_c4_layout`, `C4BoundsData`, `C4BoundsNext`, `C4Bounds` and its impl; `mod shapes; mod text_layout; mod relations;` with named `use`s | ≈ 335 |
| `shapes.rs` | `layout_c4_boundaries`, `layout_c4_shapes` | ≈ 305 |
| `text_layout.rs` | `c4_text_line_height`, `c4_text_layout`, `wrap_text_to_width`, `estimate_text_width`, `c4_char_width_factor` | ≈ 120 |
| `relations.rs` | `c4_intersect_points`, `c4_segment_hits_rect`, `c4_route_around_shapes`, `c4_intersect_point`, `C4Rect`, `resolve_c4_rel_label_offsets`, `c4_rel_label_rect`, `c4_rel_label_score`, `c4_rect_overlap_area` | ≈ 335 |

**Interfaces:**
- Produces: unchanged `compute_c4_layout` (`pub(super)`, reached through `layout/mod.rs`'s glob).

- [ ] **Step 1: SP-1** with `<id>=a14`. If M2 left the text helpers (group C) with different names or added items, map the new items to the group of their callers and record the mapping in the commit body.
- [ ] **Step 2: SP-2.**
  - Private → `pub(super)`: `layout_c4_boundaries`, `layout_c4_shapes` (if `mod.rs` calls it), `c4_text_line_height`, `c4_text_layout`, `estimate_text_width`, `c4_intersect_points`, `c4_route_around_shapes`, `resolve_c4_rel_label_offsets`, and any helper a sibling calls.
  - A child that uses `NORMAL_WEIGHT` or `css_font_weight` imports `crate::text::measure::{…}` itself.
- [ ] **Step 3: SP-3.** Expected: no bindings change, since `c4_*` names are unique; each file is at most 800 lines.
- [ ] **Step 4: SP-4.**

---

### Task A15: Split `layout/mod.rs`, then the Part A exit gate

**Files:**
- `src/layout/mod.rs` (3,096 lines at the m2-text tree; re-derive at `m2`) → `src/layout/mod.rs` plus `graph_layout.rs`, `transform.rs`, `nodes.rs` and `tests/{mod,basics,fixtures,edge_routes}.rs`

| File | Contents | ≈ lines |
|---|---|---|
| `mod.rs` | the module tree, globs and uses (unchanged, plus `mod graph_layout; mod nodes; mod transform;` and named `use graph_layout::{…}; use nodes::{…}; use transform::{…};`), consts, `LayoutStageMetrics` and its impl, `compute_layout`, `compute_layout_with_metrics`, `normalize_graph_for_layout`, `include_rect_bounds`, `translate_graph_layout`, `finalize_graph_label_bounds`, `#[cfg(test)] mod tests;` | ≈ 450 |
| `graph_layout.rs` | `compute_flowchart_layout` (369 lines), `assign_positions`, `separate_state_pseudostate_markers`, `push_non_members_out_of_subgraphs`, `requirement_edge_label_text` | ≈ 600 |
| `transform.rs` | `bounds_without_padding`, `bounds_with_edges`, `apply_preferred_aspect_ratio_layout`, `reanchor_edge_endpoints`, `scale_graph_geometry`, `graph_layout_dimensions`, `apply_direction_mirror`, `normalize_layout` | ≈ 330 |
| `nodes.rs` | `resolve_edge_style`, `sanitize_stroke_width`, `merge_edge_style`, `resolve_node_style`, `build_node_layout`, `build_graph_node_layouts`, `merge_node_style`, `shape_padding_factors`, `has_divider_line`, `shape_size` | ≈ 265 |
| `tests/mod.rs` | the old test `use` lines (including Task A2's named imports); helpers `point_inside_node_strict`, `segment_hits_node_interior`, `endpoint_reenters_node`, `labeled_layout_edge`, `has_axis_oscillation`, `make_node`, `make_edge`; `mod basics; mod fixtures; mod edge_routes;` | ≈ 140 |
| `tests/basics.rs` | normalize/mirror/places/subgraphs/assign_positions/edge_style tests (research lines 1647-1654, 1684-1934, 2476-2586) | ≈ 375 |
| `tests/fixtures.rs` | cycle/opaque/dense/ER fixture tests (1935-2213, 2239-2475, 2587-2655, 2696-2761); its 13 `include_str!("../../tests/…")` become `"../../../tests/…"` | ≈ 660 |
| `tests/edge_routes.rs` | path_bend/anchor/rank_edges/routing/grid tests (2762-3096) | ≈ 340 |

**Interfaces:**
- Produces: unchanged public API (`compute_layout`, `compute_layout_with_metrics`, `LayoutStageMetrics`, `pub use invariants::…`, `pub use types::*` and `pub use flowchart::layered_engine::…`), and every name the sibling files reach through `use super::*` or `super::super::X`.

- [ ] **Step 1: SP-1** with `<id>=a15`. Expected: 42 tests under `layout::tests::`. Any item M2 added to `mod.rs` and this table does not name stays in `mod.rs`. If that pushes `mod.rs` over 800 lines, stop and report.
- [ ] **Step 2: SP-2.**
  - `pub(super)` (= `crate::layout`): `compute_flowchart_layout` (used by kanban through the glob), `assign_positions`, `apply_preferred_aspect_ratio_layout`, `resolve_node_style`, `build_node_layout`, `build_graph_node_layouts`, `merge_node_style` (named import at `subgraphs/mod.rs`) and `shape_size`.
  - Already `pub(in crate::layout)` and unchanged: `resolve_edge_style`, `bounds_with_edges`, `apply_direction_mirror`, `normalize_layout`.
  - `graph_layout.rs`, `transform.rs` and `nodes.rs` have no glob. They import every name through `super::{…}`, which resolves in `layout/mod.rs`'s scope exactly as the code did before the move.
  - The test files under `tests/` may use `use super::*;`. `tests/fixtures.rs` also needs Task A2's named `segments_intersect` and `segment_intersects_rect` imports.
- [ ] **Step 3: SP-3 with a changed test-name rule.** Test paths move from `layout::tests::x` to `layout::tests::{basics,fixtures,edge_routes}::x`, so compare last segments:

```
awk -F'::' '{print $NF}' target/m25/a15.tests-before | sort > target/m25/a15.names-before
cargo test --locked -p mermaidrs --all-features --lib -- --list 2>/dev/null | /usr/bin/grep ': test$' | awk -F'::' '{print $NF}' | sort | diff target/m25/a15.names-before -
```

Expected:
- an empty diff, with the total count unchanged;
- `check_split --old src/layout/mod.rs --new src/layout/mod.rs src/layout/graph_layout.rs src/layout/transform.rs src/layout/nodes.rs src/layout/tests` reports `0 missing, 0 added, 0 changed`. The `tests/*` keys are `tests::…`, and the deeper `include_str!` paths are normalized by Task A1's `../` rule;
- each file is at most 800 lines.
- [ ] **Step 4: SP-4.**
- [ ] **Step 5: Part A exit gate.** Run:

```
cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings \
&& cargo check --locked -p mermaidrs --no-default-features && cargo check --locked -p mermaidrs --no-default-features --features png \
&& cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast \
&& cargo test --locked -p mermaidrs --no-default-features --lib && cargo test --locked --workspace --doc --all-features \
&& python3 scripts/check_repo.py && python3 -m unittest discover -s scripts/tests && python3 scripts/check_file_sizes.py \
&& python3 scripts/check_layout_imports.py && cargo package --locked -p mermaidrs
python3 scripts/compare_renders.py --base m2
python3 -c "import json;print(sorted(json.load(open('scripts/file_size_budget.json'))['exceptions']))"
find src/layout -name '*.rs' -exec wc -l {} + | sort -n | tail -5
```

Expected:
- all green;
- `293 fixtures, 0 differences`;
- the budget holds exactly `['src/config/load.rs', 'src/config/merge.rs', 'src/render/graph.rs']`;
- the largest layout file is `edge_pipeline/routed_edges.rs` at 1,000 lines or fewer.

- [ ] **Step 6: Tag and hand to the owner.** Run `git tag m25-split`. Ask the owner to push the branch, so that CI runs the snapshot gate (ubuntu-24.04, `tests/snapshots/` unchanged), the instruction budget and the three-OS tests. Part B starts only after that CI run is green.

---

# Part D – Break up the three giant functions (output-neutral, added 2026-11-29 at the owner's request)

Three files outside `src/layout` stay over 1,000 lines because each is essentially one function: `src/config/load.rs` (`load_config_with_theme`, 1,270 lines), `src/config/merge.rs` (`merge_init_config`, 1,050 lines) and `src/render/graph.rs` (`render_svg_with_dimensions`, 1,434 lines). Moving whole items cannot shrink them, so Part D changes the code *inside* the functions — extracting per-section/per-stage helpers — under a stronger proof than Part A. `src/config/diagrams.rs` (989 lines, 11 under the limit) is split by moving whole items (Part A rules, `check_split.py`).

Part D runs after Part A's exit gate (tag `m25-split`) and before Part B. It must not change any output or behaviour:
- `compare_renders --base m25-split` → 293 fixtures, 0 differences; snapshots untouched; `tests/i18n_suite.rs` green.
- **Golden behaviour for the config functions.** Before refactoring, record the `Debug` output of the resulting `Config` (theme + layout + render) for a corpus of inputs into `target/m25/config-golden/` at the task base: every `%%{init}%%` directive found in `tests/fixtures`, `docs/comparison_sources`, `benches/fixtures` and `tests/i18n/fixtures`; every `--configFile` JSON under `tests/` and `docs/`; every theme name; plus a generated set that sets each documented config key (one key per input, valid and invalid values, wrong JSON types, nested objects, null). The refactored function must reproduce every recorded `Debug` string byte for byte (a test `config_refactor_matches_golden` that is run at the task head against the base's recorded files; the recorder and the corpus generator are committed under `tests/config_golden/`, the recorded outputs are not).
- Helpers are extracted by cut-and-paste of contiguous statement blocks with the same order of side effects; no reordering, no deduplication of similar blocks in the same task (a later task may deduplicate with its own golden proof).
- File sizes: each resulting file ≤ 800 lines; the three budget entries are removed.

### Task D1: Split `config/diagrams.rs` (move whole items, Part A rules)
### Task D2: `config/load.rs` — extract one helper per config section from `load_config_with_theme` (golden proof above)
### Task D3: `config/merge.rs` — extract one helper per init-directive section from `merge_init_config` (golden proof above)
### Task D4: `render/graph.rs` — extract one function per drawing stage (clusters, edges, nodes, labels, defs/markers, final assembly) from `render_svg_with_dimensions`; proof = byte-identical renders + snapshots + `tests/i18n_suite.rs`

Each D task follows SP-1…SP-4 where applicable (SP-3's `check_split` only for D1) and records the golden files in SP-1.

# Part E – Break up every remaining function over 200 lines (output-neutral, added 2026-11-29 at the owner's request)

Goal: clean code and deep modules, not just short files. Part A moves whole functions, so after it the giant functions still exist in their own files. After Part D, 33 functions are still over 200 lines (measured at c6d71ce with `check_split.py --list`; line counts include doc comments):

| Function | File (pre-split path) | Lines |
|---|---|---|
| build_routed_edges | `src/layout/flowchart/edge_pipeline.rs` | 890 |
| validate_layout_invariants | `src/layout/invariants.rs` | 635 |
| route_edge_with_avoidance | `src/layout/routing.rs` | 598 |
| compute_sequence_layout | `src/layout/sequence.rs` | 577 |
| compute_sankey_layout | `src/layout/sankey.rs` | 536 |
| assign_positions_manual | `src/layout/flowchart/manual_layout.rs` | 518 |
| compute_gitgraph_layout | `src/layout/gitgraph.rs` | 511 |
| resolve_center_labels | `src/layout/label_placement.rs` | 504 |
| deoverlap_flowchart_center_labels | `src/layout/label_placement.rs` | 444 |
| parse_state_diagram | `src/parser/state.rs` | 427 |
| shape_svg | `src/render/shapes.rs` | 374 |
| compute_flowchart_layout | `src/layout/mod.rs` | 369 |
| compute_architecture_layout | `src/layout/architecture.rs` | 335 |
| apply_subgraph_bands | `src/layout/subgraphs.rs` | 312 |
| parse_sequence_diagram | `src/parser/sequence.rs` | 301 |
| compute_journey_layout | `src/layout/journey.rs` | 295 |
| compute_timeline_layout | `src/layout/timeline.rs` | 293 |
| render_pie | `src/render/pie.rs` | 287 |
| render_gitgraph | `src/render/gitgraph.rs` | 281 |
| compute_gantt_layout | `src/layout/gantt.rs` | 268 |
| process_c4_line | `src/parser/c4.rs` | 262 |
| gitgraph_arrow_path | `src/layout/gitgraph.rs` | 260 |
| compute_mindmap_layout | `src/layout/mindmap.rs` | 245 |
| render_er_node | `src/render/er.rs` | 243 |
| render_gantt | `src/render/gantt.rs` | 237 |
| tighten_center_label_gaps | `src/layout/label_placement.rs` | 237 |
| compute_pie_layout | `src/layout/pie.rs` | 229 |
| refine_flowchart_ports_with_route_candidates | `src/layout/flowchart/edge_pipeline.rs` | 222 |
| render_requirement | `src/render/requirement.rs` | 221 |
| compute_xychart_layout | `src/layout/xychart.rs` | 219 |
| render_sankey | `src/render/sankey.rs` | 218 |
| finalize_sequence_layout_bounds | `src/layout/sequence.rs` | 209 |
| compute_c4_layout | `src/layout/c4.rs` | 205 |

Rules (same proof standard as Part D):
- Runs after Part D and **before Part B**, because the routing functions Part B optimises are easier to change safely once decomposed. Re-measure the list at the start (`scripts/check_split.py --list` over `src/**/*.rs`); paths will have moved in Part A.
- Target: no function over 200 lines anywhere in `src/` (tests excluded); functions over 120 lines get a one-line justification in the task report if left. Each extracted helper has one job and a name that says it; prefer passing a small context struct over long parameter lists, and remove the `#[allow(clippy::too_many_arguments)]` suppressions where the context struct makes them unnecessary.
- Extraction is cut-and-paste of contiguous statement blocks in their original order; no reordering of side effects, no merging of similar blocks, no float-expression rewrites (bit-identical results). Iteration order over hash maps must stay as it was.
- Proof per task: `compare_renders --base <task base>` → 293 fixtures, 0 differences; snapshots untouched; `tests/i18n_suite.rs` green; full test suite green in debug and `--no-default-features`; instruction budget green. For layout functions also run `scripts/dense_outputs.py check` once Task B1 exists — until then, record the B1 generator's dense outputs at the Part E base with the same script logic (or the plan's Rust generator) and compare.
- One task per function or per tightly coupled group in one module (about 10–15 tasks); smallest-risk first, the routing core (`build_routed_edges`, `route_edge_with_avoidance`) last.
- A new `scripts/check_fn_sizes.py` (added in the first Part E task, run in CI like `check_file_sizes.py`) enforces the 200-line cap with a shrink-only exceptions list that Part E empties.

# Part B – Routing speed

### Task B1: Dense baselines (output bytes, timing, Criterion, profile) – output-neutral

**Files:**
- Create: `scripts/dense_outputs.py`, `scripts/tests/test_dense_outputs.py`, `benches/baselines/m25-split-dense-outputs-arm64-Darwin.json`
- Modify: `src/layout/tests/mod.rs` (add the Rust generator used by B3/B4 equivalence tests)

**Interfaces:**
- Consumes: `compare_renders.add_worktree`, `build` and `remove_worktree` (imported as `cr`, as in `instruction_budget.py`).
- Produces:
  - `dense_flowchart_source(nodes: int, extra_edges: int) -> str`, byte-identical to `benches/renderer.rs:69-94`.
  - `CASES`, the list of `(name, source, config_json | None)`:
    - `dense_40_80`, `dense_60_180` and `dense_80_320`, with the default config (grid router on);
    - `dense_40_80_heuristic`, `dense_60_180_heuristic` and `dense_80_320_heuristic`, with `{"flowchart":{"routing":{"enableGridRouter":false}}}` passed via `-c`;
    - `perf_ascii_40` (`tests/perf/flowchart_ascii_40.mmd`) and `perf_km_40` (`tests/perf/flowchart_km_40.mmd`).
  - `differences(base: dict[str, str], head: dict[str, str]) -> list[str]` and `baseline_matches(baseline: dict, machine: str, system: str) -> bool`.
  - CLI:
    - Every subcommand first writes the generated inputs to `target/dense-outputs/inputs/<case>.mmd` and the heuristic config to `target/dense-outputs/inputs/heuristic.json`.
    - `record [--ref REF] [--name NAME]` builds REF (default `HEAD`) as release-fast and renders every case with `mmdr -i <in> -o <out.svg> -e svg --timing [-c cfg]`. It writes `benches/baselines/<NAME>-dense-outputs-<machine>-<system>.json`, shaped `{"name", "ref": <sha>, "machine", "system", "cases": {case: {"sha256", "bytes", "total_us", "layout_stage_us": {…}}}}`, and the SVGs to `target/dense-outputs/<sha>/<case>.svg`.
    - `check --baseline FILE` builds HEAD, renders, writes `target/dense-outputs/head/<case>.svg`, prints `DIFF <case>` lines and then `<N> cases, <D> differences`, and exits 1 if D > 0. It exits 2 if `baseline_matches` is false.
    - `time [--runs 3] [--case NAME]… [--json OUT]` builds HEAD and prints one row per case: the median of `total_us`, `layered_layout_us`, `port_assignment_us`, `edge_routing_us` and `label_placement_us`, in ms.
  - Rust: `#[cfg(test)] pub(in crate::layout) fn dense_flowchart_source(nodes: usize, extra_edges: usize) -> String` in `src/layout/tests/mod.rs`, a copy of the bench generator.

- [ ] **Step 1: Write the failing tests**

```python
def test_dense_source_edge_counts(self):
    for (n, e), edges in {(40, 80): 119, (60, 180): 239, (80, 320): 399}.items():
        self.assertEqual(do.dense_flowchart_source(n, e).count(" --> "), edges)
def test_dense_source_head_and_tail(self):
    src = do.dense_flowchart_source(80, 320)
    self.assertTrue(src.startswith("flowchart LR\n  N0[Node 0]\n") and src.endswith("  N4 --> N19\n"))
    self.assertTrue(do.dense_flowchart_source(60, 180).endswith("  N3 --> N13\n"))
    self.assertTrue(do.dense_flowchart_source(40, 80).endswith("  N2 --> N8\n"))
def test_heuristic_cases_disable_grid_router(self):
    cfgs = {name: cfg for name, _, cfg in do.CASES if name.endswith("_heuristic")}
    self.assertEqual(len(cfgs), 3)
    for cfg in cfgs.values():
        self.assertEqual(json.loads(cfg), {"flowchart": {"routing": {"enableGridRouter": False}}})
def test_check_refuses_other_machine(self):
    self.assertFalse(do.baseline_matches({"machine": "arm64", "system": "Darwin"}, "x86_64", "Linux"))
def test_differences_lists_changed_and_missing_cases(self):
    self.assertEqual(do.differences({"a": "1", "b": "2"}, {"a": "1", "b": "3", "c": "4"}), ["b", "c"])
```

```rust
// src/layout/tests/mod.rs
#[test]
fn dense_flowchart_source_matches_bench_shape() {
    let src = dense_flowchart_source(80, 320);
    assert_eq!(src.matches(" --> ").count(), 399);
    assert!(src.ends_with("  N4 --> N19\n"));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest discover -s scripts/tests -v; cargo test --locked -p mermaidrs --lib dense_flowchart_source -q`
Expected: `No module named 'dense_outputs'`, and `cannot find function dense_flowchart_source`.

- [ ] **Step 3: Implement both** (stdlib only, following `compare_renders.py`'s build and worktree handling)
- [ ] **Step 4: Run the tests, then record the baselines at `m25-split`**

Run: `python3 -m unittest discover -s scripts/tests -v && python3 scripts/dense_outputs.py record --ref m25-split --name m25-split && python3 scripts/dense_outputs.py check --baseline benches/baselines/m25-split-dense-outputs-arm64-Darwin.json`

Expected:
- the tests pass;
- `record` writes 8 cases (`dense_80_320` takes about 70 s);
- `check` at HEAD, which equals `m25-split` plus this task's test-only and script changes, prints `8 cases, 0 differences`.

Also run `check` twice in a row to prove determinism: `0 differences` both times.

- [ ] **Step 5: Record speed numbers** (on the owner's machine, with nothing else heavy running)

```
python3 scripts/dense_outputs.py time --runs 3 --json target/m25/time-m25-split.json
MMDR_RUN_CRITERION_BENCHES=1 cargo bench --locked --features benchmark --bench renderer -- 'layout_edge_routing/dense_80_320'
```

The Criterion run uses the harness defaults: 10 samples, about 11 minutes, the same settings as `benches/baselines/m0-dense-arm64-Darwin.json`.

Expected: `dense_80_320` takes about 68 s, matching M0's 67.96 s within ±25 %. Record `layered_layout_us` against `edge_routing_us`. If `layered_layout_us` is more than 30 % of `total_us`, note it for Task B7, because routing work alone cannot then reach the target.

- [ ] **Step 6: Profile once.**
  - Build with `CARGO_PROFILE_RELEASE_FAST_DEBUG=line-tables-only cargo build --locked --profile release-fast --bin mmdr` (debug info does not change output; this binary is used only for profiling).
  - Run `samply record --save-only -o target/m25/profile-m25-split.json.gz target/release-fast/mmdr -i target/dense-outputs/inputs/dense_80_320.mmd -o /dev/null -e svg`. `samply` must already be installed. Otherwise use macOS `sample <pid> 60 -file target/m25/profile-m25-split.txt`.
  - Write the top 15 functions by inclusive time, mapped to H1–H12, into the commit body.
  - Expected: H1–H5 dominate. If a hot spot that B2–B6 target takes less than 2 % of the samples, Task B7 records that task as skipped.
- [ ] **Step 7: Commit** the script, its tests, the Rust test helper and the baseline JSON. Put the Step 5 timing table and the Step 6 profile summary in the body. Subject: `bench: dense routing byte baselines, timings and profile at m25-split`.

---

### Task B2: Allocation-free node hit tests (N6) and per-edge endpoint layouts computed once (N7) – output-neutral

**Files:**
- Modify: `src/layout/flowchart/path_cleanup/node_detours.rs`; `src/layout/flowchart/edge_pipeline/{port_refine,routed_edges,endpoint_repair,global}.rs`
- Test: the gates only. N6 is identical by construction, because `routing::segment_intersects_rect` is a one-line forwarder to `geometry::segment_intersects_rect_bounds`. N7 is a cache of a pure function of immutable inputs.

**Interfaces:**
- Consumes: Task A10 and Task A12 file layout; Task B1 `dense_outputs.py check`.
- Produces:
  - `pub(super) fn endpoint_layouts_for_edges(graph: &Graph, nodes: &BTreeMap<String, NodeLayout>, subgraphs: &[SubgraphLayout]) -> Vec<Option<(NodeLayout, NodeLayout)>>` in `port_refine.rs`;
  - the callers that used `effective_edge_endpoint_layouts(graph, nodes, subgraphs, edge)` index the precomputed vector by edge index instead.

- [ ] **Step 1: Baseline.** Run `git rev-parse HEAD > target/m25/b2.base` and `python3 scripts/dense_outputs.py time --runs 3 --json target/m25/time-b2-before.json`.
- [ ] **Step 2: N6.**
  - In `flowchart_path_hits_non_endpoint_nodes`, `flowchart_path_non_endpoint_hit_count`, `first_non_endpoint_node_hit` and the other `Obstacle { id: node.id.clone(), … }` hit tests in `node_detours.rs`, replace the throwaway `Obstacle` with `crate::layout::geometry::segment_intersects_rect_bounds(a, b, (node.x, node.y, node.width, node.height))`.
  - Where a hit set is only counted, use a `BTreeSet<&str>`.
  - Where an id is returned or stored, allocate it only on a hit, building the same string as today.
- [ ] **Step 3: N7.**
  - First confirm that `build_routed_edges` holds `nodes` and `subgraphs` as shared references for its whole body: `/usr/bin/grep -n "&mut" src/layout/flowchart/edge_pipeline/routed_edges.rs`. Expected: no `&mut` on `nodes` or `subgraphs`. If there is one, stop and report.
  - Compute `endpoint_layouts_for_edges` once at the top of `build_routed_edges` and thread `&[Option<(NodeLayout, NodeLayout)>]` to every caller that passes the same `graph`, `nodes` and `subgraphs`. A caller with different inputs keeps the direct call; list such callers in the commit body.
- [ ] **Step 4: Gates.** Run SP-3's cargo, `compare_renders` and file-size lines, then `python3 scripts/check_layout_imports.py` and `python3 scripts/dense_outputs.py check --baseline benches/baselines/m25-split-dense-outputs-arm64-Darwin.json`. Expected:
  - all green;
  - `293 fixtures, 0 differences`;
  - `8 cases, 0 differences`;
  - no file over 1,000 lines. If `routed_edges.rs` would exceed it, first move a helper out in a separate output-neutral commit that `check_split.py` verifies.
- [ ] **Step 5: Measure.** Run `python3 scripts/dense_outputs.py time --runs 3 --json target/m25/time-b2-after.json`. Expected: no case slower than before by more than 5 %.
- [ ] **Step 6: Commit.** Subject: `perf(layout): allocation-free node hit tests, endpoint layouts once per edge`. Put the before/after table in the body.

---

### Task B3: Crossing repair: hoist per-route baselines (N1) and skip disjoint route pairs (N2) – output-neutral

**Files:**
- Modify: `src/layout/flowchart/path_cleanup/crossing_repair.rs`
- Test: `src/layout/flowchart/path_cleanup/tests.rs`

**Interfaces:**
- Produces:
  - `struct RepairBaseline { other_segments: Vec<Segment>, crossings: usize }` (private to `crossing_repair.rs`);
  - `best_crossing_notch_candidate(…, baseline: &RepairBaseline)` and `best_pair_priority_crossing_candidate(…, baseline: &RepairBaseline)`, which take the precomputed baseline in place of rebuilding `other_segments` and recounting.

- [ ] **Step 1: Write the failing equivalence test.**
  - Copy today's `repair_flowchart_orthogonal_crossings`, `best_crossing_notch_candidate` and `best_pair_priority_crossing_candidate` verbatim into `#[cfg(test)] mod reference` inside `tests.rs`.
  - Add the test below:

```rust
#[test]
fn crossing_repair_matches_reference_on_dense_l_routes() {
    for (n, e) in [(12, 16), (20, 30)] {
        let (graph, nodes, subgraphs) = parsed_layout(&crate::layout::tests::dense_flowchart_source(n, e));
        let mut fast = l_routes(&graph, &nodes); // [(fx, fy), (tx, fy), (tx, ty)] from node centers
        let mut slow = fast.clone();
        let config = LayoutConfig::default();
        repair_flowchart_orthogonal_crossings(&graph, &nodes, &subgraphs, &mut fast, &config);
        reference::repair_flowchart_orthogonal_crossings(&graph, &nodes, &subgraphs, &mut slow, &config);
        assert_eq!(bits(&fast), bits(&slow), "dense_{n}_{e}");
    }
}
```

  `bits` maps each point to `(x.to_bits(), y.to_bits())`. `parsed_layout` returns the parsed `Graph`, `layout.nodes` and `layout.subgraphs` from `compute_layout`.

  Run: `cargo test --locked -p mermaidrs --lib crossing_repair_matches_reference -q`
  Expected: PASS before any change, which proves the harness. It must finish in under 5 s in debug; if it does not, drop `(20, 30)`.

  Then pass the fast side a config with `node_spacing` doubled, which changes the repair margin, and confirm the test fails. This proves the test can see a difference. Revert that change.
- [ ] **Step 2: Implement N1.**
  - In the first loop, keep a per-rescan `Vec<Option<RepairBaseline>>` indexed by `repair_idx`, filled lazily. It is valid for the whole rescan, because an accepted candidate breaks out of `'pairs`.
  - When `baseline.crossings == 0`, skip every `fixed_idx` and segment for that `repair_idx`. `best_crossing_notch_candidate` returns `None` there regardless of them.
  - In the pair-priority pass, build each `repair_idx`'s baseline on first use, and drop all cached baselines whenever any route changes.
- [ ] **Step 3: Implement N2.** Before the `kf × kr` `orthogonal_crossing` loop, skip a `(fixed, repair)` pair whose route bounding boxes do not overlap. `orthogonal_crossing` needs a strict interior crossing (`EPS = 1e-3` inside both ranges), so disjoint boxes can never produce one. Compute the boxes once per rescan.
- [ ] **Step 4: Run the test and the gates.** Run the Step 1 test (expected: PASS), then the Task B2 Step 4 gates. Expected: `0 differences` and `8 cases, 0 differences`.
- [ ] **Step 5: Measure and commit.** Run `dense_outputs.py time --runs 3`. Commit with the before/after table. Subject: `perf(layout): crossing repair reuses per-route baselines and skips disjoint pairs`.

---

### Task B4: Segment-pair pruning in crossing, overlap and proximity sums (N3, N4) – output-neutral

**Files:**
- Modify: `src/layout/routing/metrics.rs` (`edge_crossings_with_existing`, `path_existing_proximity_penalty`) and `src/layout/flowchart/path_cleanup/deoverlap.rs` (`flowchart_path_overlap_with_prior`)
- Test: `src/layout/routing/tests.rs`, `src/layout/flowchart/path_cleanup/tests.rs`

**Interfaces:**
- Produces:
  - `pub(super) fn boxes_apart(a1: (f32, f32), a2: (f32, f32), b: (f32, f32, f32, f32), margin: f32) -> bool` in `metrics.rs`;
  - `const PAIR_PRUNE_MARGIN: f32 = 1e-2;`.

  Every pruned pair is one that today contributes `false` / exactly `+0.0`. The surviving pairs are visited in the original nested order (query segment outer, existing segment inner, ascending index), so f32 sums are bit-identical.

- [ ] **Step 1: Write the failing equivalence tests.**
  - Copy today's three function bodies into `#[cfg(test)]` reference functions.
  - Generate 20,000 deterministic cases from a fixed-seed LCG. They include:
    - shared endpoints within 1e-6;
    - exactly collinear overlapping segments;
    - boxes touching;
    - gaps of 1e-3, 1e-2 and 1e-1;
    - segments of length 1e-3 and 1e3;
    - clearances of 0, 4 and 12.

```rust
#[test]
fn pruned_crossings_match_reference_bitwise() {   // (count, overlap.to_bits()) equal on every case
}
#[test]
fn pruned_proximity_penalty_matches_reference_bitwise() {   // penalty.to_bits() equal on every case
}
#[test]
fn pruned_prior_overlap_matches_reference_bitwise() {   // in path_cleanup/tests.rs
}
```

  Run them before changing anything. Expected: PASS, which proves the harness. Then make the production functions temporarily prune with a margin of `-1.0`, which drops pairs that do overlap. Confirm that at least one test fails, then revert.
- [ ] **Step 2: Implement.**
  - Per call, compute the query path's box once.
  - Pre-filter `existing` into ascending survivor indices with `!boxes_apart(path box, segment, margin)`, where the margin is `PAIR_PRUNE_MARGIN` for crossings and overlap and `clearance * (1.0 + 1e-3) + PAIR_PRUNE_MARGIN` for proximity.
  - Then run the original nested loops over the survivors only, with the original per-pair test kept unchanged.
- [ ] **Step 3: Run the tests and the gates** (as in Task B2 Step 4). Expected: all equivalence tests pass, `0 differences`, `8 cases, 0 differences`.
- [ ] **Step 4: Measure and commit.** Subject: `perf(layout): prune far segment pairs before crossing and proximity tests`.

---

### Task B5: Flat segment buffer for "all other routes" (N5) – output-neutral, profile-gated

Run this task only if B4's profile or timing still shows `collect_other_flowchart_segments` or the `other_segments` rebuilds at 5 % or more of `edge_routing_us`. Otherwise record it as "skipped: <share> %" in Task B7.

**Files:** `src/layout/flowchart/edge_pipeline/endpoint_repair.rs`, `src/layout/flowchart/path_cleanup/{crossing_repair,simplify}.rs`, `src/layout/routing/{metrics,avoidance}.rs`

**Interfaces:**
- Produces:
  - `pub(in crate::layout) struct SegmentBuffer { segs: Vec<Segment>, owner: Vec<std::ops::Range<usize>> }` in `routing/metrics.rs`, with `fn from_routes(routes: &[Vec<(f32, f32)>]) -> Self` and `fn others(&self, idx: usize) -> [&[Segment]; 2]` (the slices before and after `idx`'s range);
  - `edge_crossings_with_existing_parts(points: &[(f32, f32)], parts: [&[Segment]; 2]) -> (usize, f32)`, iterating `parts[0]` and then `parts[1]`, which is the same order as today's skip-one loop.

- [ ] **Step 1: Write the failing test.** `edge_crossings_with_existing_parts_matches_single_slice`: on Task B4's generated routes, for every `idx`, `edge_crossings_with_existing_parts(p, buf.others(idx))` must equal, bitwise, `edge_crossings_with_existing(p, &collect_other_flowchart_segments(routes, idx))`. Run it. Expected: it fails to compile.
- [ ] **Step 2: Implement** the buffer and the parts variant. Switch the callers. Rebuild the buffer after any accepted route change.
- [ ] **Step 3: Run the test, the gates and the measurement; commit.** Subject: `perf(layout): flat segment buffer for other-route scans`.

---

### Task B6: Cached fallback grid (N8) and a per-edge obstacle filter (N9) – output-neutral, profile-gated

Run each half only if the profile shows its hot spot (H10 or H4's obstacle filtering) at 2 % or more. Otherwise record it as skipped in Task B7.

**Files:** `src/layout/routing/{grid,avoidance,candidates}.rs`, `src/layout/routing/mod.rs` (`RouteContext` gains one field), `src/layout/flowchart/edge_pipeline/routed_edges.rs`

**Interfaces:**
- Produces:
  - `RouteContext` gains `fallback_grid: Option<&'a RoutingGrid>`, built once per `build_routed_edges` from the same inputs `build_fallback_routing_grid` uses today;
  - `route_edge_with_avoidance` uses it when present, and otherwise builds as today;
  - the per-edge filtered obstacle list is computed once before candidate generation and passed by slice. The filter predicate and the obstacle order stay unchanged.

- [ ] **Step 1: Write the failing test.** `cached_fallback_grid_equals_fresh_grid`: `build_fallback_routing_grid(...)` called twice with the same inputs gives `cell`, dimensions and blocked cells that are equal, which proves determinism. Then, `route_edge_with_avoidance` with the cache and without it returns bitwise-equal points on the dense_20_30 inputs.
- [ ] **Step 2: Implement N8, run the test and the gates, then implement N9 and run them again.**
- [ ] **Step 3: Measure and commit.** Subject: `perf(layout): reuse the fallback routing grid and per-edge obstacle filter`.

---

### Task B7: Measure against the target and decide on output-changing work

**Files:** none changed. The output is a written report in the conversation with the owner, and the same text goes in the next commit body.

- [ ] **Step 1: Measure.** Run `python3 scripts/dense_outputs.py time --runs 3 --json target/m25/time-b7.json` and compare it with `target/m25/time-m25-split.json`. Re-profile as in Task B1 Step 6.
- [ ] **Step 2: Report a table** with one row per case: ms at `m25-split`, ms now, the speed-up, and the share taken by the layered, routing and label stages. Add one line per Part B task: done, or skipped with the measured share.
- [ ] **Step 3: Decide.**
  - If `dense_80_320` (default config) is under 10 s and no other case regressed by more than 5 %, Part B ends: go to Task B9.
  - Otherwise, propose to the owner the output-changing candidates from research §4.3 (C1–C7) that the profile ranks highest, with the expected gain from the profile share. Never start an output-changing task without the owner choosing it.
  - The likely first two are C4 (`fast_route` in the main loop for the Linear tier, or a smaller offset fan) and C1 (continue scanning after a successful crossing repair instead of restarting at (0,0)).
  - If `layered_layout_us` dominates, say so and propose a separate investigation instead of routing changes.

---

### Task B8 (template, 0–n instances): an output-changing speed-up chosen by the owner

**Files:** as the chosen change requires. Example for C4: `src/layout/flowchart/edge_pipeline/{profile,routed_edges}.rs`.

**Interfaces:**
- Produces: the new dense baseline file `benches/baselines/m25-<change>-dense-outputs-arm64-Darwin.json` and a reviewed list of changed fixtures.

- [ ] **Step 1: Pin the intended behaviour with a test first.** First record the base: `git rev-parse HEAD > target/m25/<id>.base`. For C4: `linear_tier_profile_uses_fast_route` asserts that `flowchart_routing_performance_profile` returns `fast_route: true` for 321 edges and `false` for 320. Run it and expect a FAIL.
- [ ] **Step 2: Implement the change, labelled output-changing in the commit subject:** `perf(layout)!: <change> (output-changing)`.
- [ ] **Step 3: List every output change.** Run:

```
python3 scripts/compare_renders.py --base "$(cat target/m25/<id>.base)"
python3 scripts/dense_outputs.py check --baseline <latest dense baseline>
```

  Every `DIFF` line goes into a table: fixture or case, and what changed. For the corpus fixtures, produce before/after PNGs with `scripts/contact_sheet.py`. For the dense cases, run `mmdr --dumpLayout` before and after, then `python3 scripts/layout_score.py --input <dir> --output <json>`, and report `edge_crossings`, `edge_node_crossings` and the total score. Any increase in `edge_crossings` or `edge_node_crossings` is flagged in the table.
- [ ] **Step 4: Owner review, one fixture at a time.** The owner accepts or rejects each listed fixture. Never accept in bulk. If any fixture is rejected, the change is reworked or dropped.
- [ ] **Step 5: Re-record, only for the accepted list.**
  - Re-record the snapshots through the CI `record_snapshots` workflow_dispatch, with the owner's go-ahead.
  - `git status --short tests/snapshots` must list exactly the accepted fixtures and nothing else.
  - Run `python3 scripts/dense_outputs.py record --name m25-<change>`.
  - `python3 scripts/hard_gate.py` stays green, and the CI instruction budget stays green.
- [ ] **Step 6: Commit** the code, the accepted snapshots and the new dense baseline. Put the review table in the body.

---

### Task B9: M2.5 exit – before/after report

- [ ] **Step 1: Full local gate.** Run the Task A15 Step 5 command block, then `python3 scripts/dense_outputs.py check --baseline <latest dense baseline>`. Expected:
  - all green;
  - `compare_renders --base m2` prints `0 differences` if every Part B task was output-neutral; otherwise only the B8-accepted fixtures differ;
  - `0` dense differences against the latest baseline.
- [ ] **Step 2: Final numbers.** Run:

```
python3 scripts/dense_outputs.py time --runs 3 --json target/m25/time-final.json
MMDR_RUN_CRITERION_BENCHES=1 cargo bench --locked --features benchmark --bench renderer -- 'layout_edge_routing'
```

  The Criterion run uses the harness defaults; compare against `benches/baselines/m0-dense-arm64-Darwin.json`.

  Expected: `dense_80_320` is under 10 s, or the gap and the owner's B7 decision are stated.
- [ ] **Step 3: Remove the test-only reference copies** (`mod reference` from B3, and the reference functions from B4), with their equivalence tests. They guarded one refactor. The dense baselines and the corpus stay as the permanent guards. Commit: `test(layout): drop M2.5 refactor reference copies`.
- [ ] **Step 4: Changelog.** Add one line under Unreleased in `CHANGELOG.md`: "Dense flowchart routing is N× faster (80 nodes / 399 edges: 68 s → M s on Apple Silicon); layout sources are split into modules under 1,000 lines." Also add a line that lists any B8 output changes.
- [ ] **Step 5: Hand off.** With the owner's go-ahead, push and confirm that every CI job is green (snapshots, instruction budget, hard gate, three-OS tests). Then hand off to superpowers:finishing-a-development-branch.

---

# Part C – Layout defects from the Khmer audit (output-changing, owner-reviewed)

The M2 Khmer visual audit found 11 layout defects that also occur in ASCII output, so M2 could not fix them without changing ASCII snapshots. They are listed, with file:line causes and proposed fixes, in `docs/superpowers/m25-backlog.md`. Part C runs after Part B (or interleaved after B7 if the owner prefers), one task per backlog row or tightly coupled pair, using the B8 template's rules:

- Each task states the defect, the fix, and the exact list of snapshots and dense baselines whose bytes change, with before/after PNGs for each changed snapshot under `target/m25-review/<task>/`.
- The owner reviews the changed images before the snapshots are re-recorded; snapshots are never re-recorded in bulk (`MERMAIDRS_SNAPSHOTS=update` only for the files the task lists).
- Every other snapshot and every i18n fixture stays byte-identical (`compare_renders --base <task base>` lists only the named files).
- `tests/i18n_suite.rs` (including its ink-box gate) and the instruction budget (release profile, vs m0) stay green.

### Task C1 (template, one per backlog row): fix backlog row #N

**Files:** as the backlog row names. **Steps:** (1) a failing test that reproduces the defect geometrically (overlap, overflow, clipped ink) on a minimal fixture; (2) the fix; (3) the changed-snapshot list and review PNGs; (4) stop for the owner's review of the PNGs; (5) re-record exactly the listed snapshots; (6) commit.

## Self-review (done while writing)

- **Spec coverage (§6.6 M2.5):**
  - Every `src/layout` budget entry is split: A3–A15 cover the 14 files, and A7 covers gitgraph and mindmap.
  - The M1 rule applies, with snapshot identity per task (SP-3, §6.5 gate 1), and the budget entries are removed (SP-3 `--update`; A15 Step 5 checks the final list).
  - Routing speed comes after the split, as separate tasks (B1–B9).
  - Snapshot changes are listed and reviewed, never accepted in bulk (B8 Steps 3–5).
  - §6.5 gates 2 and 6 are covered by SP-3's CI commands and by the instruction budget, which CI runs on push (A15 Step 6, B9 Step 5).
- **Glob-rebind hazard:**
  - The rename removes the one silent case found (A8 Step 3), and the A8 Step 2 test proves the two functions differ on touching input.
  - `check_layout_imports.py` (A2) blocks globs in new files and homonym imports through glob-importing parents.
  - The `--bindings` diff in every task shows where each homonym binds.
- **Names checked for consistency:**
  - `check_split.py` flags (`--list`, `--base/--old/--new`) are used the same way in SP-1, SP-3 and A15.
  - `dense_outputs.py` subcommands (`record --ref --name`, `check --baseline`, `time --runs --json`) and the baseline file name `m25-split-dense-outputs-arm64-Darwin.json` are used the same way in B1–B9.
  - `RepairBaseline`, `boxes_apart`, `PAIR_PRUNE_MARGIN`, `SegmentBuffer::others` and `endpoint_layouts_for_edges` are each defined once and used under those names.
  - The child file names in the B tasks match the A tables (`node_detours.rs`, `crossing_repair.rs`, `deoverlap.rs`, `metrics.rs`, `routed_edges.rs`, `port_refine.rs`, `endpoint_repair.rs`).
- **Open choice left to the implementer, on purpose:** the exact named-import lists. The compiler determines them. Any widening beyond `pub(super)` / `pub(in crate::layout)`, or any re-export not listed in a task's Interfaces, is a review flag.
- **Proportion:** the plan holds no function bodies, only signatures, tables, test assertions and commands. The long A tables replace the code that would otherwise have to be read to find group boundaries.
