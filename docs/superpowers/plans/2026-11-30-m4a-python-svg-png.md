# M4a – Python package: SVG and PNG — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `pip install mermaidrs` gives Python 3.9+ users `render_svg` and `render_png`, with themes, config, fonts, typed errors and missing-glyph warnings, from one abi3 wheel per platform. The output is the same as the `mmdr` CLI.

**Architecture:**
- **Rust core.** It gains one public function, `render_png`, which draws exactly what `mmdr -e png` draws. It also gains a scale factor.
- **Binding crate.** A new `crates/mermaidrs-py` holds the PyO3 bindings, as an abi3-py39 cdylib. It calls the public API, plus `mermaidrs::__internal` for theme presets and CLI-style config dicts, the way `mmdr` does.
- **Python layer.** A thin pure-Python package in `python/mermaidrs/` holds the exceptions, the warning class, the `Fonts` dataclass and the `.pyi` stubs.
- **Build and release.** maturin builds it. The wheel CI and release workflow follow Codimate's proven `release.yml`: PyO3/maturin-action, then trusted publishing.

**Tech Stack:** Rust 2024, PyO3 (`abi3-py39`), maturin ≥ 1.9, pytest, mypy `--strict`.

**Spec:** docs/superpowers/specs/2026-11-28-i18n-scene-python-design.md, §6.4 "The Python package" and §6.1 (repository shape: `crates/mermaidrs-py/`, `python/mermaidrs/`, a root `pyproject.toml`).

**Scope:**
- **In.** The owner ordered Python before Codimate (2026-11-30), so this plan delivers §6.4's `render_svg`, `render_png`, `Fonts`, `MermaidSyntaxError`, `RenderError`, `MissingGlyphWarning` and `__version__`.
- **Out.**
  - `render_scene` and the `Diagram`/`Element` types come with M3. They are added to Python later, without breaking anything.
  - Pickling is §6.5 gate 5. It applies to the scene dataclasses, so it is deferred with them.
- **PyPI.** Publishing needs the owner to create the `mermaidrs` PyPI project and link trusted publishing (spec §9). Task 5 stops at a release workflow that builds every wheel and is ready to publish.

## Global Constraints

- **Python API (spec §6.4).** Arguments after `src` are keyword-only:
  - `render_svg(src: str, *, theme: str = "default", config: dict | None = None, fonts: Fonts | None = None, strict_fonts: bool = False) -> str`
  - `render_png(src: str, *, scale: float = 2.0, background: str | None = None, theme: str = "default", config: dict | None = None, fonts: Fonts | None = None, strict_fonts: bool = False) -> bytes`
  - `Fonts(system: bool = True, files: list[str] = [], dirs: list[str] = [], data: list[bytes] = [])`
  - `MermaidSyntaxError(ValueError)` with attributes `line: int`, `col: int`, `message: str`; `RenderError(Exception)`; `MissingGlyphWarning(UserWarning)` raised via `warnings.warn`.
  - `__version__: str`, equal to the crate version.
- **`theme`** accepts `default`, `dark`, `forest`, `neutral` and `modern`, the CLI's `-t` presets. An unknown name raises `ValueError` and lists the valid names.
- **`config`** accepts the same JSON-shaped dict as `mmdr -c` (`themeVariables`, `flowchart`, …), applied the same way the CLI applies it. It is applied before the diagram's own `%%{init}%%`, which wins, as in the CLI.
- **`background=None`** means the theme's background, exactly as `mmdr` does. *(Claude's call, a deviation from the spec example `background="white"`: with `"white"`, the dark theme would draw on white. The spec author is Claude, so this is recorded rather than asked.)*
- **Same output as the CLI.**
  - `render_svg(src)` equals `mmdr -e svg` byte for byte, for every corpus fixture.
  - `render_png(src, scale=1.0)` equals `mmdr -e png` byte for byte, for every corpus fixture.
- **The GIL is released** during parse, layout, render and rasterize (`Python::allow_threads`).
- **Errors.**
  - A parse error becomes `MermaidSyntaxError` with the 1-based `line` and `col` from `ParseError`. Where the variant has no column, `col` is `0`.
  - Strict fonts with missing glyphs, a PNG failure or any other failure becomes `RenderError`, whose message is the Rust error's `Display`.
