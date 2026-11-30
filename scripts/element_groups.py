#!/usr/bin/env python3
"""Strip the element wrappers `<g ... data-mmdr-kind=...>...</g>` from an SVG.

M3a wraps every drawn element in a `<g>` that carries a stable id and a
`data-mmdr-kind` attribute, and promises that this is the ONLY change to the
output. `strip` removes exactly those wrappers (the open tag and its matching
`</g>`) so the result can be compared byte for byte with the SVG from before
the wrappers existed.

The scan is a tag stack over the raw text, not an XML round trip, so every
other byte is kept: whitespace, attribute order, entities, numbers. `<g>`
tags are recognised by name (`<g` followed by whitespace, `>` or `/`); a
wrapper is a `<g>` that has an attribute named exactly `data-mmdr-kind`
(attribute values are skipped, so `>` or that name inside a quoted value does
not count). Comments, CDATA sections and processing instructions are not
scanned. A `</g>` with no open `<g>` and a wrapper that is never closed are
left untouched, so a broken SVG still differs from its base.

`tests/element_groups_vectors.txt` holds the shared test vectors; the Rust
port is `tests/common/element_groups.rs`.

`strip_css_hooks` removes the other two things the CSS work adds and nothing
else: every ` class="..."` attribute, and every ` style="..."` attribute whose
value contains `!important` (the copy of a user style that outranks CSS).
Both sides of a comparison go through it, so a class the base already had is
removed from both. Only text inside a tag (`<name ...>`) is touched; the two
attributes must be written with double quotes and one leading space, as the
renderer writes them. Comments are not skipped: a tag written inside one is
stripped like any other, on both sides alike. `tests/css_hooks_vectors.txt` holds its vectors.

Usage: python3 scripts/element_groups.py < in.svg > out.svg
"""

from __future__ import annotations

import argparse
import re
import sys
from collections import Counter

WRAPPER_ATTR = "data-mmdr-kind"
_SPACE = " \t\r\n\f"
_G_DELIMS = _SPACE + ">/"
_SKIPPED = (("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>"))


def _parse_g_open(svg: str, i: int) -> tuple[int, bool, bool] | None:
    """Parse the `<g ...>` tag at `i`: `(end, is_wrapper, self_closing)`.

    `end` is the index after the closing `>`; None if the tag is malformed.
    """
    n = len(svg)
    j = i + 2
    is_wrapper = False
    while j < n:
        c = svg[j]
        if c in _SPACE:
            j += 1
        elif c == ">":
            return j + 1, is_wrapper, False
        elif c == "/" and svg.startswith("/>", j):
            return j + 2, is_wrapper, True
        else:
            start = j
            while j < n and svg[j] not in _SPACE and svg[j] not in "=>/":
                j += 1
            name = svg[start:j]
            if j == start:
                j += 1  # a stray `/`: step over it
                continue
            while j < n and svg[j] in _SPACE:
                j += 1
            if j < n and svg[j] == "=":
                if name == WRAPPER_ATTR:
                    is_wrapper = True
                j += 1
                while j < n and svg[j] in _SPACE:
                    j += 1
                if j < n and svg[j] in "\"'":
                    close = svg.find(svg[j], j + 1)
                    if close < 0:
                        return None
                    j = close + 1
                else:
                    while j < n and svg[j] not in _SPACE and svg[j] != ">":
                        j += 1
    return None


def _g_close_end(svg: str, i: int) -> int | None:
    """The index after `</g >` if the tag at `i` closes a `<g>`, else None."""
    j = i + 3
    while j < len(svg) and svg[j] in _SPACE:
        j += 1
    if j < len(svg) and svg[j] == ">":
        return j + 1
    return None


def strip(svg: str) -> str:
    """`svg` without its element wrappers; every other byte is unchanged."""
    removed: list[tuple[int, int]] = []
    stack: list[tuple[int, int] | None] = []  # a wrapper's open-tag span, else None
    i = 0
    while True:
        i = svg.find("<", i)
        if i < 0:
            break
        skipped = next((p for p in _SKIPPED if svg.startswith(p[0], i)), None)
        if skipped is not None:
            end = svg.find(skipped[1], i + len(skipped[0]))
            if end < 0:
                break
            i = end + len(skipped[1])
        elif svg.startswith("</g", i) and (end := _g_close_end(svg, i)) is not None:
            if stack:
                open_span = stack.pop()
                if open_span is not None:
                    removed += [open_span, (i, end)]
            i = end
        elif svg.startswith("<g", i) and svg[i + 2 : i + 3] and svg[i + 2] in _G_DELIMS:
            parsed = _parse_g_open(svg, i)
            if parsed is None:
                i += 1
                continue
            end, is_wrapper, self_closing = parsed
            if self_closing:
                if is_wrapper:
                    removed.append((i, end))
            else:
                stack.append((i, end) if is_wrapper else None)
            i = end
        else:
            i += 1
    out, pos = [], 0
    for start, end in sorted(removed):
        out.append(svg[pos:start])
        pos = end
    out.append(svg[pos:])
    return "".join(out)


def strip_bytes(data: bytes) -> bytes:
    """`strip` on bytes; bytes that are not UTF-8 survive unchanged."""
    return strip(data.decode("utf-8", errors="surrogateescape")).encode(
        "utf-8", errors="surrogateescape"
    )


_TAG = re.compile(r"<[A-Za-z][^<>]*>")
_CLASS = re.compile(r' class="([^"]*)"')
_IMPORTANT_STYLE = re.compile(r' style="[^"]*!important[^"]*"')


def strip_css_hooks(svg: str) -> str:
    """`svg` without `class` attributes and `!important` style attributes."""
    return _TAG.sub(lambda m: _IMPORTANT_STYLE.sub("", _CLASS.sub("", m.group(0))), svg)


def strip_css_hooks_bytes(data: bytes) -> bytes:
    """`strip_css_hooks` on bytes; bytes that are not UTF-8 survive unchanged."""
    return strip_css_hooks(data.decode("utf-8", errors="surrogateescape")).encode(
        "utf-8", errors="surrogateescape"
    )


def class_tokens(svg: str) -> Counter[str]:
    """How often each class token occurs in the `class` attributes of `svg`."""
    tokens: Counter[str] = Counter()
    for tag in _TAG.finditer(svg):
        for value in _CLASS.findall(tag.group(0)):
            tokens.update(value.split())
    return tokens


def main() -> int:
    argparse.ArgumentParser(description=__doc__.split("\n\n")[0]).parse_args()
    sys.stdout.buffer.write(strip_bytes(sys.stdin.buffer.read()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
