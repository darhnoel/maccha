#!/usr/bin/env python3
"""Pin the crate-root public API surface of src/lib.rs.

Lists every public name reachable without `__internal`: each `pub` item and
each name in a `pub use` tree at the crate root, plus the same for every
`pub mod` below it (as `text::FontSet`). A name behind `#[cfg(feature = ...)]`
carries ` [feature=<f>]` (`any` joins with `|`, `all` and stacked attributes
with `+`). The sorted list is compared with scripts/public_api.txt; after an
intended API change, run `python3 scripts/check_public_api.py --update`.

A glob re-export is listed as `<source path>::*`, because its names cannot be
known without a compiler. `pub(crate)` and other restricted items, `#[doc(hidden)]` items (skipped before
their cfg is read) and crate-level `#![...]` attributes are ignored.

Exit codes: 0 matches, 1 mismatch (a diff is printed), 2 a source file or
scripts/public_api.txt could not be read, or the source uses a construct this
script cannot classify (such as `cfg(not(...))`).
"""
import argparse
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_items as ri

ROOT = Path(__file__).resolve().parents[1]
API_NAME = "public_api.txt"
HIDDEN_MODULE = "__internal"

_PUB_DECL = re.compile(
    r"pub\s+(?:(?:default|const|async|unsafe|extern)\s+)*"
    r"(fn|struct|enum|union|trait|type|const|static|mod|use)(?![\w!])"
)
_MACRO_DECL = re.compile(r"macro_rules!\s*(?:r#)?(\w+)")
_NAME = re.compile(r"\s*(?:mut\s+)?(?:r#)?(\w+)")
_FEATURE = re.compile(r'feature\s*=\s*"([^"]+)"')
_USE_TOKEN = re.compile(r"\s*(::|[{},*;]|(?:r#)?\w+)")
_ITEM_KINDS = {"fn", "struct", "enum", "union", "trait", "type", "const", "static"}


def _split_attributes(text):
    """Return (attribute bodies, offset of the declaration) for a cut-out item."""
    mask = ri.code_mask(text)
    attrs, i, n = [], 0, len(mask)
    while True:
        while i < n and mask[i].isspace():
            i += 1
        if not mask.startswith("#", i):
            return attrs, i
        j = i + 1
        while j < n and mask[j].isspace():
            j += 1
        if not mask.startswith("[", j):
            return attrs, i
        depth, k = 0, j
        while k < n:
            if mask[k] == "[":
                depth += 1
            elif mask[k] == "]":
                depth -= 1
                if depth == 0:
                    break
            k += 1
        if depth:
            raise ValueError("unbalanced attribute: " + text[i:i + 40])
        attrs.append(text[j + 1:k].strip())
        i = k + 1


def _cfg_condition(expr):
    """Feature condition string for a `cfg(...)` argument, or None for `test`."""
    expr = expr.strip()
    if expr == "test":
        return None
    m = _FEATURE.fullmatch(expr)
    if m:
        return m.group(1)
    m = re.fullmatch(r"(any|all)\s*\((.*)\)", expr, re.S)
    if m:
        parts = _split_top_level(m.group(2))
        if m.group(1) == "all" and any(p.strip() == "test" for p in parts):
            return None  # compiled only under test
        names = []
        for part in parts:
            fm = _FEATURE.fullmatch(part.strip())
            if not fm:
                raise ValueError(f"unsupported cfg expression: {expr}")
            names.append(fm.group(1))
        return ("|" if m.group(1) == "any" else "+").join(names)
    raise ValueError(f"unsupported cfg expression: {expr}")


def _split_top_level(text):
    parts, depth, start = [], 0, 0
    for i, ch in enumerate(text):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append(text[start:i])
            start = i + 1
    tail = text[start:]
    if tail.strip():
        parts.append(tail)
    return parts


def _is_doc_hidden(attr):
    return re.fullmatch(r"doc\s*\(\s*hidden\s*\)", attr) is not None


def _features_of(attrs):
    """(features, skip): features from `cfg` attributes; skip is True for `cfg(test)`."""
    features, skip = [], False
    for attr in attrs:
        m = re.fullmatch(r"cfg\s*\((.*)\)", attr, re.S)
        if not m:
            continue
        cond = _cfg_condition(m.group(1))
        if cond is None:
            skip = True
        elif cond not in features:
            features.append(cond)
    return features, skip


