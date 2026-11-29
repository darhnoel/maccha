#!/usr/bin/env python3
"""Keep `src/layout` calls from binding to a same-named helper through a glob import.

  check_layout_imports.py [--root DIR]
      Print every violation, then `<N> violations`. Exit 1 if N > 0.
  check_layout_imports.py [--root DIR] --bindings
      Print one sorted row per (file, homonym it calls):
      `<file>: <name> -> <defining file>|local|glob:<file>`.

Two rules:
  * A column-0 glob `use` is allowed only in a file of GLOB_ALLOWED (`X/mod.rs`
    matches an entry `X.rs`), a `tests.rs` file, a file under a `tests/`
    directory, or indented inside a module (a test module).
  * A *homonym* is a module-level (column-0) `fn`, `const` or `static` name
    defined in two or more non-test `src/layout/**/*.rs` files. A file that
    calls one must define it at column 0 or import it by name, and the named
    import must not reach it through a glob-importing module (for example
    `use super::NAME` where the parent has `use child::*`). A path-qualified
    call (`super::NAME(...)`) that resolves through a glob is also reported.

A call is `NAME(` (or the bare name, for an all-caps const or static) not
preceded by `.`, `::` or `fn `; comments, literals and `use` statements are
not scanned. Resolution follows named `use` re-exports up to depth 5 and
honours item visibility, so a private item is not seen through a parent's
glob of its module. Stdlib only.

Exit codes: 0 no violation, 1 violations, 2 tool error.
"""
import argparse
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_items as ri  # noqa: E402

REPO = Path(__file__).resolve().parents[1]
LAYOUT = PurePosixPath("src/layout")
MAX_DEPTH = 5

# Files allowed a column-0 glob `use`: the m2 set. Entries may only be removed.
GLOB_ALLOWED = frozenset({
    "src/layout/mod.rs",
    "src/layout/architecture.rs",
    "src/layout/block.rs",
    "src/layout/c4.rs",
    "src/layout/gantt.rs",
    "src/layout/gitgraph.rs",
    "src/layout/journey.rs",
    "src/layout/kanban.rs",
    "src/layout/mindmap.rs",
    "src/layout/sequence.rs",
    "src/layout/timeline.rs",
    "src/layout/treemap.rs",
    "src/layout/xychart.rs",
    "src/layout/flowchart/edge_pipeline.rs",
})

_VIS = r"pub(?:\s*\([^)]*\))?\s+"
_USE = re.compile(rf"^([ \t]*)({_VIS})?use\s+", re.M)
_DEF = re.compile(
    rf"^({_VIS})?(?:(?:default|const|async|unsafe|extern)\s+)*"
    r"(fn|struct|enum|union|trait|type|const|static|mod)\s+(?:mut\s+)?(?:r#)?(\w+)",
    re.M,
)
_INLINE_MOD = re.compile(r"\bmod\s+(\w+)\s*\{")
_TOKEN = re.compile(r"\w+|::|[{},*]")
_HOMONYM_KINDS = {"fn", "const", "static"}
_CAPS = re.compile(r"[A-Z][A-Z0-9_]*$")


@dataclass
class Use:
    line: int
    column0: bool
    vis: str  # "" for private
    name: str | None  # None for a glob
    path: list  # segments, normalised to the file's module scope


@dataclass
class FileInfo:
    rel: str
    module: list
    mask: str
    defs: dict = field(default_factory=dict)  # column-0 name -> (kind, vis)
    uses: list = field(default_factory=list)
    inline_mods: list = field(default_factory=list)  # (open, close, name)

    def inline_scope(self, offset):
        return [name for a, b, name in self.inline_mods if a < offset < b]


def module_path(rel):
    """`src/layout/a/b.rs` -> [layout, a, b]; `src/layout/a/mod.rs` -> [layout, a]."""
    parts = PurePosixPath(rel).parts
    if not parts or parts[0] != "src" or not parts[-1].endswith(".rs"):
        return None
    segs = list(parts[1:])
    segs[-1] = segs[-1][:-3]
    if segs[-1] == "mod" or (len(segs) == 1 and segs[0] in ("lib", "main")):
        segs.pop()
    return segs


def _is_test_file(rel):
    parts = PurePosixPath(rel).parts
    return parts[-1] == "tests.rs" or "tests" in parts[2:-1]


