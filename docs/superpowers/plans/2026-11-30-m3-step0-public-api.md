# M3 step 0 – Narrow and type the public API: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Before the first crates.io release, `mermaidrs` exposes only its entry points and their types. Public functions return a typed `mermaidrs::Error` instead of `anyhow::Error`. Every `unwrap`/`expect` in library code is either justified in a lint attribute or removed.

**Architecture:**
- **Root modules become private.** The few public types are re-exported at the crate root; `text` stays a public module, narrowed to the font API.
- **Internals move behind a hidden path.** Everything `mmdr`, tests, benches and examples need is reachable through `#[doc(hidden)] pub mod __internal`, which mirrors the old paths. So every caller changes mechanically: `mermaidrs::X` becomes `mermaidrs::__internal::X`.
- **A gate keeps it narrow.** `scripts/check_public_api.py` pins the root surface, and a `cfg(mermaidrs_api_check)` build (with `__internal` compiled out and `unnameable_types` denied) proves that every type a public signature uses is itself public.
- **Panics are lint-enforced.** The crate denies `clippy::unwrap_used` and `clippy::expect_used`, so each surviving site carries `#[expect(…, reason = "<invariant>")]`.

**Tech Stack:** Rust 2024 (rustc 1.96 locally, CI `stable`), `thiserror` 2, clippy, Python 3 stdlib for scripts.

**Spec:** docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md, "M3 step 0 – Narrow and type the public API" (milestones section).

## Global Constraints

- **No output change.** Every SVG/PNG byte stays identical:
  - `git diff --exit-code m25 -- tests/snapshots`;
  - `MERMAIDRS_SNAPSHOTS=check cargo test --locked -p mermaidrs --test snapshot_suite -- --ignored`;
  - `python3 scripts/compare_renders.py --base m25` must print `293 fixtures, 0 differences`.
- **The public API is exactly the spec's list:** `render`, `render_with_options`, `render_with_warnings`, `render_strict`, `measure`, `render_scene` and `Scene*`, `RenderOptions`, `Theme`, `Config`/`LayoutConfig`/`RenderConfig` as needed by `RenderOptions`, `text::FontSet` and friends, `ParseError`, `RenderWarning`, `MissingGlyphsError`. Add the types these need (Task 3 lists them).
- **`ParseError` stays matchable.** `render_strict` keeps `Result<String, ParseError>`.
- **No `anyhow` in a public signature or public type.** `anyhow` may stay inside the crate and in `__internal` functions.
- **Size limits:** every file ≤ 1000 lines (`scripts/check_file_sizes.py`) and every function ≤ 200 lines (`scripts/check_fn_sizes.py`). No glob imports in `src/layout` outside `tests.rs` (`scripts/check_layout_imports.py`).
- **Commits:** branch `m3-api` from `master` (tag `m25`), one commit per task, with the message trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push; the owner approves pushes.
- **Shell:** zsh, and `grep` is aliased to ugrep, so use `/usr/bin/grep` or `rg`. Never wait in a loop on `pgrep -f`.

## Review Focus

1. **`render_scene` failures.** A caller who gets an unsupported-vector-effect or no-font failure from `render_scene` gets `Error::Scene`. Its `to_string()` is the same message as before, and wrapped in `anyhow`, `{:#}` prints the same chain. Tested in Task 1 (`scene_error_keeps_message_and_chain`).
2. **Strict fonts through `render`.** A caller using `render_with_options(…with_strict_fonts(true))` on uncovered text gets `Error::MissingGlyphs` holding the same warnings that `MissingGlyphsError` used to carry. Tested in Task 1 (`strict_fonts_error_is_matchable`).
3. **SVG-only builds.** A `default-features = false` user gets a consistent API, with no scene or `usvg` items and no unnameable types. The Task 3 gate runs with `--no-default-features` as well as `--all-features`.
4. **Doc examples.** Every example in the rustdoc compiles against the public paths only. `cargo test --locked -p mermaidrs --doc` runs in Task 3.
5. **Malformed input.** Malformed input must not hit a panic that Task 4 kept on a false invariant: each `reason` names the code that guarantees it, and `robustness_suite` and `semantic_suite` stay green.

---

### Task 1: Typed `mermaidrs::Error`

