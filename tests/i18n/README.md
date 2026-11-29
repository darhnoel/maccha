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
| `km` | Coeng subscript clusters (U+17D2), vowels above and below the base (`ិ ី ុ ូ ើ ៀ`), Khmer digits (`២ ៣ ៤ ៥`), long labels with no spaces between words | Drafted by Claude | Reviewed by owner 2026-11-29 |
| `km` (all 23 types) | The same Khmer features in the other 17 diagram types: entity and attribute names, journey steps, timeline periods in Khmer digits (`២០២៤`), gantt tasks, requirement text, commit ids and branch names, C4 elements, sankey nodes, quadrant and radar axes, kanban cards, architecture services, treemap and xychart labels | Drafted by Claude | Reviewed by owner 2026-11-29 |
| `km-en` | Khmer and English mixed in one label (font fallback per run) | Drafted by Claude | Reviewed by owner 2026-11-29 |
| `zh` | Simplified Chinese with `，` `。` `？` `“”` | Drafted by Claude | Not reviewed by a native reader |
| `ko` | Hangul with spaces between words | Drafted by Claude | Not reviewed by a native reader |
| `th` | Thai with no spaces between words, tone marks above the base | Drafted by Claude | Not reviewed by a native reader |

## Visible ASCII in the `km` set

Some ASCII text is visible in the Khmer fixtures on purpose. None of it is a
mistake.

- **ER attribute types.** `string` and `date` in `er.mmd` are grammar keywords
  of the attribute type position, so they stay ASCII. The attribute names next
  to them are Khmer.
- **gitGraph `main`.** The parser hard-codes the default branch name `main`,
  so `gitgraph.mmd` shows `main` next to the Khmer branches and commits.
- **Requirement ids.** `req1` and `req2` in `requirement.mmd` are the
  identifiers the relationship lines refer to. The requirement text is Khmer.
- **English chrome.** The requirement renderer draws its own English labels:
  the `<<Requirement>>` stereotype, `ID:`, `Text:`, `Risk: High`,
  `Verification: Test` and the `<<satisfies>>` relationship name. The C4
  renderer draws its own English labels: the `<<person>>`, `<<system>>` and
  `<<system_db>>` stereotypes and a `[system]` tag. These come from the
  renderers, not from the fixture text.

## Known segmentation limits

ICU's Khmer dictionary breaks `តាមទូរស័ព្ទ` inside `តាម` in `km/block.mmd`: the
label wraps as `…អតិថិជនតា / មទូរស័ព្ទ`. The owner reviewed the Khmer contact
sheets on 2026-11-29 and accepted this. An author who wants the intended break
(`…អតិថិជន / តាមទូរស័ព្ទ`) can force it by typing U+200B ZERO WIDTH SPACE before
`តាម`. No custom dictionary is maintained, by design.
