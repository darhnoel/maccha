#!/usr/bin/env python3
"""Record the CSS classes mermaid-cli writes, as a reference for `docs/css.md`.

Renders every `tests/css/mermaid/*.mmd` with mermaid-cli (`mmdc`) and writes
one line per distinct `(source, tag, class value)` to
`tests/css/mermaid-<version>-classes.txt`, where `<version>` is the mermaid
library's (not mermaid-cli's):

    <source stem><TAB><tag><TAB><class value>

Lines are sorted; class values are verbatim (token order and repeats as
mermaid wrote them). The file is a reference for people and reviewers: the
renderer copies class names from it by the rules in `docs/css.md`. It is not
read by any test, and this script is never run in CI, because mermaid-cli
needs a browser.

Exit codes: 0 written, 2 tool error (mmdc missing or failed on a source).

Usage: python3 scripts/mermaid_classes.py --mmdc node_modules/.bin/mmdc
       [--puppeteer-config FILE] [--sources DIR] [--out FILE]
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCES = ROOT / "tests" / "css" / "mermaid"
_TAG_WITH_CLASS = re.compile(r'<([A-Za-z][\w:.-]*)[^<>]*? class="([^"]*)"')


def extract(svg: str) -> list[tuple[str, str]]:
    """Sorted distinct `(tag, class value)` pairs of the elements of `svg`."""
    return sorted(set(_TAG_WITH_CLASS.findall(svg)))


def lines(stem: str, svg: str) -> list[str]:
    """The inventory lines of one source."""
    return [f"{stem}\t{tag}\t{classes}" for tag, classes in extract(svg)]


def mmdc_version(mmdc: str) -> str:
    """`mmdc --version`, e.g. `11.12.0`: the fallback when the library is not found."""
    out = subprocess.run([mmdc, "--version"], check=True, capture_output=True, text=True)
    return out.stdout.strip()


def mermaid_version(mmdc: str) -> "str | None":
    """Version of the mermaid library installed next to `mmdc`, if found.

    mermaid-cli and the mermaid library it drives are versioned apart
    (mermaid-cli 11.12.0 can run mermaid 11.16.0); the classes come from the
    library.
    """
    start = Path(mmdc).absolute()
    for parent in [*start.parents, *start.resolve().parents]:
        modules = parent if parent.name == "node_modules" else parent / "node_modules"
        package = modules / "mermaid" / "package.json"
        if package.is_file():
            return json.loads(package.read_text(encoding="utf-8")).get("version")
    return None


def render(mmdc: str, source: Path, puppeteer_config: "Path | None") -> str:
    """The SVG mermaid-cli writes for `source`; CalledProcessError on failure."""
    with tempfile.TemporaryDirectory(prefix="maccha-mmdc-") as d:
        out = Path(d) / "out.svg"
        cmd = [mmdc, "-q", "-i", str(source), "-o", str(out)]
        if puppeteer_config is not None:
            cmd += ["-p", str(puppeteer_config)]
        subprocess.run(cmd, check=True, capture_output=True)
        return out.read_text(encoding="utf-8")


def main(argv: "list[str] | None" = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--mmdc", required=True, help="path to the mermaid-cli binary")
    ap.add_argument("--puppeteer-config", type=Path, help="passed to mmdc as -p")
    ap.add_argument("--sources", type=Path, default=SOURCES, help="directory of *.mmd sources")
    ap.add_argument("--out", type=Path, help="output file (default: next to --sources)")
    args = ap.parse_args(argv)

    sources = sorted(args.sources.glob("*.mmd"))
    if not sources:
        print(f"error: no *.mmd under {args.sources}", file=sys.stderr)
        return 2
    try:
        version = mermaid_version(args.mmdc) or mmdc_version(args.mmdc)
        inventory: list[str] = []
        for source in sources:
            found = lines(source.stem, render(args.mmdc, source, args.puppeteer_config))
            if any("\terror-" in line for line in found):
                print(f"error: mermaid-cli drew an error page for {source.name}", file=sys.stderr)
                return 2
            inventory += found
    except (OSError, subprocess.CalledProcessError) as e:
        detail = getattr(e, "stderr", b"") or b""
        print(f"error: {e}\n{detail.decode('utf-8', errors='replace')[-2000:]}", file=sys.stderr)
        return 2

    out = args.out or args.sources.parent / f"mermaid-{version}-classes.txt"
    out.write_text("\n".join(inventory) + "\n", encoding="utf-8")
    print(f"{len(sources)} sources, {len(inventory)} lines -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
