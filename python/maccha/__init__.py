"""Fast Mermaid diagram renderer in pure Rust (no browser)."""

from maccha._maccha import __version__
from maccha._api import render_png, render_svg
from maccha._errors import MermaidSyntaxError, MissingGlyphWarning, RenderError
from maccha._fonts import Fonts

__all__ = [
    "__version__",
    "render_svg",
    "render_png",
    "Fonts",
    "MermaidSyntaxError",
    "RenderError",
    "MissingGlyphWarning",
]
