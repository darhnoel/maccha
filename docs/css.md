# CSS classes

maccha writes the class names mermaid.js 11 writes, so CSS made for a mermaid.js diagram finds the same elements in a maccha diagram.

This page is the contract: the table lists every class maccha writes and the element that carries it. The renderers write what the table says.

## Where the names come from

`tests/css/mermaid-11.16.0-classes.txt` records what mermaid.js 11.16.0 (driven by mermaid-cli 11.12.0) writes for the sources in `tests/css/mermaid/`. The file is named after the library version. Regenerate it with:

```sh
python3 scripts/mermaid_classes.py --mmdc node_modules/.bin/mmdc
```

## Rules

- **Same role, same class.** A mermaid.js class is written when our SVG has an element with the same role. It goes on that element. When mermaid's element is the group around a shape and its label, it goes on our wrapper `<g>` (the `<g data-mmdr-kind="…">` around each drawn element).
- **No element exists only to carry a class.** Mermaid's layer groups (`root`, `nodes`, `edgePaths`, `edgeLabels`, `clusters`) are not written.
- **Names are copied, not invented.** Tokens come verbatim from the inventory file. A repeated token is written once. `undefined` and `__APA__` are mermaid.js bugs and are never written.
- **Numbered names need two sources.** A token such as `section-0` or `task1` is written only when its numbering rule is confirmed by a second source in `tests/css/mermaid/`. Otherwise it is left out, and the table says so.
- **Existing classes stay.** A class maccha wrote before this page existed keeps its place; new names follow it.
- **User class names are checked.** A `classDef` name is written only if it matches `[A-Za-z_][A-Za-z0-9_-]*`.

For any diagram type, every drawn element can also be selected without a mermaid.js class: `[data-mmdr-kind="node"]`, `"edge"`, `"edge_label"`, `"cluster"`, `"label"`.

To select one element, use its ID attribute: `[data-mmdr-id="A"]` for node `A`, `[data-mmdr-id="A->B"]` for the edge from `A` to `B`. Do not use `#id` selectors: the `id` attribute escapes characters as `.HH`, which CSS reads as a class.

## Classes

| Diagram | Our element | Classes |
|---|---|---|
