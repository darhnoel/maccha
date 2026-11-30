"""Shared fixtures: the mmdr binary and the fixture corpus the CLI is compared on."""

import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
MMDR = ROOT / "target" / "release-fast" / ("mmdr.exe" if sys.platform == "win32" else "mmdr")
# Same corpus as scripts/compare_renders.py.
CORPUS_DIRS = (
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
    "tests/i18n/fixtures",
)

# Every character of this fixture is in the subsetted fonts of tests/fonts/NotoSansCJK.
JAPANESE = (ROOT / "tests" / "i18n" / "fixtures" / "ja" / "flowchart.mmd").read_text(
    encoding="utf-8"
)
CJK_DIR = ROOT / "tests" / "fonts" / "NotoSansCJK"


def read_fixture(path):
    """A fixture's text exactly as `mmdr -i` reads it: the bytes, CRLF kept.

    `Path.read_text` would turn the CRLF of a Windows checkout into LF.
    """
    return Path(path).read_bytes().decode("utf-8")


def corpus():
    found = set()
    for d in CORPUS_DIRS:
        for p in (ROOT / d).rglob("*.mmd"):
            found.add(p.relative_to(ROOT).as_posix())
    return sorted(found)


@pytest.fixture(scope="session")
def mmdr():
    if not MMDR.exists():
        pytest.skip(
            f"{MMDR} not built; run: cargo build --locked --profile release-fast -p mmdr"
        )
    return MMDR


def run_mmdr(binary, *args):
    return subprocess.run(
        [str(binary), *args], cwd=ROOT, capture_output=True, check=False
    )


@pytest.fixture(scope="session")
def mmdr_svgs(mmdr):
    """{fixture path: CompletedProcess} for `mmdr -i f -e svg`, rendered in parallel."""
    files = corpus()
    with ThreadPoolExecutor() as pool:
        results = list(
            pool.map(lambda f: run_mmdr(mmdr, "-i", f, "-e", "svg"), files)
        )
    return dict(zip(files, results))
