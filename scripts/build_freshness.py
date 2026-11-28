#!/usr/bin/env python3
"""Decide whether a built binary is older than the Rust sources it is built from.

Shared by the benchmark and quality scripts that rebuild `mmdr` on demand. The
sources live in the root `src/` (the `mermaidrs` library) and in `crates/` (the
`mmdr` CLI and any future workspace members).
"""

from __future__ import annotations

import argparse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE_ROOTS = (ROOT / "src", ROOT / "crates")


def sources_newer_than(binary: Path, roots: list[Path] | tuple[Path, ...] = SOURCE_ROOTS) -> bool:
    """True when any `*.rs` or `Cargo.toml` file under `roots` is newer than `binary`.

    Cargo.toml is included so that a manifest change under `crates/*/` (for
    example `crates/mmdr/Cargo.toml`) also triggers a rebuild.
    """
    stamp = binary.stat().st_mtime
    for root in roots:
        if not root.exists():
            continue
        for pattern in ("*.rs", "Cargo.toml"):
            for path in root.rglob(pattern):
                if path.stat().st_mtime > stamp:
                    return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="built binary to compare against")
    args = parser.parse_args()
    if not args.binary.exists() or sources_newer_than(args.binary):
        print("stale")
        return 1
    print("fresh")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
