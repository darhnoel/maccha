# M1 – Restructure (no output change) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the codebase easy to change: split the giant source files, move the CLI into its own crate, gather the text code into one module, and stop files from growing back. Rendering output stays byte-identical.

**Architecture:**
- Every task is a pure move or a tooling addition. Output identity is proven two ways:
  - locally, by a new `scripts/compare_renders.py`, which renders every corpus and i18n fixture with the task's base commit and with HEAD and diffs the bytes;
  - on CI, by the M0 snapshot gate.
- The core library stays at the repo root. The root `Cargo.toml` becomes both the `mermaidrs` package and the workspace root, with `crates/mmdr` (the CLI) as a member.
- A file-size budget, checked in CI, caps new files at 1,000 lines and lets existing oversized files only shrink.

**Tech Stack:** Rust 2024 (cargo workspace), Python 3 stdlib (repo scripts), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md`, sections 6.1 and 6.6 M1. Owner priorities, added 2026-11-28: file size and test speed. Test speed was already fixed at the end of M0 (full suite in 29 s).

## Deviations from the spec, decided here (owner can veto at plan review)

1. **The core crate stays at the repo root.** Spec 6.1 drew `crates/mermaidrs/`. The M1 code read found that much of the repo assumes the root:
   - 13 `include_str!("../../tests/fixtures/…")` calls in `src/layout/mod.rs`;
   - four suites that read `docs/comparison_sources` and silently lose coverage if that path moves;
   - `check_repo.py`, `flake.nix` and `release.yml` all read `[package]` from the root manifest;
   - four scripts that scan only `src/` to decide whether to rebuild.

   Keeping the library at the root and adding `crates/mmdr` as a member still gives a separate CLI crate, and a later `crates/mermaidrs-py`, with none of that breakage.
2. **`config.rs` is split by responsibility, but its two long functions stay whole.** `load_config_with_theme` (about 1,270 lines) and `merge_init_config` (about 1,040 lines) are rewritten only in a later milestone that has config-specific golden tests. They move into their own files and stay in the size budget.
3. **`render_svg_with_dimensions` (about 1,430 lines) moves whole into `render/graph.rs`.** Untangling it is M3's job, because identity tagging rewrites it anyway.

## Global Constraints

- **No rendering change.** `scripts/compare_renders.py --base <task base>` reports `0 differences` after every task, and the CI snapshot job stays green with `tests/snapshots/` untouched.
- Function bodies move byte-for-byte. Allowed edits:
  - visibility (`fn` → `pub(super) fn` or `pub(crate) fn`);
  - `use` lines;
  - path prefixes (`crate::text_metrics::` → `crate::text::metrics::`);
  - `#[cfg(test)] mod tests` blocks moving along with their code.
- Crate names: `mermaidrs` (library, repo root) and `mmdr` (CLI, `crates/mmdr`). Both are at version `0.1.0` and must always match.
- File-size limit: 1,000 lines for any `.rs` file under `src/` or `crates/*/src/`, except entries listed in `scripts/file_size_budget.json`, which may only shrink.
- All CI jobs green at the end of every task, including `build`. The quadrant failure was fixed in M0 (`c4f1753`).
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Push and merge to `master` only with the owner's go-ahead.

## Review Focus

1. A user installs the CLI with `cargo install --path crates/mmdr`, or `cargo install mmdr` after release. They expect a binary named `mmdr` whose `--version` prints `mmdr 0.1.0`. (Task 3, `version_flag_reports_package_version`.)
2. A library user depends on `mermaidrs` with `default-features = false`. It must build without `clap` and without the CLI. (Task 3, CI step `cargo check --locked -p mermaidrs --no-default-features` and `cargo tree` check.)
3. Someone edits CLI code under `crates/mmdr/src`, then runs a repo script that rebuilds `mmdr` only when sources are newer. The script must rebuild, not compare a stale binary. (Task 3, `test_sources_newer_than_sees_crates_dir`.)
4. A refactor adds a 1,001-line file, or grows a budgeted file by one line. CI must fail and name the file. (Task 2, `test_new_file_over_limit_fails`, `test_budgeted_file_cannot_grow`.)
5. A move silently changes output for a fixture outside the snapshot corpus, such as the i18n set. `compare_renders` covers the i18n fixtures too. (Task 1, `test_corpus_includes_i18n_fixtures`.)