def _glob_allowed(rel):
    p = PurePosixPath(rel)
    if _is_test_file(rel) or rel in GLOB_ALLOWED:
        return True
    return p.name == "mod.rs" and str(p.parent) + ".rs" in GLOB_ALLOWED


def _parse_tree(tokens):
    """Expand a `use` tree into [(local name | None for a glob, [segments])]."""
    out = []
    pos = 0

    def tree(prefix):
        nonlocal pos
        segs = []
        while pos < len(tokens):
            tok = tokens[pos]
            if tok == "{":
                pos += 1
                while tokens[pos] != "}":
                    tree(prefix + segs)
                    if tokens[pos] == ",":
                        pos += 1
                pos += 1
                return
            if tok == "*":
                pos += 1
                out.append((None, prefix + segs))
                return
            if tok == "::":
                pos += 1
                continue
            if tok in (",", "}"):
                break
            if tok == "as" and segs:
                alias = tokens[pos + 1]
                pos += 2
                path = prefix + segs
                if path[-1] == "self":
                    path = path[:-1]
                if alias != "_":
                    out.append((alias, path))
                return
            segs.append(tok)
            pos += 1
        path = prefix + segs
        if path and path[-1] == "self":
            path = path[:-1]
        if path:
            out.append((path[-1], path))

    try:
        tree([])
    except IndexError:
        raise ValueError("unbalanced use tree") from None
    return out


def _normalise(segs, scope):
    """Rewrite a path written inside inline modules `scope` to the file's module scope."""
    depth = len(scope)
    if not depth or not segs or segs[0] not in ("self", "super"):
        return segs
    k = 0
    while k < len(segs) and segs[k] == "super":
        k += 1
    if segs[0] == "self":
        return ["self"] + scope + segs[1:]
    if k >= depth:
        rest = segs[depth:]
        return rest if k > depth else ["self"] + rest
    return ["self"] + scope[: depth - k] + segs[k:]


def parse_file(rel, text):
    try:
        mask = ri.code_mask(text)
    except ValueError as exc:
        raise ValueError(f"{rel}: {exc}") from None
    info = FileInfo(rel, module_path(rel), mask)
    for m in _INLINE_MOD.finditer(mask):
        open_ = m.end() - 1
        depth = 0
        for j in range(open_, len(mask)):
            if mask[j] == "{":
                depth += 1
            elif mask[j] == "}":
                depth -= 1
                if depth == 0:
                    info.inline_mods.append((open_, j, m.group(1)))
                    break
    for m in _DEF.finditer(mask):
        info.defs.setdefault(m.group(3), (m.group(2), _vis(m.group(1))))
    for m in _USE.finditer(mask):
        semi = mask.find(";", m.end())
        if semi < 0:
            raise ValueError(f"{rel}: line {mask.count(chr(10), 0, m.start()) + 1}: unterminated use")
        line = mask.count("\n", 0, m.start()) + 1
        scope = info.inline_scope(m.start())
        try:
            leaves = _parse_tree(_TOKEN.findall(mask[m.end():semi]))
        except ValueError as exc:
            raise ValueError(f"{rel}: line {line}: {exc}") from None
        for name, segs in leaves:
            info.uses.append(Use(line, not m.group(1), _vis(m.group(2)), name, _normalise(segs, scope)))
    return info


def _vis(text):
    return " ".join((text or "").split())


