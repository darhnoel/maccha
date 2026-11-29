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

Usage: python3 scripts/compare_renders.py --base REF [--jobs N]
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


def render_one(binary: Path, root: Path, f: str) -> Result:
    """Run `mmdr -i <f>` with cwd=root."""
    p = subprocess.run([str(binary), "-i", f], cwd=root, capture_output=True)
    return (p.returncode, p.stdout, p.stderr)


def render_all(binary: Path, root: Path, files: list[str], jobs: int = 1) -> dict[str, Result]:
    """Run `mmdr -i <file>` for each file with cwd=root, on `jobs` threads.

    The dict keeps the order of `files`.
    """
    results = parallel_map(lambda f: render_one(binary, root, f), files, jobs)
    return dict(zip(files, results))


def _git(*args: str) -> None:
    subprocess.run(["git", *args], cwd=ROOT, check=True)


def add_worktree(ref: str) -> tuple[Path, Path]:
    """Check `ref` out into a temporary worktree outside the repo.

    Returns (tmp, tree); pass both to `remove_worktree` when done.
    """
    tmp = Path(tempfile.mkdtemp(prefix="mermaidrs-compare-"))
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


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="commit/ref to compare against")
    add_jobs_arg(ap)
    args = ap.parse_args()
    jobs = resolve_jobs(args.jobs)

    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    tmp = base_tree = None

    try:
        tmp, base_tree = add_worktree(args.base)
        # Separate target dirs, so the two builds can run side by side.
        base_bin, head_bin = parallel_map(
            lambda job: build(*job),
            [(base_tree, compare_dir / "target-base"), (ROOT, compare_dir / "target-head")],
            2,
        )
        files = corpus(ROOT)
        base = render_all(base_bin, ROOT, files, jobs)
        head = render_all(head_bin, ROOT, files, jobs)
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
    diffs = differences(base, head)
    for f in diffs:
        print(f"DIFF {f}")
    print(f"{len(files)} fixtures, {len(diffs)} differences")
    return exit_code(len(files), len(diffs))


if __name__ == "__main__":
    sys.exit(main())
