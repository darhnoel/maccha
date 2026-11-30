import json
import struct
import subprocess

import pytest

import mermaidrs
from mermaidrs import Fonts, MissingGlyphWarning, RenderError, render_png, render_svg

from conftest import CJK_DIR, JAPANESE, ROOT, corpus, run_mmdr

PNG_FIXTURES = [
    "tests/fixtures/flowchart/basic.mmd",
    "tests/fixtures/sequence/basic.mmd",
    "tests/fixtures/class/basic.mmd",
    "tests/fixtures/pie/basic.mmd",
    "tests/fixtures/state/basic.mmd",
]


def png_size(data):
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    return struct.unpack(">II", data[16:24])


def test_public_names():
    for name in (
        "render_svg",
        "render_png",
        "Fonts",
        "MermaidSyntaxError",
        "RenderError",
        "MissingGlyphWarning",
        "__version__",
    ):
        assert hasattr(mermaidrs, name), name


# The library's strict validator (`mermaidrs::render`, hence `render_svg`)
# rejects these valid diagrams, while the CLI's lenient parser renders them.
# This is a validator limitation in the Rust core, not a Python difference;
# when the validator is fixed this test fails and the entry must be removed.
STRICT_VALIDATOR_REJECTS = {
    "benches/fixtures/flowchart_flow_direction_backtrack.mmd",  # node id `END`
    "docs/comparison_sources/class_full.mmd",  # `<<abstract>>` annotation
    "docs/comparison_sources/class_interface.mmd",  # `<<interface>>` annotation
    "docs/comparison_sources/class_patterns.mmd",  # `<<interface>>` annotation
}


@pytest.mark.filterwarnings("ignore::mermaidrs.MissingGlyphWarning")
def test_svg_matches_cli_for_every_fixture(mmdr_svgs):
    files = corpus()
    assert len(files) > 100
    mismatches = []
    for f in files:
        src = (ROOT / f).read_text(encoding="utf-8")
        cli = mmdr_svgs[f]
        try:
            ours = render_svg(src)
        except (mermaidrs.MermaidSyntaxError, RenderError):
            if cli.returncode == 0 and f not in STRICT_VALIDATOR_REJECTS:
                mismatches.append(f"{f}: python raised, mmdr succeeded")
            continue
        if f in STRICT_VALIDATOR_REJECTS:
            mismatches.append(f"{f}: no longer rejected; drop it from STRICT_VALIDATOR_REJECTS")
            continue
        if cli.returncode != 0:
            mismatches.append(f"{f}: mmdr failed (exit {cli.returncode}), python rendered")
        elif ours != cli.stdout.decode("utf-8"):
            mismatches.append(f"{f}: svg differs")
    assert not mismatches, "\n".join(mismatches)


@pytest.mark.parametrize("fixture", PNG_FIXTURES)
def test_png_scale_1_matches_cli_png(mmdr, fixture, tmp_path):
    out = tmp_path / "out.png"
    p = run_mmdr(mmdr, "-i", fixture, "-e", "png", "-o", str(out))
    assert p.returncode == 0, p.stderr
    src = (ROOT / fixture).read_text(encoding="utf-8")
    assert render_png(src, scale=1.0) == out.read_bytes()


def test_png_scale_2_doubles_size():
    src = "flowchart LR\n  A --> B\n"
    w1, h1 = png_size(render_png(src, scale=1.0))
    w2, h2 = png_size(render_png(src, scale=2.0))
    assert (w2, h2) == (2 * w1, 2 * h1)
    # the default scale is 2.0
    assert png_size(render_png(src)) == (w2, h2)


def test_huge_scale_raises_render_error():
    # A scale that asks for a ~10^8 pixel side is an error, not an allocator abort.
    with pytest.raises(RenderError, match="too large"):
        render_png("flowchart LR\n  A --> B\n", scale=1e6)


def test_png_background():
    src = "flowchart LR\n  A --> B\n"
    transparent = render_png(src, scale=1.0, background="#00000000")
    opaque = render_png(src, scale=1.0, background="#ff0000")
    assert transparent != opaque
    assert png_size(transparent) == png_size(opaque)
    with pytest.raises(RenderError):
        render_png(src, background="white")


@pytest.mark.parametrize("theme", ["default", "dark", "forest", "neutral", "modern"])
def test_theme_names(theme):
    svg = render_svg("flowchart LR\n  A --> B\n", theme=theme)
    assert svg.startswith("<svg")


def test_theme_names_differ_and_default_is_cli_default(mmdr):
    src = "flowchart LR\n  A --> B\n"
    cli = run_mmdr(mmdr, "-i", "tests/fixtures/flowchart/basic.mmd", "-e", "svg")
    assert render_svg((ROOT / "tests/fixtures/flowchart/basic.mmd").read_text()) == cli.stdout.decode()
    assert render_svg(src, theme="dark") != render_svg(src)
    assert render_svg(src, theme="modern") != render_svg(src)