class Tree:
    def __init__(self, root):
        self.root = Path(root)
        self.cache = {}

    def info(self, rel):
        rel = str(rel)
        if rel not in self.cache:
            self.cache[rel] = parse_file(rel, (self.root / rel).read_text())
        return self.cache[rel]

    def layout_files(self):
        base = self.root / LAYOUT
        return sorted(str(p.relative_to(self.root).as_posix()) for p in base.rglob("*.rs"))

    def module_file(self, segs):
        if not segs:
            cands = ["src/lib.rs"]
        else:
            p = "/".join(segs)
            cands = [f"src/{p}.rs", f"src/{p}/mod.rs"]
        for c in cands:
            if (self.root / c).is_file():
                return c
        return None

    def absolute(self, from_module, segs):
        """Module path (from crate root) named by `segs` written in `from_module`, or None."""
        if not segs:
            return None
        if segs[0] == "crate":
            return list(segs[1:])
        if segs[0] in ("self", "super"):
            cur = list(from_module)
            i = 1 if segs[0] == "self" else 0
            while i < len(segs) and segs[i] == "super":
                if not cur:
                    return None
                cur.pop()
                i += 1
            return cur + list(segs[i:])
        if self.module_file(list(from_module) + [segs[0]]):
            return list(from_module) + list(segs)
        return None  # an extern crate, or an item that is not a module

    def visible(self, vis, owner, importer):
        """Is an item of visibility `vis` declared in module `owner` visible in `importer`?"""
        if vis in ("pub", "pub(crate)"):
            return True
        if vis in ("", "pub(self)"):
            scope = owner
        elif vis == "pub(super)":
            scope = owner[:-1]
        else:
            m = re.fullmatch(r"pub\(\s*in\s+([\w:\s]+)\)", vis)
            target = m.group(1).replace(" ", "").split("::") if m else []
            scope = self.absolute(owner, target) if m else None
            if scope is None:
                return True
        return importer[: len(scope)] == scope

    def resolve(self, from_file, use_path, depth=0):
        segs = use_path.split("::") if isinstance(use_path, str) else list(use_path)
        target = self.absolute(module_path(from_file), segs[:-1])
        if target is None or len(segs) < 2:
            return None
        rel = self.module_file(target)
        if rel is None:
            return None
        info = self.info(rel)
        name = segs[-1]
        if name in info.defs:
            return rel
        named = [u for u in info.uses if u.column0 and u.name == name]
        if named:
            if depth >= MAX_DEPTH:
                return None
            return self.resolve(rel, named[0].path, depth + 1)
        if self.through_globs(info, name, info.module, depth, {rel}):
            return f"glob:{rel}"
        return None

    def provides(self, info, name, importer, depth, seen):
        """Is `name` in the namespace of `info`'s module, visible to module `importer`?"""
        if depth > MAX_DEPTH:
            return False
        if name in info.defs:
            return self.visible(info.defs[name][1], info.module, importer)
        named = [u for u in info.uses if u.column0 and u.name == name]
        if named:
            return self.visible(named[0].vis, info.module, importer)
        return self.through_globs(info, name, importer, depth, seen)

    def through_globs(self, info, name, importer, depth, seen):
        """Does a column-0 glob of `info`, visible to `importer`, bring `name` into its module?"""
        for u in info.uses:
            if not u.column0 or u.name is not None or not self.visible(u.vis, info.module, importer):
                continue
            mod = self.absolute(info.module, u.path)
            rel = self.module_file(mod) if mod is not None else None
            if rel is None or rel in seen:
                continue
            if self.provides(self.info(rel), name, info.module, depth + 1, seen | {rel}):
                return True
        return False

    def homonyms(self):
        found = {}
        for rel in self.layout_files():
            if _is_test_file(rel):
                continue
            for name, (kind, _) in self.info(rel).defs.items():
                if kind in _HOMONYM_KINDS and name != "_":
                    found.setdefault(name, []).append(rel)
        return {k: v for k, v in sorted(found.items()) if len(v) > 1}

    def scan(self):
        """(violations, bindings rows) for the whole tree."""
        homonyms = self.homonyms()
        violations, rows = [], []
        for rel in self.layout_files():
            info = self.info(rel)
            if not _glob_allowed(rel):
                for line in sorted({u.line for u in info.uses if u.column0 and u.name is None}):
                    violations.append(f"{rel}:{line}: glob import outside a test module")
            code = _blank_uses(info.mask)
            named = {}
            for u in info.uses:
                if u.name is not None:
                    named.setdefault(u.name, u.path)
            for name in homonyms:
                caps = bool(_CAPS.match(name))
                tail = r"(?!\w)" if caps else r"\s*\("
                lead = r"(?<![\w.:])(?<!fn )(?<!const )(?<!static )(?<!mut )"
                calls = [m.start() for m in re.finditer(lead + re.escape(name) + tail, code)]
                if calls:
                    spans = [] if name in info.defs else _block_local_spans(info.mask, name)
                    if name in info.defs or all(any(a < c < b for a, b in spans) for c in calls):
                        rows.append(f"{rel}: {name} -> local")
                    elif name in named:
                        got = self.resolve(rel, named[name])
                        rows.append(f"{rel}: {name} -> {got or 'unresolved'}")
                        if got is None:
                            violations.append(f"{rel}: imports homonym `{name}` from "
                                              f"`{'::'.join(named[name])}`, which does not resolve")
                        elif got.startswith("glob:"):
                            violations.append(f"{rel}: imports homonym `{name}` through glob-importing "
                                              f"{got[5:]}; import it from its defining module")
                    else:
                        got = self.resolve(rel, ["self", name])
                        rows.append(f"{rel}: {name} -> {got or 'unresolved'}")
                        violations.append(f"{rel}: calls homonym `{name}` with no local definition "
                                          f"and no named import")
                qualified = re.compile(r"(?<![\w:])((?:\w+\s*::\s*)+)" + re.escape(name) + tail)
                for m in qualified.finditer(code):
                    segs = re.findall(r"\w+", m.group(1)) + [name]
                    got = self.resolve(rel, _normalise(segs, info.inline_scope(m.start())))
                    if got and got.startswith("glob:"):
                        msg = (f"{rel}: calls homonym `{name}` through glob-importing {got[5:]}; "
                               f"import it from its defining module")
                        if msg not in violations:
                            violations.append(msg)
        return violations, sorted(rows)


