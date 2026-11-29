#!/usr/bin/env python3
"""Enforce a per-function line limit on Rust sources.

Every `fn` under src/**/*.rs (module-level, impl and trait methods, and
functions nested in other functions) is measured from its first attribute or
doc comment line to its closing brace. `#[cfg(test)]` code, `#[test]`
functions and `tests.rs` / `tests/` files are skipped.

Functions over the limit must be listed in scripts/fn_size_budget.json as
"<path>::<qualified fn name>": max lines; those budgets may only shrink.
After shrinking a function, run `python3 scripts/check_fn_sizes.py --update`
to ratchet its entry down (it is dropped once the function is within the limit).

Exit codes: 0 ok, 1 violations, 2 a source file or the budget could not be read.
"""
import argparse
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_items as ri

ROOT = Path(__file__).resolve().parents[1]
BUDGET_PATH = ROOT / "scripts" / "fn_size_budget.json"

_FN = re.compile(r"(?<![\w])fn\s+(?:r#)?(\w+)")
_TEST_CFG = re.compile(r"cfg\(\s*(?:test\b|all\([^\]]*\btest\b)")
_IMPL_HEADER = re.compile(r"impl\b(?:\s*<[^{]*?>)?\s*(.*)", re.S)


def _is_test_attr(attrs: str) -> bool:
    return "#[test]" in attrs or ("not(" not in attrs and _TEST_CFG.search(attrs) is not None)


def _match_close(mask: str, i: int) -> int:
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
    raise ValueError("unbalanced bracket")


def _body_span(mask: str, header_end: int):
    """(open, close) offsets of the `{ ... }` body that starts at `header_end`, or None."""
    if mask[header_end] != "{":
        return None
    return header_end, _match_close(mask, header_end)


def _attached_start_line(lines: list, decl_line: int) -> int:
    """0-based index of the first attribute/doc line attached to the declaration.

    Walks up over contiguous attribute, doc-comment and comment lines (a
    multi-line attribute counts as one), stopping at a blank line or code.
    """
    k = decl_line
    while k > 0:
        prev = lines[k - 1].strip()
        if prev.startswith(("#[", "//", "/*", "*")):
            k -= 1
        elif prev.endswith("]") or prev.startswith(")]"):
            j = k - 1  # tail of a multi-line attribute: find its `#[` line
            while j > 0 and lines[j].strip() and not lines[j].strip().startswith("#["):
                j -= 1
            if lines[j].strip().startswith("#["):
                k = j
            else:
                break
        else:
            break
    return k


def _line_of(text: str, offset: int) -> int:
    return text.count("\n", 0, offset)


def _type_name(header: str) -> str:
    """`Foo<T>` for `impl<T> Foo<T> where ..`, `Trait for Foo` for a trait impl."""
    text = " ".join(header.split())
    m = re.search(r"\bimpl\b", text)
    rest = text[m.end():].lstrip() if m else text
    if rest.startswith("<"):
        depth = 0
        for i, ch in enumerate(rest):
            depth += ch == "<"
            # `->` in bounds closes nothing.
            depth -= ch == ">" and rest[i - 1] != "-"
            if depth == 0:
                rest = rest[i + 1:].lstrip()
                break
    return rest.split(" where ")[0].strip()


def _qualified(prefix: str, name: str) -> str:
    return f"{prefix}::{name}" if prefix else name


def _item_kind(key: str) -> str:
    m = re.match(r"[a-z_]+", key)
    return m.group(0) if m else ""


class _Found(list):
    """(qualified name, lines) entries, plus a count of `fn` headers accounted for otherwise.

    `other` counts headers that are deliberately not measured: bodiless trait or
    extern declarations and anything inside skipped test code. `fn_sizes` checks
    it against a raw count of `fn <name>` headers so a construct the walker does
    not understand fails loudly instead of hiding a function.
    """

    other = 0


_LEADING_ATTRS = re.compile(r"(?:\s*#\[[^\]]*\])*")


def _item_name(key: str) -> str:
    """`name` of a key like `const NAME`, `macro_rules! name`, `thread_local!`."""
    rest = key.split(" ", 1)[1] if " " in key else key
    return rest.split("#", 1)[0].strip()


def _walk_item(item: ri.Item, prefix: str, out: _Found) -> None:
    """Record `item` (a top-level item of some body) and everything inside it."""
    text = item.text
    mask = ri.code_mask(text)
    head = ri.declaration_header(text)
    attrs = mask[: head[0]] if head is not None else _LEADING_ATTRS.match(mask).group(0)
    if _is_test_attr(attrs):
        out.other += len(_FN.findall(mask))
        return
    kind = _item_kind(item.key)
    if kind == "fn" and (head is None or _FN.search(mask, head[0], head[1]) is None):
        kind = "extern"  # `extern "C" { fn f(); }` is cut as a fn by rust_items
    span = _body_span(mask, head[1]) if head is not None else None
    if span is None and kind == "fn":
        out.other += 1  # a declaration without a body (trait method)
        return
    if span is not None and kind in ("mod", "impl", "trait"):
        inner = text[span[0] + 1 : span[1]]
        if kind == "impl":
            name = _type_name(mask[head[0] : head[1]])
        else:
            name = _item_name(item.key)
        for sub in ri.top_level_items(inner):
            _walk_item(sub, _qualified(prefix, name), out)
    elif span is not None and kind == "fn":
        name = _item_name(item.key)
        qual = _qualified(prefix, name)
        lines = text.splitlines()
        first = _attached_start_line(lines, _line_of(text, head[0]))
        last = _line_of(text, span[1])
        out.append((qual, last - first + 1))
        _nested_fns(text[span[0] + 1 : span[1]], qual, out)
    else:
        # Macro calls, `macro_rules!`, const/static initialisers, extern blocks and
        # anything else: fns may be defined in their bodies. Scan the whole item.
        _nested_fns(text, _qualified(prefix, _item_name(item.key)), out)


