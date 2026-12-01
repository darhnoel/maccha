# Element IDs

Every element maccha draws is wrapped in an SVG `<g>` that says what it is and which part of the diagram source it came from. A script, a stylesheet or an editor can then find "node `B`" or "the edge from `A` to `B`" without guessing from coordinates.

This page is the contract. For the class names on the same elements, see [CSS](css.md).

## The wrapper

```xml
<g id="mmdr-edge-A-.3EB" data-mmdr-id="A-&gt;B" data-mmdr-kind="edge"
   data-mmdr-source="A" data-mmdr-target="B" data-index="0">…</g>
```

It is written on one line, with the attributes in this order:

| Attribute | Value |
|---|---|
| `id` | `mmdr-<kind>-<escaped ID>`. Unique within the SVG. Two diagrams inlined in one page can repeat an `id`; select within each `<svg>`. |
| `data-mmdr-id` | The element's ID, as written in the source. **Use this one to find an element.** |
| `data-mmdr-kind` | `node`, `edge`, `edge_label`, `cluster`, `label` or `decoration`. |
| `data-mmdr-source`, `data-mmdr-target` | On an edge: the IDs of the nodes it joins. |
| `data-mmdr-parent` | On a node or cluster: the ID of the nearest drawn cluster around it, when there is one. |
| `data-index` | On an edge: its position among the diagram's edges, from 0. This is the number in the older `id="edge-0"`, which is still written on the path inside. |
| `class` | The mermaid.js class names of the group, when it has any. See [CSS](css.md). |

A wrapper only surrounds what was drawn before wrappers existed. It adds no geometry, and removing every wrapper gives back the old SVG.

**Clusters do not contain their members.** A cluster's wrapper holds its frame and title. Its nodes are separate wrappers that name it in `data-mmdr-parent`.

### Selecting an element

```css
[data-mmdr-id="B"] rect { stroke: red }          /* node B */
[data-mmdr-kind="edge"][data-mmdr-source="A"] path { stroke: red }  /* edges leaving A */
```

Do not select by `#id` in CSS. The `id` attribute escapes every character outside `A–Z a–z 0–9 _ -` as `.HH` (the UTF-8 bytes in uppercase hex, so `>` is `.3E` and `.` is `.2E`), and CSS reads the dots as class selectors. `document.getElementById("mmdr-edge-A-.3EB")` works.

## How IDs are chosen

- **A node's ID is its Mermaid ID:** `B` in `B[Text]`. Where the diagram type has no IDs (a pie slice, a mindmap item, a gantt task without one), it is the label.
- **An edge's ID is `A->B`**, from its source and target IDs. If the source gives the edge an ID (`A e1@--> B`, Mermaid 11), that ID is used instead.
- **Duplicates get a number.** The first has no suffix, the second is `#1`, the third `#2`, in source order: `A->B`, `A->B#1`, `A->B#2`. The same goes for two slices or two sections with one label.
- **An edge label's ID** is its edge's ID plus `/label`, `/start-label` or `/end-label`.
- **A cluster's ID** is the subgraph's ID, or its title when it has no ID.
- **A legend entry's ID** is the ID of what it describes plus `/legend`. A diagram's title is `title`. A note is `note/0`, `note/1`, … in source order.

Details that follow mermaid.js:

- In `A & B e1@--> C`, only the edge from the last source to the first target (`B` to `C`) takes the ID `e1`.
- A second use of the same explicit ID is ignored; that edge is named by its pair.

### IDs that move when the source changes

IDs are stable when you edit something else in the diagram: adding a node does not rename the others. Two cases are not stable, by their nature:

- **Sequence messages.** Mermaid has no message IDs, so messages are `A->B`, `A->B#1`, … in order. Inserting an earlier message between the same two participants renumbers the later ones.
- **Label IDs.** Renaming a pie slice or a mindmap item changes its ID.

### An element drawn in more than one place

Some elements are drawn in several passes: a sequence participant has a lifeline, a box at the top and a box at the bottom. Each part is its own wrapper with the **same** `data-mmdr-id`. The `id` attributes stay unique: the first is `mmdr-node-Alice`, the next `mmdr-node-Alice.2Fpart-2`, then `.2Fpart-3`. Select by `data-mmdr-id` to get them all.

## What is tagged, by diagram type

| Diagram | `node` | `edge` | `cluster` | `label` |
|---|---|---|---|---|
| flowchart | each node | each link; its labels are `edge_label` | subgraph | |
| class | each class | each relation; labels are `edge_label` | | |
| state | each state, and the start and end circles | each transition; labels are `edge_label` | composite state | note |
| ER | each entity | each relationship; labels are `edge_label` | | |
| block | each block | each link | | |
| kanban | each card | | column | |
| mindmap | each item (ID: its text) | each parent link | | |
| treemap | each item (ID: its text) | | | |
| packet | each field (ID: its text) | the link between one field and the next | | |
| sequence, ZenUML | each participant: lifeline, top box, bottom box (three parts) | each message; labels are `edge_label` | `loop`, `alt`, `opt`, `par`, … frame (ID: its title, or the keyword) | note |
| pie | each slice, and its label (two parts) | | | legend entry, title |
| quadrant | each point | | | title |
| radar | each curve | | | legend entry, title |
| XY chart | each bar and each line point: `<series>/<x>`; a line itself: `<series>` | | | title |
| sankey | each node: its box, and its label (two parts) | each flow | | |
| gantt | each task (ID: its task ID, or its label) | | section | title |
| timeline | each period, and each event | | section | title |
| journey | each task | | section | legend entry, title |
| gitgraph | each commit: its bullet, and its label (two parts) | each link from a parent commit | branch (ID: its name) | |
| C4 | each person, system, container, component | each relation, with its label inside | boundary | |
| architecture | each service and junction | each edge | group | |
| requirement | each requirement and element | each relation, with its label inside | | |
| error page | | | | |

The error page is a single `decoration` named `error`.

Notes on the table:

- **XY chart series** are named by their label, or `bar` / `line` when they have none; `<x>` is the category on the x-axis, or the position when the axis has no categories.
- **A treemap** draws nesting, not links, so its parent links have no element.
- **C4 and requirement relations** hold their label inside the edge's wrapper; there is no separate `edge_label`.
- **A gantt or journey section without a name**, and the section a journey makes up for tasks outside every section, have no wrapper.
- **Two C4 elements or two commits given the same ID** share one `data-mmdr-id`.

## What is not tagged

These are drawn but have no wrapper yet:

- backgrounds, grids, axes, tick labels and axis titles;
- arrow markers and other shared definitions (`<defs>`);
- sequence `box` groups, activation bars and autonumber badges;
- quadrant names and the quadrant grid;
- the journey baseline, the pie's outer circle;
- class namespaces and block groups, which are not drawn as frames;
- clusters that draw nothing (a state diagram's concurrent regions).

## What is checked

- `tests/element_suite.rs` renders every fixture and checks that the SVG is well-formed, that every `id` is unique, that every wrapper has one of the six kinds, and that the parts of an element are numbered in order.
- An in-crate test checks, for every fixture, that each wrapper's ID is one the ID module gave out, and that each edge is the edge at its `data-index`.
- The output with wrappers and classes removed is compared, byte for byte, with the output from before they existed.
