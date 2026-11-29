#!/usr/bin/env python3
"""Render every i18n fixture of one language to PNG and write an HTML contact sheet.

Renders each `tests/i18n/fixtures/<lang>/*.mmd` with the `mmdr` binary at its
default settings (bundled plus system fonts) to `DIR/<stem>.png`, then writes
`DIR/index.html`: one card per fixture, sorted by stem, with the PNG and the
fixture source. Open it to check line breaks and glyph clusters by eye.

Usage: python3 scripts/contact_sheet.py --lang km [--mmdr PATH] --out DIR

Exit codes: 0 ok, 2 tool error (binary missing, unknown language, a render
failed; the failing fixture is named on stderr).
"""

from __future__ import annotations

import argparse
import html
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MMDR = "target/release-fast/mmdr"
BUILD_HINT = "cargo build --profile release-fast -p mmdr"

PAGE = """<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>i18n contact sheet: {lang}</title>
<style>
body {{ font-family: system-ui, sans-serif; margin: 16px; background: #f4f5f7; color: #1c2430; }}
h1 {{ font-size: 20px; }}
.card {{ background: #fff; border: 1px solid #d5d9e0; border-radius: 6px; margin: 0 0 20px; padding: 12px; }}
.card h2 {{ font-size: 15px; margin: 0 0 8px; }}
.card img {{ max-width: 100%; height: auto; border: 1px solid #e5e8ee; }}
pre {{ background: #f4f5f7; padding: 8px; overflow-x: auto; white-space: pre-wrap; }}
</style>
</head>
<body>
<h1>i18n contact sheet: {lang} ({count} fixtures)</h1>
{cards}
</body>
</html>
"""

CARD = """<section class="card" id="{stem}">
<h2>{stem}</h2>
<img src="{stem}.png" alt="{stem}">
<pre>{source}</pre>
</section>
"""


def fixtures(root: Path, lang: str) -> list[Path]:
    """The language's fixtures, sorted by stem."""
    return sorted((root / "tests" / "i18n" / "fixtures" / lang).glob("*.mmd"), key=lambda p: p.stem)


def render_page(lang: str, sources: dict[str, str]) -> str:
    """The HTML page for `{stem: fixture source}`, cards sorted by stem."""
    cards = "".join(
        CARD.format(stem=html.escape(stem), source=html.escape(sources[stem]))
        for stem in sorted(sources)
    )
    return PAGE.format(lang=html.escape(lang), count=len(sources), cards=cards)


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--lang", required=True, help="fixture set, e.g. km or km-en")
    parser.add_argument("--mmdr", help=f"mmdr binary (default: {DEFAULT_MMDR})")
    parser.add_argument("--out", required=True, help="output directory")
    args = parser.parse_args(argv)

    mmdr = Path(args.mmdr) if args.mmdr else root / DEFAULT_MMDR
    if not mmdr.is_file():
        print(f"error: mmdr binary not found: {mmdr}\nbuild it with: {BUILD_HINT}", file=sys.stderr)
        return 2
    files = fixtures(root, args.lang)
    if not files:
        print(f"error: no fixtures for language {args.lang!r} under tests/i18n/fixtures/", file=sys.stderr)
        return 2

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    sources: dict[str, str] = {}
    for fixture in files:
        png = out / f"{fixture.stem}.png"
        try:
            run = subprocess.run(
                [str(mmdr), "-i", str(fixture), "-o", str(png), "-e", "png"],
                capture_output=True,
                text=True,
            )
        except OSError as err:
            print(f"error: cannot run {mmdr}: {err}", file=sys.stderr)
            return 2
        if run.returncode != 0 or not png.is_file():
            print(
                f"error: rendering {fixture.name} failed (exit {run.returncode}):\n{run.stderr.strip()}",
                file=sys.stderr,
            )
            return 2
        sources[fixture.stem] = fixture.read_text(encoding="utf-8")

    (out / "index.html").write_text(render_page(args.lang, sources), encoding="utf-8")
    print(f"{len(sources)} cards: {out / 'index.html'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
