# TODO

Open work found along the way that is not in a milestone plan yet. Newest first.

## Security: values from the diagram are written into attributes unescaped

*Found 2026-12-01 by the final review of the CSS work. It is older than that work and is in the published 0.1.0.*

A colour from the diagram source goes into the SVG as written. A quote in it ends the attribute, and what follows becomes a new attribute:

```
flowchart LR
A-->B
style A fill:red" onmouseover="alert(1)
```

gives `<rect … fill="red" onmouseover="alert(1)" …>`. The same happens with `linkStyle`, `classDef`, and with `themeVariables` in an `%%{init}%%` directive (`"primaryColor": "red\" onload=\"x"`).

- **Who is affected:** anyone who renders a diagram written by someone else and puts the SVG inline in an HTML page. The handler then runs in that page. An SVG shown through `<img>` does not run scripts. PNG output fails to parse instead.
- **Fix:** escape or refuse `"`, `<`, `>` and `&` in every value that comes from the source or a directive, at the point it is read (the style parsers in `src/parser/graph_syntax.rs` and `src/parser/flowchart.rs`, and `themeVariables` in `src/config/`). Font family lists contain quotes legitimately and need their own handling. Add a test that renders hostile values for every such field and parses the result.
- **Do this before the next release.**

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
