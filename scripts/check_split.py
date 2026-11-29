#!/usr/bin/env python3
"""Prove that Rust items moved between files unchanged.

  check_split.py --list PATH
      Print `<start>-<end> <key>` for every item of PATH except `use` items;
      an inline `mod tests { ... }` is followed by its own items.

  check_split.py --base REF --old PATH [PATH...] --new PATH [PATH...]
      Compare the items of the old files at REF (`git show REF:PATH`) with the
      items of the new files in the working tree (directories are searched
      recursively for *.rs). `use` items and body-less `mod x;` declarations
      are ignored, inline `mod tests` modules are expanded, and every item of
      a `tests.rs` file or of a file under a `tests/` directory is keyed
      `tests::...`. A test module's declaration (its attributes, leading
      comments and brace-line tails) is compared with the body-less
      `mod tests;` that replaces it, and every new tests file must be declared
      by its parent module file (`ORPHAN` otherwise, counted as missing).
      `PATHS <key>` notes (not findings) mark items that match only under the
      lossy prefix rule, not with `super::`/`self::` resolved.

Allowed edits: visibility on the declaration line, `use` lines, path prefixes
(`super::`, `self::`, `crate::layout::`; not inside string literals), the
`../` depth of `include_str!`,
trailing whitespace, a test module body losing its 4-space indent, and
rustfmt re-wrapping the declaration header (from the declaration keyword or
visibility up to the body's `{` or the terminating `;`): whitespace runs there
collapse, whitespace next to `( ) , < >` goes, and a trailing comma at a line
end before the `)` of a fn parameter list or the `>` of a generic list is
dropped (any other `)`, such as a tuple type's, keeps it, so `(T,)` still
differs from `(T)`). Items of a moved test module are compared token-wise
(whitespace layout and a line-end trailing comma before a closing bracket
ignored; a mid-line `(a,)` stays distinct from `(a)`; comments and literals
exact, a `//` comment's line break kept; non-test bodies stay byte-exact). A header
holding a comment or literal is compared exactly, as are attributes, doc
comments and the body.

Exit codes: 0 no finding, 1 findings, 2 tool error.
"""
import argparse
import difflib
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_items as ri  # noqa: E402

_VISIBILITY = re.compile(r"pub(?:\s*\([^)]*\))?\s+")
_PATH_RUN = re.compile(r"(?<![\w$])(?:(?:(?:super|self)::)+|crate::layout::)")
_RELATIVE_RUN = re.compile(r"(?<![\w$])(?:(?:super|self)::)+")
_INCLUDE_STR = re.compile(r'(include_str!\s*\(\s*")((?:\.\./)+)')
_SUFFIX = re.compile(r"#\d+$")
_WS_RUN = re.compile(r"\s+")
_WS_AT_PUNCT = re.compile(r"\s*([(),<>])\s*")
_LINE_END_COMMA = re.compile(r",[ \t]*\n\s*$")
_WS_AT_TOKEN_PUNCT = re.compile(r"\s*([()\[\]{},;:])\s*")
_LINE_END_COMMA_BEFORE_CLOSE = re.compile(r",[ \t]*\n\s*(?=[)\]}])")
_FN_KEYWORD = re.compile(r"(?<![\w$])fn(?![\w$])")


def _strip_visibility(text):
    mask = ri.code_mask(text)
    i = 0
    while True:
        while i < len(mask) and mask[i].isspace():
            i += 1
        if not mask.startswith("#", i):
            break
        j = i + 1
        while j < len(mask) and mask[j].isspace():
            j += 1
        if mask.startswith("!", j) or not mask.startswith("[", j):
            return text
        depth = 0
        for k in range(j, len(mask)):
            if mask[k] in "([{":
                depth += 1
            elif mask[k] in ")]}":
                depth -= 1
                if depth == 0:
                    i = k + 1
                    break
        else:
            return text
    m = _VISIBILITY.match(mask, i)
    return text[:i] + text[m.end():] if m else text


