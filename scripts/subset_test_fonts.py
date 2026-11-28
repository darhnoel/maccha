#!/usr/bin/env python3
"""Cut small CJK test fonts down to the characters the i18n fixtures use.

Reads every *.mmd under --fixtures, keeps those characters plus printable ASCII,
CJK punctuation (U+3000-U+303F) and fullwidth forms (U+FF01-U+FF60), and writes
NotoSans{JP,SC,KR}-Subset.otf to --out from NotoSans{JP,SC,KR}-Regular.otf in
--source. All OpenType layout features are kept so shaping is unchanged.

Requires fontTools (pip install fonttools) only when actually subsetting.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

REGIONS = ("JP", "SC", "KR")


def fixture_characters(fixtures: Path) -> set[str]:
    chars: set[str] = set()
    for path in sorted(fixtures.rglob("*.mmd")):
        chars.update(path.read_text(encoding="utf-8"))
    chars.update(chr(c) for c in range(0x20, 0x7F))
    chars.update(chr(c) for c in range(0x3000, 0x3040))
    chars.update(chr(c) for c in range(0xFF01, 0xFF61))
    return {c for c in chars if not c.isspace() or c == " "}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--fixtures", type=Path, required=True, help="directory of i18n .mmd fixtures")
    parser.add_argument("--source", type=Path, required=True, help="directory holding NotoSans{JP,SC,KR}-Regular.otf")
    parser.add_argument("--out", type=Path, required=True, help="output directory for the *-Subset.otf files")
    args = parser.parse_args()

    from fontTools import subset  # imported late so --help works without fontTools

    text = "".join(sorted(fixture_characters(args.fixtures)))
    args.out.mkdir(parents=True, exist_ok=True)
    for region in REGIONS:
        source = args.source / f"NotoSans{region}-Regular.otf"
        target = args.out / f"NotoSans{region}-Subset.otf"
        options = subset.Options()
        options.layout_features = ["*"]
        options.name_IDs = ["*"]
        options.notdef_outline = True
        options.glyph_names = False
        font = subset.load_font(str(source), options)
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(text=text)
        subsetter.subset(font)
        subset.save_font(font, str(target), options)
        print(f"{target}: {target.stat().st_size} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
