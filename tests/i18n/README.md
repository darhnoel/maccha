# i18n fixtures

Mermaid diagrams with non-Latin labels, used to test font fallback, shaping and
line breaking. Each language has the same six diagrams: `flowchart`,
`sequence`, `class`, `state`, `mindmap` and `pie`. Identifiers stay ASCII;
every visible label is in the target language.

These files are deliberately **not** in the SVG snapshot corpus. Their output
is expected to change when the text pipeline is rebuilt (milestone M2), and the
M2 i18n suite asserts on them directly. No fixture contains U+200B ZERO WIDTH
SPACE: they test the line breaker's own word boundaries, not the author override.

| Set | What it exercises | Source | Review |
|---|---|---|---|
| `ja` | Kinsoku: `？` placed where a per-character wrap would start a line with it, `。` `、` `「」`, small kana (`ッ`, `ャ`), long vowel `ー` | Drafted by Claude | Not reviewed by a native reader |
| `km` | Coeng subscript clusters (U+17D2), vowels above and below the base (`ិ ី ុ ូ ើ ៀ`), Khmer digits (`២ ៣ ៤ ៥`), long labels with no spaces between words | Drafted by Claude | Draft – awaiting owner review |
| `km-en` | Khmer and English mixed in one label (font fallback per run) | Drafted by Claude | Draft – awaiting owner review |
| `zh` | Simplified Chinese with `，` `。` `？` `“”` | Drafted by Claude | Not reviewed by a native reader |
| `ko` | Hangul with spaces between words | Drafted by Claude | Not reviewed by a native reader |
| `th` | Thai with no spaces between words, tone marks above the base | Drafted by Claude | Not reviewed by a native reader |
