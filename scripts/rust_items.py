#!/usr/bin/env python3
"""Split Rust source text into top-level items without a Rust parser.

`code_mask` blanks comments and literals so bracket counting sees only code;
`top_level_items` cuts a file into items (with their leading comments and
attributes) and keys each one by kind and name; `test_module_items` does the
same for the body of an inline `#[cfg(test)] mod tests { ... }`.

Used by scripts/check_split.py. Stdlib only.
"""
import bisect
import re
from dataclasses import dataclass

_RAW_STRING = re.compile(r'b?r(#*)"')
_HEX_CHAR = re.compile(r"x[0-9a-fA-F]{2}'")
_UNICODE_CHAR = re.compile(r"u\{[0-9a-fA-F_]{1,8}\}'")

# Declaration prefix: optional visibility, then qualifiers, then the keyword.
_DECL = re.compile(
    r"(?:pub(?:\s*\([^)]*\))?\s+)?"
    r"(?:(?:default|const|async|unsafe|extern(?:\s+\S*)?)\s+)*"
    r"(fn|struct|enum|union|trait|type|const|static|mod|impl|use|macro_rules!|extern\s+crate)"
    r"(?![\w!])"
)
_NAME = re.compile(r"\s*(?:mut\s+)?(?:r#)?(\w+)")
_MACRO_CALL = re.compile(r"((?:::)?\w+(?:::\w+)*)\s*!\s*[\(\[{]")
_MOD_TESTS = re.compile(r"\bmod\s+tests\b")
# Kinds that end at a `;` at depth 0 only (never at a closing brace).
_SEMI_KINDS = {"type", "const", "static", "use", "extern crate"}


def _scan_literals(text):
    """Return [(start, end, kind)] for comments ("comment") and literals ("string", "char")."""
    spans = []
    n = len(text)
    i = 0
    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            j = text.find("\n", i)
            j = n if j < 0 else j
            spans.append((i, j, "comment"))
            i = j
            continue
        if c == "/" and nxt == "*":
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            if depth:
                raise ValueError(f"offset {i}: unterminated block comment")
            spans.append((i, j, "comment"))
            i = j
            continue
        ident_before = i > 0 and (text[i - 1].isalnum() or text[i - 1] == "_")
        if c in "rb" and not ident_before:
            m = _RAW_STRING.match(text, i)
            if m:
                close = '"' + m.group(1)
                j = text.find(close, m.end())
                if j < 0:
                    raise ValueError(f"offset {i}: unterminated raw string")
                spans.append((i, j + len(close), "string"))
                i = j + len(close)
                continue
            if c == "b" and nxt in "\"'":
                end = _string_end(text, i + 1) if nxt == '"' else _char_end(text, i + 1)
                if end is not None:
                    spans.append((i, end, "string" if nxt == '"' else "char"))
                    i = end
                    continue
        if c == '"':
            end = _string_end(text, i)
            spans.append((i, end, "string"))
            i = end
            continue
        if c == "'" and not ident_before:
            end = _char_end(text, i)
            if end is not None:
                spans.append((i, end, "char"))
                i = end
                continue
        i += 1
    return spans


def literal_spans(text):
    """Public form of the scanner: [(start, end, kind)], kind in comment/string/char."""
    return _scan_literals(text)


def _string_end(text, i):
    """`text[i]` is an opening quote; return the offset after the closing quote."""
    j = i + 1
    n = len(text)
    while j < n:
        if text[j] == "\\":
            j += 2
        elif text[j] == '"':
            return j + 1
        else:
            j += 1
    raise ValueError(f"offset {i}: unterminated string")


def _char_end(text, i):
    """`text[i]` is a quote; return the end of a char literal, or None for a lifetime."""
    j = i + 1
    if j >= len(text):
        return None
    if text[j] == "\\":
        k = j + 1
        for pat in (_HEX_CHAR, _UNICODE_CHAR):
            m = pat.match(text, k)
            if m:
                return m.end()
        if k + 1 < len(text) and text[k + 1] == "'":
            return k + 2
        return None
    if text[j] != "\n" and j + 1 < len(text) and text[j + 1] == "'":
        return j + 2
    return None


def code_mask(text: str) -> str:
    """Replace comments and string/byte-string/raw-string/char literals with spaces.

    Newlines and length are kept, so offsets and line numbers match `text`.
    Lifetimes (`'a`) and loop labels are left as they are.
    """
    chars = list(text)
    for start, end, _ in _scan_literals(text):
        for k in range(start, end):
            if chars[k] != "\n":
                chars[k] = " "
    return "".join(chars)


@dataclass(frozen=True)
class Item:
    key: str
    start: int  # 1-based, inclusive
    end: int  # 1-based, inclusive
    text: str


