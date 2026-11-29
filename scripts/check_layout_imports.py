#!/usr/bin/env python3
"""Keep `src/layout` calls from binding to a same-named helper through a glob import.

  check_layout_imports.py [--root DIR]
      Print every violation, then `<N> violations`. Exit 1 if N > 0.
  check_layout_imports.py [--root DIR] --bindings
      Print one sorted row per (file, homonym it uses, binding):
      `<file>: <name> -> <defining file>|local|glob:<file>|cfg-gated`.

Two rules:
  * A column-0 glob `use` is allowed only in a file of GLOB_ALLOWED (`X/mod.rs`
    matches an entry `X.rs`), a `tests.rs` file, a file under a `tests/`
    directory, or indented inside a module (a test module).
  * A *homonym* is a module-level (column-0) `fn`, `const` or `static` name
    defined in two or more non-test `src/layout/**/*.rs` files. Every use of
    one must be covered by a definition or a named import in its scope, and
    the named import must not reach it through a glob-importing module (for
    example `use super::NAME` where the parent has `use child::*`). A
    path-qualified use (`super::NAME`, `alias::NAME`) that resolves through a
    glob is also reported.

A use is the bare name (a call `NAME(`, `NAME::<T>(`, or a value such as
`.any(NAME)`) not preceded by `.`, `::` or a binding keyword (`fn`, `let`,
`mut`, `const`, `static`) and not followed by `!`, `::name` or a single `:`.
Comments, literals and `use` statements are not scanned.

Scope: a block-local item or `use` covers uses in its block; an import inside
an inline module (`mod tests { }`) covers uses in that module; a column-0
definition or import covers the whole file. A `#[cfg(...)]`-gated definition
or import covers only uses under the same cfg (a `cfg(X)` / `cfg(not(X))`
pair of definitions counts as unconditional).

Resolution follows named `use` re-exports up to depth 5 and honours item
visibility, so a private item is not seen through a parent's glob of its
module. Stdlib only.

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
_CFG = re.compile(r"#\s*\[\s*cfg\s*\(")
_HOMONYM_KINDS = {"fn", "const", "static"}
# After a use of NAME: not part of a longer identifier, a macro, a path into NAME, or `NAME: T`.
_USE_TAIL = r"(?!\w)(?!\s*!)(?!\s*::\s*[A-Za-z_])(?!\s*:(?!:))"
_BINDING_KEYWORD = re.compile(r"(?<!\w)(?:fn|let|mut|const|static|struct|enum|union|trait|type|mod)$")
_PATH_BEFORE = re.compile(r"(?<![\w:])((?:\w+\s*::\s*)+)$")
_WINDOW = 256


@dataclass
class Use:
    line: int
    column0: bool
    vis: str  # "" for private
    name: str | None  # None for a glob
    path: list  # segments, normalised to the file's module scope
    scope: list  # inline modules the `use` sits in, outermost first
    block: tuple | None  # (open, close) of the enclosing non-module block, None at module level
    gate: tuple  # cfg attributes on the `use`

    @property
    def file_level(self):
        return self.block is None and not self.scope


@dataclass
class FileInfo:
    rel: str
    module: list
    text: str
    mask: str
    defs: dict = field(default_factory=dict)  # column-0 name -> (kind, vis), first definition
    def_gates: dict = field(default_factory=dict)  # column-0 name -> [cfg gate of each definition]
    uses: list = field(default_factory=list)
    inline_mods: list = field(default_factory=list)  # (open, close, name)
    _local_spans: dict = field(default_factory=dict)
    _site_gates: dict = field(default_factory=dict)

    def inline_scope(self, offset):
        return [name for a, b, name in self.inline_mods if a < offset < b]

    def local_spans(self, name):
        if name not in self._local_spans:
            self._local_spans[name] = _block_local_spans(self.mask, name)
        return self._local_spans[name]

    def site_gates(self, offset):
        """cfg attributes on every item or block enclosing `offset`."""
        if offset not in self._site_gates:
            gates = set()
            pos = offset
            while (open_ := _enclosing_open(self.mask, pos)) is not None:
                gates.update(_gates(self.text, self.mask, _header_start(self.mask, open_), open_))
                pos = open_
            self._site_gates[offset] = gates
        return self._site_gates[offset]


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


def _close(mask, open_):
    """Offset of the bracket closing `mask[open_]`, or None."""
    depth = 0
    for j in range(open_, len(mask)):
        if mask[j] in "([{":
            depth += 1
        elif mask[j] in ")]}":
            depth -= 1
            if depth == 0:
                return j
    return None


def _enclosing_open(mask, pos):
    """Offset of the innermost unclosed `{` before `pos`, or None at top level."""
    depth = 0
    for j in range(pos - 1, -1, -1):
        if mask[j] == "}":
            depth += 1
        elif mask[j] == "{":
            if depth == 0:
                return j
            depth -= 1
    return None


def _header_start(mask, pos):
    """Start of the statement or item header that ends at `pos` (after the last `;`, `{` or `}`)."""
    return max(mask.rfind(ch, 0, pos) for ch in ";{}") + 1


def _gates(text, mask, start, end):
    """The `#[cfg(...)]` attributes in `text[start:end]`, whitespace removed, sorted."""
    out = []
    for m in _CFG.finditer(mask, start, end):
        close = _close(mask, mask.index("[", m.start()))
        if close is not None:
            out.append("".join(text[m.start():close + 1].split()))
    return tuple(sorted(out))


def _gate_ok(gate, site):
    return set(gate) <= site


def _complementary(gates):
    """True when definitions under `cfg(X)` and `cfg(not(X))` together cover every build."""
    preds = {g[0][len("#[cfg("):-len(")]")] for g in gates if len(g) == 1}
    return any(f"not({p})" in preds for p in preds)


def parse_file(rel, text):
    try:
        mask = ri.code_mask(text)
    except ValueError as exc:
        raise ValueError(f"{rel}: {exc}") from None
    info = FileInfo(rel, module_path(rel), text, mask)
    for m in _INLINE_MOD.finditer(mask):
        close = _close(mask, m.end() - 1)
        if close is not None:
            info.inline_mods.append((m.end() - 1, close, m.group(1)))
    mod_opens = {a for a, _, _ in info.inline_mods}
    for m in _DEF.finditer(mask):
        info.defs.setdefault(m.group(3), (m.group(2), _vis(m.group(1))))
        gate = _gates(text, mask, _header_start(mask, m.start()), m.start())
        info.def_gates.setdefault(m.group(3), []).append(gate)
    for m in _USE.finditer(mask):
        semi = mask.find(";", m.end())
        line = mask.count("\n", 0, m.start()) + 1
        if semi < 0:
            raise ValueError(f"{rel}: line {line}: unterminated use")
        scope = info.inline_scope(m.start())
        open_ = _enclosing_open(mask, m.start())
        block = None if open_ is None or open_ in mod_opens else (open_, _close(mask, open_))
        gate = _gates(text, mask, _header_start(mask, m.start()), m.start())
        try:
            leaves = _parse_tree(_TOKEN.findall(mask[m.end():semi]))
        except ValueError as exc:
            raise ValueError(f"{rel}: line {line}: {exc}") from None
        for name, segs in leaves:
            info.uses.append(Use(line, not m.group(1), _vis(m.group(2)), name,
                                 _normalise(segs, scope), scope, block, gate))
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
        named = [u for u in info.uses if u.file_level and u.name == name]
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
        named = [u for u in info.uses if u.file_level and u.name == name]
        if named:
            return self.visible(named[0].vis, info.module, importer)
        return self.through_globs(info, name, importer, depth, seen)

    def through_globs(self, info, name, importer, depth, seen):
        """Does a file-level glob of `info`, visible to `importer`, bring `name` into its module?"""
        for u in info.uses:
            if not u.file_level or u.name is not None or not self.visible(u.vis, info.module, importer):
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

    def lookup(self, info, ident, offset):
        """What `ident` binds to at `offset`: ("local"|"path"|"gated"|"none", path or None).

        Innermost scope first: block-local items and imports, then imports of
        each enclosing inline module (reached from the inner one through its
        `use super::*`), then column-0 definitions and imports.
        """
        site = info.site_gates(offset)
        gated = False
        if any(a < offset < b for a, b in info.local_spans(ident)):
            return "local", None
        block_uses = [u for u in info.uses if u.name == ident and u.block and u.block[0] < offset < u.block[1]]
        for u in sorted(block_uses, key=lambda u: u.block[0], reverse=True):
            if _gate_ok(u.gate, site):
                return "path", u.path
            gated = True
        scope = info.inline_scope(offset)
        for k in range(len(scope), -1, -1):
            if k == 0 and ident in info.def_gates:
                gates = info.def_gates[ident]
                if any(_gate_ok(g, site) for g in gates) or _complementary(gates):
                    return "local", None
                gated = True
            for u in info.uses:
                if u.name == ident and u.block is None and u.scope == scope[:k]:
                    if _gate_ok(u.gate, site):
                        return "path", u.path
                    gated = True
        return ("gated" if gated else "none"), None

    def scan(self):
        """(violations, bindings rows) for the whole tree."""
        homonyms = self.homonyms()
        violations, rows = {}, set()
        for rel in self.layout_files():
            info = self.info(rel)
            if not _glob_allowed(rel):
                for line in sorted({u.line for u in info.uses if u.column0 and u.name is None}):
                    violations[f"{rel}:{line}: glob import outside a test module"] = None
            code = _blank_uses(info.mask)
            for name in homonyms:
                for m in re.finditer(r"(?<![\w'])" + re.escape(name) + _USE_TAIL, code):
                    window = code[max(0, m.start() - _WINDOW):m.start()]
                    before = window.rstrip()
                    if before.endswith(".") or _BINDING_KEYWORD.search(before):
                        continue
                    path = _PATH_BEFORE.search(window) if before.endswith("::") else None
                    if before.endswith("::"):
                        if path:
                            self._qualified(info, name, re.findall(r"\w+", path.group(1)), m.start(), violations)
                        continue
                    self._unqualified(info, name, m.start(), violations, rows)
        return list(violations), sorted(rows)

    def _unqualified(self, info, name, offset, violations, rows):
        rel = info.rel
        kind, path = self.lookup(info, name, offset)
        if kind == "local":
            rows.add(f"{rel}: {name} -> local")
        elif kind == "path":
            got = self.resolve(rel, path)
            # An import of the file's own definition (a test module's `use super::NAME`) is local.
            rows.add(f"{rel}: {name} -> {'local' if got == rel else got or 'unresolved'}")
            if got is None:
                violations[f"{rel}: imports homonym `{name}` from `{'::'.join(path)}`, which does not resolve"] = None
            elif got.startswith("glob:"):
                violations[f"{rel}: imports homonym `{name}` through glob-importing {got[5:]}; "
                           f"import it from its defining module"] = None
        elif kind == "gated":
            rows.add(f"{rel}: {name} -> cfg-gated")
            violations[f"{rel}: calls homonym `{name}` where its only definition or named import "
                       f"is cfg-gated"] = None
        else:
            got = self.resolve(rel, ["self", name])
            rows.add(f"{rel}: {name} -> {got or 'unresolved'}")
            violations[f"{rel}: calls homonym `{name}` with no local definition and no named import"] = None

    def _qualified(self, info, name, prefix, offset, violations):
        """`prefix::name`: resolve the first segment through the imports in scope, then the path."""
        if prefix[0] not in ("self", "super", "crate"):
            kind, path = self.lookup(info, prefix[0], offset)
            if kind == "path":
                segs = path + prefix[1:] + [name]
            else:
                segs = prefix + [name]
        else:
            segs = _normalise(prefix + [name], info.inline_scope(offset))
        got = self.resolve(info.rel, segs)
        if got and got.startswith("glob:"):
            violations[f"{info.rel}: calls homonym `{name}` through glob-importing {got[5:]}; "
                       f"import it from its defining module"] = None


def _block_local_spans(mask, name):
    """Spans of the blocks (not impl or trait bodies) that define `name` as a nested item."""
    spans = []
    pattern = rf"^[ \t]+(?:{_VIS})?(?:(?:const|async|unsafe|extern)\s+)*(?:fn|const|static)\s+(?:mut\s+)?{re.escape(name)}\b"
    for m in re.finditer(pattern, mask, re.M):
        open_ = _enclosing_open(mask, m.start())
        if open_ is None:
            continue
        if re.search(r"\b(?:impl|trait)\b", mask[_header_start(mask, open_):open_]):
            continue
        close = _close(mask, open_)
        if close is not None:
            spans.append((open_, close))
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
