# M0 – Safety Net and Rename Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the fork to `mermaidrs`, and put in place the safety nets every later milestone depends on: the reference-environment SVG snapshot gate, a benchmark baseline, the i18n fixtures, and the committed test fonts.

**Architecture:** This milestone makes no behaviour change to rendering (nothing under `src/` changes except crate-name references in doc comments and doctests). It adds:
- a snapshot integration test, enforced only on a pinned Ubuntu CI runner,
- a Python benchmark-baseline tool over Criterion's output,
- i18n fixtures in a separate directory, so existing corpus-wide suites don't pick them up before M2,
- OFL test fonts with a coverage test proving every fixture character can be drawn.

**Tech Stack:** Rust 2024 (existing crate), cargo/Criterion, Python 3 (stdlib only for repo scripts, plus fontTools in a throwaway venv for subsetting), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md` (sections 6.5, 6.6 M0).

**Later milestones** (M1–M4) get their own plans when M0 is merged, because their file paths depend on M1's restructure.

## Global Constraints

- Crate and package name: `mermaidrs`. CLI binary stays `mmdr`. New version: `0.1.0`.
- Repository URL in metadata: `https://github.com/darhnoel/mermaid-rs`.
- `LICENSE` keeps upstream's copyright notice unchanged. The README credits upstream `1jehuang/mermaid-rs-renderer`.
- Rendering output must not change in M0. No logic edits under `src/`.
- Snapshot reference environment: GitHub Actions `ubuntu-24.04` with its stock fonts. The snapshot gate is enforced only there.
- Snapshot corpus: every `*.mmd` under `tests/fixtures`, `docs/comparison_sources` and `benches/fixtures` (recursive). i18n fixtures live in `tests/i18n/fixtures` and are **not** in the corpus until M2.
- Test fonts: OFL-licensed Noto only, each family directory shipping its license file.
- Repo scripts in `scripts/*.py` must pass `--help` with only the stdlib installed (`scripts/check_repo.py` runs every one in CI).
- Never push, open PRs or publish without the owner's explicit go-ahead at that moment.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Deviation from spec 6.5 item 6, recorded here: the performance baseline is Criterion only. `scripts/bench_render.py` needs mermaid-cli and measures against it, so it is not a regression baseline.

## Review Focus

1. A fixture added later with no snapshot. The check-mode gate must fail and name the missing snapshot, never skip it. (Task 3, `check_mode_reports_missing_and_orphan_snapshots`.)
2. A snapshot left behind after its fixture is deleted. The check-mode gate must fail and name the orphan. (Task 3, same test.)
3. The runner's font set drifts after a GitHub image update. CI must fail with a distinct "font environment changed" message, not a wall of SVG diffs. (Task 3, CI step `Check reference font environment`.)
4. A developer runs `cargo test` on macOS or Windows. The snapshot test must skip with a clear message, not fail or claim it passed a check. (Task 3, `unset_mode_skips_with_message`.)
5. `scripts/subset_test_fonts.py --help` and `scripts/bench_baseline.py --help` on a machine without fontTools. Both must exit 0. (Tasks 4 and 6 run them; `check_repo.py` enforces it in CI.)

---

### Task 1: Rename the crate to `mermaidrs`

**Files:**
- Modify: `Cargo.toml` (`[package]` name, version, description, repository, homepage), `Cargo.lock` (regenerated)
- Modify (crate path `mermaid_rs_renderer` → `mermaidrs`): `src/lib.rs`, `src/main.rs`, `src/scene.rs`, `benches/renderer.rs`, `examples/flowchart_visual_report.rs`, `examples/port_quality.rs`, `examples/radar_legend_probe.rs`, and every `tests/*.rs` file that references it (17 files; find them with `grep -l mermaid_rs_renderer tests/*.rs`)
- Modify (package name `mermaid-rs-renderer` → `mermaidrs`): `scripts/check_repo.py`, `scripts/hard_gate.py`, `scripts/conformance_compare.py`, `.github/workflows/ci.yml` (packaged-crate path), `.github/workflows/release.yml` (crates.io existence check URL and messages), `flake.nix` (`pname`, `homepage`), `package.json` and `package-lock.json` (`name` → `mermaidrs-dev-tools`), `docs/release.md`, `docs/benchmark-suite-design.md`, `README.md` (dependency snippets only; the rest is Task 2)
- Leave untouched: `LICENSE`, `CHANGELOG.md` history entries, `docs/layout-compare-report/report.html` (generated historical report), `docs/superpowers/**`