def _droppable_commas(header):
    """Offsets of the line-end commas rustfmt adds before a closing `)` or `>`.

    Only the commas that close a fn parameter list or a generic parameter or
    argument list qualify: `(T,)` is a one-element tuple, so a comma before the
    `)` of any other parenthesis (a tuple type) is significant.
    """
    found = []
    stack = []  # (opening char, droppable)
    in_fn = params_seen = False
    i = 0
    while i < len(header):
        ch = header[i]
        if not stack and not in_fn and _FN_KEYWORD.match(header, i):
            in_fn = True
        if ch == "(":
            first = not stack and in_fn and not params_seen
            params_seen = params_seen or first
            stack.append(("(", first))
        elif ch == "<":
            stack.append(("<", True))
        elif ch in "[{":
            stack.append((ch, False))
        elif ch in ")]}" or (ch == ">" and header[i - 1:i] != "-"):
            open_ch = {")": "(", "]": "[", "}": "{", ">": "<"}[ch]
            if stack and stack[-1][0] == open_ch:
                droppable = stack.pop()[1]
                m = _LINE_END_COMMA.search(header, 0, i)
                if droppable and ch in ")>" and m:
                    found.append(m.start())
        i += 1
    return found


def _rewrap_header(text):
    """Undo rustfmt re-wrapping of the declaration header (see module docstring)."""
    span = ri.declaration_header(text)
    if span is None:
        return text
    start, end = span
    header = text[start:end]
    if ri.code_mask(header) != header:  # a comment or literal: compare exactly
        return text
    for at in reversed(_droppable_commas(header)):
        header = header[:at] + header[at + 1:]
    header = _WS_RUN.sub(" ", header)
    header = _WS_AT_PUNCT.sub(r"\1", header).strip()
    return text[:start] + header + " " + text[end:]


def _sub_outside_strings(pattern, repl, text):
    """`pattern.sub(repl, text)`, skipping matches that start inside a string literal."""
    strings = [(a, b) for a, b, kind in ri.literal_spans(text) if kind == "string"]

    def sub(m):
        inside = any(a <= m.start() < b for a, b in strings)
        return m.group(0) if inside else (repl(m) if callable(repl) else repl)

    return pattern.sub(sub, text)


def _finish(text):
    text = _INCLUDE_STR.sub(r"\1⟨r⟩", text)
    return "".join(line.rstrip() + "\n" for line in text.splitlines())


def normalized(item_text: str) -> str:
    """Item text with the allowed edits undone (see module docstring)."""
    text = _rewrap_header(_strip_visibility(item_text))
    text = _sub_outside_strings(_PATH_RUN, "⟨p⟩::", text)
    return _finish(text)


def normalized_absolute(item_text: str, module: str) -> str:
    """Like `normalized`, but resolves `super::`/`self::` runs against `module`.

    This accepts `super::sibling` rewritten as `crate::layout::flowchart::sibling`,
    which the textual `⟨p⟩` rule cannot equate, and only when both name the
    same module.
    """
    parts = module.split("::")

    def resolve(m):
        ups = m.group(0).count("super::")
        if ups >= len(parts):
            return "⟨?⟩::"
        return "::".join(parts[:len(parts) - ups]) + "::"

    text = _rewrap_header(_strip_visibility(item_text))
    text = _sub_outside_strings(_RELATIVE_RUN, resolve, text)
    return _finish(text)


def module_path(path: str) -> str:
    """`src/layout/x/mod.rs` -> `crate::layout::x`."""
    parts = list(PurePosixPath(path).parts)
    if "src" in parts:
        parts = parts[len(parts) - parts[::-1].index("src"):]
    if parts:
        parts[-1] = parts[-1].removesuffix(".rs")
        if parts[-1] in ("mod", "lib", "main"):
            parts.pop()
    return "::".join(["crate", *parts])


def _is_tests_file(path):
    p = PurePosixPath(path)
    return p.name == "tests.rs" or "tests" in p.parts[:-1]


def listed_items(path, text):
    """Items for --list: everything but `use` items, test modules expanded after themselves."""
    prefix = "tests::" if _is_tests_file(path) else ""
    out = []
    for item in ri.top_level_items(text):
        if item.key.startswith("use#"):
            continue
        out.append(ri.Item(prefix + item.key, item.start, item.end, item.text))
        if ri.is_test_module(item):
            out.extend(i for i in ri.test_module_items(item) if not i.key.startswith("tests::use#"))
    return out