**Files:**
- Modify: `src/error.rs` (add `Error` and `SceneError`; 166 lines at `m25`)
- Modify: `src/lib.rs` (signatures of `render`, `render_with_options`, `render_with_warnings`, `render_unscoped`, `measure`, `measure_with_dimensions`, `render_with_timing`, `render_with_detailed_timing`; the test at about line 624 that downcasts)
- Modify: `src/scene.rs:142` (`render_scene`)
- Modify: `docs/error_tracking.md` (one short section on `Error`)
- Test: `src/error.rs` inline `#[cfg(test)] mod tests` (or `src/error/tests.rs` if `error.rs` would pass 300 lines)
- Test: update the downcasts at `tests/scene_suite.rs:153`, `tests/i18n_suite.rs:857` and `tests/font_set_suite.rs:250` to `match` on the variant. Keep their meaning.

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, thiserror::Error)]
  #[non_exhaustive]
  pub enum Error {
      #[error(transparent)] Parse(#[from] ParseError),
      #[error(transparent)] MissingGlyphs(#[from] MissingGlyphsError),
      #[cfg(feature = "scene")]
      #[error(transparent)] Scene(#[from] SceneError),
  }
  /// Opaque: why a diagram could not become a vector scene.
  #[cfg(feature = "scene")]
  pub struct SceneError(anyhow::Error); // private field; Display = inner `{}`; source() = inner.source()
  ```
- The public functions above return `Result<T, crate::Error>`. `render_strict` stays `Result<String, ParseError>`. The internal `normalize_svg_with` keeps `anyhow` and is mapped with `.map_err(SceneError)` at `render_scene`.

- [ ] **Step 1: Write the failing tests** (in `src/error.rs` tests):
  - `parse_error_converts_and_displays_unchanged`: `let e: Error = ParseError::UnclosedSubgraph { opened_at: 3 }.into();` Then assert `matches!(e, Error::Parse(ParseError::UnclosedSubgraph { opened_at: 3 }))`, and that `e.to_string()` equals the `ParseError`'s own `to_string()`.
  - `strict_fonts_error_is_matchable`: render `flowchart LR; A[សួស្តី]-->B` with `RenderOptions::default().with_fonts(Arc::new(FontSet::builder().system_fonts(false).bundled_fonts(false).build())).with_strict_fonts(true)`. Assert `Err(Error::MissingGlyphs(m))` with `!m.warnings.is_empty()`, and `m.warnings[0]` is `RenderWarning::MissingGlyphs { script, .. }` with `script == "Khmer"`.
  - `scene_error_keeps_message_and_chain` (`#[cfg(feature = "scene")]`): `render_scene("flowchart LR; A-->B", <same fontless options, strict off>)`. Assert `Err(Error::Scene(e))` and `e.to_string() == "vector scene labels require installed or supplied fonts"`. Also assert `format!("{:#}", anyhow::Error::from(err))` equals the same string that the pre-change code gives for the same call. Record that string in Step 2 by running the test body against `m25` (run it there with `.unwrap_err()` on the anyhow result) and paste it into the assertion.
  - `error_is_send_sync_static`: `fn assert<T: std::error::Error + Send + Sync + 'static>() {}` then `assert::<Error>();`.
- [ ] **Step 2: Run to verify failure.**
  `cargo test --locked -p mermaidrs --lib --all-features error::tests`
  Expected: compile error, because `Error` is not defined.
- [ ] **Step 3: Implement** `Error` and `SceneError` in `src/error.rs`. Then change the signatures listed in **Files**.
  - `in_font_scope` is already generic over `E: From<MissingGlyphsError>`, so it needs no change.
  - Re-export at the root: `pub use error::{Error, ParseError};` plus `#[cfg(feature = "scene")] pub use error::SceneError;`.
- [ ] **Step 4: Update the three integration-test downcasts and the `lib.rs` unit test** to `match` on the variants.
- [ ] **Step 5: Run.**
  - `cargo test --locked --workspace --all-features -q`: all pass.
  - `cargo test --locked -p mermaidrs --no-default-features --lib -q`: passes.
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- [ ] **Step 6: Run the proofs.**
  - `git diff --exit-code m25 -- tests/snapshots`
  - The snapshot check from Global Constraints
  - `python3 scripts/compare_renders.py --base m25`: `293 fixtures, 0 differences`