def _nested_fns(body: str, prefix: str, out: _Found) -> None:
    """Record fns declared inside a body (and in theirs)."""
    mask = ri.code_mask(body)
    pos = 0
    while True:
        m = _FN.search(mask, pos)
        if m is None:
            return
        # Header end: first `{` or `;` at bracket depth 0.
        depth, j, end = 0, m.end(), None
        while j < len(mask):
            ch = mask[j]
            if ch in "([":
                depth += 1
            elif ch in ")]":
                depth -= 1
            elif depth == 0 and ch in "{;":
                end = j
                break
            j += 1
        if end is None or mask[end] == ";":
            out.other += 1
            pos = m.end()
            continue
        close = _match_close(mask, end)
        # Declaration start: back to the start of its line, then up over attached attrs/docs.
        lines = body.splitlines()
        decl_line = _line_of(body, m.start())
        first = _attached_start_line(lines, decl_line)
        attrs = ri.code_mask("\n".join(lines[first:decl_line]))
        if _is_test_attr(attrs):
            out.other += len(_FN.findall(mask, m.start(), close + 1))
        else:
            qual = _qualified(prefix, m.group(1))
            out.append((qual, _line_of(body, close) - first + 1))
            _nested_fns(body[end + 1 : close], qual, out)
        pos = close + 1


def fn_sizes(text: str) -> dict:
    """Map qualified fn name -> line count for one source file's text (tests skipped).

    Raises ValueError("unaccounted fn ...") if the file holds more `fn <name>`
    headers than the walk measured or deliberately skipped.
    """
    found = _Found()
    for item in ri.top_level_items(text):
        _walk_item(item, "", found)
    headers = len(_FN.findall(ri.code_mask(text)))
    accounted = len(found) + found.other
    if headers != accounted:
        raise ValueError(f"unaccounted fn: {headers} `fn` headers, {accounted} accounted for")
    sizes, seen = {}, {}
    for name, n in found:
        seen[name] = seen.get(name, 0) + 1
        key = name if seen[name] == 1 else f"{name}#{seen[name]}"
        sizes[key] = n
    return sizes


def _is_test_path(rel: str) -> bool:
    parts = rel.split("/")
    return parts[-1] == "tests.rs" or "tests" in parts[:-1]


def measure(root: Path) -> dict:
    """Map "<path>::<fn>" -> line count for src/**/*.rs. Raises ValueError on unparseable files."""
    out = {}
    for path in sorted(root.glob("src/**/*.rs")):
        if not path.is_file():
            continue
        rel = path.relative_to(root).as_posix()
        if _is_test_path(rel):
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        try:
            sizes = fn_sizes(text)
        except ValueError as e:
            raise ValueError(f"{rel}: {e}") from e
        for name, n in sizes.items():
            out[f"{rel}::{name}"] = n
    return out


def check(root: Path, budget: dict) -> list:
    limit = budget["limit"]
    exceptions = budget.get("exceptions", {})
    sizes = measure(root)
    errors = []
    for key in sorted(sizes):
        n = sizes[key]
        if key in exceptions:
            if n > exceptions[key]:
                errors.append(f"{key}: {n} lines > budget {exceptions[key]}")
        elif n > limit:
            errors.append(f"{key}: {n} lines > limit {limit}")
    for key in sorted(exceptions):
        if key not in sizes:
            errors.append(f"{key}: in budget but missing; run --update")
    return errors


def updated(root: Path, budget: dict) -> dict:
    """Lower budgets to current sizes; drop entries within the limit or missing. Never add or raise."""
    limit = budget["limit"]
    sizes = measure(root)
    exceptions = {}
    for key, allowed in budget.get("exceptions", {}).items():
        n = sizes.get(key)
        if n is None or n <= limit:
            continue
        exceptions[key] = min(allowed, n)
    return {"limit": limit, "exceptions": exceptions}


def refused(root: Path, budget: dict) -> list:
    """Violations `--update` will not paper over: new over-limit fns and grown budgets."""
    limit = budget["limit"]
    exceptions = budget.get("exceptions", {})
    out = []
    for key, n in sorted(measure(root).items()):
        if key in exceptions:
            if n > exceptions[key]:
                out.append(f"refused to raise {key}: {exceptions[key]} -> {n}")
        elif n > limit:
            out.append(f"refused to add {key}: {n} lines > limit {limit}")
    return out


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--update", action="store_true",
                        help="lower budgets to current sizes and drop resolved entries")
    args = parser.parse_args(argv)
    try:
        budget = json.loads(BUDGET_PATH.read_text(encoding="utf-8"))
        if args.update:
            problems = refused(ROOT, budget)
            new = updated(ROOT, budget)
        else:
            errors = check(ROOT, budget)
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    if args.update:
        old_ex, new_ex = budget["exceptions"], new["exceptions"]
        for key in sorted(old_ex):
            if key not in new_ex:
                print(f"dropped {key} (was {old_ex[key]})")
            elif new_ex[key] != old_ex[key]:
                print(f"lowered {key}: {old_ex[key]} -> {new_ex[key]}")
        BUDGET_PATH.write_text(json.dumps(new, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        for p in problems:
            print(p)
        return 1 if problems else 0
    for e in errors:
        print(e)
    print(f"{len(errors)} violations")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