**Interfaces:**
- Produces: crate `mermaidrs` v0.1.0. Every later task and milestone writes `use mermaidrs::…`.

- [ ] **Step 1: Record the pre-existing test state on unmodified code**

Run: `git switch -c m0-safety-net && cargo test --locked --all-features --lib --bins --tests --examples 2>&1 | grep -E "^test result|FAILED"`
Expected: all `test result: ok`. If anything fails on this machine, write the failing test names into the Task 1 commit message body as "pre-existing on macOS". Those tests are not to be "fixed" in M0.

- [ ] **Step 2: Make the repo check expect the new name (failing test)**

In `scripts/check_repo.py` `check_versions`, change the expected patterns to:

```python
"README.md": [
    rf'mermaidrs = "{re.escape(version)}"',
    rf'mermaidrs = \{{ version = "{re.escape(version)}", default-features = false \}}',
],
"src/lib.rs": [
    rf'mermaidrs = \{{ version = "{re.escape(version)}", default-features = false \}}'
],
```

- [ ] **Step 3: Run it to verify it fails**

Run: `python3 scripts/check_repo.py`
Expected: FAIL with `README.md: crate dependency example is not synchronized to 0.3.1` and the same for `src/lib.rs`.

- [ ] **Step 4: Rename**

Set `Cargo.toml` `[package]`:

```toml
name = "mermaidrs"
version = "0.1.0"
description = "Fast Mermaid diagram renderer in pure Rust - 23 diagram types, no browser"
repository = "https://github.com/darhnoel/mermaid-rs"
homepage = "https://github.com/darhnoel/mermaid-rs"
```

Replace `mermaid_rs_renderer` with `mermaidrs` and `mermaid-rs-renderer` with `mermaidrs` in the files listed above. In the README and `src/lib.rs` dependency snippets, the version becomes `0.1.0`. Then run `cargo update -w` to rewrite `Cargo.lock`.

- [ ] **Step 5: Verify**

Run: `python3 scripts/check_repo.py && cargo fmt -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --locked --all-features --lib --bins --tests --examples && cargo test --locked --no-default-features --lib && cargo test --locked --doc --all-features`
Expected: all pass, with the same results as Step 1.

Run: `grep -rln "mermaid_rs_renderer\|mermaid-rs-renderer" --exclude-dir=target --exclude-dir=.git --exclude-dir=node_modules .`
Expected: only `CHANGELOG.md`, `README.md` (credit line, added in Task 2; none yet), `docs/layout-compare-report/report.html` and `docs/superpowers/…`.

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "chore: rename crate to mermaidrs 0.1.0

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Make the README and release pipeline the fork's own

**Files:**
- Modify: `README.md`, `CHANGELOG.md`, `.github/workflows/release.yml`, `.github/workflows/ci.yml` (shellcheck step)
- Delete: `.github/scripts/update-aur.sh`, `.github/scripts/update-homebrew.sh`

**Interfaces:**
- Consumes: crate name and version from Task 1.

- [ ] **Step 1: Update the README**

- Title `mermaidrs`.
- A first paragraph saying it renders Mermaid natively in Rust, with no browser.
- A credit line: `mermaidrs began as a fork of [mermaid-rs-renderer](https://github.com/1jehuang/mermaid-rs-renderer) by 1jehuang (MIT).`
- Every `https://raw.githubusercontent.com/1jehuang/mermaid-rs-renderer/master/docs/...` image becomes the relative path `docs/...`.
- Benchmark tables get the note `Measured by the upstream project on v0.3.x.`
- Install section: `cargo install mermaidrs` (marked "after the first release"), `cargo install --git https://github.com/darhnoel/mermaid-rs`, and `nix run github:darhnoel/mermaid-rs -- --help`. Remove the Homebrew, Scoop and AUR lines (those taps belong to upstream).

- [ ] **Step 2: Add the CHANGELOG entry**

Add at the top of `CHANGELOG.md`:

