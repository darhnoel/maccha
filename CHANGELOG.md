# Changelog

## 0.1.4 — 2026-12-07

### Fixes
- Escape codes in diagram text are drawn as the characters they name, in every diagram type: Mermaid's `#quot;`, `#35;` and `#9829;`, and HTML's `&quot;`, `&amp;`, `&#35;` and `&#x2665;`. They used to be drawn as written, and an HTML code such as `&quot;` came out as `&amp;quot;` in the SVG. A code still keeps its character from being read as syntax: `A[#91;x#93;]` is a box labelled `[x]`, and `#59;` does not end a statement. The names are those of HTML 4 plus `apos`; an unknown name is drawn as written. `style`, `classDef` and `linkStyle` lines keep their codes, so a colour such as `fill:#123;` stays a colour. One difference from mermaid.js: `#lt;br#gt;` starts a new line, where mermaid.js draws `<br>`.
- Flowchart: an edge label in double quotes, `-->|"text"|`, is drawn without the quotes, as in mermaid.js. The quotes used to be drawn.

## 0.1.3 — 2026-12-03

### Fixes
- C4: `c4BoundaryInRow: 0`, from a config file or a `%%{init}%%` directive, crashed the renderer on a diagram with two or more boundaries. A row now holds at least one boundary and one shape.
- A `%%{init}%%` directive gets at most 100 flowchart `orderPasses`. Layout time grows with the count, so one line in a diagram (`"orderPasses": 1000000000`) could keep the renderer busy for close to an hour.
- `%%{init}%%` directives read every setting a config file reads in their sections, with the same meaning. The pie colors and other pie theme variables (`themeVariables.pie1` to `pie12`, `pieTitleTextSize`, ...) and every mindmap setting (`padding`, `maxNodeWidth`, ...) used to be ignored in a directive; a directive could set only the mindmap's `layoutAlgorithm`. Flowchart layout tuning (`autoSpacing`, `routing`, `objective`) is still read only from a config file, since a directive comes from the diagram source.
- A directive setting whose value has the wrong type is skipped and the rest of its section still applies. One bad `pie` setting used to drop the whole `pie` section.
- Config file: C4 numbers may be written as text (`"c4ShapeInRow": "3"`), as directives already allowed, and the flowchart `engine` name is read in any letter case (`"Dagre"`). Either used to reject the whole file.
- Sequence and ZenUML: a note wraps as wide as a message (32 characters) instead of at 14, so a sentence takes one or two lines instead of five or six.
- Gitgraph: a rotated commit label starts below its commit dot and keeps clear of the branch links and branch names. It used to start on the dot and on a link leaving the commit. The canvas also now measures rotated labels as SVG draws them (rotated, then moved), so it fits them.
- Gantt: a task label too long for its bar is drawn just right of the bar, or just left of it near the end of the chart, as in mermaid.js. It used to go in a column at the far left, away from its bar, and that column is gone.
- Sankey: nodes are laid out the way mermaid.js lays them out (d3-sankey): a gap between the nodes of a column, nodes moved toward the nodes they link to, links ordered so they do not cross needlessly, everything inside the canvas. Each label sits beside its own node. Nodes used to be packed edge to edge, links ran past the canvas, and labels bunched at the top of a column.
- C4: a named argument such as `UpdateElementStyle(api, $bgColor="red")` or `UpdateLayoutConfig($c4ShapeInRow="2")` is read without its quotes, as positional arguments already were. The color used to keep its quote marks (`"red"`), and a quoted count was ignored.
- C4: a relation label sits just beside its arrow (above a level arrow or the middle leg of a detour, right of an upright one), and two shapes side by side move apart to make room for it. Labels used to lie on their arrow, over shapes and boundary titles, or far from the arrow.

## 0.1.2 — 2026-12-02

### Speed
- Flowchart layout is about 3x faster and makes about 12x fewer heap allocations (61 benchmark diagrams: 7.2s to 2.3s). Output is unchanged.

