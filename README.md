<div align="center">

# mermaidrs

**Native Mermaid rendering in pure Rust. No browser, no Node.js. CLI: `mmdr`.**

[Installation](#installation) | [Quick Start](#quick-start) | [Benchmarks](#performance) | [Examples](#diagram-types)

</div>

> mermaidrs began as a fork of [mermaid-rs-renderer](https://github.com/1jehuang/mermaid-rs-renderer) by 1jehuang (MIT).

> **Note:** This library is under active early development. Visual output quality is improving rapidly but may not yet match mermaid-cli in all cases. Bug reports and PRs are welcome.

## Performance

> Benchmarks below were measured by the upstream project on v0.3.x.

mmdr renders diagrams **100–1400x faster** than mermaid-cli by eliminating browser overhead.
With the built-in font cache (warm after first run), tiny diagrams reach **500–900×** (and `--fastText` exceeds **1600×**).

<p align="center">
  <img src="docs/benchmarks/comparison.svg" alt="Performance comparison" width="600">
</p>

<div align="center">

| Diagram | mmdr | mermaid-cli | Speedup |
|:--------|-----:|------------:|--------:|
| Flowchart | 4.49 ms | 1,971 ms | **439x** |
| Class Diagram | 4.67 ms | 1,907 ms | **408x** |
| State Diagram | 3.97 ms | 1,968 ms | **496x** |
| Sequence Diagram | 2.71 ms | 1,906 ms | **704x** |

<sub>Tested on Intel Core Ultra 7 265V, Linux 6.18.7 | mermaid-cli 11.4.2 via Puppeteer/Chromium</sub>

</div>

<details>
<summary><strong>Font cache (default, warm after first run)</strong></summary>

Once the font cache is populated, tiny/common diagrams reach **500–900×**:

| Diagram (tiny) | mmdr (warm cache) | mermaid-cli | Speedup |
|:--|--:|--:|--:|
| Flowchart | 2.96 ms | 2,259 ms | **764×** |
| Class | 2.55 ms | 2,347 ms | **919×** |
| State | 2.67 ms | 2,111 ms | **789×** |
| Sequence | 3.75 ms | 2,010 ms | **536×** |

<sub>Measured Feb 2, 2026 on the same machine.</sub>
</details>

<details>
<summary><strong>Fast text metrics (optional, fastest)</strong></summary>

Enable `--fastText` to use calibrated fallback widths for ASCII labels (avoids font DB load).
On tiny/common diagrams this reaches **1600–2069×** speedups:

| Diagram (tiny) | mmdr `--fastText` | mermaid-cli | Speedup |
|:--|--:|--:|--:|
| Flowchart | 1.32 ms | 2,116 ms | **1,601×** |
| Class | 1.23 ms | 2,314 ms | **1,880×** |
| State | 1.09 ms | 2,258 ms | **2,069×** |
| Sequence | 1.16 ms | 2,158 ms | **1,868×** |

<sub>Measured Feb 2, 2026 on the same machine.</sub>
</details>

<p align="center">
  <img src="docs/benchmarks/breakdown.svg" alt="Pipeline breakdown" width="500">
</p>

<details>
<summary><strong>Library Performance (no CLI overhead)</strong></summary>

When used as a Rust library, mmdr is even faster with no process spawn overhead:

<p align="center">
  <img src="docs/benchmarks/library.svg" alt="Library performance" width="500">
</p>

| Diagram | Library Time |
|:--------|-------------:|
| Flowchart | 1.49 ms |
| Class Diagram | 2.51 ms |
| State Diagram | 2.04 ms |
| Sequence Diagram | 0.07 ms |

These are raw render times measured with Criterion, ideal for embedding in applications.

</details>

<details>
<summary><strong>Extended Benchmarks</strong></summary>

Performance on larger diagrams:

| Diagram | Nodes | mmdr | mermaid-cli | Speedup |
|:--------|------:|-----:|------------:|--------:|
| flowchart (small) | 10 | 3.38 ms | 1,910 ms | 565x |
| flowchart (medium) | 50 | 8.71 ms | 2,018 ms | 232x |
| flowchart (large) | 200 | 47.00 ms | 2,276 ms | 48x |

The speedup advantage decreases for very large diagrams as actual layout computation becomes more significant relative to browser startup overhead. The 200-node case above is still **48x faster** in this measurement.

</details>

## Why mmdr?

The official `mermaid-cli` spawns a **headless Chromium browser** for every diagram, adding 2-3 seconds of startup overhead.

| Use Case | mermaid-cli | mmdr |
|:---------|:------------|:-----|
| CI/CD pipeline with 50 diagrams | ~2 minutes | **< 1 second** |
| Real-time editor preview | Unusable lag | **Instant** |
| Batch doc generation | Coffee break | **Blink of an eye** |

mmdr parses Mermaid syntax natively in Rust and renders directly to SVG. No browser. No Node.js. No Puppeteer.

## Installation

```bash
# crates.io (after the first release)
cargo install mmdr

# From GitHub
cargo install --git https://github.com/darhnoel/mermaid-rs mmdr

# From a local checkout
cargo install --path crates/mmdr

# Nix (flake)
nix run github:darhnoel/mermaid-rs -- --help
nix profile install github:darhnoel/mermaid-rs
```

Library users depend on the `mermaidrs` crate instead; the CLI lives in the `mmdr` crate.

## Quick Start

```bash
# Pipe diagram to stdout
echo 'flowchart LR; A-->B-->C' | mmdr -e svg

# Read from stdin, write to a file (use '-i -' for explicit stdin)
echo 'flowchart LR; A-->B-->C' | mmdr -i - -o out.svg -e svg

# File to file
mmdr -i diagram.mmd -o output.svg -e svg
mmdr -i diagram.mmd -o output.png -e png

# Render all diagrams from a Markdown file
mmdr -i README.md -o ./diagrams/ -e svg
```

By default the output uses the diagram's natural dimensions (the root SVG
`width`/`height` match the `viewBox`, so there is no letterbox padding).
Pass `--width`/`--height` to force explicit output dimensions.

## Diagram Types

mmdr supports **23 Mermaid diagram types**:

| Category | Diagrams |
|:---------|:---------|
| **Core** | Flowchart, Sequence, Class, State |
| **Data** | ER Diagram, Pie Chart, XY Chart, Quadrant Chart, Sankey |
| **Planning** | Gantt, Timeline, Journey, Kanban |
| **Architecture** | C4, Block, Architecture, Requirement |
| **Other** | Mindmap, Git Graph, ZenUML, Packet, Radar, Treemap |

<table>
<tr>
<td align="center" width="50%">
<strong>Flowchart</strong><br>
<img src="docs/comparisons/flowchart_mmdr.svg" alt="Flowchart" width="100%">
</td>
<td align="center" width="50%">
<strong>Class Diagram</strong><br>
<img src="docs/comparisons/class_mmdr.svg" alt="Class Diagram" width="100%">
</td>
</tr>
<tr>
<td align="center" width="50%">
<strong>State Diagram</strong><br>
<img src="docs/comparisons/state_mmdr.svg" alt="State Diagram" width="100%">
</td>
<td align="center" width="50%">
<strong>Sequence Diagram</strong><br>
<img src="docs/comparisons/sequence_mmdr.svg" alt="Sequence Diagram" width="100%">
</td>
</tr>
</table>

<details>
<summary><strong>Compare with mermaid-cli output</strong></summary>

| Type | mmdr | mermaid-cli |
|:-----|:----:|:-----------:|
| Flowchart | <img src="docs/comparisons/flowchart_mmdr.svg" width="350"> | <img src="docs/comparisons/flowchart_official.svg" width="350"> |
| Class | <img src="docs/comparisons/class_mmdr.svg" width="350"> | <img src="docs/comparisons/class_official.svg" width="350"> |
| State | <img src="docs/comparisons/state_mmdr.svg" width="350"> | <img src="docs/comparisons/state_official.svg" width="350"> |
| Sequence | <img src="docs/comparisons/sequence_mmdr.svg" width="350"> | <img src="docs/comparisons/sequence_official.svg" width="350"> |
| ER Diagram | <img src="docs/comparisons/er_mmdr.svg" width="350"> | <img src="docs/comparisons/er_official.svg" width="350"> |
| Pie Chart | <img src="docs/comparisons/pie_mmdr.svg" width="350"> | <img src="docs/comparisons/pie_official.svg" width="350"> |
| Gantt | <img src="docs/comparisons/gantt_mmdr.svg" width="350"> | <img src="docs/comparisons/gantt_official.svg" width="350"> |
| Mindmap | <img src="docs/comparisons/mindmap_mmdr.svg" width="350"> | <img src="docs/comparisons/mindmap_official.svg" width="350"> |
| Timeline | <img src="docs/comparisons/timeline_mmdr.svg" width="350"> | <img src="docs/comparisons/timeline_official.svg" width="350"> |
| Journey | <img src="docs/comparisons/journey_mmdr.svg" width="350"> | <img src="docs/comparisons/journey_official.svg" width="350"> |
| Git Graph | <img src="docs/comparisons/gitgraph_mmdr.svg" width="350"> | <img src="docs/comparisons/gitgraph_official.svg" width="350"> |
| XY Chart | <img src="docs/comparisons/xychart_mmdr.svg" width="350"> | <img src="docs/comparisons/xychart_official.svg" width="350"> |
| Quadrant | <img src="docs/comparisons/quadrant_mmdr.svg" width="350"> | <img src="docs/comparisons/quadrant_official.svg" width="350"> |

</details>

## More Diagrams

<details>
<summary><strong>Node Shapes</strong></summary>

| Shape | Syntax |
|:------|:-------|
| Rectangle | `[text]` |
| Round | `(text)` |
| Stadium | `([text])` |
| Diamond | `{text}` |
| Hexagon | `{{text}}` |
| Cylinder | `[(text)]` |
| Circle | `((text))` |
| Double Circle | `(((text)))` |
| Subroutine | `[[text]]` |
| Parallelogram | `[/text/]` |
| Trapezoid | `[/text\]` |
| Asymmetric | `>text]` |

</details>

<details>
<summary><strong>Edge Styles</strong></summary>

| Type | Syntax | Description |
|:-----|:-------|:------------|
| Arrow | `-->` | Standard arrow |
| Open | `---` | No arrowhead |
| Dotted | `-.->` | Dashed line with arrow |
| Thick | `==>` | Bold arrow |
| Circle end | `--o` | Circle decoration |
| Cross end | `--x` | X decoration |
| Diamond end | `<-->` | Bidirectional |
| With label | `--\|text\|-->` | Labeled edge |

</details>

<details>
<summary><strong>Subgraphs</strong></summary>

```
flowchart TB
    subgraph Frontend
        A[React App] --> B[API Client]
    end
    subgraph Backend
        C[Express Server] --> D[(PostgreSQL)]
    end
    B --> C
```

Subgraphs support:
- Custom labels
- Direction override (`direction LR`)
- Nesting
- Styling

</details>

<details>
<summary><strong>Styling Directives</strong></summary>

```
flowchart LR
    A[Start] --> B[End]

    classDef highlight fill:#f9f,stroke:#333
    class A highlight

    style B fill:#bbf,stroke:#333
    linkStyle 0 stroke:red,stroke-width:2px
```

Supported:
- `classDef` - Define CSS classes
- `class` - Apply classes to nodes
- `:::class` - Inline class syntax
- `style` - Direct node styling
- `linkStyle` - Edge styling
- `%%{init}%%` - Theme configuration

</details>

## Features

**Diagram types:** `flowchart` / `graph` | `sequenceDiagram` | `classDiagram` | `stateDiagram-v2` | `erDiagram` | `pie` | `gantt` | `journey` | `timeline` | `mindmap` | `gitGraph` | `xychart-beta` | `quadrantChart` | `sankey-beta` | `kanban` | `C4Context` | `block-beta` | `architecture-beta` | `requirementDiagram` | `zenuml` | `packet-beta` | `radar-beta` | `treemap`

**Node shapes:** rectangle, round-rect, stadium, circle, double-circle, diamond, hexagon, cylinder, subroutine, trapezoid, parallelogram, asymmetric

**Edges:** solid, dotted, thick | Decorations: arrow, circle, cross, diamond | Labels

**Styling:** `classDef`, `class`, `:::class`, `style`, `linkStyle`, `%%{init}%%`

**Layout:** subgraphs with direction, nested subgraphs, automatic spacing

## Configuration

```bash
mmdr -i diagram.mmd -o out.svg -c config.json
mmdr -i diagram.mmd -o out.svg --nodeSpacing 60 --rankSpacing 120
mmdr -i diagram.mmd -o out.svg --preferredAspectRatio 16:9
```

`preferredAspectRatio` is layout-aware for graph diagrams: the renderer first rebalances geometry toward the target ratio, then fits final SVG dimensions to that ratio.

### Fonts

```bash
mmdr -i diagram.mmd -o out.svg --noSystemFonts --fontDir ./fonts --strictFonts
```

| Flag | Description |
|:-----|:------------|
| `--fontDir <DIR>` | Add the fonts in `DIR` to the font set. Repeatable. |
| `--noSystemFonts` | Do not use installed system fonts. The bundled Noto Sans Khmer stays on. |
| `--strictFonts` | Exit with code 1 and write no output when some text has no font that covers it. |

Text that no font covers is reported on stderr, once per distinct line and script, as `warning: missing glyphs for Khmer text "…"`, with or without `--strictFonts`.

### Non-Latin text

Khmer, Thai, Japanese, Chinese, Korean and mixed-language labels are measured, wrapped and drawn with the font that covers each part of the text. PNG output always draws with the fonts that were measured. An SVG names those fonts but does not embed them, so a browser uses them only if the viewer has them installed (the bundled Khmer font is not in the SVG).

- **Fonts.** Each cluster of a label gets the first font that has all its glyphs: the theme's `font-family`, then a per-script list (for example Hiragino Sans for Japanese, PingFang SC for Chinese, Noto Sans Khmer for Khmer), then any installed font. Placeholder fonts such as macOS's `.LastResort` are never used, so PNG output has no boxes.
- **Bundled Khmer font.** Noto Sans Khmer Regular and Bold ship in the binary (cargo feature `bundled-fonts`, on by default), so Khmer renders on a machine with no Khmer font. They are used only when no earlier choice covers the text, never for ASCII.
- **Line breaking.** Long labels wrap at Unicode line break opportunities: between Khmer and Thai words, with Japanese kinsoku rules, and never between a Khmer consonant and its subscript. Type U+200B (zero width space) where you want a break the dictionary does not find. It is never drawn.
- **Shaping.** Stacked Khmer vowels, coeng subscripts and Thai tone marks are measured as shaped, so glyphs do not overlap and boxes fit their text.
- **Warnings.** Text no font covers is drawn at 1 em per character and reported on stderr; `--strictFonts` turns it into an error. In Rust, use `render_with_warnings` and `RenderOptions::with_strict_fonts`.
- **ASCII is unchanged.** A label that is all ASCII takes the same path and gives the same bytes as before.

```rust
use std::sync::Arc;

use mermaidrs::text::FontSet;
use mermaidrs::{RenderOptions, render_with_warnings};

fn main() -> anyhow::Result<()> {
    let fonts: Arc<FontSet> = FontSet::default_set();
    let options = RenderOptions::default().with_fonts(fonts);
    let out = render_with_warnings("flowchart LR; A[\"សួស្តី\"]-->B", options)?;
    for warning in &out.warnings {
        eprintln!("warning: {warning}");
    }
    println!("{}", out.svg);
    Ok(())
}
```

If you rasterize the SVG yourself, get your `usvg::Options` from `FontSet::usvg_options` (feature `png` or `scene`) rather than `Options::default()`, and use the re-exported `mermaidrs::usvg` so the options type matches. See [docs/text-pipeline.md](docs/text-pipeline.md) for the resolution rules, the segmentation decision and the library API.

<details>
<summary><strong>config.json example</strong></summary>

```json
{
  "themeVariables": {
    "primaryColor": "#F8FAFF",
    "primaryTextColor": "#1C2430",
    "primaryBorderColor": "#C7D2E5",
    "lineColor": "#7A8AA6",
    "secondaryColor": "#F0F4FF",
    "tertiaryColor": "#E8EEFF",
    "edgeLabelBackground": "#FFFFFF",
    "clusterBkg": "#F8FAFF",
    "clusterBorder": "#C7D2E5",
    "background": "#FFFFFF",
    "fontFamily": "Inter, system-ui, sans-serif",
    "fontSize": 13
  },
  "preferredAspectRatio": "16:9",
  "flowchart": {
    "nodeSpacing": 50,
    "rankSpacing": 50
  }
}
```

</details>

## How It Works

<img src="docs/diagrams/architecture.svg" alt="Architecture comparison" width="100%">

**mmdr** implements the entire Mermaid pipeline natively:

```
.mmd → parser.rs → ir.rs → layout.rs → render.rs → SVG → resvg → PNG
```

**mermaid-cli** requires browser infrastructure:

```
.mmd → mermaid-js → layout → Browser DOM → Puppeteer → Chromium → Screenshot → PNG
```

| | mmdr | mermaid-cli |
|:--|:-----|:------------|
| Runtime | Native binary | Node.js + Chromium |
| Cold start | ~3 ms | ~2,000 ms |
| Memory | ~15 MB | ~300+ MB |
| Dependencies | None | Node.js, npm, Chromium |

## Library Usage

Use mmdr as a Rust library in your project:

```toml
[dependencies]
mermaidrs = "0.1.0"
```

<details>
<summary><strong>Minimal dependencies (for embedding)</strong></summary>

For tools like Zola that only need SVG rendering, disable default features to avoid the PNG dependencies:

```toml
[dependencies]
mermaidrs = { version = "0.1.0", default-features = false }
```

| Feature | Default | Description |
|:--------|:-------:|:------------|
| `png` | Yes | PNG output via resvg/usvg |

With current locked dependencies, this reduces the `mermaidrs` dependency graph from about 76 crates to about 31 crates (`cargo tree -p mermaidrs -e normal --prefix none`, deduplicated, excluding `mermaidrs` itself). The CLI is a separate crate, so the library never pulls in `clap`.

</details>

For unreleased commits only:

```toml
[dependencies]
mermaidrs = { git = "https://github.com/darhnoel/mermaid-rs", rev = "<commit-sha>" }
```

```rust
use mermaidrs::{render, render_with_options, RenderOptions};

// Simple one-liner
let svg = render("flowchart LR; A-->B-->C").unwrap();

// With custom options
let opts = RenderOptions::modern()
    .with_node_spacing(60.0)
    .with_rank_spacing(80.0);
let svg = render_with_options("flowchart TD; X-->Y", opts).unwrap();
```

<details>
<summary><strong>Full pipeline control</strong></summary>

```rust
use mermaidrs::{
    parse_mermaid, compute_layout, render_svg,
    Theme, LayoutConfig,
};

let diagram = "flowchart LR; A-->B-->C";

// Stage 1: Parse
let parsed = parse_mermaid(diagram).unwrap();
println!("Parsed {} nodes", parsed.graph.nodes.len());

// Stage 2: Layout
let theme = Theme::modern();
let config = LayoutConfig::default();
let layout = compute_layout(&parsed.graph, &theme, &config);

// Stage 3: Render
let svg = render_svg(&layout, &theme, &config);
```

</details>

<details>
<summary><strong>With timing information</strong></summary>

```rust
use mermaidrs::{render_with_timing, RenderOptions};

let result = render_with_timing(
    "flowchart LR; A-->B",
    RenderOptions::default()
).unwrap();

println!("Rendered in {:.2}ms", result.total_ms());
println!("  Parse:  {}us", result.parse_us);
println!("  Layout: {}us", result.layout_us);
println!("  Render: {}us", result.render_us);
```

</details>

## Development

```bash
cargo test
cargo run -p mmdr -- -i docs/diagrams/architecture.mmd -o target/out.svg -e svg
```

**Remote build/test over SSH (optional):**
```bash
scripts/remote-cargo.sh test
scripts/remote-cargo.sh build --release
scripts/remote-cargo.sh bench --bench renderer

# Optional override
MMDR_REMOTE_HOST=my-builder scripts/remote-cargo.sh test
```

The wrapper uses `rsync` + `ssh` and keeps host/IP details in your local environment
or `~/.ssh/config`, not in this repository. By default it syncs into an isolated
directory under remote `~/.cache` with `rsync --delete`, so it will not
touch your normal remote working copy unless you set `MMDR_REMOTE_DIR` to that path.

**Benchmarks:**
```bash
cargo bench -p mermaidrs --features benchmark --bench renderer  # Microbenchmarks
cargo build --locked --release && python3 scripts/bench_compare.py  # full suite vs mermaid-cli
python3 scripts/bench_render.py --help  # focused end-to-end PNG benchmark options
```

For a faster optimized development build, use `cargo build --profile release-fast`.
The regular release profile keeps fat LTO for published binaries.

Release process: see [docs/release.md](docs/release.md).

## License

MIT


### Native vector Scene API

Enable the optional `scene` feature to draw diagrams with a desktop/GPU/vector
renderer without a bitmap or SVG widget:

```toml
mermaidrs = { version = "0.1.0", default-features = false, features = ["scene"] }
```

```rust
use mermaidrs::{render_scene, RenderOptions, SceneCommand};

let scene = render_scene("flowchart TD; A[Start] --> B[Done]", RenderOptions::default())?;
// Allocate the complete scene.width × scene.height canvas, then fit/scale it
// uniformly into the host UI. Replay scene.commands in order.
for command in &scene.commands {
    if let SceneCommand::FillPath { path, paint, fill_rule } = command {
        // Submit path to your native vector painter with paint and fill_rule.
    }
}
```

**Implementation today:** this is an SVG-normalized vector scene, not a direct
layout backend. It reuses mmdr's existing strict parser, init directives, layout
and SVG geometry, then normalizes the SVG with `usvg`. It never rasterizes and
has no dependency on `resvg` unless the separate `png` feature is enabled.

- `Scene { width, height, commands }` uses canvas-local logical pixels. ViewBox,
  nested transforms and text placement are already applied. Clip to the canvas.
- `FillPath` contains `MoveTo`, `LineTo`, `QuadTo`, `CubicTo`, and `Close` commands.
  Text is shaped into glyph outlines using cached installed system fonts. No
  text shaping or font lookup is required by the scene consumer, but outlines
  do not retain selectable/accessibility text. Install suitable fonts for the
  languages used. Output can vary with installed fonts.
- Strokes are expanded into filled paths before transformation, preserving
  width, caps, joins and dashes, including nonuniform transforms.
- Paints are unpremultiplied sRGB `Color { r, g, b, a }` (RGB bytes, float alpha)
  or padded linear gradients with explicit canvas-local endpoints and stops.
  `FillRule` preserves nonzero/even-odd filling.
- Replay balanced `PushClip`/`PopClip` and `PushLayer`/`PopLayer` commands.
  Layers require **group** opacity and `Normal`/`Multiply` blending, not
  per-primitive alpha multiplication. XY charts use plot clips, Sankey links
  use linear gradients and multiply blending, and pie slices use group opacity.
  A painter lacking these operations must report or explicitly document any
  approximation rather than silently discard them.
- All 23 current diagram kinds are covered by scene regression fixtures. C4
  person icons now use a shared vector silhouette instead of an embedded PNG,
  so both SVG and Scene output remain vector at every scale.
- Embedded images/bitmap glyphs, radial gradients, patterns, masks, filters,
  other blend modes and complex clip unions return errors rather than trigger
  raster fallback. No implicit opaque background is added beyond the existing
  SVG emitter's theme background.

`render_scene(input, RenderOptions)` returns `anyhow::Result<Scene>` and preserves
strict `ParseError` diagnostics through `anyhow` downcasting. The scene types are
available both at the crate root and in `mermaidrs::scene`.
