#!/usr/bin/env python3
"""Check that HEAD renders every fixture byte-identically to a base commit.

Builds `mmdr` at --base REF (in a temporary git worktree outside the repo,
so cargo never sees this checkout as a parent workspace) and at the current checkout, renders the whole fixture
corpus with both binaries from the current checkout's root, and compares exit
code, stdout and stderr. Prints one `DIFF <fixture>` line per difference, then
`<N> fixtures, <D> differences`; exits 1 if D > 0, 2 on a tool failure or an
empty corpus.

Both builds run concurrently and the fixtures render on `--jobs N` threads
(default: one per core); the report is the same as a serial run's.

`--strip-element-groups` removes the element wrappers (`<g ...
data-mmdr-kind=...>`, see `scripts/element_groups.py`) from both sides' SVG
before comparing, so wrappers are the only change it allows. `--format png`
renders with `-e png` and compares the PNG bytes, which are never stripped.

Usage: python3 scripts/compare_renders.py --base REF [--jobs N]
       [--strip-element-groups] [--strip-css-hooks] [--format svg|png]
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import TypeVar

sys.path.insert(0, str(Path(__file__).resolve().parent))
from element_groups import class_tokens, strip_bytes, strip_css_hooks_bytes  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
CORPUS_DIRS = (
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
    "tests/i18n/fixtures",
)

Result = tuple[int, bytes, bytes]
T = TypeVar("T")
R = TypeVar("R")


def default_jobs() -> int:
    """One worker per core."""
    return os.cpu_count() or 1


def parse_jobs(value: str) -> int:
    """argparse type for `--jobs N`: a positive integer."""
    try:
        jobs = int(value)
    except ValueError:
        raise argparse.ArgumentTypeError(f"--jobs needs an integer, got {value!r}") from None
    if jobs < 1:
        raise argparse.ArgumentTypeError(f"--jobs must be at least 1, got {jobs}")
    return jobs


def add_jobs_arg(parser: argparse.ArgumentParser) -> None:
    """Add `--jobs N` (default: one per core) to `parser`."""
    parser.add_argument(
        "--jobs",
        type=parse_jobs,
        default=None,
        metavar="N",
        help="parallel workers (default: one per core)",
    )


def resolve_jobs(jobs: "int | None") -> int:
    """The `--jobs` value, or one worker per core when it was not given."""
    return default_jobs() if jobs is None else jobs


def parallel_map(fn: Callable[[T], R], items: Iterable[T], jobs: int) -> list[R]:
    """`[fn(x) for x in items]` on `jobs` threads; results keep the input order.

    The first exception (in input order) propagates. With one job nothing is
    threaded.
    """
    items = list(items)
    if jobs <= 1 or len(items) <= 1:
        return [fn(x) for x in items]
    with ThreadPoolExecutor(max_workers=min(jobs, len(items))) as pool:
        return list(pool.map(fn, items))


def corpus(root: Path) -> list[str]:
    """Sorted repo-relative posix paths of every *.mmd under CORPUS_DIRS."""
    found = set()
    for d in CORPUS_DIRS:
        for p in (root / d).rglob("*.mmd"):
            found.add(p.relative_to(root).as_posix())
    return sorted(found)


def differences(base: dict[str, Result], head: dict[str, Result]) -> list[str]:
    """Sorted fixtures whose (exit code, stdout, stderr) differ."""
    return sorted(k for k in base.keys() | head.keys() if base.get(k) != head.get(k))


def exit_code(total: int, diffs: int) -> int:
    """2 for an empty corpus, 1 if any fixture differs, else 0."""
    if total == 0:
        return 2
    return 1 if diffs > 0 else 0


def cargo_build(worktree: Path, target_dir: Path, *args: str, profile: str = "release-fast") -> None:
    """Run `cargo build --locked --profile <profile> <args>` in `worktree`."""
    env = dict(os.environ, CARGO_TARGET_DIR=str(target_dir))
    subprocess.run(
        ["cargo", "build", "--locked", "--profile", profile, *args],
        cwd=worktree,
        env=env,
        check=True,
    )


def build(worktree: Path, target_dir: Path) -> Path:
    """Build mmdr (release-fast) in `worktree`; return the binary path."""
    cargo_build(worktree, target_dir, "--bin", "mmdr")
    return target_dir / "release-fast" / "mmdr"


def render_one(binary: Path, root: Path, f: str, fmt: str = "svg") -> Result:
    """Run `mmdr -i <f>` with cwd=root.

    For `fmt="png"` it runs `mmdr -i <f> -e png -o <tmp>.png` and returns the
    PNG file's bytes in place of stdout (empty if none was written).
    """
    if fmt == "svg":
        p = subprocess.run([str(binary), "-i", f], cwd=root, capture_output=True)
        return (p.returncode, p.stdout, p.stderr)
    with tempfile.TemporaryDirectory(prefix="maccha-png-") as d:
        out = Path(d) / "out.png"
        p = subprocess.run(
            [str(binary), "-i", f, "-e", fmt, "-o", str(out)], cwd=root, capture_output=True
        )
        return (p.returncode, out.read_bytes() if out.exists() else b"", p.stderr)


def render_all(
    binary: Path, root: Path, files: list[str], jobs: int = 1, fmt: str = "svg"
) -> dict[str, Result]:
    """Run `mmdr -i <file>` for each file with cwd=root, on `jobs` threads.

    The dict keeps the order of `files`.
    """
    results = parallel_map(lambda f: render_one(binary, root, f, fmt), files, jobs)
    return dict(zip(files, results))


def strip_results(results: dict[str, Result]) -> dict[str, Result]:
    """`results` with the element wrappers removed from every stdout."""
    return {k: (code, strip_bytes(out), err) for k, (code, out, err) in results.items()}


def lost_class_tokens(base: bytes, head: bytes) -> list[str]:
    """Class tokens that occur more often in `base` than in `head`, sorted.

    Classes may only be added: a token of the base that is gone from the head
    is a regression that stripping every class attribute would hide.
    """
    decode = lambda data: data.decode("utf-8", errors="surrogateescape")  # noqa: E731
    return sorted((class_tokens(decode(base)) - class_tokens(decode(head))).keys())


def lost_tokens(base: dict[str, Result], head: dict[str, Result]) -> dict[str, list[str]]:
    """Per fixture on both sides, its lost class tokens; fixtures with none are left out."""
    lost = {k: lost_class_tokens(base[k][1], head[k][1]) for k in base.keys() & head.keys()}
    return {k: v for k, v in lost.items() if v}


def strip_css_hook_results(results: dict[str, Result]) -> dict[str, Result]:
    """`results` with the CSS hooks removed from every stdout."""
    return {k: (code, strip_css_hooks_bytes(out), err) for k, (code, out, err) in results.items()}


def _git(*args: str) -> None:
    subprocess.run(["git", *args], cwd=ROOT, check=True)


def add_worktree(ref: str) -> tuple[Path, Path]:
    """Check `ref` out into a temporary worktree outside the repo.

    Returns (tmp, tree); pass both to `remove_worktree` when done.
    """
    tmp = Path(tempfile.mkdtemp(prefix="maccha-compare-"))
    tree = tmp / "base"
    try:
        _git("worktree", "prune")
        _git("worktree", "add", "--detach", str(tree), ref)
    except BaseException:
        remove_worktree(tmp, tree)
        raise
    return tmp, tree


def remove_worktree(tmp: Path, tree: Path) -> None:
    """Remove a worktree made by `add_worktree` and its temporary directory."""
    subprocess.run(
        ["git", "worktree", "remove", "--force", str(tree)],
        cwd=ROOT,
        capture_output=True,
    )
    shutil.rmtree(tmp, ignore_errors=True)
    subprocess.run(["git", "worktree", "prune"], cwd=ROOT, capture_output=True)


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="commit/ref to compare against")
    ap.add_argument(
        "--strip-element-groups",
        action="store_true",
        help="remove the element wrapper <g> tags from both sides' SVG before comparing",
    )
    ap.add_argument(
        "--strip-css-hooks",
        action="store_true",
        help="remove class attributes and !important style attributes from both sides' SVG "
        "before comparing; a class token the base has and the head lost is a difference",
    )
    ap.add_argument(
        "--format",
        choices=("svg", "png"),
        default="svg",
        help="output format to compare (default svg; png bytes are never stripped)",
    )
    add_jobs_arg(ap)
    return ap


def main(argv: "list[str] | None" = None) -> int:
    args = build_parser().parse_args(argv)
    if args.format == "png" and (args.strip_element_groups or args.strip_css_hooks):
        print(
            "error: --strip-element-groups and --strip-css-hooks apply to SVG only; "
            "PNG bytes are never stripped",
            file=sys.stderr,
        )
        return 2
    jobs = resolve_jobs(args.jobs)

    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    tmp = base_tree = None
    lost: dict[str, list[str]] = {}

    try:
        tmp, base_tree = add_worktree(args.base)
        # Separate target dirs, so the two builds can run side by side.
        base_bin, head_bin = parallel_map(
            lambda job: build(*job),
            [(base_tree, compare_dir / "target-base"), (ROOT, compare_dir / "target-head")],
            2,
        )
        files = corpus(ROOT)
        base = render_all(base_bin, ROOT, files, jobs, args.format)
        head = render_all(head_bin, ROOT, files, jobs, args.format)
        if args.strip_element_groups:
            base, head = strip_results(base), strip_results(head)
        if args.strip_css_hooks:
            lost = lost_tokens(base, head)
            base, head = strip_css_hook_results(base), strip_css_hook_results(head)
    except subprocess.CalledProcessError as e:
        cmd = " ".join(map(str, e.cmd))
        print(f"error: `{cmd}` failed with exit code {e.returncode}", file=sys.stderr)
        return 2
    finally:
        if tmp is not None and base_tree is not None:
            remove_worktree(tmp, base_tree)

    if not files:
        print("error: no fixtures found", file=sys.stderr)
        return exit_code(0, 0)
    diffs = sorted(set(differences(base, head)) | lost.keys())
    for f in diffs:
        print(f"DIFF {f}")
        for token in lost.get(f, []):
            print(f"  class token lost: {token}")
    print(f"{len(files)} fixtures, {len(diffs)} differences")
    return exit_code(len(files), len(diffs))


if __name__ == "__main__":
    sys.exit(main())