- **Rust public API** grows by exactly `render_png` and `PngOptions`. Update `scripts/public_api.txt` and the CHANGELOG. `PngOptions` is `#[non_exhaustive]`, with `Default` and builder methods.
- **The rest of the workspace is untouched.**
  - `cargo test --workspace` keeps working without Python installed, so `crates/mermaidrs-py` is a workspace member but not in `default-members`.
  - All existing gates stay green: `compare_renders --base m3-step0` gives `293 fixtures, 0 differences`, plus the snapshots, clippy, fmt, the size checks and the API gate.
- **Commits.** Branch `m4a-python` from `master`, one commit per task. Message trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push.

## Review Focus

1. **Threads.** Rendering the same diagram from 8 Python threads at once gives 8 identical results. A long render does not block other Python threads. The font set must not leak between threads, since `with_font_set` is thread-local. Tested in Task 3 (`test_parallel_renders_match_and_release_the_gil`).
2. **Non-ASCII input and errors.** A Khmer or Japanese diagram renders with the bundled and system fonts. A syntax error on line 3 of a Japanese diagram reports `line == 3`. Tested in Task 3.
3. **Bad arguments.**
   - `scale <= 0`, NaN or inf raises `ValueError`.
   - A `config` that is not a dict, or holds a non-JSON value, raises `TypeError`/`ValueError`, never a panic.
   - A nonexistent font file raises `RenderError` (or `ValueError`) naming the path.
   - Tested in Task 3.
4. **A Rust panic is never an abort.** A panic in the core (for example on a hostile input) arrives as `RenderError`, and the interpreter keeps running. PyO3 turns panics into `PanicException`. Wrap the call in `catch_unwind` and map it to `RenderError`. Tested in Task 3 with a test-only hook.
5. **The PNG really matches.** A dark-theme PNG has the dark background, and `scale=2.0` doubles both pixel dimensions exactly. Tested in Task 1 (Rust) and Task 3 (Python).

---

### Task 1: Rust `render_png` (the PNG `mmdr` draws, plus scale)

**Files:**
- Modify: `src/render/png.rs`. Factor the rasterization out of `write_output_png` into `pub(crate) fn rasterize_png(svg: &str, render_cfg_size: (f32, f32), theme: &Theme, scale: f32) -> anyhow::Result<Vec<u8>>`. `write_output_png` calls it with `scale = 1.0` and writes the bytes, so the CLI's output is unchanged.
- Modify: `src/lib.rs` (or a new `src/png_api.rs`), behind `#[cfg(feature = "png")]`:
  - `pub fn render_png(input: &str, options: RenderOptions, png: PngOptions) -> Result<Vec<u8>, Error>`;
  - `#[non_exhaustive] #[derive(Clone, Debug)] pub struct PngOptions { pub scale: f32, pub background: Option<String> }` with `Default` (`scale: 1.0`, `background: None`), `with_scale`, `with_background`.
  - It renders the SVG the way `render_with_options` does, with the effective theme after any `%%{init}%%` override. It rasterizes with that theme's font family, and with `background.unwrap_or(theme.background)`.
- Modify: `src/error.rs`: add `#[cfg(feature = "png")] Png(PngError)` to `Error`, with an opaque `PngError` like `SceneError`.
- Modify: `scripts/public_api.txt` (via `--update`: `render_png`, `PngOptions`, `PngError` with `[feature=png]`), `CHANGELOG.md`, and the README library section (replace the "planned" note with a 3-line example).
- Test: inline in `src/render/png.rs` or `tests/png_api.rs`.