def parse_use_tree(text):
    """Names exported by the tree of a `use` declaration (the text after `use`, up to `;`).

    `a::{B, c::{D as E}}` gives `B` and `E`; `a::{self}` gives `a`; `as _` is
    dropped; a glob `a::b::*` gives `a::b::*`.
    """
    tokens = [m.group(1) for m in _USE_TOKEN.finditer(text)]
    if "".join(tokens) != "".join(text.split()):
        raise ValueError(f"cannot parse use tree: {text.strip()}")
    pos = 0

    def peek():
        return tokens[pos] if pos < len(tokens) else None

    def take():
        nonlocal pos
        pos += 1
        return tokens[pos - 1]

    def tree(prefix):
        if peek() == "::":
            take()
        path = list(prefix)
        while True:
            tok = peek()
            if tok == "{":
                take()
                names = []
                while peek() != "}":
                    names += tree(path)
                    if peek() == ",":
                        take()
                    elif peek() != "}":
                        raise ValueError(f"cannot parse use tree: {text.strip()}")
                take()
                return names
            if tok == "*":
                take()
                return ["::".join(path + ["*"])]
            if tok is None or not re.fullmatch(r"(?:r#)?\w+", tok):
                raise ValueError(f"cannot parse use tree: {text.strip()}")
            take()
            if peek() == "::":
                take()
                path.append(tok.removeprefix("r#"))
                continue
            name = tok.removeprefix("r#")
            if name == "self":
                name = path[-1] if path else name
            if peek() == "as":
                take()
                name = take().removeprefix("r#")
            return [] if name == "_" else [name]

    return tree([])


def _suffix(features):
    return f" [feature={'+'.join(features)}]" if features else ""


def _module_names(prefix, items, modules, inherited, out):
    for item in items:
        text = item.text
        attrs, decl = _split_attributes(text)
        mask = ri.code_mask(text)[decl:]
        if mask.startswith("#!") or any(_is_doc_hidden(a) for a in attrs):
            continue  # crate-level inner attributes; `#[doc(hidden)]` items, before any cfg
        features, skip = _features_of(attrs)
        if skip:
            continue
        features = inherited + [f for f in features if f not in inherited]
        m = _PUB_DECL.match(mask)
        if not m:
            mm = _MACRO_DECL.match(mask)
            if mm and any(a == "macro_export" or a.startswith("macro_export(") for a in attrs):
                out.append(prefix + mm.group(1) + _suffix(features))
            continue
        kind = m.group(1)
        if kind == "use":
            end = mask.rfind(";")
            if end < 0:
                raise ValueError(f"unterminated use in item at line {item.start}")
            for name in parse_use_tree(mask[m.end():end]):
                out.append(prefix + name + _suffix(features))
            continue
        name = _NAME.match(mask, m.end()).group(1)
        if kind in _ITEM_KINDS:
            out.append(prefix + name + _suffix(features))
        elif kind == "mod" and name != HIDDEN_MODULE:
            out.append(prefix + name + _suffix(features))
            path = prefix + name
            body_start = mask.find("{", m.end())
            semi = mask.find(";", m.end())
            if body_start >= 0 and (semi < 0 or body_start < semi):
                body = text[decl + body_start + 1:decl + mask.rfind("}")]
                children = ri.top_level_items(body)
            else:
                if path not in modules:
                    raise ValueError(f"no source text for public module {path}")
                children = ri.top_level_items(modules[path])
            _module_names(path + "::", children, modules, features, out)


def api_surface(lib_rs_text, module_texts):
    """Sorted public names of a crate root; `module_texts` maps `a::b` to that module's source."""
    out = []
    _module_names("", ri.top_level_items(lib_rs_text), module_texts, [], out)
    return sorted(set(out))


def load_module_texts(root):
    """Map module path (`text`, `text::fonts`) to source text for every src/**/*.rs file."""
    src = root / "src"
    modules = {}
    for path in sorted(src.rglob("*.rs")):
        rel = path.relative_to(src)
        if rel.parts == ("lib.rs",) or rel.parts[0] == "bin" or rel.parts == ("main.rs",):
            continue
        parts = list(rel.with_suffix("").parts)
        if parts[-1] == "mod":
            parts.pop()
        modules["::".join(parts)] = path.read_text(encoding="utf-8")
    return modules


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--update", action="store_true",
                        help=f"rewrite scripts/{API_NAME} from the current source")
    parser.add_argument("--root", type=Path, default=ROOT, help="repository root (default: this repo)")
    args = parser.parse_args(argv)
    api_path = args.root / "scripts" / API_NAME
    try:
        lib = (args.root / "src" / "lib.rs").read_text(encoding="utf-8")
        names = api_surface(lib, load_module_texts(args.root))
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    if args.update:
        api_path.write_text("".join(n + "\n" for n in names), encoding="utf-8")
        print(f"wrote {len(names)} names to scripts/{API_NAME}")
        return 0
    try:
        expected = api_path.read_text(encoding="utf-8").splitlines()
    except OSError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    added = sorted(set(names) - set(expected))
    removed = sorted(set(expected) - set(names))
    if expected != sorted(expected) or len(set(expected)) != len(expected):
        print(f"scripts/{API_NAME} is not sorted and unique; run --update")
        return 1
    for n in added:
        print(f"+{n}")
    for n in removed:
        print(f"-{n}")
    if added or removed:
        print(f"{len(added)} added (not in scripts/{API_NAME}), {len(removed)} removed; "
              "run --update if intended")
        return 1
    print(f"{len(names)} public names match scripts/{API_NAME}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
