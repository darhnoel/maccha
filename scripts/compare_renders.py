#!/usr/bin/env python3
"""Check that HEAD renders every fixture byte-identically to a base commit.

Builds `mmdr` at --base REF (in a temporary git worktree under
target/compare/base) and at the current checkout, renders the whole fixture
corpus with both binaries from the current checkout's root, and compares exit
code, stdout and stderr. Prints one `DIFF <fixture>` line per difference, then
`<N> fixtures, <D> differences`; exits 1 if D > 0.

Usage: python3 scripts/compare_renders.py --base REF
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CORPUS_DIRS = (
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
    "tests/i18n/fixtures",
)

Result = tuple[int, bytes, bytes]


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


def build(worktree: Path, target_dir: Path) -> Path:
    """Build mmdr (release-fast) in `worktree`; return the binary path."""
    env = dict(os.environ, CARGO_TARGET_DIR=str(target_dir))
    subprocess.run(
        ["cargo", "build", "--locked", "--profile", "release-fast", "--bin", "mmdr"],
        cwd=worktree,
        env=env,
        check=True,
    )
    return target_dir / "release-fast" / "mmdr"


def render_all(binary: Path, root: Path, files: list[str]) -> dict[str, Result]:
    """Run `mmdr -i <file>` for each file with cwd=root."""
    out: dict[str, Result] = {}
    for f in files:
        p = subprocess.run([str(binary), "-i", f], cwd=root, capture_output=True)
        out[f] = (p.returncode, p.stdout, p.stderr)
    return out


def _git(*args: str) -> None:
    subprocess.run(["git", *args], cwd=ROOT, check=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="commit/ref to compare against")
    args = ap.parse_args()

    compare_dir = ROOT / "target" / "compare"
    base_tree = compare_dir / "base"
    compare_dir.mkdir(parents=True, exist_ok=True)

    # Remove a stale worktree left by an interrupted run.
    if base_tree.exists():
        subprocess.run(
            ["git", "worktree", "remove", "--force", str(base_tree)],
            cwd=ROOT,
            capture_output=True,
        )
    _git("worktree", "prune")

    try:
        _git("worktree", "add", "--detach", str(base_tree), args.base)
        base_bin = build(base_tree, compare_dir / "target-base")
        head_bin = build(ROOT, compare_dir / "target-head")
        files = corpus(ROOT)
        base = render_all(base_bin, ROOT, files)
        head = render_all(head_bin, ROOT, files)
    finally:
        subprocess.run(
            ["git", "worktree", "remove", "--force", str(base_tree)],
            cwd=ROOT,
            capture_output=True,
        )

    diffs = differences(base, head)
    for f in diffs:
        print(f"DIFF {f}")
    print(f"{len(files)} fixtures, {len(diffs)} differences")
    return 1 if diffs else 0


if __name__ == "__main__":
    sys.exit(main())