```markdown
## mermaidrs v0.1.0 (unreleased)

- Forked from mermaid-rs-renderer v0.3.1 (https://github.com/1jehuang/mermaid-rs-renderer) and renamed to `mermaidrs`. Entries below this one are the upstream project's history.
```

- [ ] **Step 3: Remove upstream-only distribution from release and CI**

In `.github/workflows/release.yml`, delete the jobs that update Homebrew, AUR and Scoop (the ones using `HOMEBREW_TAP_TOKEN`, `update-homebrew.sh`, `update-aur.sh`, and the `1jehuang/mermaid-rs-renderer/releases/download` sha256 step). Keep the tag/version checks, the gate job, the binary builds, the GitHub release and the crates.io publish job.

In `.github/workflows/ci.yml`, change the shell-check step to:

```yaml
        run: |
          shellcheck scripts/remote-cargo.sh
          bash -n scripts/remote-cargo.sh
```

Delete the two `.github/scripts/*.sh` files.

- [ ] **Step 4: Verify**

Run: `python3 scripts/check_repo.py && grep -rn "1jehuang" --exclude-dir=target --exclude-dir=.git --exclude-dir=node_modules . | grep -v "^./CHANGELOG.md\|^./LICENSE\|^./docs/layout-compare-report\|^./docs/superpowers"`
Expected: the check passes. The grep prints only the README credit line.

If `actionlint` is installed (`brew install actionlint`), run `actionlint`. Expected: no output.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "docs: make README, changelog and release pipeline the fork's own

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: SVG snapshot gate on the reference runner

**Files:**
- Create: `tests/snapshot_suite.rs`, `.gitattributes`, `tests/snapshots/` (recorded in CI), `tests/snapshots/ENVIRONMENT.txt` (recorded in CI)
- Modify: `.github/workflows/ci.yml` (add the `workflow_dispatch` input and a `snapshots` job), `Cargo.toml` (`exclude` gains `"tests/snapshots/"`)

**Interfaces:**
- Produces: the env var `MERMAIDRS_SNAPSHOTS` with the values `check` | `update` (unset = skip). Snapshot file name = the corpus-relative path with `/` → `__` and `.mmd` → `.snap`. Snapshot content = the SVG from `mermaidrs::render(&source)`, or `ERROR: {err:#}\n` if it fails. M1–M3 plans rely on this contract.

- [ ] **Step 1: Write the failing tests**

`tests/snapshot_suite.rs` has a pure core, so each mode can be tested without touching `tests/snapshots`:

```rust
fn snapshot_name(rel: &str) -> String;                      // "tests/fixtures/flowchart/basic.mmd" -> "tests__fixtures__flowchart__basic.snap"
fn render_snapshot(source: &str) -> String;                 // Ok(svg) -> svg, Err(e) -> format!("ERROR: {e:#}\n")
enum Mode { Skip, Check, Update }
fn mode_from_env(value: Option<&str>) -> Mode;              // None -> Skip; "check"/"update"; anything else panics naming the value
fn compare(expected: &BTreeMap<String, String>, actual: &BTreeMap<String, String>) -> Vec<String>;
// returns one message per problem: "missing snapshot: <name>", "orphan snapshot: <name>",
// "differs: <name> (first difference at line N)"

#[test]
fn snapshot_name_flattens_relative_path() {
    assert_eq!(snapshot_name("tests/fixtures/flowchart/basic.mmd"), "tests__fixtures__flowchart__basic.snap");
    assert_eq!(snapshot_name("docs/comparison_sources/flowchart_basic.mmd"), "docs__comparison_sources__flowchart_basic.snap");
}

#[test]
fn render_snapshot_records_errors_instead_of_panicking() {
    assert!(render_snapshot("this is not mermaid").starts_with("ERROR: "));
    assert!(render_snapshot("flowchart TD; A-->B").starts_with("<svg"));
}

#[test]
fn check_mode_reports_missing_and_orphan_snapshots() {
    let expected = BTreeMap::from([("a.snap".into(), "x".into()), ("gone.snap".into(), "y".into())]);
    let actual = BTreeMap::from([("a.snap".into(), "x2".into()), ("new.snap".into(), "z".into())]);
    let problems = compare(&expected, &actual);
    assert!(problems.contains(&"missing snapshot: new.snap".to_string()));
    assert!(problems.contains(&"orphan snapshot: gone.snap".to_string()));
    assert!(problems.iter().any(|p| p.starts_with("differs: a.snap")));
    assert_eq!(problems.len(), 3);
}

#[test]
fn unset_mode_skips_with_message() {
    assert!(matches!(mode_from_env(None), Mode::Skip));
    assert!(matches!(mode_from_env(Some("check")), Mode::Check));
    assert!(matches!(mode_from_env(Some("update")), Mode::Update));
}

#[test]
#[should_panic(expected = "MERMAIDRS_SNAPSHOTS")]
fn unknown_mode_panics() { mode_from_env(Some("chek")); }

#[test]
fn fixture_svgs_match_reference_snapshots() { /* the gate, Step 3 */ }
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test --test snapshot_suite`
Expected: compile errors (functions not defined).

