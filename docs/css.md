# CSS

A maccha SVG can be styled with CSS, in two ways:

- **Your own stylesheet.** Elements carry the class names mermaid.js 11 writes (`node`, `cluster`, `edgeLabel`, `flowchart-link`, …), so CSS written for a mermaid.js diagram finds the same elements here.
- **`themeCSS`.** CSS you pass to the renderer is written into the SVG as a `<style>` block, as in mermaid.js. It then travels with the file and also applies to PNG output.

This page is the contract for both: how CSS is passed and scoped, which styles win, and the table of every class maccha writes.

## Passing CSS: `themeCSS`

| From | How |
|---|---|
| Config file (`mmdr -c config.json`) | `{"themeCSS": ".node rect { fill: #222 }"}` |
| Python | `render_svg(src, config={"themeCSS": ".node rect { fill: #222 }"})`, and the same for `render_png` |
| Rust | `options.theme.theme_css = Some(css)` on `RenderOptions` |
| The diagram itself | `%%{init: {"themeCSS": ".node rect { fill: #222 }"}}%%` |

The CSS is the first child of the `<svg>`:

```xml
<svg … class="flowchart mmdr-css-1a2b3c4d"><style>.mmdr-css-1a2b3c4d .node rect { fill: #222 }</style>…
```

**It is scoped to the diagram.** Every selector gets the prefix `.mmdr-css-<hash> `, and the root `<svg>` carries that class. Two diagrams inlined in one HTML page do not style each other, and the page's own elements are not touched. The hash is taken from the CSS text, so the same CSS always gives the same output. `@media`, `@supports`, `@container`, `@layer`, `@scope` and `@starting-style` blocks are scoped inside; `@keyframes` and other at-rules are copied as they are, and their names (a keyframes name, a custom property) are shared with the page. Write selectors relative to the diagram: `.node rect`. A selector that names the root itself (`svg .node`, `:root`, `.flowchart .node`) matches nothing, because the prefix already stands for the root.

**CSS in a diagram's `%%{init}%%` directive is checked.** The diagram source may come from someone other than the person running the renderer, so its CSS is used only when it cannot load anything or break out of the `<style>` element. It is dropped, and the diagram renders without it, when it has any of:

- `<`, `>` or a backslash (so the child combinator `a > b` is not available there; use the descendant form `a b`);
- `url(`, `src(`, `image(` or `image-set(`;
- an at-rule other than `@media`, `@supports`, `@container`, `@layer` and `@keyframes`;
- a selector that starts with `+` or `~`;
- a control character, or unbalanced braces.

CSS from a config file, Python or Rust is yours and is not restricted. Two things still apply to it: unbalanced braces are an error when the config is loaded (a `Theme` built in Rust with such CSS is rendered without the `<style>` block), and a selector that starts with `+` or `~` is rewritten to match nothing, because it would select the page elements next to the diagram. A directive's CSS replaces the configured CSS.

## Which style wins

From weakest to strongest:

1. **The theme.** Colours are written as attributes (`fill="#ECECFF"`), which any CSS rule outranks.
2. **CSS**, yours or `themeCSS`.
3. **Styles written in the diagram** (`classDef`, `style`, `linkStyle`); see below.

## Styles written in the diagram win

A colour or stroke set in the diagram source with `classDef`, `class`, `:::`, `style` or `linkStyle` outranks any stylesheet, as it does in mermaid.js. The element carries the value twice: as the usual attribute, and in a `style` attribute marked `!important`:

```xml
<rect … fill="#f96" stroke="#333" class="basic label-container" style="fill:#f96 !important;stroke:#333 !important"/>
```

Only the properties the source set are listed. Theme colours are never marked, so a stylesheet can change them.

This applies to the node shape, the node label, the edge path with its arrowheads, the edge label and the cluster frame and title of flowchart, class, block, kanban, mindmap and packet diagrams, and to nodes and edges of state diagrams. It does not yet apply to ER entities, to composite states, or to the diagram types with a renderer of their own (requirement, C4, architecture and the charts): there a stylesheet rule can override a style written in the source.

## What CSS cannot do

- **It does not change the layout.** Text is measured before any CSS exists, so `font-size`, `font-family`, `padding` or `stroke-width` in CSS change how things are drawn, not how much room they get. Set fonts and sizes with `themeVariables` (`fontFamily`, `fontSize`), which do re-layout.
- **Text colour is `fill`, not `color`.** Labels are SVG `<text>`: write `.nodeLabel { fill: #fff }`.
- **PNG output supports less CSS than a browser.** Class, type, attribute and descendant selectors and the common paint properties work. `:hover`, `:not()` and animations do not; a rule the PNG renderer cannot read is skipped and the rest still applies.
- **The error page** is not styled.

