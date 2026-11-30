import sys
from pathlib import Path

import mermaidrs

if sys.version_info >= (3, 11):
    import tomllib
else:  # pragma: no cover
    import tomli as tomllib

ROOT = Path(__file__).resolve().parents[2]


def test_version_matches_crate():
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    assert mermaidrs.__version__ == manifest["workspace"]["package"]["version"]