---

### Task 1: `compare_renders.py`, a byte-identity check against any commit

**Files:**
- Create: `scripts/compare_renders.py`, `scripts/tests/test_compare_renders.py`

**Interfaces:**
- Produces: `python3 scripts/compare_renders.py --base REF`. It prints one `DIFF <fixture>` line per difference, then `<N> fixtures, <D> differences`, and exits 1 if D > 0. Every later task runs it with `--base` set to that task's base commit.

- [ ] **Step 1: Write the failing tests**

```python
# scripts/tests/test_compare_renders.py
import sys, tempfile, unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import compare_renders as cr

class CorpusTest(unittest.TestCase):
    def test_corpus_includes_i18n_fixtures(self):
        with tempfile.TemporaryDirectory() as d:
            for rel in ["tests/fixtures/a/x.mmd", "docs/comparison_sources/y.mmd",
                        "benches/fixtures/z.mmd", "tests/i18n/fixtures/km/flowchart.mmd",
                        "tests/fixtures/notes.txt"]:
                p = Path(d, rel); p.parent.mkdir(parents=True, exist_ok=True); p.write_text("x")
            self.assertEqual(cr.corpus(Path(d)), [
                "benches/fixtures/z.mmd", "docs/comparison_sources/y.mmd",
                "tests/fixtures/a/x.mmd", "tests/i18n/fixtures/km/flowchart.mmd"])

class DiffTest(unittest.TestCase):
    def test_differences_compare_stdout_stderr_and_exit_code(self):
        base = {"a": (0, b"<svg/>", b""), "b": (0, b"<svg/>", b""), "c": (1, b"", b"err")}
        head = {"a": (0, b"<svg/>", b""), "b": (0, b"<svg />", b""), "c": (1, b"", b"err2")}
        self.assertEqual(cr.differences(base, head), ["b", "c"])
```

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest scripts.tests.test_compare_renders -v` from the repo root, or `python3 -m unittest discover -s scripts/tests -v`.
Expected: FAIL with `ModuleNotFoundError: No module named 'compare_renders'`.

- [ ] **Step 3: Implement `scripts/compare_renders.py` (stdlib only)**

```python
CORPUS_DIRS = ("tests/fixtures", "docs/comparison_sources", "benches/fixtures", "tests/i18n/fixtures")
def corpus(root: Path) -> list[str]: ...          # sorted repo-relative posix paths of *.mmd under CORPUS_DIRS
def differences(base: dict[str, tuple[int, bytes, bytes]], head: dict[str, tuple[int, bytes, bytes]]) -> list[str]: ...  # sorted keys whose (exit, stdout, stderr) differ
def build(worktree: Path, target_dir: Path) -> Path: ...  # cargo build --locked --profile release-fast --bin mmdr; returns the binary path
def render_all(binary: Path, root: Path, files: list[str]) -> dict[str, tuple[int, bytes, bytes]]: ...  # runs `mmdr -i <file>` with cwd=root
def main() -> int: ...
```

`main` does the following:
- Parses `--base REF` (required).
- Builds REF with `git worktree add --detach target/compare/base <REF>`, removing a stale worktree first, using `CARGO_TARGET_DIR=target/compare/target-base`.
- Builds HEAD in place with `CARGO_TARGET_DIR=target/compare/target-head`.
- Renders the corpus with both binaries, from HEAD's root so both see the same fixture files, then prints and returns as described above.
- Removes the worktree in a `finally` block.

The `release-fast` profile already exists in `Cargo.toml` and gives the same output as `release`, because there is no fast-math.

- [ ] **Step 4: Run the tests, then the real check against the M0 tip**

Run: `python3 -m unittest discover -s scripts/tests -v && python3 scripts/compare_renders.py --base c4f1753`
Expected: all tests pass, then `276 fixtures, 0 differences` (240 corpus + 36 i18n).

- [ ] **Step 5: Commit**

`git add scripts/compare_renders.py scripts/tests/test_compare_renders.py && git commit -m "tools: compare_renders.py byte-identity check against a base commit"`

---

### Task 2: File-size budget enforced in CI

**Files:**
- Create: `scripts/check_file_sizes.py`, `scripts/tests/test_check_file_sizes.py`, `scripts/file_size_budget.json`
- Modify: `.github/workflows/ci.yml` (`build` job, after `Check repository documentation and tooling`)

**Interfaces:**
- Produces:
  - `scripts/file_size_budget.json`, shaped `{"limit": 1000, "exceptions": {"<path>": <max lines>}}`.
  - `python3 scripts/check_file_sizes.py`, which exits 1 and names the file on any violation.
  - `python3 scripts/check_file_sizes.py --update`, which lowers exception values to current sizes and drops exceptions that are now within the limit or whose file no longer exists. It never raises a value. Every split task ends by running `--update`.

- [ ] **Step 1: Write the failing tests**

```python
# scripts/tests/test_check_file_sizes.py
# helper: make(tmp, {"src/a.rs": 1001, ...}) writes files with N lines each
def test_new_file_over_limit_fails(self):      # src/new.rs 1001 lines, no exception -> ["src/new.rs: 1001 lines > limit 1000"]
def test_budgeted_file_cannot_grow(self):      # exception src/big.rs: 1500, file has 1501 -> ["src/big.rs: 1501 lines > budget 1500"]
def test_budgeted_file_may_shrink(self):       # 1400 lines vs budget 1500 -> [] (check passes)
def test_stale_exception_fails(self):          # exception for missing file -> ["src/gone.rs: in budget but missing; run --update"]
def test_update_lowers_and_drops_never_raises(self):  # {big: 1500 (file 1400), small: 1200 (file 900), gone: 1100} -> {"big": 1400}
def test_scans_crates_src_and_ignores_tests(self):    # crates/mmdr/src/x.rs 1001 lines fails; tests/huge.rs 5000 lines ignored
```

Each test calls `check(root: Path, budget: dict) -> list[str]` and `updated(root: Path, budget: dict) -> dict`.

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest discover -s scripts/tests -v`
Expected: FAIL with `No module named 'check_file_sizes'`.