- [ ] **Step 3: Implement the functions and the gate**

The gate `fixture_svgs_match_reference_snapshots`:
- Read the mode with `mode_from_env(std::env::var("MERMAIDRS_SNAPSHOTS").ok().as_deref())`.
- `Skip`: print `snapshot gate skipped: set MERMAIDRS_SNAPSHOTS=check on the reference runner (ubuntu-24.04)` and return.
- Otherwise, collect the corpus (Global Constraints) relative to `CARGO_MANIFEST_DIR`, sorted, and render each one.
- `Update`: delete every `*.snap` in `tests/snapshots/`, then write the current set.
- `Check`: load `tests/snapshots/*.snap` and call `compare`. Panic listing every problem if any.
- Panic if the corpus is empty, so a path mistake cannot pass vacuously.
- Compare bytes exactly (no newline normalisation).

Create `.gitattributes`:

```
tests/snapshots/** -text
tests/fonts/** binary
tests/i18n/fixtures/** text eol=lf
```

Add `"tests/snapshots/"` to the `exclude` list in `Cargo.toml`.

- [ ] **Step 4: Run the unit tests to verify they pass**

Run: `cargo test --test snapshot_suite`
Expected: 5 tests pass. `fixture_svgs_match_reference_snapshots` passes and prints the skip message (run with `-- --nocapture` to see it).

- [ ] **Step 5: Add the CI job**

In `.github/workflows/ci.yml`, add under `on:`:

```yaml
  workflow_dispatch:
    inputs:
      record_snapshots:
        description: Re-record SVG snapshots on the reference runner and upload them as an artifact
        type: boolean
        default: false
```

Add this job:

```yaml
  snapshots:
    name: SVG snapshots (reference runner)
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v6
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - name: Check reference font environment
        if: ${{ !inputs.record_snapshots }}
        run: |
          fc-list : family style file | LC_ALL=C sort | sha256sum | cut -d' ' -f1 > /tmp/fonts.sha
          if ! diff -q /tmp/fonts.sha tests/snapshots/ENVIRONMENT.txt; then
            echo "::error::Reference font environment changed on ubuntu-24.04. Snapshots were not compared. Re-record them deliberately (workflow_dispatch record_snapshots=true) and review the diff."
            exit 1
          fi
      - name: Check snapshots
        if: ${{ !inputs.record_snapshots }}
        run: MERMAIDRS_SNAPSHOTS=check cargo test --locked --test snapshot_suite
      - name: Record snapshots
        if: ${{ inputs.record_snapshots }}
        run: |
          MERMAIDRS_SNAPSHOTS=update cargo test --locked --test snapshot_suite
          fc-list : family style file | LC_ALL=C sort | sha256sum | cut -d' ' -f1 > tests/snapshots/ENVIRONMENT.txt
      - uses: actions/upload-artifact@v4
        if: ${{ inputs.record_snapshots }}
        with:
          name: snapshots
          path: tests/snapshots/
```

The check steps fail until snapshots are recorded. That's expected and resolved in Step 7.

- [ ] **Step 6: Commit**