### Fixes
- C4: an arrow between two shapes side by side is level, and between two stacked shapes upright; every such arrow is a straight line; arrows both ways between one pair no longer lie on each other; and an arrow that goes around a shape leaves and arrives through the top (or bottom) edges with its head pointing into the shape. Arrows used to slope by a few pixels, all but the first were slightly bent, and a detour ran along the sides of the shapes it joined.
- Sequence and ZenUML: a message of a few words stays on one line and the lifelines move apart to hold it, as in mermaid.js. Messages were wrapped at 14 characters whatever room the diagram had. A long message still wraps (at 32 characters), and a wide label on a message that crosses a lifeline stays over its arrow.
- Quadrant chart: a point label stays on its point's side of the lines between quadrants and clear of the quadrant's name, and the title wraps only when it is wider than the chart.
- C4: a shape title or description of several lines starts under the line above it and grows downward, and the shape grows with it. A long title used to grow upward over the `<<system>>` line and the person icon.
- C4: the third argument of `Person(...)` and `System(...)` is the description, as in mermaid.js. It was read as a type and drawn in italics as `[text]`.
- State diagrams: the end circle sits after the state it comes from, and the start circle before the state it leads to. A long transition label used to push the last state down and leave the end circle beside it, touching its corner.
- An XY chart title wraps only when it is wider than the chart. It used to wrap after about 22 characters, the limit for node labels.
- `mmdr -i notes.md -o dir/` works when the Markdown file holds a single diagram: it writes `dir/diagram-1.svg`, as it does for several. It used to fail with "Is a directory".
- Treemap items indented by four spaces (or any step other than two) are nested by their real indentation. Siblings used to be drawn inside the first sibling.
- Lao labels are drawn with a Lao font (Noto Sans Lao, Lao Sangam MN, Lao MN, …). They used to fall back to any font that covered the characters, such as Arial Unicode MS, which cannot place Lao vowel marks, so marks like ີ floated beside their letter.

## maccha 0.1.1 (2026-12-01)

Python package on PyPI. The Rust crates are not on crates.io yet.

### Security: values from a diagram could inject SVG attributes
- A colour in the diagram source (`style`, `classDef`, `linkStyle`) or in an `%%{init}%%` directive's `themeVariables` was written into the SVG as it was. A value such as `red" onmouseover="…` ended the attribute and added one of its own, which runs script when the SVG is put inline in a web page. 0.1.0 is affected.
- Fixed: `"`, `<`, `>`, `&` and control characters are removed from style values, theme colours, font names and the `requirement` and `mindmap` config colours before they are written. Normal values are unchanged, and so is every existing output.
- If you render diagrams written by other people and inline the SVG, upgrade.

### CSS styling and addressable elements
- Every drawn element is wrapped in a `<g>` with a stable ID taken from the diagram source: `data-mmdr-id="A"` for node `A`, `A->B` for an edge, plus `data-mmdr-kind`, and `data-mmdr-source`/`data-mmdr-target` on edges. All 23 diagram types.
- Elements carry the class names mermaid.js 11.16 writes (`node default`, `cluster`, `edgeLabel`, `flowchart-link`, `messageText`, `pieCircle`, …) and flowchart nodes their `classDef` names. `docs/css.md` lists every class.
- `themeCSS` is supported from the config file, Python `config=`, `Theme::theme_css` and `%%{init}%%` directives. It is written as a `<style>` block scoped to the diagram and applies to PNG output too. CSS from a directive is dropped when it could load a resource.
- `classDef`, `style` and `linkStyle` outrank CSS, as in mermaid.js, on flowchart-family nodes, edges and clusters (`docs/css.md` lists where they do not yet).
- Mermaid 11 edge IDs are parsed: `A e1@--> B`.
- SVG output changes for every diagram (the new groups, `class` and `style` attributes). Nothing drawn changes: PNG output is byte-identical when no CSS is given.

## maccha 0.1.0 (2026-11-30)

The first Python package on PyPI.

### Renamed to maccha
- Renamed to maccha (from mermaidrs) before the first release; the CLI stays `mmdr`. The Rust crate is `maccha`, the Python package and import are `maccha`, the cfg flag is `maccha_api_check` and the test environment variables are `MACCHA_*`. Rendered output is unchanged.

### PNG from the library
- New with the `png` feature: `render_png(input, RenderOptions, PngOptions) -> Result<Vec<u8>, Error>`, `PngOptions { scale, background }` (`#[non_exhaustive]`, with `Default`, `with_scale`, `with_background`) and `PngError`, returned as `Error::Png`. With `PngOptions::default()` the bytes equal the file `mmdr -e png` writes for the same theme and layout; the effective theme after a `%%{init}%%` directive supplies the font family and background. `scale` multiplies the whole-pixel size (`2.0` is exactly twice `1.0`); `background` replaces the theme background (`#rgb`, `#rrggbb` or `#rrggbbaa`). The library refuses an image of more than 2^27 pixels (512 MiB of RGBA, for example 11585 x 11585) with `Error::Png` naming the size and the limit, before allocating anything; there is no limit on a single side. `mmdr -e png` has no such limit and behaves as before.

### Breaking: the public API is narrowed
Every root module is now private, and the crate root exports only what a renderer needs. Everything else moved behind `#[doc(hidden)] maccha::__internal`, which keeps the old module paths and the old root names. It exists for the `mmdr` CLI, tests and benches, and is not covered by semver. `scripts/public_api.txt` pins the supported surface and CI checks it.

