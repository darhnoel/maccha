# Design: own the engine, fix Japanese and Khmer text, add an addressable scene and a Python package

**Date:** 2026-11-28
**Status:** Draft, awaiting approval
**Name:** `mermaidrs`. This is the Rust crate (crates.io), the Python package
(PyPI, `import mermaidrs`) and the Rust/Python module name. The CLI command
stays `mmdr`. All were free on crates.io, PyPI and npm, with no same-named
GitHub repository, as of 2026-11-28.

## 1. Intent

This repository is a fork of `1jehuang/mermaid-rs-renderer`. Starting now it is
its own engine: upstream changes will not be merged in, and its structure can
change freely.

Three things are wanted, in priority order:

1. **Japanese and Khmer labels render correctly.** This covers SVG, PNG and the
   vector scene, and the right box sizes, line breaks and glyphs on any machine
   that has suitable fonts. The owner reads Khmer, and Khmer is the language this
   is most for.
2. **Diagrams are addressable, not flat.** A caller gets every node, edge,
   label and cluster as a named element carrying its Mermaid ID and its own
   vector geometry. The motivating consumer is Codimate (`darhnoel/codimate`),
   which today imports a Mermaid SVG as roughly a hundred unnamed paths (ADR
   0014). Authors want to write "reveal node B, then draw the edge B→C" in an
   explainer video. **Codimate consumes the Rust crate directly**, inside its
   Rust Core, which also ships to JavaScript as WebAssembly (Codimate ADR 0032).
   Codimate shapes all text itself with its own fonts and refused usvg's text
   handling (ADR 0014), so labels must reach it as text, not only as glyph
   outlines. *(Owner's decision.)*
3. **A Python package** that exposes both the plain outputs (SVG string, PNG
   bytes) and the addressable scene, for Python users generally. It is not on
   Codimate's critical path.

The owner said "make the best version, no mistake". Read that as: correctness
and verification over speed of delivery, and no shortcuts that leave known
defects behind.

## 2. Goals, non-goals, anti-goals

### Goals

- G1. Correct line breaking for Japanese (UAX #14 line-break rules, including
  kinsoku: no `？`, `。`, `、`, `」` and similar at the start of a line) and for
  Khmer (breaks only at word boundaries, since Khmer is written without spaces
  between words).
- G2. A line break is never placed inside a grapheme cluster, in any script.
- G3. Label sizes come from real shaping (rustybuzz) with the same font that
  draws the text, so box sizes match the drawn glyphs.
- G4. Font fallback picks a font that can actually draw the script. It never
  picks a placeholder font such as macOS `.LastResort`.
- G5. A missing glyph is reported, never drawn silently as an empty box.
- G6. All 23 diagram types emit identified elements in both SVG and the scene.
- G7. A Python package (`pip install`) with wheels for macOS (arm64, x86_64),
  Linux (manylinux x86_64, aarch64) and Windows (x64), typed, with no runtime
  dependencies.
- G8. ASCII-only diagrams render exactly as they do today (byte-identical SVG)
  through every step of this work, so existing quality is not lost. ASCII
  output already depends on the installed fonts, so "identical" is measured in
  one reference environment: the Ubuntu CI runner with its stock fonts. The
  snapshot gate runs there. *(Claude's call.)*
- G9. The core crate builds and runs on `wasm32-unknown-unknown`, with no
  system fonts and no filesystem, using fonts supplied by the caller as bytes.
  *(Follows from the owner's Codimate decision.)*
- G10. Labels are available as positioned text runs (string, resolved font
  family, size, weight, baseline origin, fill), so a consumer can shape and
  draw them with its own text engine.
- G11. The same input, options and fonts produce the same scene bytes on every
  platform, native and WebAssembly. Codimate's ADR 0032 requires this of
  everything in its Core. Transcendental math (`sin`, `cos`, `atan2`, `hypot`,
  …) in layout and render therefore goes through the `libm` crate, not the
  platform's math library. *(Claude's call, following Codimate's rule.)*

### Non-goals

- Right-to-left scripts (Arabic, Hebrew) and vertical Japanese text. The text
  pipeline should not block adding them later.
- Codimate integration itself (`scene.mermaid(...)` in Codimate). That work
  happens in the Codimate repo, after this ships. This design only makes sure
  the API is what Codimate needs.
- Changing layout algorithms beyond what correct text sizes cause.
- Keeping any compatibility with upstream's crate name or merge history.

### Anti-goals (failure even if it "works")

- A big-bang rewrite. Every step must leave the repo green and shippable.
- Restructuring that changes ASCII output by accident. Moves are proven
  output-neutral by snapshot comparison.
- Element IDs that change when an unrelated part of the diagram is edited.
  Codimate scripts will reference them by name.
- Khmer that looks right only on the owner's Mac.
- A Python API that leaks Rust shapes (for example, enum wrappers that are
  awkward in Python) or needs a Rust toolchain to install.

## 3. Current state (verified 2026-11-28 on macOS with Hiragino and Noto Sans Khmer installed)

| Problem | Evidence | Root cause |
|---|---|---|
| Khmer PNG is all empty boxes | `mmdr -e png` of a Khmer flowchart | usvg's default fallback (`usvg-0.47.0/src/text/mod.rs:147`) returns the **first** font in the database that claims the character. On macOS that is `.LastResort`, which claims every character and draws boxes. With `fontFamily: "Noto Sans Khmer"` set explicitly, the same diagram renders correctly. |
| Khmer wraps mid-cluster | `ប្រព័ន្ធ` → `ប្រព` / `័ន្ធ` | `wrap_line` (`src/layout/text.rs:386`) splits on whitespace, then any over-long word is chopped per `char`. |
| Khmer wraps mid-word | `ម្តងទៀត` → `ម្តងទៀ` / `ត` | Same: there is no word segmentation for a script without spaces. |
| Khmer boxes too wide | Labels hit the 248px max width early | `FontFace::measure_width` (`src/text_metrics.rs:179`) adds each code point's advance. Without shaping, subscript consonants (coeng sequences) and vowel signs are counted at full width. |
| Japanese breaks before `？` | `ですか？` → `です` / `か？` | Character chopping, no UAX #14. |
| Japanese measured from a font that lacks it | Theme family list has no CJK font, and CJK is assumed 1em (`src/unicode_width.rs`) | Measurement uses only the first resolved family. CJK gets a constant width. |
| On Linux without CJK fonts, Japanese probably becomes boxes | Not reproduced (the owner hit an unspecified Japanese failure) | No fallback strategy and no missing-glyph reporting. |
| Nodes have no identity in the SVG | Only edges carry `id="edge-N"` / `data-edge-id`. Nodes, clusters and labels have none | The emitter never tagged them. |
| The scene is a flat command list | `Scene { width, height, commands }` (`src/scene.rs`) | Built by flattening the SVG through usvg, which keeps every `<g>` and its `id` (`usvg converter.rs:845`, `is_g_or_use`), but `scene.rs` discards them. |

Other facts that shape the design:

- The pipeline is `parse_mermaid_strict` → `compute_layout` → `render_svg`
  (`src/lib.rs:232`). PNG and scene both go SVG → usvg.
- `NodeLayout.id` already holds the Mermaid node ID, and `EdgeLayout` has
  `from`/`to`.
- rustybuzz 0.20.1 and ttf-parser 0.25 are already in `Cargo.lock` (via usvg).
- The parser does **not** support Mermaid 11 explicit edge IDs (`A e1@--> B`).
- There are about 14 other places in `src/layout/*.rs` and `src/render.rs` that
  use `chars().count()`, `chars().take` or truncation for display width.
- Upstream declined to host Python bindings (upstream issue #16).
- The largest files are `parser.rs` (7.7k lines), `render.rs` (7.2k),
  `layout/label_placement.rs` (4.5k) and `config.rs` (4.1k).
- CI runs fmt, clippy `-D warnings`, a feature-matrix `cargo check`, tests on
  Ubuntu/macOS/Windows, `scripts/check_repo.py`, `scripts/hard_gate.py` against
  `tests/hard_gate_baseline.json`, and a Nix flake check.

## 4. Constraints

- MIT license: keep upstream's copyright notice in `LICENSE`.
- The names `mermaid-rs` and `mermaid-rs-renderer` belong to others on
  crates.io and PyPI. Both the crate and the Python package need a new name.
- Bundled fonts must be under the SIL Open Font License (Noto qualifies) and
  ship with their license text.
- The Python wheel should stay small. A full CJK font is about 16 MB per
  weight, so it is not bundled.
- usvg 0.47 lets us replace font selection (`usvg::FontResolver {
  select_font, select_fallback }`), so the fix does not need a usvg fork.

## 5. Approaches considered

### 5.1 How elements get identity in the scene

- **A. Tag the SVG, carry tags through usvg (chosen).** The SVG emitter wraps
  each element in `<g id="…" data-mmdr-kind="…">`. usvg keeps every `<g>` with
  its `id`, so `scene.rs` records which commands each group produced. One code
  path draws everything, so SVG, PNG and scene can never disagree, and browser
  users get addressable SVG for free (CSS and JS can target nodes). Cost: each
  of the 23 renderers needs tagging.
- **B. A new layout→scene backend that skips SVG.** Cleaner in theory and
  faster, but it duplicates all 23 renderers' drawing logic. The two outputs
  would drift, which is exactly the class of bug this work is fixing.
- **C. Return layout JSON only (boxes and points, no geometry).** Cheap, but the
  consumer must redraw shapes, arrowheads and text itself. It throws away the
  renderer's fidelity work and fails the "named parts with their own geometry"
  goal.

### 5.2 How Python reaches the engine

- **A. PyO3 extension built with maturin, abi3 wheels (chosen).** Native speed,
  no subprocess, one wheel per platform covering Python 3.9+.
- **B. Bundle the CLI and call it as a subprocess.** Simple, but there is no
  structured scene API without a JSON protocol, each call pays process startup,
  and errors are poorer.
- **C. WebAssembly via wasmtime.** Portable, but it adds a large runtime and has
  no system font access, which breaks the font fallback that G4 needs.

### 5.3 Line breaking and segmentation

- **A. ICU4X `icu_segmenter` 2.x (chosen).** UAX #14 line breaking (handles
  Japanese kinsoku), grapheme segmentation, and built-in word segmentation for
  Khmer, Thai, Lao and Myanmar (dictionary or LSTM models). One maintained
  dependency covers G1 and G2. Cost: a few MB of compiled data. The builder
  picks dictionary or LSTM mode by measured quality and size (section 8).
- **B. `unicode-linebreak` + `unicode-segmentation`.** Small, but it has no
  Khmer word segmentation. Khmer could only break at spaces or mid-word, which
  fails G1.
- **C. Our own Khmer dictionary.** It would mean maintaining a word list and
  break algorithm that ICU already maintains.

## 6. The design

### 6.1 Repository shape

Turn the repo into a Cargo workspace:

```
Cargo.toml                    # [workspace]
crates/
  mermaidrs/                  # core library: parse, layout, text, render, scene
  mmdr/                       # CLI binary (keeps the `mmdr` command name)
  mermaidrs-py/               # PyO3 bindings (cdylib)
python/
  mermaidrs/                  # Python package: __init__.py, _types, .pyi stubs, py.typed
pyproject.toml                # maturin, pointing at crates/mermaidrs-py
tests/  benches/  docs/  scripts/
```

Inside the core crate, split by responsibility only where the work below
depends on it:

- `render.rs` → `render/mod.rs` (shared SVG writer, `<g>` tagging helper,
  text emission) plus one file per diagram family (`render/flowchart.rs`,
  `render/sequence.rs`, …). Needed because identity tagging (6.3) touches every
  renderer, and a 7.2k-line file makes that error-prone.
- `parser.rs` → `parser/mod.rs` plus per-diagram files. Done in the same
  mechanical pass, because explicit edge IDs (6.3) are added to the flowchart
  parser.
- `text_metrics.rs`, `unicode_width.rs`, and the measuring and wrapping parts of
  `layout/text.rs` → a new `text/` module (6.2).

Layout algorithm files are **not** restructured in M1; that is milestone M2.5 (6.6).

**Rule for every move:** output-neutral, proven by the snapshot gate (6.5): all
fixture SVGs byte-identical before and after.

### 6.2 The text subsystem

One module owns everything about turning a label string into lines, sizes and
fonts. Layout, the SVG emitter, PNG and the scene all go through it, so
measuring and drawing cannot disagree.

```
text/
  fonts.rs     FontSet: the font database, plus the font resolver
  segment.rs   grapheme, word and line-break opportunities (icu_segmenter)
  shape.rs     itemize a string into runs (by script and resolved font), shape with rustybuzz
  measure.rs   width of a run or line, cached
  wrap.rs      greedy line filling over break opportunities
  mod.rs       public surface: measure_label(), wrap(), resolve_fonts_for(text)
```

**FontSet.** It replaces both the global `FontCache` in `text_metrics.rs` and
the `FONTS` static in `scene.rs`. It contains:

- system fonts (on by default, can be turned off for deterministic output),
- bundled fonts (behind the cargo feature `bundled-fonts`: **Noto Sans Khmer
  only**, Regular and Bold, OFL). No Latin font is bundled, so turning the
  feature on can never change how ASCII is measured (G8). Bundled fonts are
  used only in resolution steps 2–3, or when named in `fontFamily`, never
  through the generic `sans-serif` mapping. *(Claude's call.)*
- caller-supplied font files, directories, **and font data as bytes**. Bytes
  are the only route on WebAssembly (G9), and they let Codimate hand over the
  exact fonts it draws with, so measurement matches its drawing.

`RenderOptions` gains `fonts: Option<Arc<FontSet>>`. `None` means a
process-wide default set (system + bundled when the feature is on), built
lazily once. On `wasm32` there are no system fonts and no filesystem: the
default set is bundled fonts only, and today's on-disk font metric cache
(`~/.cache`, `src/text_metrics.rs`) is compiled out.

**Font resolution, per run of text:**

1. The first family in the theme's `fontFamily` list that is installed **and
   has glyphs for every character in the run**.
2. Otherwise, a per-script preference list. For Khmer: Noto Sans Khmer, Khmer
   OS System, Khmer OS, Khmer Sangam MN, Khmer MN, Leelawadee UI, Khmer UI. For
   Japanese: Hiragino Sans, Hiragino Kaku Gothic ProN, Yu Gothic, Noto Sans CJK
   JP, Noto Sans JP, Source Han Sans JP, Meiryo, MS Gothic. Also add Chinese,
   Korean and Thai lists.
3. Otherwise, any font in the set that has the glyphs, **excluding** fonts known
   to be placeholders (`.LastResort`, `LastResort`, and any face whose glyphs
   for the run are all `.notdef`-shaped). Pick deterministically, by family
   name.
4. Otherwise, the run is *unresolved*. It is measured at 1em per grapheme and
   reported (see "Missing glyphs" below).

The same resolver is installed into usvg via `FontResolver.select_font` and
`select_fallback` for PNG and the scene. Resolution happens per run, not per
label, so a mixed label (`ចូល login`) uses Noto Sans Khmer for the Khmer and
the Latin theme font for `login`.

Japanese has no special-case path: it is ordinary runs that resolve through step
1, 2 or 3. That is the point of the design.

**Shaping and measuring.** Each run is shaped with rustybuzz using the resolved
face. Width is the sum of shaped advances. Cache results by (text, face id,
size). **The ASCII fast path is kept exactly as is** (per-byte advance table
from the first resolved family, no kerning), which is what keeps G8
byte-identical. Only text containing non-ASCII goes through shaping.
`--fastText` keeps its current ASCII-only meaning.

**Line breaking (`wrap.rs`).**

1. Get break opportunities from the `icu_segmenter` line segmenter. This yields
   UAX #14 breaks (Japanese: between most ideographs and kana, never before
   closing punctuation or small kana, never after opening brackets) and
   dictionary or LSTM word breaks for Khmer, Thai, Lao and Myanmar.
2. Fill lines greedily over those opportunities, measuring with the shaper.
3. If a single unbreakable segment is wider than the max width, break it at
   grapheme-cluster boundaries (`icu_segmenter` grapheme segmenter). Never
   break between `char`s.
4. Whitespace at a break is dropped, as today. Text with no break
   opportunities behaves as today.
5. A ZERO WIDTH SPACE (U+200B), which Khmer typists already use between
   words, is always a break opportunity and is never drawn. It is the author's
   override wherever ICU's segmentation is wrong. If the owner's review rejects
   ICU's Khmer breaks for some text, that is the fallback: no custom dictionary.
   *(Claude's call.)*

**SVG emission for browsers.** Browsers do their own font fallback, which might
not match what we measured. Each `<text>` element's `font-family` therefore puts
the families the resolver chose for that label first, followed by the theme
list. A browser that has those fonts then draws with the measured font.

**Missing glyphs (G5).** Rendering still succeeds. Each render returns
`warnings: Vec<RenderWarning>`, with `RenderWarning::MissingGlyphs { text,
script, element_id }` among the variants. A `strict_fonts` option turns that
warning into an error. The CLI prints warnings to stderr. Python raises
`MissingGlyphWarning` through the `warnings` module.

**Audit.** Every remaining display-width use of `chars()` (about 14 sites) is
switched to the text module (grapheme counts or measured width).

### 6.3 Addressable elements

**Element kinds:** `node`, `edge`, `edge_label`, `cluster` (subgraph, state
composite, C4 boundary, block group, etc.), `label` (standalone text such as a
title, sequence note or axis label), `marker` (shared defs, kept for
completeness), and `decoration` (anything else the renderer draws: background,
grid, legend, axis lines).

**Per diagram type, what is a node or edge.** Rule: anything a reader would
point at and name. For example:

| Diagram | node | edge | cluster | label |
|---|---|---|---|---|
| flowchart | each vertex | each link | subgraph | title |
| sequence | participant/actor (head + lifeline) | message | `loop`/`alt`/`opt` frame, box | note |
| class / ER / requirement | class / entity / requirement | relation | namespace | — |
| state | state | transition | composite state | note |
| mindmap / treemap | each item | parent link | — | — |
| gantt / timeline / journey / kanban | task / event / step / card | dependency (if any) | section / column | title |
| pie / radar / sankey / xychart / quadrant / packet | slice / series / flow node / point / field | sankey link | — | axis and legend labels |

The builder completes the table for all 23 types and records it in
`docs/elements.md`. That document is a public contract.

**ID rules (stability is the requirement):**

- A node's ID is its Mermaid ID (`B` in `B[Text]`). For diagrams without
  explicit IDs (pie slices, gantt tasks without IDs, mindmap items), it is the
  source label.
- **Duplicates:** the first occurrence has no suffix, the second is `#1`, the
  third `#2`, in source order. Example: `A->B`, `A->B#1`, `A->B#2`.
- An edge's ID is its explicit Mermaid 11 edge ID when given (`A e1@--> B`; add
  parser support, applied in the flowchart parser), otherwise `A->B`.
  Duplicates of the same pair get `A->B#1` and so on in source order. Global
  index IDs like today's `edge-3` are kept only as a `data-index` attribute,
  because they change when an unrelated edge is added.
- A sequence message uses the same `A->B#n` scheme. Inserting an earlier
  message between the same pair renumbers the later ones. That is accepted and
  documented in `docs/elements.md`, because Mermaid has no message IDs and
  label-based IDs break whenever wording changes. The API also offers sequence
  messages as an ordered list (`messages()`) for scripts that walk them in
  order. *(Claude's call.)*
- An edge label's ID is `<edge-id>/label`, `/start-label`, or `/end-label`.
- A cluster's ID is the subgraph ID, or its title, with `#n` for duplicates.
- In SVG, the `id` attribute is a namespaced, escaped form
  (`mmdr-node-B`, `mmdr-edge-A--B-1`), with the raw ID in `data-mmdr-id` and the
  kind in `data-mmdr-kind`. An edge also carries `data-mmdr-source` and
  `data-mmdr-target`. Escaping is lossless (data attributes keep the raw value),
  and generated `id`s are unique per document.

**SVG structure.** Each element is a `<g>` wrapper around everything it draws:
for a node, its shape **and** its label. Clusters are emitted as their own `<g>`
(frame plus title) before their member nodes, not wrapping them. Nesting would
make a node's geometry part of its cluster's. Membership is exposed as data
(`parent`), not by nesting. Shared `<defs>` (markers) stay in `<defs>`, and
arrowheads appear in the edge's geometry because usvg expands markers into
paths.

**Scene.** `Scene` gains `elements: Vec<SceneElement>`. `commands` is unchanged,
so the existing API stays valid.

```rust
pub struct SceneElement {
    pub kind: ElementKind,           // Node | Edge | EdgeLabel | Cluster | Label | Decoration
    pub id: String,                  // raw Mermaid-derived ID
    pub label: Option<String>,       // plain text of the label, lines joined with '\n'
    pub source: Option<String>,      // edges only
    pub target: Option<String>,
    pub parent: Option<String>,      // enclosing cluster ID
    pub bbox: Rect,                  // tight bounds of its commands, canvas-local
    pub spans: Vec<Range<usize>>,    // one or more spans into Scene::commands, in paint order
    pub centerline: Option<EdgeStroke>, // edges only, see below
}

pub struct EdgeStroke {
    pub path: Vec<PathCommand>,      // the edge's centerline, directed source -> target
    pub width: f32,
    pub dash: Option<Vec<f32>>,
    pub paint: Paint,
}
```

**Elements painted in several passes.** Some elements are drawn in separate
paint passes today. A sequence participant's lifeline is painted early, its
head box in the node pass, and its footbox later (`src/render.rs` around lines
706, 1404 and 1505). Paint order is **not** changed to merge them. Instead, an
element may have several spans, and the SVG emits one `<g>` per pass with the
same `data-mmdr-id` (the `id` attribute gets a `/part-N` suffix to stay unique).
*(Claude's call: this keeps the M3 "strip wrappers equals M2" gate valid and
keeps the participant one thing to animate.)*

**Edge centerlines.** Strokes become filled outlines in the scene, so an
outline alone cannot be "drawn on" along the edge's direction. Every edge
therefore also carries its centerline, from source to target, plus stroke
width, dash and paint. That lets a consumer animate a pen along it. The outline
in `spans` stays the exact final picture. *(Claude's call.)*

**Invariants (tested on every fixture):**

1. Every command belongs to exactly one element. Anything outside a tagged group
   goes into a synthesized `decoration` element, with IDs `_decoration/0`,
   `_decoration/1`, … in paint order.
2. Each span is balanced (clip and layer push/pop pairs close inside it), so an
   element can be drawn on its own.
3. All spans of all elements, sorted by start, tile `commands` exactly with no
   gap or overlap, so drawing them in that order equals drawing the whole
   scene.
4. Element IDs are unique per scene.
5. Every node and edge in the parsed diagram appears exactly once, unless it is
   hidden.

A global clip that wraps many elements (the XY chart plot area) violates
invariant 2. The fix is to emit that clip per element, not around the group.
The builder handles each such case found by the invariant test.

**Labels as text (for Codimate).** `SceneOptions.text` chooses how labels come
out:

- `TextMode::Outlines` (default). Glyphs are filled paths in `commands`, as
  today. The scene is a complete, self-contained picture.
- `TextMode::Runs`. Glyph outlines are left out of `commands`. Instead, each
  element carries `text: Vec<TextRun>`, one per line per font run:

```rust
pub struct TextRun {
    pub text: String,              // the run's characters, exactly as laid out (one line, one font)
    pub font_family: String,       // the family the resolver chose
    pub font_size: f32,
    pub font_weight: u16,
    pub font_style: FontStyle,     // Normal | Italic
    pub origin: (f32, f32),        // baseline start, canvas-local, after anchoring
    pub advance: f32,              // width mermaidrs measured, for the consumer to compare
    pub fill: Paint,
    pub rotation_deg: f32,         // 0 for almost every label; nonzero e.g. for rotated axis titles
}
```

A run carries no other transform. A consumer that cannot rotate text (Codimate
today) sees a nonzero `rotation_deg` and can ask for that element in
`Outlines` mode instead. In both modes,
element spans, IDs and bboxes are otherwise identical. *(Claude's call. It
matches ADR 0014, where Codimate shapes text with `codimate_glyph` and refuses
transformed text.)*

**Rust API additions:** `render_scene(input, options, scene_options) ->
Result<SceneOutput>` where `SceneOutput { scene, warnings }`. Helpers:
`Scene::element(id)`, `Scene::node(id)`, `Scene::edge(from, to)` (first match),
`Scene::elements_of(kind)`, `Scene::messages()`, and
`SceneElement::commands_in(&scene)` (iterates all spans). All scene types derive
`serde::Serialize` (behind a `serde` feature), so a consumer such as Codimate's
Waist can pass a scene across as plain data.

### 6.4 The Python package

Module `mermaidrs`. PyO3 with `abi3-py39`, matching Codimate's Python
3.9 floor *(Claude's call)*. The GIL is released during
parse, layout and render. Pure Python dataclasses sit on top of a small native
core, so types read naturally and pickle.

```python
import mermaidrs as mr

svg: str   = mr.render_svg(src, theme="default", config=None, fonts=None)
png: bytes = mr.render_png(src, scale=2.0, background="white", theme=..., config=..., fonts=...)
d: mr.Diagram = mr.render_scene(src, theme=..., config=..., fonts=..., text="outlines")  # or "runs"

d.kind            # "flowchart"
d.width, d.height
d.elements        # list[Element], paint order
d.node("B")       # Element; KeyError if absent
d.edge("A", "B")  # first A->B edge; d.edges_between("A", "B") for all
d.element("A->B#1")
d.of_kind("cluster")

e.kind, e.id, e.label, e.source, e.target, e.parent
e.bbox            # mr.Rect(x, y, width, height)
e.commands        # list[mr.Command], all spans concatenated in paint order
e.centerline      # mr.EdgeStroke | None (edges): directed path, width, dash, paint
e.text            # list[mr.TextRun]; filled when text="runs", else empty
d.messages()      # sequence diagrams: message elements in source order
e.to_svg()        # standalone <svg> fragment for this element
e.path_data()     # list[(svg_path_d, paint)] convenience view

mr.Fonts(system=True, files=[...], dirs=[...], data=[bytes, ...])   # reusable font set, pass as fonts=
mr.MermaidSyntaxError(line, col, message)         # subclass of ValueError
mr.RenderError
mr.MissingGlyphWarning                            # via warnings.warn
mr.__version__
```

`Command` is a small set of dataclasses that mirror `SceneCommand`:
`FillPath(segments, paint, fill_rule)`, `PushClip`, `PopClip`, `PushLayer`,
`PopLayer`. Path segments are tuples (`("M", x, y)`, `("C", x1, y1, x2, y2,
x, y)`, …). Paints are `Solid(r, g, b, a)` or `LinearGradient(start, end,
stops)`.

`config` accepts the same JSON-shaped dict the CLI accepts (`themeVariables`,
`flowchart`, …). `theme` accepts the built-in names.

**Packaging.** maturin and `maturin-action` in GitHub Actions build wheels for
macOS arm64 + x86_64, manylinux2014 x86_64 + aarch64, musllinux x86_64 and
Windows x64, plus an sdist. Publish to PyPI with trusted publishing on tag. The
owner must create the PyPI project and link the repository. The wheel enables
the `png`, `scene` and `bundled-fonts` features. The `.pyi` stubs are checked by
`mypy --strict` and `pyright` in CI.

### 6.5 Verification ("no mistake" made concrete)

Each gate runs in CI and blocks merge.

1. **Snapshot gate (output-neutral moves).** Before milestone M1 starts, record
   the SVG of every fixture in `tests/fixtures` and `docs/comparison_sources`
   into `tests/snapshots/`. M1 must keep all of them byte-identical. Later
   milestones may change only snapshots they are allowed to change: non-ASCII
   fixtures in M2, and added `<g>` wrappers and attributes in M3. The M3 diff
   is checked by a normalizer that strips the new wrappers and must then match
   M2 exactly.
2. **Existing gates stay green:** the fmt, clippy, feature-matrix,
   three-OS test and hard-gate jobs, with their baselines unchanged except where
   a milestone justifies a change.
3. **i18n suite** (`tests/i18n_suite.rs`), run with test fonts committed under
   `tests/fonts/` (Noto Sans, Noto Sans Khmer, Noto Sans JP subset, OFL) and
   **system fonts off**, so it is deterministic on every OS. Fixtures cover
   flowchart, sequence, class, state, mindmap and a chart type, in Japanese,
   Khmer, mixed Khmer + Latin, Chinese, Korean and Thai. Assertions:
   - No line starts with a combining mark or a coeng (U+17D2) sequence
     remainder (grapheme integrity).
   - No Japanese line starts with a kinsoku-prohibited character.
   - Every Khmer line break falls on an `icu_segmenter` word boundary, except
     the grapheme fallback for over-long words.
   - Measured label width matches usvg's shaped text bounding box within 1px.
     Check every label in every i18n fixture.
   - No `.notdef` glyph in PNG or scene output, and no `MissingGlyphs` warning.
   - With fonts withheld, a `MissingGlyphs` warning appears and strict mode
     errors.
4. **Scene invariants** (6.3, items 1–5) on every fixture of every diagram type.
5. **Python tests** (`pytest`) on all wheel platforms: API round-trips, errors
   with line and col, warnings, GIL release (parallel renders in threads),
   pickling, and stubs.
6. **Performance budget.** ASCII benches (criterion and `scripts/bench_render.py`)
   within +10% of the M0 baseline. The non-ASCII flowchart bench under 3× the
   ASCII one of the same size.
7. **Human review of Khmer.** For each milestone that changes Khmer output,
   produce a contact sheet (PNG grid of the Khmer fixtures). The owner, who reads
   Khmer, signs off on line breaks and rendering. Machine checks cannot judge
   "would a Khmer reader break here". Claude drafts the Khmer fixture sentences
   in M0, and the owner corrects them. Where the owner rejects an ICU break,
   the fixture gets a U+200B hint and the case is recorded, so M2 never stalls.
8. **WebAssembly and determinism (G9, G11).** CI builds the core crate for
   `wasm32-unknown-unknown` (scene feature, bundled fonts, no default
   features). It also runs a determinism test: render every fixture's scene
   with the committed test fonts natively on all three OSes and under
   `wasm32-wasip1` (wasmtime), serialize, and require identical bytes.
9. **Text runs agree with outlines.** For every label in every fixture, the
   `Runs` mode run positions and the `Outlines` mode glyph bounding boxes agree
   within 0.5px, and the run advance equals the measured label width.

### 6.6 Milestones

Each milestone ends green, merged and shippable.

- **M0 – Safety net and identity.** Rename the crate to `mermaidrs` (the
  binary stays `mmdr`), update the repository metadata, and rewrite the README
  for the new project (keep the license notice, credit upstream). Record
  snapshots, bench baselines and the i18n fixtures (expected outputs pending).
  Add the test fonts.
- **M1 – Restructure (no output change).** Workspace layout (6.1). Split
  `render.rs` and `parser.rs` per diagram. Move text code into `text/` with
  unchanged behavior. Snapshot gate byte-identical.
- **M2 – Text.** FontSet, the resolver installed into usvg, the cargo feature
  `bundled-fonts`, segmentation, shaping, the new wrapping, the browser
  font-family emission, warnings, and the `chars()` audit. i18n suite green.
  Owner signs off the Khmer contact sheet.
- **M2.5 – Layout restructure (no output change), then routing speed.** Added
  2026-11-29 at the owner's request. Split the oversized layout files
  (`layout/label_placement.rs`, `layout/flowchart/edge_pipeline.rs`,
  `layout/mod.rs`, `layout/routing.rs`, `layout/flowchart/path_cleanup.rs` and
  the other `src/layout` entries in `scripts/file_size_budget.json`) under the
  M1 rule: every move output-neutral, proven by the snapshot gate, with the
  budget entries removed or shrunk. Only after the split, as separate tasks,
  speed up dense-graph routing (about 68 s for 80 nodes / 320 edges at M1);
  any snapshot change from that work is listed and reviewed, never accepted in
  bulk.
- **M3 step 0 – Narrow and type the public API (before the first crates.io release).** Added 2026-11-29 at the owner's request. Expose only the entry points and their types (`render`, `render_with_options`, `render_with_warnings`, `render_strict`, `measure`, `render_scene` and `Scene*`, `RenderOptions`, `Theme`, `Config`/`LayoutConfig`/`RenderConfig` as needed by `RenderOptions`, `text::FontSet` and friends, `ParseError`, `RenderWarning`, `MissingGlyphsError`); everything else (`layout`, `parser`, `ir`, `validator`, `layout_dump`, `render` internals) becomes `pub(crate)` or moves behind a `#[doc(hidden)] pub mod __internal` used only by `mmdr`. Replace `anyhow::Result` in public signatures with a typed `mermaidrs::Error` (`thiserror`), keeping `ParseError` matchable. Audit the ~50 `unwrap`/`expect` in library code: each is either justified with a comment stating the invariant or replaced by an error. This must precede the first publish, because every later change to it would be a breaking change for Codimate and other users.
- **M3 – Addressable elements, ready for Codimate.** Edge-ID parsing, `<g>`
  tagging in all 23 renderers, `docs/elements.md`, `SceneElement` (spans,
  centerlines, text runs), `serde` feature, invariants green on every fixture.
  `libm` for transcendental math, the WebAssembly build, and the determinism
  gate. The `libm` switch may move coordinates in the last printed digit; any
  such snapshot change is listed and reviewed, never accepted in bulk. First
  crates.io release of `mermaidrs` after the owner's go-ahead, since Codimate
  depends on it.
- **M4 – Python.** Bindings, package, stubs, tests, wheel CI and release
  workflow. First PyPI release after the owner's go-ahead.

## 7. Decisions and who made them

**Made by the owner:**

- The fork is its own engine. Upstream compatibility does not matter.
- Codimate is the main consumer. It needs addressable named parts (option B),
  with plain SVG/PNG (option A) included.
- Codimate uses the Rust crate directly. The Python package is still built, for
  Python users generally.
- The name is `mermaidrs`.
- "Best version, no mistake": quality over speed.

**Made by Claude (open to correction):**

- Scene identity through tagged SVG groups (5.1 A).
- PyO3 + maturin, abi3, Python 3.9+ (Codimate's floor).
- ICU4X `icu_segmenter` for breaking. U+200B is the author's override, with no
  custom dictionary.
- Bundle only Noto Sans Khmer. Latin and CJK fonts come from the system or the
  caller, which keeps ASCII output unchanged.
- The ASCII path stays byte-identical (no kerning added), measured on the
  Ubuntu CI reference environment.
- Missing glyphs warn by default and error in strict mode.
- Clusters are not nested around their members.
- Edge ID format `A->B`, `A->B#1`, … plus explicit Mermaid edge IDs. Sequence
  messages renumber when an earlier same-pair message is inserted, which is
  documented.
- An element painted in several passes has several spans, and paint order is
  never changed.
- Edges carry a directed centerline for pen-style animation.
- Labels are available as text runs (`TextMode::Runs`) as well as outlines.
- `libm` for cross-platform identical math, following Codimate ADR 0032.
- The milestone order puts text before identity before Python, because Khmer is
  the defect the owner hit and identity work changes every renderer anyway.

## 8. Left to the builder

- Dictionary vs LSTM mode for SE Asian word segmentation: pick by measured
  quality on the Khmer fixtures (owner review) and binary size. Record the
  result.
- The exact per-script font preference lists, beyond the ones named above.
- Completing the element table for all 23 diagram types (6.3) into
  `docs/elements.md`.
- Per-element clip handling where invariant 2 fails.
- How `scripts/check_repo.py`, the Nix flake and the release workflow adapt to
  the workspace layout.
- Cache sizes and eviction for shaped widths.

## 9. Open questions

None. Things only the owner can do, when their milestone arrives:

- Create the `mermaidrs` projects on crates.io and PyPI (trusted publishing
  linked to this repository) before the first releases in M3 and M4.
- Correct the Khmer fixture sentences (M0) and sign off the Khmer contact
  sheets (M2, and any later milestone that changes Khmer output).