- [ ] **Step 3: Implement `scripts/check_file_sizes.py` (stdlib only)**

- Scope: `src/**/*.rs` and `crates/*/src/**/*.rs`.
- Line count: `len(text.splitlines())`.
- Messages: exactly as in the tests.
- `main()` loads `scripts/file_size_budget.json`. With `--update` it writes the updated budget back (sorted keys, 2-space indent) and prints what changed.

- [ ] **Step 4: Seed the budget with today's 17 oversized files**

```json
{"limit": 1000, "exceptions": {
  "src/config.rs": 4097, "src/layout/c4.rs": 1073, "src/layout/flowchart/edge_pipeline.rs": 3511,
  "src/layout/flowchart/manual_layout.rs": 1133, "src/layout/flowchart/path_cleanup.rs": 2471,
  "src/layout/flowchart/subgraph_spacing.rs": 1066, "src/layout/gitgraph.rs": 1137,
  "src/layout/invariants.rs": 1083, "src/layout/label_placement.rs": 4530, "src/layout/mindmap.rs": 1214,
  "src/layout/mod.rs": 3096, "src/layout/ranking.rs": 1109, "src/layout/routing.rs": 3002,
  "src/layout/sequence.rs": 1678, "src/layout/subgraphs.rs": 1892, "src/parser.rs": 7710, "src/render.rs": 7190}}
```

- [ ] **Step 5: Verify, wire into CI, commit**