- Public: `render`, `render_with_options`, `render_with_warnings`, `render_strict`, `measure`, `render_scene` (feature `scene`), `RenderOptions`, `RenderOutput`, `RenderWarning`, `MissingGlyphsError`, `ParseError`, `Error`, `SceneError` (feature `scene`), `SvgDimensions`, `Theme`, `LayoutConfig` and the config types its fields use (`FlowchartLayoutEngine`, `C4Config`, `GitGraphConfig`, `MindmapConfig`, `PieConfig`, `PieRenderMode`, `RequirementConfig`, `TimelineConfig`, `TreemapConfig`, `TreemapRenderMode`, `FlowchartLayoutConfig`, `FlowchartObjectiveConfig`, `FlowchartAutoSpacingConfig`, `FlowchartAutoSpacingBucket`, `FlowchartRoutingConfig`), the scene types (`Scene`, `SceneCommand`, `PathCommand`, `FillRule`, `Color`, `BlendMode`, `GradientStop`, `Paint`), `text::{FontSet, FontSetBuilder, with_font_set}` and `usvg`.
- Functions return `maccha::Error` (`Parse`, `MissingGlyphs`, and `Scene` with the `scene` feature) instead of `anyhow::Error`. `render_strict` still returns `ParseError`.
- No longer public, now `maccha::__internal::<name>`: `parse_mermaid`, `parse_mermaid_strict`, `compute_layout`, `compute_layout_with_metrics`, `render_svg`, `measure_svg_dimensions`, `write_output_svg`, `write_output_png`, `write_layered_layout_dump`, `merge_init_config`, `measure_with_dimensions`, `render_with_timing`, `render_with_detailed_timing`, `RenderResult`, `RenderDetailedResult`, `Config`, `RenderConfig`, `Graph`, `Layout`, `ParseOutput`, `NodeLayout`, `EdgeLayout`, `SubgraphLayout`, `LayoutStageMetrics`, the `Layered*Snapshot` and `LayeredLayoutMetrics` types, and the `ir` types (`DiagramKind`, `Direction`, `Edge`, `Node`, `NodeShape`, `Subgraph`, ...).
- No longer public, now `maccha::__internal::<module>::...`: the modules `config`, `error`, `ir`, `layout`, `layout_dump`, `parser`, `render`, `scene`, `theme` and `validator`, and the items of `text` other than `FontSet`, `FontSetBuilder` and `with_font_set` (`measure_line`, `wrap`, `resolve_fonts_for`, `TextRun`).

### Japanese, Khmer and other non-Latin text
- Khmer, Thai, Japanese, Chinese and Korean labels are now measured with a font that covers them. PNG and scene output always draw with those measured fonts; SVG names them, so browsers use them when installed. Each part of a label takes the first font with all its glyphs: the theme list, then a per-script list, then any installed font. Placeholder fonts such as macOS's `.LastResort` are never chosen.
- PNG fix: no more boxes for non-Latin text, and no overlapping glyphs. Text is measured with a real shaper (`harfrust`) at its own weight, and each run is positioned by its measured width and drawn with the font that was measured.
- Long labels wrap at Unicode line break opportunities (`icu_segmenter`, dictionary mode): Khmer and Thai words, Japanese kinsoku, Chinese and Korean text. A Khmer consonant never separates from its coeng subscript. U+200B forces a break opportunity and is never drawn.
- Text that no font covers is drawn at 1 em per character and reported: `warning: missing glyphs for Khmer text "..."` on stderr, and `RenderWarning` / `render_with_warnings` in the library. `--strictFonts` (`RenderOptions::with_strict_fonts`) fails instead of rendering.
- New CLI flags: `--fontDir DIR` (repeatable) adds fonts, `--noSystemFonts` ignores installed fonts, `--strictFonts` fails on missing glyphs.
- New library API: `text::{FontSet, FontSetBuilder, with_font_set}` (and `measure_line`, `wrap`, `resolve_fonts_for`, `TextRun` under the hidden `maccha::__internal::text`), `RenderOptions::{with_fonts, with_strict_fonts}`, `render_with_warnings`, `RenderOutput`, `RenderWarning`, `MissingGlyphsError`, and `FontSet::usvg_options` for callers who rasterize the SVG themselves.
- Noto Sans Khmer Regular and Bold are bundled (cargo feature `bundled-fonts`, on by default; SIL OFL), so Khmer renders with no Khmer font installed. They are never used for ASCII or for generic font families.
- Markdown input with several diagrams is now all-or-nothing: if any diagram fails to render, no output file is written.
- Output for ASCII text is byte-identical to before.
- `usvg` and `resvg` are now 0.50 (were 0.47).
- Docs: `docs/text-pipeline.md`; `scripts/contact_sheet.py` renders the Khmer fixtures into an HTML page for review.