- [ ] **Step 7: Commit.** `feat(api)!: typed mermaidrs::Error replaces anyhow in public signatures`

### Task 2: Public-API gate script

**Files:**
- Create: `scripts/check_public_api.py` (stdlib only; reuse `scripts/rust_items.py` for item scanning; CLI shape like `scripts/check_file_sizes.py`, with exit 0 / 1 / 2)
- Create: `scripts/public_api.txt` (the expected surface; Task 3 fills it in)
- Test: `scripts/tests/test_check_public_api.py`

**Interfaces:**
- Produces: `python3 scripts/check_public_api.py [--update]`.
  - It lists every public name reachable without `__internal`:
    - each root `pub fn/struct/enum/type/const/static/mod` in `src/lib.rs`;
    - each name in a root `pub use` tree, with `as` renames and `#[cfg(feature = "…")]` noted;
    - the `pub` items and `pub use` names of each root `pub mod` other than `__internal`, as `text::FontSet` and so on.
  - Output is one line per name, sorted: `<path>` or `<path> [feature=<f>]`.
  - It compares the list with `scripts/public_api.txt`: exit 0 when equal, 1 with a diff when not.
  - `--update` rewrites the file.
- Produces: `api_surface(lib_rs_text: str, module_texts: dict[str, str]) -> list[str]` for the tests.

- [ ] **Step 1: Write the failing tests:**
  - `test_pub_use_tree_with_rename_and_nesting`: `pub use a::{B, c::{D as E}};` gives `["B", "E"]`.
  - `test_cfg_feature_is_recorded`: `#[cfg(feature = "scene")]\npub use scene::Scene;` gives `["Scene [feature=scene]"]`.
  - `test_private_and_crate_items_are_ignored`: `mod a; pub(crate) fn f() {}`, `pub(crate) use x::Y;` gives `[]`.
  - `test_doc_hidden_internal_module_is_skipped`: `#[doc(hidden)] pub mod __internal { pub use crate::x::*; }` gives `[]`.
  - `test_public_module_items_are_prefixed`: root `pub mod text;` with `text/mod.rs` containing `pub use fonts::{FontSet, FontSetBuilder};` gives `["text", "text::FontSet", "text::FontSetBuilder"]`.
  - `test_mismatch_exits_1_and_prints_diff` and `test_match_exits_0`, on a temporary tree.
- [ ] **Step 2: Run to verify failure.**
  `python3 -m unittest scripts.tests.test_check_public_api`
  Expected: ImportError.
- [ ] **Step 3: Implement** `scripts/check_public_api.py`.
- [ ] **Step 4: Run.** `python3 -m unittest discover -s scripts/tests`: all pass. `python3 scripts/check_repo.py`: passes. Every script must answer `--help`.
- [ ] **Step 5: Commit.** `tools: check_public_api.py pins the crate-root API surface`

### Task 3: Narrow the API behind `__internal`

**Files:**
- Modify: `src/lib.rs`:
  - root modules go from `pub mod` to `mod`, except `text`, which stays `pub mod`;
  - the root `pub use` lines shrink to the public list;
  - add `#[doc(hidden)] #[cfg(not(mermaidrs_api_check))] #[path = "internal.rs"] pub mod __internal;`;
  - add `#![cfg_attr(mermaidrs_api_check, deny(unnameable_types), allow(dead_code, unused_imports))]`.
- Create: `src/internal.rs`:
  - one `pub mod <m> { pub use crate::<m>::*; }` for each formerly public root module (`config`, `ir`, `layout`, `layout_dump`, `parser`, `render`, `scene` [feature], `theme`, `validator`, `error`);
  - `pub mod text { … }` re-exporting the text items that are no longer public (`measure_line`, `TextRun`, `resolve_fonts_for`, `wrap`, plus anything else the compiler asks for; make a text submodule `pub(crate)` where needed);
  - root-level re-exports of every item `lib.rs` exported at `m25` that is no longer public: `parse_mermaid`, `parse_mermaid_strict`, `compute_layout`, `render_svg`, `Graph`, `Layout`, `merge_init_config`, `measure_with_dimensions`, `render_with_timing`, `render_with_detailed_timing`, `RenderResult`, `RenderDetailedResult`, `Config`, `RenderConfig`, and the rest of the old `ir`/`layout`/`render` root list.
