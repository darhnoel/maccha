# TODO

Open work found along the way that is not in a milestone plan yet. Newest first.

## CSS styling parity with mermaid.js

*Found 2026-11-30.*

**Verified today** with `mmdr -e svg` on a flowchart that uses `classDef`, `:::class` and `style`:

- The diagram's own `classDef`, `class`, `:::class`, `style` and `linkStyle` are applied. They are written as inline attributes (`fill="#f96"`, `stroke-width="4"`), not as CSS classes.
- The SVG has no `<style>` block. The only exception is the error page (`src/render/error.rs`).
- Elements carry almost no CSS classes. Only `edgePath` appears; there is no `node`, `cluster`, `edgeLabel` or classDef name.
- `themeCSS` (mermaid.js's config option for injecting custom CSS) is not supported. Nothing in `src/` reads it.

**What mermaid.js does:** it writes the theme as a `<style>` block, puts classes on every element (`.node`, `.edgePath`, `.cluster`, `.label`, and user classDef names), and injects `themeCSS`. Page CSS such as `.node rect { fill: #222 }` and `themeCSS` therefore both restyle a diagram. Neither works on ours.

**Plan:**

1. **Class names on every element.** Add `node`, `edgePath`, `edgeLabel`, `cluster`, `label`, plus the user's classDef names. This goes into **M3a**, whose wrappers already touch every renderer (branch `m3a-ids`). Classes on the M3a wrapper `<g>` are enough for page CSS and for Codimate.
2. **`themeCSS` support.** Emit the config's `themeCSS` into a `<style>` block in the SVG. Browsers apply it, and the PNG path mostly does too, since usvg supports common CSS selectors and properties.
3. **Document the limit.** CSS that changes text size, font or padding does not re-layout: we measure text before CSS exists, whereas mermaid.js measures in a browser with the CSS applied. Colors, strokes, opacity and dashes are safe. Fonts and sizes go through `themeVariables` (`fontFamily`, `fontSize`), which do re-layout.

**Gate:** this changes the bytes of every SVG, so it is a deliberate, reviewed snapshot change, never a bulk re-record. PNGs must stay pixel-identical when no CSS is given.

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
