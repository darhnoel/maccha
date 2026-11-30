"""Fast Mermaid diagram renderer in pure Rust (no browser)."""

from mermaidrs._mermaidrs import __version__
from mermaidrs._api import render_png, render_svg
from mermaidrs._errors import MermaidSyntaxError, MissingGlyphWarning, RenderError
from mermaidrs._fonts import Fonts

__all__ = [
    "__version__",
    "render_svg",
    "render_png",
    "Fonts",
    "MermaidSyntaxError",
    "RenderError",
    "MissingGlyphWarning",
]