- Modify: `src/text/mod.rs` (public: `FontSet`, `FontSetBuilder`, `with_font_set`; the rest becomes `pub(crate) use`)
- Modify: `Cargo.toml`: `[lints.rust] unexpected_cfgs = { level = "warn", check-cfg = ['cfg(mermaidrs_api_check)'] }`
- Modify: path changes only (`mermaidrs::X` to `mermaidrs::__internal::X`) in `crates/mmdr/src/*.rs`, `tests/**/*.rs`, `benches/*.rs`, `examples/*.rs` and doc examples under `src/`
- Modify: `.github/workflows/ci.yml` and `scripts/check_repo.py`: add the API gate step after `Check source file sizes`
- Modify: `scripts/public_api.txt` (via `--update`), `docs/text-pipeline.md` (library API paths), `CHANGELOG.md` (an `[Unreleased]` breaking-change entry)

**Interfaces:**
- Consumes: `Error`/`SceneError` from Task 1, and `check_public_api.py` from Task 2.
- Produces this public surface:
  - **Root functions:** `render`, `render_with_options`, `render_with_warnings`, `render_strict`, `measure`, `render_scene` [scene].
  - **Root types:**
    - `Error`, `SceneError` [scene], `ParseError`, `RenderWarning`, `MissingGlyphsError`, `RenderOutput`, `RenderOptions`, `SvgDimensions`, `Theme`;
    - `LayoutConfig`, `FlowchartLayoutEngine`, and every type that `LayoutConfig`'s public fields reach (from `src/config/diagrams/`: `C4Config`, `GitGraphConfig`, `MindmapConfig`, `PieConfig`, `PieRenderMode`, `RequirementConfig`, `TimelineConfig`, `TreemapConfig`, `TreemapRenderMode`, `FlowchartLayoutConfig`, `FlowchartObjectiveConfig`, `FlowchartAutoSpacingConfig`, `FlowchartAutoSpacingBucket`, `FlowchartRoutingConfig`, and whatever the gate names as missing);
    - [scene]: `Scene`, `SceneCommand`, `PathCommand`, `FillRule`, `Color`, `BlendMode`, `GradientStop`, `Paint`.
  - **Modules:** `text` (`FontSet`, `FontSetBuilder`, `with_font_set`), and `usvg` [png or scene].
  - **Not public:** `Config` and `RenderConfig`. `RenderOptions` does not use them; they move to `__internal`.

- [ ] **Step 1: Write the failing gate.**
  - Fill `scripts/public_api.txt` by hand with exactly the surface above. Leave the `LayoutConfig` field types to Step 4.
  - Run `python3 scripts/check_public_api.py`. Expected: exit 1. The diff lists the extra `m25` names (`parse_mermaid`, `layout`, `Graph`, …).
- [ ] **Step 2: Narrow `lib.rs`** and create `src/internal.rs` as described in **Files**.
- [ ] **Step 3: Fix every caller.** Make the path-only changes until `cargo check --locked --workspace --all-targets --all-features` passes. No logic edits.
- [ ] **Step 4: Run the nameability gate.**
  - Run it for both feature sets:
    - `CARGO_TARGET_DIR=target/api-check RUSTFLAGS="--cfg mermaidrs_api_check" cargo check --locked -p mermaidrs --lib --all-features`
    - `CARGO_TARGET_DIR=target/api-check RUSTFLAGS="--cfg mermaidrs_api_check" cargo check --locked -p mermaidrs --lib --no-default-features`
  - Each `unnameable_types` error names a type that a public signature reaches. Re-export it at the root and add it to `public_api.txt`.
  - Repeat until both commands pass. (The separate `CARGO_TARGET_DIR` keeps these RUSTFLAGS from evicting the normal build cache.)