class _Lines:
    def __init__(self, text):
        self.text = text
        self.starts = [0] + [m.end() for m in re.finditer("\n", text)]
        if self.starts[-1] == len(text) and len(self.starts) > 1:
            self.starts.pop()

    def line_of(self, offset):
        return bisect.bisect_right(self.starts, offset)  # 1-based

    def line_start(self, line):
        return self.starts[line - 1] if line - 1 < len(self.starts) else len(self.text)

    def line_end(self, line):
        """Offset just after line `line`'s newline (or end of text)."""
        return self.starts[line] if line < len(self.starts) else len(self.text)

    def line_text(self, line):
        return self.text[self.line_start(line):self.line_end(line)]

    def slice(self, first, last):
        out = self.text[self.line_start(first):self.line_end(last)]
        return out if out.endswith("\n") else out + "\n"


def _skip_ws(mask, i):
    while i < len(mask) and mask[i].isspace():
        i += 1
    return i


def _match_close(mask, i, lines):
    """`mask[i]` opens a bracket; return the offset of its matching close."""
    depth = 0
    for j in range(i, len(mask)):
        ch = mask[j]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth == 0:
                return j
    raise ValueError(f"line {lines.line_of(i)}: unbalanced bracket")


def _classify(mask, decl, lines):
    """Return (key, kind) for the declaration starting at `decl`."""
    m = _DECL.match(mask, decl)
    if m:
        kind = " ".join(m.group(1).split())
        if kind == "impl":
            brace = _find_header_end(mask, m.start(1), lines)
            return " ".join(("impl" + mask[m.end(1):brace]).split()), kind
        if kind == "use":
            return "use", kind
        name = _NAME.match(mask, m.end(1))
        if not name:
            raise ValueError(f"line {lines.line_of(decl)}: {kind} without a name")
        return f"{kind} {name.group(1)}", kind
    m = _MACRO_CALL.match(mask, decl)
    if m:
        return m.group(1) + "!", "macro"
    first = " ".join(mask[decl:lines.line_end(lines.line_of(decl))].split())
    return "? " + first[:40], "unknown"


def _find_header_end(mask, i, lines):
    depth = 0
    for j in range(i, len(mask)):
        ch = mask[j]
        if ch == "{" and depth == 0:
            return j
        if ch in "([":
            depth += 1
        elif ch in ")]":
            depth -= 1
        elif ch == ";" and depth == 0:
            return j
    raise ValueError(f"line {lines.line_of(i)}: impl without a body")


def declaration_header(text: str):
    """(start, end) offsets of the declaration header of the item `text`, or None.

    The header runs from the declaration's first token (after leading comments
    and attributes, visibility included) up to, not including, the body's
    opening `{` or the terminating `;` at bracket depth 0. Macro invocations and
    unrecognised items have no header.
    """
    mask = code_mask(text)
    lines = _Lines(text)
    decl = _skip_ws(mask, 0)
    try:
        while mask.startswith("#", decl):
            j = _skip_ws(mask, decl + 1)
            if not mask.startswith("[", j):
                return None
            decl = _skip_ws(mask, _match_close(mask, j, lines) + 1)
        if not _DECL.match(mask, decl):
            return None
        return decl, _find_header_end(mask, decl, lines)
    except ValueError:
        return None


def _item_end(mask, decl, kind, lines):
    """Offset of the character that ends the item starting at `decl`."""
    depth = 0
    for j in range(decl, len(mask)):
        ch = mask[j]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth < 0:
                raise ValueError(f"line {lines.line_of(j)}: unbalanced '{ch}'")
            if ch == "}" and depth == 0 and kind not in _SEMI_KINDS:
                return j
        elif ch == ";" and depth == 0:
            return j
    raise ValueError(f"line {lines.line_of(decl)}: unterminated item")


