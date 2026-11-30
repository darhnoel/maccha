"""The public render functions."""

from __future__ import annotations

import json
import math
import os
import warnings
from typing import Any, Dict, List, Optional, Tuple

from mermaidrs import _mermaidrs
from mermaidrs._errors import MissingGlyphWarning
from mermaidrs._fonts import Fonts

THEMES = ("default", "dark", "forest", "neutral", "modern")

_Spec = Optional[Tuple[bool, List[str], List[str], List[bytes]]]


def _check_src(src: object) -> None:
    if not isinstance(src, str):
        raise TypeError(f"src must be str, not {type(src).__name__}")


def _check_theme(theme: object) -> Optional[str]:
    if theme is None:
        return None
    if not isinstance(theme, str):
        raise TypeError(f"theme must be str, not {type(theme).__name__}")
    if theme not in THEMES:
        raise ValueError(f"unknown theme {theme!r}; valid themes: {', '.join(THEMES)}")
    return theme


def _config_json(config: object) -> Optional[str]:
    if config is None:
        return None
    if not isinstance(config, dict):
        raise TypeError(f"config must be a dict or None, not {type(config).__name__}")
    return json.dumps(config)


def _path(kind: str, value: object, want_dir: bool) -> str:
    if not isinstance(value, (str, os.PathLike)):
        raise TypeError(f"Fonts.{kind} entries must be str or path-like, not {type(value).__name__}")
    path = os.fspath(value)
    ok = os.path.isdir(path) if want_dir else os.path.isfile(path)
    if not ok:
        what = "directory" if want_dir else "file"
        raise ValueError(f"font {what} not found: {path}")
    return path


def _fonts_spec(fonts: object) -> _Spec:
    if fonts is None:
        return None
    if not isinstance(fonts, Fonts):
        raise TypeError(f"fonts must be Fonts or None, not {type(fonts).__name__}")
    files = [_path("files", f, False) for f in fonts.files]
    dirs = [_path("dirs", d, True) for d in fonts.dirs]
    data = []
    for blob in fonts.data:
        if not isinstance(blob, (bytes, bytearray, memoryview)):
            raise TypeError(f"Fonts.data entries must be bytes, not {type(blob).__name__}")
        data.append(bytes(blob))
    return (bool(fonts.system), files, dirs, data)


def _warn(warns: List[Tuple[str, str]], stacklevel: int) -> None:
    for script, text in warns:
        warnings.warn(
            MissingGlyphWarning(f'missing glyphs for {script} text "{text}"', script, text),
            stacklevel=stacklevel + 1,
        )


def render_svg(
    src: str,
    *,
    theme: Optional[str] = None,
    config: Optional[Dict[str, Any]] = None,
    fonts: Optional[Fonts] = None,
    strict_fonts: bool = False,
) -> str:
    """Render Mermaid source to an SVG string.

    The result equals what ``mmdr -e svg`` prints for the same diagram.

    ``theme`` is ``None`` (the default), or one of ``"default"``, ``"dark"``,
    ``"forest"``, ``"neutral"`` or ``"modern"``. It works like ``mmdr -t``: with
    ``None`` the ``"theme"`` key of ``config`` applies, and without one the
    built-in default theme, exactly as ``mmdr`` with no ``-t``; a name overrides
    the ``config`` theme. ``config`` is a dict shaped like the JSON file
    ``mmdr -c`` reads (``themeVariables``, ``flowchart`` and so on); the
    diagram's own ``%%{init}%%`` directive overrides it. ``fonts`` chooses the
    fonts (default: system fonts plus the bundled one).

    Raises ``MermaidSyntaxError`` (a ``ValueError``) for invalid Mermaid and
    ``RenderError`` for any other render failure, including text with no
    covering font when ``strict_fonts`` is true. Without ``strict_fonts`` such
    text issues one ``MissingGlyphWarning`` per run instead.
    """
    _check_src(src)
    theme = _check_theme(theme)
    config_json = _config_json(config)
    spec = _fonts_spec(fonts)
    svg, warns = _mermaidrs._render_svg(src, theme, config_json, spec, bool(strict_fonts))
    _warn(warns, 2)
    return svg


def render_png(
    src: str,
    *,
    scale: float = 2.0,
    background: Optional[str] = None,
    theme: Optional[str] = None,
    config: Optional[Dict[str, Any]] = None,
    fonts: Optional[Fonts] = None,
    strict_fonts: bool = False,
) -> bytes:
    """Render Mermaid source to PNG bytes.

    With ``scale=1.0`` the bytes equal the file ``mmdr -e png`` writes. ``scale``
    is the number of pixels per SVG unit and must be finite and greater than 0
    (``ValueError`` otherwise). ``background`` is a hex color, ``#rgb``,
    ``#rrggbb`` or ``#rrggbbaa`` (``#00000000`` is transparent); only hex
    colors are accepted, not names such as ``"white"``, which raise
    ``RenderError``. ``None`` uses the theme's own background, so the ``dark``
    theme draws on dark. The other arguments and the exceptions are those of
    :func:`render_svg`.
    """
    _check_src(src)
    if isinstance(scale, bool) or not isinstance(scale, (int, float)):
        raise TypeError(f"scale must be a number, not {type(scale).__name__}")
    if not math.isfinite(scale) or scale <= 0:
        raise ValueError(f"scale must be finite and greater than 0, got {scale!r}")
    if background is not None and not isinstance(background, str):
        raise TypeError(f"background must be str or None, not {type(background).__name__}")
    theme = _check_theme(theme)
    config_json = _config_json(config)
    spec = _fonts_spec(fonts)
    png, warns = _mermaidrs._render_png(
        src, theme, config_json, spec, bool(strict_fonts), float(scale), background
    )
    _warn(warns, 2)
    return png