def test_unknown_theme_names_valid_ones():
    with pytest.raises(ValueError, match="forest"):
        render_svg("flowchart LR\n  A --> B\n", theme="nope")


def test_config_dict_applies_like_cli(mmdr, tmp_path):
    cfg = {"themeVariables": {"primaryColor": "#ff0000"}}
    path = tmp_path / "cfg.json"
    path.write_text(json.dumps(cfg))
    fixture = "tests/fixtures/flowchart/basic.mmd"
    src = (ROOT / fixture).read_text(encoding="utf-8")
    ours = render_svg(src, config=cfg)
    assert "#ff0000" in ours
    assert ours != render_svg(src)
    cli = run_mmdr(mmdr, "-i", fixture, "-e", "svg", "-c", str(path))
    assert cli.returncode == 0, cli.stderr
    assert ours == cli.stdout.decode("utf-8")


def test_init_directive_wins_over_config():
    src = '%%{init: {"themeVariables": {"primaryColor": "#00ff00"}}}%%\nflowchart LR\n  A --> B\n'
    svg = render_svg(src, config={"themeVariables": {"primaryColor": "#ff0000"}})
    assert "#00ff00" in svg
    assert "#ff0000" not in svg


@pytest.mark.filterwarnings("error")
def test_missing_glyphs_do_not_warn_for_default_fonts():
    render_svg("flowchart LR\n  A --> B\n")


def test_missing_glyphs_warn_and_strict_raises():
    fonts = Fonts(system=False)
    with pytest.warns(MissingGlyphWarning) as record:
        svg = render_svg(JAPANESE, fonts=fonts)
    assert svg.startswith("<svg")
    assert len(record) == len({str(w.message) for w in record})
    assert record[0].filename == __file__
    assert record[0].message.script
    with pytest.raises(RenderError, match="missing glyphs"):
        render_svg(JAPANESE, fonts=fonts, strict_fonts=True)
    with pytest.raises(RenderError):
        render_png(JAPANESE, fonts=fonts, strict_fonts=True)


@pytest.mark.filterwarnings("error")
def test_fonts_files_and_dirs():
    svg = render_svg(JAPANESE, fonts=Fonts(system=False, dirs=[str(CJK_DIR)]))
    assert svg.startswith("<svg")
    jp = CJK_DIR / "NotoSansJP-Subset.otf"
    render_svg(JAPANESE, fonts=Fonts(system=False, files=[str(jp)]))
    render_svg(JAPANESE, fonts=Fonts(system=False, data=[jp.read_bytes()]))
    # pathlib paths work too
    render_svg(JAPANESE, fonts=Fonts(system=False, dirs=[CJK_DIR]))


def test_fonts_missing_paths_raise_value_error():
    with pytest.raises(ValueError, match="no-such-font.ttf"):
        render_svg("flowchart LR\n  A --> B\n", fonts=Fonts(files=["no-such-font.ttf"]))
    with pytest.raises(ValueError, match="no-such-dir"):
        render_svg("flowchart LR\n  A --> B\n", fonts=Fonts(dirs=["no-such-dir"]))
    with pytest.raises(ValueError, match="no-such-dir"):
        render_png("flowchart LR\n  A --> B\n", fonts=Fonts(dirs=["no-such-dir"]))


def test_fonts_is_frozen_dataclass():
    f = Fonts()
    assert (f.system, f.files, f.dirs, f.data) == (True, [], [], [])
    with pytest.raises(Exception):
        f.system = False  # type: ignore[misc]


@pytest.mark.parametrize("scale", [0, -1, float("nan"), float("inf"), float("-inf")])
def test_bad_scale(scale):
    with pytest.raises(ValueError, match="scale"):
        render_png("flowchart LR\n  A --> B\n", scale=scale)


def test_bad_arguments():
    with pytest.raises(TypeError):
        render_svg("flowchart LR\n  A --> B\n", config=[1])  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        render_png("flowchart LR\n  A --> B\n", config="{}")  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        render_svg("flowchart LR\n  A --> B\n", "dark")  # type: ignore[misc]
    with pytest.raises(TypeError):
        render_svg(b"flowchart LR\n  A --> B\n")  # type: ignore[arg-type]
    with pytest.raises(TypeError):
        render_svg("flowchart LR\n  A --> B\n", fonts="x")  # type: ignore[arg-type]


def test_invalid_config_value():
    with pytest.raises(ValueError, match="config"):
        render_svg("flowchart LR\n  A --> B\n", config={"themeVariables": 3})