## Where the class names come from

`tests/css/mermaid-11.16.0-classes.txt` records what mermaid.js 11.16.0 (driven by mermaid-cli 11.12.0) writes for the sources in `tests/css/mermaid/`. The file is named after the library version. Regenerate it with:

```sh
python3 scripts/mermaid_classes.py --mmdc node_modules/.bin/mmdc
```

## Rules

- **Same role, same class.** A mermaid.js class is written when our SVG has an element with the same role. It goes on that element. When mermaid's element is the group around a shape and its label, it goes on our wrapper `<g>` (the `<g data-mmdr-kind="…">` around each drawn element; see [element IDs](elements.md)).
- **No element exists only to carry a class.** Mermaid's layer groups (`root`, `nodes`, `edgePaths`, `edgeLabels`, `clusters`) are not written.
- **Names are copied, not invented.** Tokens come verbatim from the inventory file. A repeated token is written once. `undefined` and `__APA__` are mermaid.js bugs and are never written.
- **Numbered names need two sources.** A token such as `section-0` or `task1` is written only when its numbering rule is confirmed by a second source in `tests/css/mermaid/`. Otherwise it is left out, and the table says so.
- **Existing classes stay.** A class maccha wrote before this page existed keeps its place; new names follow it.
- **User class names are checked.** A `classDef` name is written only if it matches `[A-Za-z_][A-Za-z0-9_-]*`.

For any diagram type, every drawn element can also be selected without a mermaid.js class: `[data-mmdr-kind="node"]`, `"edge"`, `"edge_label"`, `"cluster"`, `"label"`.

To select one element, use its ID attribute (see [element IDs](elements.md)): `[data-mmdr-id="A"]` for node `A`, `[data-mmdr-id="A->B"]` for the edge from `A` to `B`. Do not use `#id` selectors: the `id` attribute escapes characters as `.HH`, which CSS reads as a class.

## Classes