def top_level_items(text: str) -> list:
    """Cut `text` into top-level items, in source order.

    Leading `///`, `//`, `/* */` comments and `#[...]` attributes attach to the
    next item; `#![...]` and runs of `//!` lines are `#!inner` items; comments
    after the last item form a `//trailing` item. Repeated keys get `#2`, `#3`.
    """
    mask = code_mask(text)
    lines = _Lines(text)
    raw = []  # (key, start_line, end_line)
    line = 1  # first line not yet consumed
    nlines = len(lines.starts)
    while line <= nlines:
        i = _skip_ws(mask, lines.line_start(line))
        code_line = lines.line_of(i) if i < len(mask) else nlines + 1
        # Lines before the first code line hold only blanks and comments.
        lead = None
        k = line
        while k < code_line:
            stripped = lines.line_text(k).strip()
            if stripped.startswith("//!"):
                first = lead if lead is not None else k
                while k < code_line and lines.line_text(k).strip().startswith("//!"):
                    k += 1
                raw.append(("#!inner", first, k - 1))
                lead = None
                continue
            if stripped and lead is None:
                lead = k
            k += 1
        if i >= len(mask):
            if lead is not None:
                raw.append(("//trailing", lead, nlines))
            break
        start = lead if lead is not None else code_line
        if mask.startswith("#!", i):
            j = _skip_ws(mask, i + 2)
            if not mask.startswith("[", j):
                raise ValueError(f"line {code_line}: malformed inner attribute")
            end = _match_close(mask, j, lines)
            key = "#!inner"
        else:
            decl = i
            while mask.startswith("#", decl):
                j = _skip_ws(mask, decl + 1)
                if not mask.startswith("[", j):
                    raise ValueError(f"line {lines.line_of(decl)}: malformed attribute")
                decl = _skip_ws(mask, _match_close(mask, j, lines) + 1)
            if decl >= len(mask):
                raise ValueError(f"line {code_line}: attribute without an item")
            key, kind = _classify(mask, decl, lines)
            end = _item_end(mask, decl, kind, lines)
        end_line = lines.line_of(end)
        # Allow trailing `;` on the closing line; anything else is a second item.
        rest = mask[end + 1:lines.line_end(end_line)].replace(";", "").strip()
        if rest:
            raise ValueError(f"line {end_line}: two items on one line")
        raw.append((key, start, end_line))
        line = end_line + 1
    return _finish(raw, lines)


def _finish(raw, lines, prefix="", line_offset=0):
    seen = {}
    uses = 0
    items = []
    for key, start, end in raw:
        if key == "use":
            uses += 1
            key = f"use#{uses}"
        else:
            seen[key] = seen.get(key, 0) + 1
            if seen[key] > 1:
                key = f"{key}#{seen[key]}"
        items.append(Item(prefix + key, start + line_offset, end + line_offset, lines.slice(start, end)))
    return items


def is_test_module(item: Item) -> bool:
    """True for an inline `mod tests { ... }` item (any prefix)."""
    return item.key.rsplit("::", 1)[-1] == "mod tests" and "{" in code_mask(item.text)


def test_module_declaration(item: Item) -> Item:
    """The declaration part of a `mod tests` item, as the body-less form it would take.

    For an inline `mod tests { ... }` this is the text before `{` (attributes,
    leading comments, visibility) followed by `;`, then whatever follows `{` on
    the opening line and `}` on the closing line, so that dropping any of them
    is a change. A body-less `mod tests;` is returned unchanged.
    """
    text = item.text
    mask = code_mask(text)
    if "{" not in mask:
        return item
    head = _MOD_TESTS.search(mask)
    open_ = mask.find("{", head.end())
    close = mask.rfind("}")
    eol = text.find("\n", open_)
    open_tail = text[open_ + 1:eol if eol >= 0 else len(text)]
    close_tail = text[close + 1:].rstrip("\n")
    decl = text[:open_].rstrip() + ";" + open_tail.rstrip() + close_tail.rstrip() + "\n"
    return Item(item.key, item.start, item.start + text.count("\n", 0, open_), decl)


def test_module_items(item: Item) -> list:
    """Items of an inline `mod tests { ... }`, dedented by 4, keys prefixed `tests::`.

    Lines that begin inside a multi-line string literal are not dedented.
    Start and end lines are those of the enclosing file.
    """
    text = item.text
    mask = code_mask(text)
    lines = _Lines(text)
    head = _MOD_TESTS.search(mask)
    open_ = mask.find("{", head.end()) if head else -1
    close = mask.rfind("}")
    if open_ < 0 or close <= open_:
        raise ValueError(f"line {item.start}: {item.key} has no body")
    first = lines.line_of(open_) + 1
    last = lines.line_of(close) - 1
    if mask[lines.line_start(last + 1):close].strip():
        raise ValueError(f"line {item.start + last}: code before the closing brace of {item.key}")
    if first > last:
        return []
    body = text[lines.line_start(first):lines.line_start(last + 1)]
    in_string = _string_interiors(body)
    out = []
    offset = 0
    for ln in body.splitlines(keepends=True):
        if offset in in_string:
            out.append(ln)
        elif not ln.strip():
            out.append("\n" if ln.endswith("\n") else "")
        elif ln.startswith("    "):
            out.append(ln[4:])
        else:
            out.append(ln)
        offset += len(ln)
    sub = top_level_items("".join(out))
    return [Item("tests::" + i.key, i.start + item.start + first - 2, i.end + item.start + first - 2, i.text)
            for i in sub]


def _string_interiors(text):
    """Set of line-start offsets that fall strictly inside a string literal."""
    starts = [0] + [m.end() for m in re.finditer("\n", text)]
    inside = set()
    for s, e, kind in _scan_literals(text):
        if kind != "string":
            continue
        lo = bisect.bisect_right(starts, s)
        for k in range(lo, len(starts)):
            if starts[k] >= e:
                break
            inside.add(starts[k])
    return inside
