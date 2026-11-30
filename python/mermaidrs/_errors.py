"""Exceptions and warnings raised by mermaidrs."""

from __future__ import annotations

from typing import Tuple


class MermaidSyntaxError(ValueError):
    """The diagram is not valid Mermaid.

    ``line`` and ``col`` are 1-based; ``col`` is ``0`` where the error names only a
    line. ``message`` is the parser's description, which ``str(e)`` also returns.
    """

    line: int
    col: int
    message: str

    def __init__(self, line: int, col: int, message: str) -> None:
        super().__init__(message)
        self.line = line
        self.col = col
        self.message = message

    def __reduce__(self) -> Tuple[type, Tuple[int, int, str]]:
        return (type(self), (self.line, self.col, self.message))


class RenderError(Exception):
    """Rendering failed for a reason other than a syntax error.

    Examples: ``strict_fonts=True`` with text no font covers, a PNG that cannot be
    drawn, or an internal panic. ``str(e)`` is the renderer's message.
    """


class MissingGlyphWarning(UserWarning):
    """Some text has no font that covers it, so it may render as boxes.

    ``script`` is the Unicode script of the text (for example ``"Japanese"``) and
    ``text`` the run that could not be drawn.
    """

    script: str
    text: str

    def __init__(self, message: str, script: str = "", text: str = "") -> None:
        super().__init__(message)
        self.script = script
        self.text = text

    def __reduce__(self) -> Tuple[type, Tuple[str, str, str]]:
        return (type(self), (str(self), self.script, self.text))
