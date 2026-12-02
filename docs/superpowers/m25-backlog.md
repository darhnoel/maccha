# M2.5 backlog: output-changing layout fixes

These defects came out of the Khmer visual audit in M2 (task 13, class C6). They
also appear in ASCII diagrams, so fixing them changes ASCII snapshots, which M2
forbids (G8). They wait for M2.5's output-changing step. Row numbers are the
audit's (`.superpowers/sdd/2026-11-29-m2-text/task-13-audit.md`).

| # | Diagram | Defect | Root cause (file:line at audit time) | Proposed fix |
|---|---|---|---|---|
| 10 ✅ | c4 | A multi-line ASCII title is centred on its `y` and grows upward over the `<<system>>` stereotype line. (Non-ASCII labels are already drawn top-anchored at their ink pitch since M2 task 13.) | `src/render/c4.rs` `c4_text_svg`: `dy = idx × fs − fs·(n−1)/2` | Anchor the first line under the type line, as layout reserves it (`dy = idx × line height`). |
| 17 ✅ | gantt | A task label that does not fit in its bar is drawn in the task-label column at the left, far from its bar. Upstream Mermaid draws it beside the bar. | `src/render/gantt.rs` (`layout.task_label_x`); column sizing in `src/layout/gantt.rs` | Draw an outside label right of its bar (left of it near the chart's end), as Mermaid does, and drop the label column. |
| 19 ✅ | sankey | The bottom node and its links run past the canvas bottom; the right-hand nodes touch the canvas edge. | `src/layout/sankey.rs` extents | Include every node and link in the canvas extents, with a margin. |
| 20 ✅ | quadrant | A point label crosses the quadrant divider line. | point-label placement in `src/render/quadrant.rs` | Place the label on the side of its point away from the nearest divider, or nudge it inside its quadrant. |
| 21 ✅ | state | The final-state circle overlaps the corner of the state box before it. | state layout, end-node placement | Give end nodes the same rank spacing as other nodes. |
| 22 ✅ | treemap | `ប្រាក់ខែបុគ្គលិក: 60` (salaries) is drawn as a container holding the 25/15 leaves instead of as their sibling. | treemap parse/layout of same-indent siblings | Treat a same-indent line with a value as a sibling leaf. |
| 23 | journey | The second section is drawn as a lower "staircase" band far to the right, leaving a large empty area. | `src/layout/journey.rs` | Lay sections out in one row, as Mermaid does. |
| 24 ✅ (messages; notes still wrap at 14 characters) | sequence, zenuml | Message and note text wraps into 3–5 narrow lines although the diagram has room. | sequence message wrap width (actor gap) | Wrap messages to the span between their actors (at least a minimum width) and widen the actor gap for long messages. |
| 25 ✅ | c4 | A relation label floats away from its arrow (above or below a box). | C4 relation label placement, `src/layout/c4.rs` (~`:999`) | Put the label at the arrow's midpoint, offset perpendicular to it. |
| 26 ✅ | gitgraph | A rotated commit label starts on top of its commit dot and the branch line. | `src/render/gitgraph.rs` label anchor | Start the rotated label below the dot, clear of the branch line. |
| 27 | packet | Packets are drawn as flowchart-style boxes joined by lines, not as a bit-field grid. | packet layout | Implement the bit-field grid layout (rows of 32 bits). |

## Also noted in task 13 (not C6)

- ICU's Khmer dictionary still mis-segments some contexts, and M2 only
  refuses breaks it can check locally (a lone final consonant starting a
  line, a bare `អ` the dictionary joins forward). `km/block.mmd` still wraps
  `…អតិថិជនតា | មទូរស័ព្ទ` (for `…អតិថិជន តាម ទូរស័ព្ទ`): the dictionary
  reads `ជនតា` as a word in every window that starts at its own segment.
  Fixing it needs better segmentation (a dictionary update, or a
  syllable-aware segmenter validated on a Khmer corpus). U+200B is the
  manual fix.
- Gantt keeps a non-ASCII task label on one line (a row holds one line), so a
  very long label widens the label column. Per-row heights for wrapped labels
  would be an output-changing redesign.
- The i18n ink gate skips rotated text (gitgraph commit labels): an
  axis-aligned box of rotated ink is not its ink.