def _block_local_spans(mask, name):
    """Spans of the blocks (not impl or trait bodies) that define `name` as a nested item."""
    spans = []
    pattern = rf"^[ \t]+(?:{_VIS})?(?:(?:const|async|unsafe|extern)\s+)*(?:fn|const|static)\s+(?:mut\s+)?{re.escape(name)}\b"
    for m in re.finditer(pattern, mask, re.M):
        depth, open_ = 0, None
        for j in range(m.start() - 1, -1, -1):
            if mask[j] == "}":
                depth += 1
            elif mask[j] == "{":
                if depth == 0:
                    open_ = j
                    break
                depth -= 1
        if open_ is None:
            continue
        head_start = max(mask.rfind(ch, 0, open_) for ch in ";{}") + 1
        if re.search(r"\b(?:impl|trait)\b", mask[head_start:open_]):
            continue
        depth = 0
        for j in range(open_, len(mask)):
            if mask[j] == "{":
                depth += 1
            elif mask[j] == "}":
                depth -= 1
                if depth == 0:
                    spans.append((open_, j))
                    break
    return spans


def _blank_uses(mask):
    chars = list(mask)
    for m in _USE.finditer(mask):
        for k in range(m.start(), mask.find(";", m.end()) + 1):
            if chars[k] != "\n":
                chars[k] = " "
    return "".join(chars)


def _rel(root, path):
    path = Path(path)
    return (path.relative_to(root) if path.is_absolute() else path).as_posix()


def homonyms(root: Path) -> dict:
    """Module-level fn/const/static names defined in two or more non-test layout files."""
    return Tree(root).homonyms()


def use_bindings(path: Path, text: str) -> dict:
    """Local name -> `use` path for every named import of `text` (any scope).

    A `use` inside an inline module is rewritten to the file's module scope, so
    `mod tests { use super::x; }` gives `self::x`.
    """
    return {u.name: "::".join(u.path) for u in parse_file(str(path), text).uses if u.name is not None}


def resolve(root: Path, from_file: Path, use_path: str):
    """The file that defines `use_path` as written in `from_file`.

    `glob:<file>` when the name is found only through a glob of `<file>`, None
    when the path leaves `src/` or does not resolve.
    """
    return Tree(root).resolve(_rel(root, from_file), use_path)


def violations(root: Path) -> list:
    return Tree(root).scan()[0]


def bindings(root: Path) -> list:
    return Tree(root).scan()[1]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--root", default=str(REPO), help="repository root (default: this checkout)")
    parser.add_argument("--bindings", action="store_true", help="print the homonym bindings report")
    args = parser.parse_args(argv)
    try:
        found, rows = Tree(args.root).scan()
    except (OSError, ValueError) as exc:
        print(f"check_layout_imports: {exc}", file=sys.stderr)
        return 2
    if args.bindings:
        for row in rows:
            print(row)
        return 0
    for line in found:
        print(line)
    print(f"{len(found)} violations")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