```bash
git add tests/snapshot_suite.rs .gitattributes .github/workflows/ci.yml Cargo.toml
git commit -m "test: SVG snapshot gate enforced on the ubuntu-24.04 reference runner

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 7: Record the snapshots on the reference runner (needs the owner's go-ahead to push)**

Ask the owner for permission to push the branch `m0-safety-net` to `origin` (`darhnoel/mermaid-rs`). Then run:

```bash
git push -u origin m0-safety-net
gh workflow run ci.yml --ref m0-safety-net -f record_snapshots=true
gh run watch "$(gh run list --workflow ci.yml --branch m0-safety-net --event workflow_dispatch -L1 --json databaseId -q '.[0].databaseId')"
gh run download "$(gh run list --workflow ci.yml --branch m0-safety-net --event workflow_dispatch -L1 --json databaseId -q '.[0].databaseId')" -n snapshots -D tests/snapshots
ls tests/snapshots/*.snap | wc -l   # equals the corpus size: find tests/fixtures docs/comparison_sources benches/fixtures -name '*.mmd' | wc -l
git add tests/snapshots && git commit -m "test: record reference SVG snapshots

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>" && git push
```

Expected: the push-triggered CI run's `SVG snapshots (reference runner)` job is green.

---

### Task 4: Benchmark baseline tool and the M0 baseline

**Files:**
- Create: `scripts/bench_baseline.py`, `scripts/tests/test_bench_baseline.py`, `benches/baselines/m0-<machine>-<system>.json`
- Modify: `.github/workflows/ci.yml` (`build` job: add `python3 -m unittest discover -s scripts/tests -v` after `Compile Python tooling`)

**Interfaces:**
- Produces: `python3 scripts/bench_baseline.py record --name NAME` writes `benches/baselines/NAME-<platform.machine()>-<platform.system()>.json` shaped as `{"name": str, "machine": str, "system": str, "benches": {"<group>/<bench>": mean_ns_float}}`. `python3 scripts/bench_baseline.py compare --baseline PATH [--tolerance 0.10] [--filter REGEX]` exits 1 if any bench's mean exceeds `baseline × (1 + tolerance)`. Later milestones use `compare` against `m0`.

- [ ] **Step 1: Write the failing tests**

```python
# scripts/tests/test_bench_baseline.py
import json, sys, tempfile, unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bench_baseline as bb

class CollectTest(unittest.TestCase):
    def test_collect_reads_mean_point_estimates(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d, "render_svg", "flowchart_small", "m0")
            p.mkdir(parents=True)
            (p / "estimates.json").write_text(json.dumps({"mean": {"point_estimate": 1234.5}}))
            self.assertEqual(bb.collect(Path(d), "m0"), {"render_svg/flowchart_small": 1234.5})

class CompareTest(unittest.TestCase):
    def test_compare_flags_regressions_over_tolerance(self):
        base = {"a": 100.0, "b": 100.0, "c": 100.0}
        cur = {"a": 109.0, "b": 111.0, "d": 5.0}
        self.assertEqual(bb.regressions(base, cur, 0.10), [("b", 100.0, 111.0)])

    def test_compare_reports_benches_missing_from_current_run(self):
        self.assertEqual(bb.missing({"a": 1.0, "c": 1.0}, {"a": 1.0}), ["c"])
```

- [ ] **Step 2: Run them to verify they fail**

Run: `python3 -m unittest discover -s scripts/tests -v`
Expected: FAIL with `ModuleNotFoundError: No module named 'bench_baseline'`.

- [ ] **Step 3: Implement `scripts/bench_baseline.py` (stdlib only)**

```python
def collect(criterion_dir: Path, baseline: str) -> dict[str, float]: ...
    # every <criterion_dir>/**/<baseline>/estimates.json; key = path between criterion_dir and <baseline>, joined with "/"
def regressions(base: dict[str, float], cur: dict[str, float], tolerance: float) -> list[tuple[str, float, float]]: ...
    # benches in both, cur > base * (1 + tolerance); sorted by name
def missing(base: dict[str, float], cur: dict[str, float]) -> list[str]: ...
def main() -> int: ...
    # argparse subcommands record/compare. Both run:
    # cargo bench --locked --features benchmark --bench renderer -- --save-baseline <name>
    # (compare uses the name "current"), then collect(ROOT/"target"/"criterion", name).
    # compare prints a table (bench, baseline ns, current ns, change %) and returns 1 on any regression or missing bench.