| Diagram | Our element | Classes |
|---|---|---|
| flowchart | root `<svg>` | `flowchart` |
| flowchart | node wrapper `<g>` | `node default`, then each classDef name given to the node, in the order given |
| flowchart | node shape `<rect>` (rectangle, rounded, stadium) | `basic label-container` |
| flowchart | node shape `<polygon>` (every other shape, whatever its element) | `label-container` |
| flowchart | node label `<text>` | `nodeLabel` |
| flowchart | cluster wrapper `<g>` | `cluster` |
| flowchart | cluster title `<text>` | `cluster-label` |
| flowchart | edge `<path>` | `edgePath edge-thickness-normal edge-pattern-solid flowchart-link`; `edge-thickness-thick` for `==>`; `edge-pattern-dotted` for `-.->` |
| flowchart | edge label wrapper `<g>` | `edgeLabel` |
| flowchart | arrow `<marker>` | `marker flowchart-v2` |
| flowchart | arrow shape `<path>` in the marker | `arrowMarkerPath` |
| class | root `<svg>` | `classDiagram` |
| class | node wrapper `<g>` | `node default` |
| class | class box `<rect>` | `basic label-container` |
| class | node label `<text>` | `nodeLabel` |
| class | edge `<path>` | `edgePath edge-thickness-normal edge-pattern-solid relation`; `edge-pattern-dotted` for dotted relations |
| class | edge label wrapper `<g>` | `edgeLabel` |
| class | arrow `<marker>` | `marker class` |
| state | root `<svg>` | `statediagram` |
| state | state wrapper `<g>` | `node statediagram-state` |
| state | start and end wrapper `<g>` | `node default` |
| state | state box `<rect>` | `basic label-container` |
| state | start `<circle>` | `state-start` |
| state | composite state wrapper `<g>` | `statediagram-state statediagram-cluster` |
| state | composite state title `<text>` | `cluster-label` |
| state | note wrapper `<g>` | `node statediagram-note` |
| state | node label `<text>` | `nodeLabel` |
| state | edge `<path>` | `edgePath edge-thickness-normal edge-pattern-solid transition` |
| state | edge label wrapper `<g>` | `edgeLabel` |
| er | root `<svg>` | `erDiagram` |
| er | node wrapper `<g>` | `node default` |
| er | entity text `<text>` | `nodeLabel` |
| er | edge `<path>` | `edgePath edge-thickness-normal edge-pattern-solid relationshipLine` |
| er | edge label wrapper `<g>` | `edgeLabel` |
| er | arrow `<marker>` | `marker er` |
| block | node wrapper `<g>` | `node default flowchart-label` |
| block | node shape `<rect>` | `basic label-container` |
| block | node label `<text>` | `nodeLabel` |
| block | edge `<path>` | `edgePath edge-thickness-normal edge-pattern-solid flowchart-link` |
| block | arrow `<marker>` | `marker block` |
| block | arrow shape `<path>` in the marker | `arrowMarkerPath` |
| kanban | column wrapper `<g>` | `cluster` |
| kanban | column title `<text>` | `cluster-label` |
| kanban | card wrapper `<g>` | `node` |
| kanban | card `<rect>` | `basic label-container` |
| kanban | card label `<text>` | `nodeLabel` |
| mindmap | root `<svg>` | `mindmapDiagram` |
| mindmap | node wrapper `<g>` | `node mindmap-node` |
| mindmap | node shape `<circle>` | `basic label-container` |
| mindmap | node shape `<path>` (the default shape) | `node-bkg` |
| mindmap | node label `<text>` | `nodeLabel` |
| mindmap | edge `<path>` | `edgePath edge-thickness-normal edge-pattern-solid edge` |
| mindmap | arrow `<marker>` | `marker mindmap` |
| packet | field `<rect>` | `packetBlock` |
| packet | field label `<text>` | `packetLabel` |
| treemap | (every element) | none |
| sequence | actor box at the top `<rect>` | `actor actor-top` |
| sequence | actor box at the bottom `<rect>` | `actor actor-bottom` |
| sequence | actor name `<text>` | `actor actor-box` |
| sequence | lifeline `<line>` | `actor-line` |
| sequence | message line `<path>` | `edgePath messageLine0`; `messageLine1` when dotted |
| sequence | message text `<text>` | `messageText` |
| sequence | note box `<path>` | `note` |
| sequence | note text `<text>` | `noteText` |
| sequence | frame border `<rect>` | `loopLine` |
| sequence | frame divider `<line>` | `loopLine` |
| sequence | frame keyword box `<polygon>` | `labelBox` |
| sequence | frame keyword `<text>` | `labelText` |
| sequence | frame title `<text>` | `loopText` |
| pie | slice `<path>` | `pieCircle` |
| pie | slice label `<text>` | `slice` |
| pie | legend entry wrapper `<g>` | `legend` |
| pie | title `<text>` | `pieTitleText` |
| pie | outer `<circle>` | `pieOuterCircle` |
| quadrant | point wrapper `<g>` | `data-point` |
| quadrant | title wrapper `<g>` | `title` |
| radar | grid ring `<circle>` (a `<path>` for a polygon grid) | `radarGraticule` |
| radar | axis `<line>` | `radarAxisLine` |
| radar | axis label `<text>` | `radarAxisLabel` |
| radar | curve `<path>` | `radarCurve-0`, numbered by the curve's place in the source, from 0 |
| radar | legend box `<rect>` | `radarLegendBox-0`, numbered like its curve |
| radar | legend `<text>` | `radarLegendText` |
| radar | title `<text>` | `radarTitle` |
| xychart | bar wrapper `<g>` | `bar-plot-0`, numbered by the series' place among all series, from 0 |
| xychart | line wrapper `<g>` | `line-plot-1`, numbered the same way |
| xychart | plot area `<g>` | `plot` |
| xychart | title wrapper `<g>` | `chart-title` |
| gantt | task bar `<rect>` (a `<polygon>` for a milestone) | `task` |
| gantt | task label inside its bar `<text>` | `taskText` |
| gantt | section band `<rect>` | `section` |
| gantt | section title `<text>` | `sectionTitle` |
| gantt | title `<text>` | `titleText` |
| timeline | period wrapper `<g>` | `taskWrapper` |
| timeline | event wrapper `<g>` | `eventWrapper` |
| journey | task box `<rect>` | `task` |
| journey | task label `<text>` | `task` |
| journey | section box `<rect>` | `journey-section` |
| journey | section title `<text>` | `journey-section` |
| journey | actor `<circle>`, in the legend and on each task | `actor-0`, numbered by the actor's place in the legend, from 0 |
| journey | legend `<text>` | `legend` |
| gitgraph | commit `<circle>` | `commit` |
| gitgraph | commit label `<text>` | `commit-label` |
| gitgraph | commit label background `<rect>` | `commit-label-bkg` |
| gitgraph | branch line `<line>` | `branch` |
| gitgraph | branch label background `<rect>` | `branchLabelBkg` |
| gitgraph | link between commits `<path>` | `arrow` |
| gitgraph | group of all bullets, labels or links `<g>` | `commit-bullets`; `commit-labels`; `commit-arrows` |
| c4 | shape `<g>` | `person-man` |
| architecture | service `<g>` | `architecture-service` |
| architecture | edge `<path>` | `edge` |
| architecture | group of all edges, services or groups `<g>` | `architecture-edges`; `architecture-services`; `architecture-groups` |
| requirement | root `<svg>` | `requirementDiagram` |
| requirement | node wrapper `<g>` | `node default` |
| requirement | relation `<path>` | `relationshipLine` |
| requirement | relation label `<g>` | `edgeLabel` |
| sankey | node `<g>` | `node` |
| sankey | link `<g>` | `link` |
| sankey | group of all nodes, links or labels `<g>` | `nodes`; `links`; `node-labels` |

