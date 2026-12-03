# Architecture

## Scope
- Supports **12+ diagram types**: flowchart, sequence, class, state, ER, pie, gantt, journey, timeline, mindmap, gitGraph, xychart, quadrant.
- Support Mermaid init directives: `%%{init}%%` + per-diagram config.
- Deterministic output for stable diffs.

## Core pipeline decisions
- Parser: use a Rust parser generator (candidate: `pest` or `nom`).
- IR: typed nodes/edges/subgraphs, with explicit label + style objects.
- Layout: layered DAG layout (ranking + crossing minimization) with a dedicated routing phase.
- Routing: obstacle-aware orthogonal routing with a grid A* router + heuristic fallback, using
  a shared occupancy grid to reduce edge-edge overlap.
- Rendering: generate SVG directly; rasterize PNG/PDF via `resvg`/`tiny-skia`.

## Where the code lives

A diagram goes through four stages, each a folder in `src/`: `parser/` reads
the Mermaid source into the parsed diagram (`ir.rs`), `layout/` places
everything, and `render/` writes the SVG. `text/` measures and wraps text for
the layout and the renderer.

| Path | What it holds |
|---|---|
| `src/lib.rs` | The public API: `render`, `render_with_options`, `render_with_warnings`, `render_strict`, `measure` and `RenderOptions`. Its tests are in `src/tests.rs`. |
| `src/error.rs`, `src/warnings.rs` | The public error type, and the non-fatal warnings a render can report. |
| `src/png.rs`, `src/scene.rs` | The optional outputs: `render_png` (`png` feature) and the renderer-neutral scene (`scene` feature). |
| `src/parser/` | Mermaid source to the parsed diagram, one file per diagram type. |
| `src/ir.rs` | The parsed diagram that the parser produces and the layout reads. |
| `src/layout/` | Positions and sizes, one file or folder per diagram type; `dump.rs` writes `--dumpLayout`. |
| `src/render/` | SVG output, one file per diagram type, plus the CSS and PNG rasterizing. |
| `src/text/` | Text measuring, fonts and wrapping. |
| `src/config/` | Render settings: defaults, config files and `%%{init}%%` directives. |
| `src/theme.rs` | Colors and fonts: the theme presets. |
| `src/edge_geometry.rs`, `src/element_ids.rs` | What the layout and the renderer share: arrowhead geometry, and the stable element IDs. |
| `src/validator.rs` | The check of Mermaid source that `render_strict` runs first, to report typed parse errors. |
| `src/pipeline.rs`, `src/internal.rs` | Entry points outside the supported API, used by the `mmdr` CLI and the tests (`maccha::__internal`). |
| `crates/mmdr/` | The `mmdr` command-line tool. |
| `crates/maccha-py/`, `python/` | The Python package: the Rust bindings and the Python side. |

## CLI decisions
- `mmdc`-compatible flags where possible: `-i`, `-o`, `-t`, `-c`, `-w`, `-H`.
- Config merge order: CLI flags > init directives > config file defaults.
- Zero network access by default.

## Theming decisions
- Map Mermaid theme variables into a Rust `Theme` struct.
- Emit CSS variables into the SVG for easy overrides.

## Extensibility decisions
- Add a diagram-type registry for future expansions.
- Keep parsing + layout isolated per diagram type.

## Flowchart routing architecture
- Detailed design and validation notes: [`docs/flowchart-routing-architecture.md`](flowchart-routing-architecture.md).
- **Port assignment**: per-node side ordering based on target alignment; offsets can snap to
  the routing grid to stabilize edge paths.
- **Port stubs**: edges exit nodes with a short orthogonal stub to normalize entry angles
  and reduce immediate overlaps near ports.
- **Rank ordering**: median-based ordering per layer with damped barycentric placement to
  reduce crossings and keep node structure stable.
- **Obstacles**: nodes + visible subgraphs expanded by padding; edges avoid these regions.
- **Global routing**: a grid A* router searches orthogonal paths with turn penalties and
  occupancy cost; if no grid path is found (or the grid is too large), heuristic
  candidates are used.
- **Occupancy**: routed edges mark a shared grid to discourage later overlaps while keeping
  routing deterministic.
- **Presentation**: arrowheads render in an overlay layer so they are not obscured by nodes.

## Gantt layout architecture
- **Timeline model**: tasks normalize to start/duration pairs from date + duration tokens.
- **Grid**: day-level ticks + section bands provide consistent visual rhythm.
- **Status styling**: done/active/crit/milestone map to distinct fill colors.

## Diagrams
- `docs/diagrams/architecture.mmd`
- `docs/diagrams/pipeline.mmd`
