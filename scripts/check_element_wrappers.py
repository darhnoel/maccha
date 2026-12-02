#!/usr/bin/env python3
"""Check that element wrappers and CSS hooks are the only change to the SVG snapshots.

For every `tests/snapshots/*.snap`, the file with its element wrappers
stripped (`scripts/element_groups.py`) must equal the same file at `--base`
REF (`git show REF:<path>`), its wrappers stripped too, byte for byte, once the CSS hooks (class
attributes and `!important` style attributes) are removed from both. A snapshot that exists only now or
only at the base is a failure too, and so is a class token of the base that
is gone now. Prints one `DIFF <path>` line per failing snapshot (followed by
`  class token lost: <token>` lines); exits 0 if all match, 1 if any differ, 2 if git fails (for example
an unknown ref) or there are no snapshots.

Usage: python3 scripts/check_element_wrappers.py --base REF
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from element_groups import class_tokens, strip_bytes, strip_css_hooks_bytes  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOT_DIR = "tests/snapshots"


def git(root: Path, *args: str) -> bytes:
    """Run `git <args>` in `root`; CalledProcessError on failure."""
    return subprocess.run(["git", *args], cwd=root, check=True, capture_output=True).stdout


def base_snapshots(root: Path, ref: str) -> set[str]:
    """Repo-relative paths of the `*.snap` files at `ref`."""
    out = git(root, "ls-tree", "-r", "--name-only", ref, "--", SNAPSHOT_DIR + "/")
    return {p for p in out.decode("utf-8").splitlines() if p.endswith(".snap")}


def lost_class_tokens(base: bytes, current: bytes) -> list[str]:
    """Class tokens that occur more often in `base` than in `current`, sorted."""
    decode = lambda data: data.decode("utf-8", errors="surrogateescape")  # noqa: E731
    return sorted((class_tokens(decode(base)) - class_tokens(decode(current))).keys())


def check(root: Path, ref: str) -> tuple[int, dict[str, list[str]]]:
    """`(snapshots checked, {failing path: class tokens it lost})` under `root`.

    Classes may only be added: stripping every class attribute would hide a
    class of the base that is gone now, so that is checked on its own.
    """
    current = {
        p.relative_to(root).as_posix() for p in (root / SNAPSHOT_DIR).glob("*.snap")
    }
    base = base_snapshots(root, ref)
    failing: dict[str, list[str]] = {rel: [] for rel in current ^ base}
    for rel in sorted(current & base):
        current_bytes = (root / rel).read_bytes()
        base_bytes = git(root, "show", f"{ref}:{rel}")
        lost = lost_class_tokens(base_bytes, current_bytes)
        stripped = strip_css_hooks_bytes(strip_bytes(current_bytes))
        if lost or stripped != strip_css_hooks_bytes(strip_bytes(base_bytes)):
            failing[rel] = lost
    return len(current | base), dict(sorted(failing.items()))


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="commit/ref the snapshots must equal once stripped")
    args = ap.parse_args(argv)
    try:
        total, failing = check(root, args.base)
    except subprocess.CalledProcessError as e:
        detail = e.stderr.decode("utf-8", errors="replace").strip()
        print(f"error: `{' '.join(map(str, e.cmd))}` failed: {detail}", file=sys.stderr)
        return 2
    if total == 0:
        print("error: no snapshots found", file=sys.stderr)
        return 2
    for rel, lost in failing.items():
        print(f"DIFF {rel}")
        for token in lost:
            print(f"  class token lost: {token}")
    print(f"{total} snapshots, {len(failing)} differences")
    return 1 if failing else 0


if __name__ == "__main__":
    sys.exit(main())
