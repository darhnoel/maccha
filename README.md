# maccha

Render [Mermaid](https://mermaid.js.org) diagrams to SVG or PNG in pure Rust. No browser, no Node.js.

- **Library:** `maccha`
- **CLI:** `mmdr`
- **Diagram types (23):** flowchart, sequence, class, state, ER, pie, gantt, journey, timeline, mindmap, gitGraph, XY chart, quadrant, sankey, kanban, C4, block, architecture, requirement, ZenUML, packet, radar, treemap.
- **Text in many languages:** Japanese, Chinese, Korean, Thai and Khmer labels are measured, wrapped and drawn with a font that covers them. A Khmer font is built in.

> **Status: early.** Nothing is on crates.io yet. The library API will be narrowed before the first release, so pin a commit if you depend on it.

## Install

```bash
cargo install --git https://github.com/darhnoel/maccha mmdr
# or, from a checkout:
cargo install --path crates/mmdr
# or, with Nix:
nix run github:darhnoel/maccha -- --help
```

## Use the CLI

```bash
echo 'flowchart LR; A-->B-->C' | mmdr -e svg > out.svg
mmdr -i diagram.mmd -o out.png -e png
mmdr -i notes.md -o ./diagrams/ -e svg      # every diagram in a Markdown file
```

Useful flags (run `mmdr --help` for all of them):

| Flag | What it does |
|---|---|
| `-t, --theme` | `default`, `dark`, `forest`, `neutral` or `modern` |
| `-c, --configFile` | JSON config with Mermaid-style `themeVariables` |
| `--nodeSpacing`, `--rankSpacing` | Layout spacing |
| `--fontDir <DIR>` | Add fonts (repeatable) |
| `--noSystemFonts` | Use only the bundled fonts and those from `--fontDir` |
| `--strictFonts` | Exit 1 if some text has no font that covers it |

## Use the library

```toml
[dependencies]
maccha = { git = "https://github.com/darhnoel/maccha", rev = "<commit>" }
```

After the first release this becomes `maccha = "0.1.0"`, or `maccha = { version = "0.1.0", default-features = false }` for SVG only.

```rust
use maccha::{render, render_with_warnings, RenderOptions};

let svg = render("flowchart LR; A-->B")?;

// Report text that no font could draw (e.g. a missing Japanese font).
let out = render_with_warnings("flowchart LR; A[សួស្តី]-->B", RenderOptions::default())?;
for warning in &out.warnings {
    eprintln!("warning: {warning}");
}
```

To pass a Mermaid config, prefix the diagram with a `%%{init: {...}}%%` line.

With the `png` feature, `render_png` returns the PNG bytes `mmdr -e png` writes (`PngOptions::default()`), or a scaled or re-colored one:

```rust
use maccha::{render_png, PngOptions, RenderOptions};

let png = render_png("flowchart LR; A-->B", RenderOptions::default(), PngOptions::default().with_scale(2.0))?;
```

| Cargo feature | Default | Adds |
|---|:-:|---|
| `png` | yes | `mmdr`'s PNG output; in the library, `render_png`, the `usvg` re-export and `FontSet::usvg_options` |
| `bundled-fonts` | yes | Noto Sans Khmer, so Khmer renders with no font installed |
| `scene` | no | `render_scene`: vector drawing commands for native/GPU painters |

## Use from Python

After the first release (nothing is on PyPI yet), `pip install maccha` gives you the same renderer with no Rust needed ([details](python/README.md)):

```python
import maccha
svg = maccha.render_svg("flowchart LR; A-->B")           # str
png = maccha.render_png("flowchart LR; A-->B", scale=2)  # bytes
```

## Speed

![Time to render one diagram with mermaid-cli, the original mermaid-rs-renderer and maccha](docs/benchmarks/compare.png)

- **Who is compared:** [mermaid-cli](https://github.com/mermaid-js/mermaid-cli) 11.12.0 (JavaScript in headless Chrome 158), [mermaid-rs-renderer](https://github.com/1jehuang/mermaid-rs-renderer) at its latest commit (`3726ccb`), and this project.
- **How:** times are medians of whole-process runs, so start-up is included. All three tools ran alternately on the same inputs, on an Apple M5 with macOS 26.6, on 2026-11-30.
- **Results:** both Rust renderers are about 200–500× faster than mermaid-cli on most diagrams. On flowcharts the gap is 7–60×, because routing edges takes the time. maccha takes up to 31% less time than the original on large flowcharts.
- **Sources:** the raw numbers are in [docs/benchmarks/three-way-2026-11-30.json](docs/benchmarks/three-way-2026-11-30.json). The chart is made with [Codimate](https://github.com/darhnoel/codimate) from [docs/benchmarks/compare.py](docs/benchmarks/compare.py).

## Good to know

- **SVGs name their fonts but don't embed them.** A browser shows the text correctly only if the viewer has those fonts. PNG output always uses the fonts that were measured.
- **Very dense flowcharts are slow.** One with 80 nodes and 320 edges takes about 46 s.
- **Output can differ from mermaid.js.** Layouts are computed natively and aren't pixel copies.
- **Diagrams can be styled with CSS.** Elements carry mermaid.js's class names, and `themeCSS` is supported. CSS changes colours and strokes, not the layout. See [CSS](docs/css.md).
- **Every element can be found.** Each node, edge and cluster is a group with a stable ID from the diagram source, such as `data-mmdr-id="A->B"`. See [element IDs](docs/elements.md).

More detail: [text pipeline](docs/text-pipeline.md) · [release process](docs/release.md) · [changelog](CHANGELOG.md).

## Develop

```bash
cargo test --workspace
cargo run -p mmdr -- -i docs/diagrams/architecture.mmd -o target/out.svg
```

CI checks that rendered output stays byte-identical (`tests/snapshots`) and that no file exceeds 1,000 lines and no function exceeds 200 lines.

## Credits

- maccha renders Mermaid diagrams. It is a fork of **[mermaid-rs-renderer](https://github.com/1jehuang/mermaid-rs-renderer)** by [1jehuang](https://github.com/1jehuang) and contributors (MIT). It provided the parser, the layout and render engine, the 23 diagram types and the vector scene API. Thank you!
- Diagram syntax: the [Mermaid](https://github.com/mermaid-js/mermaid) project.
- Bundled font: [Noto Sans Khmer](https://notofonts.github.io) (SIL Open Font License 1.1). See [assets/fonts/SOURCES.md](assets/fonts/SOURCES.md).

## License

MIT. See [LICENSE](LICENSE).