- [ ] **Step 5: Run.**
  - `python3 scripts/check_public_api.py`: exit 0.
  - `cargo test --locked -p mermaidrs --doc`: all doc examples pass, using public paths only. A doc example on an internal item may use `mermaidrs::__internal::…`.
  - `cargo test --locked --workspace --all-features -q`, `cargo test --locked -p mermaidrs --no-default-features --lib -q`, and `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- [ ] **Step 6: Wire into CI.**
  - Add a step `Check public API` to `ci.yml`. It runs `python3 scripts/check_public_api.py` plus the two Step 4 commands.
  - Pin it in `scripts/check_repo.py`. `python3 scripts/check_repo.py` must pass.
- [ ] **Step 7: Docs.**
  - `docs/text-pipeline.md`: library paths.
  - `CHANGELOG.md`: under `[Unreleased]`, a "Breaking" list with old path → new path for every removed root name, plus "functions return `mermaidrs::Error`".
- [ ] **Step 8: Run the proofs** from Global Constraints, plus the size checks and `python3 -m unittest discover -s scripts/tests`.
- [ ] **Step 9: Commit.** `feat(api)!: narrow the public API; internals move to doc(hidden) __internal`

### Task 4: `unwrap`/`expect` audit, enforced by lint

**Files:**
- Modify: `src/lib.rs`: `#![deny(clippy::unwrap_used, clippy::expect_used)]`
- Modify: `clippy.toml`: `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`
- Modify: the 27 production sites found at `m25`:
  - `src/layout/invariants/quality.rs:68`
  - `src/layout/mindmap/tidy.rs`: 8 sites
  - `src/layout/ranking/mod.rs:250`
  - `src/layout/sequence/rows.rs:30, 56, 231, 232`
  - `src/parser/flowchart.rs:23, 25`
  - `src/parser/graph_syntax.rs:11, 18, 25, 32, 39, 378`
  - `src/parser/mod.rs:54, 57`
  - `src/render/png.rs:25`
  - `src/text/resolve.rs:217`
  - whatever clippy reports beyond these, such as `src/text/test_support.rs` if it is not `cfg(test)`
- Modify: `docs/unwrap_audit.md`: rewrite it as the current table (file:line, invariant, kept/replaced) plus the rule "the lint enforces this; a new site needs `#[expect(..., reason)]`".

**Interfaces:** none (no signature changes).

- [ ] **Step 1: Turn on the lint.**
  - Add the `deny` line and the `clippy.toml` keys.
  - Run `cargo clippy -p mermaidrs --lib --all-features -- -D warnings`. Expected: about 27 `unwrap_used`/`expect_used` errors. Record the exact list in the report.
- [ ] **Step 2: Decide each site** with one of three actions:
  - **(a) Keep.** Use this only when the invariant is guaranteed by code you can point to. Put `#[expect(clippy::unwrap_used, reason = "<invariant, naming the code that guarantees it>")]` on the enclosing statement or item; for a `Lazy<Regex>`, put it on the `static`.
  - **(b) Replace without output change.** For example, `usvg::Size::from_wh(800.0, 600.0).unwrap()` becomes a `const`/`expect` that has a reason; a `last().unwrap()` can use an existing `if let`.
  - **(c) Stop and report.** Use this when the invariant depends on parser input you cannot prove (likely candidates: `sequence/rows.rs` "participant missing", `ranking` "active graph has a node"). Write a failing test that reaches it from `render()` if you can. Do not redesign the error flow; the controller decides.
- [ ] **Step 3: Write `docs/unwrap_audit.md`** as the table of every site and its decision.
- [ ] **Step 4: Run.**
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean, with no unfulfilled `#[expect]`.
  - `cargo test --locked --workspace --all-features -q`, especially `robustness_suite` and `semantic_suite`.
  - The proofs from Global Constraints.
- [ ] **Step 5: Commit.** `refactor(lib)!: deny unwrap/expect in library code; justify or remove each site`

## Self-review (done while writing)

- **Spec coverage:**
  - "Expose only the entry points and their types" is Task 3; its gate is Task 2 plus the Task 3 Step 4 check.
  - "Everything else becomes `pub(crate)` or `#[doc(hidden)] pub mod __internal` used only by mmdr": Task 3. Tests, benches and examples also use it; they are in-repo and not published API.
  - "Typed `mermaidrs::Error` (`thiserror`), keeping `ParseError` matchable": Task 1.
  - "Audit the ~50 `unwrap`/`expect`": Task 4. The count at `m25` is 27 production sites; the rest are tests or doc comments.
  - "Before the first publish": nothing is published in this plan.
- **Types:** `Error`, `SceneError`, `check_public_api.py` and `public_api.txt` are named the same way in every task.
- **Left to the implementer on purpose:**
  - the exact `__internal::text` list and which text submodules become `pub(crate)` (the compiler decides);
  - the per-site wording of each `reason`.
- **Execution:** run after the owner's weekly usage resets.
