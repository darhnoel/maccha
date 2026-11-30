"""Type-checked usage of the public API, run with `mypy --strict`.

Not collected by pytest (the name does not start with `test_`). Every line that
ends in `# type: ignore[...]` is a misuse the stubs must reject: with
`--warn-unused-ignores` (part of `--strict`) a stub that accepted it would leave
the ignore unused, and mypy would fail.
"""

import warnings
from pathlib import Path
from typing import Dict, List

import mermaidrs
from mermaidrs import (
    Fonts,
    MermaidSyntaxError,
    MissingGlyphWarning,
    RenderError,
    render_png,
    render_svg,
)

SRC = "flowchart LR\n  A --> B\n"

# Valid usage.
version: str = mermaidrs.__version__
svg: str = render_svg(SRC)
svg = render_svg(SRC, theme="dark", config={"themeVariables": {"fontSize": "12px"}})
svg = render_svg(SRC, fonts=Fonts(system=False), strict_fonts=True)
png: bytes = render_png(SRC)
png = render_png(SRC, scale=1.0, background="#ffffff", theme="forest", strict_fonts=False)
png = render_png(SRC, scale=2, background=None)
svg = render_svg(SRC, theme=None)
png = render_png(SRC, theme=None, config={"theme": "dark"})

fonts = Fonts(
    system=False,
    files=["a.ttf", Path("b.otf")],
    dirs=[Path("fonts")],
    data=[b"\x00"],
)
fonts_files: List[str] = [str(f) for f in fonts.files]

try:
    render_svg(SRC)
except MermaidSyntaxError as err:
    line: int = err.line
    col: int = err.col
    message: str = err.message
except RenderError as err:
    text: str = str(err)

with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    render_svg(SRC)
for item in caught:
    if isinstance(item.message, MissingGlyphWarning):
        script: str = item.message.script
        run: str = item.message.text

syntax_is_value_error: ValueError = MermaidSyntaxError(1, 0, "x")
render_is_exception: Exception = RenderError("x")
warning_is_user_warning: UserWarning = MissingGlyphWarning("x")
config: Dict[str, object] = {"flowchart": {"curve": "basis"}}
render_svg(SRC, config=config)

# Misuse the stubs must reject.
render_svg(1)  # type: ignore[arg-type]
render_svg(b"x")  # type: ignore[arg-type]
render_svg(SRC, "dark")  # type: ignore[call-arg]
render_svg(SRC, theme=1)  # type: ignore[arg-type]
render_png(SRC, theme=1)  # type: ignore[arg-type]
render_svg(SRC, strict_fonts="yes")  # type: ignore[arg-type]
render_svg(SRC, fonts="Noto")  # type: ignore[arg-type]
render_svg(SRC, config="{}")  # type: ignore[arg-type]
render_svg(SRC, nope=True)  # type: ignore[call-arg]
render_png(SRC, 2.0)  # type: ignore[call-arg]
render_png(SRC, scale="2")  # type: ignore[arg-type]
render_png(SRC, background=1)  # type: ignore[arg-type]
bad_svg: int = render_svg(SRC)  # type: ignore[assignment]
bad_png: str = render_png(SRC)  # type: ignore[assignment]
Fonts(system="yes")  # type: ignore[arg-type]
Fonts(data=["not bytes"])  # type: ignore[list-item]
Fonts(files=[1])  # type: ignore[list-item]
mermaidrs.render_gif(SRC)  # type: ignore[attr-defined]
bad_version: int = mermaidrs.__version__  # type: ignore[assignment]