```

`--filter REGEX` limits both the comparison and the cargo bench run (pass it through as Criterion's filter argument).

- [ ] **Step 4: Run them to verify they pass**

Run: `python3 -m unittest discover -s scripts/tests -v && python3 scripts/bench_baseline.py --help && python3 scripts/check_repo.py`
Expected: 3 tests pass, help prints, and the repo check passes.

- [ ] **Step 5: Record the M0 baseline on the owner's Mac**

Quit heavy apps first, then run on AC power: `python3 scripts/bench_baseline.py record --name m0`
Expected: `benches/baselines/m0-arm64-Darwin.json` with one entry per Criterion bench in `benches/renderer.rs` (groups `parse`, `layout`, `layout_edge_routing`, `layout_edge_routing_grid_modes`, `render_svg`, `end_to_end`).

Then run: `python3 scripts/bench_baseline.py compare --baseline benches/baselines/m0-arm64-Darwin.json`
Expected: exit 0 (same code, so within noise). If it exits 1, the machine is too noisy. Re-record and note it in the commit message.

- [ ] **Step 6: Commit**

```bash
git add scripts/bench_baseline.py scripts/tests benches/baselines .github/workflows/ci.yml
git commit -m "bench: baseline record/compare tool and the M0 baseline

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: i18n fixtures

**Files:**
- Create: `tests/i18n/fixtures/{ja,km,km-en,zh,ko,th}/{flowchart,sequence,class,state,mindmap,pie}.mmd` (36 files), `tests/i18n/README.md`, `tests/i18n_fixture_suite.rs`

**Interfaces:**
- Produces: the fixture set at `tests/i18n/fixtures/<lang>/<diagram>.mmd`. Task 6 subsets fonts from it, and M2's `tests/i18n_suite.rs` asserts on it.

- [ ] **Step 1: Write the failing test**

```rust
// tests/i18n_fixture_suite.rs
const LANGS: [&str; 6] = ["ja", "km", "km-en", "zh", "ko", "th"];
const DIAGRAMS: [&str; 6] = ["flowchart", "sequence", "class", "state", "mindmap", "pie"];

#[test]
fn every_i18n_fixture_exists_and_parses() {
    // for each lang × diagram: file exists; mermaidrs::parse_mermaid_strict(&src) is Ok;
    // collect all failures, then assert they are empty, listing each path and error
}

#[test]
fn every_i18n_fixture_has_visible_non_ascii_text() {
    // each file contains at least 20 non-ASCII, non-whitespace chars
}

#[test]
fn i18n_fixtures_contain_no_zero_width_space() {
    // no U+200B anywhere: fixtures must exercise ICU breaks, not the author override
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test --test i18n_fixture_suite`
Expected: FAIL. `every_i18n_fixture_exists_and_parses` lists all 36 missing files.

- [ ] **Step 3: Write the fixtures**

What every fixture must contain:
- At least one node or participant label long enough to need wrapping: CJK ≥ 20 characters with no spaces, Khmer or Thai ≥ 30 code points with no spaces inside the phrase.
- At least one edge or message label.
- Visible text in the target language. Mermaid identifiers may stay ASCII (`A["…"]`, `class A["…"]`, `participant A as …`). If a syntax form fails to parse, switch to another valid form and keep the non-ASCII text visible.

What each language must exercise:
- `ja`: `？`, `。`, `、`, a `「…」` pair, small kana (`ッ`, `ャ`), and `ー`, placed so that a per-character wrap at ~12 characters would put `？` or `」` at the start of a line.
- `km`: coeng subscripts (U+17D2 sequences), vowels above and below the base (`ិ ី ុ ូ ើ ៀ`), and Khmer digits (`០`–`៩`) in at least one label. At least one label must be several words with no spaces between them.
- `km-en`: labels mixing Khmer and English in one line (for example `ចូល login ទៅ dashboard`).
- `zh`: Simplified Chinese, including `，` `。` `？`.
- `ko`: Hangul, with spaces between words.
- `th`: Thai with no spaces between words and tone marks above.

`tests/i18n/README.md` holds a table with one row per language: what it exercises, its source, and its review status. The `km` and `km-en` rows start as `Draft – awaiting owner review`.

- [ ] **Step 4: Run it to verify it passes**