def compared_items(path, text):
    """Items compared by check_split, as (key, module, Item)."""
    tests_file = _is_tests_file(path)
    module = module_path(path)
    out = []
    for item in ri.top_level_items(text):
        if item.key.startswith("use#"):
            continue
        key = "tests::" + item.key if tests_file else item.key
        if ri.is_test_module(item):
            # The declaration (attributes, comments, brace-line tails) is an
            # item of its own; it matches a body-less `mod tests;` after a move.
            out.append((key, module, ri.test_module_declaration(item)))
            for sub in ri.test_module_items(item):
                if not sub.key.startswith("tests::use#"):
                    out.append((sub.key, module + "::tests", sub))
            continue
        if item.key.startswith("mod ") and "{" not in ri.code_mask(item.text):
            if _SUFFIX.sub("", item.key) == "mod tests":
                out.append((key, module, item))
            continue
        out.append((key, module, item))
    return out


def tokenwise(text, drop_line_end_commas=True):
    """`text` with whitespace layout undone, for moved test bodies.

    Whitespace runs collapse and whitespace next to `( ) [ ] { } , ; :` goes.
    A comma that ends a line before `)`, `]` or `}` (rustfmt's trailing comma)
    is dropped unless `drop_line_end_commas` is false; a comma elsewhere is
    kept, so `(a,)` still differs from `(a)`. Comments and literals are kept
    exactly, and the line break ending a `//` comment stays a token.
    """
    held = []
    out, at = [], 0
    for a, b, _ in sorted(ri.literal_spans(text)):
        out.append(text[at:a])
        held.append(text[a:b])
        out.append(f"\ue000{len(held) - 1}\ue001" + ("\ue002" if text.startswith("//", a) else ""))
        at = b
    out.append(text[at:])
    flat = "".join(out)
    if drop_line_end_commas:
        flat = _LINE_END_COMMA_BEFORE_CLOSE.sub("", flat)
    flat = _WS_RUN.sub(" ", flat)
    flat = _WS_AT_TOKEN_PUNCT.sub(r"\1", flat).strip()
    return re.sub("\ue000(\\d+)\ue001", lambda m: held[int(m.group(1))], flat)


def _same(old, new):
    """"absolute" if the items match with paths resolved, "lossy" if only under `⟨p⟩`, else None.

    Items of a test module (key `tests::...`) are compared token-wise: moving
    the module into its own file dedents it and rustfmt may re-flow bodies.
    Two readings of rustfmt's line-end trailing comma are tried: dropped
    (the collapsed call lost it) or kept (a macro call kept it).
    """
    (okey, omod, oitem), (nkey, nmod, nitem) = old, new
    if okey.startswith("tests::") and nkey.startswith("tests::"):
        folds = (tokenwise, lambda t: tokenwise(t, False))
    else:
        folds = (lambda t: t,)
    for fold in folds:
        if fold(normalized_absolute(oitem.text, omod)) == fold(normalized_absolute(nitem.text, nmod)):
            return "absolute"
    for fold in folds:
        if fold(normalized(oitem.text)) == fold(normalized(nitem.text)):
            return "lossy"
    return None


def _declared_mods(text):
    return {_SUFFIX.sub("", i.key)[4:] for i in ri.top_level_items(text)
            if i.key.startswith("mod ") and "{" not in ri.code_mask(i.text)}


def orphans(new_files):
    """Tests files whose parent module file is absent or lacks a body-less `mod NAME;`."""
    out = []
    for path in sorted(new_files):
        p = PurePosixPath(path)
        if not _is_tests_file(path) or p.parts[0] == "tests":
            continue
        name, folder = (p.parent.name, p.parent.parent) if p.name == "mod.rs" else (p.stem, p.parent)
        parents = [(folder / "mod.rs").as_posix(), (folder.parent / f"{folder.name}.rs").as_posix()]
        present = [q for q in parents if q in new_files]
        if not any(name in _declared_mods(new_files[q]) for q in present):
            where = " or ".join(present or parents)
            out.append(f"ORPHAN {path} (no `mod {name};` in {where})")
    return out


