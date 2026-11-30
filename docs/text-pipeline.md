# Text pipeline

How `mermaidrs` measures, wraps and draws text that is not plain ASCII:
Khmer, Thai, Japanese, Chinese, Korean and any mix of them with Latin.

A line that is entirely ASCII never enters this pipeline. It takes the
original code path (width tables, `average_char_width` fallback, on-disk
metric cache, word-then-character wrapper), so ASCII output is byte-for-byte
what it was before. Everything below applies to lines with a non-ASCII
character.

## Font resolution

Each line is split into extended grapheme clusters, and each cluster is given
a face. Consecutive clusters with the same face form a *run*. Whitespace and
U+200B join the run next to them. Measuring, wrapping, drawing and PNG
rasterizing all use the same runs, so the width that layout reserves is the
width that gets drawn.

For every cluster, the first step that finds a face wins:

1. **The theme's `font-family` list.** The first family in the list that has
   a real glyph for every char of the cluster.
2. **The script's preference list.** The first *installed* family of the list
   below that covers the cluster.
3. **Any face, by family name.** The first non-placeholder face in the font
   set that covers the cluster, in family-name order.
4. **Unresolved.** The cluster is measured as 1 em wide, nothing can draw it,
   and a `MissingGlyphs` warning is recorded (see [Warnings](#warnings-and-strict-mode)).

Placeholder faces never resolve: families named `.LastResort` or
`LastResort` (case-insensitive), and any face whose glyph for the cluster is
`.notdef`. This is why macOS no longer draws boxes for text a real font can
cover.

The script of a cluster comes from its first char. Han ideographs take the
script the whole label suggests: any kana makes the label Japanese, any
Hangul Korean, otherwise Chinese.

| Script | Step 2 list, in order |
| --- | --- |
| Khmer | Noto Sans Khmer, Khmer OS System, Khmer OS, Khmer Sangam MN, Khmer MN, Leelawadee UI, Khmer UI |
| Thai | Noto Sans Thai, Thonburi, Leelawadee UI, Leelawadee, Tahoma, Sukhumvit Set |
| Japanese | Hiragino Sans, Hiragino Kaku Gothic ProN, Yu Gothic, Noto Sans CJK JP, Noto Sans JP, Source Han Sans JP, Meiryo, MS Gothic |
| Chinese | PingFang SC, Hiragino Sans GB, Microsoft YaHei, Noto Sans CJK SC, Noto Sans SC, Source Han Sans SC, SimHei |
| Korean | Apple SD Gothic Neo, Malgun Gothic, Noto Sans CJK KR, Noto Sans KR, Source Han Sans KR, Nanum Gothic |

Other scripts have no list and go from step 1 to step 3.

Text is resolved and measured at its own font weight: a bold label picks the
Bold face of a family when it has one. Width is shaped advance width
(`harfrust`, the shaper `usvg` uses), so Khmer coeng clusters, stacked
vowels and Thai tone marks measure as they are drawn.

### The bundled Khmer font

The `bundled-fonts` cargo feature (on by default) embeds Noto Sans Khmer
Regular and Bold (SIL OFL). Bundled faces are used only by steps 2 and 3, or
when a `font-family` list names them. They are never used for a generic
family such as `sans-serif` and never for ASCII text. `--noSystemFonts`
leaves them on. A build with `--no-default-features` has no bundled face, so
Khmer then needs a system font or `--fontDir`.

### Drawing the runs

Every run of a non-ASCII line is emitted as its own SVG text chunk:

```xml
<tspan x="…" text-anchor="start" font-family="Noto Sans Khmer,Inter, system-ui, sans-serif">…</tspan>
```

The run's x comes from the measured run widths, and its `font-family` is the
resolved family followed by the theme's list. A run drawn by the element's
own primary face (the face the theme's list already selects), or a run no
face covers, gets no `font-family` attribute and inherits the element's.

Built-in PNG output and `render_scene` (the `scene` feature) convert the
SVG with `usvg` over the set's own fonts, so they always use the face that
was measured, bundled fonts included. A browser draws a run with the named font only if the viewer has
that font installed: the SVG names fonts but embeds none, so the bundled
Khmer font is not in it, and a viewer without Noto Sans Khmer (or the
resolved family) sees the browser's own fallback, possibly at another width.

## Line breaking override

Line breaks come from UAX #14 (see [Segmentation](#segmentation)). Where the
breaker is wrong, **type U+200B (ZERO WIDTH SPACE) at the place a break is
wanted**. It is always a break opportunity, it is never drawn, and it is
removed from every measured and emitted line. Use it between Khmer words the
dictionary does not know, for example. A worked case: ICU breaks
`…អតិថិជនតាមទូរស័ព្ទ` inside `តាម` (`…អតិថិជនតា | មទូរស័ព្ទ`, as in
`km/block.mmd`); typing U+200B between `អតិថិជន` and `តាមទូរស័ព្ទ` gives the
intended `…អតិថិជន | តាមទូរស័ព្ទ`. The fixtures in
`tests/i18n/fixtures/` contain no U+200B unless the owner's review added one
(see `tests/i18n/README.md`).

## Segmentation

Non-ASCII labels wrap at UAX #14 line break opportunities
(`src/text/segment.rs`, `src/text/wrap.rs`). ASCII lines keep the original
word-then-character wrapper.

- **Opportunities**: `icu_segmenter`'s `LineSegmenter::new_dictionary` with
  the default (strict) options. Japanese keeps its kinsoku rules: no line
  starts with `？`, `。`, `」` or a small kana, and none ends with `「`. Khmer,
  Lao, Thai and Burmese break between dictionary words. Every U+200B is also
  an opportunity, and it is removed from every drawn and measured line.
- **Clusters**: an overlong segment is split between extended grapheme
  clusters. A Khmer coeng (U+17D2) always stays with the consonant after it.
  The split never puts a line break where UAX #14 keeps punctuation with
  its neighbour, so `か？` overflows rather than splitting.
- **Khmer finals** (`khmer_keeps_together` in `src/text/segment.rs`):
  - A piece that is one lone consonant with no vowel or sign (`ម`), up to
    the next opportunity or the end of an overlong segment, never starts a
    line: it is the final of the syllable before it. So `តាមទូរស័ព្ទ` never
    breaks after `តា`, at any width.
  - A bare `អ` ends a line only when the dictionary agrees locally: the
    text from the `អ` to the opportunity after next is segmented again,
    and if that joins the `អ` to what follows, the break is dropped. This
    refuses the dictionary's `ពីអ | តិថិជន` (for `ពី អតិថិជន`).
  - Nothing else second-guesses the dictionary. Whether a bare consonant
    after a vowel is the previous syllable's final or the next word's first
    letter cannot be told from the letters: `នៅ | ធនាគារ`, `ពី | ធនាគារ`
    and `នៅ | សាកលវិទ្យាល័យ` are correct breaks. So the dictionary's own
    errors of that kind stay: in `…ពីអតិថិជនតាមទូរស័ព្ទ` it segments
    `ជនតា | មទូ | រស័ | ព្ទ`, and `km/block.mmd` still wraps as
    `…អតិថិជនតា | មទូរស័ព្ទ`. Re-segmenting a window from the start of
    the dictionary's segment reproduces the error; re-segmenting from the
    syllable before the break fixes it but also refuses correct breaks
    such as `សិក្សា | តម្រូវការ`. Type U+200B where the dictionary is
    wrong.
- **Khmer numbers**: a number in Khmer digits (U+17E0–U+17E9) stays with
  the Khmer word after it (`៥ នាទី`, "5 minutes").

### Dictionary or LSTM

`icu_segmenter` can segment Khmer with its dictionary or with an LSTM
model. The sizes below are for `mmdr`, built with
`cargo build --profile release-fast -p mmdr` (rustc 1.96.0, macOS arm64):

| Build | `mmdr` size (bytes) | vs `m1` |
| --- | ---: | ---: |
| `m1` | 9,417,856 | |
| M2 before line breaking (grapheme segmentation only) | 9,696,000 | +278,144 |
| M2 with `new_dictionary` (shipped) | 10,824,800 | +1,406,944 |
| M2 with `new_lstm` (`lstm` feature, not shipped) | 10,104,144 | +686,288 |

The two modes were compared on 161 labels from `tests/i18n/fixtures/km/*.mmd`
and `km-en/*.mmd`. They were wrapped at the default maximum width (22
average characters, 191.4px at 16px in the default theme font). The two
modes give different opportunity lists for 89 labels. The wrapped lines
differ for these 10 (the Dictionary column is what the shipped build
draws, Khmer rules included, re-checked in task 13's fix round):

| Fixture | Dictionary | LSTM |
| --- | --- | --- |
| `km/block.mmd` | ទទួលការបញ្ជាទិញពីអតិថិជនតា \| មទូរស័ព្ទ | ទទួលការបញ្ជាទិញពីអតិថិជន \| តាមទូរស័ព្ទ |
| `km/c4.mmd` | title ប្រព័ន្ធធនាគារតាម \| អ៊ីនធឺណិត | title ប្រព័ន្ធធនាគារតាមអ៊ីន \| ធឺណិត |
| `km/gitgraph.mmd` | បន្ថែមទំព័រចូលប្រព័ន្ធសម្រាប់ \| អ្នកប្រើប្រាស់ | បន្ថែមទំព័រចូលប្រព័ន្ធសម្រាប់អ្នក \| ប្រើប្រាស់ |
| `km/gitgraph.mmd` | កែកំហុសពេលបញ្ចូល \| ពាក្យសម្ងាត់ | កែកំហុសពេលបញ្ចូលពាក្យ \| សម្ងាត់ |
| `km/sankey.mmd` | ប្រាក់ចំណូលប្រចាំខែ, ការ \| ធ្វើដំណើរទៅកន្លែងធ្វើការ \| រៀងរាល់ថ្ងៃ, 10 | ប្រាក់ចំណូលប្រចាំខែ, ការ \| ធ្វើដំណើរទៅកន្លែងធ្វើការរៀងរាល់ \| ថ្ងៃ, 10 |
| `km/sankey.mmd` | ការសន្សំ, គណនីសន្សំនៅ \| ធនាគារ, 15 | ការសន្សំ, គណនីសន្សំនៅធនាគា \| រ, 15 |
| `km/sequence.mmd` | ការទូទាត់ត្រូវធ្វើឡើងក្នុងរយៈពេល \| ២៤ ម៉ោងបើមិនដូច្នោះទេការ \| បញ្ជាទិញនឹងត្រូវលុបចោល | ការទូទាត់ត្រូវធ្វើឡើងក្នុងរយៈពេល \| ២៤ ម៉ោងបើមិនដូច្នោះទេការបញ្ជា \| ទិញនឹងត្រូវលុបចោល |
| `km/xychart.mmd` | ត្រីមាសទី១, ត្រីមាសទី២, \| ត្រីមាសទី៣, ត្រីមាសទី៤ | ត្រីមាសទី១, ត្រីមាសទី២, ត្រី \| មាសទី៣, ត្រីមាសទី៤ |
| `km-en/flowchart.mmd` | បង្ហាញ error message ហើយ \| ស្នើឱ្យបញ្ចូល password ម្តង \| ទៀត | បង្ហាញ error message ហើយ \| ស្នើឱ្យបញ្ចូល password \| ម្តងទៀត |
| `km-en/sequence.mmd` | token នឹងផុតកំណត់ \| ក្នុងរយៈពេល ២៤ ម៉ោង | token នឹងផុតកំណត់ក្នុង \| រយៈពេល ២៤ ម៉ោង |

Neither mode is always right. The dictionary splits `តាម` ("by") as `តា|ម`
(still so in the shipped build: see Khmer finals above).
LSTM splits `ធនាគារ` ("bank"), `អ៊ីនធឺណិត` ("internet") and `ត្រីមាស`
("quarter") inside the word, and leaves a lone `រ` on a line.

**Decision: dictionary.** LSTM inference is floating-point arithmetic, so its
breaks can differ between CPUs and platforms, and that threatens identical
output for the same input everywhere. Dictionary segmentation is exact
table lookup. LSTM would not improve quality either: on these fixtures it
makes more mid-word breaks than the dictionary does. The dictionary costs
about 720 KB more than LSTM in the binary, which is acceptable.

## Vertical room

Multi-line labels are 1.5 em apart, which holds Khmer ink (about 0.97 em
above the baseline and 0.55 em below it, a coeng and a below vowel stacked
under a consonant). Some layouts reserve fixed, Latin-sized room instead.
For a label with a non-ASCII line they use its real ink extent
(`src/text/extent.rs`): each run is shaped with the face that draws it and
the outline boxes of its glyphs give the ink above and below the baseline.
ASCII labels keep the fixed numbers. The users are the kanban column title
gap, the pie legend row pitch and title-to-pie gap, the C4 line pitch (a
non-ASCII C4 label is drawn top-anchored at that pitch, as layout reserves
it), the architecture service label space and the sankey value line.

Inside an italic element (C4 technology lines) non-ASCII runs are drawn
upright (`font-style="normal"`): Khmer has no italic, and a synthetic
oblique reads as a distortion.

## Warnings and strict mode

A cluster that reaches step 4 is a missing glyph. The render still succeeds
and the text takes 1 em per cluster, but a warning is recorded, once per
distinct text and script in a render: the same line in several labels warns
once, and a line with uncovered text in two scripts warns twice.

```
warning: missing glyphs for Khmer text "…"
```

* **CLI.** Warnings print on stderr as `warning: …` for every render.
  `--strictFonts` makes any warning a failure: exit code 1, the line
  `--strictFonts: N missing-glyph warning(s), one per distinct line and
  script; no output written` on stderr, and no output file.
* **Library.** `render_with_warnings(input, options)` returns a
  `RenderOutput { svg, warnings }` where each warning is a
  `RenderWarning::MissingGlyphs { text, script, element_id }`. `script` is the
  name in the table above (`"Khmer"`, `"Thai"`, `"Japanese"`, `"Chinese"`,
  `"Korean"`) or `"Unknown"`. `element_id` is always `None` for now.
  `RenderOptions::with_strict_fonts(true)` turns warnings into a
  `MissingGlyphsError` (also `ParseError::MissingGlyphs` from `render_strict`)
  that carries every warning. A render inside `with_font_set(fonts, f)` also
  hands its warnings to that enclosing scope, so `with_font_set` returns the
  warnings of every render `f` ran.

## Choosing fonts

| CLI | Library | Effect |
| --- | --- | --- |
| `--fontDir DIR` (repeatable) | `FontSetBuilder::add_font_dir`, `add_font_file`, `add_font_data` | Adds the fonts to the set. |
| `--noSystemFonts` | `FontSetBuilder::system_fonts(false)` | Ignore installed fonts. Bundled fonts stay on. |
| | `FontSetBuilder::bundled_fonts(false)` | Leave out the bundled Khmer faces. |

With neither flag the CLI uses `FontSet::default_set()`: system fonts plus
the bundled fonts, built once per process. Added fonts take part in steps 1 to
3 like any other face. A reproducible render that does not depend on the
machine is `--noSystemFonts --fontDir ./fonts`.

For library callers:

```rust
use std::sync::Arc;

use mermaidrs::text::FontSet;
use mermaidrs::{RenderOptions, render_with_warnings};

fn main() -> anyhow::Result<()> {
    let fonts = Arc::new(
        FontSet::builder()
            .system_fonts(false)
            .add_font_dir("./fonts")
            .build(),
    );
    let options = RenderOptions::default()
        .with_fonts(fonts)
        .with_strict_fonts(true);
    let output = render_with_warnings("flowchart LR; A[\"សួស្តី\"]-->B", options)?;
    println!("{}", output.svg);
    Ok(())
}
```

`mermaidrs::text` exposes `FontSet`, `FontSetBuilder` and
`with_font_set(fonts, f)`, which runs any code with a font set as the current
one (it also returns the warnings recorded inside). The lower-level helpers
`measure_line(fonts, line, size, family, weight, fast)`, `wrap(..)` and
`resolve_fonts_for(fonts, text, family, weight) -> Vec<TextRun>` give tools the
same widths, line breaks and runs the renderer uses (`wrap` breaks ASCII lines
with the renderer's ASCII wrapper too). They are not part of the supported
API: they live in the hidden `mermaidrs::__internal::text` module and may
change in any release. `write_output_png` (`mermaidrs::__internal`)
rasterizes with the current `with_font_set` scope's set, or the default set
outside a scope.

## Rasterizing the SVG yourself

If you render the SVG with `mermaidrs` and rasterize it yourself, do not
use `usvg::Options::default()`: its font fallback takes the first face in
the database that has a char, which on macOS is `.LastResort` (a box for
every codepoint). Take the options from the font set that rendered the SVG
instead. `FontSet::usvg_options` needs the `png` or `scene` feature (`png`
is on by default). Use the re-exported `mermaidrs::usvg` rather than a
`usvg` you pin yourself, so the options type is the one the set returns:

```rust
use std::sync::Arc;

use mermaidrs::text::FontSet;
use mermaidrs::{RenderOptions, render_with_options, usvg};

fn main() -> anyhow::Result<()> {
    let fonts = FontSet::default_set();
    let options = RenderOptions::default().with_fonts(Arc::clone(&fonts));
    let font_family = options.theme.font_family.clone();
    let svg = render_with_options("flowchart LR; A[\"សួស្តី\"]-->B", options)?;
    let opt = fonts.usvg_options(&font_family);
    let tree = usvg::Tree::from_str(&svg, &opt)?;
    println!("{:?}", tree.size());
    Ok(())
}
```

`FontSet::usvg_options(self: &Arc<Self>, font_family)` returns options whose
font database is the set's own, which skip placeholder faces when selecting
a font, and which resolve a char the span's font lacks with the same steps
layout used. Pass the same theme `font-family` list the render used.
Fallback resolves only over the set's own faces; fonts you add to the
returned options with `fontdb_mut` are used only where a `font-family` names
them. Built-in PNG output (`mmdr -e png`) already does
this.

## Platforms

System fonts and the on-disk metric cache are compiled out on
`wasm32`, so there `FontSet` holds only the bundled and added fonts. Add
fonts with `FontSetBuilder::add_font_data`.

## Reviewing line breaks by eye

`scripts/contact_sheet.py` renders every fixture of one language to PNG with
`mmdr` at its default fonts, and writes `index.html` with each picture next
to its source:

```bash
cargo build --profile release-fast -p mmdr
python3 scripts/contact_sheet.py --lang km --out /tmp/contact-km
```

`--lang` is a directory under `tests/i18n/fixtures/` (`km`, `km-en`, `ja`,
`zh`, `ko`, `th`). `--mmdr PATH` picks another binary. Exit code 2 means the
binary is missing or a fixture failed to render (the fixture is named on
stderr).