Run: `cargo test --test i18n_fixture_suite`
Expected: 3 tests pass.

- [ ] **Step 5: Commit**

```bash
git add tests/i18n tests/i18n_fixture_suite.rs
git commit -m "test: i18n fixtures for ja, km, km-en, zh, ko, th

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 6: Owner review of the Khmer text**

Ask the owner to correct `tests/i18n/fixtures/km/*.mmd` and `km-en/*.mmd`: natural wording, real words, correct spelling. Apply the corrections, rerun Step 4, change the README status to `Reviewed by owner <date>`, and commit `test: owner-reviewed Khmer fixtures`. Task 6 runs after this step, because its CJK subsets are cut from the fixture text, though Khmer and Thai use full fonts.

---

### Task 6: Committed OFL test fonts with a coverage test

**Files:**
- Create: `tests/fonts/NotoSans/{NotoSans-Regular.ttf,NotoSans-Bold.ttf,OFL.txt}`, `tests/fonts/NotoSansKhmer/{NotoSansKhmer-Regular.ttf,NotoSansKhmer-Bold.ttf,OFL.txt}`, `tests/fonts/NotoSansThai/{NotoSansThai-Regular.ttf,OFL.txt}`, `tests/fonts/NotoSansCJK/{NotoSansJP-Subset.otf,NotoSansSC-Subset.otf,NotoSansKR-Subset.otf,LICENSE}`, `tests/fonts/SOURCES.md`, `scripts/subset_test_fonts.py`, `tests/i18n_fonts_suite.rs`
- Modify: `Cargo.toml` (`exclude` gains `"tests/fonts/"` and `"tests/i18n/"`)

**Interfaces:**
- Consumes: the fixtures from Task 5.
- Produces: the font directory `tests/fonts/`. M2's FontSet tests load exactly this directory with system fonts off.

- [ ] **Step 1: Write the failing tests**

```rust
// tests/i18n_fonts_suite.rs — uses ttf_parser (a regular dependency of the crate)
#[test]
fn every_test_font_parses() {
    // every .ttf/.otf under tests/fonts parses with ttf_parser::Face::parse(&data, 0)
}

#[test]
fn every_test_font_directory_ships_its_license() {
    // each immediate subdirectory of tests/fonts has OFL.txt or LICENSE; that file contains "SIL OPEN FONT LICENSE"
    // and does NOT contain "Reserved Font Name" (subsetting a font with an RFN would require renaming it)
}

#[test]
fn every_i18n_fixture_character_is_covered_by_a_test_font() {
    // for every char in every tests/i18n/fixtures/**/*.mmd, skipping ch.is_whitespace() and
    // U+200B..=U+200D, U+FEFF: some test font has glyph_index(ch).is_some().
    // Failure lists "<fixture>: '<ch>' U+XXXX" for every uncovered char.
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test --test i18n_fonts_suite`
Expected: `every_i18n_fixture_character_is_covered_by_a_test_font` FAILS listing every non-ASCII character. The other two pass vacuously or fail on the missing directory. Make the license test assert that `tests/fonts` exists, so it fails too.

- [ ] **Step 3: Download the full fonts and licenses**

```bash
B=https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts
mkdir -p tests/fonts/{NotoSans,NotoSansKhmer,NotoSansThai,NotoSansCJK}
curl -fL -o tests/fonts/NotoSans/NotoSans-Regular.ttf           $B/NotoSans/unhinted/ttf/NotoSans-Regular.ttf
curl -fL -o tests/fonts/NotoSans/NotoSans-Bold.ttf              $B/NotoSans/unhinted/ttf/NotoSans-Bold.ttf
curl -fL -o tests/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf $B/NotoSansKhmer/unhinted/ttf/NotoSansKhmer-Regular.ttf
curl -fL -o tests/fonts/NotoSansKhmer/NotoSansKhmer-Bold.ttf    $B/NotoSansKhmer/unhinted/ttf/NotoSansKhmer-Bold.ttf
curl -fL -o tests/fonts/NotoSansThai/NotoSansThai-Regular.ttf   $B/NotoSansThai/unhinted/ttf/NotoSansThai-Regular.ttf
curl -fL -o tests/fonts/NotoSans/OFL.txt      https://raw.githubusercontent.com/notofonts/latin-greek-cyrillic/main/OFL.txt
curl -fL -o tests/fonts/NotoSansKhmer/OFL.txt https://raw.githubusercontent.com/notofonts/khmer/main/OFL.txt
curl -fL -o tests/fonts/NotoSansThai/OFL.txt  https://raw.githubusercontent.com/notofonts/thai/main/OFL.txt
curl -fL -o tests/fonts/NotoSansCJK/LICENSE   https://raw.githubusercontent.com/notofonts/noto-cjk/main/Sans/LICENSE
```

The full CJK sources go to a scratch directory, not the repo:

```bash
SRC=$(mktemp -d)
for r in JP SC KR; do curl -fL -o "$SRC/NotoSans$r-Regular.otf" https://raw.githubusercontent.com/notofonts/noto-cjk/main/Sans/SubsetOTF/$r/NotoSans$r-Regular.otf; done
```

- [ ] **Step 4: Implement `scripts/subset_test_fonts.py`**

`main()` parses `--fixtures DIR --source DIR --out DIR` with argparse **before** importing `fontTools.subset`, so `--help` works without fontTools.

Characters kept = every character in `DIR/**/*.mmd` + printable ASCII + U+3000–U+303F + U+FF01–U+FF60.

For each `NotoSans{JP,SC,KR}-Regular.otf` in `--source`, write `--out/NotoSans{JP,SC,KR}-Subset.otf` using fontTools subset with options `layout_features=["*"]`, `name_IDs=["*"]`, `notdef_outline=True`, `glyph_names=False`, so all GSUB/GPOS lookups survive. Print each output's size.

- [ ] **Step 5: Subset, write SOURCES.md, run the tests**

```bash
python3 -m venv "$SRC/venv" && "$SRC/venv/bin/pip" install fonttools
"$SRC/venv/bin/python" scripts/subset_test_fonts.py --fixtures tests/i18n/fixtures --source "$SRC" --out tests/fonts/NotoSansCJK
python3 scripts/subset_test_fonts.py --help        # stdlib-only python: must exit 0
```

`tests/fonts/SOURCES.md` contains a table: file | source URL | sha256 of the downloaded original. It also records the fontTools version and the exact subset command.

Run: `cargo test --test i18n_fonts_suite && python3 scripts/check_repo.py && du -sh tests/fonts`
Expected: 3 tests pass, the repo check passes, and the total is under 5 MB. If over, report the sizes to the owner before committing.

- [ ] **Step 6: Commit**

```bash
git add tests/fonts scripts/subset_test_fonts.py tests/i18n_fonts_suite.rs Cargo.toml
git commit -m "test: OFL test fonts covering every i18n fixture character

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: M0 exit check