### Forked from mermaid-rs-renderer

- Forked from mermaid-rs-renderer v0.3.1 (https://github.com/1jehuang/mermaid-rs-renderer) and renamed to `maccha`. Entries below this one are the upstream project's history.
- The CLI moved to the `mmdr` crate; `maccha::run` and the `cli` feature are gone.

## v0.3.0 (2026-07-02)

### Render Size Metadata API
- Added `measure_svg_dimensions` / `render_svg_with_dimensions` and a `--size` CLI flag so embedders can get exact output dimensions before rasterizing.
- CLI defaults to the diagram's natural dimensions (#83).

### Subgraph Containment Overhaul
- Sibling subgraph membership now matches mermaid-js (`flowDb.makeUniq`): a node belongs to the first subgraph that claims it, so referencing it in a later subgraph no longer forces boxes to overlap.
- New routing pass detours edges around subgraph boxes that contain neither endpoint.
- New placement pass evicts non-member nodes that visually land inside subgraph boxes.
- Hard gate is now 215 GREEN / 0 RED across the corpus (was 9 RED fixtures with 25 intruding edges).

### Layout and Routing Fixes
- Port-driven grid placement and port-aware routing for architecture-beta (#112, #59).
- Capped crossing-avoidance detours in flowchart route selection (#79).
- Hardened routing against empty candidate lists (#37).
- Fixed flowchart edge zig-zag and orbit artifacts; kept back-edge outer lanes through port refinement.
- Routed C4 connectors around intervening shapes.
- Separated state pseudostate markers from overlapping states.
- Fixed 'unexpected token end' for sequence frames and block-beta named groups (#102).
- Fixed gantt task ids ending in a duration letter being misparsed.

### Themes and Styling
- Added dark/forest/neutral theme presets and `--theme` CLI flag (#73).
- Fixed pie slice colors, legend overlap (#69), and CJK title clipping (#112).
- Added `mindmap.edgeColor` config (#49).

### Quality Gates and Detection
- Hard gate gained semantic containment predicates (foreign-node containment, member escape), label-overflow, and canvas-overflow detectors.
- Layout dumps now expose edge label anchors/extents for external metric tooling.
- Added determinism, invariant, semantic, and output-shape suites plus baseline ratcheting.

### Packaging
- Release builds use fat LTO (#13); arm64 release artifacts (#71); Nix flake (#99).

## v0.2.2 (2026-04-23)

### Visual and Layout Fixes
- Fixed sequence diagram `alt` frame geometry and prevented wide section labels from panicking layout.
- Fixed compact flowchart label decorations.
- Made dotted edges visually distinct from solid edges.
- Fixed class diagram stereotypes being rendered as members.
- Fixed class diagram arrowheads being hidden under node boxes.
- Fixed state diagram description lines so titles are preserved and descriptions accumulate.
- Fixed empty-subgraph layout panic by keeping graph-level and local subgraph indexes mapped correctly.

### Rendering and Theme Fixes
- Fixed invalid non-ASCII hex color values causing panics.
- Preserved quoted font-family normalization for SVG text output.

### Gantt
- Added compact Gantt display mode via YAML frontmatter (`displayMode: compact`).

### Dependencies and Release
- Updated `anyhow`, `clap`, `criterion`, `regex`, and release action dependencies.
- Added release workflow automation for Homebrew and AUR package updates.

## v0.2.0 (2026-02-07)

### Layout Engine Overhaul
- Rewrote flowchart layout with improved routing, subgraph compaction, and tighter node spacing
- Auto-place edge labels with collision-aware search grid
- Added edge label relaxation for Flowchart, State, ER, and Requirement diagrams
- Node overlap resolver now runs for all diagram types when overlaps are detected
- Finer-grained label placement search for closer label-to-edge proximity

### Visual Quality Improvements
- Redesigned ER diagram tables with cleaner styling
- Redesigned pie charts with improved label readability
- Redesigned journey diagram layout
- Improved state diagram composite labels and marker sizing
- Improved gantt chart rendering: section bands, color coding, in-bar labels
- Improved mindmap, class, and flowchart rendering polish
- Compact subgraph sizing across diagram types

### Parser Fixes
- Parse `-- "text" -->` quoted edge label syntax (fixes #27)

### Performance
- Added font cache for text metrics — avoids redundant font lookups
- Added `--fastText` option for approximate text width metrics

### Benchmarking & Quality
- Layout quality scoring vs mermaid-cli
- 16 new stress fixtures for benchmarks
- Expanded comparison examples across all diagram types
- Sankey link path detection in quality checks

## v0.1.3 (2026-02-02)

Initial public release with 13 diagram types and 100-1400x performance vs mermaid-cli.
