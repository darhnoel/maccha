#!/usr/bin/env python3
"""Print a fingerprint of the installed fonts, one line per font file.

Each line is "<sha256 of the file contents>  <path>", sorted by path. The SVG
snapshot gate stores this listing in tests/snapshots/ENVIRONMENT.txt and CI
diffs it before comparing snapshots, so a font that was added, removed, or
upgraded in place (same family and path, new glyph metrics) is reported as a
font-environment change instead of as hundreds of SVG differences.

With no arguments the font files come from `fc-list` (Linux reference runner).
"""

from __future__ import annotations

import argparse
import hashlib
import subprocess
import sys


def fingerprint(paths: list[str]) -> str:
    lines = []
    for path in sorted(set(paths)):
        with open(path, "rb") as handle:
            digest = hashlib.sha256(handle.read()).hexdigest()
        lines.append(f"{digest}  {path}")
    return "".join(f"{line}\n" for line in lines)


def installed_font_files() -> list[str]:
    output = subprocess.run(
        ["fc-list", "-f", "%{file}\\n"], check=True, capture_output=True, text=True
    ).stdout
    return [line for line in output.splitlines() if line]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("paths", nargs="*", help="font files (default: every file fc-list reports)")
    args = parser.parse_args()
    sys.stdout.write(fingerprint(args.paths or installed_font_files()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