**Files:** none (verification only).

- [ ] **Step 1: Full local gate**

Run: `cargo fmt -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo check --locked --no-default-features && cargo test --locked --all-features --lib --bins --tests --examples && cargo test --locked --no-default-features --lib && cargo test --locked --doc --all-features && python3 scripts/check_repo.py && python3 -m unittest discover -s scripts/tests && cargo package --locked`
Expected: everything passes, and the test results match Task 1 Step 1 plus the new suites.

- [ ] **Step 2: Output unchanged versus upstream code**

Build `mmdr` from `master` (pre-rename) and from `m0-safety-net`, render every corpus fixture with both, and compare.

Run:

```bash
BASE=$(mktemp -d)/m0-base
git worktree add "$BASE" master && (cd "$BASE" && cargo build --release --bin mmdr) && cargo build --release --bin mmdr
for f in $(find tests/fixtures docs/comparison_sources benches/fixtures -name '*.mmd'); do cmp -s <("$BASE/target/release/mmdr" -i "$f" 2>&1) <(target/release/mmdr -i "$f" 2>&1) || echo "DIFF $f"; done
git worktree remove "$BASE"
```

Expected: no `DIFF` lines.

- [ ] **Step 3: CI green and hand-off (needs the owner's go-ahead to push)**

After the owner approves, push and confirm all CI jobs are green on `m0-safety-net` (`gh run watch`). Then hand off to superpowers:finishing-a-development-branch so the owner decides how M0 merges into `master`.
