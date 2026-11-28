# i18n fixtures

Mermaid diagrams with non-Latin labels, used to test font fallback, shaping and
line breaking. Each language has the same six diagrams: `flowchart`,
`sequence`, `class`, `state`, `mindmap` and `pie`. `km` also has the other 17
diagram types (`er`, `journey`, `timeline`, `gantt`, `requirement`, `gitgraph`,
`c4`, `sankey`, `quadrant`, `zenuml`, `block`, `packet`, `kanban`,
`architecture`, `radar`, `treemap`, `xychart`), so it covers all 23. Identifiers
stay ASCII; every visible label is in the target language. Where the grammar
makes a name visible (ER entities and attributes, ZenUML participants, sankey
nodes, radar axes, gitGraph branches) the name itself is Khmer. Numbers the
grammar parses (pie and xychart values, gantt dates, packet bit ranges) stay
ASCII.

These files are deliberately **not** in the SVG snapshot corpus. Their output
is expected to change when the text pipeline is rebuilt (milestone M2), and the
M2 i18n suite asserts on them directly. No fixture contains U+200B ZERO WIDTH
SPACE: they test the line breaker's own word boundaries, not the author override.

| Set | What it exercises | Source | Review |
|---|---|---|---|
| `ja` | Kinsoku: `？` placed where a per-character wrap would start a line with it, `。` `、` `「」`, small kana (`ッ`, `ャ`), long vowel `ー` | Drafted by Claude | Not reviewed by a native reader |
| `km` | Coeng subscript clusters (U+17D2), vowels above and below the base (`ិ ី ុ ូ ើ ៀ`), Khmer digits (`២ ៣ ៤ ៥`), long labels with no spaces between words | Drafted by Claude | Reviewed by owner 2026-11-28 |
| `km` (all 23 types) | The same Khmer features in the other 17 diagram types: entity and attribute names, journey steps, timeline periods in Khmer digits (`២០២៤`), gantt tasks, requirement text, commit ids and branch names, C4 elements, sankey nodes, quadrant and radar axes, kanban cards, architecture services, treemap and xychart labels | Drafted by Claude | Pending owner review (M2 contact sheet) |
| `km-en` | Khmer and English mixed in one label (font fallback per run) | Drafted by Claude | Reviewed by owner 2026-11-28 |
| `zh` | Simplified Chinese with `，` `。` `？` `“”` | Drafted by Claude | Not reviewed by a native reader |
| `ko` | Hangul with spaces between words | Drafted by Claude | Not reviewed by a native reader |
| `th` | Thai with no spaces between words, tone marks above the base | Drafted by Claude | Not reviewed by a native reader |