def compare(old_files, new_files):
    """Return (findings, notes, item_count, counts); a finding is (header, diff_lines).

    A note `PATHS <key>` marks an item that matches only under the lossy `⟨p⟩`
    rule, not with its paths resolved; it is not a finding.
    """
    def collect(files):
        groups = {}
        for path in sorted(files):
            try:
                found = compared_items(path, files[path])
            except ValueError as exc:
                raise ValueError(f"{path}: {exc}") from None
            for key, module, item in found:
                groups.setdefault(_SUFFIX.sub("", key), []).append((path, (key, module, item)))
        return groups

    old, new = collect(old_files), collect(new_files)
    findings = []
    notes = []
    counts = {"missing": 0, "added": 0, "changed": 0}
    n_items = sum(len(v) for v in old.values())
    for base in list(old) + [b for b in new if b not in old]:
        olds, news = list(old.get(base, [])), list(new.get(base, []))
        # Pair identical items first (resolved paths before the lossy rule),
        # then pair the rest in order as changed.
        for mode in ("absolute", "lossy"):
            for o in list(olds):
                match = next((n for n in news if _same(o[1], n[1]) == mode), None)
                if match is not None:
                    olds.remove(o)
                    news.remove(match)
                    if mode == "lossy":
                        notes.append(f"PATHS {o[1][0]}")
        for o, n in zip(olds, news):
            okey, oitem, nitem = o[1][0], o[1][2], n[1][2]
            diff = difflib.unified_diff(
                normalized(oitem.text).splitlines(), normalized(nitem.text).splitlines(),
                f"{o[0]}:{oitem.start}-{oitem.end}", f"{n[0]}:{nitem.start}-{nitem.end}", lineterm="")
            findings.append((f"CHANGED {okey}", list(diff)))
            counts["changed"] += 1
        for o in olds[len(news):]:
            findings.append((f"MISSING {o[1][0]}", []))
            counts["missing"] += 1
        extra = news[len(olds):]
        if extra and base in old:
            files = sorted(p for p, _ in new[base])
            findings.append((f"DUPLICATE {base} ({', '.join(files)})", []))
            counts["added"] += len(extra)
        else:
            for n in extra:
                findings.append((f"ADDED {n[1][0]}", []))
                counts["added"] += 1
    for line in orphans(new_files):
        findings.append((line, []))
        counts["missing"] += 1
    return findings, notes, n_items, counts


def compare_texts(old: dict, new: dict) -> list:
    """Finding headers for old {path: text} vs new {path: text}; [] means moved unchanged."""
    return [header for header, _ in compare(old, new)[0]]


def _git(args):
    proc = subprocess.run(["git", *args], capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)}: {proc.stderr.strip()}")
    return proc.stdout


def _repo_relative(path):
    top = Path(_git(["rev-parse", "--show-toplevel"]).strip())
    return Path(path).resolve().relative_to(top.resolve()).as_posix()


def _read_new(paths):
    files = {}
    for p in paths:
        path = Path(p)
        if path.is_dir():
            found = sorted(path.rglob("*.rs"))
        elif path.is_file():
            found = [path]
        else:
            raise RuntimeError(f"{p}: no such file or directory")
        for f in found:
            files[_repo_relative(f)] = f.read_text(encoding="utf-8")
    return files


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--list", metavar="PATH", help="print the items of PATH")
    parser.add_argument("--base", metavar="REF", help="git ref holding the old files")
    parser.add_argument("--old", nargs="+", metavar="PATH", help="old file paths, read at REF")
    parser.add_argument("--new", nargs="+", metavar="PATH", help="new files or directories")
    args = parser.parse_args(argv)
    try:
        if args.list:
            text = Path(args.list).read_text(encoding="utf-8")
            try:
                items = listed_items(Path(args.list).as_posix(), text)
            except ValueError as exc:
                raise ValueError(f"{args.list}: {exc}") from None
            for item in items:
                print(f"{item.start}-{item.end} {item.key}")
            return 0
        if not (args.base and args.old and args.new):
            parser.error("need --list PATH, or --base REF --old PATH --new PATH")
        old = {}
        for p in args.old:
            rel = _repo_relative(p)
            old[rel] = _git(["show", f"{args.base}:{rel}"])
        new = _read_new(args.new)
        findings, notes, n_items, counts = compare(old, new)
    except (OSError, RuntimeError, ValueError) as exc:
        print(f"check_split: {exc}", file=sys.stderr)
        return 2
    for header, diff in findings:
        print(header)
        for line in diff:
            print(line)
    for note in notes:
        print(note)
    print(f"{n_items} items, {counts['missing']} missing, {counts['added']} added, {counts['changed']} changed")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
