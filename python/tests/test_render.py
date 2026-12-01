import json
import struct
import subprocess

import pytest

import maccha
from maccha import Fonts, MissingGlyphWarning, RenderError, render_png, render_svg

from conftest import CJK_DIR, JAPANESE, ROOT, corpus, read_fixture, run_mmdr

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
        assert hasattr(maccha, name), name


@pytest.mark.filterwarnings("ignore::maccha.MissingGlyphWarning")
def test_svg_matches_cli_for_every_fixture(mmdr_svgs):
    files = corpus()
    assert len(files) > 100
    mismatches = []
    for f in files:
        src = read_fixture(ROOT / f)
        cli = mmdr_svgs[f]
        try:
            ours = render_svg(src)
        except (maccha.MermaidSyntaxError, RenderError):
            if cli.returncode == 0:
                mismatches.append(f"{f}: python raised, mmdr succeeded")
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
    src = read_fixture(ROOT / fixture)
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
    assert render_svg(read_fixture(ROOT / "tests/fixtures/flowchart/basic.mmd")) == cli.stdout.decode()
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
    src = read_fixture(ROOT / fixture)
    ours = render_svg(src, config=cfg)
    assert "#ff0000" in ours
    assert ours != render_svg(src)
    cli = run_mmdr(mmdr, "-i", fixture, "-e", "svg", "-c", str(path))
    assert cli.returncode == 0, cli.stderr
    assert ours == cli.stdout.decode("utf-8")


def test_config_theme_applies_when_theme_not_given(mmdr, tmp_path):
    cfg = {"theme": "dark"}
    path = tmp_path / "cfg.json"
    path.write_text(json.dumps(cfg))
    fixture = "tests/fixtures/flowchart/basic.mmd"
    src = read_fixture(ROOT / fixture)
    ours = render_svg(src, config=cfg)
    assert ours != render_svg(src)
    cli = run_mmdr(mmdr, "-i", fixture, "-e", "svg", "-c", str(path))
    assert cli.returncode == 0, cli.stderr
    assert ours == cli.stdout.decode("utf-8")


def test_explicit_theme_wins_over_config(mmdr, tmp_path):
    cfg = {"theme": "dark"}
    path = tmp_path / "cfg.json"
    path.write_text(json.dumps(cfg))
    fixture = "tests/fixtures/flowchart/basic.mmd"
    src = read_fixture(ROOT / fixture)
    ours = render_svg(src, theme="forest", config=cfg)
    assert ours != render_svg(src, config=cfg)
    cli = run_mmdr(mmdr, "-i", fixture, "-e", "svg", "-t", "forest", "-c", str(path))
    assert cli.returncode == 0, cli.stderr
    assert ours == cli.stdout.decode("utf-8")
    # an explicit "default" is an override too
    assert render_svg(src, theme="default", config=cfg) == render_svg(src)


def test_crlf_fixture_matches_cli(mmdr, tmp_path):
    # mmdr reads the raw bytes, so a CRLF checkout (Windows autocrlf) must give
    # the same SVG from both. Gitgraph derives commit ids from the text.
    raw = (ROOT / "tests/fixtures/gitgraph/basic.mmd").read_bytes()
    crlf = raw.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    path = tmp_path / "crlf.mmd"
    path.write_bytes(crlf)
    assert b"\r\n" in path.read_bytes()
    cli = run_mmdr(mmdr, "-i", str(path), "-e", "svg")
    assert cli.returncode == 0, cli.stderr
    assert render_svg(read_fixture(path)) == cli.stdout.decode("utf-8")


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


def test_fonts_reuse_builds_the_font_set_once(tmp_path):
    native = maccha._maccha
    if not hasattr(native, "_debug_fontset_builds"):
        pytest.skip("built without the test-hooks feature: maturin develop --features test-hooks")
    src = "flowchart LR\n  A --> B\n"
    # A directory no other test uses, so the process-wide cache starts empty for it.
    fonts = Fonts(dirs=[tmp_path])
    before = native._debug_fontset_builds()
    first = render_svg(src, fonts=fonts)
    assert native._debug_fontset_builds() == before + 1
    # The same value, and an equal one, reuse the built set (SVG and PNG).
    assert render_svg(src, fonts=fonts) == first
    render_png(src, fonts=Fonts(dirs=[tmp_path]))
    assert native._debug_fontset_builds() == before + 1
    # A different spec builds its own.
    render_svg(src, fonts=Fonts(dirs=[tmp_path], system=False))
    assert native._debug_fontset_builds() == before + 2
    # Different font bytes are a different spec.
    render_svg(src, fonts=Fonts(data=[b"not a font"]))
    render_svg(src, fonts=Fonts(data=[b"not a font either"]))
    assert native._debug_fontset_builds() == before + 4
    render_svg(src, fonts=Fonts(data=[b"not a font"]))
    assert native._debug_fontset_builds() == before + 4


def test_theme_css_reaches_svg_and_png():
    src = "flowchart LR\n  A[a] --> B[b]\n"
    css = ".node rect{fill:#000000}"
    plain = render_svg(src)
    styled = render_svg(src, config={"themeCSS": css})
    assert "<style" not in plain
    assert "<style>" in styled
    assert ".node rect{fill:#000000}</style>" in styled
    assert render_png(src, config={"themeCSS": css}) != render_png(src)
    with pytest.raises(ValueError, match="unbalanced braces"):
        render_svg(src, config={"themeCSS": ".a{"})
