# TODO

Open work found along the way that is not in a milestone plan yet. Newest first.

## Security: what the injection fix does not cover

*2026-12-01. The fix itself is in the changelog; `tests/injection_suite.rs` guards it.*

- **Values are cleaned, not escaped at each write.** Theme colours, the `requirement` and `mindmap` config colours and style values lose `"`, `<`, `>`, `&` at the layout and render entry points. A new config string that is written into an attribute must either be added to `LayoutConfig::attr_safe` or escaped where it is written; the injection test finds it if it is a `ConfigFile` field.
- **`sequence2.mmd`** (`U->>+S`) is refused by the strict pipeline but drawn by the CLI; unrelated to security, found by the same test.

## CSS: what is left

*Found 2026-12-01, while adding class names and `themeCSS` (see `docs/css.md`).*

- **Source styles do not outrank CSS everywhere.** `classDef`, `style` and `linkStyle` are marked `!important` on flowchart-family nodes, edges and clusters. They are not on ER entities, composite states, sequence messages, or the diagram types with a renderer of their own (requirement, C4, architecture, the charts). There a `themeCSS` rule can override a style written in the diagram.
- **Class names left out.** Numbered names (`section-0`, `task1`, `commit0`), marker types and a few groups we do not draw. `docs/css.md` lists each under "Left out, and why".
- **No warning when a directive's `themeCSS` is dropped.** It is dropped silently; a `RenderWarning` would tell the author why their CSS did nothing.
- **Edge labels of C4 and requirement relations** are inside the edge's wrapper, not `edge_label` elements of their own.

## Python: free-threaded 3.14t wheels

*Found 2026-11-30.*

- The `cp39-abi3` wheels install on every normal CPython ≥ 3.9 (3.14 checked). Free-threaded builds (3.14t) cannot use abi3, so pip falls back to the sdist and compiles from source, which needs Rust.
- **Fix:** add per-version free-threaded wheels (`cp314t`) to `release-python.yml` (PyO3 supports them; build without `abi3` for those targets), then release 0.1.1.
- First confirm with the owner's failing environment: `python -c "import sys, sysconfig; print(sys.version, sysconfig.get_config_var('Py_GIL_DISABLED'))"`.

## Small bugs and stale docs

- **Markdown → folder with one diagram fails.** `mmdr -i notes.md -o dir/ -e svg` errors (`Is a directory`) when the file has exactly one diagram; two or more work. The cause is the single-diagram branch in `crates/mmdr/src/cli.rs`, which ignores `is_directory_output_path`.
- **XY chart title wraps too early.** A short title on a wide chart wraps onto 2–3 lines.
- **Our parser accepts XY axis syntax that mermaid.js rejects.** `benches/fixtures/xychart_medium.mmd` uses `x-axis Q1, Q2, Q3, Q4` without brackets; mermaid-cli 11.12 rejects it. Decide whether to keep accepting it.
- **`docs/benchmarks.md` is stale.** It still shows the original project's February numbers; the README chart has our 2026-11-30 three-way numbers.

## Elsewhere

- **The 11 layout defects** from the Khmer audit: [docs/superpowers/m25-backlog.md](superpowers/m25-backlog.md).
- **M3a, element identity for Codimate:** parked on branch `m3a-ids`, with Tasks 1–2 done. The rename to `maccha` still has to be applied there when it resumes.
- **First crates.io release** of the `maccha` crate. The name was free on 2026-11-30.
