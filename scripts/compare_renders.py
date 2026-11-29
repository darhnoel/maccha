#!/usr/bin/env python3
"""Check that HEAD renders every fixture byte-identically to a base commit.

Builds `mmdr` at --base REF (in a temporary git worktree outside the repo,
so cargo never sees this checkout as a parent workspace) and at the current checkout, renders the whole fixture
corpus with both binaries from the current checkout's root, and compares exit
code, stdout and stderr. Prints one `DIFF <fixture>` line per difference, then
`<N> fixtures, <D> differences`; exits 1 if D > 0, 2 on a tool failure or an
empty corpus.

Usage: python3 scripts/compare_renders.py --base REF
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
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


def render_all(binary: Path, root: Path, files: list[str]) -> dict[str, Result]:
    """Run `mmdr -i <file>` for each file with cwd=root."""
    out: dict[str, Result] = {}
    for f in files:
        p = subprocess.run([str(binary), "-i", f], cwd=root, capture_output=True)
        out[f] = (p.returncode, p.stdout, p.stderr)
    return out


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
    args = ap.parse_args()

    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    tmp = base_tree = None

    try:
        tmp, base_tree = add_worktree(args.base)
        base_bin = build(base_tree, compare_dir / "target-base")
        head_bin = build(ROOT, compare_dir / "target-head")
        files = corpus(ROOT)
        base = render_all(base_bin, ROOT, files)
        head = render_all(head_bin, ROOT, files)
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