Run: `python3 -m unittest discover -s scripts/tests -v && python3 scripts/check_file_sizes.py && python3 scripts/check_repo.py`
Expected: tests pass, `0 violations`, repo checks pass.

Add the CI step `- name: Check source file sizes` with `run: python3 scripts/check_file_sizes.py`.

`git commit -m "ci: file-size budget (1000-line limit, oversized files may only shrink)"`

---

### Task 3: Move the CLI into `crates/mmdr` (workspace)

**Files:**
- Create: `crates/mmdr/Cargo.toml`
- Move: `src/main.rs` → `crates/mmdr/src/main.rs`; `src/cli.rs` → `crates/mmdr/src/cli.rs`; `tests/cli_suite.rs` → `crates/mmdr/tests/cli_suite.rs`
- Modify:
  - `Cargo.toml`: `[workspace]`; remove the `cli` feature, the `clap` dependency and the `[[bin]]`; `default = ["png"]`.
  - `src/lib.rs`: remove `pub mod cli` (93-94) and `pub use cli::run` (428-430); update the doc comment at line 81.
  - `scripts/check_repo.py`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `flake.nix`, `README.md`, `CHANGELOG.md`, `docs/release.md`.
  - `scripts/layout_algorithm_loop.py`, `scripts/render_comparison.py`, `scripts/quality_bench.py` and `scripts/quality_gate.py`: their staleness scans.
- Create: `scripts/build_freshness.py`, `scripts/tests/test_build_freshness.py`

**Interfaces:**
- Consumes: the Task 1 `compare_renders.py`.
- Produces:
  - Package `mmdr` at `crates/mmdr`, `version = "0.1.0"`, with the binary `mmdr`.
  - Features `default = ["png"]` and `png = ["mermaidrs/png"]`.
  - Dependency `mermaidrs = { path = "../..", version = "0.1.0", default-features = false }`.
  - The root `[workspace]` has `members = ["crates/mmdr"]` and `default-members = [".", "crates/mmdr"]`, so a bare `cargo build --release` still produces `target/release/mmdr`.
  - `build_freshness.sources_newer_than(binary: Path, roots: list[Path]) -> bool`, with `SOURCE_ROOTS = (ROOT/"src", ROOT/"crates")`.

- [ ] **Step 1: Write the failing tests**

- In `scripts/tests/test_build_freshness.py`, write `test_sources_newer_than_sees_crates_dir`: an `.rs` file under `crates/mmdr/src`, newer than the binary, returns `True`, and returns `False` when it is older.
- In `crates/mmdr/tests/cli_suite.rs`, after the move, add:

```rust
#[test]
fn version_flag_reports_package_version() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mmdr")).arg("--version").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), format!("mmdr {}", env!("CARGO_PKG_VERSION")));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest discover -s scripts/tests` (expect `No module named 'build_freshness'`). Then, before the move, run `cargo test -p mmdr`. Expect `package ID specification 'mmdr' did not match`.

- [ ] **Step 3: Do the move**

- In `crates/mmdr/src/cli.rs`, replace each `crate::` path with `mermaidrs::`. All of them are public modules: `config`, `layout`, `layout_dump`, `parser`, `render`.
- `cfg(feature = "png")` now refers to the `mmdr` feature, which forwards to `mermaidrs/png`.
- `main.rs` calls `cli::run()`.
- `src/lib.rs` keeps its crate-level clippy allows. Add to `crates/mmdr/src/main.rs` only the `#![expect(clippy::<lint>, reason = "moved from mermaidrs unchanged")]` attributes that clippy actually reports.
- Implement `scripts/build_freshness.py` (stdlib; it must also accept `--help`). Point the four scripts' `ROOT/"src"` rglob staleness checks at `sources_newer_than(binary, SOURCE_ROOTS)`.

- [ ] **Step 4: Update CI, release, Nix and docs**

