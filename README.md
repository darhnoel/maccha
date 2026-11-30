# mermaidrs

Render [Mermaid](https://mermaid.js.org) diagrams to SVG or PNG in pure Rust. No browser, no Node.js.

- **Library:** `mermaidrs`
- **CLI:** `mmdr`
- **Diagram types (23):** flowchart, sequence, class, state, ER, pie, gantt, journey, timeline, mindmap, gitGraph, XY chart, quadrant, sankey, kanban, C4, block, architecture, requirement, ZenUML, packet, radar, treemap.
- **Text in many languages:** Japanese, Chinese, Korean, Thai and Khmer labels are measured, wrapped and drawn with a font that covers them. A Khmer font is built in.

> **Status: early.** Nothing is on crates.io yet. The library API will be narrowed before the first release, so pin a commit if you depend on it.

## Install

```bash
cargo install --git https://github.com/darhnoel/mermaid-rs mmdr
# or, from a checkout:
cargo install --path crates/mmdr
# or, with Nix:
nix run github:darhnoel/mermaid-rs -- --help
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
mermaidrs = { git = "https://github.com/darhnoel/mermaid-rs", rev = "<commit>" }
```

After the first release this becomes `mermaidrs = "0.1.0"`, or `mermaidrs = { version = "0.1.0", default-features = false }` for SVG only.

```rust
use mermaidrs::{render, render_with_warnings, RenderOptions};

let svg = render("flowchart LR; A-->B")?;

// Report text that no font could draw (e.g. a missing Japanese font).
let out = render_with_warnings("flowchart LR; A[សួស្តី]-->B", RenderOptions::default())?;
for warning in &out.warnings {
    eprintln!("warning: {warning}");
}
```

| Cargo feature | Default | Adds |
|---|:-:|---|
| `png` | yes | PNG output (resvg) |
| `bundled-fonts` | yes | Noto Sans Khmer, so Khmer renders with no font installed |
| `scene` | no | `render_scene`: vector drawing commands for native/GPU painters |

## Speed

![Times faster than mermaid-cli: Flowchart S 76, M 10, L 6, Class 279, State 293, Sequence 332, ER 203, Pie 465, Gantt 519, Mindmap 575](docs/benchmarks/speedup.svg)

- **Most diagrams** render in 3–7 ms, a few hundred times faster than [mermaid-cli](https://github.com/mermaid-js/mermaid-cli), which starts a browser each time.
- **Flowcharts gain less**, because routing the edges takes most of their time: 28 ms for 10 nodes, 161 ms for 45 nodes and 362 ms for 200 nodes.
- **How it was measured:** each time includes process start-up. Apple M5, macOS 26.6, mermaid-cli 11.12.0 with Chrome 158, 2026-11-30. Reproduce with `python3 scripts/bench_compare.py` ([docs/benchmarks.md](docs/benchmarks.md)).
- **The chart** is drawn by mmdr itself, from [docs/benchmarks/speedup.mmd](docs/benchmarks/speedup.mmd).

## Good to know

- **SVGs name their fonts but don't embed them.** A browser shows the text correctly only if the viewer has those fonts. PNG output always uses the fonts that were measured.
- **Very dense flowcharts are slow.** One with 80 nodes and 320 edges takes about 46 s.
- **Output can differ from mermaid.js.** Layouts are computed natively and aren't pixel copies.

More detail: [text pipeline](docs/text-pipeline.md) · [release process](docs/release.md) · [changelog](CHANGELOG.md).

## Develop

```bash
cargo test --workspace
cargo run -p mmdr -- -i docs/diagrams/architecture.mmd -o target/out.svg
```

CI checks that rendered output stays byte-identical (`tests/snapshots`) and that no file exceeds 1,000 lines and no function exceeds 200 lines.

## Credits

- mermaidrs is a fork of **[mermaid-rs-renderer](https://github.com/1jehuang/mermaid-rs-renderer)** by [1jehuang](https://github.com/1jehuang) and contributors (MIT). It provided the parser, the layout and render engine, the 23 diagram types and the vector scene API. Thank you!
- Diagram syntax: the [Mermaid](https://github.com/mermaid-js/mermaid) project.
- Bundled font: [Noto Sans Khmer](https://notofonts.github.io) (SIL Open Font License 1.1). See [assets/fonts/SOURCES.md](assets/fonts/SOURCES.md).

## License

MIT. See [LICENSE](LICENSE).