- [ ] **Step 1: Write the failing tests.**
  - `render_png_matches_mmdr_png_bytes`: for 5 corpus fixtures (a flowchart, a sequence, a pie, Khmer, and the dark theme via `%%{init}%%`), `render_png(src, RenderOptions::default(), PngOptions::default())` equals the bytes `mmdr -i f -o out.png -e png` writes. Run the built `mmdr` binary from `env!("CARGO_BIN_EXE_mmdr")` if the test lives in `crates/mmdr`, or call `__internal::render::write_output_png` into a temp file.
  - `render_png_scale_doubles_dimensions`: decode the PNG IHDR (width at bytes 16–19 and height at bytes 20–23, big-endian). `scale = 2.0` gives exactly twice the `scale = 1.0` width and height.
  - `render_png_rejects_bad_scale`: `0.0`, `-1.0`, `NaN` and `inf` each give `Err(Error::Png(_))`, with no panic.
  - `dark_theme_png_has_dark_background`: pixel (0,0) of a dark-theme render is the dark theme's background color.
- [ ] **Step 2:** run them and see each fail.
- [ ] **Step 3: Implement.** Scale is applied as `Transform::from_scale(scale, scale)`, with the pixmap size `ceil(size * scale)`.
- [ ] **Step 4: Run.** The tests; `python3 scripts/compare_renders.py --base m3-step0` gives `293 fixtures, 0 differences`; `python3 scripts/check_public_api.py` passes after `--update`; the nameability gates; clippy, both builds; fmt.
- [ ] **Step 5: Commit.** `feat(api): render_png with PngOptions (same PNG as mmdr, plus scale)`

### Task 2: Binding crate and Python package skeleton (builds and imports)

**Files:**
- Create: `crates/mermaidrs-py/Cargo.toml`:
  - `crate-type = ["cdylib"]`, `name = "mermaidrs_py"`, `publish = false`;
  - `pyo3 = { version = "<latest 0.2x that builds; Codimate uses 0.22>", features = ["abi3-py39"] }`;
  - a feature `extension-module = ["pyo3/extension-module"]`;
  - `mermaidrs = { path = "../..", features = ["png", "bundled-fonts"] }`.
- Create: `crates/mermaidrs-py/src/lib.rs`: `#[pymodule] fn _mermaidrs`, exposing only `__version__` for now.
- Modify: root `Cargo.toml`: add `crates/mermaidrs-py` to `members`, but not to `default-members`.
- Create: `pyproject.toml`, modelled on `~/Developments/codimate/pyproject.toml`:
  - `[build-system] maturin>=1.9,<2.0`;
  - `[project] name = "mermaidrs"`, `requires-python = ">=3.9"`, `license = "MIT"`;
  - `license-files = ["LICENSE", "assets/fonts/NotoSansKhmer/OFL.txt"]`, because the bundled font's OFL must travel with the wheel;
  - classifiers for 3.9–3.13;
  - `[tool.maturin] manifest-path = "crates/mermaidrs-py/Cargo.toml"`, `python-source = "python"`, `module-name = "mermaidrs._mermaidrs"`, `features = ["extension-module"]`, `profile = "release"`.
- Create: `python/mermaidrs/__init__.py` (re-exports and `__version__`), `python/mermaidrs/py.typed`, `python/tests/test_import.py`.
- Modify: `.gitignore`: add `.venv/`, `python/mermaidrs/*.so` and `*.pyd`.

- [ ] **Step 1: Write `test_version_matches_crate`.** `mermaidrs.__version__` equals the `version` in the root `Cargo.toml` (read it with `tomllib`, or `tomli` on 3.9–3.10). It fails before the build.
- [ ] **Step 2: Build and run.**
  - `python3 -m venv .venv && .venv/bin/pip install "maturin>=1.9,<2" pytest`
  - `.venv/bin/maturin develop`
  - `.venv/bin/pytest python/tests -q`: passes.
- [ ] **Step 3: Check the Rust side is untouched.** `cargo test --locked --workspace -q` still runs without Python. `cargo build --locked -p mermaidrs-py` builds. `cargo clippy --locked -p mermaidrs-py -- -D warnings` is clean.
- [ ] **Step 4: Commit.** `feat(python): mermaidrs-py crate and package skeleton (maturin, abi3-py39)`

### Task 3: `render_svg`, `render_png`, `Fonts`, errors and warnings