`ci.yml` commands become:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --locked -p mermaidrs --no-default-features
cargo check --locked -p mermaidrs --no-default-features --features png
cargo check --locked -p mmdr --no-default-features
cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast
cargo test --locked -p mermaidrs --no-default-features --lib
cargo test --locked --workspace --doc --all-features
cargo package --locked -p mermaidrs           # mmdr cannot be packaged before mermaidrs is on crates.io
cargo build --locked --release --bin mmdr      # layout-quality-gate job
MERMAIDRS_SNAPSHOTS=check cargo test --locked -p mermaidrs --test snapshot_suite -- --ignored   # (and =update)
```

Add a step: `cargo tree -p mermaidrs --no-default-features -e normal | grep -q clap && exit 1 || true`.

The macOS and Windows jobs use the same `--workspace` test command.

`release.yml`:
- binaries: `cargo build --locked --release --target <t> --bin mmdr`;
- publish: `cargo publish --locked -p mermaidrs`, then `cargo publish --locked -p mmdr`, each with its own crates.io existence check (the same `case "$status"` block, crate name parameterised).

`flake.nix`: add `cargoBuildFlags = [ "-p" "mmdr" ];`. `check_repo.py`:
- update its required CI and release strings to the commands above;
- add a check that `crates/mmdr/Cargo.toml` `[package].version` equals the root version;
- README snippet expectations stay as they are, for the library.

README install: `cargo install mmdr` (after the first release) and `cargo install --path crates/mmdr`. Library users depend on `mermaidrs`. CHANGELOG: "The CLI moved to the `mmdr` crate; `mermaidrs::run` and the `cli` feature are gone."

- [ ] **Step 5: Verify**

Run:

```
python3 -m unittest discover -s scripts/tests && python3 scripts/check_repo.py \
  && cargo clippy --workspace --all-targets --all-features -- -D warnings \
  && cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast \
  && cargo check --locked -p mermaidrs --no-default-features && cargo tree -p mermaidrs --no-default-features -e normal | grep -c clap