### Left out, and why

- **Class names on other diagram types' nodes.** `classDef` names are written on flowchart nodes only; that is the one case recorded in the inventory.
- **Numbered names:** `section-N`, `section-edge-N`, `edge-depth-N` and `node-N` (mindmap), `section-N` (kanban), `leafNx` and `sectionN` (treemap), `LS-…`/`LE-…` (block edges). Their numbering rules are not confirmed.
- **Marker types:** `aggregation`, `composition`, `dependency`, `extension`, `lollipop` (class) and `onlyOne`, `zeroOrOne`, `oneOrMore`, `zeroOrMore` (er). Our markers are shared by colour, not one per type.
- **State diagrams:** the end state has no class of its own in mermaid.js. The composite state's `outer` and `inner` rectangles and `note-edge` are left out: we draw those parts differently.
- **ER:** the entity box, attribute rows and their labels (`outer-path`, `row-rect-odd`, `label attribute-name`, …).
- **Class diagrams:** `divider`, `label-group`, `members-group`, `methods-group`, `annotation-group`.
- **Treemap:** mermaid.js nests sections and leaves in groups our renderer does not draw, and its root class is `flowchart`, which would be wrong for us to copy.
- **Packet:** `packetByte` (we draw no bit numbers) and `packetTitle`.
- **Sequence diagrams:** `activation0` (numbered by nesting depth; one source only), `actor-man` (we draw actors as boxes), `sectionTitle`, and the `200` mermaid.js writes after `actor-line`. A `box` group has no class in mermaid.js. ZenUML is drawn as a sequence diagram and carries the same classes.
- **Charts:** the groups mermaid.js nests charts in and we do not draw (`main`, `quadrants`, `data-points`, `labels`, `border`, `left-axis`, `bottom-axis`, `ticks`, `axis-line`, `background`). In an XY chart the class is on each bar's own group, so `.bar-plot-0 rect` selects the same bars as in mermaid.js.
- **Gantt:** the numbered names (`section0`, `task1`, `taskText0`, `active0`, `done0`, `sectionTitle0`), `milestone`, the `width-…` tokens, `taskTextOutsideRight` (a label beside its bar has no class) and the axis groups (`grid`, `tick`, `today`, `domain`).
- **Timeline:** `timeline-node`, `node-bkg`, `node-line-N`, `lineWrapper` and the `section-N` names; mermaid.js draws each card as a nested group we do not have.
- **Journey:** `section-type-N` and `task-type-N`, the face (`face`, `mouth`) and `task-line`: we draw a score circle, not a face.
- **Gitgraph:** the numbered names (`commit0`, `branch0`, `arrow0`, `label0`, `branch-label0`), the commit ID mermaid.js writes as a class, `commit-merge`, and the `branchLabel` and `label` groups we do not draw.
- **C4:** mermaid.js writes one class, `person-man`, and only on a person; ours has been on every shape since before this page (existing classes stay).
- **Architecture:** `node-bkg`, `background`, `arrow` and the text spans.
- **Requirement:** `basic label-container`, `divider`, and the `edge-thickness-…` and `edge-pattern-…` names (the pattern depends on the relation type and one type is recorded).
- **The error page** keeps its own `error-icon` and `error-text` and has no root class.
- **Edges of kanban and packet** keep `edgePath` only; mermaid.js draws no edges there.