**Files:**
- Modify: `crates/mermaidrs-py/src/lib.rs`, split into `src/{lib,render,fonts,errors}.rs` if it grows past ~300 lines.
  - Native functions: `_render_svg(src, theme, config_json: Option<String>, fonts: Option<FontSpec>, strict_fonts) -> (String, Vec<(String, String)>)` returns the SVG and the warnings as `(script, text)`. `_render_png(..., scale, background)` returns `(Vec<u8>, warnings)`.
  - The config dict reaches Rust as JSON text (`json.dumps` in Python). Rust applies it the way `mmdr -c` does, through `mermaidrs::__internal` (find the CLI's path in `crates/mmdr/src/cli.rs`: `load_config_with_theme` or equivalent).
  - The theme comes from `Theme::from_name`.
  - Every native call runs inside `py.allow_threads` and `std::panic::catch_unwind`.
- Create: `python/mermaidrs/_api.py`: the public functions. They validate the arguments (theme name, `scale` finite and > 0, `config` a dict), call the native function, issue `warnings.warn(MissingGlyphWarning(...))` once per warning, and map errors.
- Create: `python/mermaidrs/_errors.py` (`MermaidSyntaxError`, `RenderError`, `MissingGlyphWarning`) and `python/mermaidrs/_fonts.py` (the `Fonts` dataclass, frozen).
- Test: `python/tests/test_render.py`, `python/tests/test_errors.py`, `python/tests/test_threads.py`.

- [ ] **Step 1: Write the failing tests.**
  - `test_svg_matches_cli_for_every_fixture`: for each corpus fixture, `render_svg(src)` equals the stdout of `mmdr -e svg` (the binary from `target/release-fast/mmdr`, built in a fixture). Skip with a reason if the binary is absent.
  - `test_png_scale_1_matches_cli_png`: 5 fixtures, compared byte for byte with `mmdr -e png`.
  - `test_png_scale_2_doubles_size`: the IHDR width and height double.
  - `test_theme_names`: each of the 5 presets renders. `theme="nope"` raises `ValueError`, and the message names `forest`.
  - `test_config_dict_applies_like_cli`: `{"themeVariables": {"primaryColor": "#ff0000"}}` gives an SVG containing `#ff0000`, equal to `mmdr -c` with the same JSON file.
  - `test_syntax_error_has_line_and_col`: a Japanese flowchart with a broken line 3 raises `MermaidSyntaxError` with `e.line == 3`, and it is an instance of `ValueError`.
  - `test_missing_glyphs_warn_and_strict_raises`: Japanese text with `Fonts(system=False)`. The bundled font is Khmer only, so Japanese is uncovered. Assert `pytest.warns(MissingGlyphWarning)`, and that `strict_fonts=True` raises `RenderError`.
  - `test_fonts_files_and_dirs`: `Fonts(system=False, dirs=["tests/fonts/NotoSansCJK"])` renders the same Japanese text with no warning. A missing file path raises an error naming the path.
  - `test_bad_arguments`: `scale` of `0`, `-1`, `nan` or `inf` raises `ValueError`; `config=[1]` raises `TypeError`.
  - `test_parallel_renders_match_and_release_the_gil`: 8 threads render a medium flowchart and give identical results. While a 200-node flowchart renders in one thread, a pure-Python counter thread advances. Assert that it advanced at least 10 times.
  - `test_rust_panic_becomes_render_error`: through a native test-only function `_debug_panic()`, compiled in only with a `test-hooks` cargo feature that maturin passes in CI, `RenderError` is raised and the interpreter continues.
- [ ] **Step 2:** `maturin develop` and `pytest`: the tests fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** pytest is all green; `cargo clippy -p mermaidrs-py -- -D warnings` is clean; the Rust workspace gates are unchanged.
- [ ] **Step 5: Commit.** `feat(python): render_svg and render_png with themes, config, fonts, typed errors and warnings`

### Task 4: Type stubs, typing checks and a Python CI job

**Files:**
- Create: `python/mermaidrs/__init__.pyi` (or inline annotations in the `.py` files, plus a `_mermaidrs.pyi` for the native module). It covers every public name with the exact signatures from Global Constraints.
- Create: `python/tests/typing_check.py`, a file that uses the API the way a user would. `mypy --strict` must pass on it, and on purpose-written misuses (`render_svg(1)`) it must fail. Check this with `# type: ignore[arg-type]` plus mypy's `warn_unused_ignores`.
- Modify: `.github/workflows/ci.yml`: add a job `python` on ubuntu, macOS and windows, with Python 3.9 and 3.13. It installs maturin and pytest, runs `maturin develop --features test-hooks`, `pytest python/tests -q`, and `mypy --strict python/tests/typing_check.py python/mermaidrs`. Pin it in `scripts/check_repo.py`.

- [ ] **Step 1:** write `typing_check.py`; run mypy and see it fail, because there are no stubs yet.
- [ ] **Step 2:** add the stubs; mypy `--strict` passes.
- [ ] **Step 3:** add the CI job; `python3 scripts/check_repo.py` passes.
- [ ] **Step 4: Commit.** `feat(python): type stubs, mypy --strict check, and a Python CI job`

### Task 5: Wheels, release workflow and docs

**Files:**
- Create: `.github/workflows/release-python.yml`, adapted from `~/Developments/codimate/.github/workflows/release.yml`.
  - Trigger: tag `py-v*`, plus `workflow_dispatch`.
  - Matrix: macOS arm64 and x86_64, manylinux x86_64 and aarch64, musllinux x86_64, Windows x64.
  - Build: `PyO3/maturin-action@v1` with `--release --out dist` and `manylinux: auto`, plus an sdist job.
  - Smoke test: each wheel is installed into a fresh venv, then `import mermaidrs; mermaidrs.render_svg("flowchart LR; A-->B")` runs.
  - Publish: `pypa/gh-action-pypi-publish@release/v1` with `environment: pypi` and `id-token: write`. It runs only on a tag, and only when a repository variable `PYPI_ENABLED == 'true'`, so nothing publishes before the owner creates the PyPI project.
- Modify: `README.md`: add a "Use from Python" section with `pip install mermaidrs` (note: "after the first release") and a 4-line example.
- Create: `python/README.md`, the PyPI long description: a short version of the README. Set `[project] readme = "python/README.md"`.
- Modify: `docs/release.md`: the Python release steps, and the owner's one-time PyPI setup.

- [ ] **Step 1: Validate the workflow locally.**
  - `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/release-python.yml'))"`; install `pyyaml` in `.venv` if needed.
  - Run `actionlint` if it is installed.
  - `maturin build --release` builds a wheel locally. Then `.venv/bin/pip install dist/*.whl --force-reinstall` and the smoke import passes.
- [ ] **Step 2:** write the docs.
- [ ] **Step 3: Run.** All Rust gates, the pytest suite, `check_repo.py`, and the size checks.
- [ ] **Step 4: Commit.** `ci(python): wheel build and gated PyPI release workflow; Python docs`

## Self-review (done while writing)

- **Spec coverage, §6.4.**
  - Module `mermaidrs`, PyO3 abi3-py39, maturin: Task 2.
  - GIL released: Task 3.
  - `render_svg`/`render_png` signatures: Tasks 1 and 3.
  - `Fonts(system, files, dirs, data)`: Task 3.
  - `MermaidSyntaxError(line, col, message)` (a `ValueError` subclass), `RenderError`, `MissingGlyphWarning` via `warnings.warn`, `__version__`: Tasks 2–3.
  - `config` as the CLI dict and `theme` as built-in names: Task 3.
  - Packaging matrix, sdist, trusted publishing and stubs checked by mypy: Tasks 4–5.
  - Pyright: left out. mypy `--strict` alone keeps the CI job free of Node; noted as a deviation.
- **Spec coverage, §6.5 gate 5.**
  - API round-trips, errors with line and col, warnings, GIL release, stubs: Tasks 3–4.
  - Pickling: deferred with the scene types, which are what it applies to.
- **Deferred to after M3:** `render_scene`, `Diagram`, `Element`, `Command` and the paints.
- **Deviations, recorded:**
  - `background=None` means the theme's background.
  - Pyright is not run.
  - The binding crate uses `mermaidrs::__internal` for config dicts, like `mmdr`.
- **Names:** `render_png`, `PngOptions` and `PngError` are spelled the same way in Tasks 1 and 3. So are `_render_svg`/`_render_png` and `Fonts`.