python3 scripts/compare_renders.py --base <task-3 base>
```

Expected:
- all green;
- `version_flag_reports_package_version` passes;
- the `clap` count is `0`;
- `0 differences`.

- [ ] **Step 6: Commit**

`git commit -m "refactor: move the CLI into the mmdr workspace crate"`

---

### Task 4: Split `src/parser.rs` into `src/parser/`

**Files:**
- Move `src/parser.rs` → `src/parser/mod.rs`, then carve out (line ranges from the M1 code read, against commit `c4f1753`):

| New file | Contents |
|---|---|
| `parser/mod.rs` | imports, regex statics, `ParseOutput`, `parse_mermaid` dispatch, `validate_init_directives`, `detect_diagram_kind`, `starts_with_*`, `parse_init_directive`, `preprocess_input*`, `strip_trailing_comment*`, `mask_bracket_content`, `strip_quotes`, `count_indent`, `split_label`, `split_args`, and the detection/init/preprocess tests (6609-6696, 7703) |
| `parser/graph_syntax.rs` | node, edge and style syntax shared by the flowchart-family parsers: `EdgeMeta` (fields become `pub(super)`), `parse_edge_meta`, `parse_direction_line`, `parse_class_def`, `parse_class_line`, `parse_style_line`, `apply_node_classes`, `parse_node_style`, `parse_edge_style`, `parse_node_token`, `split_id_label`, `parse_shape_from_*`, `split_inline_classes`, `split_asymmetric_label`, `add_node_to_subgraph(s)`, `split_statements`, `split_on_ampersand`, `parse_edge_line`, `tokenize_quoted` |
| `parser/flowchart.rs` | 336-506 plus the flowchart-only helpers (`extract_leading_decoration`, `parse_subgraph_header`, `parse_node_only`, `split_edge_chain`, `apply_subgraph_classes`, `parse_link_style_line`, `parse_click_line`, `NodeTokenParts`) and the flowchart tests (6502-6608, 6697-6955, 7633-7702) |
| `parser/class.rs` | 507-762, 1293-1475, tests 6956-7030 |
| `parser/state.rs` | 763-1081, 4726-5153, tests 7403-7531 |
| `parser/sequence.rs` | 1082-1280, 5154-5455, tests 7532-7632 (`ensure_sequence_node` is `pub(super)` for zenuml) |

One file per remaining kind, each with its own tests: `er.rs`, `pie.rs`, `mindmap.rs`, `journey.rs`, `timeline.rs`, `gantt.rs` (with frontmatter tests), `requirement.rs`, `gitgraph.rs`, `c4.rs`, `sankey.rs`, `quadrant.rs`, `zenuml.rs`, `block.rs`, `packet.rs`, `kanban.rs`, `architecture.rs`, `radar.rs` (with `split_args_keep_empty`), `treemap.rs` and `xychart.rs`. Ranges are as in the research table; no file may exceed 1,000 lines.

**Interfaces:**
- Produces: unchanged public API (`mermaidrs::parser::{ParseOutput, parse_mermaid}`). Per-kind entry functions are `pub(super) fn parse_<kind>_diagram` or `parse_flowchart`.

- [ ] **Step 1: Baseline.** Run `cargo test --locked -p mermaidrs --lib parser -q`. Expected: 99 parser tests pass. Note the count.
- [ ] **Step 2: Move in kind-sized commits.** Start with `mod.rs` plus `graph_syntax.rs`, then `flowchart.rs`, then the rest in alphabetical order. After each commit run `cargo test --locked -p mermaidrs --lib parser -q`. Expected: the same count, all passing.
- [ ] **Step 3: Verify.** Run `cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast -q && python3 scripts/compare_renders.py --base <task-4 base> && python3 scripts/check_file_sizes.py --update && python3 scripts/check_file_sizes.py`. Expected:
  - `0 differences`;
  - the parser test count unchanged;
  - `src/parser.rs` removed from the budget;
  - no `src/parser/*` entry added.
- [ ] **Step 4: Commit** the budget update with the last move: `refactor(parser): split parser.rs into one module per diagram kind`.

---

### Task 5: Split `src/render.rs` into `src/render/`

**Files:**
- Move `src/render.rs` → `src/render/mod.rs`, then carve out (ranges against `c4f1753`):

| New file | Contents |
|---|---|
| `render/mod.rs` | public API: `SvgDimensions`, `render_svg`, `measure_svg_dimensions`, `render_svg_with_dimensions` (re-exported from `graph.rs`), `write_output_svg`, `arrowhead_inset`, `SEQUENCE_VIEWBOX_PAD_*`, `fit_dimensions_to_preferred_ratio` |
| `render/graph.rs` | `render_svg_with_dimensions` (206-1639), `compute_state_region_dividers` (1641-1772). Budget exception, recorded by `--update` |
| `render/util.rs` | `escape_xml`, `normalize_font_family`, `edge_dom_id`, `safe_link_url`, `link_attrs` |
| `render/paths.rs` | `points_to_path`, `rounded_polyline_path`, `basis_curve_path`, `dedupe_points`, the label-rect geometry (1928-2124) and their tests |
| `render/text.rs` | `text_block_svg*`, `text_line_svg*` (4571-4739), `text_block_svg_class`, `text_lines_svg`, `is_divider_line`, `divider_lines_svg` |
| `render/shapes.rs` | `shape_svg` (6170-6540), `edge_decoration_svg`, `arrowhead_svg` and their tests |
| `render/png.rs` | `write_output_png`, `parse_hex_color`, `primary_font` and the png tests, all `#[cfg(feature = "png")]` |

One file per renderer, each with its tests: `error.rs`, `sankey.rs`, `requirement.rs`, `radar.rs`, `architecture.rs`, `pie.rs`, `quadrant.rs`, `gantt.rs`, `xychart.rs`, `timeline.rs`, `journey.rs`, `gitgraph.rs`, `c4.rs` and `er.rs`. Helpers shared across files become `pub(super)`.

**Interfaces:**
- Produces: unchanged public API. `lib.rs:126-127` re-exports stay the same, and so do the `mermaidrs::render::*` paths used by tests and benches.

- [ ] **Step 1: Baseline.** Run `cargo test --locked -p mermaidrs --all-features --lib render -q`. Expected: 25 render tests pass.
- [ ] **Step 2: Move in file-sized commits**, running the Step 1 command after each one.
- [ ] **Step 3: Verify.** Run the Task 4 Step 3 command with `--base <task-5 base>`. Expected:
  - `0 differences`;
  - `src/render.rs` dropped from the budget;
  - only `src/render/graph.rs` added (about 1,570 lines);
  - every other `render/*` file at or under 1,000 lines.
- [ ] **Step 4: Commit:** `refactor(render): split render.rs into per-diagram modules`.

---

### Task 6: Split `src/config.rs` into `src/config/`

**Files:**
- Move `src/config.rs` → `src/config/mod.rs`, then carve out:

| New file | Contents |
|---|---|
| `config/mod.rs` | `Config`, `RenderConfig`, `LayoutConfig` and its impls, `FlowchartLayoutEngine`, re-exports. Public paths stay `mermaidrs::config::*` |
| `config/diagrams.rs` | the per-diagram runtime config structs and their `Default` impls (`Requirement`, `Mindmap`, `GitGraph`, `C4`, `Pie`, `Treemap`, `Timeline`, the `Flowchart*` structs, the mindmap colour consts) |
| `config/file.rs` | the serde input structs (`ThemeVariables`, `NumberOrString`, `*ConfigFile`, `ConfigFile`; 1024-1542) |
| `config/load.rs` | `load_config`, `load_config_with_theme`, `parse_aspect_ratio_value`, `parse_aspect_ratio_json`, `apply_pie_config_file` |
| `config/merge.rs` | `merge_init_config` |

The tests move with the code they test.

- [ ] **Step 1: Baseline.** Run `cargo test --locked -p mermaidrs --lib config -q` and note the count.
- [ ] **Step 2: Move**, running Step 1 after each file.
- [ ] **Step 3: Verify** with the Task 4 Step 3 command, `--base <task-6 base>`. Expected:
  - `0 differences`;
  - `src/config.rs` dropped from the budget;
  - `config/load.rs` and `config/merge.rs` added (their functions stay whole; see deviation 2);
  - the other `config/*` files at or under 1,000 lines.
- [ ] **Step 4: Commit:** `refactor(config): split config.rs by responsibility`.

---

### Task 7: Gather the text code into `src/text/`

**Files:**
- Move: `src/text_metrics.rs` → `src/text/metrics.rs`; `src/unicode_width.rs` → `src/text/unicode_width.rs`
- Create: `src/text/mod.rs` with `pub(crate) mod metrics; pub(crate) mod unicode_width; pub(crate) mod width;`
- Create `src/text/width.rs` from `src/layout/text.rs`, with each function's tests: `char_width_factor`, `wrap_line`, `text_width`, `fallback_text_width`, `max_label_width_px` and `average_char_width`. **Rename** the last one to `average_char_width_px`, so it can no longer collide with `metrics::average_char_width`.
- Modify:
  - `src/lib.rs` (module declarations);
  - `src/layout/text.rs`: keeps `measure_label*`, `split_lines` and the math helpers, and adds `pub(super) use crate::text::width::{char_width_factor, text_width, wrap_line};` so the layout modules that reach these through `use super::*` compile unchanged;
  - the call sites of `crate::text_metrics`: `src/render/*` (from Task 5), `src/layout/mod.rs:60`, `src/layout/pie.rs:202` and `src/layout/c4.rs:736`, which uses the glob. These become `crate::text::metrics`, with no alias.

- [ ] **Step 1: Make the rename alone first.** Rename `average_char_width(font_family, font_size, fast_metrics)` in `layout/text.rs` to `average_char_width_px`, and update its one caller, `max_label_width_px`. Run `cargo test --locked -p mermaidrs --lib -q`. Expected: everything passes. Commit: `refactor(text): rename layout average_char_width to average_char_width_px`.
- [ ] **Step 2: Move the files and functions.** Then run `cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast -q`. Expected: green, with the same test count as before the move.
- [ ] **Step 3: Check that nothing else uses the old paths.** Run `grep -rn "text_metrics\|crate::unicode_width" src/`. Expected: no output.
- [ ] **Step 4: Verify output.** Run `python3 scripts/compare_renders.py --base <task-7 base>`. Expected: `0 differences`. This matters most here: the i18n fixtures exercise exactly this code.
- [ ] **Step 5: Commit:** `refactor(text): gather text metrics, unicode width and wrapping into src/text`.

---

### Task 8: M0 review minors

**Files:**
- Modify: `tests/snapshot_suite.rs`, `scripts/bench_baseline.py`, `scripts/tests/test_bench_baseline.py`, `benches/baselines/m0-arm64-Darwin.json`, `.github/workflows/ci.yml`, `flake.nix`

- [ ] **Step 1: Write the failing tests**
  - `tests/snapshot_suite.rs`:
    - `compare` reports `differs: <name> (first difference at byte <N>: …)` with 40 characters of context from each side. Its test asserts `byte 7` for `"abcdefgX"` vs `"abcdefgY"`.
    - `fn snapshot_names_are_unique()` asserts that `render_corpus`'s key count equals the corpus file count.
    - `update` mode panics on non-Linux, unless `MERMAIDRS_SNAPSHOTS_FORCE=1`, with the message `refusing to record snapshots on <os>`. Test it through a pure `fn may_record(os: &str, force: bool) -> bool`.
  - `scripts/tests/test_bench_baseline.py`:
    - `test_record_applies_filter`: `filtered(...)` is applied before writing.
    - `test_stale_baseline_dirs_are_cleared`: `clear_baseline(criterion_dir, name)` removes every `**/<name>` directory.
- [ ] **Step 2: Run them and see them fail.** Run `cargo test --locked -p mermaidrs --test snapshot_suite -q; python3 -m unittest discover -s scripts/tests`. Expected: the new tests fail.
- [ ] **Step 3: Implement**, then clean up:
  - delete the 9 `layout_edge_routing*` keys from `benches/baselines/m0-arm64-Darwin.json`; they already live in `m0-dense-arm64-Darwin.json`;
  - add `git status --short tests/snapshots | head -50` to the CI record step;
  - remove the "100-1400x faster than mermaid-cli" phrase from both `flake.nix` descriptions.
- [ ] **Step 4: Verify.** Run the Step 2 commands plus `python3 scripts/check_repo.py`. Expected: everything passes.
- [ ] **Step 5: Commit:** `chore: address M0 review minors`.

---

### Task 9: M1 exit check

- [ ] **Step 1: Run the full local gate:**

```
cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings \
&& cargo test --locked --workspace --all-features --lib --bins --tests --examples --no-fail-fast \
&& cargo test --locked -p mermaidrs --no-default-features --lib && cargo test --locked --workspace --doc --all-features \
&& python3 scripts/check_repo.py && python3 -m unittest discover -s scripts/tests && python3 scripts/check_file_sizes.py \
&& cargo package --locked -p mermaidrs
```

Expected: all green.

- [ ] **Step 2: Output is unchanged against the M0 tip.** Run `python3 scripts/compare_renders.py --base c4f1753`. Expected: `276 fixtures, 0 differences`.
- [ ] **Step 3: Size report.** Run `python3 scripts/check_file_sizes.py` and list the budget exceptions. Expected: `src/parser.rs`, `src/render.rs` and `src/config.rs` are gone. The only new exceptions are `src/render/graph.rs`, `src/config/load.rs` and `src/config/merge.rs`.
- [ ] **Step 4: Check CI, then hand off.** With the owner's go-ahead, push and confirm every CI job is green, including `build` and the snapshot job (`tests/snapshots/` unchanged). Then hand off to superpowers:finishing-a-development-branch.
